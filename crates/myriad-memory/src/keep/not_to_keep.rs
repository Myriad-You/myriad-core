//! Which of some items say anything of what they asked her not to keep, a
//! step at a time ([`super::step`]). From the site's `asked.rs` (`told_among`,
//! `told_by`, `judged`, `tried`) and `asked/round.rs`, unchanged.
//!
//! They are asked about part by part. A part not told together is asked
//! about one by one; all of it to be left out is looked at once more, and
//! only what both say is. An ask with no answer that will do is made again,
//! [`TRIES`] in all, while there is time.

use std::collections::BTreeSet;
use std::ops::Range;
use std::time::Duration;

use myriad_merope::not_to_keep::{
    NOT_TO_KEEP_SCHEMA_NAME, not_to_keep_input, not_to_keep_schema, not_to_keep_system,
    parse_not_to_keep, parts,
};
use serde::{Deserialize, Serialize};

use super::failure::{Failure, Model};
use super::step::{Ask, Done, Got, Next, Note, Shape, Unfit, Voice, Want};

const TIMEOUT: Duration = Duration::from_secs(30);
/// An ask unanswered, or whose answer is not one, is asked again this many
/// times in all.
const TRIES: u32 = 3;
/// With less time than this left, it is not asked at all.
const LEAST: Duration = Duration::from_secs(2);
/// Tokens of an answer, thinking included.
const OUTPUT: u32 = 2048;

/// What the items are, and so what becomes of those not told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Of {
    /// About to be kept, and there again when this fails: beside others
    /// that were told, one refused once more is not kept, if what asks of it
    /// is still answered at last.
    Again,
    /// About to be kept now or never: what is told of them stands, whatever
    /// came of asking once more of the rest.
    Now,
    /// Held already: what is not told stays, with why.
    Held,
}

pub struct NotToKeep {
    /// Whose they are, and who it is billed to.
    pub owner: i32,
    /// What they asked, each in their own terms.
    pub asked: Vec<String>,
    /// Of items others are in too: what is said of them alone.
    pub who: Option<String>,
    pub items: Vec<String>,
    pub of: Of,
    /// Told by a time the host keeps ([`Want::TimeLeft`]), or not at all.
    pub timed: bool,
}

/// By their places among the items: which are to be left out, and which
/// were not told, and why.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Told {
    pub out: BTreeSet<usize>,
    pub untold: BTreeSet<usize>,
    /// Of what is [`Of::Held`]: how the last not told ended.
    pub failure: Option<Model>,
    /// Of what was shown, the first such failure of them, whatever came
    /// after.
    pub shown: Option<Model>,
}

/// What the host counts of it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Counts {
    /// Asks, each with its tries.
    pub asks: u64,
    /// All of an ask to be left out, and looked at once more; and so again.
    pub looked_again: u64,
    pub all_left_out: u64,
    pub left_out: u64,
    pub unanswered: u64,
    /// Of what is about to be kept, not told and so not kept.
    pub not_written: u64,
    /// Of how many items that say something.
    pub of: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// An `Err`: none of them may be kept now.
    pub told: Result<Told, Failure>,
    pub counts: Counts,
}

/// Why some are asked about one by one.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Why {
    /// This part was not told together.
    Part(usize),
    /// Their parts were refused with nothing answered yet, and something is
    /// since.
    Together,
    /// They were refused, and are about to be let go of.
    OnceMore,
}

/// What is asked about now.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
enum At {
    /// A part, by its place among them.
    Part(usize),
    /// The first of `left`, alone.
    Alone { why: Why, left: Vec<usize> },
    /// One told already: only whether there is an answer.
    Last,
}

/// What a step is to be given.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum On {
    Left,
    Answer,
    Wait,
    Nothing,
}

/// The ask being made.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Look {
    /// The items it is of: the first, and how many.
    first: usize,
    len: usize,
    /// What was to be left out the first time, when that was all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    all: Option<Vec<usize>>,
    /// Which try this is, and whether one of them failed for what was shown.
    tried: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shown: Option<Model>,
    on: On,
}

