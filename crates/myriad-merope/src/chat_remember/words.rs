//! Which of their words are worth going over: what of a line is theirs to
//! keep from, whether there is enough in it, and whether it says anything
//! she has not. From the site's `merope/chat_remember.rs`, `ingest/mod.rs`
//! and `settle_raw/lines.rs`, unchanged.

use super::MIN_USER_CHARS;
use crate::diary::{compact_summary, redact_event_text};

/// Longer than this, a line is no single assertion to take whole.
const USER_TEXT_CHARS: usize = 2_000;

/// Compact a candidate persona-memory fact and skip empty or duplicate text.
///
/// `existing` is already-stored remember content for this addressee.
/// Comparison uses the same compact form an event is written down in.
pub fn persona_remember_insert(candidate: &str, existing: &[String]) -> Option<String> {
    let compact = compact_summary(candidate);
    if compact.is_empty() {
        return None;
    }
    let duplicate = existing.iter().any(|fact| compact_summary(fact) == compact);
    if duplicate { None } else { Some(compact) }
}

/// Their words as they are kept from: no secret, runs of space as one.
pub fn memory_user_text(text: &str) -> Option<String> {
    let text = said_plainly(text);
    // Refuse an oversized assertion rather than turning a truncated prefix into
    // a fact. A missing final negation must never authorize a memory rewrite.
    (!text.is_empty() && text.chars().count() <= USER_TEXT_CHARS).then_some(text)
}

pub fn should_extract_chat_remember(user_text: &str) -> bool {
    should_extract_chat_remember_against(user_text, &[])
}

/// Whether there is anything in their line to ask a model about, beside
/// what she has (`existing`).
pub fn should_extract_chat_remember_against(user_text: &str, existing: &[String]) -> bool {
    let Some(compact) = memory_user_text(user_text) else {
        return false;
    };
    if compact.chars().filter(|ch| ch.is_alphanumeric()).count() < MIN_USER_CHARS {
        return false;
    }
    // Do not deduplicate a long utterance by its first 240 characters: a
    // correction can occur at the end, after repeating the previous fact.
    compact.chars().count() > 240 || persona_remember_insert(&compact, existing).is_some()
}

/// Their words as a stretch holds them: however long, when there is enough
/// in them to be gone over.
pub fn words_of(text: &str) -> Option<String> {
    let words = said_plainly(text);
    (should_extract_chat_remember(&words) || words.chars().count() > USER_TEXT_CHARS)
        .then_some(words)
}

fn said_plainly(text: &str) -> String {
    super::one_spaced(&redact_event_text(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stretch holds a line however long; a single line is taken whole or
    /// not at all.
    #[test]
    fn a_long_line_is_held_by_a_stretch_and_refused_alone() {
        let long = "我".repeat(2_001);
        assert_eq!(words_of(&long), Some(long.clone()));
        assert_eq!(memory_user_text(&long), None);
        assert!(!should_extract_chat_remember(&long));
        let longest = "我".repeat(2_000);
        assert_eq!(memory_user_text(&longest), Some(longest.clone()));
        assert!(should_extract_chat_remember(&longest));
    }

    #[test]
    fn a_word_or_only_marks_are_too_little() {
        for text in ["对", "……！！", "   ", "", "{\"a\": \"晚上想打游戏\"}"] {
            assert_eq!(words_of(text), None, "{text}");
        }
        assert_eq!(
            words_of("  我吃素\n password=abc 真的 "),
            Some("我吃素 真的".into())
        );
    }

    /// Said again, it is nothing new; past what a fact holds, what follows
    /// may be.
    #[test]
    fn what_she_has_is_not_asked_about_again_but_for_a_long_line() {
        let had = ["晚上想打独立游戏".to_string()];
        assert!(!should_extract_chat_remember_against(
            " 晚上想打独立游戏 ",
            &had
        ));
        assert!(should_extract_chat_remember_against("早上喝美式", &had));
        let again = "以前喜欢咖啡".repeat(41);
        assert!(should_extract_chat_remember_against(
            &again,
            &[compact_summary(&again)]
        ));
    }
}
