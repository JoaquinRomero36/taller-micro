# AGENTS.md

## Estado del repo

**Fases 1 a 6 completas.** Andamiaje Tauri, esquema inicial, clientes, vehículos,
órdenes de trabajo con su ciclo de estados, presupuestos con ítems en centavos, y
reparaciones con historial por vehículo. 68 tests de Rust pasando. Falta el instalador
y el README del taller (fase 7).

Lo técnico está verificado contra `../turnero-micro` (app hermana, terminada).
Cuando el código crezca, mantené este archivo al día con lo que realmente hay.

## Qué es

App de **escritorio** para Windows, 100 % local, para talleres mecánicos y servicios
técnicos chicos. Sin servidor, sin internet, sin cuentas ni login: un solo negocio por
instalación, datos en un archivo SQLite en la PC del taller.

**Ojo con "clientes":** la frase "clientes: talleres mecánicos y servicios técnicos"
describe **el público de la app** (quién la usa), no una entidad. La entidad `clientes`
son los dueños de los vehículos que el taller atiende. No construyas multi-tenant ni
gestión de talleres.

UI, mensajes de error y doc para el cliente en **español rioplatense** ("agregá", "podés",
"patente"), sin jerga técnica.

Stack: **Tauri v2 · Rust (sqlx + SQLite) · React + TypeScript + Vite**, idéntico a
`../turnero-micro`.

## Alcance

1. **Vehículos** — registro con patente, marca, modelo, año, km y dueño.
2. **Órdenes de trabajo (OT)** — el documento central: qué entró, por qué, en qué estado.
3. **Presupuestos** — ítems de repuestos y mano de obra, con estados de aprobación.
4. **Estado de cada reparación** — ciclo de vida explícito de la OT.
5. **Historial de reparaciones** — consulta por vehículo, no una tabla aparte.

## Modelo de datos

```
clientes     id, nombre, telefono, email, notas, activo, creado_en
vehiculos    id, cliente_id, patente UNIQUE, marca, modelo, anio, color,
             km_actual, notas, activo, creado_en
ordenes      id, numero UNIQUE, vehiculo_id, cliente_id, estado,
             fecha_ingreso, fecha_estimada, fecha_entrega,
             km_ingreso, falla_reportada, diagnostico, notas,
             creado_en, actualizado_en
presupuestos id, orden_id, estado, validez_hasta, notas,
             creado_en, actualizado_en
presupuesto_items id, presupuesto_id, tipo ('repuesto'|'mano_obra'),
             descripcion, cantidad, precio_unitario_centavos
reparaciones id, orden_id, descripcion, fecha, km, importe_centavos, creado_en
```

Decisiones que no son obvias:

- **`ordenes.cliente_id` es un snapshot** del dueño al abrir la OT. Un vehículo puede
  cambiar de dueño; el historial de una OT vieja debe seguir mostrando a quién se le
  facturó, no al dueño actual.
- **El historial no es una tabla.** Es una consulta: OTs en estado `entregado` de un
  vehículo, con sus `reparaciones`. No dupliques datos en una tabla `historial`.
- **`reparaciones` son líneas de trabajo ejecutado**, no un espejo de los ítems del
  presupuesto. Lo presupuestado y lo realmente hecho difieren seguido; están bien como
  tablas separadas.
- **El trabajo se registra mientras la orden está abierta.** `reparaciones` solo se crea,
  edita o borra si la OT no está `entregado` ni `cancelado` (`exigir_orden_abierta`):
  una vez cerrada, es historial final. `fecha` vacía = hoy (localtime), `km` es opcional,
  `importe_centavos` es `INTEGER` como todo el dinero.
- **El total del presupuesto se calcula** con `SUM(cantidad * precio_unitario_centavos)`,
  no se guarda. Un total denormalizado se desincroniza en la primera edición de un ítem.
- **`vehiculos.patente` va normalizada** (mayúsculas, sin espacios ni guiones) y es
  UNIQUE. Es el identificador real con el que el taller busca; el `id` no le dice nada.
  Debe tener entre 5 y 8 caracteres alfanuméricos (formatos viejos y nuevos).
- **`numero` de OT es un correlativo legible** con formato `OT-2026-0001`, calculado en
  backend por año. No uses el `id` autoincremental en la UI.
- **Un cliente con órdenes en el historial no se puede eliminar** (`eliminar_cliente`
  chequea vehículos y también `ordenes.cliente_id`, aunque el vehículo ya se haya
  transferido). Se conserva para no perder el historial.
- **Kilometraje**: no negativo y con tope de cordura de `MAX_KM` (10.000.000 km), para
  que un dedazo no rompa totales. Aplica a vehículo, OT y reparación.
