//! How recall reaches an embedding model, the same on every end: how long
//! what is asked may take before recall goes by words, how many memories
//! without a vector go at once, and which models are asked by kind of text.
//! The ends hold the vectors and talk to the model; these are the numbers
//! and names they agree on. Moved from the site backend
//! (`services/agent/memory/meaning.rs`).

use std::time::Duration;

/// Past this, recall goes by words: a reply does not wait on meaning.
pub const ASK_WITHIN: Duration = Duration::from_secs(2);
/// Memories without a vector embedded in one batch, behind a reply.
pub const FILL_PER_ASK: usize = 63;
/// How long a batch behind a reply may take: memories without a vector are
/// embedded after the reply, not while it waits.
pub const FILL_BEHIND_WITHIN: Duration = Duration::from_secs(30);
/// A model served by kind of text works beside the end, a text at a time:
/// memories go to it in requests of this many, each well within
/// [`FILL_BEHIND_WITHIN`] even while chat lines are being embedded too.
pub const FILL_PIECE_BY_KIND: usize = 32;

/// Most pieces one run of the hourly upkeep goes through, giving every memory
/// in use a vector under the model in use (what a change of model leaves to
/// be done all at once rather than a batch behind each reply): a run ends,
/// the next upkeep goes on.
pub const FILL_EVERY_PIECES: usize = 400;
/// In that upkeep, failures one at a time, none given, after which the model
/// is taken as not answering: a piece that failed is tried a memory at a
/// time, so one memory it cannot embed does not hold up every one after it,
/// but a model that is down is not asked for each.
pub const FAILED_ALONE_IN_A_ROW: usize = 3;

/// What a text is to the model: what is asked, or what is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Asked,
    Kept,
}

/// Whether `model` is served by kind of text: asked as `<model>#q` for what
/// is asked and `<model>#d` for what is kept, so the server gives each the
/// prefix it was trained with; its vectors are kept under `model`. Mneme
/// Embedding (`mneme-…`), the recall model served beside an end, is served
/// so; a model elsewhere is asked under its own name, as ever. A changed
/// prefix or weights take a new name: vectors are known by the text, not by
/// how it was read.
pub fn by_kind(model: &str) -> bool {
    model.starts_with("mneme-")
}

/// The name `model` is asked under for a text of `kind`.
pub fn asked_as(model: &str, kind: Kind) -> String {
    match (by_kind(model), kind) {
        (true, Kind::Asked) => format!("{model}#q"),
        (true, Kind::Kept) => format!("{model}#d"),
        (false, _) => model.to_string(),
    }
}

/// How many memories go to the model in one request, of `missing`: all of
/// them together, or [`FILL_PIECE_BY_KIND`] at a time to a model served by
/// kind of text.
pub fn piece_for(model: &str, missing: usize) -> usize {
    if by_kind(model) {
        FILL_PIECE_BY_KIND
    } else {
        missing.max(1)
    }
}

// A piece is never more than a batch, and a batch behind a reply is given
// longer than a question.
const _: () = assert!(FILL_PIECE_BY_KIND <= FILL_PER_ASK);
const _: () = assert!(ASK_WITHIN.as_secs() < FILL_BEHIND_WITHIN.as_secs());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mneme_is_asked_by_kind_and_other_models_under_their_own_name() {
        assert!(by_kind("mneme-embedding-v1"));
        assert!(!by_kind("text-embedding-3-small"));
        assert!(!by_kind("my-mneme-embedding"));
        assert_eq!(
            asked_as("mneme-embedding-v1", Kind::Asked),
            "mneme-embedding-v1#q"
        );
        assert_eq!(
            asked_as("mneme-embedding-v1", Kind::Kept),
            "mneme-embedding-v1#d"
        );
        assert_eq!(
            asked_as("text-embedding-3-small", Kind::Asked),
            "text-embedding-3-small"
        );
        assert_eq!(
            asked_as("text-embedding-3-small", Kind::Kept),
            "text-embedding-3-small"
        );
    }

    #[test]
    fn mneme_takes_its_memories_thirty_two_at_a_time() {
        assert_eq!(piece_for("mneme-embedding-v1", 63), 32);
        assert_eq!(piece_for("mneme-embedding-v1", 5), 32);
        assert_eq!(piece_for("text-embedding-3-small", 63), 63);
        assert_eq!(piece_for("text-embedding-3-small", 0), 1);
    }
}
