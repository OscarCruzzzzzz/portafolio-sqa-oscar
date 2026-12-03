# Auditoría de calidad 360° · Trama Matching Service

**Calidad de Software · Portafolio integral SQA**
Oscar Eduardo Cruz Cruz · Universidad Anáhuac Oaxaca · diciembre de 2026

Auditoría de verificación y validación del servicio de matching de Trama. Abarca
inspección estática, un arnés de pruebas funcionales y pruebas de rendimiento
con observabilidad, y cierra con un dictamen basado en ISO/IEC 25010.

| Carpeta | Contenido |
|---|---|
| [`metrics-static/`](metrics-static/) | McCabe (grafos y V(G)), CBO/LCOM4, clippy, cargo-audit, duplicación |
| [`tests-functional/`](tests-functional/) | Casos de caja blanca y caja negra, colección Postman + Newman, smoke test, cobertura |
| [`tests-performance/`](tests-performance/) | `docker-compose.yml`, scripts k6, dashboard de Grafana, capturas, resultados y gráficas; en `parches-sut/`, los 3 commits que la auditoría agrega al SUT (capa HTTP, pruebas y optimización) |

---

## 1. Sistema bajo prueba (SUT)

- **Proyecto:** Trama (tramacampus.com), una plataforma para conectar
  estudiantes universitarios. *Materia previa: Programación para Dispositivos Móviles.*
- **Componente auditado:** `Trama_Matching_Service`, commit `dd92e2e`. Es un
  crate de Rust que, para un estudiante, calcula su compatibilidad con los
  demás y devuelve un ranking.
- **Stack:** Rust 2024 y Tokio. La matriz de 1000 estudiantes vive en memoria
  (`RwLock`) y se guarda como snapshot bincode. Los catálogos están en JSON y la
  configuración en TOML. Postgres, Redis y Prometheus son opcionales y se
  activan con features.
- **Arquitectura del scoring:** cinco dimensiones (académica, personal,
  intención, conducta y *eros*), cada una como promedio ponderado de
  subfactores. La mayoría de los subfactores usa un **Jaccard ajustado
  jerárquico** (`S = β·f_exact + (1−β)·f_fuzzy`) contra catálogos de habilidades,
  hobbies, música, etc. Después se aplica un re-ranking por Elo (ν_elo).
- **Alcance de esta auditoría:** `src/dimensions/`, `src/elo/` y
  `src/shared/formulas/`, es decir, el motor de compatibilidad. Otra auditoría
  del mismo proyecto cubrió `src/matching/` (orquestación, matriz e índices);
  aquí no se repite ese análisis.

### Endpoints evaluados

El servicio original no tenía API HTTP: solo CLI (`match`, `ingest`,
`bootstrap`) y un listener de Redis Pub/Sub. El `Dockerfile` exponía el puerto
8080, pero nada escuchaba ahí. Para poder hacer pruebas de contrato y de carga
se agregó un adaptador REST delgado con axum (parche `0001`, feature
`http-api`). El adaptador no contiene lógica de negocio: delega todo en
`matching::pipeline`.

| Método | Ruta | Auth | Respuestas |
|---|---|---|---|
| GET | `/health` | pública | 200 |
| GET | `/api/v1/matches/{user_id}?limit=1..100` | Bearer | 200 · 400 · 401 · 404 |
| POST | `/api/v1/students` | Bearer | 201 (+ `Location`) · 400 · 401 |

## 2. Resultados de inspección estática

Detalle en [`metrics-static/`](metrics-static/README.md).

| Función | P | N | E | V(G) |
|---|---|---|---|---|
| `dimensions::vector::build` | 6 | 18 | 23 | **7** |
| `adjusted_jaccard::pair_hierarchy` | 4 | 10 | 13 | **5** |
| `dimensions::academic::process` | 3 | 8 | 10 | **4** |

