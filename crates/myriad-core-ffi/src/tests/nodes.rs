//! Her nodes: every case in the shared conformance files
//! (`crates/conformance/v2/nodes`) through the C entry point, as another
//! platform runs them. `myriad-nodes` runs the same files through the crate
//! and blesses them, so passing here is the C entry point answering byte
//! for byte as the crate does.

use std::path::PathBuf;

use myriad_persona_sync::canonical::canonical_bytes;
use serde_json::{Value, json};

use super::ffi;
use crate::{STATUS_BAD_INPUT, STATUS_OK};

pub(super) const TESTED: &[&str] = &[
    "nodes.body",
    "nodes.card_check",
    "nodes.card_id",
    "nodes.cards_fold",
    "nodes.carried_id",
    "nodes.fact_rows",
    "nodes.fold",
    "nodes.hang",
    "nodes.home_owed",
    "nodes.home_send",
    "nodes.home_take",
    "nodes.id",
    "nodes.intent_admit",
    "nodes.intent_check",
    "nodes.intent_judge_input",
    "nodes.intent_judge_read",
    "nodes.intents_due",
    "nodes.limits",
    "nodes.list",
    "nodes.look_card",
    "nodes.look_due",
    "nodes.look_input",
    "nodes.look_progress",
    "nodes.look_read",
    "nodes.look_route",
    "nodes.look_settled",
    "nodes.look_status",
    "nodes.pick",
    "nodes.place_input",
    "nodes.place_read",
    "nodes.queue",
    "nodes.range_dates",
    "nodes.repo_key",
    "nodes.resting_on",
    "nodes.retract",
    "nodes.row_id",
    "nodes.row_intent",
    "nodes.row_intent_status",
    "nodes.session_rows",
    "nodes.sore_closed",
    "nodes.sore_item",
    "nodes.sort_input",
    "nodes.sort_read",
    "nodes.sources",
    "nodes.standing_read",
    "nodes.stands_build_due",
    "nodes.stands_build_input",
    "nodes.stands_build_read",
    "nodes.stands_step_batch_input",
    "nodes.stands_step_batch_read",
    "nodes.stands_step_input",
    "nodes.stands_step_read",
    "nodes.trust_tier",
    "nodes.under_read",
    "nodes.upkeep_input",
    "nodes.upkeep_read",
    "nodes.usable_in_private",
    "nodes.view_may_change",
    "nodes.wire_send",
    "nodes.wire_take",
];

#[test]
fn every_node_case_answers_through_the_c_entry_point() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../conformance/v2/nodes");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    files.sort();
    let mut calls = std::collections::BTreeSet::new();
    let mut cases = 0;
    for path in files {
        let file: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let call = file["call"].as_str().unwrap();
        calls.insert(call.to_string());
        for case in file["cases"].as_array().unwrap() {
            let (status, out) = ffi(call, &case["input"]);
            let got = match status {
                STATUS_OK => out,
                STATUS_BAD_INPUT => {
                    // A refusal names a field or a rule, never her words.
                    let message = out["error"]["message"].as_str().unwrap_or("");
                    for word in ["sample-repo", "Users", "一段", "abc123"] {
                        assert!(!message.contains(word), "{call}: {message}");
                    }
                    json!({ "error": "bad_input" })
                }
                other => panic!("{call}: status {other}: {out}"),
            };
            assert_eq!(
                canonical_bytes(&got),
                canonical_bytes(&case["output"]),
                "{} › {}",
                path.display(),
                case["name"]
            );
            cases += 1;
        }
    }
    assert_eq!(calls.into_iter().collect::<Vec<_>>(), TESTED);
    assert!(cases >= 100, "{cases}");
}

