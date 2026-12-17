FROM debian:bookworm-slim

RUN apt-get update \
    && apt-get upgrade -y --no-install-recommends \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --uid 65532 --no-create-home --shell /usr/sbin/nologin nonroot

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

USER nonroot
