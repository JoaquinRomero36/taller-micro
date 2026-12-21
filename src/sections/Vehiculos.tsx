import { useEffect, useState } from "react";
import { api, mensajeError, type Cliente, type Vehiculo } from "../api";
import Toast from "../Toast";
import { useConfirmacion } from "../useConfirmacion";

type Borrador = {
  clienteId: number;
  patente: string;
  marca: string;
  modelo: string;
  anio: string;
  color: string;
  kmActual: string;
  notas: string;
};

const borradorDe = (v: Vehiculo): Borrador => ({
  clienteId: v.cliente_id,
  patente: v.patente,
  marca: v.marca,
  modelo: v.modelo,
  anio: v.anio === null ? "" : String(v.anio),
  color: v.color ?? "",
  kmActual: String(v.km_actual),
  notas: v.notas ?? "",
});

/** "" -> null (dato opcional); texto inválido -> null. */
function anioDe(texto: string): number | null {
  const n = Number.parseInt(texto, 10);
  return Number.isFinite(n) ? n : null;
}

/** "" -> 0; el km es obligatorio en la práctica pero 0 es un default válido. */
function kmDe(texto: string): number {
  const n = Number.parseInt(texto, 10);
  return Number.isFinite(n) ? n : 0;
}

function porPatente(a: Vehiculo, b: Vehiculo): number {
  return a.patente.localeCompare(b.patente, "es");
}

