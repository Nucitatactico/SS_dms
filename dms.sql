-- ============================================================
-- Catálogo de roles institucionales
-- ============================================================
-- Roles al mismo nivel jerárquico: ninguno es "superior" a otro.
-- La diferencia está en qué permisos otorga cada uno en la aplicación,
-- no en una jerarquía en la base de datos.
CREATE TABLE roles (
    id      SMALLSERIAL PRIMARY KEY,
    code    TEXT NOT NULL UNIQUE,   -- 'lider', 'administrador', 'profesor', 'voluntario', 'integrante'
    name    TEXT NOT NULL
);

-- ============================================================
-- Personas: ficha de práctica de campo
-- ============================================================
CREATE TABLE persons (
    id                       UUID PRIMARY KEY DEFAULT gen_random_uuid(),

    -- Identidad
    full_name                TEXT NOT NULL,
    fecha_nacimiento         DATE,
    curp                     TEXT UNIQUE
                             CHECK (curp IS NULL OR curp ~ '^[A-Z]{4}[0-9]{6}[A-Z0-9]{6}[0-9]{2}$'),

    -- Datos académicos
    carrera                  TEXT,
    numero_cuenta            TEXT UNIQUE
                             CHECK (numero_cuenta IS NULL OR numero_cuenta ~ '^[0-9]{9}$'),

    -- Vigencia en el servicio (opcional para voluntarios)
    fecha_ingreso            DATE,
    fecha_fin                DATE,

    -- Domicilio
    calle                    TEXT,
    colonia                  TEXT,
    codigo_postal            TEXT
                             CHECK (codigo_postal IS NULL OR codigo_postal ~ '^[0-9]{5}$'),

    -- Contacto
    telefono                 TEXT,

    -- Beneficiario de seguro (prácticas de campo)
    beneficiario_seguro      TEXT,
    parentesco_beneficiario  TEXT,

    created_at               TIMESTAMPTZ NOT NULL DEFAULT now(),

    -- Consistencia de fechas
    CHECK (fecha_fin IS NULL OR fecha_ingreso IS NULL OR fecha_fin >= fecha_ingreso)
);

-- ============================================================
-- Relación N:M persona ↔ rol institucional
-- ============================================================
-- Una persona puede acumular roles (ej. profesora y administradora).
CREATE TABLE person_roles (
    person_id  UUID NOT NULL REFERENCES persons(id) ON DELETE CASCADE,
    role_id    SMALLINT NOT NULL REFERENCES roles(id),
    PRIMARY KEY (person_id, role_id)
);

-- ============================================================
-- Proyectos
-- ============================================================
CREATE TABLE projects (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name        TEXT NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- ============================================================
-- Relación N:M líder ↔ proyecto
-- ============================================================
-- Un proyecto puede tener varios líderes; un líder puede liderar varios proyectos.
-- Esta tabla complementa el rol 'lider' de person_roles: el rol dice "puede liderar",
-- esta tabla dice "lidera el proyecto X".
CREATE TABLE project_leaders (
    project_id  UUID NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    person_id   UUID NOT NULL REFERENCES persons(id) ON DELETE CASCADE,
    PRIMARY KEY (project_id, person_id)
);

-- ============================================================
-- Documentos PDF (metadatos; el binario vive en disco)
-- ============================================================
CREATE TABLE documents (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    person_id   UUID NOT NULL REFERENCES persons(id) ON DELETE CASCADE,
    doc_type    TEXT,                -- NULL = pendiente de clasificación
    file_hash   TEXT NOT NULL,       -- SHA-256 del contenido
    file_path   TEXT NOT NULL,       -- ruta en /var/lib/dms/storage/...
    uploaded_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_documents_person ON documents(person_id);
CREATE INDEX idx_documents_hash   ON documents(file_hash);
