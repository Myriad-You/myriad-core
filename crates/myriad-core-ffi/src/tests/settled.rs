//! What going over a private talk answered, made into what is kept, through
//! the C entry point: every case in `crates/conformance/v1/settled`, as
//! another platform runs them, and one stretch carried from its answers to
//! what is kept with nothing but these calls.
//!
//! The inputs are written by hand (made-up memories), and the answers were
//! worked out from the site's rules apart from this code, as they came in
//! here (`MYRIAD_CONFORMANCE_BLESS=1 cargo test -p myriad-core-ffi settled`
//! writes them again after a deliberate change).

use std::path::PathBuf;

use serde_json::{Value, json};

use super::{ffi, ok};
use crate::{STATUS_BAD_INPUT, STATUS_OK};

pub(super) const TESTED: &[&str] = &[
    "settled.alike",
    "settled.already",
    "settled.asked_again",
    "settled.given",
    "settled.items",
    "settled.leave_out",
    "settled.put_together",
    "settled.quotes",
    "settled.words",
];

#[test]
fn every_settled_case_answers_through_the_c_entry_point() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../conformance/v1/settled");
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
            format!("{}.json", call.strip_prefix("settled.").unwrap())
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

fn settled(lasting: Value, asked: Value, left: Value) -> Value {
    json!({
        "settled": { "lasting": lasting, "tookBack": [], "unkeptReplaces": 0 },
        "said": [],
        "putOnto": [],
        "asked": asked,
        "left": left,
        "letGo": [],
        "doubted": [],
        "dropped": {
            "rawLasting": 0, "emptyOrTooLong": 0, "badEvidence": 0, "changedLanguage": 0,
            "outsideOnly": 0, "letGo": 0, "overLimit": 0, "saidDropped": 0, "putOntoDropped": 0,
        },
    })
}

fn fact(fact: &str, evidence: &str, from: usize) -> Value {
    json!({
        "fact": fact, "evidence": evidence, "from": [from], "concepts": [], "whenFor": [],
        "topic": "nowhere", "standing": {}, "replaces": [],
    })
}

/// A stretch gone over, as an end with only these calls has it: what one
/// call gives goes into the next as it is. Of what the second answer adds,
/// what they asked in the first not to have kept is left out; one she had
/// said another way is not kept twice.
#[test]
fn a_stretch_is_carried_from_its_answers_to_what_is_kept() {
    let said = ["我搬到上海了", "体重的事以后别记", "我六十公斤，在学琴"];
    let lines: Vec<Value> = (said.iter().enumerate())
        .map(|(n, text)| {
            let words = ok("settled.words", json!({ "text": text }))["words"].clone();
            json!({ "message": n.to_string(), "theirs": true, "text": words, "at": n })
        })
        .collect();
    let parts: Vec<Value> = (said.iter().enumerate())
        .map(|(n, text)| json!({ "line": n, "who": "them", "text": text }))
        .collect();
    let first = settled(
        json!([fact("现在住在上海", said[0], 0)]),
        json!([{ "fact": "别记体重", "evidence": said[1], "said": 1, "replaces": [] }]),
        json!([2]),
    );
    let shown = ok(
        "settled.asked_again",
        json!({ "asked": [], "newly": first["asked"] }),
    );
    assert_eq!(shown["asked"], json!(["别记体重"]));
    let again = settled(
        json!([
            fact("体重六十公斤", "我六十公斤", 2),
            fact("在学琴", "在学琴", 2)
        ]),
        json!([]),
        json!([]),
    );
    let items = ok("settled.items", json!({ "settled": again }));
    assert_eq!(items["items"], json!(["体重六十公斤", "在学琴"]));
    let again = ok(
        "settled.leave_out",
        json!({ "settled": again, "places": [0] }),
    );
    assert_eq!(again["facts"], 1);
    let together = ok(
        "settled.put_together",
        json!({ "first": first, "again": again["settled"], "gone": [] }),
    );
    assert_eq!(together["settled"]["left"], json!([]));
    let given = ok(
        "settled.given",
        json!({ "settled": together["settled"], "lines": lines, "parts": parts, "offered": [] }),
    );
    assert_eq!(given["letGo"], json!([1]));
    assert_eq!(given["asked"][0]["fact"], "别记体重");
    let updates = given["updates"].as_array().unwrap();
    let facts: Vec<&Value> = updates.iter().map(|update| &update["fact"]).collect();
    assert_eq!(facts, ["现在住在上海", "在学琴"]);

    let new: Vec<Value> = (updates.iter())
        .map(|update| json!({ "fact": update["fact"], "concepts": update["concepts"] }))
        .collect();
    let alike = ok(
        "settled.alike",
        json!({ "updates": new, "unshown": [{ "text": "住在上海" }, { "text": "养了猫" }] }),
    );
    assert_eq!(
        alike["pairs"],
        json!([{ "update": 0, "known": "住在上海" }])
    );
    let changes: Vec<Value> = (updates.iter())
        .map(|update| json!({ "fact": update["fact"], "supersedes": update["supersedes"] }))
        .collect();
    let left = ok(
        "settled.already",
        json!({
            "updates": changes,
            "pairs": alike["pairs"],
            "answer": r#"{"pairs": [{"i": 0, "verdict": "same", "together": null}]}"#,
            "goingOver": true,
            "had": [{ "text": "住在上海", "forGood": true }],
        }),
    );
    assert_eq!(
        left,
        json!({
            "updates": [{ "of": 1, "fact": "在学琴", "supersedes": [] }],
            "whatSheHad": false,
        })
    );
}

/// What comes in is what people said: a refusal quotes none of it.
#[test]
fn a_refusal_quotes_nothing_that_was_said() {
    let secret = "我不能吃花生";
    let mut odd = settled(json!([fact(secret, secret, 0)]), json!([]), json!([]));
    odd["settled"]["lasting"][0]["topic"] = json!(secret);
    let one = settled(json!([fact(secret, secret, 0)]), json!([]), json!([]));
    for (call, input) in [
        ("settled.items", json!({ "settled": odd })),
        (
            "settled.leave_out",
            json!({ "settled": one, "places": [secret] }),
        ),
        (
            "settled.given",
            json!({
                "settled": one,
                "lines": [{ "message": "1", "theirs": true, "text": secret, "at": 0 }],
                "parts": [{ "line": 0, "who": secret, "text": secret }],
                "offered": [],
            }),
        ),
        (
            "settled.already",
            json!({
                "updates": [{ "fact": secret }],
                "pairs": [{ "update": 1, "known": secret }],
                "answer": secret,
                "goingOver": true,
                "had": [],
            }),
        ),
        ("settled.words", json!({ "text": [secret] })),
    ] {
        let (status, out) = ffi(call, &input);
        assert_eq!(status, STATUS_BAD_INPUT, "{call}");
        assert!(!out.to_string().contains("花生"), "{call}: {out}");
    }
}
