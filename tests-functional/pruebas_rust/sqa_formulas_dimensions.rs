//! Pruebas de caja blanca del portafolio SQA (alcance: `shared/formulas`,
//! `dimensions`). Cada prueba indica el camino independiente o el valor
//! frontera que cubre; los grafos de flujo están en
//! `metrics-static/complejidad_mccabe.md`.
//!
//! Funciones bajo prueba (las de mayor V(G) del alcance):
//!   - `dimensions::vector::build`            V(G) = 7  → casos VB-1..VB-7
//!   - `adjusted_jaccard::pair_hierarchy`     V(G) = 5  → casos PH-1..PH-5
//!     (privada: se ejercita a través de `jaccard` con β = 0)
//!   - `dimensions::academic::process`        V(G) = 4  → casos AP-1..AP-6
//!
//! Además: `f_exact`, `f_fuzzy`, `normalize_weighted_score`, `eros::nu_elo`.

mod common;

use std::collections::HashSet;

use matching_service::config::config;
use matching_service::dimensions::modalities::INTENT_MODALITY_ORDER;
use matching_service::dimensions::{academic, eros, vector};
use matching_service::shared::formulas::adjusted_jaccard::{JaccardHierarchy, jaccard, to_set};
use matching_service::shared::formulas::normalize_weighted_score::normalize_weighted_score;
use matching_service::shared::repositories::student_repository;
use matching_service::shared::structures::default_catalog::Catalog;
use matching_service::shared::structures::student::{SportEntry, SportFrequency, Student};

const EPS: f64 = 1e-12;

const HIER: JaccardHierarchy = JaccardHierarchy {
    w_subset: 0.7,
    w_set: 0.4,
};

/// Catálogo mínimo: `rust` y `c++` comparten subconjunto; `rust` y `python`
/// solo comparten conjunto; `piano` no comparte nada; `cobol` no existe.
fn catalog() -> Catalog {
    serde_json::from_str(
        r#"{
          "sets": {}, "subsets": {},
          "parameters": {
            "rust":   {"sets": ["prog"],  "subsets": ["systems"],   "coordinates": []},
            "c++":    {"sets": ["prog"],  "subsets": ["systems"],   "coordinates": []},
            "python": {"sets": ["prog"],  "subsets": ["scripting"], "coordinates": []},
            "piano":  {"sets": ["music"], "subsets": ["keys"],      "coordinates": []}
          }
        }"#,
    )
    .expect("catálogo de prueba válido")
}

fn set(items: &[&str]) -> HashSet<String> {
    items.iter().map(|s| s.to_string()).collect()
}

/// `jaccard` con β = 0 devuelve solo f_fuzzy. Con un elemento por lado y
/// a ≠ b, |A ∪ B| = 2, así que el resultado es pair_hierarchy(a, b) / 2.
fn fuzzy_pair(a: &str, b: &str) -> f64 {
    jaccard(&set(&[a]), &set(&[b]), &catalog(), 0.0, 0.0, HIER)
}

// ── pair_hierarchy: 5 caminos independientes ─────────────────────────────────

#[test]
fn ph1_mismo_nombre_devuelve_1() {
    // Camino 1: a == b → 1.0 (|A ∪ B| = 1)
    assert!((fuzzy_pair("rust", "rust") - 1.0).abs() < EPS);
}

#[test]
fn ph2_elemento_fuera_del_catalogo_devuelve_0() {
    // Camino 2: let-else falla (cobol no está en el catálogo) → 0.0
    assert!(fuzzy_pair("rust", "cobol").abs() < EPS);
    assert!(fuzzy_pair("cobol", "rust").abs() < EPS);
}

#[test]
fn ph3_subconjunto_compartido_da_w_subset() {
    // Camino 3: comparten subset → w_subset
    assert!((fuzzy_pair("rust", "c++") - HIER.w_subset / 2.0).abs() < EPS);
}

#[test]
fn ph4_solo_conjunto_compartido_da_w_set() {
    // Camino 4: no comparten subset pero sí set → w_set
    assert!((fuzzy_pair("rust", "python") - HIER.w_set / 2.0).abs() < EPS);
}

#[test]
fn ph5_nada_compartido_da_0() {
    // Camino 5: ninguna coincidencia jerárquica → 0.0
    assert!(fuzzy_pair("rust", "piano").abs() < EPS);
}

// ── f_exact / f_fuzzy / β: fronteras ─────────────────────────────────────────

#[test]
fn fe_conjuntos_vacios_devuelven_0_sin_dividir_entre_cero() {
    // Frontera: |A| = |B| = 0 → denominador 0 en f_exact y unión 0 en f_fuzzy.
    let r = jaccard(&set(&[]), &set(&[]), &catalog(), 0.3, 0.5, HIER);
    assert_eq!(r, 0.0);
    assert!(!r.is_nan());
}

