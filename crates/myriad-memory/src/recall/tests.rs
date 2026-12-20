use std::collections::{HashMap, HashSet};

use chrono::{FixedOffset, TimeZone, Utc};
use serde_json::json;

use super::*;
use crate::shown::{Held, Version, standing_named, versions};

const ZONE: &str = "+08:00";

fn zone() -> FixedOffset {
    FixedOffset::east_opt(8 * 3600).unwrap()
}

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

fn node(id: &str, kind: &str, name: &str, head: serde_json::Value, facts: Vec<Entry>) -> Node {
    Node {
        id: id.into(),
        kind: Some(kind.into()),
        name: Some(name.into()),
        aliases: Vec::new(),
        status: None,
        gone: false,
        head,
        facts,
        heard: Vec::new(),
        latest: 0,
    }
}

fn recollect(
    shown: &Shown,
    rows: &HashMap<String, Row>,
    private: bool,
    recalled: &Recalled,
    asked: Option<&Asked>,
    now: i64,
) -> (Recollection, Option<Went>) {
    compose(
        &Turn {
            shown,
            rows,
            own: &Own::default(),
            private,
            recalled,
            asked,
            now,
            zone_name: ZONE,
            budget: Budget::default(),
            heard_most: HEARD,
            query: None,
        },
        &zone(),
    )
}

/// More standing on a node than she is shown is said, with how many;
/// nothing is said when all of it is shown.
#[test]
fn what_is_not_shown_of_how_things_stand_is_said() {
    assert_eq!(more_standing(0, 0), None);
    let (line, shown) = more_standing(3, 0).unwrap();
    assert_eq!(line, shown);
    assert!(line.contains("3 more"), "{line}");
    // Those the list of how their life stands shows are not counted.
    assert!(more_standing(3, 1).unwrap().0.contains("2 more"));
    assert_eq!(more_standing(2, 2), None);
}

#[test]
fn not_all_here_fires_for_unlisted_thorough_nodes_and_resident_respects_host_suffix() {
    let now = Utc.with_ymd_and_hms(2026, 11, 26, 12, 0, 0).unwrap();
    let at_us = now.timestamp_micros();
    let topic_facts: Vec<Entry> = (1..=5)
        .map(|i| entry(&format!("t{i}"), &format!("tree fact {i}"), at_us))
        .collect();
    let person_facts: Vec<Entry> = (1..=5)
        .map(|i| entry(&format!("p{i}"), &format!("person fact {i}"), at_us))
        .collect();
    // Two long standing items on an unpicked node fit under the pick's
    // 600-char limit without the `, since ...` beside them (`life: ` + 288 =
    // 294, 2 * 294 = 588 <= 600), so adding `, since ...` drops the second
    // here.
    let s1 = "a".repeat(288);
    let s2 = "b".repeat(288);
    let shown = Shown {
        nodes: vec![
            node("n-trees", "topic", "trees", json!({}), topic_facts),
            node(
                "n-life",
                "topic",
                "life",
                json!({
                    "standing": {
                        "them-0000000001": {
                            "at": at_us,
                            "author": "them",
                            "value": { "text": s1, "because": ["l1"], "ended": false }
                        },
                        "them-0000000002": {
                            "at": at_us,
                            "author": "them",
                            "value": { "text": s2, "because": ["l2"], "ended": false }
                        }
                    }
                }),
                vec![
                    entry("l1", "unranked 1", at_us),
                    entry("l2", "unranked 2", at_us),
                ],
            ),
            node("n-person", "person", "friend", json!({}), person_facts),
        ],
        learned: HashMap::from([("l1".into(), at_us), ("l2".into(), at_us)]),
        ..Default::default()
    };
    let recalled = Recalled {
        named: vec!["tree fact 1".into(), "person fact 1".into()],
        ids: vec![
            ("tree fact 1".into(), "t1".into()),
            ("person fact 1".into(), "p1".into()),
        ],
        ..Default::default()
    };
    let asked = Asked {
        thorough: true,
        ..Default::default()
    };
    let (rec, went) = recollect(
        &shown,
        &HashMap::new(),
        true,
        &recalled,
        Some(&asked),
        at_us,
    );
    assert!(rec.listed.is_some());
    // `n-trees` is covered by `## All of it, listed`; only unlisted `n-person`
    // (picked filled 3 of its 5 entries) should surface via `not_all_here`.
    assert_eq!(rec.not_all_here, vec![("friend".to_string(), 3, 5)]);
    let section = myriad_merope::speaking::format_not_all_here_section(&rec.not_all_here).unwrap();
    assert!(section.contains("friend: you keep 5 facts under it; 3 of them are above."));
    assert_eq!(rec.resident.len(), 1);
    let went = went.unwrap();
    assert_eq!((went.shown, went.host_left_out), (1, 1));
    assert_eq!(went.unread, 1);
}

