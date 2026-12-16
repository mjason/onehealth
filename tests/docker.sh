#!/usr/bin/env bash
set -euo pipefail
image=$1
name=onehealth-smoke-$$
trap 'docker rm -fv "$name" >/dev/null 2>&1 || true' EXIT
for enabled in false true; do
  key=
  if [ "$enabled" = true ]; then key=synthetic-local-only; fi
  docker run --name "$name" -d --read-only --tmpfs /tmp --cap-drop ALL -p 127.0.0.1:8731:8731 -p 127.0.0.1:8732:8732 -e DEEPSEEK_API_KEY="$key" "$image"
  curl -fsS --retry 10 --retry-connrefused --retry-delay 1 http://127.0.0.1:8731/assistant/research >/dev/null || { docker logs "$name"; exit 1; }
  curl -fsS -H 'X-OneHealth: 1' http://127.0.0.1:8731/api/overview | jq -e ".assistant == $enabled"
  for asset in AssistantUI.js Markdown.js CodeBlock.js Track.js favicon.svg favicon.ico apple-touch-icon.png; do
    curl -fsS "http://127.0.0.1:8731/$asset" > /dev/null
  done
  test "$(curl -s -o /dev/null -w '%{http_code}' http://127.0.0.1:8732/apple/daily)" = 401
  docker rm -fv "$name"
done
