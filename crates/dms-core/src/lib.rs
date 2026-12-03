//! Contratos (traits) y DTOs del DMS. Sin lógica de negocio.

pub mod document;
pub mod error;

pub use document::{DocumentDto, DocumentService};
pub use error::CoreError;
