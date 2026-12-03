#!/usr/bin/env bash
# Prueba de humo: ¿el backend arrancó y responde lo mínimo antes de las pruebas profundas?
# Uso: BASE_URL=http://localhost:8080 TOKEN=sqa-token ./smoke_test.sh
# Sale con código != 0 si alguna verificación falla (sirve como gate en CI).
set -u
BASE_URL="${BASE_URL:-http://localhost:8080}"
TOKEN="${TOKEN:-sqa-token}"
TIMEOUT_S="${TIMEOUT_S:-60}"
fallas=0

ok()   { printf '  [OK]    %s\n' "$1"; }
fail() { printf '  [FALLA] %s\n' "$1"; fallas=$((fallas + 1)); }

echo "Smoke test contra $BASE_URL"

# 1. El proceso levanta: /health responde 200 antes de TIMEOUT_S segundos.
inicio=$(date +%s)
until code=$(curl -s -o /tmp/smoke_health.json -w '%{http_code}' "$BASE_URL/health") && [ "$code" = "200" ]; do
  if [ $(( $(date +%s) - inicio )) -ge "$TIMEOUT_S" ]; then break; fi
  sleep 1
done
espera=$(( $(date +%s) - inicio ))
[ "${code:-000}" = "200" ] && ok "GET /health → 200 (disponible tras ${espera}s)" || fail "GET /health → ${code:-sin respuesta}"

# 2. La matriz de usuarios está cargada.
usuarios=$(grep -o '"users":[0-9]*' /tmp/smoke_health.json 2>/dev/null | cut -d: -f2)
[ "${usuarios:-0}" -ge 1 ] && ok "matriz cargada con ${usuarios} usuarios" || fail "matriz vacía o /health sin campo users"

# 3. El pipeline responde una consulta real con token.
read -r code t <<<"$(curl -s -o /tmp/smoke_match.json -w '%{http_code} %{time_total}' \
  -H "Authorization: Bearer $TOKEN" "$BASE_URL/api/v1/matches/1?limit=3")"
[ "$code" = "200" ] && grep -q '"top_general"' /tmp/smoke_match.json \
  && ok "GET /api/v1/matches/1 → 200 en ${t}s" || fail "GET /api/v1/matches/1 → $code"

# 4. La autenticación está activa.
code=$(curl -s -o /dev/null -w '%{http_code}' "$BASE_URL/api/v1/matches/1")
[ "$code" = "401" ] && ok "sin token → 401" || fail "sin token → $code (se esperaba 401)"

if [ "$fallas" -eq 0 ]; then echo "SMOKE OK (4/4)"; exit 0; else echo "SMOKE FALLÓ ($fallas)"; exit 1; fi
