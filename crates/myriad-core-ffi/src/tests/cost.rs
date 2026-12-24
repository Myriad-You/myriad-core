//! What one call costs through the C entry point, on the core's side only:
//! finding the call, reading the input JSON, the rule, writing the output
//! JSON and the buffer handed back. What a platform spends making the input
//! bytes and reading the output (Swift's `JSONEncoder` and `JSONDecoder` on
//! the Mac) is not in these numbers.
//!
//! Not run with the tests (a clock, and it says nothing in a debug build):
//!
//! ```text
//! cargo test --release -p myriad-core-ffi what_a_call_costs -- --ignored --nocapture --test-threads 1
//! ```
//!
//! prints the table kept in `docs/SHARED_CORE.md` (「一次调用要多久」).

use std::{
    ffi::CString,
    hint::black_box,
    time::{Duration, Instant},
};

use chrono::{DateTime, Duration as Days, Utc};
use myriad_agent_rules::{Concept, memory::rank};
use myriad_perception_filter::{Decision, decide};
use serde_json::{Value, json};

use crate::{STATUS_OK, myriad_core_buf_free, myriad_core_call};

/// One call through the two symbols a platform links, its input already
/// bytes: the status and how long the answer is.
fn through(name: &CString, input: &[u8]) -> (i32, usize) {
    // SAFETY: a NUL-terminated name and `input.len()` readable bytes.
    let buf = unsafe { myriad_core_call(name.as_ptr(), input.as_ptr(), input.len()) };
    let answer = (buf.status, buf.len);
    black_box(buf.ptr);
    // SAFETY: from `myriad_core_call`, freed once.
    unsafe { myriad_core_buf_free(buf) };
    answer
}

/// The middle and the 95th of a hundred of `run`'s times, over enough runs
/// to fill about a third of a second (at least 30, at most 20000), after a
/// tenth as many to warm up.
fn timed(mut run: impl FnMut()) -> (Duration, Duration, usize) {
    let once = Instant::now();
    run();
    let first = once.elapsed().max(Duration::from_nanos(1));
    let runs =
        (Duration::from_millis(300).as_nanos() / first.as_nanos()).clamp(30, 20_000) as usize;
    for _ in 0..runs / 10 {
        run();
    }
    let mut took: Vec<Duration> = (0..runs)
        .map(|_| {
            let at = Instant::now();
            run();
            at.elapsed()
        })
        .collect();
    took.sort();
    (took[runs / 2], took[runs * 95 / 100], runs)
}

fn micros(took: Duration) -> String {
    format!("{:.1}", took.as_nanos() as f64 / 1000.0)
}

/// One row of the table: the call through the C entry point.
fn row(what: &str, call: &str, input: &Value) -> Duration {
    let name = CString::new(call).unwrap();
    let bytes = serde_json::to_vec(input).unwrap();
    let (status, answer) = through(&name, &bytes);
    assert_eq!(status, STATUS_OK, "{call}");
    let (middle, high, runs) = timed(|| {
        black_box(through(black_box(&name), black_box(&bytes)));
    });
    println!(
        "| `{call}` | {what} | {} | {answer} | {} | {} | {runs} |",
        bytes.len(),
        micros(middle),
        micros(high),
    );
    middle
}

fn at() -> DateTime<Utc> {
    "2026-11-25T06:00:00Z".parse().unwrap()
}

/// A memory: its id, what it says, what it is about, when it was kept and
/// how often it came to mind.
type Memory = (String, String, Vec<Concept>, DateTime<Utc>, i32);

/// `count` memories as an end gives them to recall: a line of Chinese of an
/// ordinary length, a concept or two, newest first.
fn memories(count: usize) -> Vec<Memory> {
    let topics = [
        ("猫", "年糕今天又胖了一点，抱起来已经有点费劲"),
        ("骑车", "周末沿着河边骑了二十公里，回来腿都软了"),
        ("工作", "这周的周报又拖到了周五晚上才交上去"),
        ("游戏", "新开了一局肉鸽，打到第三层就被精英怪送走"),
        ("饮食", "晚饭自己做了咖喱，土豆切得太大没煮透"),
        ("音乐", "下午一直循环那张城市流行，写东西特别顺"),
    ];
    (0..count)
        .map(|index| {
            let (topic, text) = topics[index % topics.len()];
            (
                format!("mem_{index:05}"),
                format!("{text}（第 {index} 回）"),
                vec![
                    Concept {
                        name: topic.into(),
                        aliases: vec![format!("{topic}的事")],
                    },
                    Concept {
                        name: format!("第{}周", index / 7),
                        aliases: Vec::new(),
                    },
                ],
                at() - Days::hours(index as i64 * 5),
                (index % 4) as i32,
            )
        })
        .collect()
}

