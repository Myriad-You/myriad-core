//! One memory as it is kept, the table of where memories come from, and
//! which fade past the limit: through the C entry point, the same answers as
//! `myriad_memory`.

use chrono::{DateTime, Duration, FixedOffset, Utc};
use myriad_agent_rules::Concept;
use myriad_memory::{fade, record, sources};
use serde_json::{Value, json};

use super::{ffi, micros, ok};
use crate::STATUS_BAD_INPUT;

pub(super) const TESTED: &[&str] = &[
    "memory.bounded_evidence",
    "memory.clean_concepts",
    "memory.evidence_may_leave",
    "memory.fade_excess",
    "memory.record_check",
    "memory.record_limits",
    "memory.sources",
];

fn now() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2026-12-14T12:00:00+08:00")
        .unwrap()
        .to_utc()
}

#[test]
fn the_limits_and_kinds_of_a_memory_are_the_crates() {
    assert_eq!(
        ok("memory.record_limits", json!({})),
        json!({
            "maxActive": 1000,
            "contentChars": 400,
            "concepts": 5,
            "aliases": 5,
            "conceptChars": 24,
            "evidenceChars": 4000,
            "reasonChars": 16,
            "importanceUnsaid": 0.5,
            "kinds": ["fact", "preference", "lesson", "pattern", "narrative", "knowledge", "done"],
            "aboutPerson": ["fact", "preference"],
            "forWork": ["preference", "fact", "lesson", "pattern"],
            "shortNote": "chat_note",
        })
    );
}

#[test]
fn what_is_about_to_be_kept_is_checked_as_the_crate_checks_it() {
    let concepts = json!([
        { "name": "  猫  咪 ", "aliases": ["喵", "猫 咪", "Cat", "cat", "a"] },
        { "name": "x" },
    ]);
    let raw: Vec<Concept> = serde_json::from_value(concepts.clone()).unwrap();
    let long = format!("养了\n 一只猫 {}", "啊".repeat(500));
    let record = json!({ "key": "run_1", "log": "y".repeat(5000), "note": "短" }).to_string();
    for (kind, content, importance, evidence) in [
        ("fact", long.as_str(), Some(1.7), Some(record.as_str())),
        ("done", "订好了周六的票", Some(-0.2), None),
        ("knowledge", "x", None, Some("短的")),
        ("nothing", "x", Some(0.3), None),
        ("nothing", " \n\t ", None, None),
        ("fact", "", Some(0.3), None),
    ] {
        let mut input = json!({ "kind": kind, "content": content, "concepts": concepts });
        if let Some(importance) = importance {
            input["importance"] = json!(importance);
        }
        if let Some(evidence) = evidence {
            input["evidence"] = json!(evidence);
        }
        let want = match record::check(kind, content, raw.clone(), importance, evidence) {
            Ok(checked) => json!({
                "record": {
                    "kind": checked.kind.as_str(),
                    "content": checked.content,
                    "concepts": checked.concepts,
                    "importance": checked.importance,
                    "evidence": checked.evidence,
                },
                "refused": null,
            }),
            Err(refused) => json!({ "record": null, "refused": refused.as_str() }),
        };
        assert_eq!(ok("memory.record_check", input), want, "{kind} {content}");
    }
    // Without concepts, importance or evidence: none, the unsaid, none.
    assert_eq!(
        ok(
            "memory.record_check",
            json!({ "kind": "fact", "content": " 在上海 工作 " })
        ),
        json!({
            "record": { "kind": "fact", "content": "在上海 工作", "concepts": [],
                "importance": 0.5, "evidence": null },
            "refused": null,
        })
    );
    assert_eq!(
        ok("memory.record_check", json!({ "kind": "?", "content": "" })),
        json!({ "record": null, "refused": "empty" })
    );
    assert_eq!(
        ok(
            "memory.record_check",
            json!({ "kind": "?", "content": "x" })
        ),
        json!({ "record": null, "refused": "unknown_kind" })
    );
    assert_eq!(
        ok("memory.clean_concepts", json!({ "concepts": concepts })),
        json!({ "concepts": record::clean_concepts(raw) })
    );
    assert_eq!(
        ok("memory.clean_concepts", json!({ "concepts": concepts }))["concepts"],
        json!([{ "name": "猫 咪", "aliases": ["喵", "Cat"] }])
    );
    for evidence in [record.as_str(), "他说周六去爬山", &"字".repeat(4010)] {
        assert_eq!(
            ok("memory.bounded_evidence", json!({ "evidence": evidence })),
            json!({ "evidence": record::bounded_evidence(evidence) })
        );
    }
    assert_eq!(
        ok("memory.bounded_evidence", json!({ "evidence": record }))["evidence"],
        json!({ "key": "run_1", "note": "短" }).to_string()
    );
}

