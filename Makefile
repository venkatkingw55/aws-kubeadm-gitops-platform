.PHONY: infra migrate run-backend dev-frontend

infra:
	docker compose up -d

migrate:
	./scripts/with-env.sh cargo run --manifest-path backend/Cargo.toml -p migrate

run-backend:
	./scripts/run-backend.sh

dev-frontend:
	cd frontend && npm run dev
