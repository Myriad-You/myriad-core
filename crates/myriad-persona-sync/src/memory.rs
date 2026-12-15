//! What a memory carries beside its words, the same wherever it crosses:
//! in a snapshot ([`crate::entity::MemoryBody`], format version 4) and in
//! her log (`myriad_persona_log::payloads::MemoryWrite`, ABI 8).
//!
//! - **When it would come to mind** (`when`): a few moments it was kept
//!   for, as the writing side's extraction gave them (`chat_remember`'s
//!   `whenFor`): at most [`MAX_WHEN`], each at most [`WHEN_CHARS`].
//! - **When it happened** (`happened`, [`Happened`]): a day, a month or a
//!   year, or a stretch, maybe rough, as a node's entry says it
//!   (`myriad_merope::happened`). Not when it was said.
//! - **The originals it rests on** (`refs`): `<type>:<id>`, sorted, each
//!   once, at most [`MAX_REFS`], never a `memory:` (that names a memory row,
//!   not an original). The ids are the writing side's own.
//! - **Evidence** (`evidence`): opaque, at most [`MAX_EVIDENCE_CHARS`] in her
//!   log.
//!
//! These bounds and checks live here, below her log and the memory and node
//! rules, so every one of them reads the same values (`myriad_memory::record`,
//! `myriad_nodes::limits`, `myriad_persona_log::payloads` take them from
//! here).

pub use myriad_merope::happened::Happened;

use crate::token::{is_token, object_type};

/// How many moments a memory is kept for, and how long each is: the same
/// bounds as the extraction that writes them (`myriad_merope::cues`).
pub const MAX_WHEN: usize = myriad_merope::cues::KEPT;
pub const WHEN_CHARS: usize = myriad_merope::cues::CHARS;
/// Evidence is a quote or a small record of what it was, not the material.
pub const MAX_EVIDENCE_CHARS: usize = 4000;
/// References to originals on one memory, as on a node's span or entry.
pub const MAX_REFS: usize = 64;

/// The reference form that names a memory row: `memory:<id>`.
pub const MEMORY_REF: &str = "memory:";

/// Whether a reference points at an original (a message, a record…), not
/// at a memory row.
pub fn is_original(reference: &str) -> bool {
    !reference.starts_with(MEMORY_REF)
}

/// Whether `when` holds: at most [`MAX_WHEN`], none blank, each at most
/// [`WHEN_CHARS`] chars.
pub fn when_holds(when: &[String]) -> bool {
    when.len() <= MAX_WHEN
        && when
            .iter()
            .all(|one| !one.trim().is_empty() && one.chars().count() <= WHEN_CHARS)
}

/// Whether `refs` holds: at most [`MAX_REFS`], each a name
/// ([`crate::token::is_token`]) of the form `<type>:<id>` that points at an
/// original, sorted, each once.
pub fn refs_hold(refs: &[String]) -> bool {
    refs.len() <= MAX_REFS
        && refs
            .iter()
            .all(|one| is_token(one) && object_type(one).is_some() && is_original(one))
        && refs.windows(2).all(|pair| pair[0] < pair[1])
}

/// Whether `evidence` holds as her log carries it: not blank, at most
/// [`MAX_EVIDENCE_CHARS`] chars.
pub fn evidence_holds(evidence: &str) -> bool {
    !evidence.trim().is_empty() && evidence.chars().count() <= MAX_EVIDENCE_CHARS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned(items: &[&str]) -> Vec<String> {
        items.iter().map(|one| one.to_string()).collect()
    }

    #[test]
    fn when_is_a_few_short_moments() {
        assert!(when_holds(&[]));
        assert!(when_holds(&owned(&["有人问周末去哪玩时"])));
        assert!(!when_holds(&owned(&["a", "b", "c", "d"])));
        assert!(!when_holds(&owned(&[" "])));
        assert!(when_holds(&["字".repeat(WHEN_CHARS)]));
        assert!(!when_holds(&["字".repeat(WHEN_CHARS + 1)]));
    }

    #[test]
    fn refs_point_at_originals_sorted_and_once() {
        assert!(refs_hold(&owned(&[
            "message:a",
            "message:b",
            "record:run#3"
        ])));
        assert!(!refs_hold(&owned(&["message:b", "message:a"])));
        assert!(!refs_hold(&owned(&["message:a", "message:a"])));
        assert!(!refs_hold(&owned(&["memory:m1"])));
        assert!(!refs_hold(&owned(&["just-an-id"])));
        assert!(!refs_hold(&owned(&["message:\u{7}"])));
        let many: Vec<String> = (0..=MAX_REFS).map(|n| format!("message:{n:03}")).collect();
        assert!(!refs_hold(&many));
        assert!(refs_hold(&many[..MAX_REFS]));
    }

    #[test]
    fn evidence_is_not_blank_and_not_the_material() {
        assert!(evidence_holds("她说过下雨天要带伞"));
        assert!(!evidence_holds("  "));
        assert!(evidence_holds(&"字".repeat(MAX_EVIDENCE_CHARS)));
        assert!(!evidence_holds(&"字".repeat(MAX_EVIDENCE_CHARS + 1)));
    }
}
