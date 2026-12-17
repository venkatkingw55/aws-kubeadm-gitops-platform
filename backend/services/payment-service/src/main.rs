mod repo;
mod routes;

use async_nats::jetstream::Context;
use tower_http::trace::TraceLayer;

#[derive(Clone)]
struct AppState {
    pool: sqlx::PgPool,
    nats: Context,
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
        .max_connections(5)
        .connect(&common::required("DATABASE_URL"))
        .await
        .expect("database");
    let nats_url = common::required("NATS_URL");
    let nats = common::nats::connect(&nats_url).await.expect("nats");
    let state = AppState { pool: pool.clone(), nats };
    tokio::spawn(async move {
        loop {
            if let Err(err) = routes::listen(&pool, &nats_url).await {
                tracing::error!(error = %err, "order subscriber stopped");
            }
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }
    });
    let app = routes::router(state).layer(TraceLayer::new_for_http());
    let port = 8086;
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port))
        .await
        .expect("bind");
    tracing::info!("payment-service listening on {port}");
    axum::serve(listener, app).await.expect("serve");
}
