mod events;
mod repo;
mod routes;

use async_nats::jetstream::Context;
use tower_http::trace::TraceLayer;

#[derive(Clone)]
struct AppState {
    pool: sqlx::PgPool,
    http: reqwest::Client,
    cart_url: String,
    inventory_url: String,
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
        .max_connections(8)
        .connect(&common::required("DATABASE_URL"))
        .await
        .expect("database");
    let nats_url = common::required("NATS_URL");
    let nats = common::nats::connect(&nats_url).await.expect("nats");
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .expect("http");
    let state = AppState {
        pool: pool.clone(),
        http: http.clone(),
        cart_url: common::required("CART_URL"),
        inventory_url: common::required("INVENTORY_URL"),
        nats,
    };
    let listen_pool = pool;
    let listen_http = http;
    let listen_inventory = state.inventory_url.clone();
    tokio::spawn(async move {
        loop {
            if let Err(err) = events::listen(&listen_pool, &listen_http, &listen_inventory, &nats_url).await
            {
                tracing::error!(error = %err, "payment subscriber stopped");
            }
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }
    });
    let app = routes::router(state).layer(TraceLayer::new_for_http());
    let port = 8085;
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port))
        .await
        .expect("bind");
    tracing::info!("order-service listening on {port}");
    axum::serve(listener, app).await.expect("serve");
}