- Alcance: 16 archivos, 1337 SLOC y 56 funciones. **V(G) medio = 1.7**; máximo 7.
- **CBO máximo = 12** (`dimensions::personal`, que importa 5 repositorios de
  catálogo por separado). `academic` e `intent` tienen CBO 10. **LCOM4 = 3** en
  `dimensions::vector`, que mezcla la construcción del vector con la búsqueda
  ANN (`masked`).
- **Deuda técnica:** 0 advertencias de clippy (reglas de CI) y **182** con
  `clippy::pedantic`. **4.35 %** de duplicación (jscpd); `elo_proxy` está
  copiado en 4 archivos. **22 vulnerabilidades** en dependencias (cargo-audit) y
  `bincode`, el formato del snapshot, sin mantenimiento. La rama `outlier_low`
  de `academic::process` es código muerto (F-MANT-2), y `elo::decay` está
  duplicado en el SQL del cron.

## 3. Resultados de pruebas funcionales

Detalle en [`tests-functional/`](tests-functional/README.md).

| Suite | Casos | Aprobados |
|---|---|---|
| Unitarias de caja blanca (caminos básicos + fronteras) | 31 | **31 (100 %)** |
| Contrato HTTP en Rust | 18 | **18 (100 %)** |
| Postman / Newman | 24 solicitudes · 85 aserciones | **85 (100 %)** |
| Smoke test | 4 | **4 (100 %)** |
| Suite previa del repositorio | 122 | **121 (99.2 %) sin cambios** → 122 al fijar el reloj (F-TEST-1) |
| **Total `cargo test`** con los parches | **171** | **171 (100 %)** |

- **Cobertura de líneas del alcance + capa HTTP: 92.9 %** (546/588,
  cargo-tarpaulin). Las fórmulas, `elo`, `behavior` y `eros` tienen 100 %.
- La colección verifica 200, 201, 400, 401 y 404, valida tres esquemas JSON y
  encadena `token`, `newId` (POST → GET) y `bestCandidate`.

## 4. Resultados de rendimiento y observabilidad

Detalle y reproducción en [`tests-performance/`](tests-performance/README.md).

**Infraestructura:** k6 → InfluxDB 1.8 → Grafana 10.4, con Docker Compose
(colima) en una MacBook. El SUT corre en un contenedor limitado a **1 vCPU y
512 MB**.
**Perfil operativo:** 90 % consultas de matches y 10 % altas de estudiantes;
think time T = 1 s; timeout del cliente de 5 s.
**Umbrales:** `p(95) < 500 ms` y `http_req_failed < 1 %`.

### 4.1 Formulación aplicada (resultados de k6)

| Fórmula | Aplicación (antes → después) |
|---|---|
| **Throughput** R = transacciones exitosas / tiempo de observación | Carga: 2080 / 162.2 s = **12.8 req/s** → 2106 / 162.6 s = **13.0 req/s**. Estrés: (6482 − 690) / 225.8 s = **25.7 req/s** → (11201 − 22) / 226.6 s = **49.3 req/s** |
| **Carga teórica** λ = N / T | Meseta: N = 15 VUs, T = 1 s → **λ = 15 req/s**. Con el tiempo de respuesta medio R̄: λ_efectiva = N / (T + R̄) = 15 / 1.034 = **14.5 req/s** (antes) y 15 / 1.021 = **14.7 req/s** (después). Integrado sobre las rampas (2137.5 VU·s) predice **2067** y **2093** peticiones; k6 midió **2080** y **2106**: **+0.6 %** de error del modelo. |
| **D** (volumen por petición) | GET `limit=10`: ≈ 4.6 kB de respuesta; POST: 1.2 kB enviados + ≈ 11.7 kB recibidos. Con la mezcla 90/10, D̄ ≈ 5.4 kB → λ·D̄ ≈ 15 × 5.4 ≈ 81 kB/s (k6 midió 127–229 kB/s en estrés): la red no es el cuello de botella |
| **P95** L95: el 95 % de las peticiones tarda ≤ L95 | Ver tablas |
| **Tasa de error** = (peticiones ≠ 2xx / total) × 100 | Estrés: 690 / 6482 = **10.64 %** → 22 / 11201 = **0.20 %** |
| **Mejora** = (inicial − optimizado) / inicial × 100 | Ver la sección 5 |