/// What comes in is what people said: a refusal quotes none of it.
#[test]
fn a_refusal_quotes_nothing_of_what_was_to_be_kept() {
    let secret = "体重六十二公斤";
    for (call, input) in [
        (
            "memory.record_check",
            json!({ "kind": "fact", "content": [secret] }),
        ),
        (
            "memory.record_check",
            json!({ "kind": "fact", "content": secret, "concepts": secret }),
        ),
        ("memory.clean_concepts", json!({ "concepts": secret })),
        ("memory.bounded_evidence", json!({ "evidence": [secret] })),
        (
            "memory.fade_excess",
            json!({ "rows": secret, "now": 0, "shortNotes": true }),
        ),
        ("memory.sources", json!({ "of": secret })),
        ("memory.record_limits", json!([secret])),
    ] {
        let (status, out) = ffi(call, &input);
        assert_eq!(status, STATUS_BAD_INPUT, "{call}");
        assert!(!out.to_string().contains("体重"), "{call}: {out}");
    }
}

/// So with the other calls that take what people said.
#[test]
fn a_refusal_quotes_nothing_of_what_was_said() {
    let secret = "体重六十二公斤";
    for call in [
        "appraisal.input",
        "appraisal.music_input",
        "appraisal.read",
        "persona.list",
        "persona.meets_quality",
        "self_story.records",
        "style.as_typed",
        "style.likeness",
        "views.material",
        "views.plan",
    ] {
        let (status, out) = ffi(call, &json!(secret));
        assert_eq!(status, STATUS_BAD_INPUT, "{call}");
        assert!(!out.to_string().contains("体重"), "{call}: {out}");
    }
    // Nor a time that is none.
    let given = json!({"lines": [], "now": 9_223_372_036_854_775_807i64});
    let (status, out) = ffi("style.likeness", &given);
    assert_eq!(status, STATUS_BAD_INPUT, "{out}");
    assert!(!out.to_string().contains("9223372036854775807"), "{out}");
}

#[test]
fn the_table_of_sources_is_the_crates() {
    let got = ok("memory.sources", json!({}));
    assert_eq!(
        got,
        json!({
            "sources": [
                { "source": "bit", "kept": "apart", "concepts": false },
                { "source": "stranger", "kept": "apart", "concepts": false },
                { "source": "thread", "kept": "apart", "concepts": false },
                { "source": "about_me", "kept": "apart", "concepts": false },
                { "source": "us", "kept": "apart", "concepts": false },
                { "source": "group_day", "kept": "apart", "concepts": false },
                { "source": "sore", "kept": "apart", "concepts": false },
                { "source": "maybe_is", "kept": "apart", "concepts": false },
                { "source": "spoke_up", "kept": "apart", "concepts": false },
                { "source": "lands", "kept": "apart", "concepts": false },
                { "source": "day_with", "kept": "apart", "concepts": false },
                { "source": "jargon", "kept": "apart", "concepts": false },
                { "source": "self_said", "kept": "ownSaid", "concepts": true },
                { "source": "asked", "kept": "holdsBack", "concepts": false },
                { "source": "left_alone", "kept": "holdsBack", "concepts": false },
            ],
            "keptApart": sources::KEPT_APART,
            "ownSaid": sources::OWN_SAID,
            "holdsBack": sources::HOLDS_BACK,
        })
    );
    // The lists are the table read by column, and what holds back is what
    // `not_to_keep.sources` names.
    let named = ok("not_to_keep.sources", json!({}));
    assert_eq!(
        got["holdsBack"],
        json!([named["asked"], named["leftAlone"]])
    );
    for row in got["sources"].as_array().unwrap() {
        let source = row["source"].as_str().unwrap();
        assert_eq!(
            row["concepts"],
            sources::given_concepts(source, true),
            "{source}"
        );
    }
}

struct Kept {
    id: String,
    source: &'static str,
    origin: Option<&'static str>,
    importance: Option<f64>,
    days: i64,
    uses: i32,
    last_days: Option<i64>,
}

fn fixed(at: DateTime<Utc>) -> DateTime<FixedOffset> {
    at.fixed_offset()
}