/// Where it is.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Going {
    owner: i32,
    asked: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    who: Option<String>,
    of: Of,
    timed: bool,
    /// Those that say something, and the place of each among all of them.
    items: Vec<String>,
    places: Vec<usize>,
    out: BTreeSet<usize>,
    untold: BTreeSet<usize>,
    /// How the last not told of ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    failure: Option<Model>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shown: Option<Model>,
    /// Whether any ask was answered, be it with nothing that reads; whether
    /// the last was told.
    answers: bool,
    last: bool,
    /// The first told of alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    alone: Option<usize>,
    /// Of the items not told, those refused.
    refused: BTreeSet<usize>,
    /// A part was asked about one by one. All of it refused so too, and
    /// nothing answered yet: it may be who asks, and the rest are not asked
    /// about so till something is answered (`together`).
    apart: bool,
    together: Vec<usize>,
    at: At,
    look: Look,
    counts: Counts,
}

enum Then {
    Want(Want),
    Done(Outcome),
}

impl Then {
    fn after(self, mut wants: Vec<Want>) -> Next {
        let done = match self {
            Self::Want(want) => {
                wants.push(want);
                None
            }
            Self::Done(outcome) => Some(Done::NotToKeep(outcome)),
        };
        Next {
            wants,
            done,
            ..Next::default()
        }
    }
}

impl Going {
    pub(super) fn begin(asked: NotToKeep) -> (Self, Next) {
        let nothing = asked.items.is_empty() || asked.asked.is_empty();
        // What says nothing is of nothing.
        let (places, items) = (asked.items.into_iter().enumerate())
            .filter(|(_, item)| !item.trim().is_empty())
            .unzip();
        let mut going = Self {
            owner: asked.owner,
            asked: asked.asked,
            who: asked.who,
            of: asked.of,
            timed: asked.timed,
            items,
            places,
            out: BTreeSet::new(),
            untold: BTreeSet::new(),
            failure: None,
            shown: None,
            answers: false,
            last: false,
            alone: None,
            refused: BTreeSet::new(),
            apart: false,
            together: Vec::new(),
            at: At::Last,
            look: Look {
                first: 0,
                len: 0,
                all: None,
                tried: 0,
                shown: None,
                on: On::Nothing,
            },
            counts: Counts::default(),
        };
        let then = match nothing {
            true => going.end(None),
            false => going.part(0),
        };
        (going, then.after(Vec::new()))
    }

    pub(super) fn step(&mut self, got: Got) -> Result<Next, Unfit> {
        if !self.fits() {
            return Err(Unfit);
        }
        let mut wants = Vec::new();
        let then = match (self.look.on, got) {
            (On::Left, Got::Left(left)) => match left.min(TIMEOUT) {
                within if within < LEAST => self.unanswered(Model::Timeout),
                within => self.ask(within),
            },
            (On::Answer, Got::Answer(answer)) => {
                let read = answer.and_then(|raw| {
                    parse_not_to_keep(&raw, self.look.len).ok_or(Model::InvalidOutput)
                });
                match read {
                    Ok(drop) => {
                        wants.push(Want::Note { what: Note::Judged });
                        self.answered(drop)
                    }
                    Err(failure) => self.failed_once(failure),
                }
            }
            (On::Wait, Got::Waited) => self.once(),
            _ => return Err(Unfit),
        };
        Ok(then.after(wants))
    }

    /// What is counted of it by now: of one let go of before its end.
    pub(super) fn so_far(&self) -> Counts {
        self.counts
    }

    /// Whether all it points at is there, and what it asks about is what it
    /// is at: it comes back from the host. What went missing from it (one to
    /// be left out, say) is not seen.
    fn fits(&self) -> bool {
        let all = self.items.len();
        let there = |index: &usize| *index < all;
        let part = |nth: usize| nth < parts(&self.items).len();
        let look = &self.look;
        let placed = |place: &usize| self.places.binary_search(place).is_ok();
        self.places.len() == all
            && self.places.windows(2).all(|two| two[0] < two[1])
            && self.out.iter().all(placed)
            && self.untold.iter().all(placed)
            && look.len > 0
            && look
                .first
                .checked_add(look.len)
                .is_some_and(|end| end <= all)
            && (look.all.iter().flatten()).all(|index| *index < look.len)
            && (1..=TRIES).contains(&look.tried)
            && self.alone.iter().all(there)
            && self.refused.iter().all(there)
            && self.together.iter().all(there)
            && match &self.at {
                At::Part(nth) => (parts(&self.items).get(*nth))
                    .is_some_and(|part| (part.start, part.len()) == (look.first, look.len)),
                At::Alone { why, left } => {
                    look.len == 1
                        && left.first() == Some(&look.first)
                        && left.iter().all(there)
                        && !matches!(why, Why::Part(nth) if !part(*nth))
                }
                At::Last => true,
            }
    }