export default function Vehiculos() {
  const [vehiculos, setVehiculos] = useState<Vehiculo[]>([]);
  const [clientes, setClientes] = useState<Cliente[]>([]);
  // Arrancan en true para no mostrar "Sin vehículos todavía" / "Todavía no hay
  // clientes" mientras dura la primera consulta.
  const [cargandoVehiculos, setCargandoVehiculos] = useState(true);
  const [cargandoClientes, setCargandoClientes] = useState(true);
  const [seleccion, setSeleccion] = useState<number | null>(null);
  const [borrador, setBorrador] = useState<Borrador | null>(null);
  const [busqueda, setBusqueda] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [mensaje, setMensaje] = useState<string | null>(null);
  const conf = useConfirmacion();

  // alta rápida
  const [nuevoCliente, setNuevoCliente] = useState(0);
  const [nuevaPatente, setNuevaPatente] = useState("");
  const [nuevaMarca, setNuevaMarca] = useState("");
  const [nuevoModelo, setNuevoModelo] = useState("");

  const limpiarAvisos = () => {
    setError(null);
    setMensaje(null);
  };

  // Clientes: se cargan una vez, para el selector de dueño.
  useEffect(() => {
    let cancelado = false;
    api
      .clienteListar(null)
      .then((cs) => {
        if (cancelado) return;
        setClientes(cs);
        setNuevoCliente((actual) => (actual === 0 && cs.length > 0 ? cs[0].id : actual));
      })
      .catch((e) => {
        if (!cancelado) setError(mensajeError(e));
      })
      .finally(() => {
        if (!cancelado) setCargandoClientes(false);
      });
    return () => {
      cancelado = true;
    };
  }, []);

  // Listado con debounce.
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
    conf.limpiar();
    if (seleccion === null) {
      setBorrador(null);
      return;
    }
    const v = vehiculos.find((x) => x.id === seleccion);
    setBorrador(v ? borradorDe(v) : null);
    // vehiculos se lee al momento del cambio a propósito
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [seleccion]);

  async function crear() {
    limpiarAvisos();
    if (nuevoCliente === 0) {
      setError("Primero cargá un cliente para asignarle el vehículo.");
      return;
    }
    try {
      const v = await api.vehiculoCrear(
        nuevoCliente,
        nuevaPatente,
        nuevaMarca,
        nuevoModelo,
        null,
        null,
        0,
        null,
      );
      setMensaje(`Vehículo ${v.patente} agregado.`);
      setNuevaPatente("");
      setNuevaMarca("");
      setNuevoModelo("");
      setVehiculos((prev) => [...prev, v].sort(porPatente));
      setSeleccion(v.id);
    } catch (e) {
      setError(mensajeError(e));
    }
  }

  async function guardar() {
    if (seleccion === null || !borrador) return;
    limpiarAvisos();
    try {
      const actualizado = await api.vehiculoActualizar(
        seleccion,
        borrador.clienteId,
        borrador.patente,
        borrador.marca,
        borrador.modelo,
        anioDe(borrador.anio),
        borrador.color || null,
        kmDe(borrador.kmActual),
        borrador.notas || null,
      );
      setMensaje("Vehículo guardado.");
      setBorrador(borradorDe(actualizado));
      setVehiculos((prev) =>
        prev.map((x) => (x.id === seleccion ? actualizado : x)).sort(porPatente),
      );
    } catch (e) {
      setError(mensajeError(e));
    }
  }

  async function eliminar() {
    if (seleccion === null) return;
    limpiarAvisos();
    try {
      await api.vehiculoEliminar(seleccion);
      setMensaje("Vehículo eliminado.");
      setVehiculos((prev) => prev.filter((x) => x.id !== seleccion));
      setSeleccion(null);
    } catch (e) {
      setError(mensajeError(e));
    }
  }

  const actual = vehiculos.find((x) => x.id === seleccion);
  const tieneOrdenes = (actual?.ordenes ?? 0) > 0;

  return (
    <section className="seccion">
      <header className="encabezado">
        <h1>Vehículos</h1>
        <p>El registro del taller: la patente es la forma de buscarlos.</p>
      </header>

      {error && (
        <div className="banner error" role="alert">
          {error}
        </div>
      )}
      <Toast mensaje={mensaje} alCerrar={() => setMensaje(null)} />

      {!cargandoClientes && clientes.length === 0 && (
        <div className="banner aviso">
          Todavía no hay clientes. Cargá uno en <strong>Clientes</strong> para poder
          registrar vehículos.
        </div>
      )}

      <div className="grid-2">
        <article className="tarjeta">
          <h2>Listado</h2>

          <form
            className="fila-alta fila-alta-vehiculo"
            noValidate
            onSubmit={(e) => {
              e.preventDefault();
              void crear();
            }}
          >
            <input
              placeholder="Patente *"
              maxLength={8}
              value={nuevaPatente}
              onChange={(e) => setNuevaPatente(e.currentTarget.value)}
            />
            <input
              placeholder="Marca *"
              maxLength={40}
              value={nuevaMarca}
              onChange={(e) => setNuevaMarca(e.currentTarget.value)}
            />
            <input
              placeholder="Modelo *"
              maxLength={60}
              value={nuevoModelo}
              onChange={(e) => setNuevoModelo(e.currentTarget.value)}
            />
            <select
              value={nuevoCliente}
              onChange={(e) => setNuevoCliente(Number(e.currentTarget.value))}
            >
              {clientes.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.nombre}
                </option>
              ))}
            </select>
            <button className="btn" type="submit" disabled={clientes.length === 0}>
              + Agregar
            </button>
          </form>

          <input
            className="buscar"
            placeholder="Buscar por patente, marca, modelo o dueño…"
            value={busqueda}
            onChange={(e) => setBusqueda(e.currentTarget.value)}
          />

          <ul className="lista">
            {!cargandoVehiculos && vehiculos.length === 0 && (
              <li className="vacio">
                {busqueda
                  ? "Ningún vehículo coincide con la búsqueda."
                  : "Sin vehículos todavía."}
              </li>
            )}
            {vehiculos.map((v) => (
              <li
                key={v.id}
                className={v.id === seleccion ? "item activo" : "item"}
                onClick={() => setSeleccion(v.id)}
              >
                <span className="item-nombre">
                  <span className="patente">{v.patente}</span>
                  {v.marca} {v.modelo}
                  {v.ordenes > 0 && (
                    <span className="badge">
                      {v.ordenes} orden{v.ordenes === 1 ? "" : "es"}
                    </span>
                  )}
                </span>
                <span className="item-detalle">
                  {v.cliente} · {v.km_actual.toLocaleString("es-AR")} km
                </span>
              </li>
            ))}
          </ul>
        </article>

        <article className="tarjeta">
          <h2>Ficha</h2>
          {!borrador && (
            <p className="vacio">Elegí un vehículo de la lista para editar.</p>
          )}
          {borrador && seleccion !== null && (
            <>
              <div className="campo">
                <label htmlFor="vehiculo-cliente">Dueño</label>
                <select
                  id="vehiculo-cliente"
                  value={borrador.clienteId}
                  onChange={(e) =>
                    setBorrador({
                      ...borrador,
                      clienteId: Number(e.currentTarget.value),
                    })
                  }
                >
                  {clientes.map((c) => (
                    <option key={c.id} value={c.id}>
                      {c.nombre}
                    </option>
                  ))}
                </select>
              </div>

              <div className="campo-fila">
                <div className="campo">
                  <label htmlFor="vehiculo-patente">Patente</label>
                  <input
                    id="vehiculo-patente"
                    maxLength={8}
                    value={borrador.patente}
                    onChange={(e) =>
                      setBorrador({ ...borrador, patente: e.currentTarget.value })
                    }
                  />
                </div>
                <div className="campo">
                  <label htmlFor="vehiculo-anio">Año</label>
                  <input
                    id="vehiculo-anio"
                    type="number"
                    min={1900}
                    max={2100}
                    value={borrador.anio}
                    onChange={(e) =>
                      setBorrador({ ...borrador, anio: e.currentTarget.value })
                    }
                  />
                </div>
              </div>

              <div className="campo-fila">
                <div className="campo">
                  <label htmlFor="vehiculo-marca">Marca</label>
                  <input
                    id="vehiculo-marca"
                    maxLength={40}
                    value={borrador.marca}
                    onChange={(e) =>
                      setBorrador({ ...borrador, marca: e.currentTarget.value })
                    }
                  />
                </div>
                <div className="campo">
                  <label htmlFor="vehiculo-modelo">Modelo</label>
                  <input
                    id="vehiculo-modelo"
                    maxLength={60}
                    value={borrador.modelo}
                    onChange={(e) =>
                      setBorrador({ ...borrador, modelo: e.currentTarget.value })
                    }
                  />
                </div>
              </div>

              <div className="campo-fila">
                <div className="campo">
                  <label htmlFor="vehiculo-color">Color</label>
                  <input
                    id="vehiculo-color"
                    maxLength={30}
                    value={borrador.color}
                    onChange={(e) =>
                      setBorrador({ ...borrador, color: e.currentTarget.value })
                    }
                  />
                </div>
                <div className="campo">
                  <label htmlFor="vehiculo-km">Kilometraje</label>
                  <input
                    id="vehiculo-km"
                    type="number"
                    min={0}
                    value={borrador.kmActual}
                    onChange={(e) =>
                      setBorrador({ ...borrador, kmActual: e.currentTarget.value })
                    }
                  />
                </div>
              </div>

              <div className="campo">
                <label htmlFor="vehiculo-notas">Notas</label>
                <textarea
                  id="vehiculo-notas"
                  rows={3}
                  maxLength={1000}
                  value={borrador.notas}
                  onChange={(e) =>
                    setBorrador({ ...borrador, notas: e.currentTarget.value })
                  }
                />
              </div>

              <div className="acciones">
                <button className="btn btn-primario" onClick={() => void guardar()}>
                  Guardar vehículo
                </button>
                <button
                  className="btn btn-peligro"
                  disabled={tieneOrdenes}
                  title={
                    tieneOrdenes
                      ? "Tiene órdenes de trabajo: no se puede eliminar"
                      : undefined
                  }
                  onClick={() => {
                    if (conf.armado === seleccion) {
                      conf.limpiar();
                      void eliminar();
                    } else {
                      conf.armar(seleccion);
                    }
                  }}
                >
                  {conf.armado === seleccion ? "¿Seguro?" : "Eliminar"}
                </button>
              </div>

              {tieneOrdenes && (
                <p className="nota">
                  Tiene {actual?.ordenes} orden(es) de trabajo: el historial se conserva,
                  por eso no se puede eliminar.
                </p>
              )}
            </>
          )}
        </article>
      </div>
    </section>
  );
}
