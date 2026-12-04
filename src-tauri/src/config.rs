use std::{fs, io, path::PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::{Error, Result};

const APP_FOLDER_NAME: &str = "sys-bootstrapper";
const LOCALES: [&str; 2] = ["es", "en"];

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct AppConfig {
    /// Carpeta de los archivos generados. Vacía si aún no se eligió.
    pub working_directory: String,
    /// Idioma de la interfaz. None = el del sistema.
    pub language: Option<String>,
    pub updated_at: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            working_directory: String::new(),
            language: None,
            updated_at: "1970-01-01T00:00:00.000Z".into(),
        }
    }
}

/// `<config>/sys-bootstrapper` y no el app_data_dir de Tauri (que sale del identifier), para conservar los datos de versiones anteriores.
pub fn app_data_dir(app: &AppHandle) -> Result<PathBuf> {
    Ok(app.path().config_dir()?.join(APP_FOLDER_NAME))
}

fn config_file(app: &AppHandle) -> Result<PathBuf> {
    Ok(app_data_dir(app)?.join("config.json"))
}

pub fn read_config(app: &AppHandle) -> Result<AppConfig> {
    match fs::read_to_string(config_file(app)?) {
        Ok(raw) => Ok(serde_json::from_str(&raw)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(AppConfig::default()),
        Err(e) => Err(e.into()),
    }
}

fn write_config(app: &AppHandle, update: impl FnOnce(&mut AppConfig)) -> Result<AppConfig> {
    let mut config = read_config(app)?;
    update(&mut config);
    config.updated_at = crate::now_iso();
    fs::create_dir_all(app_data_dir(app)?)?;
    fs::write(config_file(app)?, serde_json::to_string_pretty(&config)?)?;
    Ok(config)
}

pub fn default_working_dir(app: &AppHandle) -> Result<PathBuf> {
    let home = app.path().home_dir()?;
    let base = if cfg!(windows) { home.join("Documents") } else { home };
    Ok(base.join(APP_FOLDER_NAME))
}

/// Carpeta elegida en Configuración, o la de por defecto si aún no se eligió.
pub fn working_dir(app: &AppHandle) -> Result<PathBuf> {
    let chosen = read_config(app)?.working_directory;
    if chosen.is_empty() { default_working_dir(app) } else { Ok(chosen.into()) }
}

#[tauri::command]
pub fn config_get(app: AppHandle) -> Result<AppConfig> {
    read_config(&app)
}

#[tauri::command]
pub fn config_get_path(app: AppHandle) -> Result<PathBuf> {
    config_file(&app)
}

#[tauri::command]
pub fn config_get_default_working_directory(app: AppHandle) -> Result<PathBuf> {
    default_working_dir(&app)
}

#[tauri::command]
pub fn config_set_working_directory(app: AppHandle, working_directory: String) -> Result<AppConfig> {
    write_config(&app, |config| config.working_directory = working_directory)
}

#[tauri::command]
pub fn config_set_language(app: AppHandle, language: String) -> Result<AppConfig> {
    if !LOCALES.contains(&language.as_str()) {
        return Err(Error(format!("Idioma no soportado: {language}")));
    }
    write_config(&app, |config| config.language = Some(language))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_sin_updated_at_toma_la_fecha_por_defecto() {
        let config: AppConfig = serde_json::from_str(r#"{"workingDirectory":"/tmp/x","language":null}"#).unwrap();
        assert_eq!(config.updated_at, "1970-01-01T00:00:00.000Z");
        assert_eq!(
            serde_json::to_string(&config).unwrap(),
            r#"{"workingDirectory":"/tmp/x","language":null,"updatedAt":"1970-01-01T00:00:00.000Z"}"#
        );
    }
}