#[test]
fn fe_un_conjunto_vacio_devuelve_0() {
    let r = jaccard(&set(&["rust"]), &set(&[]), &catalog(), 0.3, 0.5, HIER);
    assert_eq!(r, 0.0);
}

#[test]
fn fe_alpha_en_sus_extremos() {
    // A = {rust, python}, B = {rust}: |A∩B| = 1, min = 1, diferencia = 1.
    // α = 0 → 1 / 1 = 1.0 ; α = 1 → 1 / 2 = 0.5
    let a = set(&["rust", "python"]);
    let b = set(&["rust"]);
    let cat = catalog();
    assert!((jaccard(&a, &b, &cat, 0.0, 1.0, HIER) - 1.0).abs() < EPS);
    assert!((jaccard(&a, &b, &cat, 1.0, 1.0, HIER) - 0.5).abs() < EPS);
}

#[test]
fn fe_beta_1_ignora_el_componente_difuso() {
    // β = 1: rust vs c++ son distintos (exacto 0) aunque compartan subset.
    let r = jaccard(&set(&["rust"]), &set(&["c++"]), &catalog(), 0.3, 1.0, HIER);
    assert_eq!(r, 0.0);
}

#[test]
fn fe_beta_0_5_mezcla_exacto_y_difuso() {
    // exacto = 0, difuso = 0.7 / 2 → 0.5 · 0.35 = 0.175
    let r = jaccard(&set(&["rust"]), &set(&["c++"]), &catalog(), 0.3, 0.5, HIER);
    assert!((r - 0.175).abs() < EPS);
}

#[test]
fn fe_jaccard_en_rango_en_ambos_sentidos() {
    let a = set(&["rust", "python", "piano"]);
    let b = set(&["c++", "cobol"]);
    let cat = catalog();
    let ab = jaccard(&a, &b, &cat, 0.3, 0.4, HIER);
    let ba = jaccard(&b, &a, &cat, 0.3, 0.4, HIER);
    // Rango válido en ambos sentidos (la asimetría se documenta en F-ASIM-1).
    assert!((0.0..=1.0).contains(&ab) && (0.0..=1.0).contains(&ba));
}

#[test]
fn to_set_normaliza_espacios_y_mayusculas() {
    let s = to_set(&[
        "  Rust ".to_string(),
        "RUST".to_string(),
        "Python".to_string(),
    ]);
    assert_eq!(s, set(&["rust", "python"]));
}

#[test]
fn nws_sin_factores_activos_devuelve_0() {
    // Camino active_weight == 0 → 0.0 (evita 0/0)
    assert_eq!(
        normalize_weighted_score(&[(0.9, 0.5, false), (0.1, 0.5, false)]),
        0.0
    );
    assert_eq!(normalize_weighted_score(&[]), 0.0);
}

#[test]
fn nws_normaliza_por_el_peso_activo() {
    // (1·0.2 + 0·0.3) / 0.5 = 0.4 ; el factor inactivo no cuenta
    let r = normalize_weighted_score(&[(1.0, 0.2, true), (0.0, 0.3, true), (1.0, 9.0, false)]);
    assert!((r - 0.4).abs() < EPS);
}

#[test]
fn nu_elo_respeta_su_rango_en_los_extremos() {
    assert!((eros::nu_elo(1500.0) - 1.0).abs() < EPS);
    assert!(eros::nu_elo(600.0) > 0.5 && eros::nu_elo(600.0) < 1.0);
    assert!(eros::nu_elo(2400.0) > 1.0 && eros::nu_elo(2400.0) < 1.5);
    assert!(eros::nu_elo(f64::MAX) <= 1.5);
    assert!(eros::nu_elo(f64::MIN) >= 0.5);
}

// ── vector::build: 7 caminos ─────────────────────────────────────────────────

fn student(id: u32) -> Student {
    common::init_config();
    student_repository::load()
        .iter()
        .find(|s| s.id == id)
        .cloned()
        .unwrap_or_else(|| panic!("student {id} no está en el fixture"))
}

/// Usuario 56: likes_sent = 50 exactamente (frontera del cold-start).
const WARM_ID: u32 = 56;
/// Usuario 1: likes_sent = 11 (< 50).
const COLD_ID: u32 = 1;

#[test]
fn vb1_cold_start_devuelve_none() {
    assert!(vector::build(&student(COLD_ID)).is_none());
}

#[test]
fn vb2_frontera_50_interacciones_ya_no_es_cold_start() {
    let v = vector::build(&student(WARM_ID)).expect("50 likes_sent ⇒ Some");
    assert_eq!(v.len(), 64);
    assert!(v.iter().all(|x| x.is_finite() && (0.0..=1.0).contains(x)));
}

