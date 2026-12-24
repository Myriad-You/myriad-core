//! Recall's arithmetic, what a chat line keeps, and her hours on her clock:
//! through the C entry point and straight from the crates.

use chrono::{DateTime, Duration, Utc};
use myriad_agent_rules::{
    Concept,
    memory::{association, lexical, rank, recall, strength},
};
use myriad_merope::{
    chat_history::{self, HistoryMessage},
    diary, timing,
};
use serde_json::{Value, json};

use super::{bits, micros, ok, text};

pub(super) const TESTED: &[&str] = &[
    "chat.history_lines",
    "chat.history_text",
    "chat.pause_text",
    "chat.safe_content",
    "diary.compact_summary",
    "diary.redact",
    "diary.should_write_chat",
    "memory.always_known",
    "memory.as_read",
    "memory.base_level",
    "memory.gap_in",
    "memory.meaning_for",
    "memory.meaning_limits",
    "memory.merge_when",
    "memory.of_row",
    "memory.overlap",
    "memory.priming",
    "memory.rank_marked",
    "memory.readiness",
    "memory.score_all",
    "memory.spread",
    "memory.standing_out",
    "timing.asleep_at",
    "timing.her_date_at",
    "timing.her_day_at",
    "timing.past_bedtime_at",
];

fn concept(name: &str, aliases: &[&str]) -> Concept {
    Concept {
        name: name.into(),
        aliases: aliases.iter().map(|alias| alias.to_string()).collect(),
    }
}

fn memories() -> Vec<(String, Vec<Concept>)> {
    vec![
        (
            "她家的猫叫年糕，很胖".into(),
            vec![concept("猫", &["cat", "喵"])],
        ),
        (
            "They went biking along the river".into(),
            vec![concept("骑车", &["bike"])],
        ),
        ("今天天气不错，去了公园".into(), vec![]),
        (
            "年糕又偷吃了".into(),
            vec![concept("猫", &[]), concept("年糕", &[])],
        ),
        ("下周考雅思".into(), vec![concept("雅思", &["IELTS"])]),
    ]
}

fn memories_json(memories: &[(String, Vec<Concept>)]) -> Value {
    json!(
        memories
            .iter()
            .map(|(text, concepts)| json!({ "text": text, "concepts": concepts }))
            .collect::<Vec<_>>()
    )
}

#[test]
fn recall_scores_match_the_crate_bit_for_bit() {
    let rows = memories();
    let documents: Vec<lexical::Document> = rows
        .iter()
        .map(|(text, concepts)| lexical::Document { text, concepts })
        .collect();
    for query in ["喵最近怎么样", "bikes", "天气", "雅思考得如何", "", "IELTS"] {
        let want = lexical::score_all(query, &documents);
        let got = ok(
            "memory.score_all",
            json!({ "query": query, "memories": memories_json(&rows) }),
        );
        let got = got["scores"].as_array().unwrap();
        assert_eq!(got.len(), want.len());
        for (got, want) in got.iter().zip(&want) {
            assert_eq!(got["strong"], want.strong, "{query}");
            assert_eq!(bits(&got["value"]), want.value.to_bits(), "{query}");
        }
        let gap = recall::gap_in(&documents, query);
        assert_eq!(
            ok(
                "memory.gap_in",
                json!({ "memories": memories_json(&rows), "query": query })
            )["gap"],
            gap.map_or(
                Value::Null,
                |(name, known)| json!({ "name": name, "known": known })
            ),
            "{query}"
        );
    }
    for (a, b) in [
        ("今天天气不错", "天气真不错"),
        ("cooking dinner", "cooked dinners"),
        ("", "x"),
    ] {
        let got = ok("memory.overlap", json!({ "a": a, "b": b }));
        assert_eq!(bits(&got["overlap"]), lexical::overlap(a, b).to_bits());
    }
}

