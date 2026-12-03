# Dimensión 3 · Eficiencia de desempeño y observabilidad

## Infraestructura

```
 k6 ──(K6_OUT=influxdb)──▶ InfluxDB 1.8 (BD k6) ◀── Telegraf (CPU/mem del contenedor trama-sut)
  │                              │
  └──── HTTP + Bearer ──▶ trama-sut (1 vCPU, 512 MB)        Grafana 10.4 :3300
                                 └───────────────────────▶ dashboard "Trama SQA" (provisionado)
```

| Archivo | Para qué |
|---|---|
| `docker-compose.yml` | SUT, InfluxDB, Telegraf, Grafana y k6 (perfil `tools`) |
| `Dockerfile.sut` | Compila el servicio con `--features http-api` y arranca `http` |
| `k6/common.js` | Transacción del perfil operativo, umbrales y `setup()` con health-check |
| `k6/load_test.js` | Prueba de carga: 30 s → 15 VUs, 2 min de meseta, 15 s de bajada |
| `k6/stress_test.js` | Escalones de 20, 40, 60, 80, 100 y 150 VUs, hasta el quiebre |
| `grafana/` | Datasource y dashboard: VUs, req/s, P50/P95, errores, P95 por endpoint, CPU y memoria del SUT |
| `telegraf/telegraf.conf` | Plugin `docker` filtrado al contenedor `trama-sut` |
| `run_all.sh` | Levanta todo y corre carga + estrés con `--summary-export` |
| `loadgen_python.py` | Réplica del mismo perfil en Python, usada en el entorno sin Docker |
| `medir_cpu.sh` | Estrés + muestreo de CPU y memoria con `docker stats` |
| `results/` | Datos crudos antes/después, `analizar.py`, `graficar.py`, `graficar_cpu.py` y las gráficas |
| `capturas/` | Capturas del dashboard de Grafana, antes y después |

## Perfil operativo

- 90 % `GET /api/v1/matches/{id}?limit=10` con un id aleatorio entre 1 y 1000,
  y 10 % `POST /api/v1/students` (alta o actualización con id aleatorio).
- Think time T = 1 s. Timeout del cliente: 5 s (después de eso cuenta como
  error, igual que una app móvil que se rinde).
- **Umbrales:** `http_req_duration p(95) < 500 ms` y `http_req_failed < 1 %`.
- El SUT se limitó a **1 vCPU**: el generador de carga no compite con el SUT y
  los resultados se pueden repetir en cualquier equipo.

## Cómo se corrió (MacBook + colima)

```bash
cd ~/Trama_Matching_Service
bash auditoria-sqa/tests-performance/parches-sut/aplicar.sh
git switch --detach HEAD~1                       # "antes" (sin el commit perf)
cd auditoria-sqa/tests-performance && bash run_all.sh antes
docker compose down
cd ~/Trama_Matching_Service && git switch sqa-auditoria
cd auditoria-sqa/tests-performance && bash run_all.sh despues
# CPU y memoria (docker stats), una corrida de estrés por versión:
bash medir_cpu.sh antes   # en HEAD~1
bash medir_cpu.sh despues # en sqa-auditoria
```

Grafana se publica en **`http://localhost:3300`**, porque el 3000 suele estar
ocupado por otros proyectos. El SUT se publica en el 18080.

**Problemas encontrados con colima y su solución:**
- El reenvío de puertos devolvía respuestas vacías: `colima start --port-forwarder ssh`.
  Además, `run_all.sh` verifica la salud del SUT desde dentro del contenedor.
- Telegraf no puede leer `/var/run/docker.sock` (corre como usuario sin
  privilegios). `run_all.sh` le pasa el GID del socket (`group_add`), pero en
  colima no fue suficiente, así que CPU y memoria se midieron con `medir_cpu.sh`.

## Resultados (k6)

| Archivo | Contenido |
|---|---|
| `results/k6_load_antes.json`, `k6_load_despues.json` | Resumen de k6 de la prueba de carga |
| `results/k6_stress_antes.json`, `k6_stress_despues.json` | Resumen de k6 de la prueba de estrés |
| `results/k6_stress_*_cpu.json` + `cpu_*.csv` | Segunda corrida de estrés con CPU y memoria |
| `results/grafica_cpu_antes_despues.png` | VUs programados, CPU y memoria (`graficar_cpu.py`) |
| `capturas/*.png` | Dashboard de Grafana antes y después |
| `results/load_*.json`, `stress_*.json`, `grafica_carga/estres_*` | Medición complementaria en Linux (`loadgen_python.py`) |

## Reproducir las gráficas y los números del reporte

```bash
cd results
python3 analizar.py load_before.json load_after.json stress_before.json stress_after.json
python3 graficar.py        # genera grafica_carga_antes_despues.png y grafica_estres_antes_despues.png
```

Cada `*.json` guarda todas las peticiones (tipo, status, latencia y segundo de
la prueba) y la línea de tiempo de VUs.
