//! What one thing going over a talk gives changes of what she knows: which
//! memories it takes the place of, whether she has it already, what waits
//! for a second look, and what is written. The host reads the rows before
//! each (what one wrote, the next sees) and writes what is said here; the
//! same words held already as it writes, and what fades past the limit, are
//! its own to see to.

use myriad_merope::{diary::compact_summary, not_to_keep::ASKED_SOURCE, own_said};

use crate::{
    record::{Kind, SHORT_NOTE_SOURCE, Speaker, normalize_content},
    sources::SAID_SOURCE,
};

/// Where what they said goes: a short note as they talk, or kept for good
/// once the stretch of talk is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    /// What they said lately: it takes back only other short notes; what she
    /// knows for good changes once the talk is gone over.
    Note,
    /// A line that only takes something back, saying nothing new, or
    /// corrects it to what she already knew for good: let go at once
    /// wherever it is kept.
    LetGo,
    /// Kept for good: it changes only what she knows for good.
    Lasting,
    /// Kept for good, as what they asked her not to keep from now on.
    Asked,
}

impl Keep {
    pub const ALL: [Self; 4] = [Self::Note, Self::LetGo, Self::Lasting, Self::Asked];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Note => "note",
            Self::LetGo => "letGo",
            Self::Lasting => "lasting",
            Self::Asked => "asked",
        }
    }

    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|keep| keep.as_str() == word)
    }

    /// The source its row is kept under.
    pub fn source(self) -> &'static str {
        match self {
            Self::Note | Self::LetGo => SHORT_NOTE_SOURCE,
            Self::Lasting => "chat",
            Self::Asked => ASKED_SOURCE,
        }
    }

    /// Kept for good, whichever way.
    pub fn for_good(self) -> bool {
        matches!(self, Self::Lasting | Self::Asked)
    }

    /// Whether it may take the place of a row of `source`. Going over
    /// changes what she knows for good from what they said here and what
    /// they asked: not what another end kept, nor an event.
    fn may_take(self, source: &str) -> bool {
        let said_here = source == "chat" || source == ASKED_SOURCE;
        match self {
            Self::Note => source == SHORT_NOTE_SOURCE,
            Self::LetGo => source == SHORT_NOTE_SOURCE || said_here,
            Self::Lasting | Self::Asked => said_here,
        }
    }
}

/// A memory held now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Held<'a> {
    pub id: &'a str,
    pub content: &'a str,
    pub source: &'a str,
}

/// One thing told: the fact, when there is one, and what of what she knew
/// it takes the place of, in those words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Told<'a> {
    pub fact: Option<&'a str>,
    pub supersedes: &'a [String],
    /// The short notes it was put together from.
    pub settling: &'a [String],
    pub keep: Keep,
}

/// Who may hear a row that is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeardBy {
    /// Those it was said in front of.
    Here,
    /// Held everywhere, repeated nowhere.
    NoOne,
    /// Hers, belonging to no one.
    Own,
    /// As what she said of herself is ([`own_said::kept_for`]).
    AsOwnSaid,
}

impl HeardBy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Here => "here",
            Self::NoOne => "noOne",
            Self::Own => "own",
            Self::AsOwnSaid => "asOwnSaid",
        }
    }
}

/// How a new row is written; its words, evidence and concepts are the
/// host's to give.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Insert {
    pub kind: Kind,
    pub source: &'static str,
    pub speaker: Speaker,
    pub importance: f64,
    pub heard_by: HeardBy,
}

/// What holds the fact now. The rows it takes the place of point at it.
#[derive(Debug, Clone, PartialEq)]
pub enum Then {
    /// A new row. Written, its cues, when it was first said and the lines it
    /// is of go with it.
    Insert(Insert),
    /// The row `by` already says it: the lines it is of are noted there.
    /// `held_to`: asked for again, so it no longer waits to be let go.
    Held { by: String, held_to: bool },
    /// Nothing. `hold`: taken back plainly, what goes waits for a second
    /// look before it is forgotten on her nodes too; a correction in a line
    /// that keeps a new fact beside it is no taking back.
    LetGo { hold: bool },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    /// Retired as `superseded`.
    pub superseded: Vec<String>,
    /// Short notes it keeps for good, retired as `settled`.
    pub settled: Vec<String>,
    pub then: Then,
    /// Whether what she knows changed.
    pub applied: bool,
    /// Lines older than this one change nothing from now on.
    pub mark: bool,
}