#[test]
fn strength_and_spreading_match_the_crate() {
    for (uses, lifetime, since) in [
        (1, 30.0, 30.0),
        (3, 86_400.0, 3_600.0),
        (40, 3.0e7, 9.0e6),
        (2, 100.0, 99.5),
    ] {
        let base = strength::base_level(uses, lifetime, since);
        let got = ok(
            "memory.base_level",
            json!({ "uses": uses, "lifetime": lifetime, "since": since }),
        );
        assert_eq!(bits(&got["base"]), base.to_bits());
        let got = ok("memory.readiness", json!({ "base": base }));
        assert_eq!(bits(&got["readiness"]), strength::readiness(base).to_bits());
    }
    let now: DateTime<Utc> = "2026-10-09T08:00:00Z".parse().unwrap();
    for (made, count, last) in [
        (Duration::days(3), 0, None),
        (Duration::days(400), 12, Some(Duration::hours(5))),
        (Duration::seconds(-30), -4, None),
    ] {
        let want = strength::of_row(
            (now - made).fixed_offset(),
            count,
            last.map(|last| (now - last).fixed_offset()),
            now.fixed_offset(),
        );
        let got = ok(
            "memory.of_row",
            json!({
                "createdAt": micros(now - made),
                "accessCount": count,
                "lastAccessedAt": last.map(|last| micros(now - last)),
                "now": micros(now),
            }),
        );
        assert_eq!(bits(&got["readiness"]), want.to_bits());
    }
    let rows = memories();
    let at = |index: usize| now - Duration::minutes(7 * index as i64);
    let nodes: Vec<association::Node> = rows
        .iter()
        .enumerate()
        .map(|(index, (_, concepts))| association::Node {
            concepts,
            at: at(index).fixed_offset(),
        })
        .collect();
    let seeds = [1.0, 0.0, 0.0, 0.3, 0.0];
    let want = association::spread(&seeds, &nodes);
    let got = ok(
        "memory.spread",
        json!({
            "seeds": seeds,
            "nodes": rows.iter().enumerate().map(|(index, (_, concepts))| json!({ "concepts": concepts, "at": micros(at(index)) })).collect::<Vec<_>>(),
        }),
    );
    let got = got["activation"].as_array().unwrap();
    for (got, want) in got.iter().zip(&want) {
        assert_eq!(bits(got), want.to_bits());
    }
    let (status, _) = super::ffi("memory.spread", &json!({ "seeds": [1.0], "nodes": [] }));
    assert_eq!(status, crate::STATUS_BAD_INPUT);
}

#[test]
fn what_a_chat_line_keeps_matches_the_crate() {
    for (line, age) in [
        (
            "帮我查一下明天的天气 Bearer abc123 https://x.test/a?token=1",
            None,
        ),
        ("好的", Some(5)),
        ("帮我把这份报告整理成表格发给老板", Some(19)),
        ("帮我把这份报告整理成表格发给老板", Some(20)),
        ("{\"json\": true}", None),
    ] {
        assert_eq!(
            text("diary.compact_summary", json!({ "text": line })),
            Some(diary::compact_summary(line))
        );
        assert_eq!(
            text("diary.redact", json!({ "text": line })),
            Some(diary::redact_event_text(line))
        );
        assert_eq!(
            ok(
                "diary.should_write_chat",
                json!({ "text": line, "lastAgeMinutes": age })
            )["write"],
            diary::should_write_chat_diary(line, age)
        );
    }
}

