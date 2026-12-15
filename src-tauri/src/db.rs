use std::path::Path;

use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

/// Crea (si no existe) y migra la base de datos en `data_dir`.
///
/// La DB vive en `%APPDATA%\com.taller.micro` (el `identifier` de
/// `tauri.conf.json`), nunca junto al `.exe`: `Program Files` no es escribible.
pub async fn init_db(data_dir: &Path) -> Result<SqlitePool, sqlx::Error> {
    std::fs::create_dir_all(data_dir).expect("no se pudo crear el directorio de datos");
    let db_path = data_dir.join("taller.db");

    let options = SqliteConnectOptions::new()
        .filename(&db_path)
        .create_if_missing(true)
        .foreign_keys(true);

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

/// Base de datos en memoria para tests: mismas migraciones que producción.
///
/// `max_connections(1)` es obligatorio con SQLite en memoria: cada conexión
/// a `:memory:` crea una base vacía nueva, así que todo debe compartir la misma.
#[cfg(test)]
pub async fn init_memory_db() -> Result<SqlitePool, sqlx::Error> {
    let options = SqliteConnectOptions::new()
        .in_memory(true)
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLAS_ESPERADAS: [&str; 7] = [
        "clientes",
        "ordenes",
        "presupuesto_items",
        "presupuestos",
        "reparaciones",
        "vehiculos",
        "_sqlx_migrations",
    ];

    /// Inserta el mínimo necesario para tener una orden de trabajo usable.
    async fn sembrar_orden(pool: &SqlitePool) -> i64 {
        sqlx::query("INSERT INTO clientes (nombre) VALUES ('Ana')")
            .execute(pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO vehiculos (cliente_id, patente, marca, modelo, km_actual)
             VALUES (1, 'AB123CD', 'Fiat', 'Cronos', 45000)",
        )
        .execute(pool)
        .await
        .unwrap();
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO ordenes (numero, vehiculo_id, cliente_id, km_ingreso, falla_reportada)
             VALUES ('OT-2026-0001', 1, 1, 45000, 'Ruido en tren delantero')
             RETURNING id",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        id
    }

    #[tokio::test]
    async fn las_migraciones_crean_el_esquema_completo() {
        let pool = init_memory_db().await.expect("falló la migración");

        let tablas: Vec<String> = sqlx::query_scalar(
            "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
        )
        .fetch_all(&pool)
        .await
        .unwrap();

        for esperada in TABLAS_ESPERADAS {
            assert!(
                tablas.contains(&esperada.to_string()),
                "falta la tabla {esperada}"
            );
        }
    }

    #[tokio::test]
    async fn una_orden_nace_en_estado_ingresado() {
        let pool = init_memory_db().await.unwrap();
        let id = sembrar_orden(&pool).await;

        let (estado, fecha): (String, String) =
            sqlx::query_as("SELECT estado, fecha_ingreso FROM ordenes WHERE id = ?")
                .bind(id)
                .fetch_one(&pool)
                .await
                .unwrap();

        assert_eq!(estado, "ingresado");
        // fecha_ingreso sale de date('now','localtime'): formato YYYY-MM-DD.
        assert_eq!(fecha.len(), 10);
        assert_eq!(fecha.as_bytes()[4], b'-');
    }

    #[tokio::test]
    async fn un_estado_de_orden_inventado_es_rechazado_por_el_check() {
        let pool = init_memory_db().await.unwrap();
        let id = sembrar_orden(&pool).await;

        let resultado = sqlx::query("UPDATE ordenes SET estado = 'reparando' WHERE id = ?")
            .bind(id)
            .execute(&pool)
            .await;

        assert!(resultado.is_err(), "un estado inválido debió ser rechazado");
    }

    #[tokio::test]
    async fn un_tipo_de_item_inventado_es_rechazado_por_el_check() {
        let pool = init_memory_db().await.unwrap();
        let orden = sembrar_orden(&pool).await;
        let presupuesto: i64 =
            sqlx::query_scalar("INSERT INTO presupuestos (orden_id) VALUES (?) RETURNING id")
                .bind(orden)
                .fetch_one(&pool)
                .await
                .unwrap();

        let resultado = sqlx::query(
            "INSERT INTO presupuesto_items (presupuesto_id, tipo, descripcion)
             VALUES (?, 'flete', 'Traslado')",
        )
        .bind(presupuesto)
        .execute(&pool)
        .await;

        assert!(resultado.is_err(), "un tipo inválido debió ser rechazado");
    }

    #[tokio::test]
    async fn la_patente_es_unica() {
        let pool = init_memory_db().await.unwrap();
        sembrar_orden(&pool).await;

        let resultado = sqlx::query(
            "INSERT INTO vehiculos (cliente_id, patente, marca, modelo)
             VALUES (1, 'AB123CD', 'Renault', 'Clio')",
        )
        .execute(&pool)
        .await;

        assert!(
            resultado.is_err(),
            "la patente duplicada debió ser rechazada"
        );
    }

    #[tokio::test]
    async fn borrar_el_presupuesto_arrastra_sus_items() {
        let pool = init_memory_db().await.unwrap();
        let orden = sembrar_orden(&pool).await;
        let presupuesto: i64 =
            sqlx::query_scalar("INSERT INTO presupuestos (orden_id) VALUES (?) RETURNING id")
                .bind(orden)
                .fetch_one(&pool)
                .await
                .unwrap();
        sqlx::query(
            "INSERT INTO presupuesto_items (presupuesto_id, tipo, descripcion, cantidad, precio_unitario_centavos)
             VALUES (?, 'mano_obra', 'Alineación', 2, 1500000)",
        )
        .bind(presupuesto)
        .execute(&pool)
        .await
        .unwrap();

        sqlx::query("DELETE FROM presupuestos WHERE id = ?")
            .bind(presupuesto)
            .execute(&pool)
            .await
            .unwrap();

        let items: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM presupuesto_items")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(items, 0, "los ítems debieron borrarse en cascada");
    }

    #[tokio::test]
    async fn no_se_puede_borrar_un_cliente_con_vehiculos() {
        let pool = init_memory_db().await.unwrap();
        sembrar_orden(&pool).await;

        let resultado = sqlx::query("DELETE FROM clientes WHERE id = 1")
            .execute(&pool)
            .await;

        assert!(
            resultado.is_err(),
            "borrar un cliente con vehículos debió ser rechazado por la FK"
        );
    }

    #[tokio::test]
    async fn el_total_del_presupuesto_sale_de_sumar_los_items() {
        let pool = init_memory_db().await.unwrap();
        let orden = sembrar_orden(&pool).await;
        let presupuesto: i64 =
            sqlx::query_scalar("INSERT INTO presupuestos (orden_id) VALUES (?) RETURNING id")
                .bind(orden)
                .fetch_one(&pool)
                .await
                .unwrap();
        for (tipo, cantidad, precio) in [
            ("repuesto", 1.0_f64, 850_000_i64),
            ("mano_obra", 1.5_f64, 1_200_000_i64),
        ] {
            sqlx::query(
                "INSERT INTO presupuesto_items
                     (presupuesto_id, tipo, descripcion, cantidad, precio_unitario_centavos)
                 VALUES (?, ?, 'x', ?, ?)",
            )
            .bind(presupuesto)
            .bind(tipo)
            .bind(cantidad)
            .bind(precio)
            .execute(&pool)
            .await
            .unwrap();
        }

        // Suma en centavos, redondeada: 850000 + 1.5 * 1200000 = 2650000.
        let total: i64 = sqlx::query_scalar(
            "SELECT CAST(ROUND(COALESCE(SUM(cantidad * precio_unitario_centavos), 0)) AS INTEGER)
             FROM presupuesto_items WHERE presupuesto_id = ?",
        )
        .bind(presupuesto)
        .fetch_one(&pool)
        .await
        .unwrap();

        assert_eq!(total, 2_650_000);
    }
}
