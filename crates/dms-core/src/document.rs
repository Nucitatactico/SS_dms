use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::CoreError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentDto {
    pub id: Uuid,
    pub project_id: Uuid,
    pub filename: String,
    pub file_hash: String,
}

#[async_trait]
pub trait DocumentService: Send + Sync {
    async fn upload(
        &self,
        project_id: Uuid,
        filename: String,
        content: Vec<u8>,
    ) -> Result<DocumentDto, CoreError>;

    async fn list_by_project(&self, project_id: Uuid) -> Result<Vec<DocumentDto>, CoreError>;

    async fn delete(&self, id: Uuid) -> Result<(), CoreError>;
}
