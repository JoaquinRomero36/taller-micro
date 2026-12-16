import { invoke } from "@tauri-apps/api/core";

// Tipos espejo de src-tauri/src/models.rs (serde serializa en snake_case).

export type DbInfo = {
  db_path: string;
  tablas: number;
  migracion: number;
};

export type Cliente = {
  id: number;
  nombre: string;
  telefono: string | null;
  email: string | null;
  notas: string | null;
  vehiculos: number;
};

export type Vehiculo = {
  id: number;
  cliente_id: number;
  cliente: string;
  patente: string;
  marca: string;
  modelo: string;
  anio: number | null;
  color: string | null;
  km_actual: number;
  notas: string | null;
  ordenes: number;
};

export type Orden = {
  id: number;
  numero: string;
  vehiculo_id: number;
  cliente_id: number;
  patente: string;
  vehiculo: string;
  cliente: string;
  estado: string;
  fecha_ingreso: string;
  fecha_estimada: string | null;
  fecha_entrega: string | null;
  km_ingreso: number;
  falla_reportada: string | null;
  diagnostico: string | null;
  notas: string | null;
  presupuestos: number;
  reparaciones: number;
};

export type Presupuesto = {
  id: number;
  orden_id: number;
  numero: string;
  patente: string;
  vehiculo: string;
  cliente: string;
  estado: string;
  validez_hasta: string | null;
  notas: string | null;
  creado_en: string;
  items: number;
  total_centavos: number;
};

export type PresupuestoItem = {
  id: number;
  presupuesto_id: number;
  tipo: string;
  descripcion: string;
  cantidad: number;
  precio_unitario_centavos: number;
  subtotal_centavos: number;
};

export type Reparacion = {
  id: number;
  orden_id: number;
  descripcion: string;
  fecha: string;
  km: number | null;
  importe_centavos: number;
};

export type HistorialOrden = {
  orden_id: number;
  numero: string;
  fecha_entrega: string | null;
  km_ingreso: number;
  falla_reportada: string | null;
  diagnostico: string | null;
  total_centavos: number;
  reparaciones: Reparacion[];
};

/**
 * Los commands devuelven `Result<_, String>`, así que el error llega como string
 * plano. Normalizarlo en un solo lugar evita `String(e)` regado por las secciones.
 */
export function mensajeError(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return "Ocurrió un error inesperado.";
}

