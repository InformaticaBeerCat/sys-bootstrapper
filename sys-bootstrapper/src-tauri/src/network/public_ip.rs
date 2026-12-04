use std::{sync::LazyLock, time::Duration};

use regex::Regex;
use serde::Serialize;
use serde_json::Value;

use super::addr::classify_ipv4;
use super::describe;

const FETCH_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PublicIpInfo {
    address: Option<String>,
    /// Detalle técnico del último proveedor que falló (sin traducir); el mensaje visible lo arma el frontend.
    error: Option<String>,
    kind: &'static str,
}

#[derive(Serialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct GeoInfo {
    isp: Option<String>,
    asn: Option<String>,
    city: Option<String>,
    region: Option<String>,
    country_code: Option<String>,
    timezone: Option<String>,
    geo_source: Option<&'static str>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PublicIpDetails {
    ipv4: Option<String>,
    /// None = sin conectividad IPv6 pública.
    ipv6: Option<String>,
    kind: &'static str,
    reverse_dns: Option<String>,
    #[serde(flatten)]
    geo: GeoInfo,
    error: Option<String>,
    geo_error: Option<String>,
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder().timeout(FETCH_TIMEOUT).build().map_err(|e| describe(&e))
}

async fn fetch_text(client: &reqwest::Client, url: &str) -> Result<String, String> {
    let host = reqwest::Url::parse(url).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default();
    let response = client.get(url).send().await.map_err(|e| format!("{host}: {}", describe(&e)))?;
    if !response.status().is_success() {
        return Err(format!("{host}: HTTP {}", response.status().as_u16()));
    }
    response.text().await.map_err(|e| format!("{host}: {}", describe(&e)))
}

async fn fetch_json(client: &reqwest::Client, url: &str) -> Result<Value, String> {
    serde_json::from_str(&fetch_text(client, url).await?).map_err(|e| e.to_string())
}

fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_string)
}

// Se usa el subdominio ipv4. explícito: en redes dual-stack, icanhazip.com a secas puede devolver la IPv6,
// que no es comparable con la IP privada (siempre IPv4). Los de IPv6 solo tienen registro AAAA.
const IPV4_PROVIDERS: [(&str, bool); 2] = [("https://api.ipify.org?format=json", true), ("https://ipv4.icanhazip.com", false)];
const IPV6_PROVIDERS: [(&str, bool); 2] = [("https://api6.ipify.org?format=json", true), ("https://ipv6.icanhazip.com", false)];

/// Prueba proveedores gratuitos en orden por si alguno está caído o bloqueado en la red del usuario.
async fn first_address(client: &reqwest::Client, providers: &[(&str, bool)]) -> (Option<String>, Option<String>) {
    let mut last_error = None;
    for (url, is_json) in providers {
        let address = if *is_json {
            fetch_json(client, url).await.map(|data| text(&data, "ip").unwrap_or_default())
        } else {
            fetch_text(client, url).await.map(|body| body.trim().to_string())
        };
        match address {
            Ok(address) if !address.is_empty() => return (Some(address), None),
            Ok(_) => {}
            Err(error) => last_error = Some(error),
        }
    }
    (None, last_error)
}

pub async fn resolve_public_ip() -> PublicIpInfo {
    let (address, error) = match client() {
        Ok(client) => first_address(&client, &IPV4_PROVIDERS).await,
        Err(error) => (None, Some(error)),
    };
    PublicIpInfo { kind: classify_ipv4(address.as_deref()), address, error }
}

static ORG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(AS\d+)\s+(.+)$").unwrap());

async fn geo_from_ipinfo(client: &reqwest::Client, ip: &str) -> Result<GeoInfo, String> {
    let data = fetch_json(client, &format!("https://ipinfo.io/{ip}/json")).await?;
    // "org" llega como "AS7922 Comcast Cable Communications, LLC".
    let org = text(&data, "org");
    let caps = org.as_deref().and_then(|org| ORG.captures(org));
    Ok(GeoInfo {
        isp: caps.as_ref().map(|c| c[2].to_string()).or(org.clone()),
        asn: caps.as_ref().map(|c| c[1].to_string()),
        city: text(&data, "city"),
        region: text(&data, "region"),
        country_code: text(&data, "country"),
        timezone: text(&data, "timezone"),
        geo_source: Some("ipinfo.io"),
    })
}

async fn geo_from_ipwhois(client: &reqwest::Client, ip: &str) -> Result<GeoInfo, String> {
    let data = fetch_json(client, &format!("https://ipwho.is/{ip}")).await?;
    if data.get("success").and_then(Value::as_bool) != Some(true) {
        return Err(format!("ipwho.is: {}", text(&data, "message").unwrap_or_else(|| "error".into())));
    }
    let connection = data.get("connection").cloned().unwrap_or_default();
    Ok(GeoInfo {
        isp: text(&connection, "isp").or_else(|| text(&connection, "org")),
        asn: connection.get("asn").and_then(Value::as_u64).map(|asn| format!("AS{asn}")),
        city: text(&data, "city"),
        region: text(&data, "region"),
        country_code: text(&data, "country_code"),
        timezone: data.get("timezone").and_then(|tz| text(tz, "id")),
        geo_source: Some("ipwho.is"),
    })
}

async fn resolve_geo(client: &reqwest::Client, ip: &str) -> (GeoInfo, Option<String>) {
    let mut last_error = None;
    for result in [geo_from_ipinfo(client, ip).await, geo_from_ipwhois(client, ip).await] {
        match result {
            Ok(geo) => return (geo, None),
            Err(error) => last_error = Some(error),
        }
    }
    (GeoInfo::default(), last_error)
}

pub async fn resolve_public_ip_details() -> PublicIpDetails {
    let client = match client() {
        Ok(client) => client,
        Err(error) => {
            return PublicIpDetails {
                ipv4: None,
                ipv6: None,
                kind: "unknown",
                reverse_dns: None,
                geo: GeoInfo::default(),
                error: Some(error),
                geo_error: None,
            };
        }
    };
    let ((ipv4, v4_error), (ipv6, _)) =
        tokio::join!(first_address(&client, &IPV4_PROVIDERS), first_address(&client, &IPV6_PROVIDERS));
    let error = if ipv4.is_some() { None } else { v4_error };
    let kind = classify_ipv4(ipv4.as_deref());
    let Some(target) = ipv4.clone().or(ipv6.clone()) else {
        return PublicIpDetails { ipv4, ipv6, kind, reverse_dns: None, geo: GeoInfo::default(), error, geo_error: None };
    };
    let ((geo, geo_error), reverse_dns) = tokio::join!(resolve_geo(&client, &target), super::diagnostics::reverse_name(&target));
    PublicIpDetails { ipv4, ipv6, kind, reverse_dns, geo, error, geo_error }
}