    /// On to the part `nth`; past the last, to those put off.
    fn part(&mut self, nth: usize) -> Then {
        match parts(&self.items).into_iter().nth(nth) {
            Some(part) => self.look(At::Part(nth), part),
            None if self.any_told() => {
                let together = std::mem::take(&mut self.together);
                self.alone(Why::Together, together)
            }
            None => self.over(),
        }
    }

    /// Each of `left` alone, till one could not be asked about.
    fn alone(&mut self, why: Why, left: Vec<usize>) -> Then {
        match left.first() {
            Some(&index) => self.look(At::Alone { why, left }, index..index + 1),
            None => self.alone_over(why, None),
        }
    }

    /// None of them left, or one that could not be asked about.
    fn alone_over(&mut self, why: Why, failure: Option<Model>) -> Then {
        match (why, failure) {
            (Why::Part(nth), None) => self.part(nth + 1),
            (Why::Part(nth), Some(failure)) => {
                let ended = parts(&self.items)[nth].end;
                self.not_told(ended..self.items.len(), failure);
                self.over()
            }
            (Why::Together, _) => self.over(),
            (Why::OnceMore, Some(failure)) => self.once_more_over(Some(failure)),
            (Why::OnceMore, None) if self.untold.is_empty() || self.last => {
                self.once_more_over(None)
            }
            // What asks of it must be answered at last, of one told already
            // (alone, if any was), if of nothing else.
            (Why::OnceMore, None) => {
                let mut all = 0..self.items.len();
                let told = |&index: &usize| !self.untold.contains(&self.places[index]);
                match self.alone.or_else(|| all.find(told)) {
                    Some(index) => self.look(At::Last, index..index + 1),
                    None => self.once_more_over(Some(Model::Timeout)),
                }
            }
        }
    }

    /// Gone over all of them, or till one could not be asked about. Before
    /// what is not told is let go of, what was refused is asked about once
    /// more.
    fn over(&mut self) -> Then {
        let failed = self.failure.filter(|_| !self.untold.is_empty());
        if self.of != Of::Held && failed.is_some_and(Model::of_what_was_shown) && self.any_told() {
            let refused = self.refused.iter().copied().collect();
            return self.alone(Why::OnceMore, refused);
        }
        self.end(failed)
    }

    /// With a failure, it may be who asks, or nothing there.
    fn once_more_over(&mut self, failure: Option<Model>) -> Then {
        self.end(failure.filter(|_| self.of != Of::Now))
    }

    fn end(&mut self, failed: Option<Model>) -> Then {
        self.look.on = On::Nothing;
        let (out, untold) = (
            std::mem::take(&mut self.out),
            std::mem::take(&mut self.untold),
        );
        self.counts.left_out = out.len() as u64;
        self.counts.unanswered = untold.len() as u64;
        self.counts.of = self.items.len() as u64;
        let told = match failed {
            Some(failure) if self.of != Of::Held => Err(match self.shown {
                Some(shown) if !failure.of_what_was_shown() => Failure::Unreached {
                    last: failure,
                    shown,
                },
                shown => Failure::Model(shown.unwrap_or(failure)),
            }),
            failure => {
                if self.of != Of::Held {
                    self.counts.not_written = untold.len() as u64;
                }
                Ok(Told {
                    out,
                    untold,
                    failure,
                    shown: self.shown,
                })
            }
        };
        Then::Done(Outcome {
            told,
            counts: self.counts,
        })
    }

    fn any_told(&self) -> bool {
        self.untold.len() < self.items.len()
    }

    fn not_told(&mut self, indexes: impl IntoIterator<Item = usize>, failure: Model) {
        for index in indexes {
            self.untold.insert(self.places[index]);
            if failure == Model::Refused {
                self.refused.insert(index);
            } else {
                self.refused.remove(&index);
            }
        }
        self.failure = Some(failure);
    }

    /// Asks about `of` together.
    fn look(&mut self, at: At, of: Range<usize>) -> Then {
        self.at = at;
        (self.look.first, self.look.len) = (of.start, of.len());
        self.look.all = None;
        self.asked_anew()
    }

