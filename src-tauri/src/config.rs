//! Configuración: un archivo `config.json` que se crea solo con valores que funcionan.
//! Solo hay que tocarlo si el sello de tiempo o el controlador de la tarjeta cambian.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, RwLock};

pub const TSA_POR_DEFECTO: &str = "http://tsa.sinpe.fi.cr/tsaHttp/";

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    /// Servidor de sellado de tiempo (debe ser de la jerarquía nacional para cumplir la política).
    pub servidor_sellado_tiempo: String,
    /// Ruta al controlador PKCS#11 de la tarjeta. Vacío = buscarlo automáticamente.
    pub controlador_tarjeta: String,
    /// Opcionales para el sello visible. Vacío = no se muestran.
    pub logo: String,
    pub telefono: String,
    pub sitio_web: String,
}

impl Default for Config {
    fn default() -> Self {
        Self { servidor_sellado_tiempo: TSA_POR_DEFECTO.into(), controlador_tarjeta: String::new(), logo: String::new(), telefono: String::new(), sitio_web: String::new() }
    }
}

static ACTUAL: RwLock<Option<Config>> = RwLock::new(None);
static ARCHIVO: OnceLock<PathBuf> = OnceLock::new();

/// Lee `carpeta/config.json`; si no existe lo crea con los valores por defecto.
/// Si está dañado se usan los valores por defecto sin tocar el archivo.
pub fn cargar(carpeta: &Path) -> PathBuf {
    let archivo = carpeta.join("config.json");
    let cfg = match std::fs::read_to_string(&archivo) {
        Ok(t) => serde_json::from_str(&t).unwrap_or_else(|e| {
            eprintln!("config.json ilegible ({e}); se usan los valores por defecto");
            Config::default()
        }),
        Err(_) => {
            let c = Config::default();
            let _ = std::fs::create_dir_all(carpeta);
            let _ = std::fs::write(&archivo, serde_json::to_string_pretty(&c).unwrap_or_default());
            c
        }
    };
    *ACTUAL.write().unwrap() = Some(cfg);
    let _ = ARCHIVO.set(archivo.clone());
    archivo
}

pub fn actual() -> Config {
    ACTUAL.read().unwrap().clone().unwrap_or_default()
}

/// Valida, guarda en disco y aplica de inmediato (sin reiniciar la app).
pub fn guardar(mut nueva: Config) -> Result<(), String> {
    nueva.servidor_sellado_tiempo = nueva.servidor_sellado_tiempo.trim().to_string();
    nueva.controlador_tarjeta = nueva.controlador_tarjeta.trim().to_string();
    nueva.logo = nueva.logo.trim().to_string();
    nueva.telefono = nueva.telefono.trim().to_string();
    nueva.sitio_web = nueva.sitio_web.trim().to_string();
    if !nueva.logo.is_empty() {
        crate::firma::cargar_logo(&nueva.logo).map_err(|e| format!("{e:#}"))?;
    }
    let url = &nueva.servidor_sellado_tiempo;
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("La dirección del servidor de sello de tiempo debe empezar con http:// o https://".into());
    }
    if !nueva.controlador_tarjeta.is_empty() && !Path::new(&nueva.controlador_tarjeta).is_file() {
        return Err("No existe el archivo del controlador de la tarjeta en esa ruta.".into());
    }
    let archivo = ARCHIVO.get().ok_or("La configuración no está lista")?;
    let texto = serde_json::to_string_pretty(&nueva).map_err(|e| e.to_string())?;
    std::fs::write(archivo, texto).map_err(|e| format!("No se pudo guardar la configuración: {e}"))?;
    *ACTUAL.write().unwrap() = Some(nueva);
    Ok(())
}
