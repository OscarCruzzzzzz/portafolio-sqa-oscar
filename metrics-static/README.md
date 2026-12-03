# Dimensión 1 · Inspección estática y métricas de producto

Todo lo de esta carpeta se midió sobre el código **antes** de los cambios de la
auditoría (commit `dd92e2e` de Trama_Matching_Service), salvo donde se indique.

**Alcance:** `src/dimensions/`, `src/elo/` y `src/shared/formulas/`: las cinco
dimensiones de compatibilidad, el vector de 64 dimensiones, la regla Elo y las
fórmulas compartidas (Jaccard ajustado, normalización ponderada y fechas).
Son 16 archivos, 1337 SLOC y 56 funciones (lizard).

| Archivo | Qué contiene |
|---|---|
| `complejidad_mccabe.md` | Grafos de flujo y cálculo formal de V(G) de las 3 funciones más complejas |
| `acoplamiento_cohesion.py` / `.json` | Script propio que calcula CBO y LCOM4 por módulo, y su salida |
| `lizard_alcance.txt` | Complejidad ciclomática por función (lizard 1.26) |
| `rust_code_analysis_raw.jsonl` / `_resumen.json` | Métricas de Mozilla rust-code-analysis: ciclomática, cognitiva, Halstead e índice de mantenibilidad |
| `clippy_pedantic_alcance.txt` | 182 advertencias de `clippy::pedantic` dentro del alcance |
| `cargo_audit.txt` | Vulnerabilidades conocidas en dependencias (RustSec) |
| `jscpd_duplicacion_25tokens.txt` | Detección de código duplicado |

## 1. Complejidad ciclomática de McCabe

El detalle con los grafos está en `complejidad_mccabe.md`.

| # | Función | Nodos predicado (P) | N | E | V(G) = E − N + 2 | lizard | rust-code-analysis* |
|---|---|---|---|---|---|---|---|
| 1 | `dimensions::vector::build` | 6 | 18 | 23 | **7** | 7 | 10 |
| 2 | `adjusted_jaccard::pair_hierarchy` | 4 | 10 | 13 | **5** | 5 | 6 |
| 3 | `dimensions::academic::process` | 3 | 8 | 10 | **4** | 4 | 4 |

\* rust-code-analysis suma un punto por cada *closure* que hay dentro de la
función (`|s| ...` en `.any()` y `.filter()`). Los closures de `vector::build`
están en los cálculos de las dimensiones 40, 41 y 44–55, y el de `pair_hierarchy`
está en `.any(|s| eb.subsets.contains(s))`. El grafo de McCabe de esta auditoría
trata cada closure como una llamada (un solo nodo). Así se cuenta la función y no
los iteradores de la biblioteca estándar.

- Media del alcance: **V(G) = 1.7** (lizard). Máximo: 7. Ninguna función pasa
  de 10, el umbral recomendado por McCabe.
- La complejidad está repartida en muchas funciones pequeñas. No hay una función
  monstruo; el riesgo está en el acoplamiento (sección 2) y en la semántica de las
  fórmulas (hallazgos F-ASIM-1 y F-MANT-2).

## 2. Acoplamiento (CBO) y cohesión (LCOM4)

Rust no tiene clases. La unidad de encapsulamiento que se evaluó es el **módulo**
(un archivo `.rs` con sus funciones e `impl`). Las métricas se adaptaron así:

- **CBO** (Chidamber & Kemerer) = número de módulos del crate acoplados al
  módulo, contando los dos sentidos. Se reporta también **Ce** (los módulos que
  este usa) y **Ca** (los módulos que lo usan).
- **LCOM4** (Hitz & Montazeri) = componentes conexas del grafo de funciones del
  módulo. Dos funciones quedan unidas si una llama a la otra o si leen la misma
  sección de `config()` o el mismo `const`/`static`. Un valor de 1 indica un
  módulo cohesivo.

`python3 acoplamiento_cohesion.py <raíz-del-crate>`

| Módulo | Funciones | Ce | Ca | **CBO** | **LCOM4** | Lectura |
|---|---|---|---|---|---|---|
| `dimensions::personal` | 11 | 11 | 1 | **12** | 1 | Máximo acoplamiento: importa 5 repositorios de catálogo por separado |
| `dimensions::academic` | 7 | 9 | 1 | 10 | 1 | |
| `dimensions::intent` | 9 | 9 | 1 | 10 | 1 | |
| `dimensions::behavior` | 5 | 6 | 2 | 8 | 1 | |
| `dimensions::vector` | 3 | 6 | 1 | 7 | **3** | `build`, `masked` y `masked_distance` no comparten nada (construcción vs. búsqueda ANN) |
| `dimensions::eros` | 5 | 3 | 2 | 5 | 2 | `nu_elo` es del re-ranking y no de S_eros |
| `formulas::adjusted_jaccard` | 5 | 1 | 4 | 5 | 2 | `to_set` es utilidad de normalización |
| `formulas::normalize_weighted_score` | 1 | 0 | 5 | 5 | 1 | |
| `dimensions::modalities` | 0 | 0 | 5 | 5 | — | solo constantes |
| `elo::rule` | 6 | 0 | 3 | 3 | 4 | Biblioteca de funciones puras: un LCOM alto aquí es esperado |
| `elo::audit` | 0 | 1 | 2 | 3 | — | solo tipos |
| `formulas::date_utils` | 3 | 0 | 2 | 2 | 2 | |
| `elo::decay` | 1 | 0 | 0 | 0 | 1 | Solo lo usan las pruebas: `cron` reimplementa la misma fórmula en SQL |

