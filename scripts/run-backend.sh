#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
set -a
# shellcheck disable=SC1091
source "$root/.env"
set +a
mkdir -p "$root/logs"
cd "$root/backend"
cargo build --workspace
bins=(api-gateway auth-service catalog-service inventory-service cart-service order-service payment-service notification-service)
pids=()
cleanup() {
  for pid in "${pids[@]:-}"; do
    kill "$pid" 2>/dev/null || true
  done
}
trap cleanup EXIT INT TERM
for bin in "${bins[@]}"; do
  "$root/backend/target/debug/$bin" >"$root/logs/$bin.log" 2>&1 &
  pids+=("$!")
  echo "started $bin pid $!"
done
echo "logs in $root/logs"
wait