#[test]
fn her_hours_are_read_on_the_zone_given() {
    let shanghai = chrono_tz::Asia::Shanghai;
    let new_york = chrono_tz::America::New_York;
    for hours in [0, 3, 7, 12, 17, 20, 23] {
        let now: DateTime<Utc> =
            "2026-10-08T16:00:00Z".parse::<DateTime<Utc>>().unwrap() + Duration::hours(hours);
        for (name, wants) in [
            (
                "Asia/Shanghai",
                (
                    timing::asleep_at(now, &shanghai),
                    timing::her_day_at(now, &shanghai),
                    timing::her_date_at(now, &shanghai),
                    timing::past_bedtime_at(now, &shanghai),
                ),
            ),
            (
                "America/New_York",
                (
                    timing::asleep_at(now, &new_york),
                    timing::her_day_at(now, &new_york),
                    timing::her_date_at(now, &new_york),
                    timing::past_bedtime_at(now, &new_york),
                ),
            ),
        ] {
            let req = json!({ "now": micros(now), "zone": name });
            assert_eq!(
                ok("timing.asleep_at", req.clone())["seconds"],
                json!(wants.0)
            );
            assert_eq!(
                ok("timing.her_day_at", req.clone()),
                json!({ "asleep": wants.1.asleep, "sinceUp": wants.1.since_up, "untilBed": wants.1.until_bed })
            );
            assert_eq!(
                ok("timing.her_date_at", req.clone())["date"],
                wants.2.format("%Y-%m-%d").to_string()
            );
            assert_eq!(text("timing.past_bedtime_at", req), wants.3);
        }
    }
}

#[test]
fn the_conversation_she_has_matches_the_crate() {
    let now: DateTime<Utc> = "2026-10-01T09:00:00Z".parse().unwrap();
    let rows: Vec<(&str, String, Option<DateTime<Utc>>)> = vec![
        ("user", "你好呀".into(), Some(now - Duration::hours(62))),
        (
            "assistant",
            "来啦[[wear:校服]]".into(),
            Some(now - Duration::hours(62)),
        ),
        ("assistant", "[输出数据: x]".into(), None),
        (
            "user",
            "我去上课了\n\n晚点聊".into(),
            Some(now - Duration::hours(13)),
        ),
        (
            "assistant",
            "难怪[[music:play]]\n[[sticker:hi]]".into(),
            None,
        ),
        ("user", "早".into(), Some(now)),
    ];
    let history: Vec<HistoryMessage> = rows
        .iter()
        .map(|(role, content, sent_at)| HistoryMessage {
            role,
            content,
            sent_at: *sent_at,
        })
        .collect();
    let input = json!({
        "history": rows.iter().map(|(role, content, sent_at)| json!({ "role": role, "content": content, "sentAt": sent_at.map(micros) })).collect::<Vec<_>>(),
    });
    assert_eq!(
        text("chat.history_text", input.clone()),
        Some(chat_history::chat_history_text(&history))
    );
    let lines: Vec<Value> = chat_history::chat_history_lines(&history)
        .into_iter()
        .map(|line| json!({ "index": line.index, "said": line.said, "pause": line.pause }))
        .collect();
    assert_eq!(ok("chat.history_lines", input)["lines"], json!(lines));
    for seconds in [
        0,
        3 * 3600,
        23 * 3600 + 3599,
        24 * 3600,
        49 * 3600,
        400 * 3600,
    ] {
        assert_eq!(
            text("chat.pause_text", json!({ "seconds": seconds })),
            Some(chat_history::pause_text(seconds))
        );
    }
    for (_, content, _) in &rows {
        assert_eq!(
            text("chat.safe_content", json!({ "content": content })),
            Some(chat_history::chat_safe_content(content))
        );
    }
}

