use sqlx::SqlitePool;

use crate::DbState;
use crate::models::{
    Cliente, HistorialOrden, Orden, Presupuesto, PresupuestoItem, Reparacion, Vehiculo,
};

const MAX_NOMBRE: usize = 120;
const MAX_TELEFONO: usize = 40;
const MAX_EMAIL: usize = 254;
const MAX_NOTAS_CLIENTE: usize = 1000;
const MAX_MARCA: usize = 40;
const MAX_MODELO: usize = 60;
const MAX_COLOR: usize = 30;
const MAX_NOTAS_VEHICULO: usize = 1000;
const ANIO_MIN: i64 = 1900;
const ANIO_MAX: i64 = 2100;
/// Tope de cordura: ningún vehículo de taller real llega a 10 millones de km.
/// Evita que un dedazo (km pegados de otro lado) rompa los totales.
const MAX_KM: i64 = 10_000_000;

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
            } else if msg.contains("CHECK constraint failed") {
                "Alguno de los datos no es válido. Revisá los campos e intentá de nuevo.".into()
            } else if msg.contains("NOT NULL constraint failed") {
                "Faltó completar un dato obligatorio.".into()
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
    if km > MAX_KM {
        return Err(format!("El kilometraje no puede superar los {MAX_KM} km."));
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

    // Puede no tener vehículos y aun así figurar como dueño en órdenes viejas
    // (el vehículo se transfirió a otro cliente). Esas órdenes son historial.
    let ordenes: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM ordenes WHERE cliente_id = ?")
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .map_err(err)?;

    if ordenes > 0 {
        return Err(format!(
            "No se puede eliminar: el cliente tiene {ordenes} orden(es) de trabajo en el \
             historial. Conservalo para no perder esos registros."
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

// ---------- órdenes de trabajo ----------

const ESTADOS: [&str; 7] = [
    "ingresado",
    "presupuestado",
    "esperando_repuesto",
    "en_reparacion",
    "terminado",
    "entregado",
    "cancelado",
];

const MAX_TEXTO_ORDEN: usize = 2000;

/// Transiciones permitidas. `entregado` es terminal: es el registro histórico.
const TRANSICIONES: [(&str, &[&str]); 7] = [
    (
        "ingresado",
        &[
            "presupuestado",
            "en_reparacion",
            "esperando_repuesto",
            "cancelado",
        ],
    ),
    (
        "presupuestado",
        &["en_reparacion", "esperando_repuesto", "cancelado"],
    ),
    ("esperando_repuesto", &["en_reparacion", "cancelado"]),
    (
        "en_reparacion",
        &["terminado", "esperando_repuesto", "cancelado"],
    ),
    ("terminado", &["entregado", "en_reparacion", "cancelado"]),
    ("entregado", &[]),
    // Reactivar una orden cancelada es explícito: vuelve a empezar.
    ("cancelado", &["ingresado"]),
];

const ORDEN_SQL: &str = "
    SELECT o.id, o.numero, o.vehiculo_id, o.cliente_id,
           v.patente, v.marca || ' ' || v.modelo AS vehiculo,
           c.nombre AS cliente,
           o.estado, o.fecha_ingreso, o.fecha_estimada, o.fecha_entrega,
           o.km_ingreso, o.falla_reportada, o.diagnostico, o.notas,
           (SELECT COUNT(*) FROM presupuestos p WHERE p.orden_id = o.id) AS presupuestos,
           (SELECT COUNT(*) FROM reparaciones r WHERE r.orden_id = o.id) AS reparaciones
    FROM ordenes o
    JOIN vehiculos v ON v.id = o.vehiculo_id
    JOIN clientes c ON c.id = o.cliente_id";

fn transiciones_permitidas(estado: &str) -> &'static [&'static str] {
    TRANSICIONES
        .iter()
        .find(|(e, _)| *e == estado)
        .map(|(_, t)| *t)
        .unwrap_or(&[])
}

fn validar_fecha(fecha: &str) -> Result<(), String> {
    let invalida = || format!("\"{fecha}\" no es una fecha válida (YYYY-MM-DD).");
    let bytes = fecha.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return Err(invalida());
    }
    let anio: i32 = fecha[0..4].parse().map_err(|_| invalida())?;
    let mes: u32 = fecha[5..7].parse().map_err(|_| invalida())?;
    let dia: u32 = fecha[8..10].parse().map_err(|_| invalida())?;
    if !(1..=12).contains(&mes) {
        return Err(invalida());
    }
    let bisiesto = (anio % 4 == 0 && anio % 100 != 0) || anio % 400 == 0;
    let dias = match mes {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if bisiesto => 29,
        _ => 28,
    };
    if !(1..=dias).contains(&dia) {
        return Err(invalida());
    }
    Ok(())
}

/// Correlativo legible por año: OT-2026-0001, OT-2026-0002…
async fn siguiente_numero(pool: &SqlitePool) -> Result<String, String> {
    let anio: String = sqlx::query_scalar("SELECT strftime('%Y', 'now', 'localtime')")
        .fetch_one(pool)
        .await
        .map_err(err)?;
    let prefijo = format!("OT-{anio}-");
    // substr(numero, 9) saltea "OT-AAAA-" (8 caracteres).
    let ultimo: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(CAST(substr(numero, 9) AS INTEGER)), 0)
           FROM ordenes WHERE numero LIKE ?",
    )
    .bind(format!("{prefijo}%"))
    .fetch_one(pool)
    .await
    .map_err(err)?;
    Ok(format!("{prefijo}{:04}", ultimo + 1))
}

async fn obtener_orden(pool: &SqlitePool, id: i64) -> Result<Orden, String> {
    sqlx::query_as::<_, Orden>(&format!("{ORDEN_SQL} WHERE o.id = ?"))
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(err)?
        .ok_or_else(|| "Orden de trabajo no encontrada.".into())
}

pub async fn listar_ordenes(
    pool: &SqlitePool,
    estado: Option<&str>,
    busqueda: Option<&str>,
) -> Result<Vec<Orden>, String> {
    let estado = estado.map(str::trim).filter(|s| !s.is_empty());
    if let Some(e) = estado
        && !ESTADOS.contains(&e)
    {
        return Err(format!("Estado desconocido: \"{e}\"."));
    }
    let patron = busqueda
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(patron_busqueda);

    // Parámetros numerados: ?1 estado, ?2 búsqueda. Cada uno se usa varias veces.
    sqlx::query_as::<_, Orden>(&format!(
        "{ORDEN_SQL}
         WHERE (?1 IS NULL OR o.estado = ?1)
           AND (?2 IS NULL
                OR o.numero LIKE ?2 ESCAPE '\\'
                OR v.patente LIKE ?2 ESCAPE '\\'
                OR v.marca LIKE ?2 ESCAPE '\\'
                OR v.modelo LIKE ?2 ESCAPE '\\'
                OR c.nombre LIKE ?2 ESCAPE '\\'
                OR COALESCE(o.falla_reportada, '') LIKE ?2 ESCAPE '\\')
         ORDER BY o.id DESC"
    ))
    .bind(estado)
    .bind(patron)
    .fetch_all(pool)
    .await
    .map_err(err)
}

pub async fn crear_orden(
    pool: &SqlitePool,
    vehiculo_id: i64,
    km_ingreso: i64,
    falla_reportada: Option<&str>,
    fecha_estimada: Option<&str>,
    notas: Option<&str>,
) -> Result<Orden, String> {
    validar_km(km_ingreso)?;
    validar_largo_opcional(falla_reportada, "La falla reportada", MAX_TEXTO_ORDEN)?;
    validar_largo_opcional(notas, "Las notas", MAX_TEXTO_ORDEN)?;
    if let Some(f) = fecha_estimada.map(str::trim).filter(|s| !s.is_empty()) {
        validar_fecha(f)?;
    }

    let Some((cliente_id, km_actual)) =
        sqlx::query_as::<_, (i64, i64)>("SELECT cliente_id, km_actual FROM vehiculos WHERE id = ?")
            .bind(vehiculo_id)
            .fetch_optional(pool)
            .await
            .map_err(err)?
    else {
        return Err("Elegí un vehículo válido para la orden.".into());
    };

    if km_ingreso < km_actual {
        return Err(format!(
            "El kilometraje de ingreso no puede ser menor al registrado en el vehículo ({km_actual} km)."
        ));
    }

    let numero = siguiente_numero(pool).await?;

    let res = sqlx::query(
        "INSERT INTO ordenes
             (numero, vehiculo_id, cliente_id, km_ingreso, falla_reportada,
              fecha_estimada, notas)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&numero)
    .bind(vehiculo_id)
    .bind(cliente_id)
    .bind(km_ingreso)
    .bind(normalizar_contacto(falla_reportada))
    .bind(normalizar_contacto(fecha_estimada))
    .bind(normalizar_contacto(notas))
    .execute(pool)
    .await
    .map_err(err)?;

    obtener_orden(pool, res.last_insert_rowid()).await
}

/// Edita la ficha de la orden. Solo mientras la orden está abierta: una orden
/// `entregado` o `cancelado` es terminal y su ficha no se toca. `km_ingreso` además
/// solo se corrige en `ingresado`: después pasa a ser un dato histórico.
pub async fn actualizar_orden(
    pool: &SqlitePool,
    id: i64,
    falla_reportada: Option<&str>,
    diagnostico: Option<&str>,
    notas: Option<&str>,
    fecha_estimada: Option<&str>,
    km_ingreso: Option<i64>,
) -> Result<Orden, String> {
    let (estado, vehiculo_id): (String, i64) =
        sqlx::query_as("SELECT estado, vehiculo_id FROM ordenes WHERE id = ?")
            .bind(id)
            .fetch_optional(pool)
            .await
            .map_err(err)?
            .ok_or_else(|| "Orden de trabajo no encontrada.".to_string())?;

    if matches!(estado.as_str(), "entregado" | "cancelado") {
        return Err(format!(
            "No se puede editar una orden en estado \"{estado}\": la orden está cerrada. \
             Abrí una orden nueva si necesitás corregir algo."
        ));
    }

    validar_largo_opcional(falla_reportada, "La falla reportada", MAX_TEXTO_ORDEN)?;
    validar_largo_opcional(diagnostico, "El diagnóstico", MAX_TEXTO_ORDEN)?;
    validar_largo_opcional(notas, "Las notas", MAX_TEXTO_ORDEN)?;
    if let Some(f) = fecha_estimada.map(str::trim).filter(|s| !s.is_empty()) {
        validar_fecha(f)?;
    }

    if let Some(km) = km_ingreso {
        validar_km(km)?;
        if estado != "ingresado" {
            return Err(
                "El kilometraje de ingreso solo se puede corregir mientras la orden está \
                 en estado \"ingresado\"."
                    .into(),
            );
        }
        let km_actual: i64 = sqlx::query_scalar("SELECT km_actual FROM vehiculos WHERE id = ?")
            .bind(vehiculo_id)
            .fetch_one(pool)
            .await
            .map_err(err)?;
        if km < km_actual {
            return Err(format!(
                "El kilometraje de ingreso no puede ser menor al registrado en el vehículo ({km_actual} km)."
            ));
        }
    }

    sqlx::query(
        "UPDATE ordenes
            SET falla_reportada = ?, diagnostico = ?, notas = ?, fecha_estimada = ?,
                km_ingreso = COALESCE(?, km_ingreso),
                actualizado_en = datetime('now')
          WHERE id = ?",
    )
    .bind(normalizar_contacto(falla_reportada))
    .bind(normalizar_contacto(diagnostico))
    .bind(normalizar_contacto(notas))
    .bind(normalizar_contacto(fecha_estimada))
    .bind(km_ingreso)
    .bind(id)
    .execute(pool)
    .await
    .map_err(err)?;

    obtener_orden(pool, id).await
}

pub async fn cambiar_estado_orden(
    pool: &SqlitePool,
    id: i64,
    nuevo: &str,
) -> Result<Orden, String> {
    if !ESTADOS.contains(&nuevo) {
        return Err(format!("Estado desconocido: \"{nuevo}\"."));
    }

    let mut tx = pool.begin().await.map_err(err)?;

    let actual: String = sqlx::query_scalar("SELECT estado FROM ordenes WHERE id = ?")
        .bind(id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(err)?
        .ok_or_else(|| "Orden de trabajo no encontrada.".to_string())?;

    if actual == nuevo {
        return Err(format!("La orden ya está en estado \"{nuevo}\"."));
    }
    if !transiciones_permitidas(&actual).contains(&nuevo) {
        return Err(format!(
            "No se puede pasar de \"{actual}\" a \"{nuevo}\" directamente."
        ));
    }

    // "Presupuestado" tiene que significar que hay un presupuesto real detrás.
    if nuevo == "presupuestado" {
        let presupuestos: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM presupuestos WHERE orden_id = ?")
                .bind(id)
                .fetch_one(&mut *tx)
                .await
                .map_err(err)?;
        if presupuestos == 0 {
            return Err(
                "Para pasar la orden a \"presupuestado\" primero creá un presupuesto para \
                 esta orden."
                    .into(),
            );
        }
    }

    sqlx::query("UPDATE ordenes SET estado = ?, actualizado_en = datetime('now') WHERE id = ?")
        .bind(nuevo)
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(err)?;

    // Al entregar: fecha de entrega y el odómetro del vehículo quedan al día.
    if nuevo == "entregado" {
        sqlx::query(
            "UPDATE ordenes
                SET fecha_entrega = COALESCE(fecha_entrega, date('now', 'localtime'))
              WHERE id = ?",
        )
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(err)?;

        sqlx::query(
            "UPDATE vehiculos
                SET km_actual = MAX(km_actual, (SELECT km_ingreso FROM ordenes WHERE id = ?))
              WHERE id = (SELECT vehiculo_id FROM ordenes WHERE id = ?)",
        )
        .bind(id)
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(err)?;
    }

    tx.commit().await.map_err(err)?;
    obtener_orden(pool, id).await
}

pub async fn eliminar_orden(pool: &SqlitePool, id: i64) -> Result<(), String> {
    let mut tx = pool.begin().await.map_err(err)?;

    let (estado, presupuestos, reparaciones): (String, i64, i64) = sqlx::query_as(
        "SELECT o.estado,
                (SELECT COUNT(*) FROM presupuestos p WHERE p.orden_id = o.id),
                (SELECT COUNT(*) FROM reparaciones r WHERE r.orden_id = o.id)
           FROM ordenes o WHERE o.id = ?",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(err)?
    .ok_or_else(|| "Orden de trabajo no encontrada.".to_string())?;

    if presupuestos > 0 || reparaciones > 0 {
        return Err(format!(
            "No se puede eliminar: la orden tiene {presupuestos} presupuesto(s) y \
             {reparaciones} reparación(es) registradas."
        ));
    }
    if !matches!(estado.as_str(), "ingresado" | "cancelado") {
        return Err(format!(
            "Solo se pueden eliminar órdenes en estado \"ingresado\" o \"cancelado\"; \
             esta está en \"{estado}\"."
        ));
    }

    sqlx::query("DELETE FROM ordenes WHERE id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(err)?;

    tx.commit().await.map_err(err)?;
    Ok(())
}

// ---------- presupuestos ----------

const ESTADOS_PRESUPUESTO: [&str; 5] = ["borrador", "enviado", "aprobado", "rechazado", "vencido"];

const TIPOS_ITEM: [&str; 2] = ["repuesto", "mano_obra"];

const MAX_DESCRIPCION_ITEM: usize = 200;
const MAX_CANTIDAD: f64 = 100_000.0;
/// Tope de cordura: mil millones de pesos por unidad.
const MAX_PRECIO_CENTAVOS: i64 = 100_000_000_000;

/// Transiciones del presupuesto. `aprobado` es terminal: es lo que se cobra.
const TRANSICIONES_PRESUPUESTO: [(&str, &[&str]); 5] = [
    ("borrador", &["enviado"]),
    ("enviado", &["aprobado", "rechazado", "vencido"]),
    ("aprobado", &[]),
    // Rechazado o vencido se rehacen: vuelven a borrador para corregir los ítems.
    ("rechazado", &["borrador"]),
    ("vencido", &["borrador"]),
];

const PRESUPUESTO_SQL: &str = "
    SELECT p.id, p.orden_id, o.numero, v.patente,
           v.marca || ' ' || v.modelo AS vehiculo,
           c.nombre AS cliente,
           p.estado, p.validez_hasta, p.notas,
           date(p.creado_en, 'localtime') AS creado_en,
           (SELECT COUNT(*) FROM presupuesto_items i WHERE i.presupuesto_id = p.id) AS items,
           COALESCE((SELECT CAST(ROUND(SUM(i.cantidad * i.precio_unitario_centavos)) AS INTEGER)
                       FROM presupuesto_items i WHERE i.presupuesto_id = p.id), 0) AS total_centavos
    FROM presupuestos p
    JOIN ordenes o ON o.id = p.orden_id
    JOIN vehiculos v ON v.id = o.vehiculo_id
    JOIN clientes c ON c.id = o.cliente_id";

const ITEM_SQL: &str = "
    SELECT id, presupuesto_id, tipo, descripcion, cantidad, precio_unitario_centavos,
           CAST(ROUND(cantidad * precio_unitario_centavos) AS INTEGER) AS subtotal_centavos
    FROM presupuesto_items";

fn transiciones_presupuesto(estado: &str) -> &'static [&'static str] {
    TRANSICIONES_PRESUPUESTO
        .iter()
        .find(|(e, _)| *e == estado)
        .map(|(_, t)| *t)
        .unwrap_or(&[])
}

fn validar_item(
    tipo: &str,
    descripcion: &str,
    cantidad: f64,
    precio_unitario_centavos: i64,
) -> Result<(), String> {
    if !TIPOS_ITEM.contains(&tipo) {
        return Err(format!("Tipo de ítem desconocido: \"{tipo}\"."));
    }
    if descripcion.trim().is_empty() {
        return Err("La descripción del ítem es obligatoria.".into());
    }
    if descripcion.trim().chars().count() > MAX_DESCRIPCION_ITEM {
        return Err(format!(
            "La descripción no puede superar los {MAX_DESCRIPCION_ITEM} caracteres."
        ));
    }
    if !cantidad.is_finite() || cantidad <= 0.0 {
        return Err("La cantidad tiene que ser mayor a cero.".into());
    }
    if cantidad > MAX_CANTIDAD {
        return Err(format!("La cantidad no puede superar {MAX_CANTIDAD}."));
    }
    if precio_unitario_centavos < 0 {
        return Err("El precio no puede ser negativo.".into());
    }
    if precio_unitario_centavos > MAX_PRECIO_CENTAVOS {
        return Err("El precio es demasiado alto.".into());
    }
    Ok(())
}

async fn obtener_presupuesto(pool: &SqlitePool, id: i64) -> Result<Presupuesto, String> {
    sqlx::query_as::<_, Presupuesto>(&format!("{PRESUPUESTO_SQL} WHERE p.id = ?"))
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(err)?
        .ok_or_else(|| "Presupuesto no encontrado.".into())
}

async fn estado_presupuesto(pool: &SqlitePool, id: i64) -> Result<String, String> {
    sqlx::query_scalar("SELECT estado FROM presupuestos WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(err)?
        .ok_or_else(|| "Presupuesto no encontrado.".to_string())
}

/// Los ítems y la ficha solo se tocan en borrador. Enviado o aprobado es un
/// documento que ya salió del taller: se corrige reabriéndolo, no editándolo.
async fn exigir_borrador(pool: &SqlitePool, id: i64, accion: &str) -> Result<(), String> {
    let estado = estado_presupuesto(pool, id).await?;
    if estado != "borrador" {
        return Err(format!(
            "Solo se puede {accion} un presupuesto en estado \"borrador\"; \
             este está en \"{estado}\"."
        ));
    }
    Ok(())
}

pub async fn listar_presupuestos(
    pool: &SqlitePool,
    estado: Option<&str>,
) -> Result<Vec<Presupuesto>, String> {
    let estado = estado.map(str::trim).filter(|s| !s.is_empty());
    if let Some(e) = estado
        && !ESTADOS_PRESUPUESTO.contains(&e)
    {
        return Err(format!("Estado desconocido: \"{e}\"."));
    }

    sqlx::query_as::<_, Presupuesto>(&format!(
        "{PRESUPUESTO_SQL}
         WHERE (?1 IS NULL OR p.estado = ?1)
         ORDER BY p.id DESC"
    ))
    .bind(estado)
    .fetch_all(pool)
    .await
    .map_err(err)
}

pub async fn crear_presupuesto(
    pool: &SqlitePool,
    orden_id: i64,
    validez_hasta: Option<&str>,
    notas: Option<&str>,
) -> Result<Presupuesto, String> {
    validar_largo_opcional(notas, "Las notas", MAX_TEXTO_ORDEN)?;
    if let Some(f) = validez_hasta.map(str::trim).filter(|s| !s.is_empty()) {
        validar_fecha(f)?;
    }

    let estado_orden: Option<String> =
        sqlx::query_scalar("SELECT estado FROM ordenes WHERE id = ?")
            .bind(orden_id)
            .fetch_optional(pool)
            .await
            .map_err(err)?;
    let Some(estado_orden) = estado_orden else {
        return Err("Elegí una orden de trabajo válida.".into());
    };
    if matches!(estado_orden.as_str(), "entregado" | "cancelado") {
        return Err(format!(
            "No se puede presupuestar una orden en estado \"{estado_orden}\": \
             abrí una orden nueva."
        ));
    }

    let res =
        sqlx::query("INSERT INTO presupuestos (orden_id, validez_hasta, notas) VALUES (?, ?, ?)")
            .bind(orden_id)
            .bind(normalizar_contacto(validez_hasta))
            .bind(normalizar_contacto(notas))
            .execute(pool)
            .await
            .map_err(err)?;

    obtener_presupuesto(pool, res.last_insert_rowid()).await
}

pub async fn actualizar_presupuesto(
    pool: &SqlitePool,
    id: i64,
    validez_hasta: Option<&str>,
    notas: Option<&str>,
) -> Result<Presupuesto, String> {
    validar_largo_opcional(notas, "Las notas", MAX_TEXTO_ORDEN)?;
    if let Some(f) = validez_hasta.map(str::trim).filter(|s| !s.is_empty()) {
        validar_fecha(f)?;
    }
    exigir_borrador(pool, id, "editar").await?;

    sqlx::query(
        "UPDATE presupuestos
            SET validez_hasta = ?, notas = ?, actualizado_en = datetime('now')
          WHERE id = ?",
    )
    .bind(normalizar_contacto(validez_hasta))
    .bind(normalizar_contacto(notas))
    .bind(id)
    .execute(pool)
    .await
    .map_err(err)?;

    obtener_presupuesto(pool, id).await
}

pub async fn cambiar_estado_presupuesto(
    pool: &SqlitePool,
    id: i64,
    nuevo: &str,
) -> Result<Presupuesto, String> {
    if !ESTADOS_PRESUPUESTO.contains(&nuevo) {
        return Err(format!("Estado desconocido: \"{nuevo}\"."));
    }

    let actual = estado_presupuesto(pool, id).await?;
    if actual == nuevo {
        return Err(format!("El presupuesto ya está en estado \"{nuevo}\"."));
    }
    if !transiciones_presupuesto(&actual).contains(&nuevo) {
        return Err(format!(
            "No se puede pasar de \"{actual}\" a \"{nuevo}\" directamente."
        ));
    }
    if nuevo == "enviado" {
        let items: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM presupuesto_items WHERE presupuesto_id = ?")
                .bind(id)
                .fetch_one(pool)
                .await
                .map_err(err)?;
        if items == 0 {
            return Err("Agregá al menos un ítem antes de enviar el presupuesto.".into());
        }
    }

    // Cambiar el presupuesto y, si se envía, el estado de su orden van juntos.
    let mut tx = pool.begin().await.map_err(err)?;

    sqlx::query(
        "UPDATE presupuestos SET estado = ?, actualizado_en = datetime('now') WHERE id = ?",
    )
    .bind(nuevo)
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(err)?;

    // Enviar el presupuesto al cliente es el momento en que la orden queda
    // "presupuestado". No pisa una orden que ya avanzó más allá (por ejemplo,
    // que ya está en reparación).
    if nuevo == "enviado" {
        sqlx::query(
            "UPDATE ordenes
                SET estado = 'presupuestado', actualizado_en = datetime('now')
              WHERE estado = 'ingresado'
                AND id = (SELECT orden_id FROM presupuestos WHERE id = ?)",
        )
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(err)?;
    }

    tx.commit().await.map_err(err)?;
    obtener_presupuesto(pool, id).await
}

pub async fn eliminar_presupuesto(pool: &SqlitePool, id: i64) -> Result<(), String> {
    exigir_borrador(pool, id, "eliminar").await?;

    let mut tx = pool.begin().await.map_err(err)?;

    let orden_id: i64 = sqlx::query_scalar("SELECT orden_id FROM presupuestos WHERE id = ?")
        .bind(id)
        .fetch_one(&mut *tx)
        .await
        .map_err(err)?;

    // Los ítems se van en cascada (FK con ON DELETE CASCADE).
    sqlx::query("DELETE FROM presupuestos WHERE id = ?")
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(err)?;

    // Si era el último presupuesto de una orden marcada "presupuestado",
    // la orden vuelve a "ingresado": ya no tiene presupuesto que la respalde.
    sqlx::query(
        "UPDATE ordenes
            SET estado = 'ingresado', actualizado_en = datetime('now')
          WHERE id = ?
            AND estado = 'presupuestado'
            AND NOT EXISTS (SELECT 1 FROM presupuestos WHERE orden_id = ?)",
    )
    .bind(orden_id)
    .bind(orden_id)
    .execute(&mut *tx)
    .await
    .map_err(err)?;

    tx.commit().await.map_err(err)?;
    Ok(())
}

async fn obtener_item(pool: &SqlitePool, id: i64) -> Result<PresupuestoItem, String> {
    sqlx::query_as::<_, PresupuestoItem>(&format!("{ITEM_SQL} WHERE id = ?"))
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(err)?
        .ok_or_else(|| "Ítem del presupuesto no encontrado.".into())
}

pub async fn listar_items(
    pool: &SqlitePool,
    presupuesto_id: i64,
) -> Result<Vec<PresupuestoItem>, String> {
    estado_presupuesto(pool, presupuesto_id).await?;

    sqlx::query_as::<_, PresupuestoItem>(&format!(
        "{ITEM_SQL} WHERE presupuesto_id = ? ORDER BY id"
    ))
    .bind(presupuesto_id)
    .fetch_all(pool)
    .await
    .map_err(err)
}

pub async fn agregar_item(
    pool: &SqlitePool,
    presupuesto_id: i64,
    tipo: &str,
    descripcion: &str,
    cantidad: f64,
    precio_unitario_centavos: i64,
) -> Result<PresupuestoItem, String> {
    validar_item(tipo, descripcion, cantidad, precio_unitario_centavos)?;
    exigir_borrador(pool, presupuesto_id, "modificar").await?;

    let res = sqlx::query(
        "INSERT INTO presupuesto_items
             (presupuesto_id, tipo, descripcion, cantidad, precio_unitario_centavos)
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(presupuesto_id)
    .bind(tipo)
    .bind(descripcion.trim())
    .bind(cantidad)
    .bind(precio_unitario_centavos)
    .execute(pool)
    .await
    .map_err(err)?;

    obtener_item(pool, res.last_insert_rowid()).await
}

pub async fn actualizar_item(
    pool: &SqlitePool,
    id: i64,
    tipo: &str,
    descripcion: &str,
    cantidad: f64,
    precio_unitario_centavos: i64,
) -> Result<PresupuestoItem, String> {
    validar_item(tipo, descripcion, cantidad, precio_unitario_centavos)?;

    let presupuesto_id: i64 =
        sqlx::query_scalar("SELECT presupuesto_id FROM presupuesto_items WHERE id = ?")
            .bind(id)
            .fetch_optional(pool)
            .await
            .map_err(err)?
            .ok_or_else(|| "Ítem del presupuesto no encontrado.".to_string())?;
    exigir_borrador(pool, presupuesto_id, "modificar").await?;

    sqlx::query(
        "UPDATE presupuesto_items
            SET tipo = ?, descripcion = ?, cantidad = ?, precio_unitario_centavos = ?
          WHERE id = ?",
    )
    .bind(tipo)
    .bind(descripcion.trim())
    .bind(cantidad)
    .bind(precio_unitario_centavos)
    .bind(id)
    .execute(pool)
    .await
    .map_err(err)?;

    obtener_item(pool, id).await
}

pub async fn eliminar_item(pool: &SqlitePool, id: i64) -> Result<(), String> {
    let presupuesto_id: i64 =
        sqlx::query_scalar("SELECT presupuesto_id FROM presupuesto_items WHERE id = ?")
            .bind(id)
            .fetch_optional(pool)
            .await
            .map_err(err)?
            .ok_or_else(|| "Ítem del presupuesto no encontrado.".to_string())?;
    exigir_borrador(pool, presupuesto_id, "modificar").await?;

    sqlx::query("DELETE FROM presupuesto_items WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
        .map_err(err)?;

    Ok(())
}

// ---------- reparaciones e historial ----------

const MAX_DESCRIPCION_REPARACION: usize = 300;
/// Tope de cordura: mil millones de pesos de trabajo en una línea.
const MAX_IMPORTE_REPARACION: i64 = 100_000_000_000;

const REPARACION_SQL: &str = "
    SELECT id, orden_id, descripcion, fecha, km, importe_centavos
    FROM reparaciones";

fn validar_reparacion(
    descripcion: &str,
    fecha: Option<&str>,
    km: Option<i64>,
    importe_centavos: i64,
) -> Result<(), String> {
    if descripcion.trim().is_empty() {
        return Err("Escribí qué se hizo en la reparación.".into());
    }
    if descripcion.trim().chars().count() > MAX_DESCRIPCION_REPARACION {
        return Err(format!(
            "La descripción no puede superar los {MAX_DESCRIPCION_REPARACION} caracteres."
        ));
    }
    if let Some(f) = fecha.map(str::trim).filter(|s| !s.is_empty()) {
        validar_fecha(f)?;
    }
    if let Some(k) = km {
        validar_km(k)?;
    }
    if importe_centavos < 0 {
        return Err("El importe no puede ser negativo.".into());
    }
    if importe_centavos > MAX_IMPORTE_REPARACION {
        return Err("El importe es demasiado alto.".into());
    }
    Ok(())
}

/// Una orden entregada o cancelada es terminal: su historial no se toca.
/// Si hay que corregir algo, se registra en una orden nueva.
async fn exigir_orden_abierta(
    pool: &SqlitePool,
    orden_id: i64,
    accion: &str,
) -> Result<(), String> {
    let estado: String = sqlx::query_scalar("SELECT estado FROM ordenes WHERE id = ?")
        .bind(orden_id)
        .fetch_optional(pool)
        .await
        .map_err(err)?
        .ok_or_else(|| "Orden de trabajo no encontrada.".to_string())?;
    if matches!(estado.as_str(), "entregado" | "cancelado") {
        return Err(format!(
            "No se puede {accion} una reparación en una orden en estado \"{estado}\": \
             la orden está cerrada. Abrí una orden nueva."
        ));
    }
    Ok(())
}

async fn obtener_reparacion(pool: &SqlitePool, id: i64) -> Result<Reparacion, String> {
    sqlx::query_as::<_, Reparacion>(&format!("{REPARACION_SQL} WHERE id = ?"))
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(err)?
        .ok_or_else(|| "Reparación no encontrada.".into())
}

/// Orden a la que pertenece una reparación (para validar antes de tocarla).
async fn orden_de_reparacion(pool: &SqlitePool, id: i64) -> Result<i64, String> {
    sqlx::query_scalar("SELECT orden_id FROM reparaciones WHERE id = ?")
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(err)?
        .ok_or_else(|| "Reparación no encontrada.".to_string())
}

pub async fn listar_reparaciones(
    pool: &SqlitePool,
    orden_id: i64,
) -> Result<Vec<Reparacion>, String> {
    // Valida que la orden exista: listar "nada" para una orden inexistente
    // esconde errores de la UI.
    let existe: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM ordenes WHERE id = ?")
        .bind(orden_id)
        .fetch_one(pool)
        .await
        .map_err(err)?;
    if existe == 0 {
        return Err("Orden de trabajo no encontrada.".into());
    }

    sqlx::query_as::<_, Reparacion>(&format!(
        "{REPARACION_SQL} WHERE orden_id = ? ORDER BY fecha, id"
    ))
    .bind(orden_id)
    .fetch_all(pool)
    .await
    .map_err(err)
}

pub async fn crear_reparacion(
    pool: &SqlitePool,
    orden_id: i64,
    descripcion: &str,
    fecha: Option<&str>,
    km: Option<i64>,
    importe_centavos: i64,
) -> Result<Reparacion, String> {
    validar_reparacion(descripcion, fecha, km, importe_centavos)?;
    exigir_orden_abierta(pool, orden_id, "registrar").await?;

    let res = sqlx::query(
        "INSERT INTO reparaciones (orden_id, descripcion, fecha, km, importe_centavos)
         VALUES (?, ?, COALESCE(?, date('now', 'localtime')), ?, ?)",
    )
    .bind(orden_id)
    .bind(descripcion.trim())
    .bind(normalizar_contacto(fecha))
    .bind(km)
    .bind(importe_centavos)
    .execute(pool)
    .await
    .map_err(err)?;

    obtener_reparacion(pool, res.last_insert_rowid()).await
}

pub async fn actualizar_reparacion(
    pool: &SqlitePool,
    id: i64,
    descripcion: &str,
    fecha: Option<&str>,
    km: Option<i64>,
    importe_centavos: i64,
) -> Result<Reparacion, String> {
    validar_reparacion(descripcion, fecha, km, importe_centavos)?;

    let orden_id = orden_de_reparacion(pool, id).await?;
    exigir_orden_abierta(pool, orden_id, "editar").await?;

    sqlx::query(
        "UPDATE reparaciones
            SET descripcion = ?, fecha = COALESCE(?, fecha), km = ?, importe_centavos = ?
          WHERE id = ?",
    )
    .bind(descripcion.trim())
    .bind(normalizar_contacto(fecha))
    .bind(km)
    .bind(importe_centavos)
    .bind(id)
    .execute(pool)
    .await
    .map_err(err)?;

    obtener_reparacion(pool, id).await
}

pub async fn eliminar_reparacion(pool: &SqlitePool, id: i64) -> Result<(), String> {
    let orden_id = orden_de_reparacion(pool, id).await?;
    exigir_orden_abierta(pool, orden_id, "eliminar").await?;

    sqlx::query("DELETE FROM reparaciones WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await
        .map_err(err)?;

    Ok(())
}

/// Historial de un vehículo: sus órdenes entregadas, de la más nueva a la
/// más vieja, cada una con las reparaciones que se hicieron.
pub async fn historial_vehiculo(
    pool: &SqlitePool,
    vehiculo_id: i64,
) -> Result<Vec<HistorialOrden>, String> {
    let existe: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM vehiculos WHERE id = ?")
        .bind(vehiculo_id)
        .fetch_one(pool)
        .await
        .map_err(err)?;
    if existe == 0 {
        return Err("Vehículo no encontrado.".into());
    }

    let mut historial = sqlx::query_as::<_, HistorialOrden>(
        "SELECT o.id AS orden_id, o.numero, o.fecha_entrega, o.km_ingreso,
                o.falla_reportada, o.diagnostico,
                COALESCE((SELECT SUM(r.importe_centavos)
                            FROM reparaciones r WHERE r.orden_id = o.id), 0) AS total_centavos
           FROM ordenes o
          WHERE o.vehiculo_id = ? AND o.estado = 'entregado'
          ORDER BY COALESCE(o.fecha_entrega, o.fecha_ingreso) DESC, o.id DESC",
    )
    .bind(vehiculo_id)
    .fetch_all(pool)
    .await
    .map_err(err)?;

    for orden in &mut historial {
        orden.reparaciones = sqlx::query_as::<_, Reparacion>(&format!(
            "{REPARACION_SQL} WHERE orden_id = ? ORDER BY fecha, id"
        ))
        .bind(orden.orden_id)
        .fetch_all(pool)
        .await
        .map_err(err)?;
    }

    Ok(historial)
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

#[tauri::command]
pub async fn orden_listar(
    state: tauri::State<'_, DbState>,
    estado: Option<String>,
    busqueda: Option<String>,
) -> Result<Vec<Orden>, String> {
    listar_ordenes(&state.pool, estado.as_deref(), busqueda.as_deref()).await
}

#[tauri::command]
pub async fn orden_crear(
    state: tauri::State<'_, DbState>,
    vehiculo_id: i64,
    km_ingreso: i64,
    falla_reportada: Option<String>,
    fecha_estimada: Option<String>,
    notas: Option<String>,
) -> Result<Orden, String> {
    crear_orden(
        &state.pool,
        vehiculo_id,
        km_ingreso,
        falla_reportada.as_deref(),
        fecha_estimada.as_deref(),
        notas.as_deref(),
    )
    .await
}

#[tauri::command]
pub async fn orden_actualizar(
    state: tauri::State<'_, DbState>,
    id: i64,
    falla_reportada: Option<String>,
    diagnostico: Option<String>,
    notas: Option<String>,
    fecha_estimada: Option<String>,
    km_ingreso: Option<i64>,
) -> Result<Orden, String> {
    actualizar_orden(
        &state.pool,
        id,
        falla_reportada.as_deref(),
        diagnostico.as_deref(),
        notas.as_deref(),
        fecha_estimada.as_deref(),
        km_ingreso,
    )
    .await
}

#[tauri::command]
pub async fn orden_cambiar_estado(
    state: tauri::State<'_, DbState>,
    id: i64,
    estado: String,
) -> Result<Orden, String> {
    cambiar_estado_orden(&state.pool, id, &estado).await
}

#[tauri::command]
pub async fn orden_eliminar(state: tauri::State<'_, DbState>, id: i64) -> Result<(), String> {
    eliminar_orden(&state.pool, id).await
}

#[tauri::command]
pub async fn presupuesto_listar(
    state: tauri::State<'_, DbState>,
    estado: Option<String>,
) -> Result<Vec<Presupuesto>, String> {
    listar_presupuestos(&state.pool, estado.as_deref()).await
}

#[tauri::command]
pub async fn presupuesto_crear(
    state: tauri::State<'_, DbState>,
    orden_id: i64,
    validez_hasta: Option<String>,
    notas: Option<String>,
) -> Result<Presupuesto, String> {
    crear_presupuesto(
        &state.pool,
        orden_id,
        validez_hasta.as_deref(),
        notas.as_deref(),
    )
    .await
}

#[tauri::command]
pub async fn presupuesto_actualizar(
    state: tauri::State<'_, DbState>,
    id: i64,
    validez_hasta: Option<String>,
    notas: Option<String>,
) -> Result<Presupuesto, String> {
    actualizar_presupuesto(&state.pool, id, validez_hasta.as_deref(), notas.as_deref()).await
}

#[tauri::command]
pub async fn presupuesto_cambiar_estado(
    state: tauri::State<'_, DbState>,
    id: i64,
    estado: String,
) -> Result<Presupuesto, String> {
    cambiar_estado_presupuesto(&state.pool, id, &estado).await
}

#[tauri::command]
pub async fn presupuesto_eliminar(state: tauri::State<'_, DbState>, id: i64) -> Result<(), String> {
    eliminar_presupuesto(&state.pool, id).await
}

#[tauri::command]
pub async fn presupuesto_item_listar(
    state: tauri::State<'_, DbState>,
    presupuesto_id: i64,
) -> Result<Vec<PresupuestoItem>, String> {
    listar_items(&state.pool, presupuesto_id).await
}

#[tauri::command]
pub async fn presupuesto_item_agregar(
    state: tauri::State<'_, DbState>,
    presupuesto_id: i64,
    tipo: String,
    descripcion: String,
    cantidad: f64,
    precio_unitario_centavos: i64,
) -> Result<PresupuestoItem, String> {
    agregar_item(
        &state.pool,
        presupuesto_id,
        &tipo,
        &descripcion,
        cantidad,
        precio_unitario_centavos,
    )
    .await
}

#[tauri::command]
pub async fn presupuesto_item_actualizar(
    state: tauri::State<'_, DbState>,
    id: i64,
    tipo: String,
    descripcion: String,
    cantidad: f64,
    precio_unitario_centavos: i64,
) -> Result<PresupuestoItem, String> {
    actualizar_item(
        &state.pool,
        id,
        &tipo,
        &descripcion,
        cantidad,
        precio_unitario_centavos,
    )
    .await
}

#[tauri::command]
pub async fn presupuesto_item_eliminar(
    state: tauri::State<'_, DbState>,
    id: i64,
) -> Result<(), String> {
    eliminar_item(&state.pool, id).await
}

#[tauri::command]
pub async fn reparacion_listar(
    state: tauri::State<'_, DbState>,
    orden_id: i64,
) -> Result<Vec<Reparacion>, String> {
    listar_reparaciones(&state.pool, orden_id).await
}

#[tauri::command]
pub async fn reparacion_crear(
    state: tauri::State<'_, DbState>,
    orden_id: i64,
    descripcion: String,
    fecha: Option<String>,
    km: Option<i64>,
    importe_centavos: i64,
) -> Result<Reparacion, String> {
    crear_reparacion(
        &state.pool,
        orden_id,
        &descripcion,
        fecha.as_deref(),
        km,
        importe_centavos,
    )
    .await
}

#[tauri::command]
pub async fn reparacion_actualizar(
    state: tauri::State<'_, DbState>,
    id: i64,
    descripcion: String,
    fecha: Option<String>,
    km: Option<i64>,
    importe_centavos: i64,
) -> Result<Reparacion, String> {
    actualizar_reparacion(
        &state.pool,
        id,
        &descripcion,
        fecha.as_deref(),
        km,
        importe_centavos,
    )
    .await
}

#[tauri::command]
pub async fn reparacion_eliminar(state: tauri::State<'_, DbState>, id: i64) -> Result<(), String> {
    eliminar_reparacion(&state.pool, id).await
}

#[tauri::command]
pub async fn vehiculo_historial(
    state: tauri::State<'_, DbState>,
    vehiculo_id: i64,
) -> Result<Vec<HistorialOrden>, String> {
    historial_vehiculo(&state.pool, vehiculo_id).await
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
    async fn no_se_puede_eliminar_un_cliente_que_quedo_en_el_historial() {
        let pool = pool_interno().await;
        let viejo = cliente_de_prueba(&pool).await;
        let vehiculo = vehiculo_de_prueba(&pool, viejo).await;
        crear_orden(&pool, vehiculo, 45_000, None, None, None)
            .await
            .unwrap();

        // El vehículo pasa a otro dueño, pero la orden vieja sigue facturada al anterior.
        let nuevo = crear_cliente(&pool, "Bruno Gómez", None, None, None)
            .await
            .unwrap()
            .id;
        actualizar_vehiculo(
            &pool,
            vehiculo,
            nuevo,
            "AB123CD",
            "Fiat",
            "Cronos",
            Some(2019),
            Some("Gris"),
            45_000,
            None,
        )
        .await
        .unwrap();

        let resultado = eliminar_cliente(&pool, viejo).await;

        assert!(resultado.is_err());
        assert!(resultado.unwrap_err().contains("historial"));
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
    async fn una_patente_de_nueve_caracteres_avisa_el_rango_correcto() {
        let pool = pool_interno().await;
        let cliente = cliente_de_prueba(&pool).await;

        let resultado = crear_vehiculo(
            &pool,
            cliente,
            "AB123CDEF",
            "Fiat",
            "Cronos",
            None,
            None,
            0,
            None,
        )
        .await;

        let mensaje = resultado.unwrap_err();
        assert!(mensaje.contains("entre 5 y 8"), "{mensaje}");
        assert!(!mensaje.contains("10 caracteres"), "{mensaje}");
    }

    #[tokio::test]
    async fn el_kilometraje_tiene_un_tope_de_cordura() {
        let pool = pool_interno().await;
        let cliente = cliente_de_prueba(&pool).await;

        let resultado = crear_vehiculo(
            &pool,
            cliente,
            "AB123CD",
            "Fiat",
            "Cronos",
            None,
            None,
            MAX_KM + 1,
            None,
        )
        .await;

        assert!(resultado.is_err());
        assert!(resultado.unwrap_err().contains("superar"));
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

    // ---------- órdenes de trabajo ----------

    /// Cliente + vehículo listos para abrir una orden.
    async fn conjunto_de_prueba(pool: &SqlitePool) -> (i64, i64) {
        let cliente = cliente_de_prueba(pool).await;
        let vehiculo = vehiculo_de_prueba(pool, cliente).await;
        (cliente, vehiculo)
    }

    #[tokio::test]
    async fn el_numero_de_orden_es_correlativo_por_anio() {
        let pool = pool_interno().await;
        let (_cliente, vehiculo) = conjunto_de_prueba(&pool).await;

        let primera = crear_orden(&pool, vehiculo, 45_000, Some("Ruido"), None, None)
            .await
            .unwrap();
        let segunda = crear_orden(&pool, vehiculo, 45_000, Some("Frenos"), None, None)
            .await
            .unwrap();

        let anio: String = sqlx::query_scalar("SELECT strftime('%Y', 'now', 'localtime')")
            .fetch_one(&pool)
            .await
            .unwrap();

        assert_eq!(primera.numero, format!("OT-{anio}-0001"));
        assert_eq!(segunda.numero, format!("OT-{anio}-0002"));
    }

    #[tokio::test]
    async fn una_orden_nueva_nace_ingresada_y_trae_la_patente() {
        let pool = pool_interno().await;
        let (_cliente, vehiculo) = conjunto_de_prueba(&pool).await;

        let orden = crear_orden(&pool, vehiculo, 46_000, Some("No arranca"), None, None)
            .await
            .unwrap();

        assert_eq!(orden.estado, "ingresado");
        assert_eq!(orden.patente, "AB123CD");
        assert_eq!(orden.vehiculo, "Fiat Cronos");
        assert_eq!(orden.cliente, "Ana Pérez");
        assert_eq!(orden.km_ingreso, 46_000);
        assert!(orden.fecha_entrega.is_none());
    }

    #[tokio::test]
    async fn no_se_puede_saltar_de_ingresado_a_entregado() {
        let pool = pool_interno().await;
        let (_cliente, vehiculo) = conjunto_de_prueba(&pool).await;
        let orden = crear_orden(&pool, vehiculo, 45_000, None, None, None)
            .await
            .unwrap();

        let resultado = cambiar_estado_orden(&pool, orden.id, "entregado").await;

        assert!(resultado.is_err());
        assert!(resultado.unwrap_err().contains("No se puede pasar"));
    }

    #[tokio::test]
    async fn entregar_actualiza_el_km_del_vehiculo_y_la_fecha() {
        let pool = pool_interno().await;
        let (_cliente, vehiculo) = conjunto_de_prueba(&pool).await;
        let orden = crear_orden(&pool, vehiculo, 52_000, Some("Service"), None, None)
            .await
            .unwrap();

        for estado in ["en_reparacion", "terminado", "entregado"] {
            cambiar_estado_orden(&pool, orden.id, estado).await.unwrap();
        }

        let entregada = obtener_orden(&pool, orden.id).await.unwrap();
        assert_eq!(entregada.estado, "entregado");
        assert_eq!(
            entregada.fecha_entrega.as_deref().map(str::len),
            Some(10),
            "la fecha de entrega debe ser YYYY-MM-DD"
        );

        let km_vehiculo: i64 = sqlx::query_scalar("SELECT km_actual FROM vehiculos WHERE id = ?")
            .bind(vehiculo)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(km_vehiculo, 52_000, "el odómetro debe quedar al día");
    }

    #[tokio::test]
    async fn una_orden_entregada_es_terminal() {
        let pool = pool_interno().await;
        let (_cliente, vehiculo) = conjunto_de_prueba(&pool).await;
        let orden = crear_orden(&pool, vehiculo, 45_000, None, None, None)
            .await
            .unwrap();
        for estado in ["en_reparacion", "terminado", "entregado"] {
            cambiar_estado_orden(&pool, orden.id, estado).await.unwrap();
        }

        let resultado = cambiar_estado_orden(&pool, orden.id, "en_reparacion").await;

        assert!(resultado.is_err());
    }

    #[tokio::test]
    async fn la_ficha_de_una_orden_abierta_se_puede_editar() {
        let pool = pool_interno().await;
        let (_cliente, vehiculo) = conjunto_de_prueba(&pool).await;
        let orden = crear_orden(&pool, vehiculo, 45_000, None, None, None)
            .await
            .unwrap();

        let editada = actualizar_orden(
            &pool,
            orden.id,
            Some("Falla de frenos"),
            Some("Pastillas gastadas"),
            Some("Cliente avisado"),
            Some("2026-01-15"),
            Some(46_000),
        )
        .await
        .unwrap();

        assert_eq!(editada.falla_reportada.as_deref(), Some("Falla de frenos"));
        assert_eq!(editada.diagnostico.as_deref(), Some("Pastillas gastadas"));
        assert_eq!(editada.notas.as_deref(), Some("Cliente avisado"));
        assert_eq!(editada.km_ingreso, 46_000);
    }

    #[tokio::test]
    async fn la_ficha_de_una_orden_entregada_no_se_puede_editar() {
        let pool = pool_interno().await;
        let (_cliente, vehiculo) = conjunto_de_prueba(&pool).await;
        let orden = crear_orden(&pool, vehiculo, 45_000, Some("Service"), None, None)
            .await
            .unwrap();
        for estado in ["en_reparacion", "terminado", "entregado"] {
            cambiar_estado_orden(&pool, orden.id, estado).await.unwrap();
        }

        let resultado =
            actualizar_orden(&pool, orden.id, Some("Otra falla"), None, None, None, None).await;

        assert!(resultado.is_err());
        assert!(resultado.unwrap_err().contains("cerrada"));
        let sin_cambios = obtener_orden(&pool, orden.id).await.unwrap();
        assert_eq!(sin_cambios.falla_reportada.as_deref(), Some("Service"));
    }

    #[tokio::test]
    async fn la_ficha_de_una_orden_cancelada_no_se_puede_editar() {
        let pool = pool_interno().await;
        let (_cliente, vehiculo) = conjunto_de_prueba(&pool).await;
        let orden = crear_orden(&pool, vehiculo, 45_000, Some("Service"), None, None)
            .await
            .unwrap();
        cambiar_estado_orden(&pool, orden.id, "cancelado")
            .await
            .unwrap();

        let resultado =
            actualizar_orden(&pool, orden.id, Some("Otra falla"), None, None, None, None).await;

        assert!(resultado.is_err());
        assert!(resultado.unwrap_err().contains("cerrada"));
    }

    #[tokio::test]
    async fn un_dato_que_viola_una_regla_de_la_base_se_avisa_en_castellano() {
        let pool = pool_interno().await;
        let (cliente, vehiculo) = conjunto_de_prueba(&pool).await;

        let resultado = sqlx::query(
            "INSERT INTO ordenes (numero, vehiculo_id, cliente_id, estado, km_ingreso)
             VALUES ('OT-X', ?, ?, 'inventado', 0)",
        )
        .bind(vehiculo)
        .bind(cliente)
        .execute(&pool)
        .await
        .map_err(err);

        let mensaje = resultado.unwrap_err();
        assert!(mensaje.contains("Revisá los campos"), "{mensaje}");
        assert!(!mensaje.contains("CHECK"), "{mensaje}");
    }

    #[tokio::test]
    async fn una_orden_cancelada_se_puede_reactivar() {
        let pool = pool_interno().await;
        let (_cliente, vehiculo) = conjunto_de_prueba(&pool).await;
        let orden = crear_orden(&pool, vehiculo, 45_000, None, None, None)
            .await
            .unwrap();

        cambiar_estado_orden(&pool, orden.id, "cancelado")
            .await
            .unwrap();
        let reactivada = cambiar_estado_orden(&pool, orden.id, "ingresado")
            .await
            .unwrap();

        assert_eq!(reactivada.estado, "ingresado");
    }

    #[tokio::test]
    async fn el_km_de_ingreso_no_puede_ser_menor_al_del_vehiculo() {
        let pool = pool_interno().await;
        let (_cliente, vehiculo) = conjunto_de_prueba(&pool).await;

        // el vehículo de prueba ya tiene 45.000 km
        let resultado = crear_orden(&pool, vehiculo, 44_000, None, None, None).await;

        assert!(resultado.is_err());
        assert!(resultado.unwrap_err().contains("45000"));
    }

    #[tokio::test]
    async fn no_se_puede_borrar_una_orden_con_presupuesto() {
        let pool = pool_interno().await;
        let (_cliente, vehiculo) = conjunto_de_prueba(&pool).await;
        let orden = crear_orden(&pool, vehiculo, 45_000, None, None, None)
            .await
            .unwrap();
        sqlx::query("INSERT INTO presupuestos (orden_id) VALUES (?)")
            .bind(orden.id)
            .execute(&pool)
            .await
            .unwrap();

        let resultado = eliminar_orden(&pool, orden.id).await;

        assert!(resultado.is_err());
        assert!(resultado.unwrap_err().contains("1 presupuesto"));
    }

    #[tokio::test]
    async fn se_puede_borrar_una_orden_ingresada_sin_documentos() {
        let pool = pool_interno().await;
        let (_cliente, vehiculo) = conjunto_de_prueba(&pool).await;
        let orden = crear_orden(&pool, vehiculo, 45_000, None, None, None)
            .await
            .unwrap();

        eliminar_orden(&pool, orden.id).await.unwrap();

        assert!(listar_ordenes(&pool, None, None).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn la_busqueda_de_ordenes_encuentra_por_patente() {
        let pool = pool_interno().await;
        let (_cliente, vehiculo) = conjunto_de_prueba(&pool).await;
        crear_orden(&pool, vehiculo, 45_000, Some("Ruido"), None, None)
            .await
            .unwrap();

        let encontradas = listar_ordenes(&pool, None, Some("AB123")).await.unwrap();

        assert_eq!(encontradas.len(), 1);
    }

    #[tokio::test]
    async fn el_filtro_por_estado_deja_fuera_las_demas() {
        let pool = pool_interno().await;
        let (_cliente, vehiculo) = conjunto_de_prueba(&pool).await;
        let orden = crear_orden(&pool, vehiculo, 45_000, None, None, None)
            .await
            .unwrap();
        crear_orden(&pool, vehiculo, 45_000, None, None, None)
            .await
            .unwrap();
        cambiar_estado_orden(&pool, orden.id, "en_reparacion")
            .await
            .unwrap();

        let en_taller = listar_ordenes(&pool, Some("en_reparacion"), None)
            .await
            .unwrap();

        assert_eq!(en_taller.len(), 1);
        assert_eq!(en_taller[0].id, orden.id);
    }

    #[tokio::test]
    async fn un_estado_inexistente_en_el_filtro_es_rechazado() {
        let pool = pool_interno().await;

        let resultado = listar_ordenes(&pool, Some("reparando"), None).await;

        assert!(resultado.is_err());
    }

    // ---------- presupuestos ----------

    /// Orden abierta + presupuesto en borrador, listos para cargar ítems.
    async fn presupuesto_de_prueba(pool: &SqlitePool) -> i64 {
        let (_cliente, vehiculo) = conjunto_de_prueba(pool).await;
        let orden = crear_orden(pool, vehiculo, 45_000, Some("Frenos"), None, None)
            .await
            .unwrap();
        crear_presupuesto(pool, orden.id, None, None)
            .await
            .unwrap()
            .id
    }

    #[tokio::test]
    async fn un_presupuesto_nuevo_nace_en_borrador_y_vacio() {
        let pool = pool_interno().await;
        let (_cliente, vehiculo) = conjunto_de_prueba(&pool).await;
        let orden = crear_orden(&pool, vehiculo, 45_000, None, None, None)
            .await
            .unwrap();

        let presupuesto = crear_presupuesto(&pool, orden.id, None, None)
            .await
            .unwrap();

        assert_eq!(presupuesto.estado, "borrador");
        assert_eq!(presupuesto.numero, orden.numero);
        assert_eq!(presupuesto.patente, "AB123CD");
        assert_eq!(presupuesto.items, 0);
        assert_eq!(presupuesto.total_centavos, 0);
    }

    #[tokio::test]
    async fn no_se_puede_presupuestar_una_orden_entregada() {
        let pool = pool_interno().await;
        let (_cliente, vehiculo) = conjunto_de_prueba(&pool).await;
        let orden = crear_orden(&pool, vehiculo, 45_000, None, None, None)
            .await
            .unwrap();
        for estado in ["en_reparacion", "terminado", "entregado"] {
            cambiar_estado_orden(&pool, orden.id, estado).await.unwrap();
        }

        let resultado = crear_presupuesto(&pool, orden.id, None, None).await;

        assert!(resultado.is_err());
        assert!(resultado.unwrap_err().contains("entregado"));
    }

    #[tokio::test]
    async fn no_se_puede_marcar_presupuestado_sin_presupuesto() {
        let pool = pool_interno().await;
        let (_cliente, vehiculo) = conjunto_de_prueba(&pool).await;
        let orden = crear_orden(&pool, vehiculo, 45_000, None, None, None)
            .await
            .unwrap();

        let resultado = cambiar_estado_orden(&pool, orden.id, "presupuestado").await;

        assert!(resultado.is_err());
        assert!(resultado.unwrap_err().contains("presupuesto"));
    }

    #[tokio::test]
    async fn con_un_presupuesto_la_orden_se_puede_marcar_presupuestada() {
        let pool = pool_interno().await;
        let presupuesto = presupuesto_de_prueba(&pool).await;
        let orden_id = obtener_presupuesto(&pool, presupuesto)
            .await
            .unwrap()
            .orden_id;

        let orden = cambiar_estado_orden(&pool, orden_id, "presupuestado")
            .await
            .unwrap();

        assert_eq!(orden.estado, "presupuestado");
    }

    #[tokio::test]
    async fn enviar_el_presupuesto_pasa_la_orden_a_presupuestado() {
        let pool = pool_interno().await;
        let presupuesto = presupuesto_de_prueba(&pool).await;
        let orden_id = obtener_presupuesto(&pool, presupuesto)
            .await
            .unwrap()
            .orden_id;
        agregar_item(&pool, presupuesto, "repuesto", "Bomba", 1.0, 900_000)
            .await
            .unwrap();

        cambiar_estado_presupuesto(&pool, presupuesto, "enviado")
            .await
            .unwrap();

        let orden = obtener_orden(&pool, orden_id).await.unwrap();
        assert_eq!(orden.estado, "presupuestado");
    }

    #[tokio::test]
    async fn enviar_el_presupuesto_no_pisa_una_orden_que_ya_avanzo() {
        let pool = pool_interno().await;
        let presupuesto = presupuesto_de_prueba(&pool).await;
        let orden_id = obtener_presupuesto(&pool, presupuesto)
            .await
            .unwrap()
            .orden_id;
        cambiar_estado_orden(&pool, orden_id, "en_reparacion")
            .await
            .unwrap();
        agregar_item(&pool, presupuesto, "repuesto", "Bomba", 1.0, 900_000)
            .await
            .unwrap();

        cambiar_estado_presupuesto(&pool, presupuesto, "enviado")
            .await
            .unwrap();

        let orden = obtener_orden(&pool, orden_id).await.unwrap();
        assert_eq!(orden.estado, "en_reparacion");
    }

    #[tokio::test]
    async fn borrar_el_ultimo_presupuesto_devuelve_la_orden_a_ingresado() {
        let pool = pool_interno().await;
        let presupuesto = presupuesto_de_prueba(&pool).await;
        let orden_id = obtener_presupuesto(&pool, presupuesto)
            .await
            .unwrap()
            .orden_id;
        cambiar_estado_orden(&pool, orden_id, "presupuestado")
            .await
            .unwrap();

        eliminar_presupuesto(&pool, presupuesto).await.unwrap();

        let orden = obtener_orden(&pool, orden_id).await.unwrap();
        assert_eq!(orden.estado, "ingresado");
    }

    #[tokio::test]
    async fn el_total_suma_repuestos_y_mano_de_obra() {
        let pool = pool_interno().await;
        let presupuesto = presupuesto_de_prueba(&pool).await;

        agregar_item(
            &pool,
            presupuesto,
            "repuesto",
            "Pastillas de freno",
            1.0,
            850_000,
        )
        .await
        .unwrap();
        // 1,5 horas a 12.000: el subtotal se redondea a centavos.
        agregar_item(
            &pool,
            presupuesto,
            "mano_obra",
            "Cambio de pastillas",
            1.5,
            1_200_000,
        )
        .await
        .unwrap();

        let actualizado = obtener_presupuesto(&pool, presupuesto).await.unwrap();
        assert_eq!(actualizado.items, 2);
        assert_eq!(actualizado.total_centavos, 2_650_000);
    }

    #[tokio::test]
    async fn editar_un_item_recalcula_el_total() {
        let pool = pool_interno().await;
        let presupuesto = presupuesto_de_prueba(&pool).await;
        let item = agregar_item(&pool, presupuesto, "repuesto", "Filtro", 1.0, 500_000)
            .await
            .unwrap();

        let editado = actualizar_item(&pool, item.id, "repuesto", "Filtro de aceite", 2.0, 500_000)
            .await
            .unwrap();

        assert_eq!(editado.subtotal_centavos, 1_000_000);
        let actualizado = obtener_presupuesto(&pool, presupuesto).await.unwrap();
        assert_eq!(actualizado.total_centavos, 1_000_000);
    }

    #[tokio::test]
    async fn una_cantidad_cero_es_rechazada() {
        let pool = pool_interno().await;
        let presupuesto = presupuesto_de_prueba(&pool).await;

        let resultado = agregar_item(&pool, presupuesto, "mano_obra", "Algo", 0.0, 100_000).await;

        assert!(resultado.is_err());
        assert!(resultado.unwrap_err().contains("mayor a cero"));
    }

    #[tokio::test]
    async fn un_tipo_de_item_inventado_es_rechazado() {
        let pool = pool_interno().await;
        let presupuesto = presupuesto_de_prueba(&pool).await;

        let resultado = agregar_item(&pool, presupuesto, "flete", "Traslado", 1.0, 100_000).await;

        assert!(resultado.is_err());
        assert!(resultado.unwrap_err().contains("desconocido"));
    }

    #[tokio::test]
    async fn no_se_puede_enviar_un_presupuesto_sin_items() {
        let pool = pool_interno().await;
        let presupuesto = presupuesto_de_prueba(&pool).await;

        let resultado = cambiar_estado_presupuesto(&pool, presupuesto, "enviado").await;

        assert!(resultado.is_err());
        assert!(resultado.unwrap_err().contains("al menos un ítem"));
    }

    #[tokio::test]
    async fn un_presupuesto_enviado_ya_no_se_edita() {
        let pool = pool_interno().await;
        let presupuesto = presupuesto_de_prueba(&pool).await;
        agregar_item(&pool, presupuesto, "repuesto", "Bomba", 1.0, 900_000)
            .await
            .unwrap();
        cambiar_estado_presupuesto(&pool, presupuesto, "enviado")
            .await
            .unwrap();

        let item = agregar_item(&pool, presupuesto, "repuesto", "Manguera", 1.0, 100_000).await;
        let ficha = actualizar_presupuesto(&pool, presupuesto, Some("2026-12-31"), None).await;

        assert!(item.is_err());
        assert!(item.unwrap_err().contains("borrador"));
        assert!(ficha.is_err());
    }

    #[tokio::test]
    async fn un_presupuesto_aprobado_es_terminal() {
        let pool = pool_interno().await;
        let presupuesto = presupuesto_de_prueba(&pool).await;
        agregar_item(&pool, presupuesto, "repuesto", "Bomba", 1.0, 900_000)
            .await
            .unwrap();
        for estado in ["enviado", "aprobado"] {
            cambiar_estado_presupuesto(&pool, presupuesto, estado)
                .await
                .unwrap();
        }

        let resultado = cambiar_estado_presupuesto(&pool, presupuesto, "rechazado").await;

        assert!(resultado.is_err());
    }

    #[tokio::test]
    async fn un_presupuesto_rechazado_vuelve_a_borrador() {
        let pool = pool_interno().await;
        let presupuesto = presupuesto_de_prueba(&pool).await;
        agregar_item(&pool, presupuesto, "repuesto", "Bomba", 1.0, 900_000)
            .await
            .unwrap();
        for estado in ["enviado", "rechazado"] {
            cambiar_estado_presupuesto(&pool, presupuesto, estado)
                .await
                .unwrap();
        }

        let rehecho = cambiar_estado_presupuesto(&pool, presupuesto, "borrador")
            .await
            .unwrap();

        assert_eq!(rehecho.estado, "borrador");
        // Y vuelve a aceptar ítems.
        agregar_item(&pool, presupuesto, "repuesto", "Manguera", 1.0, 100_000)
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn eliminar_el_presupuesto_se_lleva_sus_items() {
        let pool = pool_interno().await;
        let presupuesto = presupuesto_de_prueba(&pool).await;
        agregar_item(&pool, presupuesto, "repuesto", "Bomba", 1.0, 900_000)
            .await
            .unwrap();

        eliminar_presupuesto(&pool, presupuesto).await.unwrap();

        let items: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM presupuesto_items")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(items, 0);
        assert!(listar_presupuestos(&pool, None).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn no_se_puede_eliminar_un_presupuesto_enviado() {
        let pool = pool_interno().await;
        let presupuesto = presupuesto_de_prueba(&pool).await;
        agregar_item(&pool, presupuesto, "repuesto", "Bomba", 1.0, 900_000)
            .await
            .unwrap();
        cambiar_estado_presupuesto(&pool, presupuesto, "enviado")
            .await
            .unwrap();

        let resultado = eliminar_presupuesto(&pool, presupuesto).await;

        assert!(resultado.is_err());
    }

    #[tokio::test]
    async fn el_filtro_de_presupuestos_deja_fuera_los_demas() {
        let pool = pool_interno().await;
        let (_cliente, vehiculo) = conjunto_de_prueba(&pool).await;
        let primera = crear_orden(&pool, vehiculo, 45_000, None, None, None)
            .await
            .unwrap();
        let segunda = crear_orden(&pool, vehiculo, 45_000, None, None, None)
            .await
            .unwrap();
        let borrador = crear_presupuesto(&pool, primera.id, None, None)
            .await
            .unwrap()
            .id;
        let enviado = crear_presupuesto(&pool, segunda.id, None, None)
            .await
            .unwrap()
            .id;
        agregar_item(&pool, enviado, "repuesto", "Bomba", 1.0, 900_000)
            .await
            .unwrap();
        cambiar_estado_presupuesto(&pool, enviado, "enviado")
            .await
            .unwrap();

        let en_borrador = listar_presupuestos(&pool, Some("borrador")).await.unwrap();
        let en_enviado = listar_presupuestos(&pool, Some("enviado")).await.unwrap();

        assert_eq!(en_borrador.len(), 1);
        assert_eq!(en_borrador[0].id, borrador);
        assert_eq!(en_enviado.len(), 1);
        assert_eq!(en_enviado[0].id, enviado);
    }

    // ---------- reparaciones e historial ----------

    /// Orden abierta lista para cargarle trabajo ejecutado.
    async fn orden_de_prueba(pool: &SqlitePool) -> i64 {
        let (_cliente, vehiculo) = conjunto_de_prueba(pool).await;
        crear_orden(pool, vehiculo, 45_000, Some("Frenos"), None, None)
            .await
            .unwrap()
            .id
    }

    #[tokio::test]
    async fn una_reparacion_queda_registrada_en_la_orden() {
        let pool = pool_interno().await;
        let orden = orden_de_prueba(&pool).await;

        let reparacion = crear_reparacion(
            &pool,
            orden,
            "Cambio de pastillas",
            Some("2026-12-15"),
            Some(45_120),
            85_000_000,
        )
        .await
        .unwrap();

        let listado = listar_reparaciones(&pool, orden).await.unwrap();
        let actualizada = obtener_orden(&pool, orden).await.unwrap();

        assert_eq!(reparacion.fecha, "2026-12-15");
        assert_eq!(listado.len(), 1);
        assert_eq!(listado[0].importe_centavos, 85_000_000);
        assert_eq!(actualizada.reparaciones, 1);
    }

    #[tokio::test]
    async fn sin_fecha_la_reparacion_queda_con_la_de_hoy() {
        let pool = pool_interno().await;
        let orden = orden_de_prueba(&pool).await;

        let reparacion = crear_reparacion(&pool, orden, "Ajuste", None, None, 0)
            .await
            .unwrap();

        let hoy: String = sqlx::query_scalar("SELECT date('now', 'localtime')")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(reparacion.fecha, hoy);
        assert!(reparacion.km.is_none());
    }

    #[tokio::test]
    async fn no_se_registra_trabajo_en_una_orden_entregada() {
        let pool = pool_interno().await;
        let orden = orden_de_prueba(&pool).await;
        for estado in ["en_reparacion", "terminado", "entregado"] {
            cambiar_estado_orden(&pool, orden, estado).await.unwrap();
        }

        let resultado = crear_reparacion(&pool, orden, "Algo", None, None, 100).await;

        assert!(resultado.is_err());
        assert!(resultado.unwrap_err().contains("cerrada"));
    }

    #[tokio::test]
    async fn no_se_edita_ni_borra_el_trabajo_de_una_orden_cancelada() {
        let pool = pool_interno().await;
        let orden = orden_de_prueba(&pool).await;
        let reparacion = crear_reparacion(&pool, orden, "Diagnóstico", None, None, 0)
            .await
            .unwrap();
        cambiar_estado_orden(&pool, orden, "cancelado")
            .await
            .unwrap();

        let edicion = actualizar_reparacion(&pool, reparacion.id, "Otra cosa", None, None, 0).await;
        let borrado = eliminar_reparacion(&pool, reparacion.id).await;

        assert!(edicion.is_err());
        assert!(borrado.is_err());
    }

    #[tokio::test]
    async fn editar_y_borrar_una_reparacion() {
        let pool = pool_interno().await;
        let orden = orden_de_prueba(&pool).await;
        let reparacion = crear_reparacion(&pool, orden, "Filtro", None, None, 50_000)
            .await
            .unwrap();

        let editada = actualizar_reparacion(
            &pool,
            reparacion.id,
            "Filtro de aire",
            Some("2026-12-14"),
            Some(45_200),
            65_000,
        )
        .await
        .unwrap();
        assert_eq!(editada.descripcion, "Filtro de aire");
        assert_eq!(editada.importe_centavos, 65_000);

        eliminar_reparacion(&pool, reparacion.id).await.unwrap();
        assert!(listar_reparaciones(&pool, orden).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn el_historial_trae_solo_ordenes_entregadas_con_sus_reparaciones() {
        let pool = pool_interno().await;
        let (_cliente, vehiculo) = conjunto_de_prueba(&pool).await;
        let entregada = crear_orden(&pool, vehiculo, 45_000, Some("Frenos"), None, None)
            .await
            .unwrap();
        let abierta = crear_orden(&pool, vehiculo, 46_000, Some("Aceite"), None, None)
            .await
            .unwrap();
        crear_reparacion(
            &pool,
            entregada.id,
            "Pastillas",
            Some("2026-12-10"),
            Some(45_000),
            900_000,
        )
        .await
        .unwrap();
        crear_reparacion(
            &pool,
            entregada.id,
            "Líquido de frenos",
            Some("2026-12-10"),
            Some(45_000),
            100_000,
        )
        .await
        .unwrap();
        crear_reparacion(&pool, abierta.id, "Cambio de aceite", None, None, 50_000)
            .await
            .unwrap();
        for estado in ["en_reparacion", "terminado", "entregado"] {
            cambiar_estado_orden(&pool, entregada.id, estado)
                .await
                .unwrap();
        }

        let historial = historial_vehiculo(&pool, vehiculo).await.unwrap();

        assert_eq!(historial.len(), 1);
        assert_eq!(historial[0].numero, entregada.numero);
        assert_eq!(historial[0].total_centavos, 1_000_000);
        assert_eq!(historial[0].reparaciones.len(), 2);
        assert!(historial[0].fecha_entrega.is_some());
    }

    #[tokio::test]
    async fn el_historial_de_un_vehiculo_sin_entregas_esta_vacio() {
        let pool = pool_interno().await;
        let (_cliente, vehiculo) = conjunto_de_prueba(&pool).await;
        crear_orden(&pool, vehiculo, 45_000, Some("Frenos"), None, None)
            .await
            .unwrap();

        let historial = historial_vehiculo(&pool, vehiculo).await.unwrap();

        assert!(historial.is_empty());
    }

    #[tokio::test]
    async fn una_reparacion_sin_descripcion_es_rechazada() {
        let pool = pool_interno().await;
        let orden = orden_de_prueba(&pool).await;

        let resultado = crear_reparacion(&pool, orden, "   ", None, None, 0).await;

        assert!(resultado.is_err());
        assert!(resultado.unwrap_err().contains("qué se hizo"));
    }

    #[tokio::test]
    async fn un_importe_negativo_es_rechazado() {
        let pool = pool_interno().await;
        let orden = orden_de_prueba(&pool).await;

        let resultado = crear_reparacion(&pool, orden, "Algo", None, None, -1).await;

        assert!(resultado.is_err());
        assert!(resultado.unwrap_err().contains("negativo"));
    }
}
