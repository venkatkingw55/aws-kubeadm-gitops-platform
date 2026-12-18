.PHONY: infra migrate run-backend dev-frontend up

infra:
	docker compose up -d redis nats

up:
	docker compose up --build

migrate:
	./scripts/with-env.sh cargo run --manifest-path backend/Cargo.toml -p migrate

run-backend:
	./scripts/run-backend.sh

dev-frontend:
	cd frontend && npm run dev
