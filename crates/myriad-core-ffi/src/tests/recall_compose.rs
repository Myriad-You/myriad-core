//! What a turn brings of her nodes through the C entry point and straight
//! from the crate: the same lines.

use std::collections::HashMap;

use chrono::FixedOffset;
use myriad_memory::{
    recall::{self, Asked, Own, Recalled, Row, Tried, Turn},
    shown::{Entry, Held, Node, Shown},
};
use myriad_nodes::recall::Budget;
use serde_json::{Value, json};

use super::{STATUS_OK, ffi, ok};

pub(super) const TESTED: &[&str] = &["recall.budget", "recall.compose", "recall.gather"];

#[test]
fn the_budget_is_the_crates_own() {
    let budget = Budget::default();
    assert_eq!(
        ok("recall.budget", json!({})),
        json!({
            "picked": budget.picked,
            "entries": budget.entries,
            "aboutThem": budget.about_them,
            "together": budget.together,
            "resident": budget.resident,
            "residentChars": budget.resident_chars,
            "residentSuffixChars": budget.resident_suffix_chars,
            "standing": budget.standing,
            "heard": recall::HEARD,
            "ended": recall::since::MOST_ENDED,
            "listed": myriad_nodes::listing::LIMIT,
        })
    );
}

fn recalled_json(recalled: &Recalled) -> Value {
    json!({
        "named": recalled.named,
        "broughtToMind": recalled.brought_to_mind,
        "recent": recalled.recent,
        "ids": recalled.ids,
        "said": recalled.said,
    })
}

#[test]
fn a_turns_tries_gather_as_the_crate_gathers_them() {
    let first = Recalled {
        named: vec!["a".into(), "r".into()],
        brought_to_mind: vec!["x".into()],
        recent: vec!["r".into()],
        ids: vec![("a".into(), "1".into()), ("r".into(), "2".into())],
        said: HashMap::from([("a".to_string(), "said a".to_string())]),
    };
    let cue = Tried {
        named: vec!["b".into(), "a".into()],
        recent: vec![],
        ids: vec![("b".into(), "3".into()), ("a".into(), "1".into())],
        said: HashMap::from([
            ("b".to_string(), "said b".to_string()),
            ("gone".to_string(), "not named".to_string()),
        ]),
    };
    for (thorough, limit) in [(true, 24), (false, 16), (false, 1)] {
        let want = recall::gather(first.clone(), vec![cue.clone()], thorough, limit);
        let got = ok(
            "recall.gather",
            json!({
                "first": recalled_json(&first),
                "cues": [{ "named": cue.named, "recent": cue.recent, "ids": cue.ids, "said": cue.said }],
                "thorough": thorough,
                "limit": limit,
            }),
        );
        assert_eq!(got, recalled_json(&want), "{thorough} {limit}");
    }
}

const NOW: i64 = 1_795_665_600_000_000; // 2026-11-26 04:00 UTC

fn entry(id: &str, text: &str, at: i64) -> Entry {
    Entry {
        id: id.to_string(),
        row: format!("r-{id}"),
        memory: Some(id.to_string()),
        text: text.to_string(),
        said_by: Vec::new(),
        at,
        happened: None,
        state: None,
        open: None,
    }
}

