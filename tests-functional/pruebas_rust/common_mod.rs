// Module-wide allow: estos helpers se consumen desde cada `tests/<flujo>.rs`
// vía `mod common;`. Cargo solo compila los símbolos que cada archivo
// integration test usa, así que algunos quedan sin uso por archivo y
// generan dead-code falsos positivos. El allow vive solo aquí.
#![allow(dead_code)]

//! Shared fixtures for integration tests.
//!
//! Cada `tests/<archivo>.rs` lo trae con `mod common;`. La convención
//! `tests/common/mod.rs` (no `tests/common.rs`) excluye este archivo del
//! descubrimiento automático de tests por parte de Cargo.

use matching_service::matching::matrix::{MatrixUser, UserMatrix};
use matching_service::matching::pipeline::MatchOptions;
use matching_service::shared::repositories::student_repository;
use matching_service::shared::structures::student::{Gender, Student};
use matching_service::{config, init_logger};
use std::fs;
use std::sync::atomic::{AtomicU32, Ordering};

/// Idempotent config init. The underlying `OnceLock` makes repeat calls safe
/// across multi-threaded test runs.
pub fn init_config() {
    init_logger();
    config::init();
}

/// Fresh `UserMatrix` from the JSON mocks. Bypasses the singleton
/// `matching::matrix::matrix()` to avoid races between parallel tests.
pub fn fresh_matrix() -> UserMatrix {
    init_config();
    UserMatrix::bootstrap_from_mocks()
}

/// Unique path under `target/test_data/<prefix>_<pid>_<n>.bin`. The
/// directory is created on demand. Combine `process::id()` with an atomic
/// counter so paths never collide between test threads.
pub fn unique_test_path(prefix: &str) -> String {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = "target/test_data";
    fs::create_dir_all(dir).expect("create target/test_data");
    format!("{dir}/{prefix}_{}_{n}.bin", std::process::id())
}

/// Best-effort cleanup of a test artifact. Ignores `NotFound` so
/// `cleanup_test_path` is safe to call from cleanup paths.
pub fn cleanup_test_path(path: &str) {
    let _ = fs::remove_file(path);
}

/// `MatchOptions` with conservative defaults, suitable for asserts that
/// care about ordering and coverage rather than throughput.
pub fn default_match_options() -> MatchOptions {
    MatchOptions {
        elo_window: 200,
        top_k_general: 5,
        top_k_per_dimension: 3,
        min_general_score: 0.0,
    }
}

/// First id present in `by_modality_active[modality_idx]`. Most tests want
/// "any user with this modality" without caring which one.
pub fn first_id_in_modality(matrix: &UserMatrix, modality_idx: usize) -> Option<u32> {
    matrix.modality_active_ids(modality_idx).first().copied()
}

/// `first_id_in_modality` resolved to the owned `MatrixUser`.
pub fn first_user_with_modality(matrix: &UserMatrix, modality_idx: usize) -> Option<&MatrixUser> {
    let id = first_id_in_modality(matrix, modality_idx)?;
    matrix.get(id)
}

/// Convenience: id of the first student in the mock fixture. Useful when a
/// test only needs "any valid user" to drive the pipeline.
pub fn default_student_id() -> u32 {
    init_config();
    student_repository::load()[0].id
}

/// Clone an existing student and reassign its id. Avoids hand-rolling all
/// the required fields of `Student`. Used by upsert/ingest tests that need
/// a synthetic user not present in the mock.
pub fn make_synthetic_student(base: &Student, new_id: u32) -> Student {
    let mut s = base.clone();
    s.id = new_id;
    s
}

/// Mutate a `Student` in place to ensure `eros` is in `modalities`. Used by
/// scoring tests that exercise the eros branch deterministically.
pub fn mutate_for_eros_pair(s: &mut Student) {
    let eros = "eros".to_string();
    if !s.modalities.iter().any(|m| m == &eros) {
        s.modalities.push(eros);
    }
}

/// Mutate a `Student`'s gender. Used by gender-boost tests that need a
/// specific opposite-gender pair.
pub fn mutate_gender(s: &mut Student, g: Gender) {
    s.gender = g;
}
