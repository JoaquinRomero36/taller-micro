mod commands;
mod db;
mod models;

use std::path::PathBuf;

use sqlx::SqlitePool;
use tauri::Manager;

use crate::models::DbInfo;

/// Pool de SQLite + ruta del archivo, disponibles para los commands.
pub struct DbState {
    pub pool: SqlitePool,
    pub path: PathBuf,
}

/// Estado de la base para la pantalla de inicio.
#[tauri::command]
async fn db_info(state: tauri::State<'_, DbState>) -> Result<DbInfo, String> {
    let tablas: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM sqlite_master
         WHERE type = 'table' AND name NOT LIKE 'sqlite_%'
           AND name <> '_sqlx_migrations'",
    )
    .fetch_one(&state.pool)
    .await
    .map_err(|e| e.to_string())?;

    let migracion: i64 =
        sqlx::query_scalar("SELECT COALESCE(MAX(version), 0) FROM _sqlx_migrations")
            .fetch_one(&state.pool)
            .await
            .map_err(|e| e.to_string())?;

    Ok(DbInfo {
        db_path: state.path.display().to_string(),
        tablas,
        migracion,
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            // DB en AppData, no junto al .exe (Program Files no es escribible).
            let data_dir: PathBuf = app
                .path()
                .app_data_dir()
                .expect("no se pudo resolver el directorio de datos");

            let pool = tauri::async_runtime::block_on(db::init_db(&data_dir))
                .expect("no se pudo inicializar la base de datos");

            app.manage(DbState {
                path: data_dir.join("taller.db"),
                pool,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            db_info,
            commands::cliente_listar,
            commands::cliente_crear,
            commands::cliente_actualizar,
            commands::cliente_eliminar,
            commands::vehiculo_listar,
            commands::vehiculo_crear,
            commands::vehiculo_actualizar,
            commands::vehiculo_eliminar,
            commands::orden_listar,
            commands::orden_crear,
            commands::orden_actualizar,
            commands::orden_cambiar_estado,
            commands::orden_eliminar,
            commands::presupuesto_listar,
            commands::presupuesto_crear,
            commands::presupuesto_actualizar,
            commands::presupuesto_cambiar_estado,
            commands::presupuesto_eliminar,
            commands::presupuesto_item_listar,
            commands::presupuesto_item_agregar,
            commands::presupuesto_item_actualizar,
            commands::presupuesto_item_eliminar,
            commands::reparacion_listar,
            commands::reparacion_crear,
            commands::reparacion_actualizar,
            commands::reparacion_eliminar,
            commands::vehiculo_historial,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
