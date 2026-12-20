/**
 * Estados de la orden de trabajo, en el orden del ciclo de vida.
 *
 * La autoridad es el backend (`TRANSICIONES` en `src-tauri/src/commands.rs`):
 * acá solo se replica para decidir qué botones mostrar. Si se desincronizan,
 * el backend rechaza la transición con un mensaje claro.
 */
export const ESTADOS_ORDEN = [
  { id: "ingresado", etiqueta: "Ingresado" },
  { id: "presupuestado", etiqueta: "Presupuestado" },
  { id: "esperando_repuesto", etiqueta: "Esperando repuesto" },
  { id: "en_reparacion", etiqueta: "En reparación" },
  { id: "terminado", etiqueta: "Terminado" },
  { id: "entregado", etiqueta: "Entregado" },
  { id: "cancelado", etiqueta: "Cancelado" },
] as const;

export type EstadoOrden = (typeof ESTADOS_ORDEN)[number]["id"];

const ETIQUETAS = new Map(ESTADOS_ORDEN.map((e) => [e.id as string, e.etiqueta]));

export function etiquetaEstado(estado: string): string {
  return ETIQUETAS.get(estado) ?? estado;
}

/** Transiciones que la UI ofrece desde cada estado. */
export const SIGUIENTES: Record<string, readonly string[]> = {
  ingresado: ["presupuestado", "en_reparacion", "esperando_repuesto", "cancelado"],
  presupuestado: ["en_reparacion", "esperando_repuesto", "cancelado"],
  esperando_repuesto: ["en_reparacion", "cancelado"],
  en_reparacion: ["terminado", "esperando_repuesto", "cancelado"],
  terminado: ["entregado", "en_reparacion", "cancelado"],
  entregado: [],
  cancelado: ["ingresado"],
};

/** Texto del botón según el destino: las acciones destructivas se nombran distinto. */
export function etiquetaAccion(destino: string): string {
  switch (destino) {
    case "en_reparacion":
      return "Empezar reparación";
    case "terminado":
      return "Marcar terminado";
    case "entregado":
      return "Entregar";
    case "cancelado":
      return "Cancelar orden";
    case "ingresado":
      return "Reactivar";
    case "presupuestado":
      return "Marcar presupuestado";
    case "esperando_repuesto":
      return "Esperando repuesto";
    default:
      return destino;
  }
}

/* ---------- presupuestos ---------- */

export const ESTADOS_PRESUPUESTO = [
  { id: "borrador", etiqueta: "Borrador" },
  { id: "enviado", etiqueta: "Enviado" },
  { id: "aprobado", etiqueta: "Aprobado" },
  { id: "rechazado", etiqueta: "Rechazado" },
  { id: "vencido", etiqueta: "Vencido" },
] as const;

const ETIQUETAS_PRESUPUESTO = new Map(
  ESTADOS_PRESUPUESTO.map((e) => [e.id as string, e.etiqueta]),
);

export function etiquetaEstadoPresupuesto(estado: string): string {
  return ETIQUETAS_PRESUPUESTO.get(estado) ?? estado;
}

/** Espejo de `TRANSICIONES_PRESUPUESTO` en el backend. */
export const SIGUIENTES_PRESUPUESTO: Record<string, readonly string[]> = {
  borrador: ["enviado"],
  enviado: ["aprobado", "rechazado", "vencido"],
  aprobado: [],
  rechazado: ["borrador"],
  vencido: ["borrador"],
};

export function etiquetaAccionPresupuesto(destino: string): string {
  switch (destino) {
    case "enviado":
      return "Enviar al cliente";
    case "aprobado":
      return "Marcar aprobado";
    case "rechazado":
      return "Marcar rechazado";
    case "vencido":
      return "Marcar vencido";
    case "borrador":
      return "Volver a borrador";
    default:
      return destino;
  }
}

/** Tipos de ítem, espejo del CHECK de `presupuesto_items.tipo`. */
export const TIPOS_ITEM = [
  { id: "repuesto", etiqueta: "Repuesto" },
  { id: "mano_obra", etiqueta: "Mano de obra" },
] as const;

export function etiquetaTipoItem(tipo: string): string {
  return TIPOS_ITEM.find((t) => t.id === tipo)?.etiqueta ?? tipo;
}
