FROM debian:bookworm-slim

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY api-gateway \
    auth-service \
    catalog-service \
    inventory-service \
    cart-service \
    order-service \
    payment-service \
    notification-service \
    /app/

USER nobody
