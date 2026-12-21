import { useEffect, useState } from "react";
import { api, mensajeError, type Orden, type Presupuesto, type Reparacion, type Vehiculo } from "../api";
import { centavosAInput, formatearCentavos, parsearImporte } from "../dinero";
import {
  ESTADOS_ORDEN,
  SIGUIENTES,
  etiquetaAccion,
  etiquetaEstado,
  etiquetaEstadoPresupuesto,
} from "../estados";
import Toast from "../Toast";
import { useConfirmacion } from "../useConfirmacion";

type Borrador = {
  fallaReportada: string;
  diagnostico: string;
  notas: string;
  fechaEstimada: string;
  kmIngreso: string;
};

type RepForm = { descripcion: string; fecha: string; km: string; importe: string };

const borradorDe = (o: Orden): Borrador => ({
  fallaReportada: o.falla_reportada ?? "",
  diagnostico: o.diagnostico ?? "",
  notas: o.notas ?? "",
  fechaEstimada: o.fecha_estimada ?? "",
  kmIngreso: String(o.km_ingreso),
});

/** Fecha de hoy en formato YYYY-MM-DD, en hora local (no UTC). */
function hoyLocal(): string {
  const d = new Date();
  const mes = String(d.getMonth() + 1).padStart(2, "0");
  const dia = String(d.getDate()).padStart(2, "0");
  return `${d.getFullYear()}-${mes}-${dia}`;
}

/** El trabajo se registra hoy, al km con el que entró la orden. */
const repVacio = (km: number): RepForm => ({
  descripcion: "",
  fecha: hoyLocal(),
  km: String(km),
  importe: "",
});

/** Entregada o cancelada: la orden ya es historial, no trabajo en curso. */
const estaCerrada = (estado: string) =>
  estado === "entregado" || estado === "cancelado";

type Props = {
  /** Salta a Presupuestos con esta orden preseleccionada (y el presupuesto, si se indicó). */
  onPresupuestar: (ordenId: number, presupuestoId: number | null) => void;
};