#[test]
fn what_she_always_knows_matches_the_crate() {
    let now = Utc::now();
    let rows = memories();
    let sources = ["chat", "chat", "chat_note", "chat", "presence"];
    let created: Vec<DateTime<Utc>> = (0..rows.len())
        .map(|index| now - Duration::days(index as i64 * 3))
        .collect();
    let view: Vec<rank::Row> = rows
        .iter()
        .enumerate()
        .map(|(index, (text, concepts))| rank::Row {
            id: "",
            content: text,
            concepts,
            source: sources[index],
            created_at: created[index].fixed_offset(),
            access_count: index as i32,
            last_accessed_at: None,
        })
        .collect();
    let mut more = rows.clone();
    more.push(("猫又胖了".into(), vec![concept("猫", &[])]));
    for (rows, sources) in [(&rows, &sources[..]), (&more, &["chat"; 6][..])] {
        let view: Vec<rank::Row> = rows
            .iter()
            .enumerate()
            .map(|(index, (text, concepts))| rank::Row {
                id: "",
                content: text,
                concepts,
                source: sources[index],
                created_at: (now - Duration::days(index as i64 * 3)).fixed_offset(),
                access_count: index as i32,
                last_accessed_at: None,
            })
            .collect();
        let want = recall::always_known(&view, now.fixed_offset());
        let got = ok(
            "memory.always_known",
            json!({
                "rows": rows.iter().enumerate().map(|(index, (text, concepts))| json!({
                    "id": "",
                    "content": text,
                    "concepts": concepts,
                    "source": sources[index],
                    "createdAt": micros(now - Duration::days(index as i64 * 3)),
                    "accessCount": index,
                })).collect::<Vec<_>>(),
                "now": micros(now),
            }),
        );
        assert_eq!(got["chosen"], json!(want));
    }
    assert!(recall::always_known(&view, now.fixed_offset()).is_empty());
}

#[test]
fn rank_marked_matches_the_crate_and_is_deterministic() {
    let now: DateTime<Utc> = "2026-11-25T06:00:00Z".parse().unwrap();
    let base_rows = [
        ("m0", "   ", vec![], "chat", 1, 0, None),
        (
            "m1",
            "她家的猫叫年糕，很胖",
            vec![concept("猫", &["cat", "喵"])],
            "chat",
            2,
            1,
            Some(1),
        ),
        (
            "m2",
            "她家的猫叫年糕，很胖",
            vec![concept("猫", &["cat", "喵"])],
            "chat",
            3,
            0,
            None,
        ),
        (
            "m3",
            "年糕又偷吃了",
            vec![concept("猫", &[]), concept("年糕", &[])],
            "chat",
            4,
            0,
            None,
        ),
        (
            "m4",
            "昨天刚在玩 Hades II",
            vec![concept("游戏", &["Hades"])],
            "game",
            5,
            0,
            None,
        ),
        (
            "m5",
            "周末打算去河边骑车",
            vec![concept("骑车", &["bike"])],
            "chat",
            6,
            2,
            Some(2),
        ),
    ];
    let rows_json: Value = json!(
        base_rows
            .iter()
            .map(|(id, content, concepts, source, days, access, last)| {
                json!({
                    "id": id,
                    "content": content,
                    "concepts": concepts,
                    "source": source,
                    "createdAt": micros(now - Duration::days(*days)),
                    "accessCount": access,
                    "lastAccessedAt": last.map(|d| micros(now - Duration::days(d))),
                })
            })
            .collect::<Vec<_>>()
    );
    let view: Vec<rank::Row> = base_rows
        .iter()
        .map(
            |(id, content, concepts, source, days, access, last)| rank::Row {
                id,
                content,
                concepts,
                source,
                created_at: (now - Duration::days(*days)).fixed_offset(),
                access_count: *access,
                last_accessed_at: last.map(|d| (now - Duration::days(d)).fixed_offset()),
            },
        )
        .collect();

    let empty_f64 = std::collections::HashMap::new();
    let priming: std::collections::HashMap<String, f64> = [("m3".to_string(), 0.7)].into();
    let by_meaning: std::collections::HashMap<String, f64> = [("m5".to_string(), 2.5)].into();

    let cases = [
        (Some("猫"), 4usize, &priming, 1.0, &empty_f64),
        (Some("猫"), 4usize, &empty_f64, 0.5, &by_meaning),
        (None, 3usize, &empty_f64, 1.0, &empty_f64),
        (Some("完全没提过的词"), 3usize, &empty_f64, 1.0, &empty_f64),
    ];

    for (query, limit, priming, breadth, by_meaning) in cases {
        let want = rank::rank_marked(
            &view,
            query,
            limit,
            priming,
            breadth,
            by_meaning,
            now.fixed_offset(),
        );
        let input = json!({
            "rows": rows_json,
            "query": query,
            "limit": limit,
            "priming": priming,
            "breadth": breadth,
            "byMeaning": by_meaning,
            "now": micros(now),
        });
        let got = ok("memory.rank_marked", input.clone());
        let got_again = ok("memory.rank_marked", input);
        assert_eq!(got, got_again, "rank_marked must be deterministic");

        let chosen_want: Vec<Value> = want
            .chosen
            .iter()
            .map(|(index, brought)| json!({ "index": index, "broughtToMind": brought }))
            .collect();
        assert_eq!(got["chosen"], json!(chosen_want));
        assert_eq!(got["filler"], json!(want.filler));
        let next_want: std::collections::BTreeMap<String, f64> =
            want.next.iter().map(|(k, v)| (k.clone(), *v)).collect();
        assert_eq!(got["nextPriming"], json!(next_want));
    }

    // Recency fallback must never include `game` ("m4") as filler, and blank/dup indices stay aligned.
    let fallback = ok(
        "memory.rank_marked",
        json!({
            "rows": rows_json,
            "limit": 4,
            "now": micros(now),
        }),
    );
    let filler_indices: Vec<u64> = fallback["filler"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_u64().unwrap())
        .collect();
    assert!(!filler_indices.contains(&0), "blank row must be skipped");
    assert!(
        !filler_indices.contains(&2),
        "duplicate row must be skipped"
    );
    assert!(
        !filler_indices.contains(&4),
        "RECALLED_WHEN_NAMED source must not fill recency"
    );
}