#[test]
fn what_fades_past_the_limit_is_what_the_crate_fades_for_either_host() {
    let kept: Vec<Kept> = (0..1100)
        .map(|one| Kept {
            id: format!("m{one}"),
            source: match one % 97 {
                0 => "chat_note",
                1 => "asked",
                2 => "left_alone",
                3 => "self_said",
                _ => "chat",
            },
            origin: match one % 211 {
                0 => Some("dev_1"),
                1 => None,
                _ => Some("site"),
            },
            importance: Some(((one * 37) % 11) as f64 / 10.0),
            days: (one as i64 * 13) % 400,
            uses: (one * 7) % 5,
            last_days: (one % 3 == 0).then_some((one as i64 * 5) % 30),
        })
        .collect();
    let rows_json: Vec<Value> = kept
        .iter()
        .map(|row| {
            let mut one = json!({
                "id": row.id,
                "source": row.source,
                "createdAt": micros(now() - Duration::days(row.days)),
                "accessCount": row.uses,
            });
            if let Some(origin) = row.origin {
                one["origin"] = json!(origin);
            }
            if let Some(importance) = row.importance {
                one["importance"] = json!(importance);
            }
            if let Some(last) = row.last_days {
                one["lastAccessedAt"] = json!(micros(now() - Duration::days(last.min(row.days))));
            }
            one
        })
        .collect();
    let rows: Vec<fade::Row> = kept
        .iter()
        .map(|row| fade::Row {
            id: &row.id,
            source: row.source,
            origin: row.origin,
            importance: row.importance.unwrap_or(f64::NAN),
            created_at: fixed(now() - Duration::days(row.days)),
            access_count: row.uses,
            last_accessed_at: row
                .last_days
                .map(|last| fixed(now() - Duration::days(last.min(row.days)))),
        })
        .collect();
    let mut seen = Vec::new();
    for (origin, short_notes) in [
        (Some("site"), true),
        (None, false),
        (None, true),
        (Some("site"), false),
    ] {
        for take in [1000, 1030, rows.len()] {
            let mut input = json!({
                "rows": rows_json[..take],
                "now": micros(now()),
                "shortNotes": short_notes,
            });
            if let Some(origin) = origin {
                input["onlyOrigin"] = json!(origin);
            }
            let whose = fade::Whose {
                origin,
                short_notes,
            };
            let want = fade::excess(&rows[..take], fixed(now()), whose);
            let got = ok("memory.fade_excess", input);
            assert_eq!(got, json!({ "fade": want }), "{origin:?} {short_notes}");
            seen.push(want.len());
        }
    }
    // Within the limit nothing fades; past it, as many as are beyond it of
    // those that count: fewer for the site, which counts only its own.
    assert_eq!(seen[..2], [0, 0], "{seen:?}");
    assert!(seen[2] > 0 && seen[4] > 0 && seen[5] > seen[2], "{seen:?}");
    // A row given without its importance counts as one never said: of rows
    // all so, the least ready go.
    let unsaid: Vec<Value> = (0..1002)
        .map(|one| {
            json!({
                "id": format!("u{one}"),
                "source": "chat",
                "createdAt": micros(now() - Duration::days(1 + (one == 500) as i64 * 300)),
                "accessCount": 0,
            })
        })
        .collect();
    assert_eq!(
        ok(
            "memory.fade_excess",
            json!({ "rows": unsaid, "now": micros(now()), "shortNotes": false })
        ),
        json!({ "fade": ["u500", "u0"] })
    );
    let (status, _) = ffi(
        "memory.fade_excess",
        &json!({ "rows": [], "now": micros(now()) }),
    );
    assert_eq!(status, STATUS_BAD_INPUT);
}

/// Whether a memory's evidence may go out: words go, a path or a key
/// anywhere in it does not (in JSON too), the ids it grew from go; the
/// evidence is never quoted back.
#[test]
fn a_memorys_evidence_goes_out_without_a_path_or_a_key() {
    let may = |evidence: &str| {
        ok("memory.evidence_may_leave", json!({ "evidence": evidence }))["ok"]
            .as_bool()
            .unwrap()
    };
    assert!(may("他说周末想去海边。"));
    assert!(may("~好的"));
    assert!(may(
        r#"{"about":"海边","grewFrom":[{"id":"own_0c2573a2514b3b8ec39ddb60f133e266","what":"去海边"}]}"#
    ));
    assert!(!may(r#"{"output":"读了 /Users/me/plan.md 的第三段"}"#));
    assert!(!may(
        r#"{"done":["拿到了 3f9a2b7c4d1e8f6a0b5c9d2e7f4a1b8c3d6e9f0a11223344"]}"#
    ));
    assert!(!may("放在 ~/Documents/x 里"));
    let (status, out) = ffi("memory.evidence_may_leave", &json!({ "evidence": 41_234 }));
    assert_eq!(status, STATUS_BAD_INPUT);
    assert!(!out.to_string().contains("41234"), "{out}");
}
