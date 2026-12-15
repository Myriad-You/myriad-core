//! What a turn brings of what she keeps, through the C entry point: every
//! case in the shared conformance files (`crates/conformance/v1/recall`),
//! as another platform runs them: one memory row as a line
//! (`memory.as_known`), what comes to mind of her nodes (`recall.compose`)
//! and how much of it (`recall.budget`). The calls are said again through
//! the crate in `known.rs` and `recall_compose.rs`; these are the inputs and
//! answers every end is held to.
//!
//! The inputs are written by hand (made-up memories, none real) and the
//! answers by the core (`MYRIAD_CONFORMANCE_BLESS=1 cargo test -p
//! myriad-core-ffi recall_cases` writes them again after a deliberate
//! change). No answer here carries a number that is not whole, so every
//! answer is compared as it is.

use std::path::PathBuf;

use serde_json::{Value, json};

use super::ffi;
use crate::{STATUS_BAD_INPUT, STATUS_OK};

/// The calls with cases here, in the files' order.
const CASES_OF: &[&str] = &["memory.as_known", "recall.budget", "recall.compose"];

#[test]
fn every_recall_case_answers_through_the_c_entry_point() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../conformance/v1/recall");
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
        let mut names = Vec::new();
        for case in file["cases"].as_array_mut().unwrap() {
            let name = case["name"].as_str().unwrap().to_string();
            assert!(!names.contains(&name), "{call}: two cases named {name}");
            names.push(name);
            let (status, out) = ffi(&call, &case["input"]);
            let got = match status {
                STATUS_OK => out,
                STATUS_BAD_INPUT => {
                    refused += 1;
                    json!({ "error": "bad_input" })
                }
                other => panic!("{call}: status {other}: {out}"),
            };
            // The same input answers the same in one run.
            let (_, again) = ffi(&call, &case["input"]);
            if status == STATUS_OK {
                assert_eq!(got, again, "{call} › {}", case["name"]);
            }
            if bless {
                case["output"] = got;
                continue;
            }
            assert_eq!(got, case["output"], "{} › {}", path.display(), case["name"]);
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
