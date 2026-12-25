//! What a stretch gone over does to its place in the queue and to what she
//! knows, through the C entry point: every case in
//! `crates/conformance/v1/keeping`, as another platform runs them, and one
//! stretch carried from try to try with nothing but these calls.
//!
//! The inputs are written by hand (made-up memories), and so were the
//! answers, by the site's rules as they came in here
//! (`MYRIAD_CONFORMANCE_BLESS=1 cargo test -p myriad-core-ffi keeping`
//! writes them again after a deliberate change).

use std::path::PathBuf;

use serde_json::{Value, json};

use super::{ffi, ok};
use crate::{STATUS_BAD_INPUT, STATUS_OK};

pub(super) const TESTED: &[&str] = &[
    "keeping.apply_one",
    "keeping.finish",
    "keeping.nodes_begin",
    "keeping.not_to_keep_begin",
    "keeping.pass_begin",
    "keeping.step",
    "keeping.take_up",
];

#[test]
fn every_keeping_case_answers_through_the_c_entry_point() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../conformance/v1/keeping");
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
            format!("{}.json", call.strip_prefix("keeping.").unwrap())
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

/// A stretch that never reads, as an end with only these calls has it: what
/// one call gives back goes into the next as it is. Tried three times and
/// left unread, brought along by the next two, then given back.
#[test]
fn a_stretch_that_never_reads_is_given_back_in_the_end() {
    let minute = 60_000_000_i64;
    let t0 = 1_790_000_000_000_000_i64;
    let mut now = t0 + 10 * minute;
    let mut stretch = json!({ "from": t0, "attempts": 0, "ready": now });
    for nth in 0..3 {
        // The next stretch, begun later: what is left unread goes with it.
        let began = t0 + 60 * minute * nth;
        now = now.max(began + 10 * minute);
        stretch["from"] = json!(began);
        let mut over = Value::Null;
        for attempt in 1..=3 {
            let up = ok("keeping.take_up", json!({ "stretch": stretch, "now": now }));
            assert_eq!(up["do"], "take");
            assert_eq!(up["stretch"]["attempts"], attempt);
            assert_eq!(up["stretch"]["from"], t0, "from where it was left");
            let came = json!({ "how": "model", "why": "model_invalid_output" });
            over = ok(
                "keeping.finish",
                json!({ "stretch": up["stretch"], "now": now, "came": came, "holds": true }),
            );
            stretch = over["stretch"].clone();
            now = stretch["ready"].as_i64().unwrap();
        }
        assert_eq!(over["holds"], "nothing");
        if nth < 2 {
            assert!(over.get("giveBack").is_none());
            assert_eq!(stretch["unreadFrom"], t0);
        } else {
            assert_eq!(over["giveBack"]["since"], t0);
            assert_eq!(over["giveBack"]["until"], began);
            assert_eq!(over["giveBack"]["otherwise"]["unreadFrom"], t0);
            assert_eq!(stretch["unreadFrom"], began, "only its own waits");
        }
    }
}

/// Gone over, an end says whether the messages it read are still kept: one
/// that never looked is refused, not taken for having them all. What was not
/// gone over has none to look for.
#[test]
fn one_gone_over_says_whether_its_messages_are_all_there() {
    let ends = |came: Value, all_there: Option<bool>| {
        let stretch = json!({ "from": 0, "attempts": 1, "ready": 0 });
        let mut input = json!({ "stretch": stretch, "now": 0, "came": came, "holds": true });
        if let Some(all_there) = all_there {
            input["allThere"] = json!(all_there);
        }
        ffi("keeping.finish", &input)
    };
    let settled = || json!({ "how": "settled" });
    assert_eq!(ends(settled(), None).0, STATUS_BAD_INPUT);
    assert_eq!(ends(settled(), Some(true)).1["do"], "write");
    let gone = ends(settled(), Some(false)).1;
    assert_eq!(gone["stretch"]["outcome"], "storage_failed");
    for how in ["paused", "stale", "noChange", "storage"] {
        assert_eq!(ends(json!({ "how": how }), None).0, STATUS_OK, "{how}");
    }
}

