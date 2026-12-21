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

const indiceSeccion = (id: SeccionId) => SECCIONES.findIndex((s) => s.id === id);

export default function App() {
  const [seccion, setSeccion] = useState<SeccionId>("ordenes");
  const [direccion, setDireccion] = useState<"derecha" | "izquierda">("derecha");
  // Cuando se salta desde una orden: qué orden preseleccionar y, si aplica,
  // qué presupuesto abrir en la sección Presupuestos.
  const [destinoPresupuesto, setDestinoPresupuesto] = useState<{
    ordenId: number;
    presupuestoId: number | null;
  } | null>(null);

  const irA = (id: SeccionId) => {
    if (id === seccion) return;
    setDireccion(indiceSeccion(id) > indiceSeccion(seccion) ? "derecha" : "izquierda");
    setSeccion(id);
  };

  const irAPresupuestos = (ordenId: number, presupuestoId: number | null) => {
    setDestinoPresupuesto({ ordenId, presupuestoId });
    irA("presupuestos");
  };

  return (
    <div className="app">
      <header className="barra-superior">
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
              onClick={() => {
                setDestinoPresupuesto(null);
                irA(s.id);
              }}
            >
              {s.etiqueta}
            </button>
          ))}
        </nav>
      </header>

      <main className="contenido">
        <div className={`vista-animada vista-${direccion}`} key={seccion}>
          {seccion === "ordenes" && <Ordenes onPresupuestar={irAPresupuestos} />}
          {seccion === "presupuestos" && (
            <Presupuestos
              ordenInicial={destinoPresupuesto?.ordenId ?? null}
              presupuestoInicial={destinoPresupuesto?.presupuestoId ?? null}
            />
          )}
          {seccion === "historial" && <Historial />}
          {seccion === "vehiculos" && <Vehiculos />}
          {seccion === "clientes" && <Clientes />}
        </div>
      </main>
    </div>
  );
}
