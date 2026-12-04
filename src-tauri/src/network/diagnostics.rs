use std::{
    net::{IpAddr, SocketAddr},
    time::{Duration, Instant},
};

use hickory_resolver::{
    TokioResolver,
    config::{NameServerConfig, ResolveHosts, ResolverConfig},
    net::{DnsError, NetError, runtime::TokioRuntimeProvider},
    proto::{
        op::ResponseCode,
        rr::{Name, RData, RecordType},
    },
};
use serde::{Deserialize, Serialize};
use tokio::net::TcpStream;

use super::addr::service_for_port;
use super::{io_error_code, is_valid_host, lookup_error_code};

const DNS_TIMEOUT: Duration = Duration::from_secs(3);
const TCP_TIMEOUT: Duration = Duration::from_secs(3);
/// Lo que acepta el frontend por prueba (MAX_PORT_CHECK en src/shared/network.ts).
const MAX_PORT_CHECK: usize = 64;

pub fn elapsed_ms(started: Instant) -> u64 {
    started.elapsed().as_millis() as u64
}

// ---------- DNS ----------

#[derive(Deserialize)]
pub struct DnsLookupParams {
    hostname: String,
    /// SYSTEM = getaddrinfo (respeta /etc/hosts); el resto son consultas DNS directas.
    #[serde(rename = "type")]
    kind: String,
    server: Option<String>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DnsLookupResult {
    records: Vec<String>,
    server: String,
    elapsed_ms: u64,
    /// Código como los de c-ares/Node (ENOTFOUND, ENODATA, ETIMEOUT...) o el mensaje.
    error: Option<String>,
}

fn rcode(code: ResponseCode) -> String {
    match code {
        ResponseCode::NXDomain => "ENOTFOUND".into(),
        ResponseCode::NoError => "ENODATA".into(),
        ResponseCode::ServFail => "ESERVFAIL".into(),
        ResponseCode::Refused => "EREFUSED".into(),
        other => format!("{other:?}"),
    }
}

fn dns_error_code(error: &NetError) -> String {
    match error {
        NetError::Timeout => "ETIMEOUT".into(),
        NetError::Dns(DnsError::NoRecordsFound(no_records)) => rcode(no_records.response_code),
        NetError::Dns(DnsError::ResponseCode(code)) => rcode(*code),
        other => other.to_string(),
    }
}

fn name_text(name: &Name) -> String {
    name.to_utf8().trim_end_matches('.').to_string()
}

/// Resolver por consulta (sin caché ni /etc/hosts), con los servidores del sistema o el que eligió el usuario.
fn build_resolver(server: Option<&str>, timeout: Duration, attempts: usize) -> Result<(TokioResolver, String), String> {
    let (config, mut options) = match server {
        Some(server) => {
            let address = server
                .parse::<IpAddr>()
                .map(|ip| SocketAddr::new(ip, 53))
                .or_else(|_| server.parse::<SocketAddr>())
                .map_err(|_| "EINVALIDINPUT".to_string())?;
            let mut name_server = NameServerConfig::udp_and_tcp(address.ip());
            for connection in &mut name_server.connections {
                connection.port = address.port();
            }
            (ResolverConfig::from_name_servers(vec![name_server]), Default::default())
        }
        None => hickory_resolver::system_conf::read_system_conf().map_err(|e| e.to_string())?,
    };
    options.timeout = timeout;
    options.attempts = attempts;
    options.cache_size = 0;
    options.use_hosts_file = ResolveHosts::Never;
    let shown = server.map(str::to_string).or_else(|| config.name_servers().first().map(|ns| ns.ip.to_string()));
    let resolver = TokioResolver::builder_with_config(config, TokioRuntimeProvider::default())
        .with_options(options)
        .build()
        .map_err(|e| e.to_string())?;
    Ok((resolver, shown.unwrap_or_else(|| "—".into())))
}

async fn query_records(resolver: &TokioResolver, host: &str, kind: &str) -> Result<Vec<String>, String> {
    let (name, record_type) = match kind {
        "PTR" => {
            let ip: IpAddr = host.parse().map_err(|_| "EINVALIDIP".to_string())?;
            (Name::from(ip), RecordType::PTR)
        }
        // FQDN: sin el punto final se probarían los dominios de búsqueda, cosa que resolve4() de Node no hacía.
        _ => {
            let record_type: RecordType = kind.parse().map_err(|_| "EINVALIDINPUT".to_string())?;
            let name: Name = format!("{}.", host.trim_end_matches('.')).parse().map_err(|_| "EINVALIDHOST".to_string())?;
            (name, record_type)
        }
    };
    let lookup = resolver.lookup(name, record_type).await.map_err(|e| dns_error_code(&e))?;
    let mut mx: Vec<(u16, String)> = Vec::new();
    let mut records = Vec::new();
    for record in lookup.answers() {
        match &record.data {
            RData::A(a) if record_type == RecordType::A => records.push(format!("{}  TTL {}s", a.0, record.ttl)),
            RData::AAAA(aaaa) if record_type == RecordType::AAAA => records.push(format!("{}  TTL {}s", aaaa.0, record.ttl)),
            RData::CNAME(cname) if record_type == RecordType::CNAME => records.push(name_text(&cname.0)),
            RData::NS(ns) => records.push(name_text(&ns.0)),
            RData::PTR(ptr) => records.push(name_text(&ptr.0)),
            RData::MX(record) => mx.push((record.preference, name_text(&record.exchange))),
            // Un TXT puede venir partido en varios strings de hasta 255 bytes; se unen como hace dig.
            RData::TXT(txt) => records.push(format!(
                "\"{}\"",
                txt.txt_data.iter().map(|chunk| String::from_utf8_lossy(chunk)).collect::<String>()
            )),
            RData::SOA(soa) => records.push(format!(
                "{} {} {} {} {} {} {}",
                name_text(&soa.mname),
                name_text(&soa.rname),
                soa.serial,
                soa.refresh,
                soa.retry,
                soa.expire,
                soa.minimum
            )),
            RData::SRV(srv) => records.push(format!("{} {} {} {}", srv.priority, srv.weight, srv.port, name_text(&srv.target))),
            RData::CAA(caa) => records.push(format!(
                "{} {} \"{}\"",
                caa.issuer_critical,
                caa.tag,
                String::from_utf8_lossy(&caa.value)
            )),
            _ => {}
        }
    }
    mx.sort_by_key(|(preference, _)| *preference);
    records.extend(mx.into_iter().map(|(preference, exchange)| format!("{preference} {exchange}")));
    Ok(records)
}

/// getaddrinfo, como dns.lookup() de Node: respeta /etc/hosts y el orden del SO.
async fn system_records(host: &str) -> Result<Vec<String>, String> {
    let addresses = tokio::net::lookup_host((host, 0)).await.map_err(|e| lookup_error_code(&e))?;
    let mut records: Vec<String> = Vec::new();
    for address in addresses {
        let family = if address.is_ipv4() { 4 } else { 6 };
        let record = format!("{}  (IPv{family})", address.ip());
        if !records.contains(&record) {
            records.push(record);
        }
    }
    Ok(records)
}

pub async fn dns_lookup(params: DnsLookupParams) -> DnsLookupResult {
    let started = Instant::now();
    let host = params.hostname.trim();
    let custom = params.server.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let (server, outcome) = if !is_valid_host(host) {
        (custom.unwrap_or("—").to_string(), Err("EINVALIDHOST".to_string()))
    } else if params.kind == "SYSTEM" {
        ("getaddrinfo".to_string(), system_records(host).await)
    } else {
        match build_resolver(custom, DNS_TIMEOUT, 2) {
            Ok((resolver, server)) => (server, query_records(&resolver, host, &params.kind).await),
            Err(error) => (custom.unwrap_or("—").to_string(), Err(error)),
        }
    };
    let (records, error) = match outcome {
        Ok(records) => (records, None),
        Err(error) => (Vec::new(), Some(error)),
    };
    DnsLookupResult { records, server, elapsed_ms: elapsed_ms(started), error }
}

/// Nombre inverso (PTR) de una IP, con timeout corto: es un dato secundario de la IP pública.
pub async fn reverse_name(ip: &str) -> Option<String> {
    let ip: IpAddr = ip.parse().ok()?;
    let (resolver, _) = build_resolver(None, Duration::from_secs(2), 1).ok()?;
    let lookup = resolver.lookup(Name::from(ip), RecordType::PTR).await.ok()?;
    lookup.answers().iter().find_map(|record| match &record.data {
        RData::PTR(ptr) => Some(name_text(&ptr.0)),
        _ => None,
    })
}

// ---------- Puertos TCP ----------

#[derive(Deserialize)]
pub struct PortCheckParams {
    host: String,
    ports: Vec<i64>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PortProbeResult {
    port: u16,
    state: &'static str,
    latency_ms: Option<u64>,
    error: Option<String>,
    service: Option<&'static str>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PortCheckResult {
    host: String,
    /// IP a la que se resolvió el host.
    address: Option<String>,
    results: Vec<PortProbeResult>,
    error: Option<String>,
}

async fn probe_tcp(address: IpAddr, port: u16) -> PortProbeResult {
    let started = Instant::now();
    let (state, error) = match tokio::time::timeout(TCP_TIMEOUT, TcpStream::connect((address, port))).await {
        Ok(Ok(_)) => ("open", None),
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::ConnectionRefused => ("closed", Some(io_error_code(&e))),
        Ok(Err(e)) => ("error", Some(io_error_code(&e))),
        Err(_) => ("timeout", None),
    };
    // Un RST (cerrado) también mide ida y vuelta; el timeout no aporta latencia real.
    let latency_ms = matches!(state, "open" | "closed").then(|| elapsed_ms(started));
    PortProbeResult { port, state, latency_ms, error, service: service_for_port(port) }
}

pub async fn check_ports(params: PortCheckParams) -> PortCheckResult {
    let host = params.host.trim().to_string();
    let ports: Vec<u16> = params.ports.iter().filter_map(|p| u16::try_from(*p).ok()).filter(|p| *p >= 1).take(MAX_PORT_CHECK).collect();
    if !is_valid_host(&host) || ports.is_empty() {
        return PortCheckResult { host, address: None, results: Vec::new(), error: Some("EINVALIDINPUT".into()) };
    }
    // Se resuelve una sola vez para que todos los puertos se prueben contra la misma IP.
    let resolved = tokio::net::lookup_host((host.clone(), 0)).await.map(|mut addresses| addresses.next());
    let address = match resolved {
        Ok(Some(address)) => address.ip(),
        Ok(None) => return PortCheckResult { host, address: None, results: Vec::new(), error: Some("ENOTFOUND".into()) },
        Err(e) => return PortCheckResult { host, address: None, results: Vec::new(), error: Some(lookup_error_code(&e)) },
    };
    let probes: Vec<_> = ports.into_iter().map(|port| tokio::spawn(probe_tcp(address, port))).collect();
    let mut results = Vec::new();
    for probe in probes {
        if let Ok(result) = probe.await {
            results.push(result);
        }
    }
    PortCheckResult { host, address: Some(address.to_string()), results, error: None }
}