/// What is gone or rests on what they took back is not said, no id of a
/// node or a memory is in anything she reads (the picked nodes are by id,
/// for the host), and in a group how their life stands is not said.
#[test]
fn recollect_hides_gone_and_taken_back_omits_ids_and_skips_group_resident() {
    let now = Utc.with_ymd_and_hms(2026, 11, 26, 12, 0, 0).unwrap();
    let at_us = now.timestamp_micros();
    let item_live = stands::item_id("them", "n-live-uuid-123", "memory:m-live", 0);
    let item_gone = stands::item_id("them", "n-gone-uuid-999", "memory:m-gone", 0);
    let item_tb = stands::item_id("them", "n-live-uuid-123", "memory:m-tb", 0);
    let mut gone = node(
        "n-gone-uuid-999",
        "topic",
        "deleted-topic",
        json!({
            "standing": {
                item_gone: {
                    "at": at_us,
                    "author": "them",
                    "value": { "text": "HIDDEN_GONE_TEXT", "because": ["m-gone"], "ended": false }
                }
            }
        }),
        vec![entry("m-gone", "HIDDEN_GONE_FACT", at_us)],
    );
    gone.gone = true;
    let shown = Shown {
        nodes: vec![
            node(
                "n-live-uuid-123",
                "topic",
                "coffee",
                json!({
                    "standing": {
                        item_live: {
                            "at": at_us,
                            "author": "them",
                            "value": { "text": "drinks pour-over daily", "because": ["m-live"], "ended": false }
                        },
                        item_tb: {
                            "at": at_us,
                            "author": "them",
                            "value": { "text": "HIDDEN_TB_TEXT", "because": ["memory:m-tb"], "ended": false }
                        }
                    }
                }),
                vec![entry("m-live", "prefers washed ethiopia beans", at_us)],
            ),
            gone,
        ],
        learned: HashMap::from([
            ("m-live".into(), at_us),
            ("m-gone".into(), at_us),
            ("m-tb".into(), at_us),
        ]),
        taken_back: HashSet::from(["m-tb".into()]),
        ..Default::default()
    };
    let recalled = Recalled {
        named: vec!["prefers washed ethiopia beans".into()],
        ids: vec![("prefers washed ethiopia beans".into(), "m-live".into())],
        ..Default::default()
    };
    let asked = Asked {
        thorough: true,
        ..Default::default()
    };
    let (private, _) = recollect(
        &shown,
        &HashMap::new(),
        true,
        &recalled,
        Some(&asked),
        at_us,
    );
    assert_eq!(private.picked, vec!["n-live-uuid-123".to_string()]);
    let remembered =
        myriad_merope::speaking::format_remembered_section(&private.named).unwrap_or_default();
    let all = format!(
        "{:?} {:?} {:?} {:?} {remembered}",
        private.named, private.resident, private.heard, private.listed
    );
    assert!(all.contains("prefers washed ethiopia beans"));
    assert!(all.contains("drinks pour-over daily"));
    for forbidden in [
        "HIDDEN_TB_TEXT",
        "HIDDEN_GONE_TEXT",
        "HIDDEN_GONE_FACT",
        "n-live-uuid-123",
        "n-gone-uuid-999",
        "m-live",
        "m-gone",
        "m-tb",
    ] {
        assert!(!all.contains(forbidden), "{forbidden} in {all}");
    }
    let (group, went) = recollect(&shown, &HashMap::new(), false, &recalled, None, at_us);
    assert!(group.resident.is_empty());
    assert_eq!(went, None);
}

