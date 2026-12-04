use std::{
    cmp::Ordering,
    collections::HashMap,
    net::IpAddr,
    sync::LazyLock,
};

use network_interface::{Addr, NetworkInterfaceConfig};
use regex::Regex;
use serde::Serialize;

use super::addr::{REDACTED_MAC, classify_ip, compute_ipv4_subnet, mac_kind_of, normalize_mac};
use super::{platform, run_command};

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct InterfaceAddress {
    family: &'static str,
    pub address: String,
    netmask: String,
    prefix_length: Option<u32>,
    kind: &'static str,
    subnet: Option<super::addr::Ipv4Subnet>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct NetworkInterfaceInfo {
    pub name: String,
    label: Option<String>,
    kind: &'static str,
    mac: Option<String>,
    mac_kind: Option<&'static str>,
    mac_hidden: bool,
    hardware_mac: Option<String>,
    is_primary: bool,
    mtu: Option<u64>,
    rx_bytes: Option<u64>,
    tx_bytes: Option<u64>,
    pub addresses: Vec<InterfaceAddress>,
}

/// Datos que la lista de interfaces no trae y se sacan de herramientas propias de cada SO.
#[derive(Default, Debug, PartialEq)]
struct Extras {
    label: Option<String>,
    hardware_mac: Option<String>,
    kind_hint: Option<&'static str>,
    mtu: Option<u64>,
    rx_bytes: Option<u64>,
    tx_bytes: Option<u64>,
}

// Heurísticas por nombre. En macOS, utun0-3 existen siempre (iCloud, Continuidad) y solo tienen IPv6
// link-local: el frontend los descarta al decidir si hay una VPN activa.
static VPN_NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(utun|tun|tap|wg|ppp|ipsec|gpd|zt|tailscale|nordlynx)|openvpn|wireguard|zerotier|vpn").unwrap()
});
static VIRTUAL_NAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(docker|br-|veth|virbr|vmnet|vboxnet|bridge|awdl|llw|anpi|ap\d|gif|stf|nan\d|lxc|lxd|cni|flannel|cali)|vethernet|virtualbox|vmware|hyper-v|wsl").unwrap()
});
static WIFI_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(wl|wlan|wifi|ath)|wi-?fi|wireless|wlan").unwrap());
static ETHERNET_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(en|eth|em)\d|^en[ops]\d|ethernet").unwrap());
static LOOPBACK_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^lo\d*$|(?i)loopback").unwrap());

const KIND_ORDER: [&str; 6] = ["ethernet", "wifi", "vpn", "other", "virtual", "loopback"];

fn guess_kind(name: &str, internal: bool, hint: Option<&'static str>) -> &'static str {
    if internal || LOOPBACK_NAME.is_match(name) {
        return "loopback";
    }
    if VPN_NAME.is_match(name) {
        return "vpn";
    }
    if let Some(hint) = hint {
        return hint;
    }
    if VIRTUAL_NAME.is_match(name) {
        "virtual"
    } else if WIFI_NAME.is_match(name) {
        "wifi"
    } else if ETHERNET_NAME.is_match(name) {
        "ethernet"
    } else {
        "other"
    }
}

fn hardware_port_kind(label: &str) -> Option<&'static str> {
    let label = label.to_lowercase();
    if label.contains("wi-fi") || label.contains("wifi") || label.contains("airport") || label.contains("wireless") {
        Some("wifi")
    } else if label.contains("bridge") {
        Some("virtual")
    } else if label.contains("ethernet") || label.split(|c: char| !c.is_alphanumeric()).any(|word| word == "lan") {
        Some("ethernet")
    } else {
        None
    }
}

static HARDWARE_PORT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"Hardware Port: (.+)\r?\nDevice: (\S+)(?:\r?\nEthernet Address: (\S+))?").unwrap()
});

