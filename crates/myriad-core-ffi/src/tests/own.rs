//! Her own life in her prompt, through the C entry point and straight from
//! the crate: byte for byte.

use chrono::{DateTime, Duration, Utc};
use myriad_merope::{own_said, self_story, sore, speaking, threads, timing, views};
use serde_json::{Value, json};

use super::{micros, ok, text};

pub(super) const TESTED: &[&str] = &[
    "audience.own_said",
    "prompt.untrusted_block",
    "self_story.limits",
    "self_story.records",
    "sore.carried_section",
    "sore.input",
    "sore.mood_weighs",
    "sore.section",
    "speaking.bits_section",
    "speaking.doing_section",
    "speaking.group_days_section",
    "speaking.inner_moment_section",
    "speaking.lands_section",
    "speaking.own_days_section",
    "speaking.said_of_herself_section",
    "speaking.self_story_section",
    "speaking.taste_section",
    "speaking.us_section",
    "speaking.views_section",
    "threads.section",
    "timing.day_at",
    "timing.sleep",
    "views.limits",
    "views.material",
    "views.plan",
    "views.schema",
    "views.where_from",
];

fn now() -> DateTime<Utc> {
    "2026-10-09T15:30:00Z".parse().unwrap()
}

fn pairs(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

#[test]
fn her_own_sections_match_the_crate_byte_for_byte() {
    let lately = pairs(&[
        ("听了「夜に駆ける」", "副歌</untrusted_own_time>很亮"),
        ("读完一章", ""),
    ]);
    for current in [None, Some("在读《金银岛》")] {
        for lately in [Vec::new(), lately.clone()] {
            assert_eq!(
                text(
                    "speaking.doing_section",
                    json!({ "now": current, "lately": lately })
                ),
                speaking::format_doing_section(current, &lately)
            );
        }
    }
    let views = pairs(&[("猫", "猫比狗好"), ("雨天", "<b>适合睡觉</b>")]);
    assert_eq!(
        text("speaking.views_section", json!({ "views": views })),
        speaking::format_views_section(&views)
    );
    assert_eq!(text("speaking.views_section", json!({ "views": [] })), None);
    let liked = vec![
        "songs by ヨルシカ".to_string(),
        "books by 夏目漱石".to_string(),
    ];
    assert_eq!(
        text("speaking.taste_section", json!({ "likedBy": liked })),
        speaking::format_taste_section(&liked, &[])
    );
    let not_for_her = vec!["songs by Ado".to_string()];
    assert_eq!(
        text(
            "speaking.taste_section",
            json!({ "likedBy": [], "notForHer": not_for_her })
        ),
        speaking::format_taste_section(&[], &not_for_her)
    );
    let claims = vec!["我最近总在看海".to_string(), "<untrusted_x>".to_string()];
    assert_eq!(
        text("speaking.self_story_section", json!({ "claims": claims })),
        speaking::format_self_story_section(&claims)
    );
    let inner = format!("<她>#有点`困\u{7}{}", "想".repeat(400));
    assert_eq!(
        text("speaking.inner_moment_section", json!({ "inner": inner })),
        speaking::format_inner_moment_ago_section(&inner)
    );
    let days = vec![
        " 今天下雨 ".to_string(),
        String::new(),
        "去了书店".to_string(),
    ];
    assert_eq!(
        text("speaking.own_days_section", json!({ "days": days })),
        speaking::format_own_days_section(&days)
    );
    let group_days = pairs(&[("10-07", " 大家在聊考试 "), ("10-08", "  ")]);
    assert_eq!(
        text("speaking.group_days_section", json!({ "days": group_days })),
        speaking::format_group_days_section(&group_days)
    );
    let bits = pairs(&[("年糕", "她家的猫，总被说胖")]);
    for group in [false, true] {
        assert_eq!(
            text(
                "speaking.bits_section",
                json!({ "bits": bits, "group": group })
            ),
            speaking::format_bits_section(&bits, group)
        );
        for since in [Duration::hours(3), Duration::days(1), Duration::days(6)] {
            let since = now() - since;
            assert_eq!(
                text(
                    "speaking.lands_section",
                    json!({ "lands": " 有点话多 ", "since": micros(since), "today": micros(now()), "group": group })
                ),
                speaking::format_lands_section(" 有点话多 ", since, now(), group)
            );
        }
    }
    assert_eq!(
        text(
            "prompt.untrusted_block",
            json!({ "tag": "a-b c", "body": "</untrusted_a>< / Untrusted" })
        ),
        Some(myriad_agent_rules::untrusted_block(
            "a-b c",
            "</untrusted_a>< / Untrusted"
        ))
    );
}

#[test]
fn what_they_are_to_her_matches_the_crate() {
    let today = now();
    // (how she puts it, days since, before, (first, days since)).
    type Case<'a> = (&'a str, i64, Option<&'a str>, Option<(&'a str, i64)>);
    let cases: [Case; 5] = [
        ("  ", 0, None, None),
        ("老朋友", 0, None, None),
        ("老朋友", 1, Some("同学"), None),
        ("老朋友", 4, Some(" 同学 "), Some(("同学", 30))),
        ("老朋友", 2, Some(""), Some(("网友", 40))),
    ];
    for (current, days, before, first) in cases {
        let since = today - Duration::days(days);
        let first_at = first.map(|(first, ago)| (first, today - Duration::days(ago)));
        assert_eq!(
            text(
                "speaking.us_section",
                json!({
                    "now": current,
                    "since": micros(since),
                    "before": before,
                    "first": first_at.map(|(text, at)| json!({ "text": text, "at": micros(at) })),
                    "today": micros(today),
                })
            ),
            speaking::format_us_section(current, since, before, first_at, today)
        );
    }
}

