use sqlx::SqlitePool;

use crate::DbState;
use crate::models::{Cliente, Vehiculo};

const MAX_NOMBRE: usize = 120;
const MAX_TELEFONO: usize = 40;
const MAX_EMAIL: usize = 254;
const MAX_NOTAS_CLIENTE: usize = 1000;
const MAX_PATENTE: usize = 10;
const MAX_MARCA: usize = 40;
const MAX_MODELO: usize = 60;
const MAX_COLOR: usize = 30;
const MAX_NOTAS_VEHICULO: usize = 1000;
const ANIO_MIN: i64 = 1900;
const ANIO_MAX: i64 = 2100;

/// Cliente con el conteo de sus vehículos (para decidir bajas).
const CLIENTE_SQL: &str = "
    SELECT c.id, c.nombre, c.telefono, c.email, c.notas,
           (SELECT COUNT(*) FROM vehiculos v WHERE v.cliente_id = c.id) AS vehiculos
    FROM clientes c";

/// Vehículo con el nombre del dueño actual y el conteo de órdenes.
const VEHICULO_SQL: &str = "
    SELECT v.id, v.cliente_id, c.nombre AS cliente, v.patente, v.marca, v.modelo,
           v.anio, v.color, v.km_actual, v.notas,
           (SELECT COUNT(*) FROM ordenes o WHERE o.vehiculo_id = v.id) AS ordenes
    FROM vehiculos v
    JOIN clientes c ON c.id = v.cliente_id";

fn err(e: sqlx::Error) -> String {
    match &e {
        sqlx::Error::Database(db) => {
            let msg = db.message();
            if msg.contains("UNIQUE") {
                "Ya existe un registro con esos datos.".into()
            } else if msg.contains("FOREIGN KEY") {
                "No se puede completar: el registro tiene datos relacionados.".into()
            } else {
                format!("Error en la base de datos: {msg}")
            }
        }
        sqlx::Error::RowNotFound => "Registro no encontrado.".into(),
        _ => format!("Error de base de datos: {e}"),
    }
}

// ---------- validación ----------

fn validar_nombre(nombre: &str) -> Result<(), String> {
    let nombre = nombre.trim();
    if nombre.is_empty() {
        return Err("El nombre es obligatorio.".into());
    }
    if nombre.chars().count() > MAX_NOMBRE {
        return Err(format!(
            "El nombre no puede superar los {MAX_NOMBRE} caracteres."
        ));
    }
    Ok(())
}

/// Valida el largo de un campo de texto opcional (se mide ya recortado).
fn validar_largo_opcional(valor: Option<&str>, campo: &str, max: usize) -> Result<(), String> {
    if let Some(v) = valor
        && v.trim().chars().count() > max
    {
        return Err(format!("{campo} no puede superar los {max} caracteres."));
    }
    Ok(())
}

fn normalizar_contacto(v: Option<&str>) -> Option<String> {
    v.map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

fn validar_email(email: Option<&str>) -> Result<(), String> {
    let Some(e) = email.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(());
    };
    if e.chars().count() > MAX_EMAIL {
        return Err(format!(
            "El email no puede superar los {MAX_EMAIL} caracteres."
        ));
    }
    let invalido = || format!("\"{e}\" no es un email válido.");
    if e.chars().any(char::is_whitespace) {
        return Err(invalido());
    }
    let mut partes = e.split('@');
    let local = partes.next().unwrap_or("");
    let dominio = partes.next().unwrap_or("");
    if local.is_empty()
        || dominio.is_empty()
        || partes.next().is_some()
        || local.starts_with('.')
        || local.ends_with('.')
        || local.contains("..")
        || !dominio.contains('.')
        || dominio.starts_with('.')
        || dominio.ends_with('.')
        || dominio.contains("..")
    {
        return Err(invalido());
    }
    Ok(())
}

