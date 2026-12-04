use std::{collections::HashMap, sync::LazyLock};

use regex::Regex;
use serde::Serialize;

use super::addr::{service_for_port, socket_exposure};
use super::{platform, run_command};

#[derive(Debug, PartialEq)]
struct RawSocket {
    protocol: &'static str,
    address: String,
    port: u16,
    pid: Option<u32>,
    process: Option<String>,
    user: Option<String>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ListeningSocket {
    protocol: &'static str,
    /// "*" cuando escucha en todas las interfaces (0.0.0.0 / ::).
    address: String,
    port: u16,
    exposure: &'static str,
    process: Option<String>,
    /// Varios PIDs cuando un servicio comparte el socket entre workers (Apache, Nginx...).
    pids: Vec<u32>,
    user: Option<String>,
    service: Option<&'static str>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ListeningPortsResult {
    sockets: Vec<ListeningSocket>,
    /// La app no corre como root/admin y pueden faltar sockets o procesos de otros usuarios.
    partial: bool,
    error: Option<String>,
}

/// "127.0.0.1:631", "[::1]:5432", "*:80", "127.0.0.53%lo:53" → host + puerto. None si no hay puerto ("*:*").
fn split_host_port(value: &str) -> Option<(String, u16)> {
    let (host, port) = value.rsplit_once(':')?;
    let port: u16 = port.parse().ok().filter(|p| *p > 0)?;
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let host = host.split('%').next().unwrap_or(host);
    // Todas las variantes de "cualquier interfaz" (IPv4, IPv6, lsof) se unifican en "*".
    let host = if matches!(host, "*" | "0.0.0.0" | "::" | "::0") { "*" } else { host };
    Some((host.to_string(), port))
}

/// `lsof -F pcLPn`: un campo por línea con prefijo: p=pid, c=comando, L=usuario, f=descriptor, P=protocolo, n=dirección.
fn parse_lsof(output: &str) -> Vec<RawSocket> {
    let mut sockets = Vec::new();
    let (mut pid, mut command, mut user, mut protocol) = (None, None, None, None);
    for line in output.lines() {
        let Some(tag) = line.chars().next() else { continue };
        let value = &line[tag.len_utf8()..];
        match tag {
            'p' => {
                pid = value.parse().ok();
                command = None;
                user = None;
            }
            'c' => command = Some(value.to_string()),
            'L' => user = Some(value.to_string()),
            'f' => protocol = None,
            'P' => protocol = match value {
                "TCP" => Some("TCP"),
                "UDP" => Some("UDP"),
                _ => None,
            },
            // Sin -a, lsof combina los -i con OR: TCP en LISTEN + todos los UDP; los conectados ("->") se descartan.
            'n' if !value.contains("->") => {
                if let (Some(protocol), Some((address, port))) = (protocol, split_host_port(value)) {
                    sockets.push(RawSocket { protocol, address, port, pid, process: command.clone(), user: user.clone() });
                }
            }
            _ => {}
        }
    }
    sockets
}

static SS_OWNER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"\("([^"]+)",pid=(\d+)"#).unwrap());

/// `ss -tulnp`. Columnas: Netid State Recv-Q Send-Q Local Peer Process. Sin root, "Process" solo trae los del usuario.
fn parse_ss(output: &str) -> Vec<RawSocket> {
    let mut sockets = Vec::new();
    for line in output.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        let protocol = match cols.first() {
            Some(&"tcp") => "TCP",
            Some(&"udp") => "UDP",
            _ => continue,
        };
        let Some((address, port)) = cols.get(4).and_then(|local| split_host_port(local)) else { continue };
        // users:(("nginx",pid=1201,fd=6),("nginx",pid=1200,fd=6)) → un socket compartido por varios procesos.
        let owners: Vec<(String, Option<u32>)> =
            SS_OWNER.captures_iter(line).map(|caps| (caps[1].to_string(), caps[2].parse().ok())).collect();
        if owners.is_empty() {
            sockets.push(RawSocket { protocol, address: address.clone(), port, pid: None, process: None, user: None });
        }
        for (process, pid) in owners {
            sockets.push(RawSocket { protocol, address: address.clone(), port, pid, process: Some(process), user: None });
        }
    }
    sockets
}

static TASKLIST_ROW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^"([^"]*)","(\d+)""#).unwrap());

/// `netstat -ano` + `tasklist /fo csv /nh` para el nombre de cada PID.
fn parse_windows_sockets(netstat: &str, tasklist: &str) -> Vec<RawSocket> {
    let names: HashMap<u32, String> = tasklist
        .lines()
        .filter_map(|line| TASKLIST_ROW.captures(line))
        .filter_map(|caps| Some((caps[2].parse().ok()?, caps[1].to_string())))
        .collect();
    let mut sockets = Vec::new();
    for line in netstat.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        let protocol = match cols.first() {
            Some(&"TCP") => "TCP",
            Some(&"UDP") => "UDP",
            _ => continue,
        };
        if cols.len() < 4 {
            continue;
        }
        // La columna de estado ("LISTENING") viene traducida según el idioma de Windows, así que la escucha
        // se detecta por la dirección remota vacía: 0.0.0.0:0 / [::]:0 en TCP y *:* en UDP.
        let listening = if protocol == "TCP" { matches!(cols[2], "0.0.0.0:0" | "[::]:0") } else { cols[2] == "*:*" };
        let Some((address, port)) = listening.then(|| split_host_port(cols[1])).flatten() else { continue };
        let pid: Option<u32> = cols[cols.len() - 1].parse().ok();
        let process = pid.and_then(|pid| names.get(&pid).cloned());
        sockets.push(RawSocket { protocol, address, port, pid, process, user: None });
    }
    sockets
}