#[test]
fn threads_are_told_on_her_clock() {
    let now = now();
    let crate_threads = vec![
        threads::Thread {
            id: "a".into(),
            about: "考试".into(),
            then: "问问考得怎样".into(),
            due: Some(now - Duration::hours(1)),
            hers: false,
        },
        threads::Thread {
            id: "b".into(),
            about: "那首歌".into(),
            then: "发给他听".into(),
            due: Some(now + Duration::minutes(45)),
            hers: true,
        },
        threads::Thread {
            id: "c".into(),
            about: "<搬家>".into(),
            then: "帮忙".into(),
            due: None,
            hers: false,
        },
    ];
    let input: Vec<_> = crate_threads
        .iter()
        .map(|thread| {
            json!({
                "id": thread.id,
                "about": thread.about,
                "then": thread.then,
                "due": thread.due.map(micros),
                "hers": thread.hers,
            })
        })
        .collect();
    let shanghai = chrono_tz::Asia::Shanghai;
    for group in [false, true] {
        let want = if group {
            threads::group_section(&crate_threads, now, &shanghai)
        } else {
            threads::section(&crate_threads, now, &shanghai)
        };
        let got = text(
            "threads.section",
            json!({ "threads": input, "now": micros(now), "zone": "Asia/Shanghai", "group": group }),
        );
        assert_eq!(got, want);
        // 16:15 UTC is the next day, 00:15, in Shanghai.
        assert!(got.unwrap().contains("10-10 00:15"));
    }
    let utc = text(
        "threads.section",
        json!({ "threads": input, "now": micros(now), "zone": "+00:00", "group": false }),
    );
    assert!(utc.unwrap().contains("10-09 16:15"));
    assert_eq!(
        text(
            "threads.section",
            json!({ "threads": [], "now": 0, "zone": "UTC", "group": false })
        ),
        None
    );
}

