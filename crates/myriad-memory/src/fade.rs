//! Which memories fade when more are kept of someone than
//! [`record::MAX_ACTIVE`]: the least important first, then the least ready
//! to come to mind. From the site's `memory/unified.rs` (`fade_excess`,
//! `fade_order`), unchanged. Reading the rows and retiring the ones named
//! stay with the host.

use std::cmp::Ordering;

use chrono::{DateTime, FixedOffset};
use myriad_agent_rules::memory::strength;

use crate::{record, sources};

/// An active row of someone's, as fading reads it.
#[derive(Debug, Clone)]
pub struct Row<'a> {
    pub id: &'a str,
    pub source: &'a str,
    /// The side that wrote it (`site`, or a device's id); none where rows
    /// carry no side.
    pub origin: Option<&'a str>,
    /// Not a number: never said, and counted as [`record::IMPORTANCE_UNSAID`].
    pub importance: f64,
    pub created_at: DateTime<FixedOffset>,
    pub access_count: i32,
    pub last_accessed_at: Option<DateTime<FixedOffset>>,
}

/// Where two hosts differ today in what counts toward the limit and fades.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Whose<'a> {
    /// Only rows this side wrote count and fade: a memory another end wrote
    /// is that end's to let go (the site: `site`). None: every row counts,
    /// whoever wrote it.
    pub origin: Option<&'a str>,
    /// Whether a short note ([`record::SHORT_NOTE_SOURCE`]) is as ready as
    /// short notes are, fading within days (the site), or as any other row.
    pub short_notes: bool,
}

/// Whether a row counts toward the limit and may fade: never what only
/// holds her back ([`sources::HOLDS_BACK`]), and only this side's rows where
/// `whose` says so.
pub fn counts(row: &Row, whose: Whose) -> bool {
    !sources::HOLDS_BACK.contains(&row.source)
        && whose.origin.is_none_or(|only| row.origin == Some(only))
}

/// How readily a row comes to mind now (see `strength`).
pub fn readiness(row: &Row, now: DateTime<FixedOffset>, short_notes: bool) -> f64 {
    if short_notes && row.source == record::SHORT_NOTE_SOURCE {
        return strength::short_of_row(row.created_at, row.access_count, row.last_accessed_at, now);
    }
    strength::of_row(row.created_at, row.access_count, row.last_accessed_at, now)
}

/// First to fade: least important, then least ready to come to mind (see
/// `strength`): seldom recalled, and not lately. One whose importance was
/// never said counts as a memory kept without one does
/// ([`record::IMPORTANCE_UNSAID`]), so any rows have one order.
pub fn order(left: &Row, right: &Row, now: DateTime<FixedOffset>, short_notes: bool) -> Ordering {
    let importance = |row: &Row| {
        if row.importance.is_nan() {
            record::IMPORTANCE_UNSAID
        } else {
            row.importance + 0.0
        }
    };
    importance(left)
        .total_cmp(&importance(right))
        .then_with(|| {
            readiness(left, now, short_notes).total_cmp(&readiness(right, now, short_notes))
        })
}

/// The rows that fade, first to go first: of those that count
/// ([`counts`]), as many as are beyond [`record::MAX_ACTIVE`], in [`order`];
/// rows alike in both stay in the order given. None while they are within
/// the limit.
pub fn excess<'a>(rows: &[Row<'a>], now: DateTime<FixedOffset>, whose: Whose) -> Vec<&'a str> {
    let mut rows: Vec<&Row<'a>> = rows.iter().filter(|row| counts(row, whose)).collect();
    if rows.len() as u64 <= record::MAX_ACTIVE {
        return Vec::new();
    }
    rows.sort_by(|left, right| order(left, right, now, whose.short_notes));
    let excess = rows.len() - record::MAX_ACTIVE as usize;
    rows.into_iter().take(excess).map(|row| row.id).collect()
}

#[cfg(test)]
mod tests {
    use chrono::Duration;

    use super::*;

    fn now() -> DateTime<FixedOffset> {
        DateTime::parse_from_rfc3339("2026-12-14T12:00:00+08:00").unwrap()
    }

    fn row<'a>(id: &'a str, source: &'a str, importance: f64, days: i64, uses: i32) -> Row<'a> {
        Row {
            id,
            source,
            origin: Some("site"),
            importance,
            created_at: now() - Duration::days(days),
            access_count: uses,
            last_accessed_at: None,
        }
    }

    const SITE: Whose = Whose {
        origin: Some("site"),
        short_notes: true,
    };
    const ANY: Whose = Whose {
        origin: None,
        short_notes: false,
    };

    #[test]
    fn the_least_important_fade_first_then_the_least_ready() {
        let ids: Vec<String> = (0..1003).map(|one| format!("m{one}")).collect();
        let mut rows: Vec<Row> = ids.iter().map(|id| row(id, "chat", 0.5, 1, 0)).collect();
        assert_eq!(excess(&rows[..1000], now(), SITE), Vec::<&str>::new());
        rows[700].importance = 0.1;
        rows[20] = row("old", "chat", 0.5, 400, 0);
        rows[30] = row("used", "chat", 0.5, 400, 50);
        // Recalled often, the old one is readier than what was kept yesterday
        // and never came back.
        assert_eq!(excess(&rows, now(), SITE), ["m700", "old", "m0"]);
        // Alike in both: in the order given.
        rows[700].importance = 0.5;
        rows[20] = row("m20", "chat", 0.5, 1, 0);
        rows[30] = row("m30", "chat", 0.5, 1, 0);
        assert_eq!(excess(&rows, now(), SITE), ["m0", "m1", "m2"]);
    }

    #[test]
    fn what_holds_her_back_and_what_another_end_wrote_neither_count_nor_fade() {
        let ids: Vec<String> = (0..1001).map(|one| format!("m{one}")).collect();
        let mut rows: Vec<Row> = ids.iter().map(|id| row(id, "chat", 0.5, 1, 0)).collect();
        rows[5].source = "asked";
        rows[5].importance = 0.0;
        assert_eq!(excess(&rows, now(), SITE), Vec::<&str>::new());
        assert_eq!(excess(&rows, now(), ANY), Vec::<&str>::new());
        rows[5].source = "chat";
        rows[5].origin = Some("dev_1");
        assert_eq!(excess(&rows, now(), SITE), Vec::<&str>::new());
        assert_eq!(excess(&rows, now(), ANY), ["m5"]);
        rows[5].origin = None;
        assert_eq!(excess(&rows, now(), SITE), Vec::<&str>::new());
        assert_eq!(excess(&rows, now(), ANY), ["m5"]);
    }

    #[test]
    fn a_short_note_fades_before_what_is_kept_for_good_only_where_notes_fade_fast() {
        let note = row("note", "chat_note", 0.5, 3, 0);
        let kept = row("kept", "chat", 0.5, 5, 0);
        assert_eq!(order(&note, &kept, now(), true), Ordering::Less);
        assert_eq!(order(&note, &kept, now(), false), Ordering::Greater);
        let nan = Row {
            importance: f64::NAN,
            ..row("nan", "chat", 0.5, 3, 0)
        };
        // Not a number is as important as one never said: here readiness tells.
        assert_eq!(order(&nan, &kept, now(), true), Ordering::Greater);
        let more = row("more", "chat", 0.9, 5, 0);
        let less = row("less", "chat", 0.1, 5, 0);
        assert_eq!(order(&nan, &more, now(), true), Ordering::Less);
        assert_eq!(order(&less, &nan, now(), true), Ordering::Less);
    }
}
