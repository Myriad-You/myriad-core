//! One pass of a private talk, a step at a time ([`super::step`]), up to
//! what is to be committed: which lines it is of, what she is shown beside
//! them, what the model is asked of them and asked again, what of its
//! answers is looked at once more, and what they come to. From the site's
//! `chat_remember/settle_raw.rs`, `settle_raw/again.rs`, `known.rs`,
//! `already.rs`, `memory_nodes/placing.rs` and `memory_nodes/facts.rs`
//! (`shown_topics`), unchanged.
//!
//! It is written as it goes, from the top down (`flow`), over a [`Port`]
//! that gives back what was got already and stops at the first thing that
//! was not. So all that is kept between two steps is what it was begun with
//! and what was got since: each step goes over it from the beginning, and
//! where a pass is, is nowhere said and cannot be said wrongly. A state that
//! holds what was never wanted there is refused.
//!
//! Beside what is asked again of the lines left out, what is doubted is
//! looked at once more: two lanes ([`Lane`]), each gone through on its own.
//!
//! What it kept for good is put on her nodes once it is committed, apart from
//! it and gone over the same way ([`nodes`]).

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

use myriad_agent_rules::Concept;
use myriad_merope::settle_raw::RawDropped;
use myriad_nodes::stands::DueNodeIn;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use super::failure::Failure;
use super::given::{Said, Update};
use super::queue::At;
use super::step::{Done, Got, Lane, Next, Turn, Unfit};

mod again;
mod flow;
mod knows;
mod lines;
pub mod nodes;
mod place;
mod port;

pub use place::{InInbox, NotPlaced, Row, Write};
use port::Port;

/// A moment, told to another end in microseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Moment(pub At);

impl Serialize for Moment {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_i64(self.0.timestamp_micros())
    }
}
impl<'de> Deserialize<'de> for Moment {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        chrono::DateTime::from_timestamp_micros(i64::deserialize(from)?)
            .map(|at| Self(at.fixed_offset()))
            .ok_or_else(|| serde::de::Error::custom("no such moment"))
    }
}

/// A line gone over: when it was said, and its message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadLine {
    pub at: Moment,
    pub message: String,
}

/// A message a pass ended within, and how many of its parts are gone over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Partway {
    pub message: String,
    pub parts: usize,
}

/// What a pass is of: `owner`'s own talk with her, no group's.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Pass {
    /// Whose talk it is, and who it is billed to.
    pub owner: i32,
    /// Where what is not gone over begins, and the last line of the stretch.
    pub from: Moment,
    pub last: Moment,
    /// The lines gone over lately, and the message the last pass ended
    /// within.
    #[serde(default)]
    pub read: Vec<ReadLine>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub partway: Option<Partway>,
    pub placing: Placing,
}

/// How she is asked where a stretch goes on her nodes, in the host's words:
/// given to the model as they are.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Placing {
    pub system: String,
    pub schema: Value,
}

/// One message to be placed on her nodes, or what of it is theirs.
struct Message {
    message: String,
    theirs: bool,
    text: String,
    at: Moment,
}

/// What is read. What is hers of them is what may be said in front of them
/// alone.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "what",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum What {
    /// The last `atMost` lines of the talk before a moment: [`Read::Lines`],
    /// oldest first, as all lines are.
    LinesBefore { before: Moment, at_most: usize },
    /// The first `atMost` from a moment on: [`Read::Lines`].
    LinesFrom { from: Moment, at_most: usize },
    /// Who the site's owner is, if it has one: [`Read::SiteOwner`].
    SiteOwner,
    /// The audience her nodes of their talk are kept under, by who owns the
    /// site: [`Read::KeptUnder`].
    KeptUnder { site_owner: Option<i32> },
    /// Of these messages, those on her nodes of `audience` or in its inbox
    /// already: [`Read::OnNodes`].
    OnNodes {
        audience: String,
        messages: Vec<String>,
    },
    /// Where that node is now: [`Read::Landing`].
    Landing { audience: String, node: String },
    /// What time it is: [`Read::Now`].
    Now,
    /// How far from UTC her clock is at each of these: [`Read::Offsets`].
    HerClock { times: Vec<Moment> },
    /// What they asked her not to keep: [`Read::Asked`].
    AskedNotToKeep,
    /// Of these memories, those waiting for the second look:
    /// [`Read::Waiting`].
    AwaitingSecondLook { memories: Vec<String> },
    /// All she has about them: [`Read::Memories`].
    AboutThem,
    /// What `said` brings to mind of them: [`Read::Brought`].
    BroughtToMind { said: String, at_most: usize },
    /// Her nodes of `audience`: [`Read::Nodes`].
    Nodes { audience: String },
    /// What she said of herself that `talk` brings to mind: [`Read::Said`].
    SaidOfHerself { talk: String, at_most: usize },
    /// All she has about them, each by its id: [`Read::Kept`].
    KeptAboutThem,
    /// Where `memory` was put, if it was: [`Read::Place`].
    PlaceOf { memory: String },
    /// Where the memory whose place `memory` took was put: [`Read::Place`],
    /// none also where it took none's.
    PlaceBefore { memory: String },
    /// That node as it is folded: [`Read::FoldedNode`].
    FoldedNode { audience: String, node: String },
    /// Those: [`Read::FoldedNodes`].
    FoldedNodes {
        audience: String,
        nodes: Vec<String>,
    },
    /// All her nodes of `audience`, those gone too: [`Read::Heads`], the
    /// oldest first.
    Heads { audience: String },
    /// What stands on each of these, or stood: [`Read::StandingOn`].
    StandingOn {
        audience: String,
        nodes: Vec<String>,
    },
    /// Of these memories, those she still has: [`Read::Held`].
    StillHeld { memories: Vec<String> },
    /// When each of these was learned: [`Read::Learned`].
    LearnedOn { memories: Vec<String> },
    /// Of the memories she has about them, those `said` brings to mind:
    /// [`Read::Reminded`].
    RemindedOf { said: String, at_most: usize },
    /// The name their own node goes by: [`Read::TheirName`].
    TheirName,
    /// A key for a topic of its own, of no other's: [`Read::TopicKey`].
    NewTopicKey,
    /// Whether what stands of their life leaves this end now: [`Read::Sync`].
    SyncNow,
}

