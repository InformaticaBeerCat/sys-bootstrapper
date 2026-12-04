use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use rustls::{
    CertificateError, ClientConfig, DigitallySignedStruct, RootCertStore, SignatureScheme,
    client::{
        WebPkiServerVerifier,
        danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    },
    pki_types::{CertificateDer, ServerName, UnixTime},
};
use serde::{Deserialize, Serialize};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use x509_parser::{
    certificate::X509Certificate,
    extensions::GeneralName,
    prelude::FromDer,
    public_key::PublicKey,
    x509::X509Name,
};

use super::diagnostics::elapsed_ms;
use super::{io_error_code, is_valid_host};

const TLS_TIMEOUT: Duration = Duration::from_secs(6);

#[derive(Deserialize)]
pub struct TlsInspectParams {
    host: String,
    port: i64,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct TlsCertificateInfo {
    subject: String,
    issuer: String,
    valid_from: String,
    valid_to: String,
    days_remaining: i64,
    alt_names: Vec<String>,
    serial_number: String,
    fingerprint256: String,
    /// Ej. "RSA 2048 bits" o "EC P-256".
    key: Option<String>,
    self_signed: bool,
}

#[derive(Serialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct TlsInspectResult {
    host: String,
    port: i64,
    /// Cadena de confianza + nombre del host válidos.
    authorized: bool,
    authorization_error: Option<String>,
    protocol: Option<String>,
    cipher: Option<String>,
    alpn: Option<String>,
    /// Hoja primero. Es la cadena que manda el servidor: normalmente no incluye la raíz.
    chain: Vec<TlsCertificateInfo>,
    elapsed_ms: u64,
    error: Option<String>,
}

/// Verifica como siempre, pero anota el resultado en vez de cortar la conexión: así se pueden inspeccionar
/// también certificados vencidos o autofirmados (lo que hacía `rejectUnauthorized: false` en Node).
#[derive(Debug)]
struct RecordingVerifier {
    inner: Arc<WebPkiServerVerifier>,
    outcome: Mutex<Option<Result<(), rustls::Error>>>,
}

impl ServerCertVerifier for RecordingVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let outcome = self.inner.verify_server_cert(end_entity, intermediates, server_name, ocsp_response, now).map(|_| ());
        *self.outcome.lock().unwrap() = Some(outcome);
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.inner.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.inner.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.inner.supported_verify_schemes()
    }
}

fn hex(bytes: &[u8], separator: &str) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(separator)
}

/// "CN (O)", ej. "R11 (Let's Encrypt)".
fn describe_name(name: &X509Name<'_>) -> String {
    let join = |values: Vec<&str>| (!values.is_empty()).then(|| values.join(", "));
    let cn = join(name.iter_common_name().filter_map(|a| a.as_str().ok()).collect());
    let org = join(name.iter_organization().filter_map(|a| a.as_str().ok()).collect());
    match (cn, org) {
        (Some(cn), Some(org)) if cn != org => format!("{cn} ({org})"),
        (Some(cn), _) => cn,
        (None, Some(org)) => org,
        (None, None) => "—".into(),
    }
}

fn describe_key(cert: &X509Certificate<'_>) -> Option<String> {
    match cert.public_key().parsed().ok()? {
        PublicKey::RSA(rsa) => Some(format!("RSA {} bits", rsa.key_size())),
        PublicKey::EC(_) => {
            let curve = cert.public_key().algorithm.parameters.as_ref()?.as_oid().ok()?.to_id_string();
            let name = match curve.as_str() {
                "1.2.840.10045.3.1.7" => "P-256",
                "1.3.132.0.34" => "P-384",
                "1.3.132.0.35" => "P-521",
                _ => return None,
            };
            Some(format!("EC {name}"))
        }
        _ => None,
    }
}