/// An entry nothing ranked reads as the host wrote its memory row, in a
/// group as theirs when it is about someone else; one with no row, by its
/// own words and day; their words come beside a fact only going through
/// all of it.
#[test]
fn an_entry_reads_as_the_host_wrote_its_row() {
    let at_us = zone()
        .with_ymd_and_hms(2026, 11, 26, 12, 0, 0)
        .unwrap()
        .timestamp_micros();
    let shown = Shown {
        nodes: vec![node(
            "n-cats",
            "topic",
            "猫",
            json!({}),
            vec![
                entry("m1", "养了两只猫", at_us),
                entry("m2", "猫叫年糕", at_us - 1),
                Entry {
                    memory: None,
                    ..entry("e3", " 一起想的名字 ", at_us - 2)
                },
            ],
        )],
        held: HashMap::from([
            (
                "m1".to_string(),
                Held {
                    learned: at_us,
                    apart: false,
                },
            ),
            (
                "m2".to_string(),
                Held {
                    learned: at_us - 1,
                    apart: false,
                },
            ),
        ]),
        ..Default::default()
    };
    let rows = HashMap::from([(
        "m2".to_string(),
        Row {
            line: "[11-26] 猫叫年糕".into(),
            quote: Some("它叫年糕".into()),
            about: Some("老周".into()),
        },
    )]);
    let recalled = Recalled {
        named: vec!["[11-26] 养了两只猫".into()],
        ids: vec![("[11-26] 养了两只猫".into(), "m1".into())],
        said: HashMap::from([("[11-26] 养了两只猫".to_string(), "我养了两只猫".to_string())]),
        ..Default::default()
    };
    let (plain, _) = recollect(&shown, &rows, false, &recalled, None, at_us);
    assert_eq!(
        plain.named,
        [
            "猫: [11-26] 养了两只猫".to_string(),
            format!("猫: {}", about_someone_else("[11-26] 猫叫年糕", "老周")),
            "猫: [11-26] 一起想的名字".to_string(),
        ]
    );
    let asked = Asked {
        thorough: true,
        ..Default::default()
    };
    let (thorough, _) = recollect(&shown, &rows, false, &recalled, Some(&asked), at_us);
    assert_eq!(
        thorough.named[0],
        format!(
            "猫: {}",
            myriad_merope::speaking::with_their_words("[11-26] 养了两只猫", "我养了两只猫")
        )
    );
    let listed = thorough.listed.unwrap();
    assert!(
        listed.contains(&about_someone_else("猫叫年糕", "老周")),
        "{listed}"
    );
    assert!(listed.contains("它叫年糕"), "{listed}");
}

/// A memory whose line came out empty (nothing of it is left to say) is in
/// `rows` with its empty line: she is told nothing of it, not its entry's
/// text, which nothing was taken out of, and not a name with nothing after.
#[test]
fn a_memory_with_nothing_left_to_say_is_not_said_by_its_entry() {
    let at_us = zone()
        .with_ymd_and_hms(2026, 11, 26, 12, 0, 0)
        .unwrap()
        .timestamp_micros();
    let shown = Shown {
        nodes: vec![node(
            "n-cats",
            "topic",
            "猫",
            json!({}),
            vec![
                entry("m1", "养了两只猫", at_us),
                entry("m2", "{\"password\": \"abc\"}", at_us - 1),
            ],
        )],
        held: ["m1", "m2"]
            .map(|id| {
                (
                    id.to_string(),
                    Held {
                        learned: at_us,
                        apart: false,
                    },
                )
            })
            .into(),
        ..Default::default()
    };
    let recalled = Recalled {
        named: vec!["[11-26] 养了两只猫".into()],
        ids: vec![("[11-26] 养了两只猫".into(), "m1".into())],
        ..Default::default()
    };
    for about in [None, Some("老周".to_string())] {
        let rows = HashMap::from([(
            "m2".to_string(),
            Row {
                line: String::new(),
                quote: Some("密码是 abc".into()),
                about,
            },
        )]);
        for thorough in [false, true] {
            let asked = Asked {
                thorough,
                ..Default::default()
            };
            let (said, _) = recollect(&shown, &rows, false, &recalled, Some(&asked), at_us);
            assert!(said.named.iter().any(|line| line.contains("养了两只猫")));
            assert!(
                said.named
                    .iter()
                    .chain(&said.listed)
                    .all(|line| !line.contains("abc") && !line.trim_end().ends_with(':')),
                "{said:?}"
            );
        }
    }
}

