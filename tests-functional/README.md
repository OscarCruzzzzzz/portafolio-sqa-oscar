# Dimensión 2 · Arnés de pruebas funcionales

| Nivel | Dónde | Casos | Resultado |
|---|---|---|---|
| Unitarias, caja blanca | [`pruebas_rust/sqa_formulas_dimensions.rs`](pruebas_rust/sqa_formulas_dimensions.rs) | 31 | 31/31 ✔ |
| Integración / contrato (Rust, en proceso) | [`pruebas_rust/sqa_http_api.rs`](pruebas_rust/sqa_http_api.rs) | 18 | 18/18 ✔ |
| Integración / contrato (Postman + Newman) | `postman/trama_sqa.postman_collection.json` | 24 solicitudes, 85 aserciones | 85/85 ✔ |
| Smoke test | `smoke_test.sh` | 4 verificaciones | 4/4 ✔ |
| Suite previa del repositorio (regresión) | `tests/*.rs` | 122 (+1 ignorado) | 122/122 ✔ con el reloj fijo · **121/122 sin él** (F-TEST-1) |

**Cobertura de líneas** (cargo-tarpaulin, motor LLVM, todo el arnés):

| Archivo | Cubiertas / totales | % |
|---|---|---|
| `shared/formulas/adjusted_jaccard.rs` | 42/42 | 100 % |
| `shared/formulas/normalize_weighted_score.rs` | 10/10 | 100 % |
| `shared/formulas/date_utils.rs` | 11/11 | 100 % |
| `elo/rule.rs` · `elo/decay.rs` | 19/19 · 6/6 | 100 % |
| `dimensions/behavior.rs` · `eros.rs` | 52/52 · 30/30 | 100 % |
| `dimensions/academic.rs` | 73/74 | 98.6 % (la línea que falta es la rama infactible F-MANT-2) |
| `dimensions/personal.rs` | 91/94 | 96.8 % (el `panic!` sin rasgos) |
| `dimensions/intent.rs` | 72/79 | 91.1 % (log de `error_threshold`) |
| `dimensions/vector.rs` | 39/49 | 79.6 % (`masked`/`masked_distance`, aún sin uso) |
| `http/mod.rs` | 101/122 | 82.8 % (arranque del servidor y errores internos) |
| **Total del alcance + capa HTTP** | **546/588** | **92.9 %** |

El reporte HTML está en `cobertura/tarpaulin-report.html`.

**Archivos de prueba.** `pruebas_rust/` contiene los dos archivos de pruebas
automatizadas y el helper `common_mod.rs` (en el SUT es `tests/common/mod.rs`).
En el repositorio de Trama viven en `tests/` y se agregan con el parche
`0002` de `../tests-performance/parches-sut/`.

## Cómo se diseñaron los casos

**Caja blanca (caminos independientes).** Para cada una de las 3 funciones con
mayor V(G) hay un caso por camino del conjunto básico. La tabla de
correspondencia camino → caso está en `../metrics-static/complejidad_mccabe.md`.
Además se cubren `f_exact`, `f_fuzzy` y `normalize_weighted_score`, cuyas ramas
de división entre cero tienen su propio caso.

**Análisis de valores frontera:**

| Variable | Valores probados | Por qué |
|---|---|---|
| `likes_sent` (cold-start de `vector::build`) | 11, **50** | 50 es el umbral exacto (`< 50`) |
| `semester` | 0, 1, 6, 12, 13 | clamp `[1/12, 1]` de la dimensión 20 |
| Δ semestre (afinidad académica) | 5, **6**, 11 | `decay_range = 6`: a partir de ahí aplica `floor` |
| Tamaños de conjunto | 0 (ambos), 0 (uno), 4/5/6, 22 | divisiones entre cero y `min(1.0)` |
| α, β del Jaccard | α ∈ {0, 1}; β ∈ {0, 0.5, 1} | extremos de la mezcla exacto/difuso |
| Elo para ν_elo | 600, 1500, 2400, ±f64::MAX | rango [0.5, 1.5] |
| `limit` (API) | 0, **1**, **100**, 101, -1, abc | rango válido 1..=100 |
| `user_id` (API) | 0, 1, 999999, 4294967295 (u32::MAX), 4294967296, abc, 1.5 | límites del tipo u32 |
| `semester` (API) | 0, **1**, **12**, 13, 300 | 300 desborda u8 y debe dar 400, no 500 |

**Caja negra (contrato de la API).** La colección de Postman se agrupa en
Smoke, Autenticación, Matches y Estudiantes. Tiene:

- aserciones de estado HTTP **200, 201, 400, 401 y 404**; la prueba en Rust
  cubre además 405;
- **validación de esquema JSON** (`pm.response.to.have.jsonSchema`) con tres
  esquemas guardados en variables de la colección: respuesta de matches, error y
  health;
- **encadenamiento de variables dinámicas**: `token` (bearer) en todas las
  solicitudes protegidas. `S-01` genera `newId` en un *pre-request script*, crea
  al estudiante, y `S-02` consulta ese mismo id. `M-01` guarda
  `bestCandidate` y `M-02` lo consulta;
- oráculos de negocio: orden descendente por score, que un usuario no aparezca
  como su propio match, que cada dimensión esté en [0, 1] y que las respuestas
  de error no filtren detalles internos.

## Cómo ejecutar

```bash
# Desde la raíz del repo, con los parches aplicados
make test                                            # suite completa con reloj fijo
TRAMA_NOW_OVERRIDE=2026-05-11T17:43:24Z cargo test --test sqa_formulas_dimensions
TRAMA_NOW_OVERRIDE=2026-05-11T17:43:24Z cargo test --features http-api --test sqa_http_api

# Servidor + smoke + Postman
TRAMA_API_TOKEN=sqa-token cargo run --release --features http-api -- http &
./auditoria-sqa/tests-functional/smoke_test.sh
npx newman run auditoria-sqa/tests-functional/postman/trama_sqa.postman_collection.json

# Cobertura
cargo install cargo-tarpaulin
TRAMA_NOW_OVERRIDE=2026-05-11T17:43:24Z cargo tarpaulin --features http-api --engine llvm \
  --include-files 'src/dimensions/*' 'src/elo/*' 'src/shared/formulas/*' 'src/http/*' --out Html
```

Evidencia de ejecución: `postman/newman_salida.txt`, `postman/newman_reporte.html`,
`postman/newman_resultado.json`, `resultado_smoke.txt` y
`resultado_cargo_test.txt`.
