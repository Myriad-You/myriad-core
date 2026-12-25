//! Going over something a step at a time. The core says what it wants of
//! the host ([`Want`]); the host does it and comes back with what it got
//! ([`Got`]), until it is done. Between the two there is only [`State`], a
//! value: nothing is asked, waited for or timed here.
//!
//! What a step wants is done in the order given. Some is only told; the
//! one thing beside them, the last, is what the next step is given.
//!
//! Where two things go on side by side ([`Lane`]) each is gone through on
//! its own, and what was got says which want it is of ([`Turn`]): two asks
//! can be out at once, and both come back as an answer.
//!
//! Some of it has a time of its own ([`Next::within`]): what is wanted within
//! it is let go of once that is up, whatever it is doing ([`Got::Cut`]).
//!
//! Her mind is held by the host and never here: a step only says when it is
//! to be ([`Want::HoldMind`], [`Want::LetGoMind`]). The host lets go of it by
//! itself too, where what it was held for is cut off, breaks, is over, or is
//! let go of.
//!
//! A [`State`], a [`Want`] and a [`Got`] hold what people said, so none of
//! them prints itself.

use std::time::Duration;

use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value;

use super::failure::{Failure, Model};
use super::not_to_keep::{Counts, Going, NotToKeep, Outcome};
use super::pass::{self, NotPlaced, Pass, Read, What, Write, nodes};

/// Who is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Voice {
    /// The fast judging model.
    Judge,
    /// Her voice, keeping what was said.
    Keeping,
}

/// How a JSON answer is held to its schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Shape {
    /// By the provider, where it takes a schema as a matter of course.
    ByProvider,
    /// By the provider wherever it can.
    Strict,
    /// Said in the prompt alone.
    InPrompt,
}

/// How long a provider keeps a cached part after it was last used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kept {
    Minutes,
    Hour,
}

/// The part of a system prompt the provider caches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Cached {
    /// Where what changes from call to call begins: its first appearance.
    /// None: the whole of it is the same.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub until: Option<&'static str>,
    /// What calls of this kind are kept on one provider by: never anything
    /// of whom it is for.
    pub session: &'static str,
    pub kept: Kept,
}

/// A model asked once, for JSON.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ask {
    /// What it is called where it is billed and counted.
    pub operation: &'static str,
    pub voice: Voice,
    /// Billed to, and as part of what.
    pub owner: i32,
    pub source: &'static str,
    pub shape: Shape,
    /// It is an answer once [`Note::Judged`] says so, and not because it
    /// came.
    pub read_by_asker: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cached: Option<Cached>,
    /// Tokens of output at most, thinking included; none: as by default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_at_most: Option<u32>,
    /// How long it may take.
    #[serde(serialize_with = "micros")]
    pub within: Duration,
    /// Let go of after so long whatever it is doing, and so failed by time.
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "some_micros"
    )]
    pub cut_after: Option<Duration>,
    pub system: String,
    pub input: String,
    pub schema_name: &'static str,
    pub schema: Value,
}

/// Something the host is only told.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Note {
    /// The answer to what was asked last read as one. What is refused all
    /// the while others are judged is given up on by it.
    Judged,
    /// So many lines of theirs, accounted for nowhere, are asked about again.
    AskedAgain { lines: usize },
    /// So many are accounted for nowhere all the same: they stay as said.
    LeftOut { lines: usize },
    /// What was asked again could not be judged by what they asked her not
    /// to keep, and none of its `items` is kept.
    NotJudged { items: usize, why: Failure },
    /// What is counted of telling what they asked her not to keep; cut off
    /// in the middle of it, as far as it went.
    Counted(Counts),
    /// A stretch, or some of it, is not on her nodes.
    NotPlaced { why: NotPlaced },
    /// Of what a stretch kept for good, put on her nodes, and of how their
    /// life stands.
    Nodes(nodes::Told),
}

/// A time the host keeps, by what it is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Deadline {
    /// Of all of a pass but for its end.
    Pass,
    /// Of looking once more whether something was taken back; begun again
    /// with each such look.
    Look,
    /// Of placing a stretch on her nodes: what is wanted within it is cut off
    /// there ([`Next::within`]).
    Place,
}

/// What the host is to do.
#[derive(Serialize)]
#[serde(tag = "want", rename_all = "camelCase")]
pub enum Want {
    /// Answered by [`Got::Answer`].
    Ask(Box<Ask>),
    /// Nothing till so long has passed: [`Got::Waited`]. Apart from the ask
    /// after it, for how much time is left is seen once it is over.
    Wait {
        #[serde(serialize_with = "micros")]
        long: Duration,
    },
    /// How long is left, at this moment, of the time it was begun with:
    /// [`Got::Left`].
    TimeLeft,
    /// From this moment on `after` more, kept as `deadline`: [`Got::Started`].
    StartDeadline {
        deadline: Deadline,
        #[serde(serialize_with = "micros")]
        after: Duration,
    },
    /// How long is left, at this moment, until `more` after `deadline`:
    /// [`Got::Left`].
    LeftUntil {
        deadline: Deadline,
        #[serde(serialize_with = "micros")]
        more: Duration,
    },
    /// Something read: [`Got::Read`].
    Read(What),
    /// Something written: [`Got::Wrote`], but where it says otherwise.
    Write(Write),
    /// Her mind held by the host, if it is there: [`Got::Mind`].
    HoldMind,
    /// And let go of: only told, as a note is. Not told where the host does
    /// it by itself.
    LetGoMind,
    Note {
        what: Note,
    },
}