/// A line of the talk as it is kept, or a part of a long one.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Line {
    pub message: String,
    pub theirs: bool,
    pub text: String,
    pub at: Moment,
    /// Already gone over, or none of hers to keep here: context only.
    #[serde(default)]
    pub gone: bool,
    /// A line of a game they were playing.
    #[serde(default)]
    pub in_game: bool,
    /// Where in `text` (bytes) the words they passed on are, not their own.
    #[serde(default)]
    pub passed: Vec<Range<usize>>,
}

/// Something they asked her not to keep.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AskedBefore {
    pub id: String,
    pub text: String,
}

/// Something she has about them.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Memory {
    pub text: String,
    /// Kept for good from talks here: what going over one may change.
    #[serde(default)]
    pub for_good: bool,
    pub at: Moment,
    #[serde(default)]
    pub concepts: Vec<Concept>,
}

/// What a node of hers is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Topic,
    /// Something in progress.
    Task,
    Person,
    /// Not told of it: a stretch may go on it as on a topic, and it is shown
    /// beside none but for that.
    Untold,
    /// None the rules of her nodes know.
    Other,
}

/// One of her nodes, as it is shown beside a talk.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub id: String,
    /// What it is made from: told where facts are put on it ([`nodes`]), for
    /// none goes on one that has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    pub kind: Kind,
    pub name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    /// What is on it, newest first.
    #[serde(default)]
    pub holds: Vec<String>,
}

/// What was read.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Read {
    Lines(Vec<Line>),
    SiteOwner(Option<i32>),
    KeptUnder(String),
    /// Of each message there, the node its span is on; none, the inbox.
    OnNodes(BTreeMap<String, Option<String>>),
    /// Itself, or what it went into; none, it is gone.
    Landing(Option<String>),
    Now(Moment),
    /// Seconds east of UTC, one for each time.
    Offsets(Vec<i32>),
    Asked(Vec<AskedBefore>),
    Waiting(BTreeSet<String>),
    Memories(Vec<Memory>),
    Brought(Vec<String>),
    Nodes(Vec<Node>),
    Said(Vec<String>),
    Kept(Vec<nodes::Kept>),
    /// None, it was put nowhere yet, and not decided so.
    Place(Option<nodes::Place>),
    /// As `myriad_nodes::fold` writes it; none, there is no such node.
    FoldedNode(Option<Value>),
    /// By id, those there are.
    FoldedNodes(BTreeMap<String, Value>),
    Heads(Vec<nodes::Head>),
    /// Of each node asked of, in that order, who wrote each row there and of
    /// what item; none of one hidden, or forgotten.
    StandingOn(Vec<DueNodeIn>),
    Held(BTreeSet<String>),
    /// Of each still kept in any way.
    Learned(BTreeMap<String, Moment>),
    Reminded(Vec<nodes::Reminded>),
    TheirName(String),
    TopicKey(String),
    Sync(myriad_nodes::Sync),
    /// It could not be read; of [`What::KeptUnder`], [`What::Now`],
    /// [`What::HerClock`], [`What::NewTopicKey`] and [`What::SyncNow`], which
    /// are always at hand, never.
    Failed,
}

/// The messages something to keep rests on, and when the first was said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestsOn {
    pub first: At,
    pub messages: Vec<String>,
}