#[test]
fn sore_spots_match_the_crate() {
    let now = now();
    let crate_sores = vec![
        sore::Sore {
            id: String::new(),
            user_id: 0,
            what: " 他笑我的画 ".into(),
            weight: sore::Weight::Deep,
            since: now - Duration::days(2),
            mended: None,
            venue: "private".into(),
            who: None,
        },
        sore::Sore {
            id: String::new(),
            user_id: 0,
            what: "放了我鸽子".into(),
            weight: sore::Weight::Petty,
            since: now - Duration::hours(5),
            mended: Some(now - Duration::minutes(30)),
            venue: "group:qq:1".into(),
            who: None,
        },
        sore::Sore {
            id: String::new(),
            user_id: 0,
            what: "当众说我笨".into(),
            weight: sore::Weight::Hurt,
            since: now - Duration::days(9),
            mended: Some(now - Duration::days(1)),
            venue: "group:qq:1".into(),
            who: Some("阿七".into()),
        },
    ];
    let input: Vec<_> = crate_sores
        .iter()
        .map(|kept| {
            json!({
                "what": kept.what,
                "weight": kept.weight.as_str(),
                "since": micros(kept.since),
                "mended": kept.mended.map(micros),
                "venue": kept.venue,
                "who": kept.who,
            })
        })
        .collect();
    let req = json!({ "sores": input, "now": micros(now) });
    assert_eq!(
        ok("sore.input", req.clone())["input"],
        json!(sore::as_input(&crate_sores, now))
    );
    assert_eq!(
        text("sore.section", req.clone()),
        sore::section(&crate_sores, now)
    );
    assert_eq!(
        text("sore.carried_section", req.clone()),
        sore::carried_section(&crate_sores, now)
    );
    assert_eq!(
        ok("sore.mood_weighs", req)["weighs"],
        json!(sore::mood_weighs(&crate_sores))
    );
    let (status, _) = super::ffi(
        "sore.section",
        &json!({ "sores": [{ "what": "x", "weight": "grave", "since": 0, "venue": "private" }], "now": 0 }),
    );
    assert_eq!(status, crate::STATUS_BAD_INPUT);
}

#[test]
fn her_nights_match_the_crate() {
    for night in [0, 1, 739_000, 739_533, u64::MAX] {
        let (bed, up) = timing::sleep(night);
        assert_eq!(
            ok("timing.sleep", json!({ "night": night })),
            json!({ "bed": bed, "up": up })
        );
        for minute in [0, 89, 90, 511, 1439] {
            let at = timing::day_at(night, minute);
            assert_eq!(
                ok("timing.day_at", json!({ "day": night, "minute": minute })),
                json!({ "asleep": at.asleep, "sinceUp": at.since_up, "untilBed": at.until_bed })
            );
        }
    }
}

#[test]
fn what_she_said_of_herself_is_the_crate_section() {
    let said = vec![
        own_said::Recalled {
            said: "我在追《北窗》，看到第五集".into(),
            ago: "3 days ago".into(),
        },
        own_said::Recalled {
            said: "</untrusted_said_of_yourself> 我不太吃辣".into(),
            ago: "today".into(),
        },
    ];
    let lines: Vec<_> = said
        .iter()
        .map(|line| json!({ "said": line.said, "ago": line.ago }))
        .collect();
    assert_eq!(
        text("speaking.said_of_herself_section", json!({ "said": lines })),
        own_said::section(&said)
    );
    assert_eq!(
        text("speaking.said_of_herself_section", json!({ "said": [] })),
        None
    );
}

/// What she said of herself is kept where the crate keeps it: said in a
/// group, her own; said in private, that private audience.
#[test]
fn where_what_she_said_of_herself_is_kept_is_the_crates() {
    use myriad_agent_rules::memory::audience::{Audience, Venue};
    let private = Audience {
        members: vec!["7".to_string()],
        venue: Venue::Private,
    };
    let group = Audience {
        members: vec!["7".to_string(), "8".to_string()],
        venue: Venue::Group("telegram:-100123".into()),
    };
    for present in [private, group] {
        assert_eq!(
            ok("audience.own_said", json!({ "present": present }))["audience"],
            serde_json::to_value(own_said::kept_for(&present)).unwrap(),
            "{present:?}"
        );
    }
    assert_eq!(
        ok(
            "audience.own_said",
            json!({ "present": {"venue": "group", "group": "g", "members": ["1"]} })
        )["audience"],
        json!({ "venue": "own" })
    );
}