/// What came of what was wanted.
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Got {
    /// None once the time is past.
    Left(#[serde(with = "in_micros")] Duration),
    /// The answer as it came, or how it failed: never what its source said.
    Answer(Result<String, Model>),
    Waited,
    Started,
    Read(Read),
    /// Whether her mind is held here now.
    Mind(bool),
    /// Whether it is written.
    Wrote(bool),
    /// So many of the rows of [`Write::PutOnNodes`] are; not written at all,
    /// [`Got::Wrote`] says so.
    WroteRows(usize),
    /// The time of what it was wanted within is up, and it is let go of:
    /// nothing came of it, and her mind is no longer held.
    Cut,
}

/// What is gone through on its own, each want of it after the one before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Lane {
    /// A pass, up to what is to be committed.
    Pass,
    /// In it, whether what it doubts was taken back.
    Doubts,
    /// Beside that, what is asked again of the lines left out.
    Again,
    /// After it is committed: put on her nodes, and how things stand.
    Nodes,
}

/// Which want something is: the `nth` of its lane, from nought.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Turn {
    pub lane: Lane,
    pub nth: usize,
}

/// What it comes to.
pub enum Done {
    NotToKeep(Outcome),
    Pass(Box<pass::Outcome>),
    Nodes(Box<nodes::Outcome>),
}

/// What is to be done next. With neither `turn` nor `done` where turns are
/// told, this lane is over, and what comes next is told on the other.
#[derive(Default)]
pub struct Next {
    pub wants: Vec<Want>,
    /// Of a pass, which want the last of them is: given back with what was
    /// got.
    pub turn: Option<Turn>,
    /// The time the last of them is cut off at, begun before
    /// ([`Want::StartDeadline`]): not done by then, it is let go of, her mind
    /// with it, and [`Got::Cut`] is what was got.
    pub within: Option<Deadline>,
    /// Begun beside this, on a lane of its own: both are gone through side by
    /// side, this one first.
    pub beside: Option<Box<Next>>,
    /// With it, all that is wanted is told only.
    pub done: Option<Done>,
}

/// Where it is, between one step and the next: kept by the host as it is,
/// in memory only.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    NotToKeep(Box<Going>),
    Pass(Box<pass::Going>),
    Nodes(Box<nodes::Going>),
}

/// What was got is not what was wanted, or the state is none of ours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unfit;

/// Begins on what they asked her not to keep.
pub fn not_to_keep(asked: NotToKeep) -> (State, Next) {
    let (going, next) = Going::begin(asked);
    (State::NotToKeep(Box::new(going)), next)
}

/// Begins on a pass of a private talk.
pub fn pass(begun: Pass) -> (State, Next) {
    let (going, next) = pass::Going::begin(begun);
    (State::Pass(Box::new(going)), next)
}

/// Begins on putting what a stretch kept for good on her nodes, or on how
/// their life stands by what is there. [`Unfit`]: it is no private talk's.
pub fn nodes(begun: nodes::Begun) -> Result<(State, Next), Unfit> {
    let (going, next) = nodes::Going::begin(begun)?;
    Ok((State::Nodes(Box::new(going)), next))
}

/// On from `state` with what it got, of `turn` where it told one.
pub fn step(state: &mut State, turn: Option<Turn>, got: Got) -> Result<Next, Unfit> {
    match (state, turn) {
        (State::NotToKeep(going), None) => going.step(got),
        (State::Pass(going), Some(turn)) => going.step(turn, got),
        (State::Nodes(going), Some(turn)) => going.step(turn, got),
        _ => Err(Unfit),
    }
}

fn micros<S: Serializer>(long: &Duration, to: S) -> Result<S::Ok, S::Error> {
    to.serialize_u64(u64::try_from(long.as_micros()).unwrap_or(u64::MAX))
}

fn some_micros<S: Serializer>(long: &Option<Duration>, to: S) -> Result<S::Ok, S::Error> {
    match long {
        Some(long) => micros(long, to),
        None => to.serialize_none(),
    }
}

/// A length of time as whole microseconds.
mod in_micros {
    use std::time::Duration;

    use serde::{Deserialize, Deserializer};

    pub(super) use super::micros as serialize;

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Duration, D::Error> {
        u64::deserialize(from).map(Duration::from_micros)
    }
}