/// What [`apply_one`] says, in the order it is written.
#[derive(Debug, Clone, PartialEq)]
pub struct Applied {
    /// What they asked her not to keep, theirs to let her keep again only
    /// once a second look agrees that they do.
    pub hold_asked: Vec<String>,
    /// None: nothing else changes.
    pub change: Option<Change>,
}

/// What `told` changes of what she knows of them: `held`, what may be said
/// here, newest first; and `asked`, what they asked her not to keep, which
/// holds wherever it was asked and is taken back wherever they do.
pub fn apply_one(held: &[Held], asked: &[Held], told: &Told) -> Applied {
    let keep = told.keep;
    let mut rows: Vec<(&Held, String)> = Vec::new();
    for row in held {
        rows.push((row, compact_summary(row.content)));
    }
    for row in asked {
        if !rows.iter().any(|(one, _)| one.id == row.id) {
            rows.push((row, compact_summary(row.content)));
        }
    }
    let lasting_fact =
        keep.for_good() && (told.fact).is_some_and(|fact| !normalize_content(fact).is_empty());
    let mut hold_asked = Vec::new();
    let mut superseded = Vec::new();
    let mut settled = Vec::new();
    let mut by = None;
    for (row, content) in &rows {
        let same = told.fact == Some(content.as_str());
        let id = || row.id.to_string();
        // What it names that is not its to change, or no longer there, is
        // left out of it: the fact it tells is kept all the same.
        if keep.may_take(row.source) && told.supersedes.contains(content) {
            if row.source == ASKED_SOURCE && told.fact.is_none() {
                hold_asked.push(id());
            } else {
                superseded.push(id());
            }
        } else if lasting_fact
            && row.source == SHORT_NOTE_SOURCE
            && (told.settling.iter().any(|note| note == row.id) || same)
        {
            // A short note is not what she already knows for good: the fact
            // takes its place.
            settled.push(id());
        } else if same
            && (!keep.for_good() || row.source != SHORT_NOTE_SOURCE)
            && (keep != Keep::Asked || row.source == ASKED_SOURCE)
        {
            // A short note is not taken of what she already knows anywhere;
            // what is kept for good is not kept twice there.
            by = Some(id());
        }
    }
    if told.fact.is_none() && superseded.is_empty() {
        return Applied {
            hold_asked,
            change: None,
        };
    }
    let then = match (told.fact, by) {
        (Some(_), None) => Then::Insert(Insert {
            kind: Kind::Fact,
            source: keep.source(),
            speaker: Speaker::User,
            importance: if keep == Keep::Asked { 1.0 } else { 0.6 },
            heard_by: match keep {
                Keep::Asked => HeardBy::NoOne,
                _ => HeardBy::Here,
            },
        }),
        (_, Some(by)) => Then::Held {
            by,
            held_to: keep == Keep::Asked,
        },
        (None, None) => Then::LetGo {
            hold: keep != Keep::Note,
        },
    };
    let applied = !superseded.is_empty() || matches!(then, Then::Insert(_));
    Applied {
        hold_asked,
        change: Some(Change {
            superseded,
            settled,
            then,
            applied,
            mark: applied && !keep.for_good(),
        }),
    }
}

/// Something of hers a talk gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hers<'a> {
    /// What she told them and would remember having said.
    Said(&'a str),
    /// What she said of herself.
    OfHerself(&'a str),
    /// What they put her onto: about the thing, no one named.
    PutOnto(&'a str),
}

/// How it is written, unless she has it: `held` is what she has of its kind
/// (of [`Hers::OfHerself`], what those here may hear, and each one before
/// it in the same talk). What she told them is written each time, the same
/// words held already being the host's to see to.
pub fn apply_hers(held: &[String], one: Hers) -> Option<Insert> {
    let has = |text: &str| held.iter().any(|held| held == text);
    let (kind, source, heard_by) = match one {
        Hers::Said(_) => (Kind::Fact, SAID_SOURCE, HeardBy::Here),
        Hers::OfHerself(text) if !has(text) => {
            (Kind::Knowledge, own_said::SOURCE, HeardBy::AsOwnSaid)
        }
        Hers::PutOnto(text) if !has(text) => (Kind::Knowledge, "heard", HeardBy::Own),
        Hers::OfHerself(_) | Hers::PutOnto(_) => return None,
    };
    Some(Insert {
        kind,
        source,
        speaker: Speaker::Agent,
        importance: 0.4,
        heard_by,
    })
}