### 4.2 Prueba de carga (línea base, 15 VUs nominales)

| Métrica (k6) | Antes | Después |
|---|---|---|
| Peticiones | 2080 | 2106 |
| Throughput | 12.8 req/s | 13.0 req/s |
| Latencia media / P50 | 34.1 / 25.7 ms | 21.1 / 20.1 ms |
| **Latencia P95** | **92.6 ms** ✔ | **34.8 ms** ✔ |
| Latencia P99 / máx. | 189.7 / 300.9 ms | 53.8 / 93.6 ms |
| **Tasa de error** | **0.00 %** ✔ | **0.00 %** ✔ |

Las dos versiones cumplen los umbrales con carga nominal. Después de la mejora
la latencia es más baja y, sobre todo, más estable: el máximo baja de 301 a
94 ms.

### 4.3 Prueba de estrés (escalones 20 → 150 VUs)

| Métrica (k6) | Antes | Después |
|---|---|---|
| Peticiones atendidas | 6482 | 11201 |
| Throughput | 28.7 req/s | 49.4 req/s |
| Latencia P50 | 1195 ms | **19.4 ms** |
| Latencia P95 / P99 | 4999 / 5001 ms (pegado al timeout) | 2716 / 3784 ms |
| **Tasa de error** | **10.64 %** ✗ | **0.20 %** ✔ |
| Umbral P95 < 500 ms | ✗ | ✗ (esperado: es prueba de estrés) |
| VUs en que la CPU llega a 100 % (punto de quiebre) | **≈ 60** | **≈ 77** |
| Pico de errores en una ventana (Grafana) | ≈ 90 % | ≈ 4 % |

**Punto de quiebre.** En los dos casos el límite es el único vCPU: cuando la
CPU toca el 100 %, el throughput deja de crecer y la latencia sube por cola.
Antes ocurre con ≈ 60 VUs; la latencia llega al timeout de 5 s y aparecen
ráfagas de hasta 90 % de errores. Después, el quiebre se recorre a ≈ 77 VUs.
Con 150 VUs el sistema se degrada (P95 de 2.7 s), pero sigue respondiendo:
0.20 % de errores en toda la prueba.

### 4.4 Observabilidad: correlación tráfico ↔ recursos

Capturas del dashboard de Grafana (VUs, throughput, P50/P95, errores, P95 por
endpoint y peticiones por status):

| Antes | Después |
|---|---|
| ![antes](tests-performance/capturas/1_antes_dashboard.png) | ![después](tests-performance/capturas/3_despues_dashboard.png) |
| ![antes detalle](tests-performance/capturas/2_antes_detalle.png) | ![después detalle](tests-performance/capturas/4_despues_detalle.png) |

Los paneles de CPU y memoria de Grafana dependen de Telegraf, que no pudo leer
el socket de Docker de colima (permisos). Por eso los recursos se registraron
con `docker stats` cada ≈ 2 s durante una segunda corrida de estrés
(`medir_cpu.sh`):

![cpu](tests-performance/results/grafica_cpu_antes_despues.png)

- **CPU:** las dos versiones saturan el vCPU (100 %), pero la optimizada
  atiende **46.3 req/s contra 31.9 req/s con la misma CPU**. El costo baja de
  ≈ 31 ms a ≈ 22 ms de CPU por petición (**−31 %**). La saturación llega a los
  ~115 s (≈ 77 VUs) en vez de ~90 s (≈ 60 VUs).
