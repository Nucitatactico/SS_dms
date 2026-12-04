use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::CoreError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentDto {
    pub id: Uuid,
    pub person_id: Uuid,
    /// None = pendiente de clasificación.
    pub doc_type: Option<String>,
    pub file_hash: String,
    /// ISO 8601 en UTC.
    pub uploaded_at: String,
}

#[async_trait]
pub trait DocumentService: Send + Sync {
    async fn upload(
        &self,
        person_id: Uuid,
        doc_type: Option<String>,
        content: Vec<u8>,
    ) -> Result<DocumentDto, CoreError>;

    async fn list_by_person(&self, person_id: Uuid) -> Result<Vec<DocumentDto>, CoreError>;

    async fn download(&self, person_id: Uuid, id: Uuid)
        -> Result<(DocumentDto, Vec<u8>), CoreError>;

    async fn delete(&self, person_id: Uuid, id: Uuid) -> Result<(), CoreError>;
}
