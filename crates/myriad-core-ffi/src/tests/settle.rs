//! Which lines of a private talk are gone over now, through the C entry
//! point: every case in `crates/conformance/v1/settle`, as another platform
//! runs them, and one long message carried from pass to pass with nothing
//! but these calls.
//!
//! The inputs are written by hand (a made-up talk) and the answers by the
//! core (`MYRIAD_CONFORMANCE_BLESS=1 cargo test -p myriad-core-ffi settle`
//! writes them again after a deliberate change). Every number is whole, so
//! every answer is compared as it is.

use std::path::PathBuf;

use serde_json::{Value, json};

use super::{ffi, ok};
use crate::{STATUS_BAD_INPUT, STATUS_OK};

pub(super) const TESTED: &[&str] = &[
    "settle.by_part",
    "settle.looks_from",
    "settle.pass",
    "settle.read_with",
    "settle.up_to",
];

#[test]
fn every_settle_case_answers_through_the_c_entry_point() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../conformance/v1/settle");
    let bless = std::env::var_os("MYRIAD_CONFORMANCE_BLESS").is_some();
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    files.sort();
    let mut calls = Vec::new();
    for path in files {
        let mut file: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(file["version"], 1, "{}", path.display());
        let call = file["call"].as_str().unwrap().to_string();
        assert_eq!(
            path.file_name().unwrap().to_str().unwrap(),
            format!("{}.json", call.strip_prefix("settle.").unwrap())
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
            if bless {
                case["output"] = got;
                continue;
            }
            assert_eq!(got, case["output"], "{call} › {}", case["name"]);
        }
        assert!(refused >= 1, "{call}: no refused case");
        if bless {
            let mut written = serde_json::to_string_pretty(&file).unwrap();
            written.push('\n');
            std::fs::write(&path, written).unwrap();
        }
        calls.push(call);
    }
    assert_eq!(calls, TESTED);
}

/// A stretch whose one long message no pass gets through, gone over as an
/// end with only these calls does it: looked for, cut into parts, passed
/// over, and what was read kept; every part of it once.
#[test]
fn a_long_message_is_carried_from_pass_to_pass() {
    let t0 = 1_790_000_000_000_000_i64;
    let long = "说来话长，这是其中一句。".repeat(3_000);
    let talk = [
        json!({ "message": "a-1", "theirs": true, "text": "先说一件小事", "at": t0 }),
        json!({ "message": "b-2", "theirs": true, "text": long, "at": t0 + 1_000_000 }),
        json!({ "message": "c-3", "theirs": false, "text": "嗯，我听着", "at": t0 + 2_000_000 }),
    ];
    let (mut from, mut read, mut partway) = (t0, json!([]), Value::Null);
    let mut said = String::new();
    let mut passes = 0;
    loop {
        passes += 1;
        assert!(passes < 20);
        let look = ok("settle.looks_from", json!({ "read": read, "from": from }));
        assert_eq!(
            look["atMost"],
            json!(80 + read.as_array().unwrap().len()),
            "those read do not crowd out the rest"
        );
        let lines: Vec<Value> = talk
            .iter()
            .filter(|line| line["at"].as_i64() >= look["at"].as_i64())
            .map(|line| {
                let mut line = line.clone();
                let over = read.as_array().unwrap().iter();
                line["gone"] = json!(over.clone().any(|one| one["message"] == line["message"]));
                line
            })
            .collect();
        let mut asked = json!({ "lines": lines });
        if !partway.is_null() {
            asked["partway"] = partway;
        }
        let parts: Vec<Value> = ok("settle.by_part", asked)["parts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|part| {
                let mut line = lines[part["line"].as_u64().unwrap() as usize].clone();
                line["text"] = part["text"].clone();
                line["gone"] = part["gone"].clone();
                line
            })
            .collect();
        let pass = ok("settle.pass", json!({ "lines": parts }));
        let shown = pass["from"].as_u64().unwrap() as usize..pass["to"].as_u64().unwrap() as usize;
        let mut now = Vec::new();
        for line in &parts[shown] {
            if line["gone"] == false {
                said.push_str(line["text"].as_str().unwrap());
            }
            if line["message"] != pass["partway"]["message"] {
                now.push(json!({ "at": line["at"], "message": line["message"] }));
            }
        }
        read = ok("settle.read_with", json!({ "had": read, "read": now }))["read"].clone();
        partway = pass["partway"].clone();
        match pass["rest"].as_i64() {
            Some(rest) => from = rest,
            None => break,
        }
        assert_eq!(partway["message"], "b-2");
    }
    assert!(passes >= 3);
    assert_eq!(said, format!("先说一件小事{long}嗯，我听着"));
}

/// What comes in is what people said: a refusal says which field, never
/// what was in it.
#[test]
fn a_refusal_quotes_nothing_said() {
    let mut quoted = Vec::new();
    for (call, input) in [
        (
            "settle.pass",
            json!({ "lines": [{ "message": "1", "theirs": "我住在三楼", "text": "", "at": 0 }] }),
        ),
        (
            "settle.by_part",
            json!({ "lines": [{ "message": "1", "theirs": true, "text": "", "at": "我住在三楼" }] }),
        ),
    ] {
        let (status, out) = ffi(call, &input);
        assert_eq!(status, STATUS_BAD_INPUT);
        if out.to_string().contains("三楼") {
            quoted.push(format!("{call}: {out}"));
        }
    }
    assert!(quoted.is_empty(), "{quoted:#?}");
}
