//! How going over a stretch failed, and what that says of trying it again.

use std::fmt;

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// How asking a model failed, in the words hosts keep it by; never what its
/// source said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    Unavailable,
    Timeout,
    Transport,
    Upstream,
    RateLimited,
    Rejected,
    /// Refused, it may be for what was shown, it may be for who asks.
    Refused,
    InvalidOutput,
    StreamInterrupted,
    Quota,
    /// Stopped at its output limit: not the whole of it, and not read.
    CutOff,
    Unknown,
}

impl Model {
    pub const ALL: [Self; 12] = [
        Self::Unavailable,
        Self::Timeout,
        Self::Transport,
        Self::Upstream,
        Self::RateLimited,
        Self::Rejected,
        Self::Refused,
        Self::InvalidOutput,
        Self::StreamInterrupted,
        Self::Quota,
        Self::CutOff,
        Self::Unknown,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unavailable => "model_unavailable",
            Self::Timeout => "model_timeout",
            Self::Transport => "model_transport",
            Self::Upstream => "model_upstream",
            Self::RateLimited => "model_rate_limited",
            Self::Rejected => "model_rejected",
            Self::Refused => "model_refused",
            Self::InvalidOutput => "model_invalid_output",
            Self::StreamInterrupted => "model_stream_interrupted",
            Self::Quota => "model_quota",
            Self::CutOff => "model_cut_off",
            Self::Unknown => "model_unknown_failure",
        }
    }

    /// The failure `word` names; none for a word that names none.
    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|one| one.as_str() == word)
    }

    /// Whether asking again soon may do.
    pub fn retryable(self) -> bool {
        matches!(
            self,
            Self::Timeout
                | Self::Transport
                | Self::Upstream
                | Self::StreamInterrupted
                | Self::CutOff
        )
    }

    /// Asked, with no answer that will do, for what it was shown: none that
    /// reads, or refused. Not that it could not be asked now.
    pub fn of_what_was_shown(self) -> bool {
        matches!(self, Self::Refused | Self::InvalidOutput | Self::CutOff)
    }
}

/// By its word ([`Model::as_str`]).
impl Serialize for Model {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(self.as_str())
    }
}
impl<'de> Deserialize<'de> for Model {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let word = String::deserialize(from)?;
        Self::named(&word).ok_or_else(|| D::Error::custom("no such failure"))
    }
}

/// How a stretch failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Model(Model),
    /// What they asked her not to keep could not be told of it: tried again
    /// for that alone, its own tries not spent on it.
    NotTold(Model),
    /// Not all of it could be asked about now (`last`), and of what was, one
    /// got no answer that will do (`shown`): tried again as the first,
    /// counted as the second.
    Unreached {
        last: Model,
        shown: Model,
    },
    Storage,
}

impl Failure {
    pub(super) fn retryable(self) -> bool {
        match self {
            Self::Model(failure) | Self::Unreached { last: failure, .. } => failure.retryable(),
            Self::NotTold(_) => false,
            Self::Storage => true,
        }
    }

    pub(super) fn not_told(self) -> bool {
        matches!(self, Self::NotTold(_))
    }

    /// The model answered, but not in a way that could be read.
    pub(super) fn unreadable(self) -> bool {
        self == Self::Model(Model::InvalidOutput)
    }

    /// What it counts as towards giving up, if at all: of what was shown,
    /// whatever else could not be asked about.
    pub(super) fn counted(self) -> Option<Model> {
        match self {
            Self::Model(failure) | Self::NotTold(failure) if failure.of_what_was_shown() => {
                Some(failure)
            }
            Self::Unreached { shown, .. } => Some(shown),
            _ => None,
        }
    }
}

/// By its word.
impl Serialize for Failure {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.collect_str(self)
    }
}

/// The word a job's outcome is kept by.
impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Model(failure) | Self::Unreached { last: failure, .. } => {
                f.write_str(failure.as_str())
            }
            Self::NotTold(failure) => write!(f, "not_told_{}", failure.as_str()),
            Self::Storage => f.write_str("storage_failed"),
        }
    }
}
