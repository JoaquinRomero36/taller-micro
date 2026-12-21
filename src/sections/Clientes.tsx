import { useEffect, useState } from "react";
import { api, mensajeError, type Cliente } from "../api";
import Toast from "../Toast";
import { useConfirmacion } from "../useConfirmacion";

type Borrador = {
  nombre: string;
  telefono: string;
  email: string;
  notas: string;
};

const borradorDe = (c: Cliente): Borrador => ({
  nombre: c.nombre,
  telefono: c.telefono ?? "",
  email: c.email ?? "",
  notas: c.notas ?? "",
});

function porNombre(a: Cliente, b: Cliente): number {
  return a.nombre.localeCompare(b.nombre, "es");
}

export default function Clientes() {
  const [clientes, setClientes] = useState<Cliente[]>([]);
  // Arranca en true para no mostrar "Sin clientes todavía" mientras carga.
  const [cargando, setCargando] = useState(true);
  const [seleccion, setSeleccion] = useState<number | null>(null);
  const [borrador, setBorrador] = useState<Borrador | null>(null);
  const [busqueda, setBusqueda] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [mensaje, setMensaje] = useState<string | null>(null);
  const conf = useConfirmacion();

  // alta rápida
  const [nuevoNombre, setNuevoNombre] = useState("");
  const [nuevoTelefono, setNuevoTelefono] = useState("");

  const limpiarAvisos = () => {
    setError(null);
    setMensaje(null);
  };

  // Carga inicial + refiltro con debounce. Después los updates son locales.
  useEffect(() => {
    let cancelado = false;
    const t = window.setTimeout(() => {
      api
        .clienteListar(busqueda.trim() || null)
        .then((cs) => {
          if (!cancelado) setClientes(cs);
        })
        .catch((e) => {
          if (!cancelado) setError(mensajeError(e));
        })
        .finally(() => {
          if (!cancelado) setCargando(false);
        });
    }, 200);
    return () => {
      cancelado = true;
      window.clearTimeout(t);
    };
  }, [busqueda]);

  // Al cambiar de selección: borrador local desde la lista ya cargada.
  useEffect(() => {
    conf.limpiar();
    if (seleccion === null) {
      setBorrador(null);
      return;
    }
    const c = clientes.find((x) => x.id === seleccion);
    setBorrador(c ? borradorDe(c) : null);
    // clientes se lee al momento del cambio a propósito
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [seleccion]);

  async function crear() {
    limpiarAvisos();
    try {
      const c = await api.clienteCrear(nuevoNombre, nuevoTelefono || null, null, null);
      setMensaje(`Cliente "${c.nombre}" creado.`);
      setNuevoNombre("");
      setNuevoTelefono("");
      setClientes((prev) => [...prev, c].sort(porNombre));
      setSeleccion(c.id);
    } catch (e) {
      setError(mensajeError(e));
    }
  }

  async function guardar() {
    if (seleccion === null || !borrador) return;
    limpiarAvisos();
    try {
      const actualizado = await api.clienteActualizar(
        seleccion,
        borrador.nombre,
        borrador.telefono || null,
        borrador.email || null,
        borrador.notas || null,
      );
      setMensaje("Ficha guardada.");
      setBorrador(borradorDe(actualizado));
      setClientes((prev) =>
        prev.map((x) => (x.id === seleccion ? actualizado : x)).sort(porNombre),
      );
    } catch (e) {
      setError(mensajeError(e));
    }
  }

  async function eliminar() {
    if (seleccion === null) return;
    limpiarAvisos();
    try {
      await api.clienteEliminar(seleccion);
      setMensaje("Cliente eliminado.");
      setClientes((prev) => prev.filter((x) => x.id !== seleccion));
      setSeleccion(null);
    } catch (e) {
      setError(mensajeError(e));
    }
  }

  const actual = clientes.find((x) => x.id === seleccion);
  const tieneVehiculos = (actual?.vehiculos ?? 0) > 0;

  return (
    <section className="seccion">
      <header className="encabezado">
        <h1>Clientes</h1>
        <p>Dueños de los vehículos que atiende el taller.</p>
      </header>

      {error && (
        <div className="banner error" role="alert">
          {error}
        </div>
      )}
      <Toast mensaje={mensaje} alCerrar={() => setMensaje(null)} />

      <div className="grid-2">
        <article className="tarjeta">
          <h2>Listado</h2>

          <form
            className="fila-alta"
            noValidate
            onSubmit={(e) => {
              e.preventDefault();
              void crear();
            }}
          >
            <input
              placeholder="Nombre *"
              maxLength={120}
              value={nuevoNombre}
              onChange={(e) => setNuevoNombre(e.currentTarget.value)}
            />
            <input
              placeholder="Teléfono"
              maxLength={40}
              value={nuevoTelefono}
              onChange={(e) => setNuevoTelefono(e.currentTarget.value)}
            />
            <button className="btn" type="submit">
              + Agregar
            </button>
          </form>

          <input
            className="buscar"
            placeholder="Buscar por nombre, teléfono o email…"
            value={busqueda}
            onChange={(e) => setBusqueda(e.currentTarget.value)}
          />

          <ul className="lista">
            {!cargando && clientes.length === 0 && (
              <li className="vacio">
                {busqueda
                  ? "Ningún cliente coincide con la búsqueda."
                  : "Sin clientes todavía."}
              </li>
            )}
            {clientes.map((c) => (
              <li
                key={c.id}
                className={c.id === seleccion ? "item activo" : "item"}
                onClick={() => setSeleccion(c.id)}
              >
                <span className="item-nombre">
                  {c.nombre}
                  {c.vehiculos > 0 && (
                    <span className="badge">
                      {c.vehiculos} vehículo{c.vehiculos === 1 ? "" : "s"}
                    </span>
                  )}
                </span>
                <span className="item-detalle">{c.telefono ?? "sin teléfono"}</span>
              </li>
            ))}
          </ul>
        </article>

        <article className="tarjeta">
          <h2>Ficha</h2>
          {!borrador && (
            <p className="vacio">Elegí un cliente de la lista para editar.</p>
          )}
          {borrador && seleccion !== null && (
            <>
              <div className="campo">
                <label htmlFor="cliente-nombre">Nombre</label>
                <input
                  id="cliente-nombre"
                  maxLength={120}
                  value={borrador.nombre}
                  onChange={(e) =>
                    setBorrador({ ...borrador, nombre: e.currentTarget.value })
                  }
                />
              </div>
              <div className="campo">
                <label htmlFor="cliente-tel">Teléfono</label>
                <input
                  id="cliente-tel"
                  maxLength={40}
                  value={borrador.telefono}
                  onChange={(e) =>
                    setBorrador({ ...borrador, telefono: e.currentTarget.value })
                  }
                />
              </div>
              <div className="campo">
                <label htmlFor="cliente-email">Email</label>
                <input
                  id="cliente-email"
                  maxLength={254}
                  value={borrador.email}
                  onChange={(e) =>
                    setBorrador({ ...borrador, email: e.currentTarget.value })
                  }
                />
              </div>
              <div className="campo">
                <label htmlFor="cliente-notas">Notas</label>
                <textarea
                  id="cliente-notas"
                  rows={4}
                  maxLength={1000}
                  value={borrador.notas}
                  onChange={(e) =>
                    setBorrador({ ...borrador, notas: e.currentTarget.value })
                  }
                />
              </div>

              <div className="acciones">
                <button className="btn btn-primario" onClick={() => void guardar()}>
                  Guardar ficha
                </button>
                <button
                  className="btn btn-peligro"
                  disabled={tieneVehiculos}
                  title={
                    tieneVehiculos
                      ? "Tiene vehículos registrados: no se puede eliminar"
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

              {tieneVehiculos && (
                <p className="nota">
                  Tiene {actual?.vehiculos} vehículo(s) registrado(s): por eso no se puede
                  eliminar.
                </p>
              )}
            </>
          )}
        </article>
      </div>
    </section>
  );
}
