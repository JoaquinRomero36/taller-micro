use serde::Serialize;
use sqlx::FromRow;

/// Respuesta de estado de la base, para la pantalla de inicio.
#[derive(Serialize)]
pub struct DbInfo {
    pub db_path: String,
    pub tablas: i64,
    pub migracion: i64,
}

/// Cliente con el conteo de sus vehículos (para decidir bajas).
#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Cliente {
    pub id: i64,
    pub nombre: String,
    pub telefono: Option<String>,
    pub email: Option<String>,
    pub notas: Option<String>,
    pub vehiculos: i64,
}

/// Vehículo con el nombre del dueño actual y el conteo de órdenes.
#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Vehiculo {
    pub id: i64,
    pub cliente_id: i64,
    pub cliente: String,
    pub patente: String,
    pub marca: String,
    pub modelo: String,
    pub anio: Option<i64>,
    pub color: Option<String>,
    pub km_actual: i64,
    pub notas: Option<String>,
    pub ordenes: i64,
}

/// Orden de trabajo con patente, vehículo y cliente ya resueltos.
#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Orden {
    pub id: i64,
    pub numero: String,
    pub vehiculo_id: i64,
    pub cliente_id: i64,
    pub patente: String,
    pub vehiculo: String,
    pub cliente: String,
    pub estado: String,
    pub fecha_ingreso: String,
    pub fecha_estimada: Option<String>,
    pub fecha_entrega: Option<String>,
    pub km_ingreso: i64,
    pub falla_reportada: Option<String>,
    pub diagnostico: Option<String>,
    pub notas: Option<String>,
    pub presupuestos: i64,
    pub reparaciones: i64,
}
