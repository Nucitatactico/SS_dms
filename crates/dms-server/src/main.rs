use axum::{extract::State, routing::get, Json, Router};
use dms_core::DocumentDto;

/// Estado compartido. Aquí se añadirá la pool de PostgreSQL y los servicios.
#[derive(Clone, Default)]
pub struct AppState;

async fn health() -> &'static str {
    "ok"
}

async fn list_documents(State(_state): State<AppState>) -> Json<Vec<DocumentDto>> {
    // Placeholder: sin lógica ni base de datos todavía.
    Json(Vec::new())
}

fn app(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/documents", get(list_documents))
        .with_state(state)
}

#[tokio::main]
async fn main() {
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000")
        .await
        .expect("no se pudo abrir el puerto 3000");

    axum::serve(listener, app(AppState))
        .await
        .expect("error en el servidor HTTP");
}
