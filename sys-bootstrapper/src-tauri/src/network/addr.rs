//! Port de las utilidades de direcciones de src/shared/network.ts que también necesita el backend.

use std::net::Ipv4Addr;

use serde::Serialize;

pub fn ipv4_to_int(address: &str) -> Option<u32> {
    let parts: Vec<&str> = address.split('.').collect();
    if parts.len() != 4 {
        return None;
    }
    let mut value = 0u32;
    for part in parts {
        if part.is_empty() || part.len() > 3 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let octet: u32 = part.parse().ok()?;
        if octet > 255 {
            return None;
        }
        value = (value << 8) | octet;
    }
    Some(value)
}

pub fn int_to_ipv4(value: u32) -> String {
    Ipv4Addr::from(value).to_string()
}

fn prefix_mask(prefix: u32) -> u32 {
    u32::MAX.checked_shl(32 - prefix).unwrap_or(0)
}

/// 255.255.255.0 → 24. None si la máscara no es contigua.
pub fn ipv4_mask_to_prefix(mask: &str) -> Option<u32> {
    let value = ipv4_to_int(mask)?;
    let prefix = value.leading_ones();
    (value == prefix_mask(prefix)).then_some(prefix)
}

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Ipv4Subnet {
    pub network: String,
    pub broadcast: String,
    pub first_host: String,
    pub last_host: String,
    pub host_count: u64,
}

pub fn compute_ipv4_subnet(address: &str, prefix: u32) -> Option<Ipv4Subnet> {
    let ip = ipv4_to_int(address)?;
    if prefix > 32 {
        return None;
    }
    let mask = prefix_mask(prefix);
    let network = ip & mask;
    let broadcast = network | !mask;
    // /31 (RFC 3021, enlaces punto a punto) y /32 no reservan dirección de red ni broadcast.
    let point_to_point = prefix >= 31;
    let size = 1u64 << (32 - prefix);
    Some(Ipv4Subnet {
        network: format!("{}/{prefix}", int_to_ipv4(network)),
        broadcast: int_to_ipv4(broadcast),
        first_host: int_to_ipv4(if point_to_point { network } else { network + 1 }),
        last_host: int_to_ipv4(if point_to_point { broadcast } else { broadcast - 1 }),
        host_count: if point_to_point { size } else { size - 2 },
    })
}

/// Rangos relevantes para detectar CG-NAT/VPN: 100.64/10 es el de CG-NAT (RFC 6598), 169.254/16 el de APIPA.
pub fn classify_ipv4(address: Option<&str>) -> &'static str {
    let Some(value) = address.and_then(ipv4_to_int) else { return "unknown" };
    let [a, b, _, _] = value.to_be_bytes();
    match (a, b) {
        (127, _) => "loopback",
        (169, 254) => "link-local",
        (100, 64..=127) => "cgnat",
        (10, _) | (172, 16..=31) | (192, 168) => "private",
        _ => "public",
    }
}

/// fe80::/10 link-local, fc00::/7 ULA (equivalente a los rangos privados), 2000::/3 global.
pub fn classify_ipv6(address: &str) -> &'static str {
    let lower = address.to_lowercase();
    let bare = lower.split('%').next().unwrap_or("");
    if bare == "::1" {
        return "loopback";
    }
    if let Some(v4) = bare.strip_prefix("::ffff:") {
        return classify_ipv4(Some(v4));
    }
    let first = bare.split(':').next().filter(|group| !group.is_empty()).unwrap_or("0");
    let Ok(first) = u32::from_str_radix(first, 16) else { return "unknown" };
    if first & 0xffc0 == 0xfe80 {
        "link-local"
    } else if first & 0xfe00 == 0xfc00 {
        "private"
    } else if first & 0xe000 == 0x2000 {
        "public"
    } else {
        "unknown"
    }
}

pub fn classify_ip(address: &str) -> &'static str {
    if address.contains(':') { classify_ipv6(address) } else { classify_ipv4(Some(address)) }
}

/// MAC que macOS devuelve en lugar de la real a las apps sin permiso de "Red local".
pub const REDACTED_MAC: &str = "02:00:00:00:00:00";

/// Normaliza a xx:xx:xx:xx:xx:xx (macOS imprime "1:0:5e:0:0:fb", Windows usa guiones).
pub fn normalize_mac(mac: &str) -> Option<String> {
    let lower = mac.trim().to_lowercase();
    let parts: Vec<&str> = lower.split([':', '-']).collect();
    if parts.len() != 6 || parts.iter().any(|p| p.is_empty() || p.len() > 2 || !p.bytes().all(|b| b.is_ascii_hexdigit())) {
        return None;
    }
    let normalized = parts.iter().map(|p| format!("{p:0>2}")).collect::<Vec<_>>().join(":");
    (normalized != "00:00:00:00:00:00").then_some(normalized)
}

