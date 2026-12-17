mod repo;
mod routes;

use tower_http::trace::TraceLayer;

#[derive(Clone)]
struct AppState {
    pool: sqlx::PgPool,
}

#[tokio::main]
async fn main() {
    common::load_dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(8)
        .connect(&common::required("DATABASE_URL"))
        .await
        .expect("database");
    let app = routes::router(AppState { pool }).layer(TraceLayer::new_for_http());
    let port = 8083;
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port))
        .await
        .expect("bind");
    tracing::info!("inventory-service listening on {port}");
    axum::serve(listener, app).await.expect("serve");
}
