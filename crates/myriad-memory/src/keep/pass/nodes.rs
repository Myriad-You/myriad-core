//! What a stretch of a private talk kept for good, once it is committed, put
//! on her nodes, and how their life stands now (「现在」) by it, a step at a
//! time ([`super::super::step`]). From the site's `memory_nodes/facts.rs`,
//! `standing.rs` and `standing_batch.rs`, unchanged; the rows of a node are
//! `myriad_nodes::entries`', what is asked of how things stand and how an
//! answer is read `myriad_nodes::stands`'.
//!
//! Two ways in ([`Of`]): what was committed, put on her nodes first; and
//! facts that are on them already, for how their life stands alone.
//!
//! It is all on one lane ([`Lane::Nodes`]), each thing after the one before,
//! with no deadline: what is asked and not answered is asked again after a
//! wait. Each write is one of its own, so what fails leaves what was written
//! before it. Nothing here is tried again later.
//!
//! Gone over as a pass is (`super`): from the beginning at each step, over a
//! [`Port`].

use std::collections::BTreeMap;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use myriad_merope::happened::Standing;
use myriad_merope::topics::GoesUnder;
use myriad_nodes::key::Key;
use myriad_nodes::stands::Left;
use myriad_nodes::{NodeError, SaidBy, entries};
use myriad_persona_log::row::Audience;
use serde::{Deserialize, Serialize};

use super::super::step::{Done, Got, Lane, Next, Turn, Unfit};
use super::port::{OnLane, Port};

mod port;
mod put;
mod stands;

/// What is put on her nodes, or was: `owner`'s own talk with her, no
/// group's.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Begun {
    /// Whose talk it is, and who it is billed to.
    pub owner: i32,
    /// What her nodes of it are kept under, by who owns the site.
    pub audience: String,
    pub of: Of,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Of {
    /// What a stretch kept for good, written: put on her nodes, and then how
    /// their life stands. Her mind is held for it, and let go of at its end.
    Committed {
        /// The key of their own node there.
        their_key: String,
        /// Each fact committed, in order; what is only taken back is none.
        facts: Vec<Committed>,
    },
    /// Facts put where they go before: only how their life stands. The host
    /// holds her mind already, and goes on holding it to the end: neither
    /// is said here.
    Put(Vec<Fact>),
}

/// A fact as it was committed.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Committed {
    /// By its words: the memory it became is found by them.
    pub fact: String,
    /// Where it goes; none where that was not told, and it is sorted later.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topic: Option<GoesUnder>,
    #[serde(default, skip_serializing_if = "Standing::is_empty")]
    pub standing: Standing,
}

/// A memory of theirs that was put where it goes.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fact {
    pub memory: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Standing::is_empty")]
    pub standing: Standing,
    /// It took the place of something she knew.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub replaced: bool,
}

/// One of the memories she has about them.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Kept {
    pub id: String,
    pub text: String,
    /// Kept for good from talks here.
    #[serde(default)]
    pub for_good: bool,
    /// She said it, and not they.
    #[serde(default)]
    pub hers: bool,
}

/// Something brought to mind: which memory, and its words.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reminded {
    pub id: String,
    pub text: String,
}

/// How a memory was put.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum How {
    Node,
    /// On their own node: it is only about them.
    About,
    /// On none, decided.
    Nowhere,
}

/// Where a memory was put.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Place {
    pub how: How,
    /// The node it is on; never of one put nowhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
}

/// Where `memory` is put, kept with the rows that put it there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Placement {
    pub memory: String,
    #[serde(flatten)]
    pub at: Place,
}

/// What a node of hers goes by and how it is: those gone are among them.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Head {
    pub id: String,
    #[serde(default)]
    pub key: Option<String>,
    /// `topic`, `task`, `person`…, as the fold tells it.
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub aliases: Vec<String>,
    /// `active`, `absorbed`, `forgotten`…, as the fold tells it.
    pub status: String,
}

/// Something the host is only told, to count and to log: ids, keys and
/// counts, no words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Told {
    /// What was to be put on `node` is not, as the host was told; the rest
    /// goes on.
    NotPut { node: String },
    /// What was asked for the `asked`th time was not answered, and is asked
    /// again.
    AskedAgain {
        operation: &'static str,
        asked: usize,
    },
    /// Nor the last time.
    Unanswered {
        operation: &'static str,
        asked: usize,
    },
    /// So nothing is written of it: of a node to be built, or of the facts.
    NoAnswer { building: bool },
    /// Its answer read as nothing.
    Unreadable { building: bool },
    /// Of the answer building `node`, so many items are kept, and so many
    /// left out, by why.
    ItemsLeftOut {
        node: String,
        kept: usize,
        dropped: BTreeMap<String, usize>,
    },
    /// Part of another's life than the one `memory` tells of, and left as it
    /// is; which it was is not told of several facts at once.
    LeftAsItIs {
        #[serde(skip_serializing_if = "Option::is_none")]
        memory: Option<String>,
        left: Vec<Left>,
    },
    /// How things stand could not be written on `node`, as the host was
    /// told; the rest goes on.
    NotWritten { node: String },
}

