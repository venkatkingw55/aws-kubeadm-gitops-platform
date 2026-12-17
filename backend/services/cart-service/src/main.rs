mod routes;

use redis::aio::ConnectionManager;
use tower_http::trace::TraceLayer;

#[derive(Clone)]
struct AppState {
    redis: ConnectionManager,
}

#[tokio::main]
async fn main() {
    common::load_dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let url = common::redis_with_db(&common::required("REDIS_URL"), 1);
    let client = redis::Client::open(url).expect("redis url");
    let redis = client
        .get_connection_manager()
        .await
        .expect("redis connection");
    let app = routes::router(AppState { redis }).layer(TraceLayer::new_for_http());
    let port = 8084;
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port))
        .await
        .expect("bind");
    tracing::info!("cart-service listening on {port}");
    axum::serve(listener, app).await.expect("serve");
}
