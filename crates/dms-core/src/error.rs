use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("recurso no encontrado")]
    NotFound,

    #[error("no autenticado")]
    Unauthorized,

    #[error("conflicto: {0}")]
    Conflict(String),

    #[error("entrada inválida: {0}")]
    InvalidInput(String),

    #[error("error interno: {0}")]
    Internal(String),
}