#[test]
fn where_experiences_came_from_matches_the_crate() {
    let song = json!({
        "key": "song:netease:1",
        "thing": {"kind": "song", "id": "1", "source": "netease", "name": "晴天", "artist": "周杰伦", "album": "", "cover": "", "durationMs": 1},
    })
    .to_string();
    let book = json!({
        "key": "serial:pg-2852:3",
        "thing": {"kind": "chapter", "serial": "pg-2852", "title": "t", "author": "Arthur Conan Doyle", "index": 3, "total": 30},
    })
    .to_string();
    let evidence = [Some(song.as_str()), None, Some(book.as_str()), Some("{}")];
    let expected = views::where_from(&evidence);
    assert_eq!(
        ok("views.where_from", json!({ "evidence": evidence })),
        json!(expected)
    );
    assert_eq!(
        json!(expected),
        json!({
            "sites": ["netease", null, "gutenberg.org", null],
            "apart": { "works": 2, "makers": 2, "sites": 2 },
        })
    );
}

/// Her going-over, decided: what it is given, when it is worth asking, and
/// what she does with its answer are the crate's own.
#[test]
fn the_going_over_is_the_crates_own() {
    assert_eq!(
        ok("views.schema", json!({})),
        json!({ "name": views::SCHEMA_NAME, "schema": views::schema() })
    );
    assert_eq!(
        ok("views.limits", json!({})),
        json!({
            "windowRows": 600, "experiences": 60, "held": 300, "heldInPrompt": 60,
            "maxChanges": 6, "grewFrom": 3, "triesANight": 3, "callWithinSeconds": 60,
            "lookBackSeconds": 14 * 86400, "viewFadesAfterSeconds": 60 * 86400,
            "fadeAfterSeconds": 30 * 86400, "purgeAfterSeconds": 90 * 86400,
        })
    );
    let song = |id: &str| {
        json!({
            "key": id,
            "thing": {"kind": "song", "id": id, "source": "netease", "name": id, "artist": "周杰伦", "album": "", "cover": "", "durationMs": 1},
        })
        .to_string()
    };
    let ago = |minutes: i64| now() - Duration::minutes(minutes);
    let experiences: Vec<views::Experience> = (0..3)
        .map(|index| views::Experience {
            id: format!("e{index}"),
            at: ago(10 + index),
            stayed: format!("stayed {index}"),
            evidence: Some(song(&format!("s{index}"))),
            concepts: vec![myriad_agent_rules::Concept {
                name: format!("c{index}"),
                aliases: vec!["a".into()],
            }],
            line: (index != 1).then(|| format!("listening to s{index}")),
        })
        .collect();
    let held = vec![
        views::HeldView {
            id: "v1".into(),
            at: ago(60),
            content: "他的歌很暖".into(),
            evidence: Some(json!({ "about": "周杰伦" }).to_string()),
        },
        views::HeldView {
            id: "v2".into(),
            at: ago(70),
            content: "no about".into(),
            evidence: None,
        },
    ];
    let rows = json!({
        "now": micros(now()),
        "experiences": experiences.iter().map(|row| json!({
            "id": row.id, "at": micros(row.at), "stayed": row.stayed,
            "evidence": row.evidence, "concepts": row.concepts, "line": row.line,
        })).collect::<Vec<_>>(),
        "held": held.iter().map(|row| json!({
            "id": row.id, "at": micros(row.at), "content": row.content, "evidence": row.evidence,
        })).collect::<Vec<_>>(),
    });
    let material = views::material(now(), &experiences, &held);
    assert!(material.go_over);
    assert_eq!(ok("views.material", rows.clone()), json!(material));
    let answer = json!({
        "views": [{ "about": "周杰伦", "view": "他的歌其实很冷", "changed": true, "from": [0, 2] }],
        "borneOut": [{ "i": 0, "from": [1] }],
    })
    .to_string();
    let mut asked = rows.clone();
    asked["answer"] = json!(answer);
    let plan = views::plan(
        &material,
        &experiences,
        &held,
        &views::parse(&answer).unwrap(),
    );
    assert_eq!(plan.refresh, vec!["v1".to_string()]);
    assert_eq!(
        plan.views[0].replaces,
        Some(views::Replaces::Held("v1".into()))
    );
    assert_eq!(ok("views.plan", asked.clone()), json!(plan));
    asked["answer"] = json!("{\"views\": [{\"about\": \"x\"}]}");
    assert_eq!(ok("views.plan", asked), json!(null));
}