- **`err()` traduce los errores de la base**: UNIQUE, FOREIGN KEY, CHECK y NOT NULL
  salen en castellano; nunca muestres el mensaje crudo de SQLite en la UI.

## Estados (TEXT + CHECK en el esquema)

- `ordenes.estado`: `ingresado` → `presupuestado` → `en_reparacion` → `terminado` →
  `entregado`, más `esperando_repuesto` y `cancelado` como laterales.
- `presupuestos.estado`: `borrador`, `enviado`, `aprobado`, `rechazado`, `vencido`.
  `borrador → enviado → aprobado|rechazado|vencido`; `rechazado` y `vencido` vuelven a
  `borrador` para corregir; `aprobado` es terminal (es lo que se cobra).
- **Los ítems y la ficha del presupuesto solo se editan en `borrador`.** Enviado o
  aprobado es un documento que ya salió del taller: se corrige reabriéndolo a borrador,
  no editándolo en silencio. El backend lo rechaza (`exigir_borrador`).
- No se puede enviar un presupuesto sin ítems, ni presupuestar una OT `entregado` o
  `cancelado`. **"Presupuestado" está atado al presupuesto real**: no se puede marcar una
  OT como `presupuestado` sin al menos un presupuesto; enviar un presupuesto
  (`borrador → enviado`) pasa sola la OT de `ingresado` a `presupuestado` (si ya avanzó
  más, no la pisa); y borrar el último presupuesto de una OT `presupuestado` la devuelve
  a `ingresado`. Aprobar un presupuesto **no** mueve el estado de la OT: eso lo decide el
  taller a mano en Órdenes.
- **La ficha de la OT muestra sus presupuestos** y ofrece "+ Presupuestar" / "Abrir":
  salta a la sección Presupuestos con la orden (y el presupuesto) ya seleccionados
  (`App` pasa `ordenInicial` / `presupuestoInicial` a `Presupuestos`). Un presupuesto no
  se crea "suelto": siempre pertenece a una orden.
- Una OT `entregado` o `cancelado` es **terminal e inmutable**: si hay que corregir algo,
  se reabre explícitamente (nuevo estado), nunca se edita en silencio un registro histórico.
  El backend rechaza (`actualizar_orden`) cualquier edición de la ficha, y `reparaciones`
  queda congelado (`exigir_orden_abierta`); la UI deshabilita los campos y el botón
  Guardar. `km_ingreso` solo se corrige en `ingresado` (en el resto es histórico).
- Al pasar a `entregado`, actualizar `vehiculos.km_actual` con `ordenes.km_ingreso`.
- Transiciones validadas en backend (una tabla de transiciones permitidas, no `if`s
  sueltos), no solo escondiendo botones en la UI.

## Dinero

Este es el punto donde **no** se hereda la convención de `turnero-micro` (que era
deliberadamente "sin moneda ni precios"). Acá hay presupuestos, así que:

- Importes en **`INTEGER` de centavos**, nunca `REAL` ni `TEXT`. Los floats acumulan error
  al sumar ítems.
- Moneda única ARS, sin selector. Formatear **solo en el frontend** con
  `Intl.NumberFormat("es-AR", { style: "currency", currency: "ARS" })`.
- Parsear el input del usuario (acepta `1.500,50` y `1500.5`) en un helper único en
  `src/api.ts` o `src/dinero.ts`; no repitas el parseo por sección.

## Comandos

```bash
npm install              # una vez
npm run tauri dev        # dev: Vite (1420) + compila Rust + abre ventana
npm run build            # tsc + vite build — único chequeo del frontend
npm run tauri build      # instaladores en src-tauri/target/release/bundle/
```

Desde `src-tauri/`: `cargo fmt --check`, `cargo clippy --all-targets`, `cargo test`.

Orden de verificación: `cargo fmt --check → cargo clippy → cargo test → npm run build`.

## Estructura

```
src-tauri/src/lib.rs        setup: app_data_dir, pool como Tauri state (DbState),
                            TODOS los commands en generate_handler![]
src-tauri/src/db.rs         init_db() + init_memory_db() (cfg(test))
src-tauri/src/models.rs     structs serde + FromRow, espejo del esquema SQL
src-tauri/src/commands.rs   lógica + validaciones + wrappers #[tauri::command]
src-tauri/migrations/000N_*.sql
src/api.ts                  tipos + TODOS los wrappers de `invoke`, un solo lugar
src/estados.ts              etiquetas y transiciones de la orden y del presupuesto,
                            espejo de TRANSICIONES[_PRESUPUESTO] en commands.rs
                            (el backend es la autoridad)
src/App.tsx                 nav por useState, sin router (arranca en Órdenes)
src/Toast.tsx               aviso animado de acción cumplida (abajo a la derecha)
src/sections/               Vehiculos, Ordenes, Presupuestos, Historial, Clientes
```