export default function Ordenes({ onPresupuestar }: Props) {
  const [ordenes, setOrdenes] = useState<Orden[]>([]);
  const [vehiculos, setVehiculos] = useState<Vehiculo[]>([]);
  // Arrancan en true para no mostrar "Sin órdenes todavía" / "Todavía no hay
  // vehículos" mientras dura la primera consulta.
  const [cargandoOrdenes, setCargandoOrdenes] = useState(true);
  const [cargandoVehiculos, setCargandoVehiculos] = useState(true);
  const [seleccion, setSeleccion] = useState<number | null>(null);
  const [borrador, setBorrador] = useState<Borrador | null>(null);
  const [busqueda, setBusqueda] = useState("");
  const [filtro, setFiltro] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [mensaje, setMensaje] = useState<string | null>(null);
  const conf = useConfirmacion();
  const confRep = useConfirmacion();

  // trabajo realizado sobre la orden elegida
  const [reparaciones, setReparaciones] = useState<Reparacion[]>([]);
  const [presupuestosOrden, setPresupuestosOrden] = useState<Presupuesto[]>([]);
  const [repForm, setRepForm] = useState<RepForm>(repVacio(0));
  const [editandoRep, setEditandoRep] = useState<number | null>(null);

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
      })
      .finally(() => {
        if (!cancelado) setCargandoVehiculos(false);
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
        })
        .finally(() => {
          if (!cancelado) setCargandoOrdenes(false);
        });
    }, 200);
    return () => {
      cancelado = true;
      window.clearTimeout(t);
    };
  }, [busqueda, filtro]);

  useEffect(() => {
    conf.limpiar();
    confRep.limpiar();
    setEditandoRep(null);
    if (seleccion === null) {
      setBorrador(null);
      setReparaciones([]);
      setPresupuestosOrden([]);
      return;
    }
    const o = ordenes.find((x) => x.id === seleccion);
    setBorrador(o ? borradorDe(o) : null);
    setRepForm(repVacio(o?.km_ingreso ?? 0));

    let cancelado = false;
    api
      .reparacionListar(seleccion)
      .then((rs) => {
        if (!cancelado) setReparaciones(rs);
      })
      .catch((e) => {
        if (!cancelado) setError(mensajeError(e));
      });
    api
      .presupuestoListar(null)
      .then((ps) => {
        if (!cancelado) {
          setPresupuestosOrden(ps.filter((p) => p.orden_id === seleccion));
        }
      })
      .catch((e) => {
        if (!cancelado) setError(mensajeError(e));
      });
    return () => {
      cancelado = true;
    };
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

  function ajustarContadorReparaciones(delta: number) {
    if (seleccion === null) return;
    setOrdenes((prev) =>
      prev.map((o) =>
        o.id === seleccion
          ? { ...o, reparaciones: Math.max(0, o.reparaciones + delta) }
          : o,
      ),
    );
  }

  async function guardarReparacion() {
    if (seleccion === null || !actual) return;
    limpiarAvisos();
    if (!repForm.descripcion.trim()) {
      setError("Escribí qué se hizo en la reparación.");
      return;
    }
    const importe = repForm.importe.trim() === "" ? 0 : parsearImporte(repForm.importe);
    if (importe === null) {
      setError("El importe no es un número válido.");
      return;
    }
    const kmTexto = repForm.km.trim();
    const km = kmTexto === "" ? null : Number.parseInt(kmTexto, 10);
    if (km !== null && !Number.isFinite(km)) {
      setError("El kilometraje tiene que ser un número.");
      return;
    }
    try {
      if (editandoRep === null) {
        const nueva = await api.reparacionCrear(
          seleccion,
          repForm.descripcion,
          repForm.fecha || null,
          km,
          importe,
        );
        setReparaciones((prev) => [...prev, nueva]);
        ajustarContadorReparaciones(1);
        setMensaje("Reparación registrada.");
      } else {
        const editada = await api.reparacionActualizar(
          editandoRep,
          repForm.descripcion,
          repForm.fecha || null,
          km,
          importe,
        );
        setReparaciones((prev) => prev.map((r) => (r.id === editada.id ? editada : r)));
        setMensaje("Reparación actualizada.");
      }
      setEditandoRep(null);
      setRepForm(repVacio(actual.km_ingreso));
    } catch (e) {
      setError(mensajeError(e));
    }
  }

  function editarReparacion(r: Reparacion) {
    setEditandoRep(r.id);
    setRepForm({
      descripcion: r.descripcion,
      fecha: r.fecha,
      km: r.km === null ? "" : String(r.km),
      importe: centavosAInput(r.importe_centavos),
    });
  }

  async function eliminarReparacion(id: number) {
    limpiarAvisos();
    try {
      await api.reparacionEliminar(id);
      setReparaciones((prev) => prev.filter((r) => r.id !== id));
      ajustarContadorReparaciones(-1);
      if (editandoRep === id) {
        setEditandoRep(null);
        setRepForm(repVacio(actual?.km_ingreso ?? 0));
      }
      setMensaje("Reparación eliminada.");
    } catch (e) {
      setError(mensajeError(e));
    }
  }

  const actual = ordenes.find((o) => o.id === seleccion);
  const esIngresada = actual?.estado === "ingresado";
  const esCerrada = actual !== undefined && estaCerrada(actual.estado);
  const cerradaComo = actual?.estado === "entregado" ? "entregada" : "cancelada";
  const totalReparaciones = reparaciones.reduce((t, r) => t + r.importe_centavos, 0);
  const sePuedeBorrar =
    actual !== undefined &&
    (actual.estado === "ingresado" || actual.estado === "cancelado") &&
    actual.presupuestos === 0 &&
    actual.reparaciones === 0;

  // Las que están en el taller van arriba y destacadas; las cerradas, aparte.
  const enCurso = ordenes.filter((o) => !estaCerrada(o.estado));
  const cerradas = ordenes.filter((o) => estaCerrada(o.estado));

  const renderOrden = (o: Orden) => {
    const cerrada = estaCerrada(o.estado);
    return (
      <li
        key={o.id}
        className={[
          "item",
          "item-orden",
          o.id === seleccion ? "activo" : "",
          cerrada ? "item-cerrada" : "",
        ]
          .filter(Boolean)
          .join(" ")}
        onClick={() => setSeleccion(o.id)}
      >
        <span className="item-nombre">
          <span className="numero-orden">{o.numero}</span>
          <span className={`estado estado-${o.estado}`}>
            {etiquetaEstado(o.estado)}
          </span>
          <span className="item-fecha">{o.fecha_ingreso}</span>
        </span>
        <span className="item-detalle item-detalle-orden">
          <span className="patente patente-lista">{o.patente}</span>
          <span className="item-cliente">{o.cliente}</span>
          <span className="item-vehiculo">· {o.vehiculo}</span>
        </span>
        {o.falla_reportada && (
          <span className="item-falla">{o.falla_reportada}</span>
        )}
      </li>
    );
  };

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
      <Toast mensaje={mensaje} alCerrar={() => setMensaje(null)} />

      {!cargandoVehiculos && vehiculos.length === 0 && (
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

          <ul className="lista lista-ordenes">
            {!cargandoOrdenes && ordenes.length === 0 && (
              <li className="vacio">
                {busqueda || filtro
                  ? "Ninguna orden coincide con el filtro."
                  : "Sin órdenes todavía."}
              </li>
            )}
            {!filtro && enCurso.length > 0 && (
              <li className="grupo-lista">
                <span>En curso</span>
                <span className="grupo-cuenta">{enCurso.length}</span>
              </li>
            )}
            {(filtro ? ordenes : enCurso).map(renderOrden)}
            {!filtro && cerradas.length > 0 && (
              <li className="grupo-lista grupo-cerradas">
                <span>Cerradas</span>
                <span className="grupo-cuenta">{cerradas.length}</span>
              </li>
            )}
            {!filtro && cerradas.map(renderOrden)}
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

              {esCerrada && (
                <p className="nota">
                  La orden está {cerradaComo}: la ficha queda como historial y no se
                  edita. Si hay algo nuevo, abrí una orden.
                </p>
              )}

              <div className="bloque-presupuesto">
                <div className="bloque-presupuesto-cabecera">
                  <span className="bloque-titulo">Presupuesto</span>
                  {!esCerrada && (
                    <button
                      className="btn btn-mini"
                      type="button"
                      onClick={() => onPresupuestar(actual.id, null)}
                    >
                      + Presupuestar
                    </button>
                  )}
                </div>
                {presupuestosOrden.length === 0 ? (
                  <p className="nota">
                    {actual.presupuestos > 0
                      ? "Cargando presupuestos…"
                      : "Esta orden todavía no tiene presupuesto."}
                  </p>
                ) : (
                  <ul className="lista-presupuestos-orden">
                    {presupuestosOrden.map((p) => (
                      <li key={p.id}>
                        <span className={`estado estado-${p.estado}`}>
                          {etiquetaEstadoPresupuesto(p.estado)}
                        </span>
                        <span className="presupuesto-total">
                          {formatearCentavos(p.total_centavos)}
                        </span>
                        <button
                          className="btn btn-mini"
                          type="button"
                          onClick={() => onPresupuestar(p.orden_id, p.id)}
                        >
                          Abrir
                        </button>
                      </li>
                    ))}
                  </ul>
                )}
              </div>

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
                    disabled={esCerrada}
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
                  disabled={esCerrada}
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
                  disabled={esCerrada}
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
                  disabled={esCerrada}
                  value={borrador.notas}
                  onChange={(e) =>
                    setBorrador({ ...borrador, notas: e.currentTarget.value })
                  }
                />
              </div>

              <div className="acciones">
                <button
                  className="btn btn-primario"
                  disabled={esCerrada}
                  title={
                    esCerrada
                      ? "La orden está cerrada: la ficha no se edita"
                      : undefined
                  }
                  onClick={() => void guardar()}
                >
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
                {(SIGUIENTES[actual.estado] ?? []).map((destino) => {
                  const faltaPresupuesto =
                    destino === "presupuestado" && actual.presupuestos === 0;
                  return (
                    <button
                      key={destino}
                      className={
                        destino === "cancelado" ? "btn btn-peligro" : "btn btn-secundario"
                      }
                      disabled={faltaPresupuesto}
                      title={
                        faltaPresupuesto
                          ? "Primero creá un presupuesto para esta orden"
                          : undefined
                      }
                      onClick={() => void cambiarEstado(destino)}
                    >
                      {etiquetaAccion(destino)}
                    </button>
                  );
                })}
              </div>

              <h2 className="subtitulo-acciones">Trabajo realizado</h2>
              <div className="tabla-items-scroll">
                <table className="tabla-items tabla-reparaciones">
                  <thead>
                    <tr>
                      <th>Fecha</th>
                      <th>Qué se hizo</th>
                      <th className="num">Km</th>
                      <th className="num">Importe</th>
                      <th />
                    </tr>
                  </thead>
                  <tbody>
                    {reparaciones.length === 0 && (
                      <tr>
                        <td colSpan={5} className="vacio">
                          Sin trabajo registrado todavía.
                        </td>
                      </tr>
                    )}
                    {reparaciones.map((r) => (
                      <tr key={r.id} className={r.id === editandoRep ? "activo" : ""}>
                        <td className="celda-fecha">{r.fecha}</td>
                        <td>{r.descripcion}</td>
                        <td className="num">
                          {r.km === null ? "—" : r.km.toLocaleString("es-AR")}
                        </td>
                        <td className="num">{formatearCentavos(r.importe_centavos)}</td>
                        <td className="acciones-fila">
                          {!esCerrada && (
                            <>
                              <button
                                className="btn btn-mini"
                                onClick={() => editarReparacion(r)}
                              >
                                Editar
                              </button>
                              <button
                                className="btn btn-mini btn-peligro"
                                onClick={() => {
                                  if (confRep.armado === r.id) {
                                    confRep.limpiar();
                                    void eliminarReparacion(r.id);
                                  } else {
                                    confRep.armar(r.id);
                                  }
                                }}
                              >
                                {confRep.armado === r.id ? "¿Seguro?" : "Borrar"}
                              </button>
                            </>
                          )}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                  {reparaciones.length > 0 && (
                    <tfoot>
                      <tr className="total">
                        <td colSpan={3}>Total</td>
                        <td className="num">{formatearCentavos(totalReparaciones)}</td>
                        <td />
                      </tr>
                    </tfoot>
                  )}
                </table>
              </div>

              {esCerrada ? (
                <p className="nota">
                  La orden está {cerradaComo}: el trabajo registrado no se toca. Si hay
                  algo nuevo, abrí una orden.
                </p>
              ) : (
                <form
                  className="fila-item fila-reparacion"
                  noValidate
                  onSubmit={(e) => {
                    e.preventDefault();
                    void guardarReparacion();
                  }}
                >
                  <input
                    placeholder="Qué se hizo *"
                    maxLength={300}
                    value={repForm.descripcion}
                    onChange={(e) =>
                      setRepForm({ ...repForm, descripcion: e.currentTarget.value })
                    }
                  />
                  <input
                    type="date"
                    value={repForm.fecha}
                    onChange={(e) =>
                      setRepForm({ ...repForm, fecha: e.currentTarget.value })
                    }
                  />
                  <input
                    type="number"
                    min={0}
                    placeholder="Km"
                    value={repForm.km}
                    onChange={(e) => setRepForm({ ...repForm, km: e.currentTarget.value })}
                  />
                  <input
                    className="precio"
                    placeholder="Importe"
                    value={repForm.importe}
                    onChange={(e) =>
                      setRepForm({ ...repForm, importe: e.currentTarget.value })
                    }
                  />
                  <button className="btn" type="submit">
                    {editandoRep === null ? "+ Registrar" : "Guardar"}
                  </button>
                  {editandoRep !== null && (
                    <button
                      className="btn btn-secundario"
                      type="button"
                      onClick={() => {
                        setEditandoRep(null);
                        setRepForm(repVacio(actual.km_ingreso));
                      }}
                    >
                      Cancelar
                    </button>
                  )}
                </form>
              )}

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
