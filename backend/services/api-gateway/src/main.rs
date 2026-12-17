mod proxy;

use redis::aio::ConnectionManager;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;

#[derive(Clone)]
struct AppState {
    http: reqwest::Client,
    redis: ConnectionManager,
    jwt_secret: String,
    auth_url: String,
    catalog_url: String,
    inventory_url: String,
    cart_url: String,
    order_url: String,
}

#[tokio::main]
async fn main() {
    common::load_dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let redis_url = common::redis_with_db(&common::required("REDIS_URL"), 2);
    let redis = redis::Client::open(redis_url)
        .expect("redis url")
        .get_connection_manager()
        .await
        .expect("redis");
    let state = AppState {
        http: reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .expect("http"),
        redis,
        jwt_secret: common::required("JWT_SECRET"),
        auth_url: common::required("AUTH_URL"),
        catalog_url: common::required("CATALOG_URL"),
        inventory_url: common::required("INVENTORY_URL"),
        cart_url: common::required("CART_URL"),
        order_url: common::required("ORDER_URL"),
    };
    let app = proxy::router(state)
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http());
    let port = 8080;
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port))
        .await
        .expect("bind");
    tracing::info!("api-gateway listening on {port}");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .await
    .expect("serve");
}