Clases saturadas (*God Classes*): no hay una clase con muchas responsabilidades,
pero las tres dimensiones grandes (`personal`, `academic` e `intent`) comparten un
patrón de alto acoplamiento eferente. Cada una importa sus catálogos
directamente y duplica la estructura de "Jaccard de un campo + peso + catálogo".
Una abstracción del tipo `FactorJaccard { campo, catálogo, α, β }` bajaría su CBO
de 10–12 a 4–5.

## 3. Deuda técnica (análisis estático)

En lugar de SonarCloud se usaron cuatro herramientas propias del ecosistema
Rust, que se pueden correr en local y en CI sin cuenta externa:

| Herramienta | Resultado en el alcance |
|---|---|
| `cargo clippy` (reglas por defecto, igual que CI) | **0** advertencias |
| `cargo clippy -W clippy::pedantic` | **182** advertencias (175 después de la optimización) |
| `jscpd` (≥ 25 tokens) | 7 clones, 58 líneas (**4.35 %**) |
| `cargo audit` (RustSec, 391 dependencias) | **22** vulnerabilidades y 12 avisos (*unmaintained/yanked*) |
| Índice de mantenibilidad (rust-code-analysis, escala VS 0–100) | `personal` 20.0 y `intent` 21.4, en el límite inferior de la zona verde (≥ 20) |

**Code smells relevantes de clippy::pedantic** (de las 182, 107 son de
documentación y se omiten):

- 16 `cast_lossless` y 16 `cast_precision_loss`: conversiones `u32 as f64` y
  `usize as f64` sin `From`. No hay riesgo real con los rangos actuales, pero
  ocultan la intención.
- 5 `manual_midpoint` en `behavior.rs` y `eros.rs`: `(a + b) / 2.0` en lugar de
  `f64::midpoint`.
- 4 `used_underscore_binding` en `personal.rs`: los parámetros `_s1` y `_s2` se
  marcaron como "no usados", pero sí se usan.
- `missing_panics_doc` en `date_utils::parse_utc`: entra en pánico con una fecha
  inválida y no lo documenta.

**Duplicación (jscpd + revisión manual):**

- `elo_proxy`, es decir `(1500 + likes·4).min(2400)`, está copiado 4 veces:
  `eros.rs`, `intent.rs`, `vector.rs` y `matching/pipeline.rs`. Si cambia la
  regla, hay que cambiarla en cuatro lugares.
- `personality_pair_score` (personal) y `goal_pair_score` (intent) son el mismo
  algoritmo de "matriz de complementos simétrica" con otros nombres.
- Los cuatro `*_affinity` de `personal.rs` son el mismo bloque `jaccard(to_set(a),
  to_set(b), catálogo, α, β)`.

**Valores fijos y código muerto:**

- La rama `if academic_score < cfg.outlier_low` de `academic::process` **no se
  puede ejecutar** con la configuración actual. El mínimo teórico del score es
  w_sem·floor/Σw = 0.10·0.1/1.0 = 0.01 y la comparación es estricta (`< 0.01`).
  Lo comprueba el test `ap7_minimo_teorico_coincide_con_outlier_low` (hallazgo
  F-MANT-2).
- `personal::effective_personality_traits` hace `panic!()` sin mensaje cuando un
  estudiante no tiene rasgos. Su comentario dice "using default profile", pero no
  existe tal perfil.
- `vector::build` escribe 13 dimensiones fijas en 0.0 (PCA "fase 2").
- `elo::decay::apply_decay` no se llama en producción. El job de `cron` repite la
  fórmula en SQL ("bit-for-bit", según su comentario), así que hay dos fuentes
  de verdad para la misma regla.

**Dependencias (cargo audit):** la mayoría de las vulnerabilidades están en
crates de pruebas (`testcontainers` → `astral-tokio-tar`) o en funciones que el
servicio no usa, como la extracción de `zip`; el servicio solo escribe XLSX con
`rust_xlsxwriter`. Lo que sí impacta en producción es esto:

- `bincode` no tiene mantenimiento (RUSTSEC-2025-0141) y es el formato del
  snapshot de la matriz.
- `tokio` 1.52.3 es *unsound* en `AsyncFd` (RUSTSEC-2026-0386); se corrige con
  `cargo update -p tokio`.
- `rustls` y `h2` tienen avisos de severidad media, pero solo se usan con las
  features de Postgres y Redis.
