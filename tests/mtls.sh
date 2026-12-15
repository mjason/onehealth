#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
umask 077
tmp=$(mktemp -d)
pid=
cleanup() {
  if [[ -n "$pid" ]]; then kill "$pid" 2>/dev/null || true; fi
  rm -rf "$tmp"
}
trap cleanup EXIT
bin=$PWD/target/debug/onehealth-web
export OH_DATA="$tmp/library" OH_UPLOAD_BIND=127.0.0.1:18733
cd "$tmp"
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 1 -subj /CN=TestCA -keyout ca.key -out client-ca.pem -addext basicConstraints=critical,CA:TRUE
for role in client server; do
  openssl req -new -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -subj /CN="$role" -keyout "$role-key.pem" -out "$role.csr"
  printf "extendedKeyUsage=%sAuth\nsubjectAltName=IP:127.0.0.1\n" "$role" > ext
  openssl x509 -req -days 1 -in "$role.csr" -CA client-ca.pem -CAkey ca.key -CAcreateserial -extfile ext -out "$role.pem"
done
export OH_CERT_DIR=$PWD
export OH_BIND=127.0.0.1:18732
"$bin" &
pid=$!
sleep 1
kill -0 "$pid"
base=https://$OH_BIND
common=(--noproxy '*' -sS --max-time 5 --cacert client-ca.pem)
if curl "${common[@]}" -f "$base/" >/dev/null 2>&1;then echo "accepted missing credential";exit 1;fi
common+=(--cert client.pem --key client-key.pem)
curl "${common[@]}" -f "$base/" | grep -q OneHealth
test "$(curl "${common[@]}" -o /dev/null -w '%{http_code}' "$base/api/overview")" = 403
test "$(curl "${common[@]}" -H 'X-OneHealth: 1' -H 'Origin: https://unrelated.invalid' -o /dev/null -w '%{http_code}' "$base/api/overview")" = 403
curl "${common[@]}" -f -H 'X-OneHealth: 1' "$base/api/overview" | grep -q '"mtls":true'
echo 'mTLS, missing certificate and cross-origin checks passed'
