use serde::Serialize;

/// Respuesta de estado de la base, para la pantalla de inicio.
#[derive(Serialize)]
pub struct DbInfo {
    pub db_path: String,
    pub tablas: i64,
    pub migracion: i64,
}
