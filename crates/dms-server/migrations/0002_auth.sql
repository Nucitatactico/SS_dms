-- Credenciales aparte para no modificar persons.
CREATE TABLE person_credentials (
    person_id     UUID PRIMARY KEY REFERENCES persons(id) ON DELETE CASCADE,
    password_hash TEXT NOT NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Sesiones: se guarda el SHA-256 del token, nunca el token.
CREATE TABLE sessions (
    token_hash TEXT PRIMARY KEY,
    person_id  UUID NOT NULL REFERENCES persons(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at TIMESTAMPTZ NOT NULL
);
CREATE INDEX idx_sessions_person ON sessions(person_id);

-- Catálogo de roles (sin jerarquía por ahora).
INSERT INTO roles (code, name) VALUES
    ('lider',         'Líder de proyecto'),
    ('administrador', 'Administrador'),
    ('profesor',      'Profesor encargado'),
    ('voluntario',    'Voluntario'),
    ('integrante',    'Integrante');