/// `networksetup -listallhardwareports` + `netstat -ib`.
fn parse_darwin_extras(hardware_ports: &str, stats: &str) -> HashMap<String, Extras> {
    let mut extras = HashMap::new();
    // networksetup lee la MAC de fábrica vía SystemConfiguration, que macOS no censura sin el permiso de "Red local".
    for caps in HARDWARE_PORT.captures_iter(hardware_ports) {
        let label = caps[1].trim().to_string();
        extras.insert(
            caps[2].to_string(),
            Extras {
                kind_hint: hardware_port_kind(&label),
                hardware_mac: caps.get(3).and_then(|mac| normalize_mac(mac.as_str())),
                label: Some(label),
                ..Default::default()
            },
        );
    }
    // Una fila <Link#N> por interfaz con los totales. La columna Address puede venir vacía (lo0, utun),
    // así que los contadores se leen desde la derecha: ... Ipkts Ierrs Ibytes Opkts Oerrs Obytes Coll
    for line in stats.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 10 || !cols[2].starts_with("<Link#") {
            continue;
        }
        let n = cols.len();
        let entry: &mut Extras = extras.entry(cols[0].trim_end_matches('*').to_string()).or_default(); // "*" = interfaz caída
        entry.mtu = cols[1].parse().ok();
        entry.rx_bytes = cols[n - 5].parse().ok();
        entry.tx_bytes = cols[n - 2].parse().ok();
    }
    extras
}

fn read_number(path: &str) -> Option<u64> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

fn linux_extras(names: &[String]) -> HashMap<String, Extras> {
    names
        .iter()
        .map(|name| {
            let base = format!("/sys/class/net/{name}");
            // Sin "device" en sysfs no hay hardware detrás: bridge, veth, docker, tun...
            let kind_hint = if std::path::Path::new(&format!("{base}/wireless")).exists() {
                Some("wifi")
            } else if std::path::Path::new(&format!("{base}/device")).exists() {
                None
            } else {
                Some("virtual")
            };
            let extras = Extras {
                mtu: read_number(&format!("{base}/mtu")),
                rx_bytes: read_number(&format!("{base}/statistics/rx_bytes")),
                tx_bytes: read_number(&format!("{base}/statistics/tx_bytes")),
                kind_hint,
                ..Default::default()
            };
            (name.clone(), extras)
        })
        .collect()
}

static NETSH_ROW: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*(\d+)\s+\d+\s+(\d+)\s+(\d+)\s+(.+?)\s*$").unwrap());

/// `netsh interface ipv4 show subinterfaces`. Columnas: MTU MediaSenseState BytesIn BytesOut Interface
/// (encabezados traducidos, datos no).
fn parse_windows_extras(output: &str) -> HashMap<String, Extras> {
    output
        .lines()
        .filter_map(|line| NETSH_ROW.captures(line))
        .map(|caps| {
            let mtu: u64 = caps[1].parse().unwrap_or(u64::MAX);
            let extras = Extras {
                mtu: (mtu <= 65535).then_some(mtu), // el loopback reporta 4294967295
                rx_bytes: caps[2].parse().ok(),
                tx_bytes: caps[3].parse().ok(),
                ..Default::default()
            };
            (caps[4].to_string(), extras)
        })
        .collect()
}

async fn collect_extras(names: &[String]) -> HashMap<String, Extras> {
    match platform() {
        "darwin" => {
            let (ports, stats) = tokio::join!(
                run_command("networksetup", &["-listallhardwareports"], false),
                run_command("netstat", &["-ib"], false)
            );
            parse_darwin_extras(&ports.unwrap_or_default(), &stats.unwrap_or_default())
        }
        "linux" => linux_extras(names),
        "win32" => {
            let output = run_command("netsh", &["interface", "ipv4", "show", "subinterfaces"], false).await;
            parse_windows_extras(&output.unwrap_or_default())
        }
        _ => HashMap::new(),
    }
}

struct RawInterface {
    name: String,
    mac: Option<String>,
    internal: bool,
    addresses: Vec<Addr>,
}