fn iso(timestamp: i64) -> String {
    chrono::DateTime::from_timestamp(timestamp, 0)
        .map(|date| date.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
        .unwrap_or_default()
}

fn describe_certificate(der: &[u8]) -> Option<TlsCertificateInfo> {
    let (_, cert) = X509Certificate::from_der(der).ok()?;
    let not_after = cert.validity().not_after.timestamp();
    let alt_names = cert
        .subject_alternative_name()
        .ok()
        .flatten()
        .map(|san| {
            san.value
                .general_names
                .iter()
                .filter_map(|name| match name {
                    GeneralName::DNSName(dns) => Some(dns.to_string()),
                    GeneralName::IPAddress(bytes) => match bytes.len() {
                        4 => Some(std::net::Ipv4Addr::from(<[u8; 4]>::try_from(*bytes).ok()?).to_string()),
                        16 => Some(std::net::Ipv6Addr::from(<[u8; 16]>::try_from(*bytes).ok()?).to_string()),
                        _ => None,
                    },
                    GeneralName::RFC822Name(email) => Some(format!("email:{email}")),
                    GeneralName::URI(uri) => Some(format!("URI:{uri}")),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();
    // Como Node (OpenSSL): hex en mayúsculas sin los ceros a la izquierda del DER.
    let serial = cert.raw_serial();
    let serial = &serial[serial.iter().position(|b| *b != 0).unwrap_or(serial.len().saturating_sub(1))..];
    let now_ms = chrono::Utc::now().timestamp_millis();
    Some(TlsCertificateInfo {
        subject: describe_name(cert.subject()),
        issuer: describe_name(cert.issuer()),
        valid_from: iso(cert.validity().not_before.timestamp()),
        valid_to: iso(not_after),
        days_remaining: ((not_after * 1000 - now_ms) as f64 / 86_400_000.0).floor() as i64,
        alt_names,
        serial_number: hex(serial, ""),
        fingerprint256: hex(ring::digest::digest(&ring::digest::SHA256, der).as_ref(), ":"),
        key: describe_key(&cert),
        self_signed: cert.subject().as_raw() == cert.issuer().as_raw(),
    })
}

/// Mismos códigos que el `authorizationError` de Node, que es lo que traduce el frontend.
fn authorization_code(error: &rustls::Error, chain: &[TlsCertificateInfo]) -> String {
    let rustls::Error::InvalidCertificate(cert_error) = error else { return error.to_string() };
    let code = match cert_error {
        CertificateError::Expired | CertificateError::ExpiredContext { .. } => "CERT_HAS_EXPIRED",
        CertificateError::NotValidYet | CertificateError::NotValidYetContext { .. } => "CERT_NOT_YET_VALID",
        CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. } => "ERR_TLS_CERT_ALTNAME_INVALID",
        CertificateError::UnknownIssuer => match chain {
            [leaf] if leaf.self_signed => "DEPTH_ZERO_SELF_SIGNED_CERT",
            [.., root] if root.self_signed => "SELF_SIGNED_CERT_IN_CHAIN",
            [_] => "UNABLE_TO_VERIFY_LEAF_SIGNATURE",
            _ => "UNABLE_TO_GET_ISSUER_CERT_LOCALLY",
        },
        other => return format!("{other:?}"),
    };
    code.into()
}

pub async fn inspect_tls(params: TlsInspectParams) -> TlsInspectResult {
    let started = Instant::now();
    let host = params.host.trim().to_string();
    let base = TlsInspectResult { host: host.clone(), port: params.port, ..Default::default() };
    let (Ok(port), true) = (u16::try_from(params.port), is_valid_host(&host)) else {
        return TlsInspectResult { error: Some("EINVALIDINPUT".into()), ..base };
    };
    if port == 0 {
        return TlsInspectResult { error: Some("EINVALIDINPUT".into()), ..base };
    }
    let Ok(server_name) = ServerName::try_from(host.clone()) else {
        return TlsInspectResult { error: Some("EINVALIDHOST".into()), ..base };
    };

    // Raíces de Mozilla, las mismas que trae Node, para que "autorizado" signifique lo mismo que antes.
    let roots = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let inner = match WebPkiServerVerifier::builder(Arc::new(roots)).build() {
        Ok(inner) => inner,
        Err(error) => return TlsInspectResult { error: Some(error.to_string()), ..base },
    };
    let verifier = Arc::new(RecordingVerifier { inner, outcome: Mutex::new(None) });
    let mut config = ClientConfig::builder().dangerous().with_custom_certificate_verifier(verifier.clone()).with_no_client_auth();
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];

    let handshake = async {
        let tcp = TcpStream::connect((host.as_str(), port)).await?;
        TlsConnector::from(Arc::new(config)).connect(server_name, tcp).await
    };
    let stream = match tokio::time::timeout(TLS_TIMEOUT, handshake).await {
        Ok(Ok(stream)) => stream,
        Ok(Err(error)) => return TlsInspectResult { error: Some(io_error_code(&error)), elapsed_ms: elapsed_ms(started), ..base },
        Err(_) => return TlsInspectResult { error: Some("ETIMEDOUT".into()), elapsed_ms: elapsed_ms(started), ..base },
    };

    let (_, connection) = stream.get_ref();
    let mut seen: Vec<String> = Vec::new();
    let chain: Vec<TlsCertificateInfo> = connection
        .peer_certificates()
        .unwrap_or_default()
        .iter()
        .filter_map(|der| describe_certificate(der))
        .filter(|cert| {
            let fresh = !seen.contains(&cert.fingerprint256);
            seen.push(cert.fingerprint256.clone());
            fresh
        })
        .take(10)
        .collect();
    let outcome = verifier.outcome.lock().unwrap().take();
    let authorization_error = match &outcome {
        Some(Err(error)) => Some(authorization_code(error, &chain)),
        _ => None,
    };
    TlsInspectResult {
        authorized: matches!(outcome, Some(Ok(()))),
        authorization_error,
        // "TLSv1_3" → "TLSv1.3", como getProtocol() de Node.
        protocol: connection.protocol_version().map(|v| format!("{v:?}").replace('_', ".")),
        // OpenSSL nombra las suites de TLS 1.3 sin el "13" (TLS_AES_256_GCM_SHA384).
        cipher: connection.negotiated_cipher_suite().map(|s| format!("{:?}", s.suite()).replace("TLS13_", "TLS_")),
        alpn: connection.alpn_protocol().map(|p| String::from_utf8_lossy(p).into_owned()),
        chain,
        elapsed_ms: elapsed_ms(started),
        ..base
    }
}
