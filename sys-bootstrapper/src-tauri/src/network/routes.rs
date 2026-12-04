use std::{collections::HashMap, net::IpAddr, sync::LazyLock};

use regex::Regex;
use serde::Serialize;

use super::addr::{ipv4_mask_to_prefix, ipv4_to_int, mac_kind_of, normalize_mac};
use super::{interfaces::interface_names_by_ip, platform, run_command};

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RouteEntry {
    /// "default" o red en CIDR (las rutas a host van sin prefijo).
    destination: String,
    /// None = red conectada directamente (on-link).
    gateway: Option<String>,
    interface_name: Option<String>,
    metric: Option<i64>,
    flags: Option<String>,
    is_default: bool,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RoutesResult {
    pub routes: Vec<RouteEntry>,
    error: Option<String>,
}

#[derive(Serialize, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GatewayInfo {
    pub address: Option<String>,
    pub interface_name: Option<String>,
}

fn is_ip(value: &str) -> bool {
    value.parse::<IpAddr>().is_ok()
}

/// netstat de BSD/macOS abrevia los destinos: "192.168.1" = 192.168.1.0/24, "169.254" = /16,
/// "224.0.0/4" = 224.0.0.0/4. Una IP completa sin prefijo es una ruta a host y se deja tal cual.
fn normalize_bsd_destination(destination: &str) -> String {
    if destination == "default" {
        return destination.into();
    }
    let (address, prefix) = match destination.split_once('/') {
        Some((address, prefix)) => (address, Some(prefix)),
        None => (destination, None),
    };
    let octets: Vec<&str> = address.split('.').collect();
    if !octets.iter().all(|o| !o.is_empty() && o.bytes().all(|b| b.is_ascii_digit())) {
        return destination.into();
    }
    if octets.len() == 4 && prefix.is_none() {
        return address.into();
    }
    let padded: Vec<&str> = octets.iter().copied().chain(["0", "0", "0"]).take(4).collect();
    let prefix = prefix.map_or_else(|| (octets.len() * 8).to_string(), str::to_string);
    format!("{}/{prefix}", padded.join("."))
}

/// `netstat -rn -f inet`.
fn parse_darwin_routes(output: &str) -> Vec<RouteEntry> {
    let mut routes = Vec::new();
    let mut in_table = false;
    for line in output.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.first() == Some(&"Destination") {
            in_table = true;
            continue;
        }
        if !in_table || cols.len() < 4 {
            continue;
        }
        let (destination, gateway, flags, interface) = (cols[0], cols[1], cols[2], cols[3]);
        // Flag L = entrada de la caché ARP (IP → MAC); se muestran aparte, en la tabla de vecinos.
        if flags.contains('L') {
            continue;
        }
        routes.push(RouteEntry {
            destination: normalize_bsd_destination(destination),
            gateway: is_ip(gateway).then(|| gateway.to_string()),
            interface_name: Some(interface.to_string()),
            metric: None,
            flags: Some(flags.to_string()),
            is_default: destination == "default",
        });
    }
    routes
}

/// /proc/net/route guarda las IPs en hexadecimal little-endian: 0101A8C0 = 192.168.1.1.
fn proc_hex_to_ipv4(hex: &str) -> String {
    let n = u32::from_str_radix(hex, 16).unwrap_or(0);
    std::net::Ipv4Addr::from(n.to_le_bytes()).to_string()
}

const LINUX_ROUTE_FLAGS: [(u32, char); 4] = [(0x1, 'U'), (0x2, 'G'), (0x4, 'H'), (0x200, '!')];

/// Se lee /proc en vez de `ip route` para no depender de iproute2 (algunas distros mínimas no lo traen).
fn parse_linux_routes(content: &str) -> Vec<RouteEntry> {
    content
        .lines()
        .skip(1)
        .map(|line| line.split_whitespace().collect::<Vec<_>>())
        .filter(|cols| cols.len() >= 8)
        .map(|cols| {
            let flags = u32::from_str_radix(cols[3], 16).unwrap_or(0);
            let prefix = ipv4_mask_to_prefix(&proc_hex_to_ipv4(cols[7]));
            let is_default = cols[1] == "00000000" && prefix == Some(0);
            RouteEntry {
                destination: if is_default {
                    "default".into()
                } else {
                    format!("{}/{}", proc_hex_to_ipv4(cols[1]), prefix.map_or("?".into(), |p| p.to_string()))
                },
                gateway: (flags & 0x2 != 0).then(|| proc_hex_to_ipv4(cols[2])),
                interface_name: Some(cols[0].to_string()),
                metric: cols[6].parse().ok(),
                flags: Some(LINUX_ROUTE_FLAGS.iter().filter(|(bit, _)| flags & bit != 0).map(|(_, c)| c).collect()),
                is_default,
            }
        })
        .collect()
}