/// Devuelve la patente lista para guardar: mayúsculas, sin espacios ni guiones.
fn normalizar_patente(patente: &str) -> Result<String, String> {
    let limpia: String = patente
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-' && *c != '.')
        .collect::<String>()
        .to_uppercase();

    if limpia.is_empty() {
        return Err("La patente es obligatoria.".into());
    }
    if !limpia.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err("La patente solo puede tener letras y números.".into());
    }
    if limpia.chars().count() > MAX_PATENTE {
        return Err(format!(
            "La patente no puede superar los {MAX_PATENTE} caracteres."
        ));
    }
    // Formatos reales: viejo ABC123 (6) y nuevo AB123CD (7).
    if !(5..=8).contains(&limpia.chars().count()) {
        return Err("La patente debe tener entre 5 y 8 caracteres.".into());
    }
    Ok(limpia)
}

fn validar_anio(anio: Option<i64>) -> Result<(), String> {
    if let Some(a) = anio
        && !(ANIO_MIN..=ANIO_MAX).contains(&a)
    {
        return Err(format!("El año debe estar entre {ANIO_MIN} y {ANIO_MAX}."));
    }
    Ok(())
}

fn validar_km(km: i64) -> Result<(), String> {
    if km < 0 {
        return Err("El kilometraje no puede ser negativo.".into());
    }
    Ok(())
}

/// El escape de comodines evita que un `%` tipeado en el buscador actúe como wildcard.
fn patron_busqueda(texto: &str) -> String {
    format!(
        "%{}%",
        texto
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_")
    )
}

// ---------- clientes ----------

async fn obtener_cliente(pool: &SqlitePool, id: i64) -> Result<Cliente, String> {
    sqlx::query_as::<_, Cliente>(&format!("{CLIENTE_SQL} WHERE c.id = ?"))
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(err)?
        .ok_or_else(|| "Cliente no encontrado.".into())
}

pub async fn listar_clientes(
    pool: &SqlitePool,
    busqueda: Option<&str>,
) -> Result<Vec<Cliente>, String> {
    match busqueda.map(str::trim).filter(|s| !s.is_empty()) {
        None => {
            sqlx::query_as::<_, Cliente>(&format!("{CLIENTE_SQL} ORDER BY c.nombre COLLATE NOCASE"))
                .fetch_all(pool)
                .await
                .map_err(err)
        }
        Some(t) => {
            let pat = patron_busqueda(t);
            sqlx::query_as::<_, Cliente>(&format!(
                "{CLIENTE_SQL}
                 WHERE c.nombre LIKE ? ESCAPE '\\'
                    OR COALESCE(c.telefono, '') LIKE ? ESCAPE '\\'
                    OR COALESCE(c.email, '') LIKE ? ESCAPE '\\'
                 ORDER BY c.nombre COLLATE NOCASE"
            ))
            .bind(&pat)
            .bind(&pat)
            .bind(&pat)
            .fetch_all(pool)
            .await
            .map_err(err)
        }
    }
}

pub async fn crear_cliente(
    pool: &SqlitePool,
    nombre: &str,
    telefono: Option<&str>,
    email: Option<&str>,
    notas: Option<&str>,
) -> Result<Cliente, String> {
    validar_nombre(nombre)?;
    validar_largo_opcional(telefono, "El teléfono", MAX_TELEFONO)?;
    validar_email(email)?;
    validar_largo_opcional(notas, "Las notas", MAX_NOTAS_CLIENTE)?;

    let res =
        sqlx::query("INSERT INTO clientes (nombre, telefono, email, notas) VALUES (?, ?, ?, ?)")
            .bind(nombre.trim())
            .bind(normalizar_contacto(telefono))
            .bind(normalizar_contacto(email))
            .bind(normalizar_contacto(notas))
            .execute(pool)
            .await
            .map_err(err)?;

    obtener_cliente(pool, res.last_insert_rowid()).await
}

