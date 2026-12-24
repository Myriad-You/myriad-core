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
//! - **When its words changed** (`wordsAt`): when its text or kind last did,
//!   not when it was last touched. Whose words stand when two ends have
//!   other ones goes by it ([`WordsKey`]), in her log
//!   (`myriad_memory::ends`) and in a merge ([`crate::merge`]).
//!
//! These bounds and checks live here, below her log and the memory and node
//! rules, so every one of them reads the same values (`myriad_memory::record`,
//! `myriad_nodes::limits`, `myriad_persona_log::payloads` take them from
//! here).

pub use myriad_merope::happened::Happened;

use serde_json::json;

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

/// How many characters of a kind are kept: two that say the same this far
/// are the same kind.
pub const KIND_CHARS: usize = 16;

/// What a memory says, as two ends compare it and as it goes out: without
/// the blanks around it.
pub fn norm_text(text: &str) -> String {
    text.trim().to_string()
}

/// A memory's kind, as two ends compare it and as it goes out: its first
/// [`KIND_CHARS`] characters.
pub fn norm_kind(kind: &str) -> String {
    kind.chars().take(KIND_CHARS).collect()
}

/// Whether two versions of a memory say the same.
pub fn same_words(a_text: &str, a_kind: &str, b_text: &str, b_kind: &str) -> bool {
    a_text.trim() == b_text.trim()
        && a_kind
            .chars()
            .take(KIND_CHARS)
            .eq(b_kind.chars().take(KIND_CHARS))
}

/// Which of several versions of a memory's words stands: the greatest. When
/// they changed (milliseconds, held to the clock they are read by), then
/// their place in the log (a change not written yet is last: it is written
/// after every row there is), then the side that wrote them. So a change made
/// at the same moment as the words it changes, on a clock behind, still
/// comes after them.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct WordsKey {
    pub at: i64,
    pub order: u64,
    pub node: String,
}

/// A memory as it goes out, or as her log has it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outgoing {
    pub kind: String,
    pub text: String,
    pub cues: Vec<String>,
    pub speaker: Option<String>,
    pub source: Option<String>,
    pub when: Vec<String>,
    pub evidence: Option<String>,
    pub refs: Vec<String>,
    pub happened: Option<Happened>,
}

/// What an end was last in step with her log by. Who it came from, where it
/// was learned, when it comes to mind and what came with ABI 8 count only
/// once it has them, so a memory without keeps the digest it had before
/// there were any. When its words changed is not part of it: the same words
/// are the same.
pub fn out_digest(out: &Outgoing) -> String {
    let mut words = json!({
        "kind": out.kind,
        "text": out.text,
        "cues": out.cues,
    });
    if let Some(speaker) = &out.speaker {
        words["speaker"] = json!(speaker);
    }
    if let Some(source) = &out.source {
        words["source"] = json!(source);
    }
    if !out.when.is_empty() {
        words["when"] = json!(out.when);
    }
    if let Some(evidence) = &out.evidence {
        words["evidence"] = json!(evidence);
    }
    if !out.refs.is_empty() {
        words["refs"] = json!(out.refs);
    }
    if let Some(happened) = &out.happened {
        words["happened"] = json!(happened);
    }
    crate::digest(&words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_words_are_the_same_whatever_is_around_them() {
        assert!(same_words(" 养了一只猫\n", "fact", "养了一只猫", "fact"));
        assert!(!same_words("养了一只猫", "fact", "养了两只猫", "fact"));
        assert!(!same_words("养了一只猫", "fact", "养了一只猫", "lesson"));
        let long = "a_kind_with_a_very_long_name";
        assert_eq!(norm_kind(long).chars().count(), KIND_CHARS);
        assert!(same_words("x", long, "x", &norm_kind(long)));
        assert_eq!(norm_text(" 养了 一只猫 "), "养了 一只猫");
    }

    #[test]
    fn words_go_by_when_then_the_place_then_the_side() {
        let key = |at: i64, node: &str, order: u64| WordsKey {
            at,
            node: node.into(),
            order,
        };
        assert!(key(2, "a", 0) > key(1, "z", 9));
        assert!(key(1, "dev_a", 9) > key(1, "site", 0));
        assert!(key(1, "site", 2) > key(1, "site", 1));
        assert!(key(1, "dev_a", u64::MAX) > key(1, "site", 9));
    }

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