fn audience() -> Shown {
    let day = 86_400_000_000_i64;
    let item = |n: usize| myriad_nodes::stands::item_id("them", "n-run", "memory:m", n);
    let mut heard = entry("h1", "听说要升职", NOW - 3 * day);
    heard.memory = None;
    Shown {
        nodes: vec![
            Node {
                id: "n-run".into(),
                kind: Some("topic".into()),
                name: Some("夜跑".into()),
                aliases: vec!["跑步".into()],
                status: None,
                gone: false,
                head: json!({
                    "entries": [{ "refs": ["memory:m1"] }, { "refs": ["memory:m2"] }],
                    "standing": {
                        (item(0)): { "at": NOW - 40 * day, "author": "her",
                            "value": { "text": "每周三晚上夜跑", "because": ["memory:m1"], "since": "2026-08" } },
                        (item(1)): { "at": NOW - 5 * day, "author": "her",
                            "value": { "text": "膝盖伤了，不夜跑了", "because": ["memory:m2"], "ended": true } },
                        (item(2)): { "at": NOW - 2 * day, "author": "her",
                            "value": { "text": "收回过的那件", "because": ["memory:m9"] } },
                    },
                }),
                facts: vec![
                    entry("m1", "每周三晚上夜跑", NOW - 40 * day),
                    Entry {
                        happened: serde_json::from_value(json!({ "from": "2026-11-20" })).ok(),
                        state: Some("受伤".into()),
                        open: Some(true),
                        ..entry("m2", "膝盖伤了", NOW - 6 * day)
                    },
                    entry("m3", "买了新跑鞋", NOW - 30 * day),
                    entry("m4", "她讲的段子", NOW - day),
                ],
                heard: Vec::new(),
                latest: NOW - day,
            },
            Node {
                id: "person:7".into(),
                kind: Some("person".into()),
                name: Some("关于你".into()),
                aliases: Vec::new(),
                status: None,
                gone: false,
                head: json!({
                    "standing": {
                        "them-00000000aa": { "at": NOW - 9 * day, "author": "her",
                            "value": { "text": "在趣养做运营", "because": ["memory:p1"] } },
                    },
                }),
                facts: vec![
                    entry("p1", "在趣养做运营", NOW - 9 * day),
                    entry("p2", "养了两只猫", NOW - 8 * day),
                ],
                heard: vec![heard],
                latest: NOW - 8 * day,
            },
            // Nothing ranked is on it: how it stands comes every time, in a
            // private talk.
            Node {
                id: "n-home".into(),
                kind: Some("topic".into()),
                name: Some("住处".into()),
                aliases: Vec::new(),
                status: None,
                gone: false,
                head: json!({
                    "standing": {
                        "them-00000000bb": { "at": NOW - 20 * day, "author": "her",
                            "value": { "text": "住在北京朝阳", "because": ["memory:m3"] } },
                    },
                }),
                facts: Vec::new(),
                heard: Vec::new(),
                latest: NOW - 20 * day,
            },
        ],
        held: ["m1", "m2", "m3", "m4", "p1", "p2"]
            .into_iter()
            .enumerate()
            .map(|(n, id)| {
                (
                    id.to_string(),
                    Held {
                        learned: NOW - (n as i64 + 1) * day,
                        apart: id == "m4",
                    },
                )
            })
            .collect(),
        learned: ["m1", "m2", "m3", "m4", "p1", "p2", "m9"]
            .into_iter()
            .enumerate()
            .map(|(n, id)| (id.to_string(), NOW - (n as i64 + 1) * day))
            .collect(),
        taken_back: ["m9".to_string()].into(),
        stood: HashMap::from([(("n-run".to_string(), item(1)), "每周三晚上夜跑".to_string())]),
        grounds: HashMap::from([(("n-run".to_string(), item(1)), vec!["m2".to_string()])]),
        kept: HashMap::from([(("n-run".to_string(), item(0)), vec!["m3".to_string()])]),
        replaced: Default::default(),
    }
}

fn shown_json(shown: &Shown) -> Value {
    let of = |all: &HashMap<(String, String), Vec<String>>| -> Vec<Value> {
        all.iter()
            .map(|((node, item), memories)| json!({ "node": node, "item": item, "memories": memories }))
            .collect()
    };
    json!({
        "nodes": shown.nodes,
        "held": shown.held,
        "learned": shown.learned,
        "takenBack": shown.taken_back,
        "stood": shown.stood.iter()
            .map(|((node, item), text)| json!({ "node": node, "item": item, "text": text }))
            .collect::<Vec<_>>(),
        "grounds": of(&shown.grounds),
        "kept": of(&shown.kept),
        "replaced": shown.replaced,
    })
}