/// A turn's tries merged: each line with the memory it is, their words
/// only for what was named unless going through all of it.
#[test]
fn a_turns_tries_are_gathered_with_their_ids() {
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
            ("gone".to_string(), "said of a line not named".to_string()),
        ]),
    };
    let all = gather(first.clone(), vec![cue.clone()], true, 24);
    assert_eq!(all.named, ["a", "b"]);
    assert!(all.recent.is_empty());
    assert_eq!(all.brought_to_mind, ["x"]);
    assert_eq!(
        all.ids,
        [
            ("a".to_string(), "1".to_string()),
            ("b".to_string(), "3".to_string()),
            ("a".to_string(), "1".to_string()),
        ]
    );
    assert_eq!(all.said.len(), 3);
    // Not going through all of it, what only filled comes too, and only
    // the words behind a line named are kept.
    let some = gather(first, vec![cue], false, 16);
    assert_eq!(some.named, ["a", "b", "r"]);
    assert_eq!(some.recent, ["r"]);
    let mut said: Vec<&String> = some.said.keys().collect();
    said.sort();
    assert_eq!(said, ["a", "b"]);
}

/// Every memory any version of an item rested on, and of an ended one the
/// words it stood in: the version its ending was written over.
#[test]
fn the_versions_of_what_stands_give_its_grounds_and_what_it_stood_in() {
    let long = "住".repeat(100);
    let (first, second) = (
        json!({ "standing": {
            "them-1": { "row": "r3", "value": { "text": "搬到上海了", "ended": true } },
            "them-2": { "row": "r4", "value": { "text": "在养猫" } },
        }}),
        json!({ "entries": [] }),
    );
    let heads = vec![("n1", &first), ("n2", &second)];
    let (nodes, names) = standing_named(&heads);
    assert_eq!(nodes, ["n1"]);
    assert_eq!(names.into_iter().collect::<Vec<_>>(), ["them-1", "them-2"]);
    let version = |row: &str, body: serde_json::Value| Version {
        node: "n1".into(),
        row: row.into(),
        body,
    };
    let rows = vec![
        version(
            "r1",
            json!({ "item": "them-1", "text": long, "because": ["memory:m1"] }),
        ),
        version(
            "r2",
            json!({ "item": "them-1", "text": "later words", "because": ["memory:m2", "memory:m1"] }),
        ),
        version(
            "r3",
            json!({ "item": "them-1", "text": "搬到上海了", "ended": true,
                    "because": ["memory:m3"], "base": ["r1"] }),
        ),
        version(
            "r4",
            json!({ "item": "them-2", "text": "在养猫", "because": [] }),
        ),
        version("r5", json!({ "text": "names no item" })),
    ];
    let (grounds, stood) = versions(&heads, &rows);
    assert_eq!(
        grounds[&("n1".to_string(), "them-1".to_string())],
        ["m1", "m2", "m3"]
    );
    assert!(grounds[&("n1".to_string(), "them-2".to_string())].is_empty());
    // The one it was written over, cut to what a line carries.
    assert_eq!(
        stood[&("n1".to_string(), "them-1".to_string())],
        format!("{}…", "住".repeat(80))
    );
    assert_eq!(stood.len(), 1);
}
