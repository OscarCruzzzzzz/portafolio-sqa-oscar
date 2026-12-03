#!/usr/bin/env bash
# Corre la prueba de estrés y, en paralelo, registra CPU y memoria del SUT cada
# segundo con `docker stats` → results/cpu_<etiqueta>.csv. Plan B cuando
# Telegraf no puede leer el socket de Docker (colima).
#   bash medir_cpu.sh antes     |     bash medir_cpu.sh despues
set -uo pipefail
cd "$(dirname "$0")"
TAG="${1:-manual}"
OUT="results/cpu_${TAG}.csv"
docker compose up -d --build sut influxdb grafana
echo "Esperando al SUT..."
until docker exec trama-sut bash -c 'exec 3<>/dev/tcp/127.0.0.1/8080 && printf "GET /health HTTP/1.0\r\n\r\n" >&3 && cat <&3' 2>/dev/null | grep -q '"status":"ok"'; do sleep 2; done
echo "epoch_s,cpu_pct,mem_mb" > "$OUT"
(
  while true; do
    l=$(docker stats --no-stream --format '{{.CPUPerc}},{{.MemUsage}}' trama-sut 2>/dev/null) || break
    cpu=${l%%%*}; mem=${l#*,}; mem=${mem%% *}
    case "$mem" in *GiB) m=$(awk "BEGIN{print ${mem%GiB}*1024}");; *MiB) m=${mem%MiB};; *KiB) m=$(awk "BEGIN{print ${mem%KiB}/1024}");; *) m=0;; esac
    echo "$(date +%s),$cpu,$m" >> "$OUT"
  done
) &
SAMPLER=$!
docker compose run --rm k6 run --summary-export "/results/k6_stress_${TAG}_cpu.json" /scripts/stress_test.js || true
kill $SAMPLER 2>/dev/null
echo "Listo: $OUT ($(($(wc -l < "$OUT") - 1)) muestras)"