/// How recall reaches an embedding model, as every end reads it.
#[test]
fn every_end_reaches_an_embedding_model_the_same_way() {
    use myriad_agent_rules::memory::meaning;
    let limits = ok("memory.meaning_limits", json!({}));
    assert_eq!(
        limits["askWithinSeconds"],
        json!(meaning::ASK_WITHIN.as_secs_f64())
    );
    assert_eq!(limits["fillPerAsk"], json!(meaning::FILL_PER_ASK));
    assert_eq!(
        limits["fillBehindWithinSeconds"],
        json!(meaning::FILL_BEHIND_WITHIN.as_secs_f64())
    );
    assert_eq!(
        limits["fillPieceByKind"],
        json!(meaning::FILL_PIECE_BY_KIND)
    );
    assert_eq!(limits["fillEveryPieces"], json!(meaning::FILL_EVERY_PIECES));
    assert_eq!(
        limits["failedAloneInARow"],
        json!(meaning::FAILED_ALONE_IN_A_ROW)
    );
    assert_eq!(limits["atLeast"], json!(rank::AT_LEAST));
    assert_eq!(limits["standsOut"], json!(rank::STANDS_OUT));
    assert_eq!(
        ok(
            "memory.meaning_for",
            json!({ "model": "mneme-embedding-v1", "missing": 63 })
        ),
        json!({
            "byKind": true,
            "askedAs": "mneme-embedding-v1#q",
            "keptAs": "mneme-embedding-v1#d",
            "piece": 32,
        })
    );
    assert_eq!(
        ok(
            "memory.meaning_for",
            json!({ "model": "text-embedding-3-small", "missing": 63 })
        ),
        json!({
            "byKind": false,
            "askedAs": "text-embedding-3-small",
            "keptAs": "text-embedding-3-small",
            "piece": 63,
        })
    );
}

#[test]
fn standing_out_matches_the_crate() {
    let closeness: std::collections::HashMap<String, f64> = (0..10)
        .map(|i| {
            (
                format!("m{i}"),
                if i == 3 {
                    0.9
                } else {
                    0.1 + f64::from(i) * 0.01
                },
            )
        })
        .collect();
    let crate_side: std::collections::BTreeMap<String, f64> =
        rank::standing_out(&closeness).into_iter().collect();
    assert_eq!(crate_side.keys().collect::<Vec<_>>(), vec!["m3"]);
    // The same numbers, summed in whatever order each map is gone over: equal to the last bit or so.
    let got = ok("memory.standing_out", json!({ "closeness": closeness }));
    let got = got["standing"].as_object().unwrap();
    assert_eq!(
        got.keys().collect::<Vec<_>>(),
        crate_side.keys().collect::<Vec<_>>()
    );
    for (id, z) in &crate_side {
        assert!((got[id].as_f64().unwrap() - z).abs() < 1e-12, "{id}");
    }
    // Fewer than `AT_LEAST`: nothing stands out.
    assert_eq!(
        ok(
            "memory.standing_out",
            json!({ "closeness": { "a": 0.9, "b": 0.1 } })
        ),
        json!({ "standing": {} })
    );
}