static WINDOWS_ROUTE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(\d+\.\d+\.\d+\.\d+)\s+(\d+\.\d+\.\d+\.\d+)\s+(\S+)\s+(\d+\.\d+\.\d+\.\d+)\s+(\d+)\s*$").unwrap()
});

/// `route print -4`, filas de "Rutas activas": destino, máscara, gateway ("On-link"/"En vínculo" según idioma),
/// IP de la interfaz, métrica.
fn parse_windows_routes(output: &str, names_by_ip: &HashMap<String, String>) -> Vec<RouteEntry> {
    output
        .lines()
        .filter_map(|line| WINDOWS_ROUTE.captures(line))
        .map(|caps| {
            let (destination, mask, gateway, interface_ip) = (&caps[1], &caps[2], &caps[3], &caps[4]);
            let prefix = ipv4_mask_to_prefix(mask);
            let is_default = destination == "0.0.0.0" && prefix == Some(0);
            RouteEntry {
                destination: match prefix {
                    _ if is_default => "default".into(),
                    Some(32) => destination.into(),
                    Some(prefix) => format!("{destination}/{prefix}"),
                    None => format!("{destination}/{mask}"),
                },
                gateway: is_ip(gateway).then(|| gateway.to_string()),
                interface_name: Some(names_by_ip.get(interface_ip).cloned().unwrap_or_else(|| interface_ip.into())),
                metric: caps[5].parse().ok(),
                flags: None,
                is_default,
            }
        })
        .collect()
}

pub async fn collect_routes() -> RoutesResult {
    let routes = match platform() {
        "win32" => run_command("route", &["print", "-4"], false)
            .await
            .map(|output| parse_windows_routes(&output, &interface_names_by_ip())),
        "linux" => std::fs::read_to_string("/proc/net/route")
            .map(|content| parse_linux_routes(&content))
            .map_err(|e| e.to_string()),
        _ => run_command("netstat", &["-rn", "-f", "inet"], false)
            .await
            .map(|output| parse_darwin_routes(&output)),
    };
    match routes {
        Ok(routes) => RoutesResult { routes, error: None },
        Err(error) => RoutesResult { routes: Vec::new(), error: Some(error) },
    }
}

pub fn pick_default_gateway(routes: &[RouteEntry]) -> GatewayInfo {
    let defaults: Vec<&RouteEntry> = routes.iter().filter(|r| r.is_default && r.gateway.is_some()).collect();
    // macOS marca con "I" (ifscope) las rutas por defecto atadas a interfaces secundarias; la principal no la lleva.
    let unscoped: Vec<&RouteEntry> =
        defaults.iter().copied().filter(|r| !r.flags.as_deref().unwrap_or("").contains('I')).collect();
    let candidates = if unscoped.is_empty() { defaults } else { unscoped };
    match candidates.into_iter().min_by_key(|r| r.metric.unwrap_or(0)) {
        Some(best) => GatewayInfo { address: best.gateway.clone(), interface_name: best.interface_name.clone() },
        None => GatewayInfo::default(),
    }
}

#[derive(Debug, PartialEq)]
struct RawNeighbor {
    address: String,
    mac: Option<String>,
    interface_name: Option<String>,
    is_static: bool,
}

static DARWIN_ARP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\S+ \(([\d.]+)\) at (\S+) on (\S+)(.*)$").unwrap());

/// `arp -an`: "? (192.168.1.1) at a4:91:b1:0:1:2 on en0 ifscope [ethernet]"; los incompletos dicen "(incomplete)".
fn parse_darwin_neighbors(output: &str) -> Vec<RawNeighbor> {
    output
        .lines()
        .filter_map(|line| DARWIN_ARP.captures(line.trim()))
        .map(|caps| RawNeighbor {
            address: caps[1].into(),
            mac: normalize_mac(&caps[2]),
            interface_name: Some(caps[3].into()),
            is_static: caps[4].contains("permanent"),
        })
        .collect()
}