**Cada command nuevo se toca en tres lugares**: `commands.rs`, `generate_handler![]` en
`lib.rs`, y `api.ts`. Olvidar el segundo da "command not found" en runtime, no en
compilación.

## Convenciones

- Commands: `entidad_accion` (`vehiculo_crear`, `orden_cambiar_estado`).
- **Argumentos de `invoke` en camelCase** (`vehiculoId`, `precioUnitarioCentavos`);
  **structs serializados en snake_case** (`fecha_ingreso`, `km_ingreso`). Mezclar estos
  dos es el error más fácil de cometer.
- Fechas `YYYY-MM-DD`, horas `HH:MM`, todo `TEXT`. Nada de tipos de fecha de SQLite.
- Migraciones embebidas (`sqlx::migrate!`). **Nunca** editar una migración ya aplicada:
  agregar `000N_*.sql` nuevo, o rompés el checksum de `_sqlx_migrations` en instalaciones
  existentes.
- Queries con `sqlx::query(...)` en runtime, **no** las macros `query!`: no hay
  `DATABASE_URL`, ni `.sqlx/`, ni `cargo sqlx prepare`. No introduzcas macros.
- Lógica testeable en funciones que reciben `&SqlitePool`, con los wrappers
  `#[tauri::command]` arriba; los tests corren sin levantar Tauri.
- Validaciones en backend devolviendo `Result<_, String>` con el mensaje ya en español
  apto para mostrar.
- UI: errores en banners y **confirmación en dos clicks** ("Eliminar" → "¿Seguro?"),
  nunca `window.confirm` ni `alert`. Las acciones cumplidas avisan con el `Toast`
  (`src/Toast.tsx`): entra animado abajo a la derecha y se va solo; no uses banners
  verdes arriba que empujen el contenido.
- Borrar una entidad con registros asociados (un vehículo con OTs): el backend la rechaza
  y sugiere desactivar.

## Ubicación de datos

`app_data_dir()`, nunca junto al `.exe` (`Program Files` no es escribible). En Tauri v2
la ruta sale del `identifier` de `tauri.conf.json`. Elegilo **antes del primer release**:
cambiarlo después mueve la carpeta de datos y las instalaciones existentes "pierden" la
base. Backup = copiar ese archivo con la app cerrada.

## Quirks (comprobados en la app hermana)

- SQLite `:memory:` + pool: **cada conexión abre una DB vacía nueva**. `init_memory_db()`
  usa `max_connections(1)` a propósito; no "optimices" ese límite.
- `create-tauri-app` con `-f` borra archivos sueltos del directorio: ya se comió un
  `AGENTS.md`. Si scaffoldeás, revisá que este archivo siga existiendo.
- `npm run tauri dev` necesita `%USERPROFILE%\.cargo\bin` en el PATH.
- Build inicial de Rust ~4 min; incrementales ~25-60 s. No es un cuelgue.
- Vite en 1420 con `strictPort: true`: si el puerto está tomado, `tauri dev` muere.
- **No hay ESLint, Prettier ni test runner de TS.** `tsc` (dentro de `npm run build`) es
  toda la verificación del frontend. No agregues tooling nuevo sin que se pida.
- **Si una pantalla nueva aparece en blanco y las viejas andan**: mirá la consola de
  Vite. Es el caché de dependencias con dos copias de React (`504 Outdated Optimize
  Dep`); el componente nuevo usa otra copia, los hooks tiran error y React borra su
  subárbol en silencio. Se arregla parando el dev server, borrando `node_modules/.vite`
  y arrancando de nuevo. `src/main.tsx` tiene un límite de errores que muestra el
  mensaje en pantalla en vez de dejar la ventana vacía.
- Automatizando la ventana con PowerShell/UIA: los `.ps1` con acentos necesitan **BOM
  UTF-8**; `input[type=number]` es `ControlType.Spinner` (no `Edit`); las filas fuera de
  pantalla necesitan `ScrollItemPattern.ScrollIntoView()` antes del click.

## Orden de trabajo sugerido

1. ✅ Scaffold + DB + migraciones
2. ✅ Esquema inicial y tests
3. ✅ Clientes y vehículos
4. ✅ Órdenes de trabajo
5. ✅ Presupuestos
6. ✅ Historial y transiciones de estado
7. ⏳ Instalador + README para el taller

## Referencia

Para el patrón concreto (pool, state, wrappers, tests en el mismo archivo) mirá
`../turnero-micro/src-tauri/src/{lib,db,commands}.rs` y `../turnero-micro/src/api.ts`.
