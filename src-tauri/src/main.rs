// Evita la ventana de consola extra en Windows en release. NO QUITAR.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tauri::Manager;

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            // Electron usaba zoomFactor 1.1 y la UI quedó maquetada a ese tamaño.
            if let Some(window) = app.get_webview_window("main") {
                window.set_zoom(1.1)?;
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error al iniciar SYS-BOOTSTRAPPER");
}