/// /proc/net/arp. Columnas: IP address, HW type, Flags, HW address, Mask, Device. Flag 0x4 = entrada permanente.
fn parse_linux_neighbors(content: &str) -> Vec<RawNeighbor> {
    content
        .lines()
        .skip(1)
        .map(|line| line.split_whitespace().collect::<Vec<_>>())
        .filter(|cols| cols.len() >= 6)
        .map(|cols| RawNeighbor {
            address: cols[0].into(),
            mac: normalize_mac(cols[3]),
            interface_name: Some(cols[5].into()),
            is_static: u32::from_str_radix(cols[2].trim_start_matches("0x"), 16).unwrap_or(0) & 0x4 != 0,
        })
        .collect()
}

static WINDOWS_ARP_HEADER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\S+:\s+(\d+\.\d+\.\d+\.\d+)\s+---").unwrap());
static WINDOWS_ARP_ROW: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^\s+(\d+\.\d+\.\d+\.\d+)\s+([0-9a-f]{2}(?:-[0-9a-f]{2}){5})\s+(\S+)").unwrap());
static WINDOWS_STATIC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)static|est[aá]tic").unwrap());

/// `arp -a`: "Interface: 192.168.1.100 --- 0xb" ("Interfaz:" en español) agrupa las filas siguientes.
fn parse_windows_neighbors(output: &str, names_by_ip: &HashMap<String, String>) -> Vec<RawNeighbor> {
    let mut neighbors = Vec::new();
    let mut current: Option<String> = None;
    for line in output.lines() {
        if let Some(header) = WINDOWS_ARP_HEADER.captures(line) {
            current = Some(names_by_ip.get(&header[1]).cloned().unwrap_or_else(|| header[1].into()));
            continue;
        }
        if let Some(row) = WINDOWS_ARP_ROW.captures(line) {
            neighbors.push(RawNeighbor {
                address: row[1].into(),
                mac: normalize_mac(&row[2]),
                interface_name: current.clone(),
                is_static: WINDOWS_STATIC.is_match(&row[3]),
            });
        }
    }
    neighbors
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct NeighborEntry {
    address: String,
    mac: String,
    mac_kind: &'static str,
    interface_name: Option<String>,
    state: &'static str,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct NeighborsResult {
    neighbors: Vec<NeighborEntry>,
    /// macOS devolvió la caché vacía: sin permiso de "Red local" el SO la oculta.
    restricted: bool,
    error: Option<String>,
}

fn to_neighbors(raw: Vec<RawNeighbor>) -> Vec<NeighborEntry> {
    let mut neighbors: Vec<NeighborEntry> = raw
        .into_iter()
        .filter_map(|entry| {
            let mac = entry.mac?;
            let mac_kind = mac_kind_of(&mac);
            // Broadcast y multicast no son equipos reales, solo ruido de la caché.
            (mac_kind != "broadcast" && mac_kind != "multicast").then_some(NeighborEntry {
                address: entry.address,
                mac,
                mac_kind,
                interface_name: entry.interface_name,
                state: if entry.is_static { "static" } else { "dynamic" },
            })
        })
        .collect();
    neighbors.sort_by_key(|n| ipv4_to_int(&n.address).unwrap_or(0));
    neighbors
}

pub async fn collect_neighbors() -> NeighborsResult {
    let raw = match platform() {
        "win32" => run_command("arp", &["-a"], false)
            .await
            .map(|output| parse_windows_neighbors(&output, &interface_names_by_ip())),
        "linux" => std::fs::read_to_string("/proc/net/arp")
            .map(|content| parse_linux_neighbors(&content))
            .map_err(|e| e.to_string()),
        _ => run_command("arp", &["-an"], false).await.map(|output| parse_darwin_neighbors(&output)),
    };
    match raw {
        // Con red activa la caché ARP nunca está vacía (al menos está el router); en macOS vacía = censurada.
        Ok(raw) => NeighborsResult { restricted: platform() == "darwin" && raw.is_empty(), neighbors: to_neighbors(raw), error: None },
        Err(error) => NeighborsResult { neighbors: Vec::new(), restricted: false, error: Some(error) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route(destination: &str, gateway: Option<&str>, interface: &str, metric: Option<i64>, flags: Option<&str>, is_default: bool) -> RouteEntry {
        RouteEntry {
            destination: destination.into(),
            gateway: gateway.map(Into::into),
            interface_name: Some(interface.into()),
            metric,
            flags: flags.map(Into::into),
            is_default,
        }
    }

    #[test]
    fn rutas_de_macos() {
        let output = "Routing tables\n\nInternet:\nDestination        Gateway            Flags               Netif Expire\n\
default            192.168.1.1        UGScg                 en0\n\
default            10.8.0.1           UGScIg              utun4\n\
127                127.0.0.1          UCS                   lo0\n\
169.254            link#5             UCS                   en0      !\n\
192.168.1          link#5             UCS                   en0      !\n\
192.168.1.1/32     link#5             UCS                   en0      !\n\
192.168.1.1        64:9c:f3:00:00:01  UHLWIir               en0   1181\n\
224.0.0/4          link#5             UmCS                  en0      !\n";
        let routes = parse_darwin_routes(output);
        let destinations: Vec<&str> = routes.iter().map(|r| r.destination.as_str()).collect();
        assert_eq!(destinations, ["default", "default", "127.0.0.0/8", "169.254.0.0/16", "192.168.1.0/24", "192.168.1.1/32", "224.0.0.0/4"]);
        assert_eq!(routes[3].gateway, None);
        assert_eq!(pick_default_gateway(&routes), GatewayInfo { address: Some("192.168.1.1".into()), interface_name: Some("en0".into()) });
    }

    #[test]
    fn rutas_de_linux() {
        let content = "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n\
eth0\t00000000\t0101A8C0\t0003\t0\t0\t100\t00000000\t0\t0\t0\n\
eth0\t0001A8C0\t00000000\t0001\t0\t0\t100\t00FFFFFF\t0\t0\t0\n\
docker0\t000011AC\t00000000\t0001\t0\t0\t0\t0000FFFF\t0\t0\t0\n";
        let routes = parse_linux_routes(content);
        assert_eq!(routes[0], route("default", Some("192.168.1.1"), "eth0", Some(100), Some("UG"), true));
        assert_eq!(routes[1].destination, "192.168.1.0/24");
        assert_eq!(routes[2].destination, "172.17.0.0/16");
    }

    #[test]
    fn rutas_de_windows() {
        let output = "IPv4 Route Table\r\n===========================================================================\r\nActive Routes:\r\nNetwork Destination        Netmask          Gateway       Interface  Metric\r\n          0.0.0.0          0.0.0.0      192.168.1.1    192.168.1.50     25\r\n      192.168.1.0    255.255.255.0         On-link     192.168.1.50    281\r\n     192.168.1.50  255.255.255.255         On-link     192.168.1.50    281\r\n";
        let names = HashMap::from([("192.168.1.50".to_string(), "Wi-Fi".to_string())]);
        let routes = parse_windows_routes(output, &names);
        assert_eq!(routes[0], route("default", Some("192.168.1.1"), "Wi-Fi", Some(25), None, true));
        assert_eq!(routes[1].destination, "192.168.1.0/24");
        assert_eq!(routes[1].gateway, None);
        assert_eq!(routes[2].destination, "192.168.1.50");
    }

    #[test]
    fn vecinos() {
        let darwin = "? (192.168.1.10) at a4:91:b1:0:1:2 on en0 ifscope [ethernet]\n? (192.168.1.2) at (incomplete) on en0 ifscope [ethernet]\n? (192.168.1.1) at 64:9c:f3:d1:1d:90 on en0 ifscope permanent [ethernet]\n? (224.0.0.251) at 1:0:5e:0:0:fb on en0 ifscope permanent [ethernet]\n";
        let neighbors = to_neighbors(parse_darwin_neighbors(darwin));
        let summary: Vec<(&str, &str, &str)> = neighbors.iter().map(|n| (n.address.as_str(), n.mac.as_str(), n.state)).collect();
        assert_eq!(summary, [("192.168.1.1", "64:9c:f3:d1:1d:90", "static"), ("192.168.1.10", "a4:91:b1:00:01:02", "dynamic")]);

        let linux = "IP address       HW type     Flags       HW address            Mask     Device\n192.168.1.1      0x1         0x2         64:9c:f3:d1:1d:90     *        eth0\n192.168.1.5      0x1         0x6         aa:bb:cc:00:11:22     *        eth0\n";
        let raw = parse_linux_neighbors(linux);
        assert_eq!((raw[0].is_static, raw[1].is_static), (false, true));

        let windows = "\r\nInterface: 192.168.1.50 --- 0xb\r\n  Internet Address      Physical Address      Type\r\n  192.168.1.1           64-9c-f3-d1-1d-90     dynamic\r\n  192.168.1.255         ff-ff-ff-ff-ff-ff     static\r\n";
        let names = HashMap::from([("192.168.1.50".to_string(), "Wi-Fi".to_string())]);
        let neighbors = to_neighbors(parse_windows_neighbors(windows, &names));
        assert_eq!(neighbors.len(), 1);
        assert_eq!(neighbors[0].interface_name.as_deref(), Some("Wi-Fi"));
    }
}