- **Memoria:** crece durante toda la prueba en las dos versiones, porque cada
  `POST /students` agrega usuarios a la matriz en memoria. La versión optimizada
  termina en 249 MB contra 170 MB. Es el costo del caché de conjuntos
  normalizados más los ≈ 45 % de altas extra que logró atender: **cambia
  memoria por CPU**, un *trade-off* aceptable con el límite de 512 MB, pero que
  hay que vigilar (F-PERF-2).
- Variabilidad entre corridas: el "antes" dio 10.64 % de errores en la primera
  corrida y 4.87 % en la de `medir_cpu.sh`. La conclusión no cambia, pero los
  valores absolutos varían ±5 puntos cerca del quiebre.

**Medición complementaria** (Linux, SUT fijado a 1 núcleo con `taskset`,
generador `loadgen_python.py`): la misma tendencia, con P95 nominal de 312 → 54
ms y errores en estrés de 32.7 → 0.3 %. Las gráficas están en
`tests-performance/results/grafica_*_antes_despues.png`.

## 5. Diagnóstico del cuello de botella y refactorización

**Síntoma.** Con el vCPU al 100 %, el throughput se estanca: ≈ 29–32 req/s en la Mac
y ≈ 20 req/s en la medición complementaria de Linux, es decir,
≈ 44 ms de CPU por consulta. Hay ≈ 1000 candidatos por consulta, o sea
≈ 44 µs por candidato (el pipeline calcula las 5 dimensiones dos veces; ese
doble cálculo está fuera de este alcance y lo documenta la auditoría de
`src/matching/`). La API no espera I/O: el tiempo es cómputo puro.

**Medición de la causa raíz** (perfilador `valgrind --tool=callgrind` sobre un
micro-benchmark de las 5 dimensiones; `examples/dim_bench.rs`, parche 0002):

| Dónde se va el tiempo (instrucciones inclusivas) | % |
|---|---|
| `adjusted_jaccard::jaccard` (incluye `f_fuzzy`) | **38.2 %** |
| └ `pair_hierarchy` | **28.0 %** |
| `hash_one::<&str>` (SipHash de cadenas, en su mayoría búsquedas en catálogo) | **28.5 %** |
| `to_set` (crear `HashSet<String>` + `to_lowercase`) | **25.6 %** |

**Causas raíz** (todas dentro del alcance de esta auditoría):

1. **Búsquedas repetidas en el catálogo.** `f_fuzzy` compara todos los pares
   (a, b) y `pair_hierarchy` hacía `catalog.parameters.get(a)` y `get(b)` para
   cada combinación: 2·|A|·|B| búsquedas con hash cuando bastan |A| + |B|.
2. **Conjuntos que se reconstruyen en cada par.** Cada dimensión llamaba
   `to_set(&s.campo)` para los dos estudiantes: ≈ 20 `HashSet<String>` (y decenas de
   `String`) nuevos por par, aunque los datos no cambian entre pares ni entre
   consultas.
3. **Trabajo multiplicado por cero.** Con β = 1 (horario) el término difuso se
   calculaba completo para después multiplicarlo por 0.

**Commit de mejora** (`tests-performance/parches-sut/0003-perf-…`):

- `shared/structures/features.rs`: `NormalizedFeatures` calcula una sola vez
  por estudiante los conjuntos normalizados, en un `OnceLock` que no se
  serializa y que empieza vacío al clonar.
- `f_fuzzy` resuelve cada elemento en el catálogo una sola vez y corta el bucle
  interno cuando encuentra 1.0.
- `jaccard` no calcula `f_fuzzy` cuando β ≥ 1.

**Verificación de que el resultado no cambió:** el test dorado de
`pipeline_scoring` da el mismo valor (0.369819… con reloj fijo), los checksums
del micro-benchmark son idénticos y los 171 tests pasan.

**Mejora cuantitativa** — Mejora (%) = (inicial − optimizado) / inicial × 100:

