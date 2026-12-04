use std::{path::PathBuf, sync::Arc};

use axum::{
    extract::{
        multipart::MultipartError, DefaultBodyLimit, FromRequestParts, Multipart, Path, State,
    },
    http::{header, request::Parts, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use dms_accounts::PgAccountService;
use dms_core::{
    AccountService, CoreError, DocumentDto, DocumentService, PersonDto, ProfileUpdate,
    SESSION_SECONDS,
};
use dms_documents::PgDocumentService;
use serde::Deserialize;
use sqlx::postgres::PgPoolOptions;
use uuid::Uuid;

const MAX_UPLOAD_BYTES: usize = 50 * 1024 * 1024;
const COOKIE_NAME: &str = "dms_session";

#[derive(Clone)]
pub struct AppState {
    pub accounts: Arc<dyn AccountService>,
    pub documents: Arc<dyn DocumentService>,
}

// ---------- Errores HTTP ----------

struct AppError(CoreError);

impl From<CoreError> for AppError {
    fn from(e: CoreError) -> Self {
        Self(e)
    }
}

impl From<MultipartError> for AppError {
    fn from(e: MultipartError) -> Self {
        Self(CoreError::InvalidInput(e.to_string()))
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        match self.0 {
            CoreError::NotFound => (StatusCode::NOT_FOUND, "no encontrado").into_response(),
            CoreError::Unauthorized => {
                (StatusCode::UNAUTHORIZED, "credenciales inválidas o sesión expirada")
                    .into_response()
            }
            CoreError::Conflict(m) => (StatusCode::CONFLICT, m).into_response(),
            CoreError::InvalidInput(m) => (StatusCode::BAD_REQUEST, m).into_response(),
            CoreError::Internal(m) => {
                tracing::error!("error interno: {m}");
                (StatusCode::INTERNAL_SERVER_ERROR, "error interno").into_response()
            }
        }
    }
}

// ---------- Sesión por cookie ----------

fn token_from_headers(headers: &HeaderMap) -> Option<String> {
    headers
        .get(header::COOKIE)?
        .to_str()
        .ok()?
        .split(';')
        .filter_map(|kv| kv.trim().split_once('='))
        .find(|(k, _)| *k == COOKIE_NAME)
        .map(|(_, v)| v.to_string())
}

fn session_cookie(token: &str) -> String {
    format!("{COOKIE_NAME}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={SESSION_SECONDS}")
}

fn clear_cookie() -> String {
    format!("{COOKIE_NAME}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0")
}

/// Extractor: exige sesión válida y entrega la persona autenticada.
struct CurrentPerson(PersonDto);

impl FromRequestParts<AppState> for CurrentPerson {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = token_from_headers(&parts.headers).ok_or(AppError(CoreError::Unauthorized))?;
        Ok(Self(state.accounts.authenticate(&token).await?))
    }
}

// ---------- Handlers: cuentas ----------

async fn index() -> Html<&'static str> {
    Html(include_str!("../static/index.html"))
}

async fn health() -> &'static str {
    "ok"
}

#[derive(Deserialize)]
struct Credentials {
    numero_cuenta: String,
    password: String,
}

async fn register(
    State(state): State<AppState>,
    Json(c): Json<Credentials>,
) -> Result<impl IntoResponse, AppError> {
    state
        .accounts
        .register(c.numero_cuenta.clone(), c.password.clone())
        .await?;
    let (person, token) = state.accounts.login(c.numero_cuenta, c.password).await?;
    Ok(([(header::SET_COOKIE, session_cookie(&token))], Json(person)))
}

async fn login(
    State(state): State<AppState>,
    Json(c): Json<Credentials>,
) -> Result<impl IntoResponse, AppError> {
    let (person, token) = state.accounts.login(c.numero_cuenta, c.password).await?;
    Ok(([(header::SET_COOKIE, session_cookie(&token))], Json(person)))
}

