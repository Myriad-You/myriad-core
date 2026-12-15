//! How one memory reads as a line for her: what they told her, plainly;
//! anything else with how she came by it, so she holds it as loosely as it
//! deserves; dated the day she came to know it. Moved from the site backend
//! (`merope/store/memory.rs`, `as_known_in`), so every end writes the same
//! line of the same row.
//!
//! The day is the one she learned it on her clock, written as a day of this
//! year without the year (`[11-03]`), with it otherwise (`[2025-11-03]`);
//! the host turns the row's time into that day in her zone (`memory.as_known`
//! does it from microseconds and a zone).
//!
//! The words go through [`compact_summary`] first: white space collapsed,
//! what looks like a record (`{`, `[`) or a key (`password=`, `bearer …`)
//! dropped, a link's query cut, at most 240 characters. A row left with no
//! words is no line at all: the empty string, which a caller leaves out.

use chrono::{Datelike, NaiveDate};
use myriad_merope::diary::compact_summary;

use crate::record::SHORT_NOTE_SOURCE;
use crate::sources::SAID_SOURCE;

/// One memory row as she holds it: `content` as kept, `learned` the day she
/// came to know it in her zone, `year` the year it is as she speaks (her
/// clock's, as this turn is put together): a day in it is written without
/// it. `source`, `speaker` and `evidence` are the row's.
pub fn as_known(
    content: &str,
    learned: NaiveDate,
    year: i32,
    source: &str,
    speaker: &str,
    evidence: Option<&str>,
) -> String {
    let content = compact_summary(content);
    if content.is_empty() {
        return content;
    }
    // When she came to know it, on her clock: what happened "last week" is
    // placed in time; the year only when it is not this one.
    let when = if learned.year() == year {
        learned.format("%m-%d")
    } else {
        learned.format("%Y-%m-%d")
    };
    let evidence = evidence.unwrap_or("");
    let how = match (source, speaker) {
        // Kept for good or a short note of what they said lately: both are
        // what they told her.
        ("chat" | SHORT_NOTE_SOURCE, "user") => {
            return format!("[{when}] {content}");
        }
        // A sore she let go stays among what she knows of them.
        ("chat", "agent") if evidence.contains("\"letGo\"") => "it happened between you",
        // Noted in a group before they were someone she knew by name.
        ("chat", "agent") if evidence.contains("\"who\"") => {
            "you noted this in a group, before you knew them here"
        }
        (SAID_SOURCE, _) => return format!("[{when}] {content} (what you told them)"),
        ("event", _) => "you gathered this from their activity on the site, not from them",
        ("work", _) => "you noted this while doing a task for them",
        ("presence", _) => "you saw this in what they were playing",
        ("game", _) => "from a game with them",
        // Said once, in the section's heading.
        _ => return format!("[{when}] {content} (older)"),
    };
    format!("[{when}] {content} ({how})")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn line(source: &str, speaker: &str, evidence: Option<&str>) -> String {
        as_known(
            "养了一只猫",
            day(2026, 11, 3),
            2026,
            source,
            speaker,
            evidence,
        )
    }

    #[test]
    fn what_they_told_her_is_said_plainly_and_the_rest_with_how_she_knows() {
        assert_eq!(line("chat", "user", None), "[11-03] 养了一只猫");
        assert_eq!(line(SHORT_NOTE_SOURCE, "user", None), "[11-03] 养了一只猫");
        assert_eq!(
            line(SAID_SOURCE, "agent", None),
            "[11-03] 养了一只猫 (what you told them)"
        );
        assert_eq!(
            line("chat", "agent", Some(r#"{"since":"x","letGo":"y"}"#)),
            "[11-03] 养了一只猫 (it happened between you)"
        );
        assert_eq!(
            line("chat", "agent", Some(r#"{"who":"telegram:42"}"#)),
            "[11-03] 养了一只猫 (you noted this in a group, before you knew them here)"
        );
        assert_eq!(line("chat", "agent", None), "[11-03] 养了一只猫 (older)");
        assert_eq!(
            line(SHORT_NOTE_SOURCE, "agent", None),
            "[11-03] 养了一只猫 (older)"
        );
        assert!(line("event", "agent", None).ends_with("not from them)"));
        assert!(line("work", "user", None).ends_with("doing a task for them)"));
        assert!(line("presence", "agent", None).ends_with("what they were playing)"));
        assert!(line("game", "agent", None).ends_with("(from a game with them)"));
        assert!(line("chat", "import", None).ends_with("(older)"));
    }

    #[test]
    fn a_day_of_another_year_carries_its_year() {
        assert_eq!(
            as_known("养了一只猫", day(2025, 12, 31), 2026, "chat", "user", None),
            "[2025-12-31] 养了一只猫"
        );
    }

    #[test]
    fn words_go_through_the_diarys_compaction_and_none_is_no_line() {
        assert_eq!(
            as_known(
                "  养了\n一只   猫 ",
                day(2026, 1, 2),
                2026,
                "chat",
                "user",
                None
            ),
            "[01-02] 养了 一只 猫"
        );
        for empty in ["", "   \n", "{\"a\":1}", "[1,2]"] {
            assert_eq!(
                as_known(empty, day(2026, 1, 2), 2026, "said", "agent", None),
                ""
            );
        }
        assert_eq!(
            as_known(
                "登录 password=hunter2 看 https://example.com/a?token=x",
                day(2026, 1, 2),
                2026,
                "chat",
                "user",
                None
            ),
            "[01-02] 登录 看 https://example.com/a"
        );
        let long = "长".repeat(400);
        assert_eq!(
            as_known(&long, day(2026, 1, 2), 2026, "chat", "user", None),
            format!("[01-02] {}", "长".repeat(240))
        );
    }
}
