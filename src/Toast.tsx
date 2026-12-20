import { useEffect, useRef } from "react";

type Props = {
  mensaje: string | null;
  alCerrar: () => void;
};

/**
 * Aviso breve de acción cumplida: entra animado abajo a la derecha y se va solo.
 * No tapa el formulario ni empuja el contenido como el banner viejo.
 */
export default function Toast({ mensaje, alCerrar }: Props) {
  const cerrarRef = useRef(alCerrar);

  useEffect(() => {
    cerrarRef.current = alCerrar;
  });

  useEffect(() => {
    if (!mensaje) return;
    const t = window.setTimeout(() => cerrarRef.current(), 2800);
    return () => window.clearTimeout(t);
  }, [mensaje]);

  if (!mensaje) return null;

  return (
    <div className="toast" role="status" aria-live="polite" key={mensaje}>
      <span className="toast-icono" aria-hidden="true">
        ✓
      </span>
      <span className="toast-texto">{mensaje}</span>
      <button
        type="button"
        className="toast-cerrar"
        aria-label="Cerrar aviso"
        onClick={alCerrar}
      >
        ×
      </button>
    </div>
  );
}