#[test]
fn a_refused_row_is_named_by_its_field_never_by_its_value() {
    let row = json!({
        "audience": "personal:7", "author": "her", "dseq": 1, "epoch": 1,
        "hlc": "001760000000000-000000-dev_mac", "id": "n1", "kind": "node.created",
        "object": "node:25ae623559006437c416adbde717a853", "origin": "dev_mac",
        "payload": {"ref": "body:n1"}, "replicate": "shared", "version": 1,
    });
    let secret = "sensitive-synthetic-value";
    let mut origin = row.clone();
    origin["origin"] = json!(format!("{secret} x"));
    origin["hlc"] = json!(format!("001760000000000-000000-{secret} x"));
    let mut hlc_node = row.clone();
    hlc_node["hlc"] = json!(format!("001760000000000-000000-{secret}"));
    let mut subject = row.clone();
    subject["subject"] = json!(secret);
    let mut wrong_type = row.clone();
    wrong_type["object"] = json!(format!("mood:{secret}"));
    let mut cases = Vec::new();
    for (field, value) in [
        ("audience", json!(secret)),
        ("audience", json!(format!("personal:{secret}\u{7}"))),
        ("object", json!(secret)),
        ("kind", json!(secret)),
        ("id", json!(format!("{secret}\u{7}"))),
    ] {
        let mut bad = row.clone();
        bad[field] = value;
        cases.push(bad);
    }
    cases.extend([origin, hlc_node, subject, wrong_type]);
    let mut messages = Vec::new();
    for bad in cases {
        let (status, out) = ffi("nodes.fold", &json!({ "rows": [bad], "ledger": [] }));
        let message = out["error"]["message"].as_str().unwrap_or("").to_string();
        assert_eq!(status, STATUS_BAD_INPUT, "{bad}: {out}");
        assert!(!message.contains("sensitive"), "{message}");
        messages.push(message);
    }
    assert_eq!(
        messages,
        [
            "a row: its audience is not personal:, own: or group:",
            "a row: its audience is not personal:, own: or group:",
            "a row: its object is not <type>:<id>",
            "a row: its kind is not one the log holds",
            "a row: its id is not a token",
            "input does not fit the call",
            "a row: its clock's node is not its origin",
            "a row: its subject is not of its audience",
            "a row: its kind is about another type of object",
        ]
    );
}

/// The rows these hold are her words about people: a refusal says which
/// field, never what was in it.
#[test]
fn a_refused_hang_names_a_field_never_a_value() {
    let secret = "sensitive-synthetic-value";
    let row = json!({
        "row": {"id": "mem_1", "source": "us", "speaker": "agent", "content": secret},
        "audience": "personal:7", "person": "7", "zone": "Asia/Shanghai",
    });
    let with = |path: &str, value: Value| {
        let mut bad = row.clone();
        *bad.pointer_mut(path).unwrap() = value;
        ("nodes.hang", bad)
    };
    let mut extra = row.clone();
    extra["row"]["evidence"] = json!({"handle": secret});
    let mut before = row.clone();
    before["before"] = json!({"id": format!("{secret}\u{7}"), "source": "sore"});
    let cases = [
        with("/audience", json!(secret)),
        with("/audience", json!(format!("personal:{secret}\u{7}"))),
        with("/person", json!(format!("{secret} x"))),
        with("/zone", json!(secret)),
        with("/zone", json!(format!("{secret} x"))),
        with("/row/id", json!(format!("{secret}\u{7}"))),
        with("/row/source", json!(format!("{secret}\u{7}"))),
        // Evidence is the string as it is kept, not what it reads as.
        ("nodes.hang", extra),
        ("nodes.hang", before),
        (
            "nodes.sore_item",
            json!({"items": [], "memory": format!("{secret}\u{7}")}),
        ),
        (
            "nodes.sore_item",
            json!({"items": [], "follows": format!("{secret}\u{7}"), "memory": "mem_1"}),
        ),
        (
            "nodes.sore_closed",
            json!({"item": "sore-mem_0", "because": secret}),
        ),
        (
            "nodes.row_intent",
            json!({"source": secret, "content": secret}),
        ),
        ("nodes.row_intent_status", json!({"source": secret})),
    ];
    let mut messages = Vec::new();
    for (call, bad) in cases {
        let (status, out) = ffi(call, &bad);
        let message = out["error"]["message"].as_str().unwrap_or("").to_string();
        assert_eq!(status, STATUS_BAD_INPUT, "{call}: {out}");
        assert!(!message.contains("sensitive"), "{call}: {message}");
        messages.push(message);
    }
    assert_eq!(
        messages,
        [
            "audience is not personal:, own: or group:",
            "audience holds a control character",
            "a person or group id is not empty and holds no comma or space",
            "zone is not one the core knows",
            "trigger zone is an IANA name or ±hh:mm",
            "row id holds a control character",
            "row source holds a control character",
            "input does not fit the call",
            "before id holds a control character",
            "memory holds a control character",
            "follows holds a control character",
            "input does not fit the call",
            "input does not fit the call",
            "input does not fit the call",
        ]
    );
}

#[test]
fn every_repo_key_made_is_a_key_nodes_id_takes() {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../conformance/v2/nodes/repo_key.json");
    let file: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let mut made = 0;
    for case in file["cases"].as_array().unwrap() {
        let Some(key) = case["output"]["key"].as_str() else {
            continue;
        };
        let (status, out) = ffi("nodes.id", &json!({ "audience": "personal:7", "key": key }));
        assert_eq!(status, STATUS_OK, "{key}: {out}");
        let rest = key.strip_prefix("repo:").unwrap();
        let (status, out) = ffi("nodes.repo_key", &json!({ "remote": rest }));
        assert_eq!((status, out["key"].as_str()), (STATUS_OK, Some(key)));
        made += 1;
    }
    assert!(made >= 5, "{made}");
}

