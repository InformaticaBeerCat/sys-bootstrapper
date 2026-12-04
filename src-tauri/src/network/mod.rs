//! Módulo de Red. Cada comando devuelve sus fallas dentro del resultado (campo `error`), nunca rechaza:
//! así lo esperaba el frontend desde Electron.

pub mod addr;
pub mod diagnostics;
pub mod interfaces;
pub mod overview;
pub mod ports;
pub mod public_ip;
pub mod report;
pub mod routes;
pub mod tls;

use std::{io, process::Stdio, time::Duration};

/// Nombre de plataforma como `process.platform` de Node, que es lo que traduce el frontend.
pub fn platform() -> &'static str {
    match std::env::consts::OS {
        "macos" => "darwin",
        "windows" => "win32",
        other => other,
    }
}

const COMMAND_TIMEOUT: Duration = Duration::from_secs(8);

/// Corre una herramienta del SO y devuelve su stdout.
/// `allow_exit_code`: devuelve stdout aunque salga con código ≠ 0 (lsof sale con 1 si un filtro no encuentra nada).
pub async fn run_command(file: &str, args: &[&str], allow_exit_code: bool) -> Result<String, String> {
    let mut command = tokio::process::Command::new(file);
    command.args(args).stdin(Stdio::null()).kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: sin consola que parpadee.
    #[cfg(not(windows))]
    {
        // Una app lanzada desde el Dock o el menú de escritorio no siempre hereda /usr/sbin y /sbin,
        // que es donde viven netstat, lsof, networksetup o ss según la distro.
        let inherited = std::env::var("PATH").unwrap_or_default();
        let path = [inherited.as_str(), "/usr/sbin", "/sbin", "/usr/bin", "/bin"]
            .into_iter()
            .filter(|dir| !dir.is_empty())
            .collect::<Vec<_>>()
            .join(":");
        // LC_ALL=C deja la salida en inglés y con formato estable, sin importar el idioma del SO.
        command.env("PATH", path).env("LC_ALL", "C").env("LANG", "C");
    }
    let output = tokio::time::timeout(COMMAND_TIMEOUT, command.output())
        .await
        .map_err(|_| format!("{file}: tiempo de espera agotado"))?
        .map_err(|e| format!("{file}: {e}"))?;
    if !output.status.success() && !allow_exit_code {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("{file} terminó con {}: {}", output.status, stderr.trim()));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Mensaje de un error con sus causas ("error sending request: operation timed out").
pub fn describe(error: &dyn std::error::Error) -> String {
    let mut message = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        message = format!("{message}: {cause}");
        source = cause.source();
    }
    message
}

/// Código de error con el nombre que usaba Node (ECONNREFUSED, ENOTFOUND...), que es el que traduce el frontend.
pub fn io_error_code(error: &io::Error) -> String {
    let code = match error.kind() {
        io::ErrorKind::ConnectionRefused => "ECONNREFUSED",
        io::ErrorKind::ConnectionReset => "ECONNRESET",
        io::ErrorKind::HostUnreachable => "EHOSTUNREACH",
        io::ErrorKind::NetworkUnreachable => "ENETUNREACH",
        io::ErrorKind::TimedOut => "ETIMEDOUT",
        _ => return lookup_error_code(error),
    };
    code.into()
}

/// Errores de getaddrinfo. Rust no expone el código EAI_*, solo el mensaje del SO (o el código de Winsock).
pub fn lookup_error_code(error: &io::Error) -> String {
    let message = error.to_string();
    let not_found = ["nodename nor servname", "Name or service not known", "No address associated", "No such host"];
    match error.raw_os_error() {
        Some(11001) => "ENOTFOUND".into(), // WSAHOST_NOT_FOUND
        Some(11002) => "EAI_AGAIN".into(), // WSATRY_AGAIN
        _ if not_found.iter().any(|text| message.contains(text)) => "ENOTFOUND".into(),
        _ if message.contains("Temporary failure in name resolution") => "EAI_AGAIN".into(),
        _ => message,
    }
}

pub fn is_valid_host(host: &str) -> bool {
    !host.is_empty() && host.len() <= 253 && !host.chars().any(char::is_whitespace)
}

// ---------- Comandos ----------

#[tauri::command]
pub async fn network_get_private_ip() -> overview::PrivateIpInfo {
    overview::resolve_private_ip().await
}

#[tauri::command]
pub async fn network_get_public_ip() -> public_ip::PublicIpInfo {
    public_ip::resolve_public_ip().await
}

#[tauri::command]
pub async fn network_get_overview() -> overview::NetworkOverview {
    overview::collect_overview().await
}

#[tauri::command]
pub async fn network_get_public_ip_details() -> public_ip::PublicIpDetails {
    public_ip::resolve_public_ip_details().await
}

#[tauri::command]
pub async fn network_get_routes() -> routes::RoutesResult {
    routes::collect_routes().await
}

#[tauri::command]
pub async fn network_get_neighbors() -> routes::NeighborsResult {
    routes::collect_neighbors().await
}

#[tauri::command]
pub async fn network_get_listening_ports() -> ports::ListeningPortsResult {
    ports::collect_listening_ports().await
}

#[tauri::command]
pub async fn network_dns_lookup(params: diagnostics::DnsLookupParams) -> diagnostics::DnsLookupResult {
    diagnostics::dns_lookup(params).await
}

#[tauri::command]
pub async fn network_check_ports(params: diagnostics::PortCheckParams) -> diagnostics::PortCheckResult {
    diagnostics::check_ports(params).await
}

#[tauri::command]
pub async fn network_inspect_tls(params: tls::TlsInspectParams) -> tls::TlsInspectResult {
    tls::inspect_tls(params).await
}

#[tauri::command]
pub async fn network_get_report() -> report::NetworkReport {
    report::build_report().await
}

#[tauri::command]
pub async fn network_save_report(app: tauri::AppHandle) -> crate::tools::SaveFileResult {
    report::save_report(&app).await.into()
}
