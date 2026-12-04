use std::path::PathBuf;

use async_trait::async_trait;
use dms_core::{CoreError, DocumentDto, DocumentService};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use tokio::fs;
use uuid::Uuid;

/// Tipos de documento permitidos. NULL = pendiente de clasificación.
const ALLOWED_DOC_TYPES: &[&str] = &["inicio_servicio"];

const COLS: &str = "id, person_id, doc_type, file_hash, \
    to_char(uploaded_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"')";

type Row = (Uuid, Uuid, Option<String>, String, String);

fn internal(e: impl std::fmt::Display) -> CoreError {
    CoreError::Internal(e.to_string())
}

fn to_dto((id, person_id, doc_type, file_hash, uploaded_at): Row) -> DocumentDto {
    DocumentDto { id, person_id, doc_type, file_hash, uploaded_at }
}

/// PostgreSQL (metadatos) + disco (PDFs por contenido).
/// `documents.file_path` guarda la ruta relativa a `storage_dir`: `ab/<hash>`.
pub struct PgDocumentService {
    pool: PgPool,
    storage_dir: PathBuf,
}

impl PgDocumentService {
    pub fn new(pool: PgPool, storage_dir: impl Into<PathBuf>) -> Self {
        Self { pool, storage_dir: storage_dir.into() }
    }

    async fn store_blob(&self, rel_path: &str, content: &[u8]) -> Result<(), CoreError> {
        let path = self.storage_dir.join(rel_path);
        if fs::try_exists(&path).await.map_err(internal)? {
            return Ok(()); // mismo contenido ya almacenado
        }
        let dir = path.parent().expect("la ruta siempre tiene directorio");
        fs::create_dir_all(dir).await.map_err(internal)?;
        let tmp = dir.join(format!("{}.tmp", Uuid::new_v4()));
        fs::write(&tmp, content).await.map_err(internal)?;
        fs::rename(&tmp, &path).await.map_err(internal)?;
        Ok(())
    }
}

#[async_trait]
impl DocumentService for PgDocumentService {
    async fn upload(
        &self,
        person_id: Uuid,
        doc_type: Option<String>,
        content: Vec<u8>,
    ) -> Result<DocumentDto, CoreError> {
        if !content.starts_with(b"%PDF-") {
            return Err(CoreError::InvalidInput("el archivo no es un PDF válido".into()));
        }
        if let Some(t) = &doc_type {
            if !ALLOWED_DOC_TYPES.contains(&t.as_str()) {
                return Err(CoreError::InvalidInput("tipo de documento no permitido".into()));
            }
        }

        let hash = hex::encode(Sha256::digest(&content));
        let rel_path = format!("{}/{}", &hash[..2], hash);
        self.store_blob(&rel_path, &content).await?;

        // Mismo PDF ya subido por esta persona: no se duplica.
        let existing = sqlx::query_as::<_, Row>(&format!(
            "SELECT {COLS} FROM documents WHERE person_id = $1 AND file_hash = $2 LIMIT 1"
        ))
        .bind(person_id)
        .bind(&hash)
        .fetch_optional(&self.pool)
        .await
        .map_err(internal)?;

        if let Some(row) = existing {
            // Si ahora se clasifica (p. ej. como inicio de servicio), se actualiza el tipo.
            if let Some(t) = &doc_type {
                if row.2.as_deref() != Some(t.as_str()) {
                    let updated = sqlx::query_as::<_, Row>(&format!(
                        "UPDATE documents SET doc_type = $1 WHERE id = $2 RETURNING {COLS}"
                    ))
                    .bind(t)
                    .bind(row.0)
                    .fetch_one(&self.pool)
                    .await
                    .map_err(internal)?;
                    return Ok(to_dto(updated));
                }
            }
            return Ok(to_dto(row));
        }

        let row = sqlx::query_as::<_, Row>(&format!(
            "INSERT INTO documents (person_id, doc_type, file_hash, file_path)
             VALUES ($1, $2, $3, $4) RETURNING {COLS}"
        ))
        .bind(person_id)
        .bind(&doc_type)
        .bind(&hash)
        .bind(&rel_path)
        .fetch_one(&self.pool)
        .await
        .map_err(internal)?;
        Ok(to_dto(row))
    }

    async fn list_by_person(&self, person_id: Uuid) -> Result<Vec<DocumentDto>, CoreError> {
        let rows = sqlx::query_as::<_, Row>(&format!(
            "SELECT {COLS} FROM documents WHERE person_id = $1 ORDER BY uploaded_at DESC"
        ))
        .bind(person_id)
        .fetch_all(&self.pool)
        .await
        .map_err(internal)?;
        Ok(rows.into_iter().map(to_dto).collect())
    }

    async fn download(
        &self,
        person_id: Uuid,
        id: Uuid,
    ) -> Result<(DocumentDto, Vec<u8>), CoreError> {
        let (id, owner, doc_type, file_hash, uploaded_at, file_path) =
            sqlx::query_as::<_, (Uuid, Uuid, Option<String>, String, String, String)>(&format!(
                "SELECT {COLS}, file_path FROM documents WHERE id = $1 AND person_id = $2"
            ))
            .bind(id)
            .bind(person_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(internal)?
            .ok_or(CoreError::NotFound)?;

        let bytes = fs::read(self.storage_dir.join(&file_path)).await.map_err(internal)?;
        let dto = to_dto((id, owner, doc_type, file_hash, uploaded_at));
        Ok((dto, bytes))
    }

    async fn delete(&self, person_id: Uuid, id: Uuid) -> Result<(), CoreError> {
        let (hash, file_path) = sqlx::query_as::<_, (String, String)>(
            "DELETE FROM documents WHERE id = $1 AND person_id = $2
             RETURNING file_hash, file_path",
        )
        .bind(id)
        .bind(person_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(internal)?
        .ok_or(CoreError::NotFound)?;

        // El archivo se borra solo si nadie más usa ese contenido.
        let remaining: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM documents WHERE file_hash = $1")
                .bind(&hash)
                .fetch_one(&self.pool)
                .await
                .map_err(internal)?;

        if remaining == 0 {
            if let Err(e) = fs::remove_file(self.storage_dir.join(&file_path)).await {
                if e.kind() != std::io::ErrorKind::NotFound {
                    return Err(internal(e));
                }
            }
        }
        Ok(())
    }
}
