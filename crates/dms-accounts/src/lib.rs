use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use async_trait::async_trait;
use dms_core::{AccountService, CoreError, PersonDto, ProfileUpdate, SESSION_SECONDS};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

fn internal(e: impl std::fmt::Display) -> CoreError {
    CoreError::Internal(e.to_string())
}

/// Traduce errores de PostgreSQL a errores del contrato.
fn db_err(e: sqlx::Error) -> CoreError {
    if let sqlx::Error::Database(d) = &e {
        match d.code().as_deref() {
            Some("23505") => {
                return CoreError::Conflict("ya existe un registro con esos datos".into())
            }
            Some("23514") => {
                return CoreError::InvalidInput("valor fuera de las reglas permitidas".into())
            }
            Some(c) if c.starts_with("22") => {
                return CoreError::InvalidInput("formato de dato inválido".into())
            }
            _ => {}
        }
    }
    internal(e)
}

fn hash_password(pw: &str) -> Result<String, CoreError> {
    let salt = SaltString::encode_b64(Uuid::new_v4().as_bytes()).map_err(internal)?;
    let hash = Argon2::default()
        .hash_password(pw.as_bytes(), &salt)
        .map_err(internal)?;
    Ok(hash.to_string())
}

fn verify_password(pw: &str, stored: &str) -> bool {
    PasswordHash::new(stored)
        .map(|p| Argon2::default().verify_password(pw.as_bytes(), &p).is_ok())
        .unwrap_or(false)
}

fn new_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

pub struct PgAccountService {
    pool: PgPool,
}

impl PgAccountService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn load_person(&self, id: Uuid) -> Result<PersonDto, CoreError> {
        let (id, full_name, numero_cuenta, fecha_ingreso) =
            sqlx::query_as::<_, (Uuid, String, Option<String>, Option<String>)>(
                "SELECT id, full_name, numero_cuenta, fecha_ingreso::text
                 FROM persons WHERE id = $1",
            )
            .bind(id)
            .fetch_optional(&self.pool)
            .await
            .map_err(db_err)?
            .ok_or(CoreError::NotFound)?;

        let roles = sqlx::query_scalar::<_, String>(
            "SELECT r.code FROM person_roles pr
             JOIN roles r ON r.id = pr.role_id
             WHERE pr.person_id = $1 ORDER BY r.code",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await
        .map_err(db_err)?;

        Ok(PersonDto { id, numero_cuenta, full_name, fecha_ingreso, roles })
    }
}

#[async_trait]
impl AccountService for PgAccountService {
    async fn register(
        &self,
        numero_cuenta: String,
        password: String,
    ) -> Result<PersonDto, CoreError> {
        let cuenta = numero_cuenta.trim().to_string();
        if cuenta.len() != 9 || !cuenta.chars().all(|c| c.is_ascii_digit()) {
            return Err(CoreError::InvalidInput(
                "el número de cuenta debe tener 9 dígitos".into(),
            ));
        }
        if !(8..=128).contains(&password.chars().count()) {
            return Err(CoreError::InvalidInput(
                "la contraseña debe tener entre 8 y 128 caracteres".into(),
            ));
        }

        // Argon2 es costoso: fuera del hilo async.
        let hash = tokio::task::spawn_blocking(move || hash_password(&password))
            .await
            .map_err(internal)??;

        let mut tx = self.pool.begin().await.map_err(db_err)?;

        // full_name es NOT NULL: nombre provisional = número de cuenta (editable después).
        let person_id = sqlx::query_scalar::<_, Uuid>(
            "INSERT INTO persons (full_name, numero_cuenta) VALUES ($1, $2) RETURNING id",
        )
        .bind(&cuenta)
        .bind(&cuenta)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| match db_err(e) {
            CoreError::Conflict(_) => {
                CoreError::Conflict("ese número de cuenta ya tiene un perfil".into())
            }
            other => other,
        })?;

        sqlx::query("INSERT INTO person_credentials (person_id, password_hash) VALUES ($1, $2)")
            .bind(person_id)
            .bind(&hash)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;

        // Rol provisional hasta definir la jerarquía.
        sqlx::query(
            "INSERT INTO person_roles (person_id, role_id)
             SELECT $1::uuid, id FROM roles WHERE code = 'integrante'",
        )
        .bind(person_id)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;

        tx.commit().await.map_err(db_err)?;
        self.load_person(person_id).await
    }

    async fn login(
        &self,
        numero_cuenta: String,
        password: String,
    ) -> Result<(PersonDto, String), CoreError> {
        let row = sqlx::query_as::<_, (Uuid, String)>(
            "SELECT p.id, c.password_hash
             FROM persons p JOIN person_credentials c ON c.person_id = p.id
             WHERE p.numero_cuenta = $1",
        )
        .bind(numero_cuenta.trim())
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?;

        let Some((person_id, stored)) = row else {
            return Err(CoreError::Unauthorized);
        };

        let ok = tokio::task::spawn_blocking(move || verify_password(&password, &stored))
            .await
            .map_err(internal)?;
        if !ok {
            return Err(CoreError::Unauthorized);
        }

        let token = new_token();
        sqlx::query("DELETE FROM sessions WHERE expires_at <= now()")
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        sqlx::query(
            "INSERT INTO sessions (token_hash, person_id, expires_at)
             VALUES ($1, $2, now() + ($3::double precision * interval '1 second'))",
        )
        .bind(hash_token(&token))
        .bind(person_id)
        .bind(SESSION_SECONDS as f64)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;

        Ok((self.load_person(person_id).await?, token))
    }

    async fn authenticate(&self, token: &str) -> Result<PersonDto, CoreError> {
        let person_id = sqlx::query_scalar::<_, Uuid>(
            "SELECT person_id FROM sessions WHERE token_hash = $1 AND expires_at > now()",
        )
        .bind(hash_token(token))
        .fetch_optional(&self.pool)
        .await
        .map_err(db_err)?
        .ok_or(CoreError::Unauthorized)?;

        self.load_person(person_id).await
    }

    async fn logout(&self, token: &str) -> Result<(), CoreError> {
        sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
            .bind(hash_token(token))
            .execute(&self.pool)
            .await
            .map_err(db_err)?;
        Ok(())
    }

    async fn update_profile(
        &self,
        person_id: Uuid,
        update: ProfileUpdate,
    ) -> Result<PersonDto, CoreError> {
        let name = match update.full_name {
            Some(n) => {
                let n = n.trim().to_string();
                if n.is_empty() || n.chars().count() > 200 {
                    return Err(CoreError::InvalidInput("nombre inválido".into()));
                }
                Some(n)
            }
            None => None,
        };
        let fecha = update
            .fecha_ingreso
            .map(|f| f.trim().to_string())
            .filter(|f| !f.is_empty());

        let res = sqlx::query(
            "UPDATE persons
             SET full_name     = COALESCE($2, full_name),
                 fecha_ingreso = COALESCE($3::text::date, fecha_ingreso)
             WHERE id = $1",
        )
        .bind(person_id)
        .bind(name)
        .bind(fecha)
        .execute(&self.pool)
        .await
        .map_err(db_err)?;

        if res.rows_affected() == 0 {
            return Err(CoreError::NotFound);
        }
        self.load_person(person_id).await
    }
}
