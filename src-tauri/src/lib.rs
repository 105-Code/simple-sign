mod config;
mod firma;
mod ltv;

use std::path::PathBuf;
use tauri::ipc::Response;

/// Lee el PDF elegido y lo entrega en binario al visor.
#[tauri::command]
fn leer_pdf(ruta: String) -> Result<Response, String> {
    std::fs::read(&ruta).map(Response::new).map_err(|e| format!("No se pudo abrir el archivo: {e}"))
}

/// Nombre del titular según la tarjeta (sirve para avisar si no hay tarjeta antes de pedir el PIN).
#[tauri::command]
fn leer_config() -> config::Config { config::actual() }

#[tauri::command]
fn guardar_config(nueva: config::Config) -> Result<(), String> { config::guardar(nueva) }

/// PDF con el sello de ejemplo según los ajustes (aún sin guardar) para mostrar la vista previa.
#[tauri::command]
fn previsualizar_sello(cfg: config::Config) -> Result<Response, String> {
    firma::previsualizar(&cfg).map(Response::new).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
fn config_por_defecto() -> config::Config { config::Config::default() }

#[tauri::command]
async fn titular() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| firma::titular().map_err(|e| format!("{e:#}")))
        .await
        .map_err(|e| e.to_string())?
}

/// Firma el PDF y lo guarda junto al original como «<nombre> (firmado).pdf». Devuelve la ruta.
#[tauri::command]
async fn firmar(ruta: String, pagina: u32, x1: f64, y1: f64, x2: f64, y2: f64, pin: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        let original = std::fs::read(&ruta).map_err(|e| format!("No se pudo abrir el archivo: {e}"))?;
        let recuadro = firma::Recuadro { pagina, x1: x1.min(x2), y1: y1.min(y2), x2: x1.max(x2), y2: y1.max(y2) };
        let firmado = firma::firmar_pdf(&original, Some(recuadro), &pin).map_err(|e| format!("{e:#}"))?;
        let origen = PathBuf::from(&ruta);
        let base = origen.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "documento".into());
        let salida = origen.with_file_name(format!("{base} (firmado).pdf"));
        std::fs::write(&salida, firmado).map_err(|e| format!("No se pudo guardar el archivo: {e}"))?;
        Ok(salida.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            use tauri::Manager;
            let carpeta = app.path().app_config_dir()?;
            let archivo = config::cargar(&carpeta);
            eprintln!("Configuración: {}", archivo.display());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![leer_pdf, titular, firmar, leer_config, guardar_config, config_por_defecto, previsualizar_sello])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
