import { useEffect, useState } from "react";
import { api, mensajeError, type Orden, type Vehiculo } from "../api";
import { ESTADOS_ORDEN, SIGUIENTES, etiquetaAccion, etiquetaEstado } from "../estados";
import { useConfirmacion } from "../useConfirmacion";

type Borrador = {
  fallaReportada: string;
  diagnostico: string;
  notas: string;
  fechaEstimada: string;
  kmIngreso: string;
};

const borradorDe = (o: Orden): Borrador => ({
  fallaReportada: o.falla_reportada ?? "",
  diagnostico: o.diagnostico ?? "",
  notas: o.notas ?? "",
  fechaEstimada: o.fecha_estimada ?? "",
  kmIngreso: String(o.km_ingreso),
});

export default function Ordenes() {
  const [ordenes, setOrdenes] = useState<Orden[]>([]);
  const [vehiculos, setVehiculos] = useState<Vehiculo[]>([]);
  const [seleccion, setSeleccion] = useState<number | null>(null);
  const [borrador, setBorrador] = useState<Borrador | null>(null);
  const [busqueda, setBusqueda] = useState("");
  const [filtro, setFiltro] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [mensaje, setMensaje] = useState<string | null>(null);
  const conf = useConfirmacion();

  // alta
  const [nuevoVehiculo, setNuevoVehiculo] = useState(0);
  const [nuevoKm, setNuevoKm] = useState("");
  const [nuevaFalla, setNuevaFalla] = useState("");

  const limpiarAvisos = () => {
    setError(null);
    setMensaje(null);
  };

  // Vehículos, para el selector de alta.
  useEffect(() => {
    let cancelado = false;
    api
      .vehiculoListar(null)
      .then((vs) => {
        if (cancelado) return;
        setVehiculos(vs);
        setNuevoVehiculo((actual) => (actual === 0 && vs.length > 0 ? vs[0].id : actual));
      })
      .catch((e) => {
        if (!cancelado) setError(mensajeError(e));
      });
    return () => {
      cancelado = true;
    };
  }, []);

  // Al elegir vehículo, el km de ingreso arranca en el del vehículo.
  useEffect(() => {
    const v = vehiculos.find((x) => x.id === nuevoVehiculo);
    if (v) setNuevoKm(String(v.km_actual));
  }, [nuevoVehiculo, vehiculos]);

  // Listado con debounce.
  useEffect(() => {
    let cancelado = false;
    const t = window.setTimeout(() => {
      api
        .ordenListar(filtro || null, busqueda.trim() || null)
        .then((os) => {
          if (!cancelado) setOrdenes(os);
        })
        .catch((e) => {
          if (!cancelado) setError(mensajeError(e));
        });
    }, 200);
    return () => {
      cancelado = true;
      window.clearTimeout(t);
    };
  }, [busqueda, filtro]);

  useEffect(() => {
    conf.limpiar();
    if (seleccion === null) {
      setBorrador(null);
      return;
    }
    const o = ordenes.find((x) => x.id === seleccion);
    setBorrador(o ? borradorDe(o) : null);
    // ordenes se lee al momento del cambio a propósito
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [seleccion]);

  const reemplazar = (actualizada: Orden) => {
    setOrdenes((prev) => prev.map((x) => (x.id === actualizada.id ? actualizada : x)));
    setSeleccion(actualizada.id);
    setBorrador(borradorDe(actualizada));
  };

  async function crear() {
    limpiarAvisos();
    if (nuevoVehiculo === 0) {
      setError("Primero cargá un vehículo.");
      return;
    }
    const km = Number.parseInt(nuevoKm, 10);
    try {
      const orden = await api.ordenCrear(
        nuevoVehiculo,
        Number.isFinite(km) ? km : 0,
        nuevaFalla || null,
        null,
        null,
      );
      setMensaje(`Orden ${orden.numero} abierta.`);
      setNuevaFalla("");
      setOrdenes((prev) => [orden, ...prev]);
      setSeleccion(orden.id);
    } catch (e) {
      setError(mensajeError(e));
    }
  }

  async function guardar() {
    if (seleccion === null || !borrador) return;
    limpiarAvisos();
    const actual = ordenes.find((o) => o.id === seleccion);
    const km =
      actual?.estado === "ingresado" ? Number.parseInt(borrador.kmIngreso, 10) : null;
    try {
      const actualizada = await api.ordenActualizar(
        seleccion,
        borrador.fallaReportada || null,
        borrador.diagnostico || null,
        borrador.notas || null,
        borrador.fechaEstimada || null,
        km !== null && Number.isFinite(km) ? km : null,
      );
      setMensaje("Orden guardada.");
      reemplazar(actualizada);
    } catch (e) {
      setError(mensajeError(e));
    }
  }

  async function cambiarEstado(estado: string) {
    if (seleccion === null) return;
    limpiarAvisos();
    try {
      const actualizada = await api.ordenCambiarEstado(seleccion, estado);
      setMensaje(`Orden ${actualizada.numero}: ${etiquetaEstado(actualizada.estado)}.`);
      reemplazar(actualizada);
      // Si el filtro oculta el nuevo estado, recargamos para no dejar una fila fantasma.
      if (filtro && filtro !== actualizada.estado) {
        setSeleccion(null);
      }
    } catch (e) {
      setError(mensajeError(e));
    }
  }

  async function eliminar() {
    if (seleccion === null) return;
    limpiarAvisos();
    try {
      await api.ordenEliminar(seleccion);
      setMensaje("Orden eliminada.");
      setOrdenes((prev) => prev.filter((x) => x.id !== seleccion));
      setSeleccion(null);
    } catch (e) {
      setError(mensajeError(e));
    }
  }

  const actual = ordenes.find((o) => o.id === seleccion);
  const esIngresada = actual?.estado === "ingresado";
  const sePuedeBorrar =
    actual !== undefined &&
    (actual.estado === "ingresado" || actual.estado === "cancelado") &&
    actual.presupuestos === 0 &&
    actual.reparaciones === 0;

  return (
    <section className="seccion">
      <header className="encabezado">
        <h1>Órdenes de trabajo</h1>
        <p>Qué entró al taller, por qué, y en qué estado está.</p>
      </header>

      {error && (
        <div className="banner error" role="alert">
          {error}
        </div>
      )}
      {mensaje && <div className="banner ok">{mensaje}</div>}

      {vehiculos.length === 0 && (
        <div className="banner aviso">
          Todavía no hay vehículos. Cargá uno en <strong>Vehículos</strong> para poder
          abrir una orden.
        </div>
      )}

      <div className="grid-2">
        <article className="tarjeta">
          <h2>Órdenes</h2>

          <form
            className="fila-alta fila-alta-orden"
            noValidate
            onSubmit={(e) => {
              e.preventDefault();
              void crear();
            }}
          >
            <select
              value={nuevoVehiculo}
              onChange={(e) => setNuevoVehiculo(Number(e.currentTarget.value))}
            >
              {vehiculos.map((v) => (
                <option key={v.id} value={v.id}>
                  {v.patente} · {v.marca} {v.modelo} — {v.cliente}
                </option>
              ))}
            </select>
            <input
              type="number"
              min={0}
              placeholder="Km de ingreso"
              value={nuevoKm}
              onChange={(e) => setNuevoKm(e.currentTarget.value)}
            />
            <input
              placeholder="Falla reportada"
              maxLength={2000}
              value={nuevaFalla}
              onChange={(e) => setNuevaFalla(e.currentTarget.value)}
            />
            <button className="btn" type="submit" disabled={vehiculos.length === 0}>
              + Abrir orden
            </button>
          </form>

          <div className="fila-filtros">
            <input
              className="buscar"
              placeholder="Buscar por número, patente, dueño o falla…"
              value={busqueda}
              onChange={(e) => setBusqueda(e.currentTarget.value)}
            />
            <select value={filtro} onChange={(e) => setFiltro(e.currentTarget.value)}>
              <option value="">Todos los estados</option>
              {ESTADOS_ORDEN.map((e) => (
                <option key={e.id} value={e.id}>
                  {e.etiqueta}
                </option>
              ))}
            </select>
          </div>

          <ul className="lista">
            {ordenes.length === 0 && (
              <li className="vacio">
                {busqueda || filtro
                  ? "Ninguna orden coincide con el filtro."
                  : "Sin órdenes todavía."}
              </li>
            )}
            {ordenes.map((o) => (
              <li
                key={o.id}
                className={o.id === seleccion ? "item activo" : "item"}
                onClick={() => setSeleccion(o.id)}
              >
                <span className="item-nombre">
                  <span className="numero-orden">{o.numero}</span>
                  <span className={`estado estado-${o.estado}`}>
                    {etiquetaEstado(o.estado)}
                  </span>
                </span>
                <span className="item-detalle">
                  {o.patente} · {o.cliente} · {o.fecha_ingreso}
                </span>
              </li>
            ))}
          </ul>
        </article>

        <article className="tarjeta">
          <h2>Ficha de la orden</h2>
          {!borrador || !actual ? (
            <p className="vacio">Elegí una orden de la lista para verla.</p>
          ) : (
            <>
              <div className="orden-cabecera">
                <strong>{actual.numero}</strong>
                <span className={`estado estado-${actual.estado}`}>
                  {etiquetaEstado(actual.estado)}
                </span>
              </div>
              <p className="orden-datos">
                {actual.patente} · {actual.vehiculo}
                <br />
                {actual.cliente}
                <br />
                Ingreso {actual.fecha_ingreso} · {actual.km_ingreso.toLocaleString("es-AR")} km
                {actual.fecha_entrega && (
                  <>
                    <br />
                    Entrega {actual.fecha_entrega}
                  </>
                )}
              </p>

              <div className="campo-fila">
                <div className="campo">
                  <label htmlFor="orden-km">Km de ingreso</label>
                  <input
                    id="orden-km"
                    type="number"
                    min={0}
                    disabled={!esIngresada}
                    title={
                      esIngresada
                        ? undefined
                        : "Solo editable mientras la orden está en estado ingresado"
                    }
                    value={borrador.kmIngreso}
                    onChange={(e) =>
                      setBorrador({ ...borrador, kmIngreso: e.currentTarget.value })
                    }
                  />
                </div>
                <div className="campo">
                  <label htmlFor="orden-estimada">Entrega estimada</label>
                  <input
                    id="orden-estimada"
                    type="date"
                    value={borrador.fechaEstimada}
                    onChange={(e) =>
                      setBorrador({ ...borrador, fechaEstimada: e.currentTarget.value })
                    }
                  />
                </div>
              </div>

              <div className="campo">
                <label htmlFor="orden-falla">Falla reportada</label>
                <textarea
                  id="orden-falla"
                  rows={2}
                  maxLength={2000}
                  value={borrador.fallaReportada}
                  onChange={(e) =>
                    setBorrador({ ...borrador, fallaReportada: e.currentTarget.value })
                  }
                />
              </div>

              <div className="campo">
                <label htmlFor="orden-diagnostico">Diagnóstico</label>
                <textarea
                  id="orden-diagnostico"
                  rows={3}
                  maxLength={2000}
                  value={borrador.diagnostico}
                  onChange={(e) =>
                    setBorrador({ ...borrador, diagnostico: e.currentTarget.value })
                  }
                />
              </div>

              <div className="campo">
                <label htmlFor="orden-notas">Notas internas</label>
                <textarea
                  id="orden-notas"
                  rows={2}
                  maxLength={2000}
                  value={borrador.notas}
                  onChange={(e) =>
                    setBorrador({ ...borrador, notas: e.currentTarget.value })
                  }
                />
              </div>

              <div className="acciones">
                <button className="btn btn-primario" onClick={() => void guardar()}>
                  Guardar
                </button>
                <button
                  className="btn btn-peligro"
                  disabled={!sePuedeBorrar}
                  title={
                    sePuedeBorrar
                      ? undefined
                      : "Solo se borran órdenes ingresadas o canceladas, sin presupuestos ni reparaciones"
                  }
                  onClick={() => {
                    if (conf.armado === seleccion) {
                      conf.limpiar();
                      void eliminar();
                    } else if (seleccion !== null) {
                      conf.armar(seleccion);
                    }
                  }}
                >
                  {conf.armado === seleccion ? "¿Seguro?" : "Eliminar"}
                </button>
              </div>

              <h2 className="subtitulo-acciones">Avanzar el estado</h2>
              <div className="acciones">
                {SIGUIENTES[actual.estado]?.length === 0 && (
                  <p className="nota">La orden está entregada: el historial es final.</p>
                )}
                {(SIGUIENTES[actual.estado] ?? []).map((destino) => (
                  <button
                    key={destino}
                    className={
                      destino === "cancelado" ? "btn btn-peligro" : "btn btn-secundario"
                    }
                    onClick={() => void cambiarEstado(destino)}
                  >
                    {etiquetaAccion(destino)}
                  </button>
                ))}
              </div>

              {(actual.presupuestos > 0 || actual.reparaciones > 0) && (
                <p className="nota">
                  {actual.presupuestos} presupuesto(s) · {actual.reparaciones} reparación(es)
                </p>
              )}
            </>
          )}
        </article>
      </div>
    </section>
  );
}