/// What an end does with the two that go a step at a time: what they want
/// done in order, and the state given back as it came.
#[test]
fn what_they_asked_not_to_keep_is_gone_over_a_step_at_a_time() {
    let mut now = ok(
        "keeping.not_to_keep_begin",
        json!({
            "owner": 7,
            "asked": ["和房东吵架的事"],
            "items": ["又跟房东闹翻", " ", "周末去爬山"],
            "of": "now",
            "timed": true,
        }),
    );
    let mut left = 9_000_000;
    let mut answers = ["没有", r#"{"drop":[0]}"#].into_iter();
    let mut did = Vec::new();
    while now.get("done").is_none() {
        let mut got = Value::Null;
        for want in now["wants"].as_array().unwrap() {
            let kind = want["want"].as_str().unwrap();
            did.push(kind.to_string());
            got = match kind {
                "timeLeft" => json!({ "left": left }),
                "ask" => json!({ "answer": answers.next().unwrap() }),
                "wait" => {
                    left -= want["long"].as_i64().unwrap();
                    json!({ "waited": true })
                }
                _ => continue,
            };
        }
        now = ok("keeping.step", json!({ "state": now["state"], "got": got }));
    }
    assert_eq!(did, ["timeLeft", "ask", "wait", "timeLeft", "ask"]);
    // Told as it ends that the last was an answer.
    assert_eq!(now["wants"], json!([{ "want": "note", "what": "judged" }]));
    assert_eq!(now["done"]["out"], json!([0]));
    assert_eq!(now["done"]["untold"], json!([]));
}

/// How an end asks where a stretch goes: its own words.
fn placing() -> Value {
    json!({ "system": "Where each goes.", "schema": { "type": "object" } })
}

/// A pass of a private talk with nothing but these calls: placed on her nodes
/// first, within a time of its own; two lanes at once where it goes on side by
/// side, each told by its turn, and what it gives.
#[test]
fn a_pass_is_gone_over_a_step_at_a_time() {
    let at = |nth: i64| 1_790_000_000_000_000_i64 + nth * 60_000_000;
    let texts = [
        "我下个月要去东京出差一周",
        "出差那句当我没说",
        "我家的猫今天满三岁了",
    ];
    let lines: Vec<Value> = (texts.iter().zip(0..))
        .map(|(text, nth)| {
            json!({ "message": format!("m{nth}"), "theirs": true, "text": text, "at": at(nth) })
        })
        .collect();
    let settled = |fact: &str, evidence: &str, from: usize, let_go: &[usize]| {
        json!({
            "lasting": [{
                "fact": fact, "evidence": evidence, "from": [from], "concepts": [], "whenFor": [],
                "topic": { "on": "", "name": "" },
                "happened": { "from": "", "to": "", "about": false },
                "state": "", "open": null, "replaces": [],
            }],
            "tookBack": [], "moment": [], "known": [], "letGo": let_go,
            "said": [], "own": [], "putOnto": [], "notToKeep": [],
        })
        .to_string()
    };
    let mut settles = [
        settled("下个月要去东京", "我下个月要去东京", 0, &[0, 1]),
        settled("猫今天满三岁", "我家的猫今天满三岁了", 2, &[]),
    ]
    .into_iter();
    let mut writes = Vec::new();
    let mut does = |wants: &Value| {
        let mut got = Value::Null;
        for want in wants.as_array().unwrap() {
            got = match want["want"].as_str().unwrap() {
                "startDeadline" => json!({ "started": true }),
                "leftUntil" => json!({ "left": 60_000_000 }),
                "ask" if want["operation"] == "take_back_check" => {
                    assert_eq!(want["cutAfter"], 60_000_000);
                    json!({ "answer": r#"{"says":"takes_back"}"# })
                }
                "ask" if want["operation"] == "memory_node_place" => {
                    assert_eq!(want["system"], "Where each goes.");
                    assert_eq!(want["schema"], json!({ "type": "object" }));
                    let spans = json!([{ "start": 1, "node": "n1", "gist": "出差和猫" }]);
                    json!({ "answer": json!({ "spans": spans }).to_string() })
                }
                "ask" => {
                    assert_eq!(want["voice"], "keeping");
                    json!({ "answer": settles.next().unwrap() })
                }
                "read" => json!({ "read": match want["what"].as_str().unwrap() {
                    "linesBefore" => json!({ "lines": [] }),
                    "linesFrom" => json!({ "lines": lines }),
                    "siteOwner" => json!({ "siteOwner": null }),
                    "keptUnder" => json!({ "keptUnder": "personal:7" }),
                    "onNodes" => json!({ "onNodes": {} }),
                    "now" => json!({ "now": at(20) }),
                    "herClock" => {
                        let times = want["times"].as_array().unwrap().len();
                        json!({ "offsets": vec![0; times] })
                    }
                    "askedNotToKeep" => json!({ "asked": [] }),
                    "awaitingSecondLook" => json!({ "waiting": [] }),
                    "aboutThem" => json!({ "memories": [] }),
                    "broughtToMind" => json!({ "brought": [] }),
                    "nodes" => json!({ "nodes": [
                        { "id": "node:trips", "kind": "task", "name": "出差" },
                    ] }),
                    "saidOfHerself" => json!({ "said": [] }),
                    other => panic!("read {other}"),
                } }),
                "holdMind" => json!({ "mind": true }),
                "write" => {
                    writes.push(want.clone());
                    json!({ "wrote": true })
                }
                "note" | "letGoMind" => continue,
                other => panic!("{other}"),
            };
        }
        got
    };
    let mut now = ok(
        "keeping.pass_begin",
        json!({ "owner": 7, "from": at(0), "last": at(2), "placing": placing() }),
    );
    let mut beside = None;
    let mut side_by_side = 0;
    let mut placing_it = Vec::new();
    while now.get("done").is_none() {
        if let Some(other) = now.get("beside") {
            assert_eq!(now["turn"], json!({ "lane": "doubts", "nth": 0 }));
            assert_eq!(other["turn"], json!({ "lane": "again", "nth": 0 }));
            side_by_side += 1;
            beside = Some(other.clone());
        }
        // This lane is over: on with the other.
        let wanted = match now.get("turn") {
            Some(_) => now.clone(),
            None => beside.take().expect("done, or a lane still open"),
        };
        if let Some(within) = wanted.get("within") {
            assert_eq!(within, "place");
            let want = wanted["wants"].as_array().unwrap().last().unwrap();
            placing_it.push(want.get("what").unwrap_or(&want["want"]).clone());
        }
        let got = does(&wanted["wants"]);
        now = ok(
            "keeping.step",
            json!({ "state": now["state"], "turn": wanted["turn"], "got": got }),
        );
    }
    assert_eq!(side_by_side, 1);
    let placed = [
        "onNodes",
        "holdMind",
        "askedNotToKeep",
        "nodes",
        "ask",
        "now",
        "herClock",
        "onNodes",
    ];
    assert_eq!(placing_it, placed);
    let [write] = &writes[..] else {
        panic!("written {} times", writes.len());
    };
    assert_eq!(write["what"], "onNodes");
    assert_eq!(
        (&write["audience"], &write["inbox"]),
        (&json!("personal:7"), &json!([]))
    );
    let row = &write["rows"][0];
    assert_eq!(
        (&row["node"], &row["kind"]),
        (&json!("node:trips"), &json!("node.span"))
    );
    assert_eq!(row["body"]["refs"].as_array().unwrap().len(), 3);
    let done = &now["done"];
    assert_eq!(done["how"], "settled");
    assert_eq!(done["updates"].as_array().unwrap().len(), 1);
    assert_eq!(done["updates"][0]["fact"], "猫今天满三岁");
    assert_eq!(done["updates"][0]["from"], json!([2]));
    assert_eq!(done["letGo"], json!(["m0", "m1"]));
    assert_eq!((&done["askedAgain"], &done["left"]), (&json!(1), &json!(0)));
    assert_eq!(done["dropped"]["doubtsTakenBack"], 1);
    assert_eq!(done["rests"][0]["messages"], json!(["m2"]));
    assert_eq!(done["read"][2], json!({ "at": at(2), "message": "m2" }));
    assert!(done.get("rest").is_none() && done.get("partway").is_none());
}

/// What a stretch kept put on her nodes with nothing but these calls: where
/// it goes, and how things stand by it, asked again after a wait.
#[test]
fn what_a_stretch_kept_is_put_on_her_nodes_a_step_at_a_time() {
    let audience = "personal:7";
    let key = "minted:clay";
    let node = ok("nodes.id", json!({ "audience": audience, "key": key }));
    let node = node["id"].as_str().unwrap().to_string();
    let item = "them-0123456789";
    let head = json!({
        "id": node, "key": key, "kind": "topic", "name": "陶艺", "status": "active",
    });
    let folded = json!({ "entries": [], "standing": {
        item: { "base": ["u0"], "value": { "text": "每周六学陶艺" } },
    } });
    let changes = json!({
        "whose": "them", "set": [{ "item": 1, "text": "改到周日学陶艺" }], "end": [], "add": [],
    });
    let mut answers = [
        json!({ "failed": "model_timeout" }),
        json!({ "answer": changes.to_string() }),
    ]
    .into_iter();
    let (mut did, mut told, mut placed) = (Vec::new(), Vec::new(), false);
    let mut now = ok(
        "keeping.nodes_begin",
        json!({ "owner": 7, "audience": audience, "of": { "committed": {
            "theirKey": "person:7",
            "facts": [{ "fact": "陶艺课改到周日了", "topic": { "new": { "name": "陶艺", "aliases": [] } } }],
        } } }),
    );
    while now.get("done").is_none() {
        let mut got = Value::Null;
        for want in now["wants"].as_array().unwrap() {
            let what = want["what"].as_str().unwrap_or_default();
            let kind = want["want"].as_str().unwrap();
            if kind == "note" {
                told.push(want["what"]["nodes"].clone());
                continue;
            }
            let of_many = kind == "read" || kind == "write";
            did.push(String::from(if of_many { what } else { kind }));
            let place = placed.then(|| json!({ "how": "node", "node": node }));
            got = match (kind, what) {
                ("holdMind", _) => json!({ "mind": true }),
                ("ask", _) => answers.next().unwrap(),
                ("wait", _) => {
                    assert_eq!(want["long"], 5_000_000);
                    json!({ "waited": true })
                }
                ("write", "putOnNodes") => {
                    let rows = want["rows"].as_array().unwrap();
                    assert!(rows.iter().all(|row| row["node"] == json!(node)));
                    for one in want["placements"].as_array().unwrap() {
                        let at = json!({ "memory": "m1", "how": "node", "node": node });
                        assert_eq!(*one, at);
                        placed = true;
                    }
                    json!({ "wroteRows": rows.len() })
                }
                ("write", _) => json!({ "wrote": true }),
                (_, what) => json!({ "read": match what {
                    "keptAboutThem" => json!({ "kept": [
                        { "id": "m1", "text": "陶艺课改到周日了", "forGood": true },
                    ] }),
                    "placeBefore" => json!({ "place": null }),
                    "placeOf" => json!({ "place": place }),
                    "nodes" => json!({ "nodes": [
                        { "id": node, "key": key, "kind": "topic", "name": "陶艺" },
                    ] }),
                    "standingOn" => json!({ "standingOn": [
                        { "node": node, "standing": [{ "author": "her", "item": item }] },
                    ] }),
                    "heads" => json!({ "heads": [head] }),
                    "remindedOf" => json!({ "reminded": [] }),
                    "foldedNodes" => {
                        let mut nodes = json!({});
                        nodes[&node] = folded.clone();
                        json!({ "foldedNodes": nodes })
                    }
                    "learnedOn" => json!({ "learned": { "m1": 1_790_000_000_000_000_i64 } }),
                    "herClock" => json!({ "offsets": [28_800] }),
                    "syncNow" => json!({ "sync": "shared" }),
                    other => panic!("read {other}"),
                } }),
            };
        }
        now = ok(
            "keeping.step",
            json!({ "state": now["state"], "turn": now["turn"], "got": got }),
        );
    }
    let first = [
        "holdMind",
        "keptAboutThem",
        "placeBefore",
        "nodes",
        "placeOf",
        "putOnNodes",
        "putOnNodes",
        "takenBack",
        "placeOf",
        "standingOn",
        "heads",
    ];
    assert_eq!(did[..first.len()], first);
    let last = [
        "ask",
        "wait",
        "ask",
        "syncNow",
        "putOnNodes",
        "standingSeen",
    ];
    assert_eq!(did[did.len() - last.len()..], last);
    let again = json!({ "operation": "memory_standing_step", "asked": 1 });
    assert_eq!(told, [json!({ "askedAgain": again })]);
    assert_eq!(now["wants"], json!([{ "want": "letGoMind" }]));
    assert_eq!(
        now["done"],
        json!({ "how": "onNodes", "placed": 1, "written": 1 })
    );
}

/// What comes in is what people said: a refusal says which field, never
/// what was in it.
#[test]
fn a_refusal_quotes_nothing_said() {
    let mut quoted = Vec::new();
    let stretch = json!({ "from": 0, "attempts": 1, "ready": 0 });
    let begun = json!({ "owner": 7, "asked": ["住几楼"], "items": ["我住在三楼"], "of": "again" });
    let begun = ok("keeping.not_to_keep_begin", begun)["state"].clone();
    let of_a_pass = ok(
        "keeping.pass_begin",
        json!({ "owner": 7, "from": 0, "last": 0, "placing": placing() }),
    );
    let turn = &of_a_pass["turn"];
    let line = json!({ "message": "m0", "theirs": true, "text": "我住在三楼", "at": 0 });
    for (call, input) in [
        (
            "keeping.apply_one",
            json!({ "told": { "keep": "我住在三楼" } }),
        ),
        (
            "keeping.apply_one",
            json!({ "hers": { "what": "said", "text": ["我住在三楼"] } }),
        ),
        (
            "keeping.finish",
            json!({ "stretch": stretch, "now": 0, "holds": true, "came": { "how": "我住在三楼" } }),
        ),
        (
            "keeping.take_up",
            json!({ "stretch": stretch, "now": "我住在三楼" }),
        ),
        (
            "keeping.not_to_keep_begin",
            json!({ "owner": 7, "asked": "我住在三楼", "items": [], "of": "again" }),
        ),
        (
            "keeping.step",
            json!({ "state": { "notToKeep": "我住在三楼" }, "got": { "waited": true } }),
        ),
        (
            "keeping.step",
            json!({ "state": begun, "got": { "failed": "我住在三楼" } }),
        ),
        // Not what it wants, with a state of what they said.
        (
            "keeping.step",
            json!({ "state": begun, "got": { "waited": true } }),
        ),
        (
            "keeping.pass_begin",
            json!({ "owner": 7, "from": "我住在三楼", "last": 0 }),
        ),
        (
            "keeping.nodes_begin",
            json!({ "owner": 7, "audience": "personal:7", "of": { "put": "我住在三楼" } }),
        ),
        (
            "keeping.nodes_begin",
            json!({ "owner": 7, "audience": "我住在三楼", "of": { "put": [] } }),
        ),
        (
            "keeping.step",
            json!({
                "state": { "nodes": {
                    "begun": { "owner": 7, "audience": "personal:7", "of": { "put": [
                        { "memory": "m1", "text": "我住在三楼" },
                    ] } },
                    "got": [],
                } },
                "turn": { "lane": "nodes", "nth": 0 },
                "got": { "read": { "reminded": [{ "id": "m2", "text": ["我住在三楼"] }] } },
            }),
        ),
        (
            "keeping.step",
            json!({
                "state": of_a_pass["state"], "turn": turn, "got": { "read": { "lines": [line] } },
            }),
        ),
        (
            "keeping.step",
            json!({
                "state": of_a_pass["state"], "turn": turn,
                "got": { "read": { "我住在三楼": [] } },
            }),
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
