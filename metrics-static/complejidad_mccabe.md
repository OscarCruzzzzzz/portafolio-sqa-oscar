# Complejidad ciclomática de McCabe: cálculo formal

Se eligieron las tres funciones con mayor V(G) del alcance (`dimensions/`,
`elo/` y `shared/formulas/`) según lizard y rust-code-analysis. Para cada una
se construyó el grafo de flujo (nodos = bloques de sentencias, aristas =
transferencias de control) y se calculó:

- **V(G) = E − N + 2P**, con P = 1 componente conexa (una función)
- **V(G) = P + 1**, con P = nodos predicado

Convenciones:

- Un `for` es un nodo predicado (¿quedan elementos?).
- `a && b` usado como **valor** (asignado a una variable) aporta un solo
  predicado: el corto circuito sobre `a`. El resultado de `b` se asigna y no
  bifurca.
- Los closures que se pasan a `.any()`, `.filter()` o `.map()` se tratan como
  llamadas (un nodo). Por eso rust-code-analysis da números un poco mayores.

---

## 1. `dimensions::vector::build`: V(G) = 7

Archivo `src/dimensions/vector.rs`, líneas 30–140. Construye el vector
v_u ∈ ℝ⁶⁴ de un estudiante para la búsqueda ANN.

```rust
pub fn build(student: &Student) -> Option<[f64; 64]> {
    let interaction = interaction_repository::get_or_default(student.id); // (1)
    if interaction.likes_last_30d.likes_sent < 50 {                         // (1) P1
        return None;                                                        // (2)
    }
    let mut v = [0.0_f64; 64]; let now = ...;                               // (3)
    for (i, _modality) in ELO_MODALITY_ORDER.iter().enumerate() {           // (4) P2
        let r = if i == 11 {                                                // (5) P3
            (1500.0 + likes_received * 4.0).min(2400.0)                     // (6)
        } else { 1500.0 };                                                  // (7)
        v[i] = eta(r);                                                      // (8)
    }
    v[20] = ...; v[21] = ...; v[25] = ...; v[26] = ...; v[28] = ...;        // (9)
    v[36] = ...; let active_sports = ...; v[40] = ...;
    v[41] = if student.sports.iter().any(|s| s.frequency >= Competitive)   // (9) P4
            { 1.0 }                                                         // (10)
            else { 0.0 };                                                   // (11)
    v[42] = ...;                                                            // (12)
    for (i, modality) in INTENT_MODALITY_ORDER.iter().enumerate() {         // (12) P5
        v[44 + i] = if student.modalities.iter().any(|m| m == modality)    // (13) P6
                    { 1.0 }                                                 // (14)
                    else { 0.0 };                                           // (15)
    }                                                                       // (16)
    v[56..=61] = ...;                                                       // (17)
    Some(v)
}                                                                           // (18) salida
```

```mermaid
flowchart TD
    n1(("1: P1 likes_sent < 50?")) -->|sí| n2["2: return None"]
    n1 -->|no| n3["3: v = 0, now"]
    n2 --> n18(("18: salida"))
    n3 --> n4(("4: P2 ¿quedan modalidades Elo?"))
    n4 -->|sí| n5(("5: P3 i == 11?"))
    n4 -->|no| n9(("9: dims 20–40; P4 ¿deporte competitivo?"))
    n5 -->|sí| n6["6: r = Elo proxy eros"]
    n5 -->|no| n7["7: r = 1500"]
    n6 --> n8["8: v[i] = η(r)"]
    n7 --> n8
    n8 --> n4
    n9 -->|sí| n10["10: v41 = 1"]
    n9 -->|no| n11["11: v41 = 0"]
    n10 --> n12(("12: v42; P5 ¿quedan modalidades de intención?"))
    n11 --> n12
    n12 -->|sí| n13(("13: P6 ¿el estudiante la tiene?"))
    n12 -->|no| n17["17: dims conductuales; Some(v)"]
    n13 -->|sí| n14["14: 1.0"]
    n13 -->|no| n15["15: 0.0"]
    n14 --> n16["16: v[44+i] = ..."]
    n15 --> n16
    n16 --> n12
    n17 --> n18
```

