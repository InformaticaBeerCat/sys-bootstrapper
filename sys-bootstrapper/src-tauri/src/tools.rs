//! Registros y archivos generados de las 6 herramientas (Apache, Nginx, Caddy, MySQL, PostgreSQL, MongoDB).
//! Comparten la lógica; solo cambian el JSON, la carpeta y el campo que nombra la subcarpeta.
//! Los registros se guardan tal como llegan del frontend, sin tipar sus campos.

use std::{
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use crate::{Error, Result, config};

struct Tool {
    name: &'static str,
    /// Subcarpeta de la carpeta de trabajo: http-configs/<tool> o databases/<tool>.
    category: &'static str,
    store: &'static str,
    /// Campo del registro que nombra la subcarpeta de sus archivos.
    folder_field: &'static str,
}

const TOOLS: [Tool; 6] = [
    Tool { name: "apache", category: "http-configs", store: "apache-servers.json", folder_field: "domains" },
    Tool { name: "nginx", category: "http-configs", store: "nginx-servers.json", folder_field: "domains" },
    Tool { name: "caddy", category: "http-configs", store: "caddy-servers.json", folder_field: "domains" },
    Tool { name: "mysql", category: "databases", store: "mysql-scripts.json", folder_field: "dbName" },
    Tool { name: "postgresql", category: "databases", store: "postgresql-scripts.json", folder_field: "dbName" },
    Tool { name: "mongodb", category: "databases", store: "mongodb-scripts.json", folder_field: "dbName" },
];

// `tool` llega del frontend y arma rutas en disco: solo se aceptan los de la lista.
fn find(name: &str) -> Result<&'static Tool> {
    TOOLS.iter().find(|tool| tool.name == name).ok_or_else(|| Error(format!("Herramienta desconocida: {name}")))
}

/// Cambia cada tramo de caracteres fuera de `[a-zA-Z0-9.-]` por un solo `_`.
pub fn sanitize(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
            out.push(c);
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    out
}

fn folder_name(tool: &Tool, value: &str) -> String {
    // Los servidores HTTP usan el primer dominio de la lista "a.com, b.com".
    let raw = if tool.folder_field == "domains" { value.split(',').next().unwrap_or("") } else { value };
    let name = sanitize(raw.trim());
    // "." o ".." apuntarían a la carpeta padre, y borrar el registro la borraría entera.
    if name.chars().all(|c| c == '.') { tool.name.to_string() } else { name }
}

fn base_dir(app: &AppHandle, tool: &Tool) -> Result<PathBuf> {
    Ok(config::working_dir(app)?.join(tool.category).join(tool.name))
}

fn store_path(app: &AppHandle, tool: &Tool) -> Result<PathBuf> {
    Ok(config::app_data_dir(app)?.join(tool.store))
}

fn read_items(app: &AppHandle, tool: &Tool) -> Result<Vec<Value>> {
    match fs::read_to_string(store_path(app, tool)?) {
        Ok(raw) => Ok(serde_json::from_str(&raw)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e.into()),
    }
}

fn write_items(app: &AppHandle, tool: &Tool, items: &[Value]) -> Result<()> {
    fs::create_dir_all(config::app_data_dir(app)?)?;
    fs::write(store_path(app, tool)?, serde_json::to_string_pretty(items)?)?;
    Ok(())
}

