//! What a turn brings to mind, through the C entry point: every case in the
//! shared conformance files (`crates/conformance/v1/memory`), as another
//! platform runs them. The calls are said again through the crates in
//! `recall.rs` and `prompts.rs`; these are the inputs and answers every end
//! is held to.
//!
//! The inputs are written by hand and the answers by the core
//! (`MYRIAD_CONFORMANCE_BLESS=1 cargo test -p myriad-core-ffi memory_cases`
//! writes them again after a deliberate change). A number that is not whole
//! is compared to within [`CLOSE`] of its size, not bit for bit:
//! `memory.rank_marked` goes through the platform's `exp`, `ln` and `powf`
//! (`myriad_agent_rules::memory::strength`, `association`), which differ in
//! the last bit between platforms, and `memory.standing_out` sums in the
//! order of a `HashMap`. Everything else (which rows, in what order, every
//! text and name) is compared as it is.

use std::path::PathBuf;

use serde_json::{Value, json};

use super::ffi;
use crate::{STATUS_BAD_INPUT, STATUS_OK};

/// The calls with cases here, in the files' order. Each is in the `TESTED`
/// of the file that says it again through its crate.
const CASES_OF: &[&str] = &[
    "memory.as_read",
    "memory.ends_compare",
    "memory.ends_seen",
    "memory.ends_take_in",
    "memory.meaning_for",
    "memory.rank_marked",
    "memory.standing_out",
    "remembering.share",
];

/// How far apart two numbers that are not whole may be, of their size.
const CLOSE: f64 = 1e-12;

/// Whether an answer is the one written down: the same shape, names, texts
/// and whole numbers; other numbers within [`CLOSE`].
fn alike(got: &Value, want: &Value) -> bool {
    match (got, want) {
        (Value::Number(got), Value::Number(want)) => {
            if got == want {
                return true;
            }
            // A whole number is never close to another.
            if (got.is_i64() || got.is_u64()) && (want.is_i64() || want.is_u64()) {
                return false;
            }
            match (got.as_f64(), want.as_f64()) {
                (Some(got), Some(want)) => {
                    (got - want).abs() <= CLOSE * got.abs().max(want.abs()).max(1.0)
                }
                _ => false,
            }
        }
        (Value::Array(got), Value::Array(want)) => {
            got.len() == want.len() && got.iter().zip(want).all(|(got, want)| alike(got, want))
        }
        (Value::Object(got), Value::Object(want)) => {
            got.len() == want.len()
                && got
                    .iter()
                    .all(|(key, got)| want.get(key).is_some_and(|want| alike(got, want)))
        }
        _ => got == want,
    }
}

#[test]
fn every_memory_case_answers_through_the_c_entry_point() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../conformance/v1/memory");
    let bless = std::env::var_os("MYRIAD_CONFORMANCE_BLESS").is_some();
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    files.sort();
    let mut calls = Vec::new();
    for path in files {
        let mut file: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(file["version"], 1, "{}", path.display());
        let call = file["call"].as_str().unwrap().to_string();
        // A file is named for its whole call.
        assert_eq!(
            path.file_name().unwrap().to_str().unwrap(),
            format!("{call}.json")
        );
        let mut refused = 0;
        for case in file["cases"].as_array_mut().unwrap() {
            let (status, out) = ffi(&call, &case["input"]);
            let got = match status {
                STATUS_OK => out,
                STATUS_BAD_INPUT => {
                    refused += 1;
                    json!({ "error": "bad_input" })
                }
                other => panic!("{call}: status {other}: {out}"),
            };
            // The same input answers the same, to the bit, in one run.
            let (_, again) = ffi(&call, &case["input"]);
            if status == STATUS_OK && call != "memory.standing_out" {
                assert_eq!(got, again, "{call} › {}", case["name"]);
            }
            if bless {
                case["output"] = got;
                continue;
            }
            assert!(
                alike(&got, &case["output"]),
                "{} › {}\n  got: {got}\n want: {}",
                path.display(),
                case["name"],
                case["output"]
            );
        }
        // Each call has cases it answers and at least one it refuses.
        assert!(refused >= 1, "{call}: no refused case");
        assert!(
            file["cases"].as_array().unwrap().len() > refused,
            "{call}: no answered case"
        );
        if bless {
            let mut written = serde_json::to_string_pretty(&file).unwrap();
            written.push('\n');
            std::fs::write(&path, written).unwrap();
        }
        calls.push(call);
    }
    assert_eq!(calls, CASES_OF);
}

#[test]
fn a_number_is_alike_only_when_close() {
    assert!(alike(&json!(0.1 + 0.2), &json!(0.30000000000000004)));
    assert!(alike(&json!(0.1 + 0.2), &json!(0.3)));
    assert!(!alike(&json!(0.3001), &json!(0.3)));
    assert!(!alike(&json!(3), &json!(4)));
    assert!(alike(&json!(3), &json!(3)));
    assert!(!alike(&json!({ "a": 1 }), &json!({ "a": 1, "b": 2 })));
    assert!(!alike(&json!([1, 2]), &json!([2, 1])));
    assert!(!alike(&json!("1"), &json!(1)));
}