/// Why it went no further: nothing said.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Why {
    /// Her mind is on another device.
    MindElsewhere,
    /// Something could not be read or written, as the host was told.
    Failed,
    /// Something does not hold to a rule of her nodes: which.
    Refused(String),
}

impl From<NodeError> for Why {
    fn from(error: NodeError) -> Self {
        Self::Refused(error.to_string())
    }
}

/// How far it came.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Came {
    /// How many facts are put where they go now, nowhere among it.
    pub placed: usize,
    /// How many rows say how their life stands now; or why that ended before
    /// it was over, whatever was written of it before.
    pub written: Result<usize, Why>,
}

/// An `Err`: ended before all the facts were put where they go, whatever was
/// put before, and nothing is said of how their life stands.
pub type Outcome = Result<Came, Why>;

/// Where it is: what it was begun with, and what was got since.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Going {
    begun: Begun,
    got: Vec<Got>,
}

impl Going {
    /// Refused of what is no private talk's, or a key that is no person's.
    pub(in super::super) fn begin(begun: Begun) -> Result<(Self, Next), Unfit> {
        if !matches!(Audience::parse(&begun.audience), Ok(Audience::Personal(_))) {
            return Err(Unfit);
        }
        if let Of::Committed { their_key, .. } = &begun.of
            && !matches!(Key::parse(their_key), Ok(Key::Person(_)))
        {
            return Err(Unfit);
        }
        let got = Vec::new();
        let going = Self { begun, got };
        let next = going.next()?;
        Ok((going, next))
    }

    pub(in super::super) fn step(&mut self, turn: Turn, got: Got) -> Result<Next, Unfit> {
        // What was given already, or is of a want not told yet.
        if turn.lane != Lane::Nodes || turn.nth != self.got.len() {
            return Err(Unfit);
        }
        self.got.push(got);
        let next = self.next();
        if next.is_err() {
            self.got.pop();
        }
        next
    }

    /// Gone over up to where nothing was got yet: what is to be done there.
    fn next(&self) -> Result<Next, Unfit> {
        let port = Port::new([&[], &[], &[], &self.got]);
        let came = {
            let gone = pin!(gone_over(port.on(Lane::Nodes), &self.begun));
            gone.poll(&mut Context::from_waker(Waker::noop()))
        };
        // Got, and never wanted there.
        if !port.took_all() {
            return Err(Unfit);
        }
        if let Some(next) = port.next(Lane::Nodes) {
            return Ok(next);
        }
        let Poll::Ready(outcome) = came else {
            return Err(Unfit);
        };
        Ok(Next {
            wants: port.told(Lane::Nodes),
            done: Some(Done::Nodes(Box::new(outcome))),
            ..Next::default()
        })
    }
}

async fn gone_over(on: OnLane<'_>, begun: &Begun) -> Outcome {
    let nothing = Came {
        placed: 0,
        written: Ok(0),
    };
    if begun.owner <= 0 {
        return Ok(nothing);
    }
    match &begun.of {
        Of::Committed { their_key, facts } => {
            if !on.hold_mind().await {
                return Err(Why::MindElsewhere);
            }
            let came = committed(on, begun, their_key, facts).await;
            on.let_go_mind();
            came
        }
        Of::Put(facts) => Ok(Came {
            written: stands::after(on, begun, facts).await,
            ..nothing
        }),
    }
}

async fn committed(on: OnLane<'_>, begun: &Begun, their_key: &str, facts: &[Committed]) -> Outcome {
    let facts = put::found(on, facts).await?;
    let placed = put::put(on, &begun.audience, their_key, &facts).await?;
    let facts: Vec<Fact> = facts.into_iter().map(|one| one.fact).collect();
    // What it does to how their life stands now.
    let written = stands::after(on, begun, &facts).await;
    Ok(Came { placed, written })
}

/// A fact to be put where it goes.
struct Putting {
    fact: Fact,
    said_by: SaidBy,
    goes: entries::Placement,
}
