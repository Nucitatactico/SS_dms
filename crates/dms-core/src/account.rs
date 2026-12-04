use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::CoreError;

/// Duración de una sesión.
pub const SESSION_SECONDS: i64 = 7 * 24 * 3600;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersonDto {
    pub id: Uuid,
    pub numero_cuenta: Option<String>,
    pub full_name: String,
    /// Fecha ISO (YYYY-MM-DD) de inicio de servicio social, si ya lo empezó.
    pub fecha_ingreso: Option<String>,
    pub roles: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ProfileUpdate {
    pub full_name: Option<String>,
    pub fecha_ingreso: Option<String>,
}

#[async_trait]
pub trait AccountService: Send + Sync {
    /// Crea el perfil con solo número de cuenta y contraseña.
    async fn register(&self, numero_cuenta: String, password: String)
        -> Result<PersonDto, CoreError>;

    /// Devuelve la persona y el token de sesión (en claro, solo para la cookie).
    async fn login(&self, numero_cuenta: String, password: String)
        -> Result<(PersonDto, String), CoreError>;

    async fn authenticate(&self, token: &str) -> Result<PersonDto, CoreError>;

    async fn logout(&self, token: &str) -> Result<(), CoreError>;

    async fn update_profile(&self, person_id: Uuid, update: ProfileUpdate)
        -> Result<PersonDto, CoreError>;
}