#[test]
fn a_memory_is_read_with_its_cues_as_the_crate_reads_it() {
    let cues = vec![
        "说到宠物".to_string(),
        " 说到宠物 ".to_string(),
        "问起家里".to_string(),
    ];
    assert_eq!(
        ok(
            "memory.as_read",
            json!({ "rows": [{ "content": "养了一只猫", "cues": cues }, { "content": "怕打雷" }] })
        ),
        json!({ "texts": [myriad_merope::cues::as_read("养了一只猫", &cues), "怕打雷"] })
    );
}

/// Two ends' cues of one memory come together as the crate puts them, the
/// same whichever is asked; a failure quotes none of them.
#[test]
fn two_ends_cues_are_put_together_as_the_crate_does() {
    let merged = |here: &[&str], there: &[&str]| {
        ok("memory.merge_when", json!({ "here": here, "there": there }))["when"].clone()
    };
    let (here, there) = (
        ["说到宠物", "问起家里"],
        ["聊到旅行", "说到宠物 ", "下雨天"],
    );
    let owned = |cues: &[&str]| -> Vec<String> { cues.iter().map(|c| c.to_string()).collect() };
    assert_eq!(
        merged(&here, &there),
        json!(myriad_merope::cues::merge(&owned(&here), &owned(&there)))
    );
    assert_eq!(merged(&here, &there), merged(&there, &here));
    assert_eq!(merged(&here, &[]), json!(here));
    assert_eq!(merged(&[], &[]), json!([]));
    let (status, out) = super::ffi(
        "memory.merge_when",
        &json!({ "here": [41_234], "there": [] }),
    );
    assert_eq!(status, crate::STATUS_BAD_INPUT);
    assert!(!out.to_string().contains("41234"), "{out}");
}

/// What was on her mind a moment ago: how long it holds and which go when
/// one is kept are the crate's.
#[test]
fn what_was_on_her_mind_holds_as_the_crate_says() {
    use myriad_merope::priming;
    let now = 1_800_000_000_000_000_i64;
    let minute = 60_000_000_i64;
    let idle = priming::IDLE.as_micros() as i64;
    let held = json!([
        { "scope": "personal:a", "keptAt": now - minute },
        { "scope": "personal:b", "keptAt": now - idle },
        { "scope": "personal:c", "keptAt": now - idle + 1 },
    ]);
    assert_eq!(
        ok("memory.priming", json!({ "held": held, "now": now })),
        json!({ "warm": ["personal:a", "personal:c"], "drop": [], "keep": false })
    );
    assert_eq!(
        ok(
            "memory.priming",
            json!({ "held": held, "now": now, "keep": { "scope": "personal:d", "empty": false } })
        ),
        json!({ "warm": ["personal:a", "personal:c"], "drop": ["personal:b"], "keep": true })
    );
    assert_eq!(
        ok(
            "memory.priming",
            json!({ "held": held, "now": now, "keep": { "scope": "personal:b", "empty": true } })
        ),
        json!({ "warm": ["personal:a", "personal:c"], "drop": ["personal:b"], "keep": false })
    );
    // Kept after now (another clock): still on her mind.
    assert_eq!(
        ok(
            "memory.priming",
            json!({ "held": [{ "scope": "x", "keptAt": now + minute }], "now": now })
        )["warm"],
        json!(["x"])
    );
}