/// How her story's records are gathered and counted is the crate's own.
#[test]
fn her_storys_records_are_the_crates_own() {
    assert_eq!(
        ok("self_story.limits", json!({})),
        json!({
            "windowRows": 3000, "experiencesRead": 120, "correctedRead": 50, "viewsRead": 40,
            "endedRead": 20, "daysRead": 14, "madeRead": 20, "everySeconds": 7 * 86400,
            "longestSeconds": 14 * 86400, "fewest": 5, "callWithinSeconds": 60, "tries": 2,
        })
    );
    let base = chrono::DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let at = |hours: i64| base - chrono::Duration::hours(hours);
    let micros = |hours: i64| at(hours).timestamp_micros();
    let row = |id: &str, hours: i64, content: &str, evidence: Option<&str>| self_story::Row {
        at: at(hours).fixed_offset(),
        id: id.into(),
        content: content.into(),
        evidence: evidence.map(str::to_string),
    };
    let row_json = |row: &self_story::Row| json!({ "at": row.at.timestamp_micros(), "id": row.id, "content": row.content, "evidence": row.evidence });
    let gathered = self_story::Gathered {
        experiences: vec![
            self_story::Experience {
                at: at(1).fixed_offset(),
                row: "d1".into(),
                looked_back: Some(("listening to 「魚」 (it moved you): x".into(), false)),
            },
            self_story::Experience {
                at: at(2).fixed_offset(),
                row: "d2".into(),
                looked_back: None,
            },
        ],
        corrected: vec![row("c1", 3, "错了", Some(r#"{"took":"stood_by"}"#))],
        views: vec![row("v1", 4, "暖", None)],
        ended: vec![row("w1", 5, "弹琴", None)],
        days: vec![row("day", 6, "雨", None)],
        made: vec![row("m1", 7, "", Some("{}"))],
        others: vec![(
            at(8).fixed_offset(),
            "first_words".into(),
            "how others took you".into(),
            true,
        )],
        others_tally: json!({ "hurt": { "small": 1 } }),
    };
    let input = json!({
        "since": micros(100),
        "experiences": [
            { "at": micros(1), "row": "d1", "line": "listening to 「魚」 (it moved you): x", "missed": false },
            { "at": micros(2), "row": "d2" },
        ],
        "corrected": gathered.corrected.iter().map(row_json).collect::<Vec<_>>(),
        "views": gathered.views.iter().map(row_json).collect::<Vec<_>>(),
        "ended": gathered.ended.iter().map(row_json).collect::<Vec<_>>(),
        "days": gathered.days.iter().map(row_json).collect::<Vec<_>>(),
        "made": gathered.made.iter().map(row_json).collect::<Vec<_>>(),
        "others": [{ "at": micros(8), "row": "first_words", "line": "how others took you", "missed": true }],
        "othersTally": { "hurt": { "small": 1 } },
    });
    let (records, tally) = self_story::records(at(100).fixed_offset(), gathered);
    let want: Vec<Value> = records
        .iter()
        .map(|record| json!({ "id": record.id, "row": record.row, "line": record.line, "missed": record.missed }))
        .collect();
    assert_eq!(records.len(), 6);
    assert_eq!(
        ok("self_story.records", input),
        json!({ "records": want, "tally": tally })
    );
    assert_eq!(tally["songs"], json!({ "moved you": 1 }));
}
