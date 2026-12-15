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
};
