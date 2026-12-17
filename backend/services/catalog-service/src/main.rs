mod repo;
mod routes;

use redis::aio::ConnectionManager;
use tower_http::trace::TraceLayer;

#[derive(Clone)]
struct AppState {
    pool: sqlx::PgPool,
    redis: ConnectionManager,
    http: reqwest::Client,
    inventory_url: String,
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
    let redis_url = common::redis_with_db(&common::required("REDIS_URL"), 0);
    let redis = redis::Client::open(redis_url)
        .expect("redis url")
        .get_connection_manager()
        .await
        .expect("redis");
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .expect("http");
    let state = AppState {
        pool,
        redis,
        http,
        inventory_url: common::required("INVENTORY_URL"),
    };
    let app = routes::router(state).layer(TraceLayer::new_for_http());
    let port = 8082;
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port))
        .await
        .expect("bind");
    tracing::info!("catalog-service listening on {port}");
    axum::serve(listener, app).await.expect("serve");
}