fn has_id(item: &Value, id: &str) -> bool {
    item.get("id").and_then(Value::as_str) == Some(id)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileParams {
    filename: String,
    save_dir: Option<String>,
    #[serde(default)]
    content: String,
    #[serde(default)]
    db_name: String,
    #[serde(default)]
    domains: String,
    /// Registro al que pertenece el archivo: si viene, se anota en él dónde quedó guardado.
    #[serde(default)]
    id: Option<String>,
}

fn target_file(app: &AppHandle, tool: &Tool, params: &FileParams) -> Result<PathBuf> {
    // El nombre se puede editar en el modal: tiene que ser solo un nombre, para no escribir fuera de la carpeta.
    if Path::new(&params.filename).file_name() != Some(OsStr::new(&params.filename)) {
        return Err(Error(format!("Nombre de archivo inválido: {}", params.filename)));
    }
    let base = match &params.save_dir {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => base_dir(app, tool)?,
    };
    let field = if tool.folder_field == "domains" { &params.domains } else { &params.db_name };
    Ok(base.join(folder_name(tool, field)).join(&params.filename))
}

#[tauri::command]
pub fn tool_get_all(app: AppHandle, tool: &str) -> Result<Vec<Value>> {
    read_items(&app, find(tool)?)
}

#[tauri::command]
pub fn tool_add(app: AppHandle, tool: &str, mut input: Map<String, Value>) -> Result<Vec<Value>> {
    let tool = find(tool)?;
    let mut items = read_items(&app, tool)?;
    input.insert("id".into(), uuid::Uuid::new_v4().to_string().into());
    input.insert("createdAt".into(), crate::now_iso().into());
    items.push(input.into());
    write_items(&app, tool, &items)?;
    Ok(items)
}

#[tauri::command]
pub fn tool_update(app: AppHandle, tool: &str, id: &str, input: Map<String, Value>) -> Result<Vec<Value>> {
    let tool = find(tool)?;
    let mut items = read_items(&app, tool)?;
    if let Some(item) = items.iter_mut().find(|item| has_id(item, id)).and_then(Value::as_object_mut) {
        item.extend(input);
    }
    write_items(&app, tool, &items)?;
    Ok(items)
}

#[tauri::command]
pub fn tool_remove(app: AppHandle, tool: &str, id: &str) -> Result<Vec<Value>> {
    let tool = find(tool)?;
    let mut items = read_items(&app, tool)?;
    if let Some(target) = items.iter().find(|item| has_id(item, id)) {
        let field = target.get(tool.folder_field).and_then(Value::as_str).unwrap_or("");
        match fs::remove_dir_all(base_dir(&app, tool)?.join(folder_name(tool, field))) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
    }
    items.retain(|item| !has_id(item, id));
    write_items(&app, tool, &items)?;
    Ok(items)
}

#[tauri::command]
pub fn tool_get_default_save_dir(app: AppHandle, tool: &str) -> Result<PathBuf> {
    base_dir(&app, find(tool)?)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveFileResult {
    success: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    file_path: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

fn save_file(app: &AppHandle, tool: &str, params: &FileParams) -> Result<PathBuf> {
    let path = target_file(app, find(tool)?, params)?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(&path, &params.content)?;
    Ok(path)
}

// Los errores al guardar vuelven como dato, no como rechazo: el frontend los muestra así.
impl From<Result<PathBuf>> for SaveFileResult {
    fn from(result: Result<PathBuf>) -> Self {
        match result {
            Ok(path) => Self { success: true, file_path: Some(path), error: None },
            Err(Error(message)) => Self { success: false, file_path: None, error: Some(message) },
        }
    }
}

/// Anota en el registro el último archivo generado, para mostrar su estado y
/// abrirlo después. `save_dir` es None si se guardó en la carpeta por defecto.
fn record_generated(app: &AppHandle, tool: &Tool, id: &str, path: &Path, params: &FileParams) -> Result<()> {
    let mut items = read_items(app, tool)?;
    let Some(item) = items.iter_mut().find(|item| has_id(item, id)).and_then(Value::as_object_mut) else {
        return Ok(());
    };
    let save_dir = params.save_dir.as_deref().filter(|dir| !dir.is_empty());
    item.insert(
        "generated".into(),
        serde_json::json!({
            "path": path,
            "filename": params.filename,
            "saveDir": save_dir,
            "savedAt": crate::now_iso(),
        }),
    );
    write_items(app, tool, &items)
}

#[tauri::command]
pub fn tool_save_file(app: AppHandle, tool: &str, params: FileParams) -> SaveFileResult {
    let result = save_file(&app, tool, &params);
    if let (Ok(path), Some(id), Ok(tool)) = (&result, &params.id, find(tool)) {
        // El archivo ya está escrito: si falla anotarlo, el guardado igual cuenta como hecho.
        if let Err(Error(message)) = record_generated(&app, tool, id, path, &params) {
            eprintln!("No se pudo anotar el archivo generado: {message}");
        }
    }
    result.into()
}

fn generated_path(item: &Value) -> Option<PathBuf> {
    item.get("generated")?.get("path")?.as_str().map(PathBuf::from)
}

#[derive(Deserialize)]
pub struct StatusQuery {
    id: String,
    /// Lo que se generaría hoy con los datos del registro.
    content: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileStatus {
    id: String,
    /// none: nunca se generó · missing: se generó pero ya no está ·
    /// outdated: el archivo no coincide con el registro · current: al día.
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    saved_at: Option<String>,
}

fn file_state(path: Option<&Path>, expected: &str) -> &'static str {
    match path {
        None => "none",
        Some(path) => match fs::read(path) {
            Ok(bytes) if bytes == expected.as_bytes() => "current",
            Ok(_) => "outdated",
            Err(_) => "missing",
        },
    }
}

/// Estado del último archivo generado de cada registro, comparando lo que hay
/// en disco con lo que se generaría ahora.
#[tauri::command]
pub fn tool_files_status(app: AppHandle, tool: &str, queries: Vec<StatusQuery>) -> Result<Vec<FileStatus>> {
    let items = read_items(&app, find(tool)?)?;
    Ok(queries
        .into_iter()
        .map(|query| {
            let item = items.iter().find(|item| has_id(item, &query.id));
            let path = item.and_then(generated_path);
            let saved_at = item
                .and_then(|item| item.get("generated")?.get("savedAt")?.as_str())
                .map(str::to_string);
            let status = file_state(path.as_deref(), &query.content);
            FileStatus { id: query.id, status, path, saved_at }
        })
        .collect())
}

/// Muestra el último archivo generado del registro en el gestor de archivos.
/// Recibe el id y no una ruta: solo se abren rutas que la propia app guardó.
#[tauri::command]
pub fn tool_reveal_file(app: AppHandle, tool: &str, id: &str) -> Result<()> {
    let items = read_items(&app, find(tool)?)?;
    let path = items
        .iter()
        .find(|item| has_id(item, id))
        .and_then(generated_path)
        .ok_or_else(|| Error("El registro no tiene un archivo generado".into()))?;
    if path.exists() {
        app.opener().reveal_item_in_dir(&path)?;
    } else if let Some(dir) = path.parent().filter(|dir| dir.exists()) {
        // El archivo se borró, pero su carpeta sigue ahí.
        app.opener().open_path(dir.to_string_lossy(), None::<&str>)?;
    } else {
        return Err(Error(format!("No existe: {}", path.display())));
    }
    Ok(())
}

#[tauri::command]
pub fn tool_file_exists(app: AppHandle, tool: &str, params: FileParams) -> Result<bool> {
    Ok(target_file(&app, find(tool)?, &params)?.exists())
}

#[tauri::command]
pub fn tool_open_dir(app: AppHandle, tool: &str) -> Result<()> {
    let dir = base_dir(&app, find(tool)?)?;
    fs::create_dir_all(&dir)?;
    app.opener().open_path(dir.to_string_lossy(), None::<&str>)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_cambia_lo_no_permitido_por_guion_bajo() {
        assert_eq!(sanitize("mi base"), "mi_base");
        assert_eq!(sanitize("a__ ñb"), "a_b");
        assert_eq!(sanitize("api.example-1.com"), "api.example-1.com");
    }

    #[test]
    fn carpeta_por_herramienta() {
        let apache = find("apache").unwrap();
        let mysql = find("mysql").unwrap();
        assert_eq!(folder_name(apache, " a.com, b.com"), "a.com");
        assert_eq!(folder_name(mysql, "  "), "mysql");
        assert_eq!(folder_name(mysql, "tienda prod"), "tienda_prod");
        // Nunca la carpeta padre: borrar el registro haría remove_dir_all sobre ella.
        assert_eq!(folder_name(mysql, ".."), "mysql");
        assert_eq!(folder_name(apache, "., x.com"), "apache");
        assert!(find("../etc").is_err());
    }

    #[test]
    fn estado_del_archivo_generado() {
        let dir = std::env::temp_dir().join(format!("sysb-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("db.sql");
        fs::write(&file, "CREATE DATABASE db;").unwrap();

        assert_eq!(file_state(None, "x"), "none");
        assert_eq!(file_state(Some(&file), "CREATE DATABASE db;"), "current");
        assert_eq!(file_state(Some(&file), "CREATE DATABASE otra;"), "outdated");
        assert_eq!(file_state(Some(&dir.join("no.sql")), "x"), "missing");

        fs::remove_dir_all(&dir).unwrap();
    }
}
