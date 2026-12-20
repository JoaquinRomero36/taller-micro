import { useState } from "react";
import Clientes from "./sections/Clientes";
import Historial from "./sections/Historial";
import Ordenes from "./sections/Ordenes";
import Presupuestos from "./sections/Presupuestos";
import Vehiculos from "./sections/Vehiculos";
import "./App.css";

const SECCIONES = [
  { id: "ordenes", etiqueta: "Órdenes" },
  { id: "presupuestos", etiqueta: "Presupuestos" },
  { id: "historial", etiqueta: "Historial" },
  { id: "vehiculos", etiqueta: "Vehículos" },
  { id: "clientes", etiqueta: "Clientes" },
] as const;

type SeccionId = (typeof SECCIONES)[number]["id"];

export default function App() {
  const [seccion, setSeccion] = useState<SeccionId>("ordenes");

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
        {seccion === "ordenes" && <Ordenes />}
        {seccion === "presupuestos" && <Presupuestos />}
        {seccion === "historial" && <Historial />}
        {seccion === "vehiculos" && <Vehiculos />}
        {seccion === "clientes" && <Clientes />}
      </main>
    </div>
  );
}