export const api = {
  dbInfo: () => invoke<DbInfo>("db_info"),

  // ---------- clientes ----------
  clienteListar: (busqueda: string | null) =>
    invoke<Cliente[]>("cliente_listar", { busqueda }),

  clienteCrear: (
    nombre: string,
    telefono: string | null,
    email: string | null,
    notas: string | null,
  ) => invoke<Cliente>("cliente_crear", { nombre, telefono, email, notas }),

  clienteActualizar: (
    id: number,
    nombre: string,
    telefono: string | null,
    email: string | null,
    notas: string | null,
  ) => invoke<Cliente>("cliente_actualizar", { id, nombre, telefono, email, notas }),

  clienteEliminar: (id: number) => invoke<void>("cliente_eliminar", { id }),

  // ---------- vehículos ----------
  vehiculoListar: (busqueda: string | null) =>
    invoke<Vehiculo[]>("vehiculo_listar", { busqueda }),

  vehiculoCrear: (
    clienteId: number,
    patente: string,
    marca: string,
    modelo: string,
    anio: number | null,
    color: string | null,
    kmActual: number,
    notas: string | null,
  ) =>
    invoke<Vehiculo>("vehiculo_crear", {
      clienteId,
      patente,
      marca,
      modelo,
      anio,
      color,
      kmActual,
      notas,
    }),

  vehiculoActualizar: (
    id: number,
    clienteId: number,
    patente: string,
    marca: string,
    modelo: string,
    anio: number | null,
    color: string | null,
    kmActual: number,
    notas: string | null,
  ) =>
    invoke<Vehiculo>("vehiculo_actualizar", {
      id,
      clienteId,
      patente,
      marca,
      modelo,
      anio,
      color,
      kmActual,
      notas,
    }),

  vehiculoEliminar: (id: number) => invoke<void>("vehiculo_eliminar", { id }),

  // ---------- órdenes de trabajo ----------
  ordenListar: (estado: string | null, busqueda: string | null) =>
    invoke<Orden[]>("orden_listar", { estado, busqueda }),

  ordenCrear: (
    vehiculoId: number,
    kmIngreso: number,
    fallaReportada: string | null,
    fechaEstimada: string | null,
    notas: string | null,
  ) =>
    invoke<Orden>("orden_crear", {
      vehiculoId,
      kmIngreso,
      fallaReportada,
      fechaEstimada,
      notas,
    }),

  ordenActualizar: (
    id: number,
    fallaReportada: string | null,
    diagnostico: string | null,
    notas: string | null,
    fechaEstimada: string | null,
    kmIngreso: number | null,
  ) =>
    invoke<Orden>("orden_actualizar", {
      id,
      fallaReportada,
      diagnostico,
      notas,
      fechaEstimada,
      kmIngreso,
    }),

  ordenCambiarEstado: (id: number, estado: string) =>
    invoke<Orden>("orden_cambiar_estado", { id, estado }),

  ordenEliminar: (id: number) => invoke<void>("orden_eliminar", { id }),

  // ---------- presupuestos ----------
  presupuestoListar: (estado: string | null) =>
    invoke<Presupuesto[]>("presupuesto_listar", { estado }),

  presupuestoCrear: (ordenId: number, validezHasta: string | null, notas: string | null) =>
    invoke<Presupuesto>("presupuesto_crear", { ordenId, validezHasta, notas }),

  presupuestoActualizar: (id: number, validezHasta: string | null, notas: string | null) =>
    invoke<Presupuesto>("presupuesto_actualizar", { id, validezHasta, notas }),

  presupuestoCambiarEstado: (id: number, estado: string) =>
    invoke<Presupuesto>("presupuesto_cambiar_estado", { id, estado }),

  presupuestoEliminar: (id: number) => invoke<void>("presupuesto_eliminar", { id }),

  presupuestoItemListar: (presupuestoId: number) =>
    invoke<PresupuestoItem[]>("presupuesto_item_listar", { presupuestoId }),

  presupuestoItemAgregar: (
    presupuestoId: number,
    tipo: string,
    descripcion: string,
    cantidad: number,
    precioUnitarioCentavos: number,
  ) =>
    invoke<PresupuestoItem>("presupuesto_item_agregar", {
      presupuestoId,
      tipo,
      descripcion,
      cantidad,
      precioUnitarioCentavos,
    }),

  presupuestoItemActualizar: (
    id: number,
    tipo: string,
    descripcion: string,
    cantidad: number,
    precioUnitarioCentavos: number,
  ) =>
    invoke<PresupuestoItem>("presupuesto_item_actualizar", {
      id,
      tipo,
      descripcion,
      cantidad,
      precioUnitarioCentavos,
    }),

  presupuestoItemEliminar: (id: number) =>
    invoke<void>("presupuesto_item_eliminar", { id }),

  // ---------- reparaciones e historial ----------
  reparacionListar: (ordenId: number) =>
    invoke<Reparacion[]>("reparacion_listar", { ordenId }),

  reparacionCrear: (
    ordenId: number,
    descripcion: string,
    fecha: string | null,
    km: number | null,
    importeCentavos: number,
  ) =>
    invoke<Reparacion>("reparacion_crear", {
      ordenId,
      descripcion,
      fecha,
      km,
      importeCentavos,
    }),

  reparacionActualizar: (
    id: number,
    descripcion: string,
    fecha: string | null,
    km: number | null,
    importeCentavos: number,
  ) =>
    invoke<Reparacion>("reparacion_actualizar", {
      id,
      descripcion,
      fecha,
      km,
      importeCentavos,
    }),

  reparacionEliminar: (id: number) => invoke<void>("reparacion_eliminar", { id }),

  vehiculoHistorial: (vehiculoId: number) =>
    invoke<HistorialOrden[]>("vehiculo_historial", { vehiculoId }),
};