#[test]
fn vb3_bucle_elo_rama_i_11_usa_likes_recibidos() {
    // likes_received del usuario 56 = 7 → R = 1500 + 28
    let v = vector::build(&student(WARM_ID)).unwrap();
    assert!((v[0] - 0.5).abs() < EPS, "modalidades ≠ eros usan R = 1500");
    assert!((v[11] - eros::eta(1528.0)).abs() < EPS);
    let mean: f64 = v[0..12].iter().sum::<f64>() / 12.0;
    assert!(
        (v[61] - mean).abs() < EPS,
        "dim 61 = promedio del bloque Elo"
    );
}

#[test]
fn vb4_con_deporte_competitivo_dim41_vale_1() {
    let mut s = student(WARM_ID);
    s.sports = vec![SportEntry {
        sport: "Fútbol".into(),
        frequency: SportFrequency::Competitive,
    }];
    let v = vector::build(&s).unwrap();
    assert_eq!(v[41], 1.0);
    assert!((v[40] - 0.2).abs() < EPS, "1 deporte activo / 5");
}

#[test]
fn vb5_sin_deportes_dim41_vale_0() {
    let mut s = student(WARM_ID);
    s.sports.clear();
    let v = vector::build(&s).unwrap();
    assert_eq!(v[41], 0.0);
    assert_eq!(v[40], 0.0);
}

#[test]
fn vb6_y_vb7_one_hot_de_modalidades() {
    let mut s = student(WARM_ID);
    s.modalities = vec!["study".into()];
    let v = vector::build(&s).unwrap();
    for (i, m) in INTENT_MODALITY_ORDER.iter().enumerate() {
        let expected = if *m == "study" { 1.0 } else { 0.0 };
        assert_eq!(v[44 + i], expected, "dim {} ({m})", 44 + i);
    }
}

#[test]
fn vb_fronteras_de_semestre() {
    let mut s = student(WARM_ID);
    for (sem, esperado) in [
        (0u8, 1.0 / 12.0),
        (1, 1.0 / 12.0),
        (6, 0.5),
        (12, 1.0),
        (13, 1.0),
    ] {
        s.semester = sem;
        let v = vector::build(&s).unwrap();
        assert!((v[20] - esperado).abs() < EPS, "semestre {sem}: {}", v[20]);
    }
}

#[test]
fn vb_fronteras_de_conteos() {
    let mut s = student(WARM_ID);
    s.research_interests = (0..4).map(|i| format!("r{i}")).collect();
    assert!((vector::build(&s).unwrap()[21] - 0.8).abs() < EPS);
    s.research_interests = (0..5).map(|i| format!("r{i}")).collect();
    assert_eq!(vector::build(&s).unwrap()[21], 1.0);
    s.research_interests = (0..6).map(|i| format!("r{i}")).collect();
    assert_eq!(vector::build(&s).unwrap()[21], 1.0);
    s.available_days = (0..22).map(|i| format!("d{i}")).collect();
    assert_eq!(vector::build(&s).unwrap()[25], 1.0);
    s.available_days.clear();
    assert_eq!(vector::build(&s).unwrap()[25], 0.0);
}

// ── academic::process ────────────────────────────────────────────────────────

fn with_study(mut s: Student, study: bool) -> Student {
    s.modalities.retain(|m| m != "study");
    if study {
        s.modalities.push("study".into());
    }
    s
}

#[test]
fn ap1_mismo_estudiante_con_study_activa_los_5_factores() {
    // Todos los factores valen 1 salvo carrera (same_major_affinity).
    let a = with_study(student(COLD_ID), true);
    let cfg = &config().academic;
    let esperado = (cfg.weight_major * cfg.same_major_affinity
        + cfg.weight_semester
        + cfg.weight_skills
        + cfg.weight_research
        + cfg.weight_schedule)
        / (cfg.weight_major
            + cfg.weight_semester
            + cfg.weight_skills
            + cfg.weight_research
            + cfg.weight_schedule);
    let r = academic::process(&a, &a.clone());
    assert!((r - esperado).abs() < 1e-9, "{r} vs {esperado}");
    assert!(
        r > cfg.outlier_high,
        "este caso recorre la rama outlier_high"
    );
}

#[test]
fn ap2_sin_study_en_ambos_excluye_horario() {
    let a = with_study(student(COLD_ID), true);
    let b = with_study(a.clone(), false);
    let cfg = &config().academic;
    let esperado = (cfg.weight_major * cfg.same_major_affinity
        + cfg.weight_semester
        + cfg.weight_skills
        + cfg.weight_research)
        / (cfg.weight_major + cfg.weight_semester + cfg.weight_skills + cfg.weight_research);
    let r = academic::process(&a, &b);
    assert!((r - esperado).abs() < 1e-9, "{r} vs {esperado}");
}

