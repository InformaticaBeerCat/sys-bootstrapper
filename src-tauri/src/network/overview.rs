use std::{collections::HashMap, sync::LazyLock};

use regex::Regex;
use serde::Serialize;
use serde_json::{Map, Value};

use super::addr::classify_ipv4;
use super::interfaces::{NetworkInterfaceInfo, collect_interfaces, external_ipv4_addresses};
use super::routes::{GatewayInfo, collect_routes, pick_default_gateway};
use super::{platform, run_command};

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProxyInfo {
    /// "DIRECT", "PROXY host:puerto", "SOCKS5 host:puerto" o "PAC <url>" (el PAC no se evalúa).
    rule: Option<String>,
    direct: bool,
    /// Variables HTTP_PROXY/HTTPS_PROXY/ALL_PROXY/NO_PROXY presentes (con la contraseña enmascarada).
    env: Map<String, Value>,
    error: Option<String>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct NetworkOverview {
    pub hostname: String,
    platform: &'static str,
    /// true si hay una ruta por defecto con gateway.
    online: bool,
    interfaces: Vec<NetworkInterfaceInfo>,
    gateway: GatewayInfo,
    dns_servers: Vec<String>,
    proxy: ProxyInfo,
    collected_at: String,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PrivateIpInfo {
    address: Option<String>,
    interface_name: Option<String>,
    kind: &'static str,
}

const PROXY_ENV_VARS: [&str; 4] = ["HTTP_PROXY", "HTTPS_PROXY", "ALL_PROXY", "NO_PROXY"];

static PROXY_PASSWORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"//([^:@/]+):[^@/]+@").unwrap());

fn read_proxy_env() -> Map<String, Value> {
    let mut env = Map::new();
    for name in PROXY_ENV_VARS {
        let value = std::env::var(name).or_else(|_| std::env::var(name.to_lowercase())).unwrap_or_default();
        if !value.is_empty() {
            // Se enmascara la contraseña si la URL del proxy trae credenciales (http://usuario:clave@host).
            env.insert(name.into(), PROXY_PASSWORD.replace(&value, "//$1:****@").into_owned().into());
        }
    }
    env
}

/// `scutil --proxy`: líneas "  Clave : valor" del diccionario de proxies del sistema.
fn parse_scutil_proxy(output: &str) -> String {
    let values: HashMap<&str, &str> = output
        .lines()
        .filter_map(|line| line.split_once(" : "))
        .map(|(key, value)| (key.trim(), value.trim()))
        .collect();
    let enabled = |key: &str| values.get(key) == Some(&"1");
    let host_port = |host: &str, port: &str| format!("{}:{}", values.get(host).unwrap_or(&""), values.get(port).unwrap_or(&""));
    if enabled("ProxyAutoConfigEnable") {
        format!("PAC {}", values.get("ProxyAutoConfigURLString").unwrap_or(&""))
    } else if enabled("HTTPSEnable") {
        format!("PROXY {}", host_port("HTTPSProxy", "HTTPSPort"))
    } else if enabled("SOCKSEnable") {
        format!("SOCKS5 {}", host_port("SOCKSProxy", "SOCKSPort"))
    } else {
        "DIRECT".into()
    }
}

static REG_VALUE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s+(\S+)\s+REG_\w+\s+(.*?)\s*$").unwrap());

/// `reg query "HKCU\...\Internet Settings"`: ProxyEnable, ProxyServer ("host:puerto" o "http=...;https=...") y AutoConfigURL.
fn parse_windows_proxy(output: &str) -> String {
    let values: HashMap<String, String> = output
        .lines()
        .filter_map(|line| REG_VALUE.captures(line))
        .map(|caps| (caps[1].to_string(), caps[2].to_string()))
        .collect();
    if let Some(url) = values.get("AutoConfigURL").filter(|url| !url.is_empty()) {
        return format!("PAC {url}");
    }
    let enabled = values.get("ProxyEnable").is_some_and(|v| v == "0x1");
    match values.get("ProxyServer").filter(|_| enabled) {
        Some(server) => {
            let https = server.split(';').find_map(|part| part.strip_prefix("https="));
            format!("PROXY {}", https.unwrap_or(server))
        }
        None => "DIRECT".into(),
    }
}

