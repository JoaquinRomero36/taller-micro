-- Esquema inicial de Taller.
-- Convenciones: fechas 'YYYY-MM-DD', horas 'HH:MM', importes en centavos (INTEGER),
-- estados como TEXT con CHECK. Nunca editar esta migración una vez aplicada:
-- agregar 000N_*.sql nuevo.

CREATE TABLE clientes (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    nombre    TEXT    NOT NULL,
    telefono  TEXT,
    email     TEXT,
    notas     TEXT,
    activo    INTEGER NOT NULL DEFAULT 1,
    creado_en TEXT    NOT NULL DEFAULT (datetime('now'))
);

-- patente normalizada en el backend: mayúsculas, sin espacios ni guiones.
CREATE TABLE vehiculos (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    cliente_id INTEGER NOT NULL REFERENCES clientes (id),
    patente    TEXT    NOT NULL UNIQUE,
    marca      TEXT    NOT NULL,
    modelo     TEXT    NOT NULL,
    anio       INTEGER,
    color      TEXT,
    km_actual  INTEGER NOT NULL DEFAULT 0,
    notas      TEXT,
    activo     INTEGER NOT NULL DEFAULT 1,
    creado_en  TEXT    NOT NULL DEFAULT (datetime('now'))
);

-- cliente_id es un snapshot del dueño al abrir la orden: un vehículo puede
-- cambiar de dueño y la orden vieja debe seguir mostrando a quién se facturó.
CREATE TABLE ordenes (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    numero          TEXT    NOT NULL UNIQUE,
    vehiculo_id     INTEGER NOT NULL REFERENCES vehiculos (id),
    cliente_id      INTEGER NOT NULL REFERENCES clientes (id),
    estado          TEXT    NOT NULL DEFAULT 'ingresado'
                        CHECK (estado IN (
                            'ingresado',
                            'presupuestado',
                            'esperando_repuesto',
                            'en_reparacion',
                            'terminado',
                            'entregado',
                            'cancelado'
                        )),
    fecha_ingreso   TEXT    NOT NULL DEFAULT (date('now', 'localtime')),
    fecha_estimada  TEXT,
    fecha_entrega   TEXT,
    km_ingreso      INTEGER NOT NULL,
    falla_reportada TEXT,
    diagnostico     TEXT,
    notas           TEXT,
    creado_en       TEXT    NOT NULL DEFAULT (datetime('now')),
    actualizado_en  TEXT    NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE presupuestos (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    orden_id       INTEGER NOT NULL REFERENCES ordenes (id) ON DELETE CASCADE,
    estado         TEXT    NOT NULL DEFAULT 'borrador'
                       CHECK (estado IN (
                           'borrador',
                           'enviado',
                           'aprobado',
                           'rechazado',
                           'vencido'
                       )),
    validez_hasta  TEXT,
    notas          TEXT,
    creado_en      TEXT    NOT NULL DEFAULT (datetime('now')),
    actualizado_en TEXT    NOT NULL DEFAULT (datetime('now'))
);

-- El total NO se guarda: sale de SUM(cantidad * precio_unitario_centavos)
-- redondeado, así una edición de ítem nunca lo deja desincronizado.
CREATE TABLE presupuesto_items (
    id                       INTEGER PRIMARY KEY AUTOINCREMENT,
    presupuesto_id           INTEGER NOT NULL REFERENCES presupuestos (id) ON DELETE CASCADE,
    tipo                     TEXT    NOT NULL CHECK (tipo IN ('repuesto', 'mano_obra')),
    descripcion              TEXT    NOT NULL,
    cantidad                 REAL    NOT NULL DEFAULT 1,
    precio_unitario_centavos INTEGER NOT NULL DEFAULT 0
);

-- Trabajo realmente ejecutado. No es un espejo de presupuesto_items:
-- lo presupuestado y lo hecho difieren seguido.
CREATE TABLE reparaciones (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    orden_id         INTEGER NOT NULL REFERENCES ordenes (id) ON DELETE CASCADE,
    descripcion      TEXT    NOT NULL,
    fecha            TEXT    NOT NULL DEFAULT (date('now', 'localtime')),
    km               INTEGER,
    importe_centavos INTEGER NOT NULL DEFAULT 0,
    creado_en        TEXT    NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX idx_vehiculos_cliente ON vehiculos (cliente_id);
CREATE INDEX idx_ordenes_vehiculo ON ordenes (vehiculo_id);
CREATE INDEX idx_ordenes_cliente ON ordenes (cliente_id);
CREATE INDEX idx_ordenes_estado ON ordenes (estado);
CREATE INDEX idx_presupuestos_orden ON presupuestos (orden_id);
CREATE INDEX idx_presupuesto_items_presupuesto ON presupuesto_items (presupuesto_id);
CREATE INDEX idx_reparaciones_orden ON reparaciones (orden_id);