/// Une IPv4/IPv6 del mismo servicio y los workers que comparten socket (httpd, nginx...) en una sola fila.
fn group_sockets(raw: Vec<RawSocket>) -> Vec<ListeningSocket> {
    let mut groups: Vec<ListeningSocket> = Vec::new();
    for socket in raw {
        let existing = groups.iter_mut().find(|g| {
            g.protocol == socket.protocol && g.address == socket.address && g.port == socket.port && g.process == socket.process
        });
        if let Some(group) = existing {
            if let Some(pid) = socket.pid.filter(|pid| !group.pids.contains(pid)) {
                group.pids.push(pid);
            }
            continue;
        }
        groups.push(ListeningSocket {
            exposure: socket_exposure(&socket.address),
            service: service_for_port(socket.port),
            pids: socket.pid.into_iter().collect(),
            protocol: socket.protocol,
            address: socket.address,
            port: socket.port,
            process: socket.process,
            user: socket.user,
        });
    }
    groups.sort_by(|a, b| a.protocol.cmp(b.protocol).then(a.port.cmp(&b.port)).then_with(|| a.address.cmp(&b.address)));
    groups
}

#[cfg(unix)]
fn is_root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

#[cfg(not(unix))]
fn is_root() -> bool {
    false
}

pub async fn collect_listening_ports() -> ListeningPortsResult {
    // En Windows netstat -ano ve todos los PIDs sin elevar; en macOS/Linux sin root faltan los de otros usuarios.
    let partial = platform() != "win32" && !is_root();
    let raw = match platform() {
        "win32" => {
            let (netstat, tasklist) = tokio::join!(
                run_command("netstat", &["-ano"], false),
                run_command("tasklist", &["/fo", "csv", "/nh"], false)
            );
            netstat.map(|netstat| parse_windows_sockets(&netstat, &tasklist.unwrap_or_default()))
        }
        "linux" => run_command("ss", &["-tulnp"], false).await.map(|output| parse_ss(&output)),
        _ => run_command("lsof", &["-nP", "-iTCP", "-sTCP:LISTEN", "-iUDP", "-F", "pcLPn"], true)
            .await
            .map(|output| parse_lsof(&output)),
    };
    match raw {
        Ok(raw) => ListeningPortsResult { sockets: group_sockets(raw), partial, error: None },
        Err(error) => ListeningPortsResult { sockets: Vec::new(), partial, error: Some(error) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary(sockets: &[ListeningSocket]) -> Vec<String> {
        sockets.iter().map(|s| format!("{} {}:{} {:?} {:?} {}", s.protocol, s.address, s.port, s.process, s.pids, s.exposure)).collect()
    }

    #[test]
    fn host_y_puerto() {
        assert_eq!(split_host_port("[::1]:5432"), Some(("::1".into(), 5432)));
        assert_eq!(split_host_port("127.0.0.53%lo:53"), Some(("127.0.0.53".into(), 53)));
        assert_eq!(split_host_port("0.0.0.0:80"), Some(("*".into(), 80)));
        assert_eq!(split_host_port("*:*"), None);
    }

    #[test]
    fn lsof_de_macos() {
        let output = "p609\ncControlCenter\nLmarcos\nf9\nPTCP\nn*:7000\nf10\nPTCP\nn[::]:7000\np700\ncpostgres\nLmarcos\nf5\nPTCP\nn127.0.0.1:5432\nf6\nPUDP\nn127.0.0.1:50000->127.0.0.1:50001\n";
        let sockets = group_sockets(parse_lsof(output));
        assert_eq!(summary(&sockets), [
            "TCP 127.0.0.1:5432 Some(\"postgres\") [700] loopback",
            "TCP *:7000 Some(\"ControlCenter\") [609] all",
        ]);
        assert_eq!(sockets[1].user.as_deref(), Some("marcos"));
    }

    #[test]
    fn ss_de_linux() {
        let output = "Netid State  Recv-Q Send-Q Local Address:Port Peer Address:Port Process\n\
udp   UNCONN 0      0      127.0.0.53%lo:53        0.0.0.0:*\n\
tcp   LISTEN 0      511          0.0.0.0:80        0.0.0.0:*    users:((\"nginx\",pid=1201,fd=6),(\"nginx\",pid=1200,fd=6))\n\
tcp   LISTEN 0      511             [::]:80           [::]:*    users:((\"nginx\",pid=1201,fd=7))\n";
        assert_eq!(summary(&group_sockets(parse_ss(output))), [
            "TCP *:80 Some(\"nginx\") [1201, 1200] all",
            "UDP 127.0.0.53:53 None [] loopback",
        ]);
    }

    #[test]
    fn netstat_de_windows() {
        let netstat = "\r\nActive Connections\r\n\r\n  Proto  Local Address          Foreign Address        State           PID\r\n  TCP    0.0.0.0:135            0.0.0.0:0              LISTENING       1044\r\n  TCP    192.168.1.50:50123     142.250.0.1:443        ESTABLISHED     8800\r\n  TCP    [::]:445               [::]:0                 LISTENING       4\r\n  UDP    0.0.0.0:5353           *:*                                    2300\r\n";
        let tasklist = "\"svchost.exe\",\"1044\",\"Services\",\"0\",\"12,345 K\"\r\n\"System\",\"4\",\"Services\",\"0\",\"144 K\"\r\n";
        assert_eq!(summary(&group_sockets(parse_windows_sockets(netstat, tasklist))), [
            "TCP *:135 Some(\"svchost.exe\") [1044] all",
            "TCP *:445 Some(\"System\") [4] all",
            "UDP *:5353 None [2300] all",
        ]);
    }
}