pub fn mac_kind_of(mac: &str) -> &'static str {
    if mac == "ff:ff:ff:ff:ff:ff" {
        return "broadcast";
    }
    let first = u8::from_str_radix(mac.get(..2).unwrap_or("0"), 16).unwrap_or(0);
    if first & 1 != 0 {
        "multicast"
    } else if first & 2 != 0 {
        "local"
    } else {
        "universal"
    }
}

pub fn socket_exposure(address: &str) -> &'static str {
    if address == "*" {
        "all"
    } else if classify_ip(address) == "loopback" {
        "loopback"
    } else {
        "specific"
    }
}

pub fn service_for_port(port: u16) -> Option<&'static str> {
    Some(match port {
        20 => "FTP-data",
        21 => "FTP",
        22 => "SSH",
        23 => "Telnet",
        25 => "SMTP",
        53 => "DNS",
        67 | 68 => "DHCP",
        69 => "TFTP",
        80 => "HTTP",
        88 => "Kerberos",
        110 => "POP3",
        111 => "RPCbind",
        123 => "NTP",
        135 => "MS-RPC",
        137 | 138 => "NetBIOS",
        139 => "NetBIOS/SMB",
        143 => "IMAP",
        161 => "SNMP",
        389 => "LDAP",
        443 => "HTTPS",
        445 => "SMB",
        465 => "SMTPS",
        500 => "IKE (IPsec)",
        514 => "Syslog",
        548 => "AFP",
        587 => "SMTP submission",
        631 => "IPP/CUPS",
        636 => "LDAPS",
        853 => "DNS over TLS",
        873 => "rsync",
        993 => "IMAPS",
        995 => "POP3S",
        1080 => "SOCKS",
        1194 => "OpenVPN",
        1433 => "SQL Server",
        1521 => "Oracle",
        1883 => "MQTT",
        2049 => "NFS",
        2375 => "Docker",
        2376 => "Docker (TLS)",
        3000 => "Dev server",
        3306 => "MySQL",
        3389 => "RDP",
        4500 => "IPsec NAT-T",
        5000 => "AirPlay / Flask",
        5173 => "Vite",
        5353 => "mDNS",
        5432 => "PostgreSQL",
        5672 => "AMQP",
        5900 => "VNC",
        6379 => "Redis",
        6443 => "Kubernetes API",
        7000 => "AirPlay",
        8000 | 8080 => "HTTP-alt",
        8443 => "HTTPS-alt",
        9000 => "PHP-FPM",
        9090 => "Prometheus",
        9200 => "Elasticsearch",
        9418 => "Git",
        11211 => "Memcached",
        15672 => "RabbitMQ UI",
        27017 => "MongoDB",
        51820 => "WireGuard",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mascaras_y_subredes() {
        assert_eq!(ipv4_mask_to_prefix("255.255.255.0"), Some(24));
        assert_eq!(ipv4_mask_to_prefix("0.0.0.0"), Some(0));
        assert_eq!(ipv4_mask_to_prefix("255.255.255.255"), Some(32));
        assert_eq!(ipv4_mask_to_prefix("255.0.255.0"), None);
        let subnet = compute_ipv4_subnet("192.168.1.37", 24).unwrap();
        assert_eq!((subnet.network.as_str(), subnet.first_host.as_str(), subnet.host_count), ("192.168.1.0/24", "192.168.1.1", 254));
        assert_eq!(compute_ipv4_subnet("10.0.0.1", 31).unwrap().host_count, 2);
        assert_eq!(compute_ipv4_subnet("10.0.0.1", 0).unwrap().host_count, 4_294_967_294);
        assert_eq!(ipv4_to_int("256.1.1.1"), None);
    }

    #[test]
    fn clasificacion() {
        assert_eq!(classify_ipv4(Some("100.72.1.1")), "cgnat");
        assert_eq!(classify_ipv4(Some("172.20.0.1")), "private");
        assert_eq!(classify_ipv4(Some("8.8.8.8")), "public");
        assert_eq!(classify_ipv4(None), "unknown");
        assert_eq!(classify_ip("fe80::1%en0"), "link-local");
        assert_eq!(classify_ip("fd00::1"), "private");
        assert_eq!(classify_ip("2800:150::1"), "public");
        assert_eq!(classify_ip("::ffff:192.168.0.1"), "private");
    }

    #[test]
    fn macs() {
        assert_eq!(normalize_mac("1:0:5E:0:0:FB").as_deref(), Some("01:00:5e:00:00:fb"));
        assert_eq!(normalize_mac("a4-91-b1-00-01-02").as_deref(), Some("a4:91:b1:00:01:02"));
        assert_eq!(normalize_mac("00:00:00:00:00:00"), None);
        assert_eq!(normalize_mac("(incomplete)"), None);
        assert_eq!(mac_kind_of("01:00:5e:00:00:fb"), "multicast");
        assert_eq!(mac_kind_of("da:a1:19:00:00:01"), "local");
        assert_eq!(mac_kind_of("a4:91:b1:00:01:02"), "universal");
    }
}
