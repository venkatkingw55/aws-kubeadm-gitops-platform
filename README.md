# Shop

A React storefront and eight Rust services. The browser talks only to the API gateway.

| Process | Port | Role |
|---|---|---|
| api-gateway | 8080 | Routes `/api/*`, checks JWTs, rate-limits |
| auth-service | 8081 | Register, login, refresh, profile. Issues JWTs |
| catalog-service | 8082 | Products and categories, Redis read-through cache |
| inventory-service | 8083 | Stock check, reserve, release |
| cart-service | 8084 | Guest and user carts in Redis |
| order-service | 8085 | Checkout and order status |
| payment-service | 8086 | Simulated card charge |
| notification-service | 8087 | Simulated receipt log |

Postgres is one database (`shop`) with many tables. Redis holds the catalog cache (DB 0), carts (DB 1), and gateway rate limits (DB 2). NATS JetStream carries `orders.created`, `payments.succeeded`, and `payments.failed`.

Every process answers `GET /health/docs`.

## Local

Docker Compose in this repo is only for a laptop. It is not the server deployment.

`.env` keeps `127.0.0.1` for processes started on the Mac. Compose runs local Postgres, Redis, NATS, the eight services, the one-shot migrate job, and the storefront.

```bash
cp .env.example .env
docker compose up --build
```

Open http://127.0.0.1:5173. The gateway is http://127.0.0.1:8080.

To run the binaries on the host instead, start only Redis and NATS, then use the host processes:

```bash
docker compose up -d redis nats
make migrate
make run-backend
```

In another terminal:

```bash
cd frontend
npm install
npm run dev
```

Health checks:

```bash
curl -s localhost:8080/health/docs
curl -s localhost:8081/health/docs
curl -s localhost:8082/health/docs
curl -s localhost:8083/health/docs
curl -s localhost:8084/health/docs
curl -s localhost:8085/health/docs
curl -s localhost:8086/health/docs
curl -s localhost:8087/health/docs
```

A card number ending in `0000` fails payment. Any other 12–19 digit number succeeds. Guest carts use `X-Session-Id`. After login the drawer loads the user cart; the guest cart is not merged.

## Your Postgres server

Install Postgres yourself and create one database, for example `shop`. Point `DATABASE_URL` at it, and point `REDIS_URL` and `NATS_URL` at the hosts you provide. Run `make migrate` once. That creates the tables and seed products. The services do not create the database and do not migrate on startup.

```text
postgres://shop:secret@your-host:5432/shop
```

Logs for the backend processes are in `logs/`.
