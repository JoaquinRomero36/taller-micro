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

/// Presupuesto con la orden, el vehículo y el cliente resueltos.
///
/// `total_centavos` se calcula al leer (`SUM(cantidad * precio_unitario_centavos)`),
/// nunca se guarda: un total denormalizado se desincroniza en la primera edición.
#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Presupuesto {
    pub id: i64,
    pub orden_id: i64,
    pub numero: String,
    pub patente: String,
    pub vehiculo: String,
    pub cliente: String,
    pub estado: String,
    pub validez_hasta: Option<String>,
    pub notas: Option<String>,
    pub creado_en: String,
    pub items: i64,
    pub total_centavos: i64,
}

/// Ítem de presupuesto: un repuesto o una línea de mano de obra.
///
/// `cantidad` es REAL a propósito: 1,5 horas de mano de obra es normal.
#[derive(Debug, Clone, Serialize, FromRow)]
pub struct PresupuestoItem {
    pub id: i64,
    pub presupuesto_id: i64,
    pub tipo: String,
    pub descripcion: String,
    pub cantidad: f64,
    pub precio_unitario_centavos: i64,
    pub subtotal_centavos: i64,
}

/// Línea de trabajo realmente ejecutado sobre una orden.
///
/// No es un espejo de los ítems del presupuesto: lo presupuestado y lo hecho
/// difieren seguido, y por eso son tablas separadas.
#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Reparacion {
    pub id: i64,
    pub orden_id: i64,
    pub descripcion: String,
    pub fecha: String,
    pub km: Option<i64>,
    pub importe_centavos: i64,
}

/// Una orden entregada con sus reparaciones: una entrada del historial.
///
/// El historial no es una tabla, es esta consulta: OTs `entregado` de un
/// vehículo, con lo que se hizo. `reparaciones` se llena con una segunda query
/// (no hay join anidado que `FromRow` pueda armar solo).
#[derive(Debug, Clone, Serialize, FromRow)]
pub struct HistorialOrden {
    pub orden_id: i64,
    pub numero: String,
    pub fecha_entrega: Option<String>,
    pub km_ingreso: i64,
    pub falla_reportada: Option<String>,
    pub diagnostico: Option<String>,
    pub total_centavos: i64,
    #[sqlx(skip)]
    pub reparaciones: Vec<Reparacion>,
}
