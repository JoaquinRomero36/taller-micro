import { useEffect, useState } from "react";
import { api, mensajeError, type DbInfo } from "./api";
import Clientes from "./sections/Clientes";
import Historial from "./sections/Historial";
import Ordenes from "./sections/Ordenes";
import Presupuestos from "./sections/Presupuestos";
import Vehiculos from "./sections/Vehiculos";
import "./App.css";

const SECCIONES = [
  { id: "inicio", etiqueta: "Inicio" },
  { id: "ordenes", etiqueta: "Órdenes" },
  { id: "presupuestos", etiqueta: "Presupuestos" },
  { id: "historial", etiqueta: "Historial" },
  { id: "vehiculos", etiqueta: "Vehículos" },
  { id: "clientes", etiqueta: "Clientes" },
] as const;

type SeccionId = (typeof SECCIONES)[number]["id"];

function Inicio() {
  const [db, setDb] = useState<DbInfo | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [cargando, setCargando] = useState(true);

  useEffect(() => {
    let vigente = true;
    api
      .dbInfo()
      .then((info) => {
        if (vigente) setDb(info);
      })
      .catch((e) => {
        if (vigente) setError(mensajeError(e));
      })
      .finally(() => {
        if (vigente) setCargando(false);
      });
    return () => {
      vigente = false;
    };
  }, []);

  return (
    <section>
      <header className="encabezado">
        <h1>Inicio</h1>
        <p>Vehículos, órdenes de trabajo, presupuestos e historial. Todo local, sin internet.</p>
      </header>

      {error && (
        <div className="banner error" role="alert">
          No se pudo leer la base de datos: {error}
        </div>
      )}

      <div className="tarjetas">
        <article className="tarjeta">
          <span className="tarjeta-etiqueta">Base de datos</span>
          <strong className="tarjeta-valor">
            {cargando ? "…" : db ? `${db.tablas} tablas` : "—"}
          </strong>
          <span className="tarjeta-pie">Migración aplicada: {db ? db.migracion : "—"}</span>
        </article>

        <article className="tarjeta tarjeta-ancha">
          <span className="tarjeta-etiqueta">Archivo de datos</span>
          <strong className="tarjeta-valor tarjeta-ruta">{db ? db.db_path : "…"}</strong>
          <span className="tarjeta-pie">
            Respaldar = copiar este archivo con la aplicación cerrada.
          </span>
        </article>
      </div>

      <h2>Avance</h2>
      <ul className="lista-pendiente">
        <li className="hecho">Clientes y vehículos</li>
        <li className="hecho">Órdenes de trabajo</li>
        <li className="hecho">Presupuestos</li>
        <li className="hecho">Historial de reparaciones</li>
      </ul>
    </section>
  );
}

export default function App() {
  const [seccion, setSeccion] = useState<SeccionId>("inicio");

  return (
    <div className="app">
      <aside className="barra">
        <div className="marca">
          <span className="marca-icono">T</span>
          <div>
            <strong>Taller</strong>
            <small>Gestión de órdenes</small>
          </div>
        </div>

        <nav className="nav">
          {SECCIONES.map((s) => (
            <button
              key={s.id}
              type="button"
              className={s.id === seccion ? "nav-item activo" : "nav-item"}
              onClick={() => setSeccion(s.id)}
            >
              {s.etiqueta}
            </button>
          ))}
        </nav>
      </aside>

      <main className="contenido">
        {seccion === "inicio" && <Inicio />}
        {seccion === "ordenes" && <Ordenes />}
        {seccion === "presupuestos" && <Presupuestos />}
        {seccion === "historial" && <Historial />}
        {seccion === "vehiculos" && <Vehiculos />}
        {seccion === "clientes" && <Clientes />}
      </main>
    </div>
  );
}