pub async fn actualizar_cliente(
    pool: &SqlitePool,
    id: i64,
    nombre: &str,
    telefono: Option<&str>,
    email: Option<&str>,
    notas: Option<&str>,
) -> Result<Cliente, String> {
    validar_nombre(nombre)?;
    validar_largo_opcional(telefono, "El teléfono", MAX_TELEFONO)?;
    validar_email(email)?;
    validar_largo_opcional(notas, "Las notas", MAX_NOTAS_CLIENTE)?;

    let res = sqlx::query(
        "UPDATE clientes SET nombre = ?, telefono = ?, email = ?, notas = ? WHERE id = ?",
    )
    .bind(nombre.trim())
    .bind(normalizar_contacto(telefono))
    .bind(normalizar_contacto(email))
    .bind(normalizar_contacto(notas))
    .bind(id)
    .execute(pool)
    .await
    .map_err(err)?;

    if res.rows_affected() == 0 {
        return Err("Cliente no encontrado.".into());
    }
    obtener_cliente(pool, id).await
}

pub async fn eliminar_cliente(pool: &SqlitePool, id: i64) -> Result<(), String> {
    // COUNT + DELETE en la misma transacción: nada puede insertarse en el medio.
    let mut tx = pool.begin().await.map_err(err)?;

    let vehiculos: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM vehiculos WHERE cliente_id = ?")
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .map_err(err)?;

    if vehiculos > 0 {
        return Err(format!(
            "No se puede eliminar: el cliente tiene {vehiculos} vehículo(s) registrado(s). \
             Borrá o transferí los vehículos primero."
        ));
    }

    let res = sqlx::query("DELETE FROM clientes WHERE id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(err)?;

    if res.rows_affected() == 0 {
        return Err("Cliente no encontrado.".into());
    }

    tx.commit().await.map_err(err)?;
    Ok(())
}

// ---------- vehículos ----------

async fn obtener_vehiculo(pool: &SqlitePool, id: i64) -> Result<Vehiculo, String> {
    sqlx::query_as::<_, Vehiculo>(&format!("{VEHICULO_SQL} WHERE v.id = ?"))
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(err)?
        .ok_or_else(|| "Vehículo no encontrado.".into())
}

async fn existe_cliente(pool: &SqlitePool, id: i64) -> Result<bool, String> {
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM clientes WHERE id = ?")
        .bind(id)
        .fetch_one(pool)
        .await
        .map_err(err)?;
    Ok(n > 0)
}

/// Patente ya usada por otro vehículo (excluyendo `excepto` al editar).
async fn patente_ocupada(
    pool: &SqlitePool,
    patente: &str,
    excepto: Option<i64>,
) -> Result<bool, String> {
    let n: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM vehiculos WHERE patente = ? AND id <> COALESCE(?, -1)",
    )
    .bind(patente)
    .bind(excepto)
    .fetch_one(pool)
    .await
    .map_err(err)?;
    Ok(n > 0)
}

/// Kilometraje más alto ya registrado en las órdenes del vehículo.
/// El odómetro no retrocede: `km_actual` no puede quedar por debajo.
async fn km_maximo_registrado(pool: &SqlitePool, vehiculo_id: i64) -> Result<i64, String> {
    sqlx::query_scalar("SELECT COALESCE(MAX(km_ingreso), 0) FROM ordenes WHERE vehiculo_id = ?")
        .bind(vehiculo_id)
        .fetch_one(pool)
        .await
        .map_err(err)
}

