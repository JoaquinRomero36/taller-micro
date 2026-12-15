import { useEffect, useRef, useState } from "react";

/**
 * Confirmación de borrado en dos clicks ("Eliminar" → "¿Seguro?").
 *
 * Se auto-cancela sola a los `ms` para que un click accidental no deje el botón
 * armado indefinidamente. Nada de `window.confirm`.
 */
export function useConfirmacion(ms = 4000) {
  const [armado, setArmado] = useState<number | null>(null);
  const timer = useRef<number | null>(null);

  useEffect(() => {
    return () => {
      if (timer.current !== null) window.clearTimeout(timer.current);
    };
  }, []);

  const armar = (id: number) => {
    if (timer.current !== null) window.clearTimeout(timer.current);
    setArmado(id);
    timer.current = window.setTimeout(() => {
      setArmado(null);
      timer.current = null;
    }, ms);
  };

  const limpiar = () => {
    if (timer.current !== null) window.clearTimeout(timer.current);
    timer.current = null;
    setArmado(null);
  };

  return { armado, armar, limpiar };
}
