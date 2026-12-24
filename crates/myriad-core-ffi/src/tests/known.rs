//! One memory row as a line for her, through the C entry point: the day and
//! year turned on her clock from microseconds and a zone, then the same line
//! as `myriad_memory::recall::known`.

use chrono::{DateTime, Datelike, FixedOffset, Utc};
use myriad_memory::{recall::known, record::SHORT_NOTE_SOURCE, sources::SAID_SOURCE};
use serde_json::json;

use super::{ffi, micros, text};
use crate::{STATUS_BAD_INPUT, STATUS_OK};

pub(super) const TESTED: &[&str] = &["memory.as_known"];

fn utc(raw: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(raw).unwrap().to_utc()
}

#[test]
fn a_row_reads_as_the_crate_writes_it_on_her_clock() {
    let rows = [
        ("chat", "user", None),
        (SHORT_NOTE_SOURCE, "user", None),
        (SAID_SOURCE, "agent", None),
        ("chat", "agent", Some(r#"{"letGo":"y"}"#)),
        ("chat", "agent", Some(r#"{"who":"telegram:42"}"#)),
        ("event", "agent", None),
        ("work", "agent", None),
        ("presence", "agent", None),
        ("game", "agent", None),
        ("chat", "import", None),
        ("lookup", "agent", None),
    ];
    let contents = [
        "养了一只猫",
        "  养了\n一只猫 ",
        "",
        " \t\n",
        "{\"a\":1}",
        "密码是 password=x 记一下",
    ];
    // Late on New Year's Eve in UTC: already the next year east of it.
    let at = utc("2025-12-31T20:00:00Z");
    let nows = [utc("2026-03-01T00:00:00Z"), utc("2025-12-31T21:00:00Z")];
    for zone in [
        "UTC",
        "Asia/Shanghai",
        "+08:00",
        "America/New_York",
        "-05:00",
    ] {
        let (learned, years): (_, Vec<i32>) = match zone.parse::<chrono_tz::Tz>() {
            Ok(tz) => (
                at.with_timezone(&tz).date_naive(),
                nows.iter()
                    .map(|now| now.with_timezone(&tz).year())
                    .collect(),
            ),
            Err(_) => {
                let fixed: FixedOffset = zone.parse().unwrap();
                (
                    at.with_timezone(&fixed).date_naive(),
                    nows.iter()
                        .map(|now| now.with_timezone(&fixed).year())
                        .collect(),
                )
            }
        };
        for (now, year) in nows.iter().zip(years) {
            for (source, speaker, evidence) in rows {
                for content in contents {
                    let want = known::as_known(content, learned, year, source, speaker, evidence);
                    let mut sent = json!({
                        "content": content,
                        "source": source,
                        "speaker": speaker,
                        "at": micros(at),
                        "now": micros(*now),
                        "zone": zone,
                    });
                    if let Some(evidence) = evidence {
                        sent["evidence"] = json!(evidence);
                    }
                    assert_eq!(
                        text("memory.as_known", sent).as_deref(),
                        Some(want.as_str()),
                        "{zone} {now} {source} {speaker} {content:?}"
                    );
                }
            }
        }
    }
    // East of UTC it is already 2026 there: the day is of this year.
    let east = json!({
        "content": "养了一只猫", "source": "chat", "speaker": "user",
        "at": micros(at), "now": micros(nows[0]), "zone": "Asia/Shanghai",
    });
    assert_eq!(
        text("memory.as_known", east).as_deref(),
        Some("[01-01] 养了一只猫")
    );
    let west = json!({
        "content": "养了一只猫", "source": "chat", "speaker": "user",
        "at": micros(at), "now": micros(nows[0]), "zone": "America/New_York",
    });
    assert_eq!(
        text("memory.as_known", west).as_deref(),
        Some("[2025-12-31] 养了一只猫")
    );
}

#[test]
fn a_refusal_quotes_none_of_what_was_said() {
    let base = json!({
        "content": "秘密 的 内容", "source": "chat", "speaker": "user",
        "at": 0, "now": 0, "zone": "UTC",
    });
    let (status, _) = ffi("memory.as_known", &base);
    assert_eq!(status, STATUS_OK);
    let mut bad_zone = base.clone();
    bad_zone["zone"] = json!("nowhere");
    let mut bad_time = base.clone();
    bad_time["at"] = json!(i64::MAX);
    let mut unknown = base.clone();
    unknown["extra"] = json!(1);
    let mut wrong_type = base.clone();
    wrong_type["content"] = json!(["秘密 的 内容"]);
    let mut missing = base.clone();
    missing.as_object_mut().unwrap().remove("speaker");
    for bad in [bad_zone, bad_time, unknown, wrong_type, missing] {
        let (status, out) = ffi("memory.as_known", &bad);
        assert_eq!(status, STATUS_BAD_INPUT, "{bad}");
        assert!(!out.to_string().contains("秘密"), "{out}");
    }
}