/// Lo mismo que `os.networkInterfaces()`: una entrada por interfaz con todas sus direcciones.
fn raw_interfaces() -> Vec<RawInterface> {
    let mut list: Vec<RawInterface> = Vec::new();
    for entry in network_interface::NetworkInterface::show().unwrap_or_default() {
        match list.iter_mut().find(|raw| raw.name == entry.name) {
            Some(raw) => {
                raw.addresses.extend(entry.addr);
                raw.internal |= entry.internal;
                raw.mac = raw.mac.take().or(entry.mac_addr);
            }
            None => list.push(RawInterface {
                name: entry.name,
                mac: entry.mac_addr,
                internal: entry.internal,
                addresses: entry.addr,
            }),
        }
    }
    // getifaddrs también trae las que no tienen IP (gif0, stf0...); Node las omitía.
    list.retain(|raw| !raw.addresses.is_empty());
    list
}

fn to_interface_address(address: &Addr) -> InterfaceAddress {
    let (family, ip, netmask, prefix) = match address {
        Addr::V4(v4) => ("IPv4", IpAddr::V4(v4.ip), v4.netmask.map(|m| m.to_string()), v4.netmask.map(|m| u32::from(m).leading_ones())),
        Addr::V6(v6) => ("IPv6", IpAddr::V6(v6.ip), v6.netmask.map(|m| m.to_string()), v6.netmask.map(|m| u128::from(m).leading_ones())),
    };
    let ip = ip.to_string();
    InterfaceAddress {
        family,
        netmask: netmask.unwrap_or_default(),
        prefix_length: prefix,
        kind: classify_ip(&ip),
        subnet: match (family, prefix) {
            ("IPv4", Some(prefix)) => compute_ipv4_subnet(&ip, prefix),
            _ => None,
        },
        address: ip,
    }
}

/// Orden "natural" como `localeCompare(..., { numeric: true })`: en2 antes que en10.
fn natural_cmp(a: &str, b: &str) -> Ordering {
    let chunks = |s: &str| -> Vec<(bool, String)> {
        let mut out: Vec<(bool, String)> = Vec::new();
        for c in s.chars() {
            let digit = c.is_ascii_digit();
            match out.last_mut() {
                Some((was_digit, chunk)) if *was_digit == digit => chunk.push(c),
                _ => out.push((digit, c.to_string())),
            }
        }
        out
    };
    for (x, y) in chunks(a).iter().zip(chunks(b).iter()) {
        let ordering = match (x, y) {
            ((true, x), (true, y)) => x.parse::<u64>().unwrap_or(0).cmp(&y.parse::<u64>().unwrap_or(0)),
            ((_, x), (_, y)) => x.to_lowercase().cmp(&y.to_lowercase()),
        };
        if ordering != Ordering::Equal {
            return ordering;
        }
    }
    a.len().cmp(&b.len())
}

pub async fn collect_interfaces(primary: Option<&str>) -> Vec<NetworkInterfaceInfo> {
    let raw = raw_interfaces();
    let names: Vec<String> = raw.iter().map(|r| r.name.clone()).collect();
    let mut extras = collect_extras(&names).await;

    let mut interfaces: Vec<NetworkInterfaceInfo> = raw
        .into_iter()
        .map(|raw| {
            let extra = extras.remove(&raw.name).unwrap_or_default();
            let raw_mac = raw.mac.as_deref().and_then(normalize_mac);
            let mac_hidden = platform() == "darwin" && raw_mac.as_deref() == Some(REDACTED_MAC);
            let mac = if mac_hidden { None } else { raw_mac };
            NetworkInterfaceInfo {
                kind: guess_kind(&raw.name, raw.internal, extra.kind_hint),
                mac_kind: mac.as_deref().map(mac_kind_of),
                mac,
                mac_hidden,
                label: extra.label,
                hardware_mac: extra.hardware_mac,
                is_primary: Some(raw.name.as_str()) == primary,
                mtu: extra.mtu,
                rx_bytes: extra.rx_bytes,
                tx_bytes: extra.tx_bytes,
                addresses: raw.addresses.iter().map(to_interface_address).collect(),
                name: raw.name,
            }
        })
        .collect();

    let kind_rank = |kind: &str| KIND_ORDER.iter().position(|k| *k == kind).unwrap_or(KIND_ORDER.len());
    interfaces.sort_by(|a, b| {
        b.is_primary
            .cmp(&a.is_primary)
            .then(kind_rank(a.kind).cmp(&kind_rank(b.kind)))
            .then_with(|| natural_cmp(&a.name, &b.name))
    });
    interfaces
}

