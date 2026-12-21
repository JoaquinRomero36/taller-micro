import { useEffect, useState } from "react";
import {
  api,
  mensajeError,
  type Orden,
  type Presupuesto,
  type PresupuestoItem,
} from "../api";
import { centavosAInput, formatearCentavos, parsearImporte } from "../dinero";
import Toast from "../Toast";
import {
  ESTADOS_PRESUPUESTO,
  SIGUIENTES_PRESUPUESTO,
  TIPOS_ITEM,
  etiquetaAccionPresupuesto,
  etiquetaEstadoPresupuesto,
  etiquetaTipoItem,
} from "../estados";
import { useConfirmacion } from "../useConfirmacion";

type Ficha = { validezHasta: string; notas: string };

type ItemForm = { tipo: string; descripcion: string; cantidad: string; precio: string };

const ITEM_VACIO: ItemForm = { tipo: "repuesto", descripcion: "", cantidad: "1", precio: "" };

const fichaDe = (p: Presupuesto): Ficha => ({
  validezHasta: p.validez_hasta ?? "",
  notas: p.notas ?? "",
});

/** Las horas llevan decimales: acepta "1,5" y "1.5". */
function parsearCantidad(texto: string): number | null {
  const n = Number(texto.replace(",", ".").trim());
  return Number.isFinite(n) && n > 0 ? n : null;
}

const sumar = (items: PresupuestoItem[]) =>
  items.reduce((total, i) => total + i.subtotal_centavos, 0);