#[test]
fn ap3_frontera_de_decaimiento_por_semestre() {
    // Δsem = decay_range (6) ⇒ afinidad de semestre = floor (0.1).
    // Δsem = 5 ⇒ 1 − 5/6. La diferencia se ve en el promedio ponderado.
    let cfg = &config().academic;
    let mut a = with_study(student(COLD_ID), true);
    a.semester = 1;
    let base = academic::process(&a, &a.clone());
    let w_total = cfg.weight_major
        + cfg.weight_semester
        + cfg.weight_skills
        + cfg.weight_research
        + cfg.weight_schedule;
    for (delta, afinidad) in [(5u8, 1.0 - 5.0 / 6.0), (6, cfg.floor), (11, cfg.floor)] {
        let mut b = a.clone();
        b.semester = 1 + delta;
        let r = academic::process(&a, &b);
        let esperado = base - cfg.weight_semester * (1.0 - afinidad) / w_total;
        assert!((r - esperado).abs() < 1e-9, "Δ={delta}: {r} vs {esperado}");
    }
}

#[test]
fn ap4_sin_horarios_declarados_el_horario_vale_0() {
    let cfg = &config().academic;
    let a = with_study(student(COLD_ID), true);
    let mut b = a.clone();
    b.available_days.clear();
    let w_total = cfg.weight_major
        + cfg.weight_semester
        + cfg.weight_skills
        + cfg.weight_research
        + cfg.weight_schedule;
    let base = academic::process(&a, &a.clone());
    let r = academic::process(&a, &b);
    assert!((r - (base - cfg.weight_schedule / w_total)).abs() < 1e-9);
}

#[test]
fn ap5_resultado_en_rango_en_el_fixture() {
    common::init_config();
    let st = student_repository::load();
    for i in (0..st.len()).step_by(97) {
        for j in (0..st.len()).step_by(89) {
            let ab = academic::process(&st[i], &st[j]);
            assert!((0.0..=1.0).contains(&ab), "({i},{j}) → {ab}");
        }
    }
}

/// Prueba de caracterización del hallazgo F-ASIM-1: f_fuzzy suma solo sobre
/// los elementos de A, así que S(A,B) ≠ S(B,A). Si alguien corrige la fórmula
/// para hacerla simétrica, esta prueba falla y hay que actualizar el reporte.
#[test]
fn hallazgo_f_asim_1_f_fuzzy_no_es_simetrico() {
    let a = set(&["rust", "python", "piano"]);
    let b = set(&["c++"]);
    let cat = catalog();
    // A→B: (0.7 + 0.4 + 0) / 4 = 0.275 ; B→A: max(0.7, 0.4, 0) / 4 = 0.175
    let ab = jaccard(&a, &b, &cat, 0.0, 0.0, HIER);
    let ba = jaccard(&b, &a, &cat, 0.0, 0.0, HIER);
    assert!(
        (ab - 0.275).abs() < EPS && (ba - 0.175).abs() < EPS,
        "{ab} {ba}"
    );
}

/// Camino B1: el primer estudiante NO tiene `study` (corto circuito del `&&`).
#[test]
fn ap6_primer_estudiante_sin_study_corta_el_and() {
    let a = with_study(student(COLD_ID), true);
    let b = with_study(a.clone(), false);
    // process(b, a): evalúa solo la primera condición del &&.
    let r1 = academic::process(&b, &a);
    let r2 = academic::process(&a, &b);
    assert!(
        (r1 - r2).abs() < 1e-9,
        "mismo resultado sin importar qué lado corta"
    );
}

/// Camino B3 (rama `outlier_low`): es INALCANZABLE con la configuración actual.
/// El mínimo teórico del score académico es w_sem · floor / Σw = 0.10 · 0.1 / 1.0
/// = 0.01, que no es estrictamente menor que outlier_low = 0.01 (hallazgo F-MANT-2).
#[test]
fn ap7_minimo_teorico_coincide_con_outlier_low() {
    let cfg = &config().academic;
    let mut a = with_study(student(COLD_ID), true);
    a.semester = 1;
    a.skills.clear();
    a.research_interests.clear();
    let mut b = a.clone();
    b.semester = 12;
    b.major = "ZZZ-INEXISTENTE".into();
    b.area = "ZZZ".into();
    b.available_days = vec!["slot_que_nadie_tiene".into()];
    let r = academic::process(&a, &b);
    let minimo = cfg.weight_semester * cfg.floor
        / (cfg.weight_major
            + cfg.weight_semester
            + cfg.weight_skills
            + cfg.weight_research
            + cfg.weight_schedule);
    assert!((r - minimo).abs() < 1e-12, "{r} vs {minimo}");
    assert!(
        r >= cfg.outlier_low,
        "la rama `< outlier_low` no se puede ejecutar"
    );
}