| Métrica | Inicial | Optimizado | Mejora |
|---|---|---|---|
| Instrucciones de CPU (micro-benchmark) | 2 486 529 843 | 1 259 317 970 | **49.4 %** |
| CPU por petición con el vCPU saturado (docker stats) | ≈ 31 ms | ≈ 22 ms | **31 %** |
| P95 en carga nominal (k6) | 92.6 ms | 34.8 ms | **62.4 %** |
| P99 en carga nominal (k6) | 189.7 ms | 53.8 ms | **71.6 %** |
| Latencia media en carga nominal (k6) | 34.1 ms | 21.1 ms | **38.1 %** |
| Tasa de error en estrés (k6) | 10.64 % | 0.20 % | **98.1 %** |
| P95 en estrés (k6) | 4999 ms | 2716 ms | **45.7 %** |
| P50 en estrés (k6) | 1195 ms | 19.4 ms | **98.4 %** |
| Throughput en estrés (aumento deseado) | 28.7 req/s | 49.4 req/s | **+72.1 %** |
| VUs antes de saturar el vCPU | ≈ 60 | ≈ 77 | **+28 %** |

## 6. Hallazgos

| ID | Hallazgo | Evidencia | Severidad |
|---|---|---|---|
| F-PERF-1 | Jaccard difuso con búsquedas O(\|A\|·\|B\|) en el catálogo y conjuntos reconstruidos en cada par | callgrind; sección 5 | Alta · **corregido** (0003) |
| F-PERF-2 | La memoria crece sin límite con cada `POST /students`: la matriz en memoria no tiene tope, y el caché de la optimización suma ≈ 30 % (170 → 249 MB en 4 min de estrés) | `cpu_*.csv`; sección 4.4 | Media · abierto |
| F-REL-2 | **Sin control de admisión.** Cuando el cliente abandona (timeout), el servidor sigue procesando la petición. La cola crece sin límite y el servicio colapsa: en la medición de Linux daba 0 req/s y 100 % de errores con 150 VUs y seguía así durante la rampa de bajada; en k6 aparecen ráfagas de ≈ 90 % de timeouts | `stress_before.json` t = 170–235 s; captura `2_antes_detalle.png` | Alta · abierto |
| F-ASIM-1 | **Compatibilidad asimétrica:** `f_fuzzy` promedia solo sobre los elementos de A, así que S(A,B) ≠ S(B,A). Le pasa al 54.3 % de los pares en *académica*, al 39.9 % en *personal* y al 48.9 % en *intención* (diferencia máxima de 0.070) | `examples/asymmetry.rs`; test `hallazgo_f_asim_1_…` | Media · abierto |
| F-TEST-1 | El test dorado depende de la fecha del sistema (`Utc::now()` en `behavior` y `vector`) y **falla en `master` y en CI** desde que cambió el calendario | `resultado_cargo_test.txt` | Media · **corregido** (0002: `TRAMA_NOW_OVERRIDE` en Makefile y CI) |
| F-MANT-2 | La rama `academic_score < outlier_low` es inalcanzable: el mínimo teórico es 0.01 = umbral | test `ap7_…`; McCabe C3 | Baja · abierto |
| F-MANT-3 | Duplicación: `elo_proxy` está ×4, los pares de complementos ×2 y `apply_decay` también en SQL | jscpd + revisión | Media · abierto |
| F-REL-3 | `personal::effective_personality_traits` hace `panic!()` sin mensaje si un estudiante no tiene rasgos; su comentario promete un "default profile" que no existe | revisión; cobertura | Media · abierto |
| F-SEC-2 | Dependencias: 22 avisos de RustSec. Los que tocan producción son `bincode` sin mantenimiento y `tokio` 1.52.3 *unsound* | `cargo_audit.txt` | Media · abierto |
| F-SEC-3 | Token estático único, comparación no constante y sin límite de peticiones | `http/mod.rs` | Baja · abierto |

## 7. Matriz de calidad del producto (ISO/IEC 25010)