/// (interfaz, IPv4) de las interfaces que no son loopback, en el orden del SO.
pub fn external_ipv4_addresses() -> Vec<(String, String)> {
    raw_interfaces()
        .into_iter()
        .filter(|raw| !raw.internal)
        .flat_map(|raw| {
            raw.addresses
                .iter()
                .filter_map(|addr| match addr {
                    Addr::V4(v4) if !v4.ip.is_loopback() => Some((raw.name.clone(), v4.ip.to_string())),
                    _ => None,
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// IP → nombre de interfaz; Windows identifica las interfaces por IP en `route print` y `arp -a`.
pub fn interface_names_by_ip() -> HashMap<String, String> {
    raw_interfaces()
        .into_iter()
        .flat_map(|raw| {
            raw.addresses
                .iter()
                .map(|addr| match addr {
                    Addr::V4(v4) => v4.ip.to_string(),
                    Addr::V6(v6) => v6.ip.to_string(),
                })
                .map(|ip| (ip, raw.name.clone()))
                .collect::<Vec<_>>()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extras_de_macos() {
        let ports = "\nHardware Port: Wi-Fi\nDevice: en0\nEthernet Address: 3c:22:fb:0a:0b:0c\n\nHardware Port: Thunderbolt Bridge\nDevice: bridge0\nEthernet Address: 36:1:2:3:4:5\n";
        let stats = "Name       Mtu   Network       Address            Ipkts Ierrs     Ibytes    Opkts Oerrs     Obytes  Coll\n\
lo0        16384 <Link#1>                         48909     0  101254470    48909     0  101254470     0\n\
lo0        16384 127           localhost          48909     -  101254470    48909     -  101254470     -\n\
en0        1500  <Link#11>   3c:22:fb:0a:0b:0c  900000     0  812345678   400000     0   98765432     0\n\
gif0*      1280  <Link#2>                             0     0          0        0     0          0     0\n";
        let extras = parse_darwin_extras(ports, stats);
        let en0 = &extras["en0"];
        assert_eq!(en0.label.as_deref(), Some("Wi-Fi"));
        assert_eq!(en0.kind_hint, Some("wifi"));
        assert_eq!(en0.hardware_mac.as_deref(), Some("3c:22:fb:0a:0b:0c"));
        assert_eq!((en0.mtu, en0.rx_bytes, en0.tx_bytes), (Some(1500), Some(812345678), Some(98765432)));
        assert_eq!(extras["lo0"].rx_bytes, Some(101254470));
        assert_eq!(extras["gif0"].mtu, Some(1280));
        assert_eq!(extras["bridge0"].kind_hint, Some("virtual"));
    }

    #[test]
    fn extras_de_windows() {
        let output = "\r\n   MTU  MediaSenseState   Bytes In  Bytes Out  Interface\r\n------  ---------------  ---------  ---------  -------------\r\n4294967295                1          0      12345  Loopback Pseudo-Interface 1\r\n  1500                1  987654321   12345678  Wi-Fi\r\n";
        let extras = parse_windows_extras(output);
        assert_eq!(extras["Wi-Fi"], Extras { mtu: Some(1500), rx_bytes: Some(987654321), tx_bytes: Some(12345678), ..Default::default() });
        assert_eq!(extras["Loopback Pseudo-Interface 1"].mtu, None);
    }

    #[test]
    fn tipo_por_nombre() {
        assert_eq!(guess_kind("lo0", false, None), "loopback");
        assert_eq!(guess_kind("utun3", false, Some("wifi")), "vpn");
        assert_eq!(guess_kind("en0", false, Some("wifi")), "wifi");
        assert_eq!(guess_kind("docker0", false, None), "virtual");
        assert_eq!(guess_kind("wlp2s0", false, None), "wifi");
        assert_eq!(guess_kind("enp3s0", false, None), "ethernet");
        assert_eq!(natural_cmp("en2", "en10"), Ordering::Less);
    }
}