pub async fn listar_vehiculos(
    pool: &SqlitePool,
    busqueda: Option<&str>,
) -> Result<Vec<Vehiculo>, String> {
    match busqueda.map(str::trim).filter(|s| !s.is_empty()) {
        None => sqlx::query_as::<_, Vehiculo>(&format!(
            "{VEHICULO_SQL} ORDER BY v.patente COLLATE NOCASE"
        ))
        .fetch_all(pool)
        .await
        .map_err(err),
        Some(t) => {
            let pat = patron_busqueda(t);
            sqlx::query_as::<_, Vehiculo>(&format!(
                "{VEHICULO_SQL}
                 WHERE v.patente LIKE ? ESCAPE '\\'
                    OR v.marca LIKE ? ESCAPE '\\'
                    OR v.modelo LIKE ? ESCAPE '\\'
                    OR c.nombre LIKE ? ESCAPE '\\'
                 ORDER BY v.patente COLLATE NOCASE"
            ))
            .bind(&pat)
            .bind(&pat)
            .bind(&pat)
            .bind(&pat)
            .fetch_all(pool)
            .await
            .map_err(err)
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn crear_vehiculo(
    pool: &SqlitePool,
    cliente_id: i64,
    patente: &str,
    marca: &str,
    modelo: &str,
    anio: Option<i64>,
    color: Option<&str>,
    km_actual: i64,
    notas: Option<&str>,
) -> Result<Vehiculo, String> {
    let patente = normalizar_patente(patente)?;
    let marca = marca.trim();
    let modelo = modelo.trim();
    if marca.is_empty() {
        return Err("La marca es obligatoria.".into());
    }
    if modelo.is_empty() {
        return Err("El modelo es obligatorio.".into());
    }
    validar_largo_opcional(Some(marca), "La marca", MAX_MARCA)?;
    validar_largo_opcional(Some(modelo), "El modelo", MAX_MODELO)?;
    validar_anio(anio)?;
    validar_largo_opcional(color, "El color", MAX_COLOR)?;
    validar_km(km_actual)?;
    validar_largo_opcional(notas, "Las notas", MAX_NOTAS_VEHICULO)?;

    if !existe_cliente(pool, cliente_id).await? {
        return Err("Elegí un cliente válido para el vehículo.".into());
    }
    if patente_ocupada(pool, &patente, None).await? {
        return Err(format!("Ya hay un vehículo con la patente {patente}."));
    }

    let res = sqlx::query(
        "INSERT INTO vehiculos
             (cliente_id, patente, marca, modelo, anio, color, km_actual, notas)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(cliente_id)
    .bind(&patente)
    .bind(marca)
    .bind(modelo)
    .bind(anio)
    .bind(normalizar_contacto(color))
    .bind(km_actual)
    .bind(normalizar_contacto(notas))
    .execute(pool)
    .await
    .map_err(err)?;

    obtener_vehiculo(pool, res.last_insert_rowid()).await
}

#[allow(clippy::too_many_arguments)]
pub async fn actualizar_vehiculo(
    pool: &SqlitePool,
    id: i64,
    cliente_id: i64,
    patente: &str,
    marca: &str,
    modelo: &str,
    anio: Option<i64>,
    color: Option<&str>,
    km_actual: i64,
    notas: Option<&str>,
) -> Result<Vehiculo, String> {
    let patente = normalizar_patente(patente)?;
    let marca = marca.trim();
    let modelo = modelo.trim();
    if marca.is_empty() {
        return Err("La marca es obligatoria.".into());
    }
    if modelo.is_empty() {
        return Err("El modelo es obligatorio.".into());
    }
    validar_largo_opcional(Some(marca), "La marca", MAX_MARCA)?;
    validar_largo_opcional(Some(modelo), "El modelo", MAX_MODELO)?;
    validar_anio(anio)?;
    validar_largo_opcional(color, "El color", MAX_COLOR)?;
    validar_km(km_actual)?;
    validar_largo_opcional(notas, "Las notas", MAX_NOTAS_VEHICULO)?;

    if !existe_cliente(pool, cliente_id).await? {
        return Err("Elegí un cliente válido para el vehículo.".into());
    }
    if patente_ocupada(pool, &patente, Some(id)).await? {
        return Err(format!("Ya hay otro vehículo con la patente {patente}."));
    }

    let maximo = km_maximo_registrado(pool, id).await?;
    if km_actual < maximo {
        return Err(format!(
            "El kilometraje no puede ser menor al último registrado en una orden ({maximo} km)."
        ));
    }

    let res = sqlx::query(
        "UPDATE vehiculos
            SET cliente_id = ?, patente = ?, marca = ?, modelo = ?, anio = ?,
                color = ?, km_actual = ?, notas = ?
          WHERE id = ?",
    )
    .bind(cliente_id)
    .bind(&patente)
    .bind(marca)
    .bind(modelo)
    .bind(anio)
    .bind(normalizar_contacto(color))
    .bind(km_actual)
    .bind(normalizar_contacto(notas))
    .bind(id)
    .execute(pool)
    .await
    .map_err(err)?;

    if res.rows_affected() == 0 {
        return Err("Vehículo no encontrado.".into());
    }
    obtener_vehiculo(pool, id).await
}

pub async fn eliminar_vehiculo(pool: &SqlitePool, id: i64) -> Result<(), String> {
    let mut tx = pool.begin().await.map_err(err)?;

    let ordenes: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM ordenes WHERE vehiculo_id = ?")
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .map_err(err)?;

    if ordenes > 0 {
        return Err(format!(
            "No se puede eliminar: el vehículo tiene {ordenes} orden(es) de trabajo. \
             El historial se conserva."
        ));
    }

    let res = sqlx::query("DELETE FROM vehiculos WHERE id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(err)?;

    if res.rows_affected() == 0 {
        return Err("Vehículo no encontrado.".into());
    }

    tx.commit().await.map_err(err)?;
    Ok(())
}

// ---------- wrappers de Tauri ----------
// Los argumentos llegan en camelCase desde JS; los structs salen en snake_case.

#[tauri::command]
pub async fn cliente_listar(
    state: tauri::State<'_, DbState>,
    busqueda: Option<String>,
) -> Result<Vec<Cliente>, String> {
    listar_clientes(&state.pool, busqueda.as_deref()).await
}

#[tauri::command]
pub async fn cliente_crear(
    state: tauri::State<'_, DbState>,
    nombre: String,
    telefono: Option<String>,
    email: Option<String>,
    notas: Option<String>,
) -> Result<Cliente, String> {
    crear_cliente(
        &state.pool,
        &nombre,
        telefono.as_deref(),
        email.as_deref(),
        notas.as_deref(),
    )
    .await
}

#[tauri::command]
pub async fn cliente_actualizar(
    state: tauri::State<'_, DbState>,
    id: i64,
    nombre: String,
    telefono: Option<String>,
    email: Option<String>,
    notas: Option<String>,
) -> Result<Cliente, String> {
    actualizar_cliente(
        &state.pool,
        id,
        &nombre,
        telefono.as_deref(),
        email.as_deref(),
        notas.as_deref(),
    )
    .await
}

#[tauri::command]
pub async fn cliente_eliminar(state: tauri::State<'_, DbState>, id: i64) -> Result<(), String> {
    eliminar_cliente(&state.pool, id).await
}

#[tauri::command]
pub async fn vehiculo_listar(
    state: tauri::State<'_, DbState>,
    busqueda: Option<String>,
) -> Result<Vec<Vehiculo>, String> {
    listar_vehiculos(&state.pool, busqueda.as_deref()).await
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn vehiculo_crear(
    state: tauri::State<'_, DbState>,
    cliente_id: i64,
    patente: String,
    marca: String,
    modelo: String,
    anio: Option<i64>,
    color: Option<String>,
    km_actual: i64,
    notas: Option<String>,
) -> Result<Vehiculo, String> {
    crear_vehiculo(
        &state.pool,
        cliente_id,
        &patente,
        &marca,
        &modelo,
        anio,
        color.as_deref(),
        km_actual,
        notas.as_deref(),
    )
    .await
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn vehiculo_actualizar(
    state: tauri::State<'_, DbState>,
    id: i64,
    cliente_id: i64,
    patente: String,
    marca: String,
    modelo: String,
    anio: Option<i64>,
    color: Option<String>,
    km_actual: i64,
    notas: Option<String>,
) -> Result<Vehiculo, String> {
    actualizar_vehiculo(
        &state.pool,
        id,
        cliente_id,
        &patente,
        &marca,
        &modelo,
        anio,
        color.as_deref(),
        km_actual,
        notas.as_deref(),
    )
    .await
}

#[tauri::command]
pub async fn vehiculo_eliminar(state: tauri::State<'_, DbState>, id: i64) -> Result<(), String> {
    eliminar_vehiculo(&state.pool, id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::init_memory_db;

    async fn pool_interno() -> SqlitePool {
        init_memory_db().await.expect("falló la migración")
    }

    async fn cliente_de_prueba(pool: &SqlitePool) -> i64 {
        crear_cliente(pool, "Ana Pérez", Some("11 5555-1234"), None, None)
            .await
            .unwrap()
            .id
    }

    async fn vehiculo_de_prueba(pool: &SqlitePool, cliente_id: i64) -> i64 {
        crear_vehiculo(
            pool,
            cliente_id,
            "ab 123 cd",
            "Fiat",
            "Cronos",
            Some(2019),
            Some("Gris"),
            45_000,
            None,
        )
        .await
        .unwrap()
        .id
    }

    #[tokio::test]
    async fn crear_cliente_guarda_los_datos_y_recorta_espacios() {
        let pool = pool_interno().await;

        let c = crear_cliente(&pool, "  Ana Pérez  ", Some("  11 5555-1234 "), None, None)
            .await
            .unwrap();

        assert_eq!(c.nombre, "Ana Pérez");
        assert_eq!(c.telefono.as_deref(), Some("11 5555-1234"));
        assert_eq!(c.vehiculos, 0);
    }

    #[tokio::test]
    async fn un_cliente_sin_nombre_es_rechazado() {
        let pool = pool_interno().await;

        let resultado = crear_cliente(&pool, "   ", None, None, None).await;

        assert!(resultado.is_err());
        assert!(resultado.unwrap_err().contains("obligatorio"));
    }

    #[tokio::test]
    async fn un_email_invalido_es_rechazado() {
        let pool = pool_interno().await;

        let resultado = crear_cliente(&pool, "Ana", None, Some("ana-arroba-nada"), None).await;

        assert!(resultado.is_err());
        assert!(resultado.unwrap_err().contains("no es un email válido"));
    }

    #[tokio::test]
    async fn la_busqueda_de_clientes_encuentra_por_telefono() {
        let pool = pool_interno().await;
        cliente_de_prueba(&pool).await;
        crear_cliente(&pool, "Bruno Gómez", Some("11 4444-9999"), None, None)
            .await
            .unwrap();

        let encontrados = listar_clientes(&pool, Some("4444")).await.unwrap();

        assert_eq!(encontrados.len(), 1);
        assert_eq!(encontrados[0].nombre, "Bruno Gómez");
    }

    #[tokio::test]
    async fn el_porcentaje_en_la_busqueda_no_actua_como_comodin() {
        let pool = pool_interno().await;
        cliente_de_prueba(&pool).await;

        let encontrados = listar_clientes(&pool, Some("%")).await.unwrap();

        assert!(encontrados.is_empty(), "el % debió buscarse literalmente");
    }

    #[tokio::test]
    async fn no_se_puede_eliminar_un_cliente_con_vehiculos() {
        let pool = pool_interno().await;
        let cliente = cliente_de_prueba(&pool).await;
        vehiculo_de_prueba(&pool, cliente).await;

        let resultado = eliminar_cliente(&pool, cliente).await;

        assert!(resultado.is_err());
        assert!(resultado.unwrap_err().contains("1 vehículo"));
    }

    #[tokio::test]
    async fn se_puede_eliminar_un_cliente_sin_vehiculos() {
        let pool = pool_interno().await;
        let cliente = cliente_de_prueba(&pool).await;

        eliminar_cliente(&pool, cliente).await.unwrap();

        assert!(listar_clientes(&pool, None).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn la_patente_se_guarda_normalizada() {
        let pool = pool_interno().await;
        let cliente = cliente_de_prueba(&pool).await;

        // "ab 123 cd" debe quedar como "AB123CD".
        let v = vehiculo_de_prueba(&pool, cliente).await;
        let guardado = obtener_vehiculo(&pool, v).await.unwrap();

        assert_eq!(guardado.patente, "AB123CD");
        assert_eq!(guardado.cliente, "Ana Pérez");
        assert_eq!(guardado.km_actual, 45_000);
    }

    #[tokio::test]
    async fn no_se_pueden_registrar_dos_vehiculos_con_la_misma_patente() {
        let pool = pool_interno().await;
        let cliente = cliente_de_prueba(&pool).await;
        vehiculo_de_prueba(&pool, cliente).await;

        let resultado = crear_vehiculo(
            &pool, cliente, "AB123CD", "Renault", "Clio", None, None, 0, None,
        )
        .await;

        assert!(resultado.is_err());
        assert!(resultado.unwrap_err().contains("AB123CD"));
    }

    #[tokio::test]
    async fn una_patente_muy_corta_es_rechazada() {
        let pool = pool_interno().await;
        let cliente = cliente_de_prueba(&pool).await;

        let resultado =
            crear_vehiculo(&pool, cliente, "AB1", "Fiat", "Cronos", None, None, 0, None).await;

        assert!(resultado.is_err());
        assert!(resultado.unwrap_err().contains("entre 5 y 8"));
    }

    #[tokio::test]
    async fn no_se_puede_cargar_un_vehiculo_a_un_cliente_inexistente() {
        let pool = pool_interno().await;

        let resultado =
            crear_vehiculo(&pool, 999, "AB123CD", "Fiat", "Cronos", None, None, 0, None).await;

        assert!(resultado.is_err());
        assert!(resultado.unwrap_err().contains("cliente válido"));
    }

    #[tokio::test]
    async fn el_kilometraje_no_puede_bajar_del_registrado_en_una_orden() {
        let pool = pool_interno().await;
        let cliente = cliente_de_prueba(&pool).await;
        let vehiculo = vehiculo_de_prueba(&pool, cliente).await;
        sqlx::query(
            "INSERT INTO ordenes (numero, vehiculo_id, cliente_id, km_ingreso)
             VALUES ('OT-2026-0001', ?, ?, 52000)",
        )
        .bind(vehiculo)
        .bind(cliente)
        .execute(&pool)
        .await
        .unwrap();

        let resultado = actualizar_vehiculo(
            &pool,
            vehiculo,
            cliente,
            "AB123CD",
            "Fiat",
            "Cronos",
            Some(2019),
            None,
            50_000, // menor a los 52.000 de la orden
            None,
        )
        .await;

        assert!(resultado.is_err());
        assert!(resultado.unwrap_err().contains("52000"));
    }

    #[tokio::test]
    async fn no_se_puede_eliminar_un_vehiculo_con_ordenes() {
        let pool = pool_interno().await;
        let cliente = cliente_de_prueba(&pool).await;
        let vehiculo = vehiculo_de_prueba(&pool, cliente).await;
        sqlx::query(
            "INSERT INTO ordenes (numero, vehiculo_id, cliente_id, km_ingreso)
             VALUES ('OT-2026-0001', ?, ?, 45000)",
        )
        .bind(vehiculo)
        .bind(cliente)
        .execute(&pool)
        .await
        .unwrap();

        let resultado = eliminar_vehiculo(&pool, vehiculo).await;

        assert!(resultado.is_err());
        assert!(resultado.unwrap_err().contains("1 orden"));
    }

    #[tokio::test]
    async fn cambiar_el_dueno_actualiza_la_ficha_del_vehiculo() {
        let pool = pool_interno().await;
        let original = cliente_de_prueba(&pool).await;
        let vehiculo = vehiculo_de_prueba(&pool, original).await;
        let nuevo = crear_cliente(&pool, "Bruno Gómez", None, None, None)
            .await
            .unwrap()
            .id;

        let actualizado = actualizar_vehiculo(
            &pool,
            vehiculo,
            nuevo,
            "AB123CD",
            "Fiat",
            "Cronos",
            Some(2019),
            Some("Gris"),
            46_000,
            None,
        )
        .await
        .unwrap();

        assert_eq!(actualizado.cliente_id, nuevo);
        assert_eq!(actualizado.cliente, "Bruno Gómez");
        assert_eq!(actualizado.km_actual, 46_000);
    }
}
