/**
 * Importes en centavos.
 *
 * El backend guarda y devuelve SIEMPRE enteros de centavos; acá se formatea para
 * mostrar y se parsea lo que escribe el usuario. No hay floats en la base.
 */

const formato = new Intl.NumberFormat("es-AR", {
  style: "currency",
  currency: "ARS",
  minimumFractionDigits: 2,
  maximumFractionDigits: 2,
});

/** 265000 -> "$ 2.650,00" */
export function formatearCentavos(centavos: number): string {
  return formato.format(centavos / 100);
}

/**
 * Acepta lo que el taller tipea: "1.500,50", "1500.5", "1500", "$ 2.650".
 * Devuelve centavos, o `null` si no es un número usable.
 *
 * Heurística de separadores (es-AR): con coma y punto, el último es el decimal;
 * solo coma, es decimal; solo punto con exactamente 3 dígitos detrás, son miles.
 */
export function parsearImporte(texto: string): number | null {
  const limpio = texto.replace(/[^\d.,-]/g, "").trim();
  if (!limpio) return null;

  const tieneComa = limpio.includes(",");
  const tienePunto = limpio.includes(".");
  let normalizado: string;

  if (tieneComa && tienePunto) {
    normalizado =
      limpio.lastIndexOf(",") > limpio.lastIndexOf(".")
        ? limpio.replace(/\./g, "").replace(",", ".")
        : limpio.replace(/,/g, "");
  } else if (tieneComa) {
    normalizado = limpio.replace(",", ".");
  } else if (tienePunto) {
    const partes = limpio.split(".");
    const ultima = partes[partes.length - 1];
    normalizado =
      partes.length > 2 || ultima.length === 3 ? limpio.replace(/\./g, "") : limpio;
  } else {
    normalizado = limpio;
  }

  const numero = Number(normalizado);
  if (!Number.isFinite(numero)) return null;
  return Math.round(numero * 100);
}

/** 265000 -> "2650,00" (para un input de edición, sin símbolo de moneda). */
export function centavosAInput(centavos: number): string {
  return (centavos / 100).toFixed(2).replace(".", ",");
}
