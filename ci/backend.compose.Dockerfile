FROM rust:1-bookworm AS build
WORKDIR /src
COPY certs/ /tmp/extra-certs/
RUN if ls /tmp/extra-certs/*.crt >/dev/null 2>&1; then \
      cat /tmp/extra-certs/*.crt >> /etc/ssl/certs/ca-certificates.crt; \
    fi
ENV SSL_CERT_FILE=/etc/ssl/certs/ca-certificates.crt
ENV CARGO_HTTP_CAINFO=/etc/ssl/certs/ca-certificates.crt
COPY backend/Cargo.toml backend/Cargo.lock ./
COPY backend/crates ./crates
COPY backend/services ./services
COPY backend/migrations ./migrations
RUN cargo build --locked --release --workspace

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get upgrade -y --no-install-recommends \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --uid 65532 --no-create-home --shell /usr/sbin/nologin nonroot
WORKDIR /app
COPY --from=build /src/target/release/api-gateway \
    /src/target/release/auth-service \
    /src/target/release/catalog-service \
    /src/target/release/inventory-service \
    /src/target/release/cart-service \
    /src/target/release/order-service \
    /src/target/release/payment-service \
    /src/target/release/notification-service \
    /src/target/release/migrate \
    /app/
USER nonroot