#[test]
fn what_comes_to_mind_is_what_the_crate_composes() {
    let shown = audience();
    let rows: HashMap<String, Row> = HashMap::from([
        (
            "m3".to_string(),
            Row {
                line: "[10-27] 买了新跑鞋".into(),
                quote: Some("我买了双亚瑟士".into()),
                about: None,
            },
        ),
        (
            "p2".to_string(),
            Row {
                line: "[11-18] 养了两只猫".into(),
                quote: None,
                about: Some("老周".into()),
            },
        ),
    ]);
    let own = Own {
        about: Some("person:7".into()),
        her: None,
    };
    let recalled = Recalled {
        named: vec!["[11-20] 膝盖伤了".into(), "[11-25] 别的事".into()],
        brought_to_mind: vec![],
        recent: vec!["[11-25] 别的事".into()],
        ids: vec![
            ("[11-20] 膝盖伤了".into(), "m2".into()),
            ("[11-25] 别的事".into(), "loose".into()),
        ],
        said: HashMap::from([("[11-20] 膝盖伤了".to_string(), "跑步把膝盖伤了".to_string())]),
    };
    let asked_all = Asked {
        thorough: true,
        range: serde_json::from_value(json!({ "how": "past", "unit": "month", "count": 2 })).ok(),
        open: Some(true),
    };
    assert!(asked_all.range.is_some());
    let (mut named, mut resident, mut listed, mut heard) = (false, false, false, false);
    for zone in ["+08:00", "Asia/Tokyo", "America/New_York"] {
        for private in [true, false] {
            for asked in [None, Some(&asked_all)] {
                for query in [None, Some("最近还跑步吗")] {
                    let turn = Turn {
                        shown: &shown,
                        rows: &rows,
                        own: &own,
                        private,
                        recalled: &recalled,
                        asked,
                        now: NOW,
                        zone_name: zone,
                        budget: Budget::default(),
                        heard_most: recall::HEARD,
                        query,
                    };
                    let (want, went) = match zone.parse::<chrono_tz::Tz>() {
                        Ok(named) => recall::compose(&turn, &named),
                        Err(_) => recall::compose(&turn, &zone.parse::<FixedOffset>().unwrap()),
                    };
                    named |= !want.named.is_empty();
                    resident |= !want.resident.is_empty();
                    listed |= want.listed.is_some();
                    heard |= !want.heard.is_empty();
                    let mut sent = json!({
                        "shown": shown_json(&shown),
                        "rows": rows.iter().map(|(id, row)| (id.clone(), json!({
                            "line": row.line, "quote": row.quote, "about": row.about,
                        }))).collect::<HashMap<_, _>>(),
                        "own": { "about": own.about, "her": own.her },
                        "private": private,
                        "recalled": recalled_json(&recalled),
                        "now": NOW,
                        "zone": zone,
                    });
                    if let Some(asked) = asked {
                        sent["asked"] = json!({
                            "thorough": asked.thorough,
                            "range": { "how": "past", "unit": "month", "count": 2 },
                            "open": asked.open,
                        });
                    }
                    if let Some(query) = query {
                        sent["query"] = json!(query);
                    }
                    let got = ok("recall.compose", sent);
                    assert_eq!(
                        got,
                        json!({
                            "named": want.named,
                            "heard": want.heard,
                            "listed": want.listed,
                            "picked": want.picked,
                            "resident": want.resident,
                            "notAllHere": want.not_all_here.iter()
                                .map(|(name, given, of)| json!({ "name": name, "given": given, "of": of }))
                                .collect::<Vec<_>>(),
                            "went": went,
                        }),
                        "{zone} {private} {query:?}"
                    );
                    // What they took back is never said, and no id is.
                    let all = got.to_string();
                    assert!(!all.contains("收回过的那件"), "{all}");
                    assert!(!all.contains("m9"), "{all}");
                }
            }
        }
    }
    assert!(
        named && resident && listed && heard,
        "the audience brings lines ({named}), how their life stands ({resident}), a list ({listed}) and what was heard ({heard})"
    );
    for bad in [
        json!({ "shown": { "nodes": [] }, "private": true, "recalled": { "named": [] }, "now": NOW, "zone": "nowhere" }),
        json!({ "shown": { "nodes": [] }, "private": true, "recalled": { "named": [] }, "now": i64::MAX, "zone": "+08:00" }),
        json!({ "shown": { "nodes": [] }, "recalled": { "named": [] }, "now": NOW, "zone": "+08:00" }),
    ] {
        let (status, _) = ffi("recall.compose", &bad);
        assert_ne!(status, STATUS_OK, "{bad}");
    }
    // Nothing kept: nothing comes, and nothing is refused.
    assert_eq!(
        ok(
            "recall.compose",
            json!({ "shown": { "nodes": [] }, "private": true, "recalled": { "named": [] }, "now": NOW, "zone": "+08:00" })
        ),
        json!({
            "named": [], "heard": [], "listed": null, "picked": [], "resident": [], "notAllHere": [],
            "went": { "shown": 0, "unread": 0, "leftOut": 0, "hostLeftOut": 0, "cut": 0 },
        })
    );
}