export default function Presupuestos({
  ordenInicial = null,
  presupuestoInicial = null,
}: {
  ordenInicial?: number | null;
  presupuestoInicial?: number | null;
}) {
  const [presupuestos, setPresupuestos] = useState<Presupuesto[]>([]);
  const [ordenes, setOrdenes] = useState<Orden[]>([]);
  // Arrancan en true para no mostrar "Todavía no hay órdenes abiertas" / "Sin
  // presupuestos todavía" mientras dura la primera consulta.
  const [cargandoPresupuestos, setCargandoPresupuestos] = useState(true);
  const [cargandoOrdenes, setCargandoOrdenes] = useState(true);
  const [seleccion, setSeleccion] = useState<number | null>(null);
  const [ficha, setFicha] = useState<Ficha | null>(null);
  const [items, setItems] = useState<PresupuestoItem[]>([]);
  const [filtro, setFiltro] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [mensaje, setMensaje] = useState<string | null>(null);
  const conf = useConfirmacion();
  const confItem = useConfirmacion();

  // alta
  const [nuevaOrden, setNuevaOrden] = useState(0);

  // ítem en edición (null = alta)
  const [itemForm, setItemForm] = useState<ItemForm>(ITEM_VACIO);
  const [editandoItem, setEditandoItem] = useState<number | null>(null);

  const limpiarAvisos = () => {
    setError(null);
    setMensaje(null);
  };

  // Órdenes que todavía se pueden presupuestar.
  useEffect(() => {
    let cancelado = false;
    api
      .ordenListar(null, null)
      .then((os) => {
        if (cancelado) return;
        const abiertas = os.filter(
          (o) => o.estado !== "entregado" && o.estado !== "cancelado",
        );
        setOrdenes(abiertas);
        setNuevaOrden((actual) => {
          if (ordenInicial && abiertas.some((o) => o.id === ordenInicial)) {
            return ordenInicial;
          }
          return actual === 0 && abiertas.length > 0 ? abiertas[0].id : actual;
        });
      })
      .catch((e) => {
        if (!cancelado) setError(mensajeError(e));
      })
      .finally(() => {
        if (!cancelado) setCargandoOrdenes(false);
      });
    return () => {
      cancelado = true;
    };
  }, []);

  // Listado con el filtro de estado.
  useEffect(() => {
    let cancelado = false;
    api
      .presupuestoListar(filtro || null)
      .then((ps) => {
        if (!cancelado) setPresupuestos(ps);
      })
      .catch((e) => {
        if (!cancelado) setError(mensajeError(e));
      })
      .finally(() => {
        if (!cancelado) setCargandoPresupuestos(false);
      });
    return () => {
      cancelado = true;
    };
  }, [filtro]);

  // Si se llegó desde una orden con "Abrir", seleccionar ese presupuesto.
  useEffect(() => {
    if (presupuestoInicial === null) return;
    if (presupuestos.some((p) => p.id === presupuestoInicial)) {
      setSeleccion(presupuestoInicial);
    }
  }, [presupuestoInicial, presupuestos]);

  useEffect(() => {
    conf.limpiar();
    confItem.limpiar();
    setEditandoItem(null);
    setItemForm(ITEM_VACIO);

    if (seleccion === null) {
      setFicha(null);
      setItems([]);
      return;
    }

    const p = presupuestos.find((x) => x.id === seleccion);
    setFicha(p ? fichaDe(p) : null);

    let cancelado = false;
    api
      .presupuestoItemListar(seleccion)
      .then((is) => {
        if (!cancelado) setItems(is);
      })
      .catch((e) => {
        if (!cancelado) setError(mensajeError(e));
      });
    return () => {
      cancelado = true;
    };
    // presupuestos se lee al momento del cambio a propósito
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [seleccion]);

  /** Reemplaza la fila de la lista sin recargar todo. */
  const reemplazar = (actualizado: Presupuesto) => {
    setPresupuestos((prev) => prev.map((x) => (x.id === actualizado.id ? actualizado : x)));
    setFicha(fichaDe(actualizado));
  };

  /** Tras tocar ítems, el total de la fila se recalcula acá mismo. */
  const actualizarItems = (nuevos: PresupuestoItem[]) => {
    setItems(nuevos);
    if (seleccion === null) return;
    const total = sumar(nuevos);
    setPresupuestos((prev) =>
      prev.map((p) =>
        p.id === seleccion
          ? { ...p, items: nuevos.length, total_centavos: total }
          : p,
      ),
    );
  };

  async function crear() {
    limpiarAvisos();
    if (nuevaOrden === 0) {
      setError("Primero abrí una orden de trabajo.");
      return;
    }
    try {
      const nuevo = await api.presupuestoCrear(nuevaOrden, null, null);
      setMensaje("Presupuesto creado en borrador.");
      setPresupuestos((prev) => [nuevo, ...prev]);
      setSeleccion(nuevo.id);
    } catch (e) {
      setError(mensajeError(e));
    }
  }

  async function guardarFicha() {
    if (seleccion === null || !ficha) return;
    limpiarAvisos();
    try {
      const actualizado = await api.presupuestoActualizar(
        seleccion,
        ficha.validezHasta || null,
        ficha.notas || null,
      );
      setMensaje("Presupuesto guardado.");
      reemplazar(actualizado);
    } catch (e) {
      setError(mensajeError(e));
    }
  }

  async function cambiarEstado(estado: string) {
    if (seleccion === null) return;
    limpiarAvisos();
    try {
      const actualizado = await api.presupuestoCambiarEstado(seleccion, estado);
      setMensaje(
        `Presupuesto de ${actualizado.numero}: ${etiquetaEstadoPresupuesto(actualizado.estado)}.`,
      );
      reemplazar(actualizado);
      if (filtro && filtro !== actualizado.estado) setSeleccion(null);
    } catch (e) {
      setError(mensajeError(e));
    }
  }

  async function eliminar() {
    if (seleccion === null) return;
    limpiarAvisos();
    try {
      await api.presupuestoEliminar(seleccion);
      setMensaje("Presupuesto eliminado.");
      setPresupuestos((prev) => prev.filter((x) => x.id !== seleccion));
      setSeleccion(null);
    } catch (e) {
      setError(mensajeError(e));
    }
  }

  async function guardarItem() {
    if (seleccion === null) return;
    limpiarAvisos();
    const cantidad = parsearCantidad(itemForm.cantidad);
    if (cantidad === null) {
      setError("La cantidad tiene que ser un número mayor a cero.");
      return;
    }
    const precio = parsearImporte(itemForm.precio);
    if (precio === null) {
      setError("El precio no es un número válido.");
      return;
    }
    if (!itemForm.descripcion.trim()) {
      setError("Escribí qué es el ítem.");
      return;
    }
    try {
      if (editandoItem === null) {
        const nuevo = await api.presupuestoItemAgregar(
          seleccion,
          itemForm.tipo,
          itemForm.descripcion,
          cantidad,
          precio,
        );
        actualizarItems([...items, nuevo]);
        setMensaje("Ítem agregado.");
      } else {
        const editado = await api.presupuestoItemActualizar(
          editandoItem,
          itemForm.tipo,
          itemForm.descripcion,
          cantidad,
          precio,
        );
        actualizarItems(items.map((i) => (i.id === editado.id ? editado : i)));
        setMensaje("Ítem actualizado.");
      }
      setItemForm(ITEM_VACIO);
      setEditandoItem(null);
    } catch (e) {
      setError(mensajeError(e));
    }
  }

  function editarItem(item: PresupuestoItem) {
    setEditandoItem(item.id);
    setItemForm({
      tipo: item.tipo,
      descripcion: item.descripcion,
      cantidad: String(item.cantidad).replace(".", ","),
      precio: centavosAInput(item.precio_unitario_centavos),
    });
  }

  async function eliminarItem(id: number) {
    limpiarAvisos();
    try {
      await api.presupuestoItemEliminar(id);
      actualizarItems(items.filter((i) => i.id !== id));
      if (editandoItem === id) {
        setEditandoItem(null);
        setItemForm(ITEM_VACIO);
      }
      setMensaje("Ítem eliminado.");
    } catch (e) {
      setError(mensajeError(e));
    }
  }

  const actual = presupuestos.find((p) => p.id === seleccion);
  const esBorrador = actual?.estado === "borrador";
  const repuestos = sumar(items.filter((i) => i.tipo === "repuesto"));
  const manoDeObra = sumar(items.filter((i) => i.tipo === "mano_obra"));
  const total = sumar(items);

  return (
    <section className="seccion">
      <header className="encabezado">
        <h1>Presupuestos</h1>
        <p>Qué repuestos y cuánta mano de obra lleva cada reparación.</p>
      </header>

      {error && (
        <div className="banner error" role="alert">
          {error}
        </div>
      )}
      <Toast mensaje={mensaje} alCerrar={() => setMensaje(null)} />

      {!cargandoOrdenes && ordenes.length === 0 && (
        <div className="banner aviso">
          Todavía no hay órdenes abiertas. Abrí una en <strong>Órdenes</strong> para poder
          presupuestarla.
        </div>
      )}

      <article className="tarjeta tarjeta-alta">
        <h2>Nuevo presupuesto</h2>
        <form
          className="fila-alta fila-alta-presupuesto"
          noValidate
          onSubmit={(e) => {
            e.preventDefault();
            void crear();
          }}
        >
          <select
            value={nuevaOrden}
            onChange={(e) => setNuevaOrden(Number(e.currentTarget.value))}
          >
            {ordenes.map((o) => (
              <option key={o.id} value={o.id}>
                {o.numero} · {o.patente} — {o.cliente}
              </option>
            ))}
          </select>
          <button className="btn" type="submit" disabled={ordenes.length === 0}>
            + Nuevo presupuesto
          </button>
        </form>
      </article>

      <div className="grid-presupuestos">
        <article className="tarjeta">
          <h2>Presupuestos</h2>

          <select
            className="filtro-presupuestos"
            value={filtro}
            onChange={(e) => setFiltro(e.currentTarget.value)}
          >
            <option value="">Todos los estados</option>
            {ESTADOS_PRESUPUESTO.map((e) => (
              <option key={e.id} value={e.id}>
                {e.etiqueta}
              </option>
            ))}
          </select>

          <ul className="lista">
            {!cargandoPresupuestos && presupuestos.length === 0 && (
              <li className="vacio">
                {filtro ? "Ningún presupuesto con ese estado." : "Sin presupuestos todavía."}
              </li>
            )}
            {presupuestos.map((p) => (
              <li
                key={p.id}
                className={p.id === seleccion ? "item activo" : "item"}
                onClick={() => setSeleccion(p.id)}
              >
                <span className="item-nombre">
                  <span className="numero-orden">{p.numero}</span>
                  <span className={`estado estado-${p.estado}`}>
                    {etiquetaEstadoPresupuesto(p.estado)}
                  </span>
                </span>
                <span className="item-detalle">
                  {p.patente} · {p.cliente} · {formatearCentavos(p.total_centavos)}
                </span>
              </li>
            ))}
          </ul>
        </article>

        <article className="tarjeta">
          <h2>Ficha del presupuesto</h2>
          {!ficha || !actual ? (
            <p className="vacio">Elegí un presupuesto de la lista para verlo.</p>
          ) : (
            <>
              <div className="orden-cabecera">
                <strong>Presupuesto</strong>
                <span className={`estado estado-${actual.estado}`}>
                  {etiquetaEstadoPresupuesto(actual.estado)}
                </span>
              </div>
              <p className="orden-datos">
                De la orden <strong>{actual.numero}</strong> · {actual.patente} ·{" "}
                {actual.vehiculo}
                <br />
                {actual.cliente}
                <br />
                Creado {actual.creado_en}
                {actual.validez_hasta && <> · Válido hasta {actual.validez_hasta}</>}
              </p>

              <div className="tabla-items-scroll">
                <table className="tabla-items">
                  <thead>
                    <tr>
                      <th>Tipo</th>
                      <th>Descripción</th>
                      <th className="num">Cant.</th>
                      <th className="num">Unitario</th>
                      <th className="num">Subtotal</th>
                      <th />
                    </tr>
                  </thead>
                  <tbody>
                    {items.length === 0 && (
                      <tr>
                        <td colSpan={6} className="vacio">
                          Sin ítems todavía.
                        </td>
                      </tr>
                    )}
                    {items.map((item) => (
                      <tr key={item.id} className={item.id === editandoItem ? "activo" : ""}>
                        <td>{etiquetaTipoItem(item.tipo)}</td>
                        <td>{item.descripcion}</td>
                        <td className="num">{item.cantidad.toLocaleString("es-AR")}</td>
                        <td className="num">
                          {formatearCentavos(item.precio_unitario_centavos)}
                        </td>
                        <td className="num">{formatearCentavos(item.subtotal_centavos)}</td>
                        <td className="acciones-fila">
                          <button
                            className="btn btn-mini"
                            disabled={!esBorrador}
                            title={
                              esBorrador
                                ? undefined
                                : "Solo se editan los ítems de un presupuesto en borrador"
                            }
                            onClick={() => editarItem(item)}
                          >
                            Editar
                          </button>
                          <button
                            className="btn btn-mini btn-peligro"
                            disabled={!esBorrador}
                            onClick={() => {
                              if (confItem.armado === item.id) {
                                confItem.limpiar();
                                void eliminarItem(item.id);
                              } else {
                                confItem.armar(item.id);
                              }
                            }}
                          >
                            {confItem.armado === item.id ? "¿Seguro?" : "Borrar"}
                          </button>
                        </td>
                      </tr>
                    ))}
                  </tbody>
                  <tfoot>
                    <tr>
                      <td colSpan={4}>Repuestos</td>
                      <td className="num">{formatearCentavos(repuestos)}</td>
                      <td />
                    </tr>
                    <tr>
                      <td colSpan={4}>Mano de obra</td>
                      <td className="num">{formatearCentavos(manoDeObra)}</td>
                      <td />
                    </tr>
                    <tr className="total">
                      <td colSpan={4}>Total</td>
                      <td className="num">{formatearCentavos(total)}</td>
                      <td />
                    </tr>
                  </tfoot>
                </table>
              </div>

              {esBorrador && (
                <form
                  className="fila-item"
                  noValidate
                  onSubmit={(e) => {
                    e.preventDefault();
                    void guardarItem();
                  }}
                >
                  <select
                    aria-label="Tipo de ítem"
                    value={itemForm.tipo}
                    onChange={(e) => setItemForm({ ...itemForm, tipo: e.currentTarget.value })}
                  >
                    {TIPOS_ITEM.map((t) => (
                      <option key={t.id} value={t.id}>
                        {t.etiqueta}
                      </option>
                    ))}
                  </select>
                  <input
                    placeholder="Descripción"
                    maxLength={200}
                    value={itemForm.descripcion}
                    onChange={(e) =>
                      setItemForm({ ...itemForm, descripcion: e.currentTarget.value })
                    }
                  />
                  <input
                    className="chico"
                    placeholder="Cant."
                    value={itemForm.cantidad}
                    onChange={(e) =>
                      setItemForm({ ...itemForm, cantidad: e.currentTarget.value })
                    }
                  />
                  <input
                    className="precio"
                    placeholder="Precio unitario"
                    value={itemForm.precio}
                    onChange={(e) => setItemForm({ ...itemForm, precio: e.currentTarget.value })}
                  />
                  <button className="btn" type="submit">
                    {editandoItem === null ? "+ Agregar" : "Guardar ítem"}
                  </button>
                  {editandoItem !== null && (
                    <button
                      className="btn btn-secundario"
                      type="button"
                      onClick={() => {
                        setEditandoItem(null);
                        setItemForm(ITEM_VACIO);
                      }}
                    >
                      Cancelar
                    </button>
                  )}
                </form>
              )}

              <div className="campo-fila">
                <div className="campo">
                  <label htmlFor="presu-validez">Válido hasta</label>
                  <input
                    id="presu-validez"
                    type="date"
                    disabled={!esBorrador}
                    value={ficha.validezHasta}
                    onChange={(e) =>
                      setFicha({ ...ficha, validezHasta: e.currentTarget.value })
                    }
                  />
                </div>
                <div className="campo">
                  <label htmlFor="presu-notas">Notas</label>
                  <input
                    id="presu-notas"
                    disabled={!esBorrador}
                    maxLength={2000}
                    value={ficha.notas}
                    onChange={(e) => setFicha({ ...ficha, notas: e.currentTarget.value })}
                  />
                </div>
              </div>

              <div className="acciones">
                <button
                  className="btn btn-primario"
                  disabled={!esBorrador}
                  onClick={() => void guardarFicha()}
                >
                  Guardar
                </button>
                <button
                  className="btn btn-peligro"
                  disabled={!esBorrador}
                  title={
                    esBorrador ? undefined : "Solo se elimina un presupuesto en borrador"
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

              <h2 className="subtitulo-acciones">Estado del presupuesto</h2>
              {actual.estado === "borrador" && (
                <p className="nota nota-antes-acciones">
                  Al enviarlo al cliente, la orden pasa sola a “Presupuestado”.
                </p>
              )}
              <div className="acciones">
                {SIGUIENTES_PRESUPUESTO[actual.estado]?.length === 0 && (
                  <p className="nota">
                    Está aprobado: es el presupuesto que se cobra, no se toca más.
                  </p>
                )}
                {(SIGUIENTES_PRESUPUESTO[actual.estado] ?? []).map((destino) => (
                  <button
                    key={destino}
                    className={
                      destino === "rechazado" || destino === "vencido"
                        ? "btn btn-peligro"
                        : "btn btn-secundario"
                    }
                    onClick={() => void cambiarEstado(destino)}
                  >
                    {etiquetaAccionPresupuesto(destino)}
                  </button>
                ))}
              </div>
            </>
          )}
        </article>
      </div>
    </section>
  );
}
