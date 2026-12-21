import { useEffect, useState } from "react";
import { api, mensajeError, type HistorialOrden, type Vehiculo } from "../api";
import { formatearCentavos } from "../dinero";

/**
 * Historial de reparaciones: no es una tabla aparte, es una consulta sobre las
 * órdenes entregadas de un vehículo. Acá solo se lee.
 */
export default function Historial() {
  const [vehiculos, setVehiculos] = useState<Vehiculo[]>([]);
  // Arranca en true para no mostrar "Todavía no hay vehículos" mientras carga.
  const [cargandoVehiculos, setCargandoVehiculos] = useState(true);
  const [busqueda, setBusqueda] = useState("");
  // Se guarda el vehículo entero para que el detalle no dependa del filtro.
  const [elegido, setElegido] = useState<Vehiculo | null>(null);
  const [historial, setHistorial] = useState<HistorialOrden[]>([]);
  const [cargando, setCargando] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // Listado de vehículos con debounce.
  useEffect(() => {
    let cancelado = false;
    const t = window.setTimeout(() => {
      api
        .vehiculoListar(busqueda.trim() || null)
        .then((vs) => {
          if (!cancelado) setVehiculos(vs);
        })
        .catch((e) => {
          if (!cancelado) setError(mensajeError(e));
        })
        .finally(() => {
          if (!cancelado) setCargandoVehiculos(false);
        });
    }, 200);
    return () => {
      cancelado = true;
      window.clearTimeout(t);
    };
  }, [busqueda]);

  useEffect(() => {
    if (elegido === null) {
      setHistorial([]);
      return;
    }
    let cancelado = false;
    setCargando(true);
    api
      .vehiculoHistorial(elegido.id)
      .then((h) => {
        if (!cancelado) setHistorial(h);
      })
      .catch((e) => {
        if (!cancelado) setError(mensajeError(e));
      })
      .finally(() => {
        if (!cancelado) setCargando(false);
      });
    return () => {
      cancelado = true;
    };
  }, [elegido]);

  const totalTrabajos = historial.reduce((t, h) => t + h.reparaciones.length, 0);
  const totalImporte = historial.reduce((t, h) => t + h.total_centavos, 0);

  return (
    <section className="seccion">
      <header className="encabezado">
        <h1>Historial de reparaciones</h1>
        <p>Qué se le hizo a cada vehículo, según sus órdenes ya entregadas.</p>
      </header>

      {error && (
        <div className="banner error" role="alert">
          {error}
        </div>
      )}

      {!cargandoVehiculos && vehiculos.length === 0 && !busqueda && (
        <div className="banner aviso">
          Todavía no hay vehículos. Cargá uno en <strong>Vehículos</strong> para empezar.
        </div>
      )}

      <div className="grid-2">
        <article className="tarjeta">
          <h2>Vehículos</h2>

          <input
            className="buscar"
            placeholder="Buscar por patente, marca, modelo o dueño…"
            value={busqueda}
            onChange={(e) => setBusqueda(e.currentTarget.value)}
          />

          <ul className="lista">
            {!cargandoVehiculos && vehiculos.length === 0 && (
              <li className="vacio">
                {busqueda ? "Ningún vehículo coincide." : "Sin vehículos todavía."}
              </li>
            )}
            {vehiculos.map((v) => (
              <li
                key={v.id}
                className={v.id === elegido?.id ? "item activo" : "item"}
                onClick={() => setElegido(v)}
              >
                <span className="item-nombre">
                  <span className="numero-orden">{v.patente}</span>
                </span>
                <span className="item-detalle">
                  {v.marca} {v.modelo} · {v.cliente}
                </span>
                <span className="item-detalle">
                  {v.km_actual.toLocaleString("es-AR")} km · {v.ordenes} orden(es)
                </span>
              </li>
            ))}
          </ul>
        </article>

        <article className="tarjeta">
          <h2>Historial</h2>
          {elegido === null ? (
            <p className="vacio">Elegí un vehículo de la lista para ver qué se le hizo.</p>
          ) : (
            <>
              <div className="orden-cabecera">
                <strong>
                  {elegido.patente} · {elegido.marca} {elegido.modelo}
                </strong>
              </div>
              <p className="orden-datos">
                {elegido.cliente}
                <br />
                {elegido.km_actual.toLocaleString("es-AR")} km actuales
              </p>

              <div className="resumen-historial">
                <div>
                  <span className="resumen-etiqueta">Órdenes entregadas</span>
                  <strong className="resumen-valor">{historial.length}</strong>
                </div>
                <div>
                  <span className="resumen-etiqueta">Trabajos registrados</span>
                  <strong className="resumen-valor">{totalTrabajos}</strong>
                </div>
                <div>
                  <span className="resumen-etiqueta">Total facturado</span>
                  <strong className="resumen-valor">{formatearCentavos(totalImporte)}</strong>
                </div>
              </div>

              {cargando && <p className="nota">Buscando…</p>}

              {!cargando && historial.length === 0 && (
                <p className="vacio">
                  Todavía no hay órdenes entregadas para este vehículo. El historial se
                  arma solo cuando una orden pasa a <strong>Entregado</strong>.
                </p>
              )}

              {historial.map((h) => (
                <article key={h.orden_id} className="historial-orden">
                  <div className="historial-cabecera">
                    <strong>{h.numero}</strong>
                    <span>{h.fecha_entrega ?? "Sin fecha de entrega"}</span>
                  </div>
                  <p className="orden-datos">
                    {h.km_ingreso.toLocaleString("es-AR")} km al ingresar
                    {h.falla_reportada && <> · {h.falla_reportada}</>}
                  </p>
                  {h.diagnostico && <p className="nota">Diagnóstico: {h.diagnostico}</p>}

                  <div className="tabla-items-scroll">
                    <table className="tabla-items">
                      <thead>
                        <tr>
                          <th>Fecha</th>
                          <th>Qué se hizo</th>
                          <th className="num">Km</th>
                          <th className="num">Importe</th>
                        </tr>
                      </thead>
                      <tbody>
                        {h.reparaciones.length === 0 && (
                          <tr>
                            <td colSpan={4} className="vacio">
                              Sin reparaciones cargadas.
                            </td>
                          </tr>
                        )}
                        {h.reparaciones.map((r) => (
                          <tr key={r.id}>
                            <td className="celda-fecha">{r.fecha}</td>
                            <td>{r.descripcion}</td>
                            <td className="num">
                              {r.km === null ? "—" : r.km.toLocaleString("es-AR")}
                            </td>
                            <td className="num">{formatearCentavos(r.importe_centavos)}</td>
                          </tr>
                        ))}
                      </tbody>
                      <tfoot>
                        <tr className="total">
                          <td colSpan={3}>Total</td>
                          <td className="num">{formatearCentavos(h.total_centavos)}</td>
                        </tr>
                      </tfoot>
                    </table>
                  </div>
                </article>
              ))}
            </>
          )}
        </article>
      </div>
    </section>
  );
}