| Característica ISO 25010 | Evidencia / métrica en el portafolio | Resultado cuantitativo | Calificación (1 a 5) | Diagnóstico técnico |
|---|---|---|---|---|
| **Adecuación funcional** | Tasa de éxito en pruebas unitarias, de contrato y Postman; cobertura | 171/171 `cargo test`, 85/85 aserciones Newman, 4/4 smoke; cobertura 92.9 %; 1 test previo que fallaba (F-TEST-1) | **4.0** | Los resultados están en rango y son deterministas, y los errores HTTP son correctos. Le baja puntos la asimetría A↔B (F-ASIM-1): el mismo par puede salir con distinta compatibilidad según quién consulte. |
| **Eficiencia de desempeño** | Latencia P95 y throughput en perfil nominal y estrés; CPU y memoria | P95 nominal = **34.8 ms** (92.6 ms antes); 49.4 req/s en estrés con 1 vCPU; 22 ms de CPU por petición | **4.0** | Respuesta holgada bajo carga nominal tras la mejora (−62.4 % en P95, −31 % de CPU por petición). La memoria crece con cada alta (hasta 249 MB). El costo sigue siendo O(N) por consulta (cold-start revisa los 1000 usuarios), así que escala con el tamaño del campus. |
| **Fiabilidad** | Tasa de error y tolerancia a picos | Errores en estrés: **0.20 %** (10.64 % antes, con ráfagas de 90 %) | **3.0** | Ya no colapsa en el rango probado, pero sigue sin control de admisión (F-REL-2): por encima de la capacidad, los abandonos del cliente se vuelven trabajo inútil. Hay un `panic!` con datos incompletos (F-REL-3). |
| **Mantenibilidad** | V(G), CBO/LCOM4, clippy, duplicación, IM | V(G) máx. = **7** (media 1.7); CBO máx. = 12; LCOM4 máx. = 3 (sin contar `elo::rule`); 4.35 % de duplicación; 182 avisos pedantic | **3.5** | Funciones pequeñas y legibles, pero las dimensiones están muy acopladas a sus catálogos y la misma regla aparece en varios lugares. Hay ramas muertas y valores fijos. |
| **Seguridad** | Aserciones de autenticación y manejo defensivo; auditoría de dependencias | **100 % de rutas protegidas** (2/2); 401 verificado en 8 casos (5 en Rust, 3 en Postman); errores sin detalles internos; 22 avisos RustSec | **3.0** | La autenticación y los mensajes de error son correctos. Faltan un token por cliente o JWT, límite de peticiones y actualizar `tokio` y `bincode`. |

**Promedio: 3.5 / 5.**

## 8. Dictamen y conclusiones de SQA

**¿El software está listo para producción o es "suficientemente bueno"?**
Es *suficientemente bueno* (*good enough*) para un piloto en un solo campus,
con la versión optimizada y detrás de un gateway que limite la concurrencia. No
está listo para producción abierta por tres motivos:

1. No tiene control de admisión. Ante un pico, el servicio no rechaza a tiempo:
   se satura y sigue procesando peticiones abandonadas (F-REL-2).
2. La compatibilidad no es simétrica (F-ASIM-1). Es un defecto de producto, no
   de código: dos estudiantes pueden verse con distinta afinidad.
3. Tiene un `panic!` con datos incompletos y dependencias con avisos de
   seguridad.

Lo que sí está bien: con carga nominal responde en 35 ms (P95), no falla, sus
fórmulas están probadas camino por camino y la cobertura del motor es de 93 %.

**¿Qué deuda técnica y vicios de desarrollo se descubrieron?**

- **Optimizar la legibilidad y olvidar el costo.** `to_set(&s.campo)` dentro de
  cada función es claro de leer, pero se ejecutaba ~20 veces por par y
  1000 pares por consulta. Ningún test medía rendimiento, así que nadie lo vio.