**Conteo:** N = 18 nodos; E = 23 aristas
(1→2, 1→3, 2→18, 3→4, 4→5, 4→9, 5→6, 5→7, 6→8, 7→8, 8→4, 9→10, 9→11, 10→12,
11→12, 12→13, 12→17, 13→14, 13→15, 14→16, 15→16, 16→12, 17→18).

- V(G) = E − N + 2 = 23 − 18 + 2 = **7**
- V(G) = P + 1 = 6 + 1 = **7** (P1…P6)
- Regiones del grafo plano: 6 interiores + 1 exterior = **7**

**Conjunto básico de caminos y casos de prueba**
(`tests/sqa_formulas_dimensions.rs`):

| Camino | Recorrido | Caso | Dato |
|---|---|---|---|
| C1 | 1-2-18 | `vb1_cold_start_devuelve_none` | usuario 1 (11 likes enviados) |
| C2 | línea base: 1-3-4-5-7-8-4-9-11-12-13-15-16-12-17-18 | `vb5_sin_deportes_dim41_vale_0` | usuario 56 sin deportes |
| C3 | C2 con P3 = sí (5-6-8) | `vb3_bucle_elo_rama_i_11_usa_likes_recibidos` | v[11] = η(1528) |
| C4 | C2 con P4 = sí (9-10-12) | `vb4_con_deporte_competitivo_dim41_vale_1` | 1 deporte competitivo |
| C5 | C2 con P6 = sí (13-14-16) | `vb6_y_vb7_one_hot_de_modalidades` | modalidades = [study] |
| C6, C7 | salida de cada bucle (4-9, 12-17) | `vb2_frontera_50_interacciones_ya_no_es_cold_start` | usuario 56: likes = 50, frontera exacta |

Nota: los caminos que no entran a un bucle (cero iteraciones) son
**infactibles**, porque los arreglos de modalidades tienen 12 elementos fijos.
Por eso C6 y C7 se cubren con la salida normal del bucle.

Valores frontera adicionales: `vb_fronteras_de_semestre` (0, 1, 6, 12, 13) y
`vb_fronteras_de_conteos` (4/5/6 intereses de investigación, 0 y 22 franjas de
horario).

---

## 2. `shared::formulas::adjusted_jaccard::pair_hierarchy`: V(G) = 5

Similitud jerárquica entre dos elementos de un catálogo. Esta función está en el
bucle O(|A|·|B|) más caliente del servicio (ver la sección 5 del reporte).

```rust
fn pair_hierarchy(a: &str, b: &str, catalog: &Catalog, hier: JaccardHierarchy) -> f64 {
    if a == b { return 1.0; }                                                    // (1) P1 → (2)
    let (Some(ea), Some(eb)) = (catalog.parameters.get(a),
                                catalog.parameters.get(b)) else { return 0.0; }; // (3) P2 → (4)
    if ea.subsets.iter().any(|s| eb.subsets.contains(s)) { hier.w_subset }      // (5) P3 → (6)
    else if ea.sets.iter().any(|s| eb.sets.contains(s)) { hier.w_set }         // (7) P4 → (8)
    else { 0.0 }                                                                 // (9)
}                                                                                // (10)
```

```mermaid
flowchart TD
    n1(("1: P1 a == b?")) -->|sí| n2["2: 1.0"]
    n1 -->|no| n3(("3: P2 ¿ambos en el catálogo?"))
    n3 -->|no| n4["4: 0.0"]
    n3 -->|sí| n5(("5: P3 ¿subset común?"))
    n5 -->|sí| n6["6: w_subset"]
    n5 -->|no| n7(("7: P4 ¿set común?"))
    n7 -->|sí| n8["8: w_set"]
    n7 -->|no| n9["9: 0.0"]
    n2 --> n10(("10: salida"))
    n4 --> n10
    n6 --> n10
    n8 --> n10
    n9 --> n10
```

