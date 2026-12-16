// Evita la ventana de consola extra en Windows en release. NO QUITAR.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod network;
mod tools;

use tauri::{Manager, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

/// Error de los comandos: llega al frontend como el texto del error.
#[derive(Debug)]
pub struct Error(String);

impl<E: std::error::Error> From<E> for Error {
    fn from(error: E) -> Self {
        Self(error.to_string())
    }
}

impl serde::Serialize for Error {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Fecha UTC en ISO 8601 con milisegundos (2026-01-01T00:00:00.000Z), el formato de las fechas guardadas.
pub fn now_iso() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

/// reqwest y el inspector TLS usan rustls con ring: aws-lc (el de por defecto, con post-cuántico) necesita NASM
/// para compilar en Windows. Para inspeccionar certificados y pedir la IP pública, ring alcanza.
pub fn install_crypto_provider() {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
}

// async: el diálogo bloquea hasta que el usuario elige, y un comando sync correría en el hilo principal.
#[tauri::command]
async fn dialog_select_directory(window: WebviewWindow) -> Option<String> {
    window
        .dialog()
        .file()
        .set_parent(&window)
        .set_can_create_directories(true)
        .blocking_pick_folder()
        .map(|path| path.to_string())
}

fn main() {
    install_crypto_provider();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            config::config_get,
            config::config_get_path,
            config::config_get_default_working_directory,
            config::config_set_working_directory,
            config::config_set_language,
            dialog_select_directory,
            tools::tool_get_all,
            tools::tool_add,
            tools::tool_update,
            tools::tool_remove,
            tools::tool_get_default_save_dir,
            tools::tool_save_file,
            tools::tool_file_exists,
            tools::tool_open_dir,
            tools::tool_files_status,
            tools::tool_reveal_file,
            network::network_get_private_ip,
            network::network_get_public_ip,
            network::network_get_overview,
            network::network_get_public_ip_details,
            network::network_get_routes,
            network::network_get_neighbors,
            network::network_get_listening_ports,
            network::network_dns_lookup,
            network::network_check_ports,
            network::network_inspect_tls,
            network::network_get_report,
            network::network_save_report,
        ])
        .setup(|app| {
            // La UI está maquetada para un zoom de 1.1.
            if let Some(window) = app.get_webview_window("main") {
                window.set_zoom(1.1)?;
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error al iniciar SYS-BOOTSTRAPPER");
}