/// A batch `nodes.wire_send` makes is one `log.rows` frame: its limits are
/// the link contract's.
#[test]
fn a_wire_batch_fits_one_log_rows_frame() {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../shared/her_link_contract.json");
    let contract: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let frame = &contract["frames"]["log.rows"];
    assert_eq!(frame["maxItems"]["rows"], myriad_nodes::wire::BATCH_ROWS);
    assert_eq!(
        frame["maxItems"]["payloads"],
        myriad_nodes::wire::BATCH_PAYLOADS
    );
    assert_eq!(
        frame["maxItems"]["withheld"],
        myriad_nodes::wire::BATCH_ROWS
    );
    let vector = &contract["frames"]["log.vector"];
    assert_eq!(vector["maxItems"]["ask"], myriad_nodes::wire::ASK_ROWS);
    // A page (log.pages) is the contract's number of batches.
    assert_eq!(
        contract["limits"]["logPageBatches"],
        myriad_nodes::wire::PAGE_BATCHES
    );
    let max = contract["limits"]["maxFrameBytes"].as_u64().unwrap() as usize;
    assert!(myriad_nodes::wire::BATCH_BYTES + (32 << 10) <= max);
    // The largest body that travels, in base64, fits one batch with room
    // for its row.
    let body = myriad_nodes::wire::MAX_BODY_BYTES.div_ceil(3) * 4;
    assert!(body + (16 << 10) <= myriad_nodes::wire::BATCH_BYTES);
}

/// Every log capability the contract lists names an ABI this core reads,
/// and every ABI from 2 up to this core's has its own: an end lists only
/// what the contract has and the other drops what it does not know, so an
/// ABI the contract leaves out is one no two ends ever agree on.
#[test]
fn every_log_capability_the_contract_lists_is_an_abi_this_core_reads() {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../shared/her_link_contract.json");
    let contract: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let listed: Vec<u32> = contract["capabilities"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|capability| capability.as_str()?.strip_prefix("log")?.parse().ok())
        .collect();
    for abi in &listed {
        assert!(
            (2..=crate::ABI_VERSION).contains(abi),
            "log{abi} is listed but this core is ABI {}",
            crate::ABI_VERSION
        );
    }
    for abi in 2..=crate::ABI_VERSION {
        assert!(listed.contains(&abi), "the contract does not list log{abi}");
    }
}

#[test]
fn stands_step_batch_ffi_roundtrips_and_keeps_per_fact_refs() {
    let input = json!({
        "facts": [
            {"memory": "m1", "text": "weekly yoga", "learned": "2026-11-26", "on": ["n-yoga"]},
            {"memory": "m-nowhere", "text": "one-off coffee", "on": []},
            {"memory": "m2", "text": "adopted a cat", "learned": "2026-11-26", "on": ["n-pets"]}
        ],
        "nodes": [
            {"id": "n-yoga", "name": "exercise", "folded": {"standing": {}}},
            {"id": "n-pets", "name": "pets", "folded": {"standing": {}}}
        ]
    });
    let prepared = super::ok("nodes.stands_step_batch_input", input.clone());
    assert!(prepared.get("skip").is_none());
    let required = prepared["schema"]["required"].as_array().unwrap();
    assert!(required.iter().any(|v| v == "whose"));
    let prompt_in: Value = serde_json::from_str(prepared["input"].as_str().unwrap()).unwrap();
    assert_eq!(prompt_in["facts"].as_array().unwrap().len(), 3);

    let read_in = json!({
        "output": serde_json::json!({
            "whose": [
                {"fact": 1, "whose": "them"},
                {"fact": 2, "whose": "them"},
                {"fact": 3, "whose": "them"}
            ],
            "set": [],
            "end": [],
            "add": [
                {"fact": 1, "whose": "them", "topic": "exercise", "text": "practices yoga weekly"},
                {"fact": 3, "whose": "them", "topic": "pets", "text": "has a pet cat"}
            ]
        }).to_string(),
        "sync": {"local": "site"},
        "facts": input["facts"],
        "nodes": input["nodes"],
    });
    let out = super::ok("nodes.stands_step_batch_read", read_in);
    let rows = out["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["body"]["because"], json!(["memory:m1"]));
    assert_eq!(rows[1]["body"]["because"], json!(["memory:m2"]));
    assert!(out.get("unreadable").is_none());
}
