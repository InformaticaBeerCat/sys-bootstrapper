use std::{fs, path::PathBuf};

use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use super::{
    overview::{NetworkOverview, collect_overview},
    ports::{ListeningPortsResult, collect_listening_ports},
    public_ip::{PublicIpDetails, resolve_public_ip_details},
    routes::{NeighborsResult, RoutesResult, collect_neighbors, collect_routes},
};
use crate::{Result, config, tools};

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct NetworkReport {
    generated_at: String,
    overview: NetworkOverview,
    public_ip: PublicIpDetails,
    routes: RoutesResult,
    neighbors: NeighborsResult,
    listening_ports: ListeningPortsResult,
}

pub async fn build_report() -> NetworkReport {
    let (overview, public_ip, routes, neighbors, listening_ports) = tokio::join!(
        collect_overview(),
        resolve_public_ip_details(),
        collect_routes(),
        collect_neighbors(),
        collect_listening_ports()
    );
    NetworkReport { generated_at: crate::now_iso(), overview, public_ip, routes, neighbors, listening_ports }
}

pub async fn save_report(app: &AppHandle) -> Result<PathBuf> {
    let report = build_report().await;
    let dir = config::working_dir(app)?.join("network-reports");
    fs::create_dir_all(&dir)?;
    let host = tools::sanitize(&report.overview.hostname);
    let host = if host.is_empty() { "host".into() } else { host };
    let stamp = report.generated_at.replace([':', '.'], "-");
    let path = dir.join(format!("network-{host}-{stamp}.json"));
    fs::write(&path, serde_json::to_string_pretty(&report)?)?;
    app.opener().reveal_item_in_dir(&path)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    /// Corre contra la red real e imprime el reporte: `cargo test reporte_real -- --ignored --nocapture`.
    #[tokio::test]
    #[ignore]
    async fn reporte_real() {
        crate::install_crypto_provider();
        println!("{}", serde_json::to_string_pretty(&super::build_report().await).unwrap());
    }
}
