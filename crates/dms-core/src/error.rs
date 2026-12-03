use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("recurso no encontrado")]
    NotFound,

    #[error("error interno: {0}")]
    Internal(String),
}