N = 10; E = 13 → V(G) = 13 − 10 + 2 = **5** = P + 1 = 4 + 1.

| Camino | Recorrido | Caso |
|---|---|---|
| C1 | 1-2-10 | `ph1_mismo_nombre_devuelve_1` |
| C2 | 1-3-4-10 | `ph2_elemento_fuera_del_catalogo_devuelve_0` (en ambos órdenes) |
| C3 | 1-3-5-6-10 | `ph3_subconjunto_compartido_da_w_subset` |
| C4 | 1-3-5-7-8-10 | `ph4_solo_conjunto_compartido_da_w_set` |
| C5 | 1-3-5-7-9-10 | `ph5_nada_compartido_da_0` |

La optimización del commit 0003 cambia los parámetros: ahora recibe `ea` y `eb`
ya resueltos. El grafo es el mismo y V(G) sigue siendo 5.

---

## 3. `dimensions::academic::process`: V(G) = 4

```rust
pub fn process(student1: &Student, student2: &Student) -> f64 {
    let cfg = ...; let hier = ...; let catalogs = ...;                      // (1)
    let both_study = student1.modalities.contains("study")                  // (1) P1
        && student2.modalities.contains("study");                           // (2)  [si P1 = falso → (4) both_study = false]
    let factors = [...]; let academic_score = normalize_weighted_score(..); // (5)
    if academic_score < cfg.outlier_low { debug!(...) }                     // (5) P2 → (6)
    else if academic_score > cfg.outlier_high { debug!(...) }               // (7) P3 → (8)
    academic_score                                                          // (9)
}
```

```mermaid
flowchart TD
    n1(("1: P1 ¿s1 tiene study?")) -->|sí| n2["2: both_study = s2 tiene study"]
    n1 -->|no| n4["4: both_study = false"]
    n2 --> n5(("5: score; P2 score < outlier_low?"))
    n4 --> n5
    n5 -->|sí| n6["6: debug bajo"]
    n5 -->|no| n7(("7: P3 score > outlier_high?"))
    n7 -->|sí| n8["8: debug alto"]
    n7 -->|no| n9(("9: return score"))
    n6 --> n9
    n8 --> n9
```

N = 8; E = 10 → V(G) = 10 − 8 + 2 = **4** = P + 1 = 3 + 1.

| Camino | Recorrido | Caso | Resultado |
|---|---|---|---|
| C1 | 1-4-5-7-9 | `ap6_primer_estudiante_sin_study_corta_el_and` | ✔ |
| C2 | 1-2-5-7-9 | `ap2_sin_study_en_ambos_excluye_horario`, `ap3_…`, `ap4_…` | ✔ |
| C3 | 1-2-5-6-9 | `ap7_minimo_teorico_coincide_con_outlier_low` | **Infactible** (F-MANT-2) |
| C4 | 1-2-5-7-8-9 | `ap1_mismo_estudiante_con_study_activa_los_5_factores` | ✔ (score 0.975 > 0.9) |

**Hallazgo F-MANT-2: el camino C3 no se puede ejecutar.** El score académico
mínimo es

  min = w_semester · floor / Σw = 0.10 · 0.1 / 1.0 = 0.01

porque la afinidad de semestre nunca baja de `floor`. `outlier_low` vale
exactamente 0.01 y la comparación es estricta (`<`), así que la rama del log
de "outlier bajo" es código muerto. El test `ap7` construye el peor caso (sin
habilidades, sin investigación, carrera y área desconocidas, 11 semestres de
diferencia y horarios disjuntos) y confirma que el score es igual a 0.01.

Este es justamente el tipo de defecto que encuentra el análisis de caminos
básicos: tratar de escribir el caso para C3 demostró que el camino es
imposible.