async fn resolve_proxy_info() -> ProxyInfo {
    let env = read_proxy_env();
    // shortcut: no evalúa PAC ni WPAD (Chromium sí lo hacía); si hace falta, usar un intérprete de PAC.
    let rule = match platform() {
        "darwin" => run_command("scutil", &["--proxy"], false).await.map(|o| parse_scutil_proxy(&o)),
        "win32" => run_command(
            "reg",
            &["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings"],
            false,
        )
        .await
        .map(|o| parse_windows_proxy(&o)),
        // En Linux cada escritorio guarda el proxy a su manera; las variables de entorno son lo común a todos.
        _ => Ok(["HTTPS_PROXY", "ALL_PROXY"]
            .iter()
            .find_map(|name| env.get(*name).and_then(Value::as_str))
            .map_or_else(|| "DIRECT".into(), |value| format!("PROXY {value}"))),
    };
    match rule {
        Ok(rule) => ProxyInfo { direct: rule == "DIRECT", rule: Some(rule), env, error: None },
        Err(error) => ProxyInfo { rule: None, direct: false, env, error: Some(error) },
    }
}

/// Lo mismo que `dns.getServers()` de Node: los servidores de /etc/resolv.conf o del registro de Windows.
fn system_dns_servers() -> Vec<String> {
    let Ok((config, _)) = hickory_resolver::system_conf::read_system_conf() else { return Vec::new() };
    let mut servers: Vec<String> = Vec::new();
    for server in config.name_servers() {
        let ip = server.ip.to_string();
        if !servers.contains(&ip) {
            servers.push(ip);
        }
    }
    servers
}

pub async fn collect_overview() -> NetworkOverview {
    let (routes, proxy) = tokio::join!(collect_routes(), resolve_proxy_info());
    let gateway = pick_default_gateway(&routes.routes);
    let interfaces = collect_interfaces(gateway.interface_name.as_deref()).await;
    NetworkOverview {
        hostname: gethostname::gethostname().to_string_lossy().into_owned(),
        platform: platform(),
        online: gateway.address.is_some(),
        interfaces,
        gateway,
        dns_servers: system_dns_servers(),
        proxy,
        collected_at: crate::now_iso(),
    }
}

pub async fn resolve_private_ip() -> PrivateIpInfo {
    let routes = collect_routes().await;
    let gateway_interface = pick_default_gateway(&routes.routes).interface_name;
    let candidates = external_ipv4_addresses();
    // Se prioriza la interfaz de la ruta por defecto: con Docker, VMs o VPNs la primera interfaz
    // con IPv4 no siempre es la de la LAN real.
    let pick = candidates.iter().find(|(name, _)| Some(name) == gateway_interface.as_ref()).or(candidates.first());
    match pick {
        Some((name, address)) => PrivateIpInfo {
            kind: classify_ipv4(Some(address)),
            address: Some(address.clone()),
            interface_name: Some(name.clone()),
        },
        None => PrivateIpInfo { address: None, interface_name: None, kind: "unknown" },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proxy_de_macos() {
        let direct = "<dictionary> {\n  ExceptionsList : <array> {\n    0 : *.local\n  }\n  FTPPassive : 1\n}\n";
        assert_eq!(parse_scutil_proxy(direct), "DIRECT");
        let https = "<dictionary> {\n  HTTPSEnable : 1\n  HTTPSPort : 3128\n  HTTPSProxy : proxy.corp\n}\n";
        assert_eq!(parse_scutil_proxy(https), "PROXY proxy.corp:3128");
        let pac = "<dictionary> {\n  ProxyAutoConfigEnable : 1\n  ProxyAutoConfigURLString : http://wpad/wpad.dat\n}\n";
        assert_eq!(parse_scutil_proxy(pac), "PAC http://wpad/wpad.dat");
    }

    #[test]
    fn proxy_de_windows() {
        let off = "\r\nHKEY_CURRENT_USER\\...\\Internet Settings\r\n    ProxyEnable    REG_DWORD    0x0\r\n    ProxyServer    REG_SZ    proxy:8080\r\n";
        assert_eq!(parse_windows_proxy(off), "DIRECT");
        let on = "    ProxyEnable    REG_DWORD    0x1\r\n    ProxyServer    REG_SZ    http=a:80;https=b:443\r\n";
        assert_eq!(parse_windows_proxy(on), "PROXY b:443");
    }

    #[test]
    fn enmascara_la_clave() {
        assert_eq!(PROXY_PASSWORD.replace("http://ana:secreta@proxy:3128", "//$1:****@"), "http://ana:****@proxy:3128");
    }
}
