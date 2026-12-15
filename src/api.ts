import { invoke } from "@tauri-apps/api/core";

// Tipos espejo de src-tauri/src/models.rs (serde serializa en snake_case).

export type DbInfo = {
  db_path: string;
  tablas: number;
  migracion: number;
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
};