async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<impl IntoResponse, AppError> {
    if let Some(token) = token_from_headers(&headers) {
        state.accounts.logout(&token).await?;
    }
    Ok(([(header::SET_COOKIE, clear_cookie())], StatusCode::NO_CONTENT))
}

async fn me(CurrentPerson(person): CurrentPerson) -> Json<PersonDto> {
    Json(person)
}

async fn update_me(
    State(state): State<AppState>,
    CurrentPerson(person): CurrentPerson,
    Json(update): Json<ProfileUpdate>,
) -> Result<Json<PersonDto>, AppError> {
    Ok(Json(state.accounts.update_profile(person.id, update).await?))
}

// ---------- Handlers: documentos (siempre de la persona autenticada) ----------

async fn list_documents(
    State(state): State<AppState>,
    CurrentPerson(person): CurrentPerson,
) -> Result<Json<Vec<DocumentDto>>, AppError> {
    Ok(Json(state.documents.list_by_person(person.id).await?))
}

async fn upload_document(
    State(state): State<AppState>,
    CurrentPerson(person): CurrentPerson,
    mut multipart: Multipart,
) -> Result<Json<DocumentDto>, AppError> {
    let mut file: Option<Vec<u8>> = None;
    let mut doc_type: Option<String> = None;

    while let Some(field) = multipart.next_field().await? {
        let name = field.name().map(str::to_owned);
        match name.as_deref() {
            Some("doc_type") => {
                let text = field.text().await?;
                let text = text.trim().to_string();
                if !text.is_empty() {
                    doc_type = Some(text);
                }
            }
            Some("file") => {
                file = Some(field.bytes().await?.to_vec());
            }
            _ => {}
        }
    }

    let content =
        file.ok_or_else(|| AppError(CoreError::InvalidInput("falta el archivo".into())))?;
    Ok(Json(state.documents.upload(person.id, doc_type, content).await?))
}

async fn download_document(
    State(state): State<AppState>,
    CurrentPerson(person): CurrentPerson,
    Path(id): Path<Uuid>,
) -> Result<impl IntoResponse, AppError> {
    let (dto, bytes) = state.documents.download(person.id, id).await?;
    let name = format!(
        "{}-{}.pdf",
        dto.doc_type.as_deref().unwrap_or("documento"),
        &dto.file_hash[..8]
    );
    Ok((
        [
            (header::CONTENT_TYPE, "application/pdf".to_string()),
            (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{name}\"")),
        ],
        bytes,
    ))
}

async fn delete_document(
    State(state): State<AppState>,
    CurrentPerson(person): CurrentPerson,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    state.documents.delete(person.id, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------- Arranque ----------

fn app(state: AppState) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/health", get(health))
        .route("/api/register", post(register))
        .route("/api/login", post(login))
        .route("/api/logout", post(logout))
        .route("/api/me", get(me).put(update_me))
        .route("/api/documents", get(list_documents).post(upload_document))
        .route("/api/documents/{id}", delete(delete_document))
        .route("/api/documents/{id}/download", get(download_document))
        .layer(DefaultBodyLimit::max(MAX_UPLOAD_BYTES))
        .with_state(state)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .init();

    let database_url = std::env::var("DATABASE_URL")?;
    let storage_dir =
        PathBuf::from(std::env::var("STORAGE_DIR").unwrap_or_else(|_| "./data/files".into()));
    let bind = std::env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:3000".into());

    tokio::fs::create_dir_all(&storage_dir).await?;

    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&database_url)
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;

    let accounts: Arc<dyn AccountService> = Arc::new(PgAccountService::new(pool.clone()));
    let documents: Arc<dyn DocumentService> = Arc::new(PgDocumentService::new(pool, storage_dir));

    let listener = tokio::net::TcpListener::bind(&bind).await?;
    tracing::info!("escuchando en http://{bind}");
    axum::serve(listener, app(AppState { accounts, documents })).await?;
    Ok(())
}
