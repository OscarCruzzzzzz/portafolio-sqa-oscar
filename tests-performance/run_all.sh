#!/usr/bin/env bash
# Corre la prueba de carga y la de estrés contra el SUT en Docker y guarda el
# resumen de k6 en results/. Uso:
#   ./run_all.sh            # etiqueta "manual"
#   ./run_all.sh antes      # o "despues"
set -euo pipefail
cd "$(dirname "$0")"
TAG="${1:-manual}"
# GID del socket de Docker dentro de la VM (colima / Docker Desktop) para Telegraf.
export DOCKER_GID="$(docker run --rm -v /var/run/docker.sock:/s alpine stat -c %g /s 2>/dev/null || echo 0)"
echo "GID del socket de Docker: $DOCKER_GID"
docker compose up -d --build sut influxdb telegraf grafana
echo "Esperando al SUT..."
# Se verifica desde dentro del contenedor: k6 también habla con el SUT por la
# red interna de Docker (http://sut:8080), así que no depende del puerto del host.
health() { docker exec trama-sut bash -c 'exec 3<>/dev/tcp/127.0.0.1/8080 && printf "GET /health HTTP/1.0\r\n\r\n" >&3 && cat <&3' 2>/dev/null | tail -1; }
until health | grep -q '"status":"ok"'; do sleep 2; done
health; echo
echo "Grafana: http://localhost:3300  (dashboard 'Trama SQA')"
docker compose run --rm k6 run --summary-export "/results/k6_load_${TAG}.json" /scripts/load_test.js || true
sleep 20
docker compose run --rm k6 run --summary-export "/results/k6_stress_${TAG}.json" /scripts/stress_test.js || true
echo "Listo. Resúmenes en results/k6_*_${TAG}.json; toma las capturas de Grafana ahora."