fn rank_input(rows: &[Memory]) -> Value {
    json!({
        "rows": rows.iter().map(|(id, content, concepts, created, access)| json!({
            "id": id, "content": content, "concepts": concepts, "source": "chat",
            "createdAt": created.timestamp_micros(), "accessCount": access,
        })).collect::<Vec<_>>(),
        "query": "年糕最近怎么样，周末还去骑车吗",
        "limit": 16,
        "priming": { "mem_00003": 0.4, "mem_00010": 0.2 },
        "now": at().timestamp_micros(),
    })
}

#[test]
#[ignore = "a measurement, not a check: run it in release with --ignored --nocapture"]
fn what_a_call_costs_through_the_c_entry_point() {
    println!(
        "\n| 调用 | 输入 | 输入字节 | 输出字节 | 中位数（微秒） | 第 95 百分位（微秒） | 次数 |"
    );
    println!("| --- | --- | ---: | ---: | ---: | ---: | ---: |");

    // The least a call can be: one number in, one out.
    row("一个数", "memory.readiness", &json!({ "base": 0.25 }));

    // The call docs/ARCHITECTURE-REORG.md of the native app names.
    let decision = json!({
        "capture": "seen", "window": "seen", "identifiers": [], "source": null,
        "private": "unknown", "textHits": [], "model": "available", "language": "supported",
        "relay": null, "classify": { "general": "not_sensitive", "tagging": "not_sensitive" },
    });
    let decide_through = row("一次屏幕判断", "filter.decide", &decision);
    let read: Decision = serde_json::from_value(decision).unwrap();
    let (decide_alone, _, _) = timed(|| {
        black_box(decide(black_box(&read)));
    });

    // A screen's text scanned for keys: the rule itself does the work.
    let screen = "终端里的一行：cargo test -p myriad-core-ffi 通过了 412 项。\n".repeat(40);
    row(
        "约 3 KB 的屏幕文字",
        "filter.scan_secrets",
        &json!({ "text": screen }),
    );

    // Texts in and the same texts out: almost nothing but the JSON both ways.
    for (what, count) in [
        ("16 条", 16),
        ("160 条", 160),
        ("1600 条", 1600),
        ("16000 条", 16_000),
    ] {
        let rows: Vec<Value> = memories(count)
            .into_iter()
            .map(|(_, content, _, _, _)| json!({ "content": content, "cues": ["有人问起最近怎么样时"] }))
            .collect();
        row(what, "memory.as_read", &json!({ "rows": rows }));
    }

    // Recall over what one person may have kept: the rule and the JSON.
    let mut rank_through = Vec::new();
    let mut rank_alone = Vec::new();
    for (what, count) in [
        ("16 条记忆", 16),
        ("200 条记忆", 200),
        ("1000 条记忆", 1000),
    ] {
        let rows = memories(count);
        rank_through.push(row(what, "memory.rank_marked", &rank_input(&rows)));
        let view: Vec<rank::Row> = rows
            .iter()
            .map(|(id, content, concepts, created, access)| rank::Row {
                id,
                content,
                concepts,
                source: "chat",
                created_at: created.fixed_offset(),
                access_count: *access,
                last_accessed_at: None,
            })
            .collect();
        let priming = [
            ("mem_00003".to_string(), 0.4),
            ("mem_00010".to_string(), 0.2),
        ]
        .into();
        let by_meaning = std::collections::HashMap::new();
        let (alone, _, _) = timed(|| {
            black_box(rank::rank_marked(
                black_box(&view),
                Some("年糕最近怎么样，周末还去骑车吗"),
                16,
                &priming,
                1.0,
                &by_meaning,
                at().fixed_offset(),
            ));
        });
        rank_alone.push((what, alone));
    }

    println!("\n| 规则 | 直接调 crate（微秒） | 经 C 入口（微秒） | 差（微秒） |");
    println!("| --- | ---: | ---: | ---: |");
    let apart = |through: Duration, alone: Duration| micros(through.saturating_sub(alone));
    println!(
        "| `filter.decide` | {} | {} | {} |",
        micros(decide_alone),
        micros(decide_through),
        apart(decide_through, decide_alone)
    );
    for ((what, alone), through) in rank_alone.into_iter().zip(rank_through) {
        println!(
            "| `memory.rank_marked`，{what} | {} | {} | {} |",
            micros(alone),
            micros(through),
            apart(through, alone)
        );
    }
    println!(
        "\n{}",
        if cfg!(debug_assertions) {
            "debug build: these numbers say nothing, run with --release"
        } else {
            "release build"
        }
    );
}
