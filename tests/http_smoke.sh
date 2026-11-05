#!/usr/bin/env bash
set -euo pipefail
binary="${1:-target/debug/ferrokvm}"
scratch=$(mktemp -d)
pid=""
cleanup() {
    if [[ -n "$pid" ]]; then
        kill -TERM "$pid" 2>/dev/null || true
        wait "$pid" 2>/dev/null || true
    fi
    rm -rf "$scratch"
}
trap cleanup EXIT
"$binary" --backend mock --server-only --port 0 --jiggler-interval 1 >"$scratch/server.log" 2>&1 &
pid=$!
address=""
for _ in {1..100}; do
    address=$(grep -oE '127\.0\.0\.1:[0-9]+' "$scratch/server.log" | head -1 || true)
    if [[ -n "$address" ]]; then break; fi
    kill -0 "$pid"
    sleep 0.1
done
test -n "$address"
base="http://$address/api/v1"
curl --fail --silent "$base/status" | grep -q '"backend":"mock"'
for _ in {1..100}; do
    code=$(curl --silent --output "$scratch/frame.jpg" --write-out '%{http_code}' "$base/frame")
    if [[ "$code" == 200 ]]; then break; fi
    sleep 0.1
done
test "$code" == 200
file "$scratch/frame.jpg" | grep -q 'JPEG image data'
curl --fail --silent -H 'Content-Type: application/json' --data '{"x":100,"y":200,"mode":"relative","click":"left"}' "$base/mouse"
curl --fail --silent -H 'Content-Type: application/json' --data '{"text":"Hello World","modifiers":["Ctrl","Alt"]}' "$base/keyboard"
curl --fail --silent -H 'Content-Type: application/json' --data '{"enabled":true}' "$base/jiggler"
curl --fail --silent "$base/status" | grep -q '"jiggler_enabled":true'
for _ in {1..100}; do
    status=$(curl --fail --silent "$base/status")
    if grep -qE '"completed_commands":([3-9]|[1-9][0-9]+)' <<<"$status"; then break; fi
    sleep 0.1
done
grep -qE '"completed_commands":([3-9]|[1-9][0-9]+)' <<<"$status"
curl --fail --silent -H 'Content-Type: application/json' --data '{"enabled":false}' "$base/jiggler"
status=$(curl --fail --silent "$base/status")
grep -q '"jiggler_enabled":false' <<<"$status"
grep -qE '"completed_commands":([3-9]|[1-9][0-9]+)' <<<"$status"
test "$(curl --silent --output /dev/null --write-out '%{http_code}' -H 'Content-Type: application/json' --data '{"x":-1,"y":0,"mode":"absolute"}' "$base/mouse")" == 400
test "$(curl --silent --output /dev/null --write-out '%{http_code}' -H 'Origin: https://example.com' -H 'Content-Type: application/json' --data '{"enabled":true}' "$base/jiggler")" == 403
test "$(curl --silent --output /dev/null --write-out '%{http_code}' -H 'Host: attacker.example' "$base/frame")" == 403
kill -TERM "$pid"
wait "$pid"
pid=""
if "$binary" --backend hardware --server-only >"$scratch/guard.log" 2>&1; then
    exit 1
fi
grep -q 'hardware is locked' "$scratch/guard.log"
printf '%s\n' 'PASS: JPEG, input, jiggler, validation, browser guards, hardware lock and graceful shutdown'