/// How many were dropped on the way, by why: counts, never words.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Dropped {
    pub parse: RawDropped,
    pub doubts_taken_back: usize,
    pub again_taken_back: usize,
    pub already_dropped: usize,
    pub not_to_keep_dropped: usize,
    pub kept_lasting: usize,
}

/// What a pass gives to be committed.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct ToCommit {
    /// Each change, by its own words alone: its lines are in `from` and
    /// `taken_back_in`.
    pub updates: Vec<Update>,
    /// Which of them are what they asked her not to keep.
    pub asked: BTreeSet<usize>,
    pub said: Vec<Said>,
    pub put_onto: Vec<String>,
    /// What is let go of is corrected to what she had for good.
    pub what_she_had: bool,
    /// The message that took back what an update lets go of, by its place.
    pub taken_back_in: BTreeMap<usize, String>,
    /// By what each thing to keep quotes.
    pub rests: BTreeMap<String, RestsOn>,
    /// Where the next pass begins; none, the stretch is gone over.
    pub rest: Option<At>,
    /// The lines it read, and the message it ended within.
    pub read: Vec<ReadLine>,
    pub partway: Option<Partway>,
    /// The messages they let go of whole.
    pub let_go: Vec<String>,
    /// For the memory bench: the lines of the pass each update comes from,
    /// or none known of any; how many lines were asked about again, and how
    /// many are accounted for nowhere all the same; and what was dropped.
    pub from: Vec<Vec<usize>>,
    pub asked_again: usize,
    pub left: usize,
    pub dropped: Dropped,
}

/// What a pass comes to: none, there is nothing of theirs to go over. An
/// `Err`: nothing of it is kept, and it is tried again.
pub type Outcome = Result<Option<ToCommit>, Failure>;

/// What was got on each lane, in order.
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Gots {
    pass: Vec<Got>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    doubts: Vec<Got>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    again: Vec<Got>,
}

impl Gots {
    /// None of a lane no pass has.
    fn of_mut(&mut self, lane: Lane) -> Option<&mut Vec<Got>> {
        match lane {
            Lane::Pass => Some(&mut self.pass),
            Lane::Doubts => Some(&mut self.doubts),
            Lane::Again => Some(&mut self.again),
            Lane::Nodes => None,
        }
    }
}

/// Where it is: what it was begun with, and what was got since.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Going {
    begun: Pass,
    got: Gots,
}

impl Going {
    pub(super) fn begin(begun: Pass) -> (Self, Next) {
        let got = Gots::default();
        let going = Self { begun, got };
        let next = going.next(Lane::Pass);
        (going, next.unwrap_or_default())
    }

    pub(super) fn step(&mut self, turn: Turn, got: Got) -> Result<Next, Unfit> {
        let on = self.got.of_mut(turn.lane).ok_or(Unfit)?;
        // What was given already, or is of a want not told yet.
        if turn.nth != on.len() {
            return Err(Unfit);
        }
        on.push(got);
        let next = self.next(turn.lane);
        if next.is_err()
            && let Some(on) = self.got.of_mut(turn.lane)
        {
            on.pop();
        }
        next
    }

    /// Gone over up to where nothing was got yet: what is to be done there,
    /// `stepped` being the lane something was just got on.
    fn next(&self, stepped: Lane) -> Result<Next, Unfit> {
        let Gots {
            pass,
            doubts,
            again,
        } = &self.got;
        let port = Port::new([pass, doubts, again, &[]]);
        let came = {
            let gone = pin!(flow::gone_over(port.on(Lane::Pass), &self.begun));
            gone.poll(&mut Context::from_waker(Waker::noop()))
        };
        // Got, and never wanted there.
        if !port.took_all() {
            return Err(Unfit);
        }
        if let Some(next) = port.next(stepped) {
            return Ok(next);
        }
        let beside = [Lane::Doubts, Lane::Again];
        if stepped == Lane::Pass {
            // Where it goes on side by side: nothing is told only there, and
            // so none of what is told before it is left out.
            let mut open = beside.into_iter().filter_map(|lane| port.next(lane));
            if let Some(first) = open.next() {
                return Ok(Next {
                    beside: open.next().map(Box::new),
                    ..first
                });
            }
        }
        let mut wants = match stepped {
            Lane::Pass => Vec::new(),
            lane => port.told(lane),
        };
        // This lane is over, and the other is not.
        if beside.into_iter().any(|lane| port.waits(lane)) {
            return Ok(Next {
                wants,
                ..Next::default()
            });
        }
        wants.extend(port.told(Lane::Pass));
        Ok(match (port.turn(Lane::Pass), came) {
            (None, Poll::Ready(outcome)) => Next {
                wants,
                done: Some(Done::Pass(Box::new(outcome))),
                ..Next::default()
            },
            (turn, _) => Next {
                wants,
                turn,
                within: port.within(Lane::Pass),
                ..Next::default()
            },
        })
    }
}