- **Tests que dependen del reloj.** El mecanismo para fijar la fecha
  (`TRAMA_NOW_OVERRIDE`) existía, pero ni el Makefile ni el CI lo usaban. El test
  dorado se "recalibró" a mano tres veces en el historial de git; en realidad
  cambiaba con el calendario, no por un cambio en los datos.
- **Copiar reglas en lugar de abstraerlas:** `elo_proxy` ×4 y el decaimiento
  Elo en Rust y también en SQL.
- **Comentarios que no coinciden con el código:** "using default profile" junto
  a un `panic!()`, y un umbral `outlier_low` imposible de alcanzar.
- **Un `Dockerfile` que expone el puerto 8080 sin que nada escuche ahí.**

**¿Qué aprendizaje de arquitectura y aseguramiento de calidad se obtuvo?**

- **Medir con un perfilador antes de optimizar.** La intuición apuntaba al
  `RwLock` o a la persistencia; callgrind mostró que el 38 % estaba en una
  fórmula de similitud y otro 26 % en reconstruir conjuntos. El cambio que más impactó (−49 % de instrucciones) no
  tocó la arquitectura: solo dejó de repetir trabajo.
- **El análisis de caminos básicos también encuentra defectos.** Al intentar
  escribir el caso para cada camino de `academic::process` apareció una rama
  imposible (F-MANT-2). Al revisar la simetría de la fórmula apareció F-ASIM-1.
- **La capacidad no es lo mismo que la estabilidad.** Subir el throughput un 72 %
  movió el punto de quiebre, pero no lo eliminó. Sin control de admisión
  (límite de concurrencia, cancelación por timeout, respuesta 503 temprana),
  cualquier servicio CPU-bound colapsa cuando la demanda supera su capacidad.
- **El modelo λ = N / (T + R̄) predijo las peticiones medidas por k6 con
  0.6 % de error.** El perfil operativo de Pressman es útil para dimensionar
  antes de probar.

**Siguientes pasos recomendados:**
1. `tower::limit::ConcurrencyLimitLayer` + `TimeoutLayer` + 503 con
   `Retry-After` (F-REL-2).
2. Promediar `f_fuzzy` en ambos sentidos: (A→B + B→A)/2 (F-ASIM-1).
3. Una sola función `elo_proxy` y eliminar el `panic!`; poner tope a la matriz en memoria (F-PERF-2).
4. `cargo update -p tokio`; reemplazar `bincode` por `postcard` o `bitcode`.
5. Un benchmark de regresión de rendimiento en CI con el micro-benchmark.

---

## Cómo reproducir

Este repositorio se clona dentro del SUT como `auditoria-sqa/`:

```bash
cd Trama_Matching_Service
git clone https://github.com/OscarCruzzzzzz/portafolio-sqa-oscar auditoria-sqa
bash auditoria-sqa/tests-performance/parches-sut/aplicar.sh        # rama sqa-auditoria con los 3 commits
# Si había cambios sin commit, quedan en `git stash`. El commit 0003 toca
# academic.rs y adjusted_jaccard.rs: revísalos antes de hacer `git stash pop`.
make test                                  # 171 pruebas con reloj fijo
cargo run --release --features http-api -- http   # API en :8080 (TRAMA_API_TOKEN=sqa-token)
./auditoria-sqa/tests-functional/smoke_test.sh
npx newman run auditoria-sqa/tests-functional/postman/trama_sqa.postman_collection.json
bash auditoria-sqa/tests-performance/run_all.sh despues # k6 + InfluxDB + Grafana en :3300
bash auditoria-sqa/tests-performance/medir_cpu.sh despues # estrés + CPU/memoria con docker stats
```

**Entorno de las mediciones del reporte:** MacBook (Apple Silicon) con colima;
SUT en contenedor de 1 vCPU / 512 MB; k6, InfluxDB y Grafana en la misma VM.
Medición complementaria en Linux x86-64 con `loadgen_python.py`. Los valores
absolutos dependen del equipo; lo comparable es la diferencia antes → después
en las mismas condiciones.