    fn asked_anew(&mut self) -> Then {
        self.counts.asks = self.counts.asks.saturating_add(1);
        self.look.tried = 0;
        self.look.shown = None;
        self.once()
    }

    /// One try more.
    fn once(&mut self) -> Then {
        self.look.tried += 1;
        if !self.timed {
            return self.ask(TIMEOUT);
        }
        self.look.on = On::Left;
        Then::Want(Want::TimeLeft)
    }

    fn ask(&mut self, within: Duration) -> Then {
        self.look.on = On::Answer;
        let items = &self.items[self.look.first..][..self.look.len];
        Then::Want(Want::Ask(Box::new(Ask {
            operation: "not_to_keep",
            voice: Voice::Judge,
            owner: self.owner,
            source: "merope",
            shape: Shape::ByProvider,
            read_by_asker: true,
            cached: None,
            output_at_most: Some(OUTPUT),
            within,
            cut_after: None,
            system: not_to_keep_system(),
            input: not_to_keep_input(&self.asked, self.who.as_deref(), items),
            schema_name: NOT_TO_KEEP_SCHEMA_NAME,
            schema: not_to_keep_schema(),
        })))
    }

    /// A try with no answer that will do.
    fn failed_once(&mut self, failure: Model) -> Then {
        if failure.of_what_was_shown() {
            self.look.shown.get_or_insert(failure);
        }
        let again = failure.retryable() || failure == Model::InvalidOutput;
        if !again || self.look.tried >= TRIES {
            return self.unanswered(failure);
        }
        self.look.on = On::Wait;
        Then::Want(Want::Wait {
            long: Duration::from_secs(2 * u64::from(self.look.tried)),
        })
    }

    /// The ask answered: of its items, those to be left out. All of them is
    /// looked at once more: only what both say is.
    fn answered(&mut self, drop: Vec<usize>) -> Then {
        if matches!(self.at, At::Last) {
            // What it says now is not looked at.
            return self.once_more_over(None);
        }
        let (first, len) = (self.look.first, self.look.len);
        let drop = match self.look.all.take() {
            None if drop.len() < len => drop,
            None => {
                self.counts.looked_again = self.counts.looked_again.saturating_add(1);
                self.look.all = Some(drop);
                return self.asked_anew();
            }
            Some(before) => {
                let both: Vec<usize> = (before.into_iter())
                    .filter(|index| drop.contains(index))
                    .collect();
                if both.len() == len {
                    self.counts.all_left_out = self.counts.all_left_out.saturating_add(1);
                }
                both
            }
        };
        (self.answers, self.last) = (true, true);
        if len == 1 {
            self.alone.get_or_insert(first);
        }
        for index in first..first + len {
            self.untold.remove(&self.places[index]);
            self.refused.remove(&index);
        }
        (self.out).extend(drop.into_iter().map(|index| self.places[first + index]));
        match std::mem::replace(&mut self.at, At::Last) {
            At::Part(nth) => self.part(nth + 1),
            At::Alone { why, mut left } => {
                left.remove(0);
                self.alone(why, left)
            }
            At::Last => self.once_more_over(None),
        }
    }

    /// The ask with no answer that will do, however often it was tried.
    fn unanswered(&mut self, failure: Model) -> Then {
        self.shown = self.shown.or(self.look.shown);
        let (first, len) = (self.look.first, self.look.len);
        let at = std::mem::replace(&mut self.at, At::Last);
        if !matches!(at, At::Last) {
            self.last = false;
        }
        match at {
            At::Last => self.once_more_over(Some(failure)),
            At::Part(_) if !failure.of_what_was_shown() => {
                self.not_told(first..self.items.len(), failure);
                self.over()
            }
            At::Part(nth) if len == 1 || (self.apart && !self.answers) => {
                self.not_told(first..first + len, failure);
                if len > 1 {
                    self.together.extend(first..first + len);
                }
                self.part(nth + 1)
            }
            At::Part(nth) => {
                self.apart = true;
                self.alone(Why::Part(nth), (first..first + len).collect())
            }
            At::Alone { why, left } if !failure.of_what_was_shown() => {
                self.not_told(left, failure);
                self.alone_over(why, Some(failure))
            }
            At::Alone { why, mut left } => {
                self.answers |= failure != Model::Refused;
                self.not_told([left.remove(0)], failure);
                self.alone(why, left)
            }
        }
    }
}
