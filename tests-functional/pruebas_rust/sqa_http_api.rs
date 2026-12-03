//! Pruebas de integración / contrato de la API REST (caja negra, en proceso).
//! Requiere `--features http-api`. Los mismos casos existen en la colección
//! Postman (`tests-functional/postman/`), que se ejecuta contra el binario.
#![cfg(feature = "http-api")]

mod common;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use matching_service::http::{AppState, router};
use matching_service::shared::repositories::student_repository;
use serde_json::Value;
use tower::ServiceExt;

const TOKEN: &str = "sqa-test-token";

fn app() -> Router {
    common::init_config();
    router(AppState::new(TOKEN))
}

async fn call(req: Request<Body>) -> (StatusCode, axum::http::HeaderMap, Value) {
    let resp = app().oneshot(req).await.expect("router responde");
    let status = resp.status();
    let headers = resp.headers().clone();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, headers, json)
}

fn get(uri: &str, token: Option<&str>) -> Request<Body> {
    let mut b = Request::get(uri);
    if let Some(t) = token {
        b = b.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    b.body(Body::empty()).unwrap()
}

fn post_json(uri: &str, token: Option<&str>, body: String) -> Request<Body> {
    let mut b = Request::post(uri).header(header::CONTENT_TYPE, "application/json");
    if let Some(t) = token {
        b = b.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    b.body(Body::from(body)).unwrap()
}

fn student_json(id: u32, patch: impl FnOnce(&mut Value)) -> String {
    common::init_config();
    let base = &student_repository::load()[0];
    let mut v = serde_json::to_value(base).unwrap();
    v["id"] = id.into();
    v["display_name"] = format!("SQA {id}").into();
    patch(&mut v);
    v.to_string()
}

fn assert_error_body(json: &Value, code: &str) {
    assert_eq!(json["error"], code, "cuerpo: {json}");
    assert!(json["message"].is_string());
}

// ── /health ──────────────────────────────────────────────────────────────────

#[tokio::test]
async fn it01_health_200_publico_con_esquema() {
    let (st, _, j) = call(get("/health", None)).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(j["status"], "ok");
    assert!(j["users"].as_u64().unwrap() >= 1000);
    assert!(j["version"].is_string());
}

// ── autenticación (401) ──────────────────────────────────────────────────────

#[tokio::test]
async fn it02_sin_token_401_con_www_authenticate() {
    let (st, h, j) = call(get("/api/v1/matches/1", None)).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    assert_eq!(h[header::WWW_AUTHENTICATE], "Bearer");
    assert_error_body(&j, "unauthorized");
}

#[tokio::test]
async fn it03_token_incorrecto_401() {
    let (st, _, _) = call(get("/api/v1/matches/1", Some("otro"))).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn it04_esquema_basic_401() {
    let req = Request::get("/api/v1/matches/1")
        .header(header::AUTHORIZATION, format!("Basic {TOKEN}"))
        .body(Body::empty())
        .unwrap();
    assert_eq!(call(req).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn it05_post_sin_token_401_antes_de_validar() {
    let (st, _, _) = call(post_json("/api/v1/students", None, "{}".into())).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn it06_token_vacio_en_servidor_rechaza_todo() {
    common::init_config();
    let app = router(AppState::new(""));
    let req = Request::get("/api/v1/matches/1")
        .header(header::AUTHORIZATION, "Bearer ")
        .body(Body::empty())
        .unwrap();
    assert_eq!(
        app.oneshot(req).await.unwrap().status(),
        StatusCode::UNAUTHORIZED
    );
}

// ── GET /api/v1/matches/{id} ─────────────────────────────────────────────────

#[tokio::test]
async fn it07_matches_200_esquema_y_orden() {
    let (st, _, j) = call(get("/api/v1/matches/1?limit=5", Some(TOKEN))).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(j["user_id"], 1);
    assert!(j["cold_start"].is_boolean());
    let top = j["top_general"].as_array().unwrap();
    assert!(!top.is_empty() && top.len() <= 5);
    let scores: Vec<f64> = top
        .iter()
        .map(|c| c["general_score"].as_f64().unwrap())
        .collect();
    assert!(scores.windows(2).all(|w| w[0] >= w[1]), "orden descendente");
    for c in top {
        assert_ne!(c["candidate_id"], 1, "un usuario no es su propio match");
        for k in ["s_acad", "s_pers", "s_int", "s_behav"] {
            let v = c["breakdown"][k].as_f64().unwrap();
            assert!((0.0..=1.0).contains(&v), "{k}={v}");
        }
    }
    for dim in ["academic", "personal", "intent", "behavior", "eros"] {
        assert!(j["top_by_dimension"][dim].is_array());
    }
}

#[tokio::test]
async fn it08_limit_frontera_inferior_1() {
    let (st, _, j) = call(get("/api/v1/matches/1?limit=1", Some(TOKEN))).await;
    assert_eq!(st, StatusCode::OK);
    assert!(j["top_general"].as_array().unwrap().len() <= 1);
}

#[tokio::test]
async fn it09_limit_frontera_superior_100() {
    let (st, _, j) = call(get("/api/v1/matches/1?limit=100", Some(TOKEN))).await;
    assert_eq!(st, StatusCode::OK);
    assert!(j["top_general"].as_array().unwrap().len() <= 100);
}

#[tokio::test]
async fn it10_limit_fuera_de_rango_400() {
    for q in ["0", "101", "-1", "abc"] {
        let (st, _, j) = call(get(&format!("/api/v1/matches/1?limit={q}"), Some(TOKEN))).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "limit={q}");
        assert_error_body(&j, "bad_request");
    }
}

#[tokio::test]
async fn it11_id_no_numerico_cero_o_desbordado_400() {
    for id in ["abc", "0", "-5", "4294967296", "1.5"] {
        let (st, _, j) = call(get(&format!("/api/v1/matches/{id}"), Some(TOKEN))).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "id={id}");
        assert_error_body(&j, "bad_request");
    }
}

#[tokio::test]
async fn it12_id_inexistente_y_frontera_u32_max_404() {
    for id in ["999999", "4294967295"] {
        let (st, _, j) = call(get(&format!("/api/v1/matches/{id}"), Some(TOKEN))).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "id={id}");
        assert_error_body(&j, "not_found");
    }
}

// ── POST /api/v1/students ────────────────────────────────────────────────────

#[tokio::test]
async fn it13_post_201_location_y_encadenamiento_con_get() {
    let id = 910_001;
    let (st, h, j) = call(post_json(
        "/api/v1/students",
        Some(TOKEN),
        student_json(id, |_| {}),
    ))
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(h[header::LOCATION], format!("/api/v1/matches/{id}"));
    assert_eq!(j["user_id"], id);

    // Encadenamiento: el recurso creado ya se puede consultar.
    let (st2, _, j2) = call(get(&format!("/api/v1/matches/{id}?limit=3"), Some(TOKEN))).await;
    assert_eq!(st2, StatusCode::OK);
    assert_eq!(j2["user_id"], id);
}

#[tokio::test]
async fn it14_post_json_mal_formado_400() {
    let (st, _, j) = call(post_json(
        "/api/v1/students",
        Some(TOKEN),
        "{no es json".into(),
    ))
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    assert_error_body(&j, "bad_request");
}

#[tokio::test]
async fn it15_post_campo_obligatorio_faltante_400() {
    let body = student_json(910_002, |v| {
        v.as_object_mut().unwrap().remove("modalities");
    });
    let (st, _, _) = call(post_json("/api/v1/students", Some(TOKEN), body)).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn it16_post_reglas_de_negocio_400() {
    let max = matching_service::config::config().academic.max_semester;
    let casos: Vec<(&str, String)> = vec![
        ("id 0", student_json(0, |_| {})),
        (
            "nombre vacío",
            student_json(910_003, |v| v["display_name"] = "   ".into()),
        ),
        (
            "semestre 0",
            student_json(910_004, |v| v["semester"] = 0.into()),
        ),
        (
            "semestre max+1",
            student_json(910_005, |v| v["semester"] = (max + 1).into()),
        ),
        (
            "sin modalidades",
            student_json(910_006, |v| v["modalities"] = serde_json::json!([])),
        ),
        (
            "semestre > u8",
            student_json(910_007, |v| v["semester"] = 300.into()),
        ),
    ];
    for (caso, body) in casos {
        let (st, _, j) = call(post_json("/api/v1/students", Some(TOKEN), body)).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{caso}");
        assert_error_body(&j, "bad_request");
    }
}

#[tokio::test]
async fn it17_post_fronteras_validas_de_semestre_201() {
    let max = matching_service::config::config().academic.max_semester;
    for (i, sem) in [1u8, max].into_iter().enumerate() {
        let body = student_json(910_010 + i as u32, |v| v["semester"] = sem.into());
        let (st, _, _) = call(post_json("/api/v1/students", Some(TOKEN), body)).await;
        assert_eq!(st, StatusCode::CREATED, "semestre {sem}");
    }
}

#[tokio::test]
async fn it18_ruta_inexistente_404_y_metodo_no_permitido_405() {
    assert_eq!(
        call(get("/api/v1/nada", Some(TOKEN))).await.0,
        StatusCode::NOT_FOUND
    );
    let req = Request::delete("/api/v1/matches/1")
        .body(Body::empty())
        .unwrap();
    assert_eq!(call(req).await.0, StatusCode::METHOD_NOT_ALLOWED);
}
