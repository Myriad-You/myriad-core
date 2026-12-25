//! What becomes of a stretch in the queue: taken up, tried again, put back,
//! gone on with, or done with. What was said in it stays with the host; here
//! is only how its tries went and what of the stretches before it waits.
//!
//! The queue's own clock is whole seconds since the Unix epoch.

use chrono::{DateTime, FixedOffset};
use myriad_merope::settle_raw;

use super::failure::{Failure, Model};

pub type At = DateTime<FixedOffset>;

/// Tries a stretch has.
pub const MAX_ATTEMPTS: u8 = 3;

/// How long what failed on its `attempts`th try waits for the next, in
/// seconds: a moment after the first, longer after that, so a connection
/// that dropped for half a minute is waited out, not tried into.
pub fn again_in(attempts: u8) -> i64 {
    if attempts == 1 { 5 } else { 30 }
}

/// What is tried until it is done, past the tries the others have: this
/// often.
pub const UNTIL_DONE_EVERY: i64 = 600;
/// One read again each time it is tried, not told again: this often.
pub const READ_AGAIN_EVERY: i64 = 3_600;
/// Quiet this long, and a stretch of talk is over and gone over.
pub const SETTLES_AFTER: i64 = settle_raw::QUIET_SECS as i64;
/// Talk that never goes quiet is still gone over this long after it began.
pub const SETTLES_AT_MOST: i64 = settle_raw::AT_MOST_SECS as i64;
/// How many stretches after it a stretch left unread is brought along by
/// before its notes are kept as they are.
pub const BROUGHT_AT_MOST: u8 = 2;
const A_DAY: i64 = 86_400;

/// How often something was asked of what they asked not to keep, to no
/// answer that will do.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Untold {
    pub times: u8,
    pub since: Option<i64>,
    pub last: Option<i64>,
}

impl Untold {
    /// Since when it has been asked so; not over a day with no such try in
    /// it (away, or the account refused).
    pub fn going_on_since(&self, now: i64) -> Option<i64> {
        self.since
            .filter(|_| self.last.is_some_and(|last| now - last <= A_DAY))
    }

    /// Asked again, to no answer that will do.
    pub fn again(&mut self, failure: Model, now: i64) {
        if self.going_on_since(now).is_none() {
            self.times = 0;
            self.since = Some(now);
        }
        self.last = Some(now);
        // Refused, it is only a while till it is given up on.
        self.times = (self.times).saturating_add(u8::from(failure != Model::Refused));
    }
}

/// Brought along into the stretch now being gone over: from `since`, up to
/// where the stretch itself began (`own`), brought `times` so far.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Brought {
    pub since: At,
    pub own: At,
    pub times: u8,
}

/// What a host keeps of a stretch in its queue, beside what was said in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Queued {
    /// Where what is not gone over yet begins.
    pub from: At,
    /// Gone over in passes: where its lines begin, shown with each.
    pub said_from: Option<At>,
    pub attempts: u8,
    /// How it ended last, in a word.
    pub outcome: Option<String>,
    /// When it is next due.
    pub ready: i64,
    pub untold: Untold,
    /// Where a stretch let go unread began: the next here begins there.
    pub unread_from: Option<At>,
    /// How many stretches have brought that along already.
    pub unread_times: u8,
    pub brought: Option<Brought>,
}

/// What they said while the stretch was gone over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Next {
    pub from: At,
    /// Lines of it waiting, theirs and hers (`settle_raw::box_is_full`).
    pub waiting: usize,
    pub group: bool,
}

/// When a stretch that `began` then is gone over: once they go quiet, but
/// never past a while after it began; in a private talk at once when its
/// box is full (`settle_raw::box_is_full`).
pub fn due(began: i64, waiting: usize, group: bool, now: i64) -> i64 {
    if !group && settle_raw::box_is_full(waiting) {
        return now;
    }
    (now + SETTLES_AFTER).min(began + SETTLES_AT_MOST).max(now)
}

/// What the job holds now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holds {
    /// The same stretch, from [`Queued::from`], what came meanwhile folded in.
    Same,
    /// What came meanwhile.
    Next,
    Nothing,
}

/// What was brought along as often as it is ([`BROUGHT_AT_MOST`]), from
/// `since` until `until`: kept as it is, or put back to be written down line
/// by line, before the job is kept. Should that fail, `otherwise` is kept
/// instead: it waits as before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GiveBack {
    pub since: At,
    pub until: At,
    pub otherwise: Queued,
}

/// What a host does once the job is written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct After {
    /// The stretch looked at for how names are read aloud.
    pub names: bool,
    /// What they took back looked at a second time.
    pub look_again: bool,
    /// The lines they took back hidden on her nodes.
    pub hide: bool,
    /// What it keeps put on her nodes, and how their life stands.
    pub nodes: bool,
    /// What was given back ([`GiveBack`]) put on her nodes, if that was done.
    pub given_back: bool,
}

/// What a host counts of it, for its status.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub unreadable: bool,
    pub asked_again: bool,
    pub left_unread: bool,
    pub brought_along: bool,
}

/// What becomes of the job. Its claim is let go of, whatever it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Done {
    pub queued: Queued,
    pub holds: Holds,
    pub give_back: Option<GiveBack>,
    /// Its lines are judged next by what they asked her not to keep.
    pub judge: bool,
    pub after: After,
    pub counts: Counts,
}

/// What [`take_up`] says of a stretch that is due.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TakenUp {
    /// Its tries are spent: say whether what it was taken up under holds.
    AskHolds,
    /// Gone over now.
    Taken(Queued),
    /// Its tries spent (a process may die on the last): done with.
    Spent(Box<Done>),
}

/// A stretch that is due: gone over now, beginning where one left unread
/// began. Only as it is taken up: while lines still come, when it is due
/// goes by where it began itself.
pub fn take_up(queued: &Queued, next: Option<&Next>, now: i64, holds: Option<bool>) -> TakenUp {
    let mut queued = queued.clone();
    if queued.attempts >= MAX_ATTEMPTS {
        let Some(holds) = holds else {
            return TakenUp::AskHolds;
        };
        let counts = Counts {
            brought_along: queued.brought.is_some(),
            left_unread: holds,
            ..Counts::default()
        };
        // Only while what it was taken up under still holds.
        let given = holds.then(|| leave_unread(&mut queued)).flatten();
        let holds = over(&mut queued, next, now, "attempts_exhausted".into());
        return TakenUp::Spent(Box::new(Done {
            holds,
            judge: true,
            after: After {
                given_back: given.is_some(),
                ..After::default()
            },
            give_back: given.map(|given| given.of(&queued)),
            counts,
            queued,
        }));
    }
    queued.attempts = queued.attempts.saturating_add(1);
    if let Some(unread) = queued.unread_from.take() {
        queued.brought = Some(Brought {
            since: unread,
            own: queued.from,
            times: queued.unread_times.saturating_add(1),
        });
        queued.unread_times = 0;
        queued.from = queued.from.min(unread);
    }
    TakenUp::Taken(queued)
}

/// What came of going over a stretch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Came {
    /// Her switch went off, or she went elsewhere, while it was gone over.
    Paused,
    /// What it was taken up under was gone before it was gone over.
    Stale,
    /// Nothing in it to go over.
    NoChange,
    /// Gone over: `rest` is where the next pass begins, when there is more
    /// than is gone over at once; `lets_go`, whether they took back any of
    /// its lines.
    Settled {
        rest: Option<At>,
        lets_go: bool,
    },
    Failed(Failure),
}

/// A stretch gone over, as its host has it on the transaction that writes it.
#[derive(Debug, Clone, Copy)]
pub struct Finish<'a> {
    pub queued: &'a Queued,
    pub next: Option<&'a Next>,
    pub now: i64,
    pub came: Came,
    /// Whether what it was taken up under still holds.
    pub holds: bool,
    /// Whether every message it read is still kept.
    pub all_there: bool,
    /// Not asked about any more should it not be told again of what they
    /// asked her not to keep.
    pub gives_up: bool,
    /// Whether any of what it gives was written; none before it is.
    pub wrote: Option<bool>,
}

/// What [`finish`] says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finished {
    /// What it gives is to be written: do, and ask again with
    /// [`Finish::wrote`].
    Write,
    Done(Box<Done>),
}

/// How a stretch ends. In this order: what it was taken up under gone, it is
/// let go; she is off, it is put back as it was; a message it read forgotten
/// meanwhile, it is asked again without it (what it gives may say what went);
/// else as it came.
pub fn finish(one: Finish) -> Finished {
    let came = match one.came {
        _ if !one.holds => Came::Stale,
        Came::Settled { .. } if !one.all_there => Came::Failed(Failure::Storage),
        came => came,
    };
    let mut queued = one.queued.clone();
    let mut counts = Counts {
        unreadable: matches!(came, Came::Failed(failure) if failure.unreadable()),
        ..Counts::default()
    };
    let mut after = After {
        look_again: came != Came::Paused,
        ..After::default()
    };
    let mut given = None;
    let outcome = match came {
        Came::Paused => {
            // To wait with the rest while she is off: what it brought along
            // unread again, what came meanwhile with it, this try not
            // counted.
            put_back(&mut queued);
            fold(&mut queued, one.next);
            queued.attempts = queued.attempts.saturating_sub(1);
            queued.outcome = Some("paused".into());
            return still(queued, after, counts);
        }
        Came::Failed(failure) if tried_again(failure, &queued, one.gives_up) => {
            counts.asked_again = true;
            again(&mut queued, failure, one.now);
            fold(&mut queued, one.next);
            return still(queued, after, counts);
        }
        Came::Failed(failure) => {
            counts.left_unread = true;
            counts.brought_along = queued.brought.is_some();
            // Its notes stay notes and go with the next stretch.
            given = leave_unread(&mut queued);
            failure.to_string()
        }
        Came::Settled { rest, lets_go } => {
            let Some(wrote) = one.wrote else {
                return Finished::Write;
            };
            after.nodes = true;
            after.hide = lets_go;
            let outcome = if wrote { "applied" } else { "no_change" };
            if let Some(rest) = rest {
                // Gone over next from where the rest begins: at once, or a
                // while later when they said more meanwhile; with tries of
                // its own.
                fold(&mut queued, one.next);
                counts.brought_along = go_on(&mut queued, rest);
                queued.attempts = 0;
                queued.untold = Untold::default();
                queued.ready = match one.next {
                    Some(_) => one.now + SETTLES_AFTER,
                    None => one.now,
                };
                queued.outcome = Some(outcome.into());
                return still(queued, after, counts);
            }
            counts.brought_along = queued.brought.is_some();
            outcome.to_string()
        }
        Came::Stale | Came::NoChange => {
            counts.brought_along = queued.brought.is_some();
            let stale = came == Came::Stale;
            if stale { "stale" } else { "no_change" }.to_string()
        }
    };
    after.names = came != Came::Stale;
    after.given_back = given.is_some();
    let holds = over(&mut queued, one.next, one.now, outcome);
    Finished::Done(Box::new(Done {
        holds,
        give_back: given.map(|given| given.of(&queued)),
        judge: true,
        after,
        counts,
        queued,
    }))
}

/// The same stretch goes on waiting, or goes on.
fn still(queued: Queued, after: After, counts: Counts) -> Finished {
    Finished::Done(Box::new(Done {
        queued,
        holds: Holds::Same,
        give_back: None,
        judge: false,
        after,
        counts,
    }))
}

/// Whether a stretch that failed is tried again: its answer that could not
/// be read too, for what it would keep for good is not let go on one
/// unreadable answer.
fn tried_again(failure: Failure, queued: &Queued, gives_up: bool) -> bool {
    (failure.retryable() || failure.unreadable()) && queued.attempts < MAX_ATTEMPTS
        || failure.not_told() && !(failure.counted().is_some() && gives_up)
}

fn again(queued: &mut Queued, failure: Failure, now: i64) {
    if let Some(counted) = failure.counted() {
        queued.untold.again(counted, now);
    }
    let wait = if let Failure::NotTold(why) = failure {
        // Its own tries are not spent on it.
        queued.attempts = queued.attempts.saturating_sub(1);
        // Not told when last tried either.
        let before = (queued.outcome.as_deref()).is_some_and(|word| word.starts_with("not_told_"));
        if why.of_what_was_shown() && why != Model::Refused && queued.untold.times <= MAX_ATTEMPTS {
            again_in(queued.untold.times)
        } else if before {
            READ_AGAIN_EVERY
        } else {
            UNTIL_DONE_EVERY
        }
    } else {
        again_in(queued.attempts)
    };
    queued.ready = now + wait;
    queued.outcome = Some(failure.to_string());
}

/// What came meanwhile goes with it.
fn fold(queued: &mut Queued, next: Option<&Next>) {
    if let Some(next) = next {
        queued.from = queued.from.min(next.from);
    }
}

/// Put back untouched: what it brought along is left unread again, as before
/// it was taken up.
fn put_back(queued: &mut Queued) {
    let Some(brought) = queued.brought.take() else {
        return;
    };
    queued.from = brought.own;
    queued.unread_from = Some(brought.since);
    queued.unread_times = brought.times.saturating_sub(1);
}

/// Gone over in part: the rest is next, shown its lines from where they
/// began. What it brought along and has gone over now is over (whether it
/// is); what it has not stays brought along, as many times as it was.
fn go_on(queued: &mut Queued, rest: At) -> bool {
    queued.said_from = Some(queued.said_from.unwrap_or(queued.from));
    queued.from = rest;
    match &mut queued.brought {
        Some(brought) if rest < brought.own => {
            brought.since = rest;
            false
        }
        brought => brought.take().is_some(),
    }
}

/// Where what is given back is, and how it waits should that fail.
struct Given(Brought);

impl Given {
    fn of(self, queued: &Queued) -> GiveBack {
        let Self(brought) = self;
        GiveBack {
            since: brought.since,
            until: brought.own,
            otherwise: Queued {
                unread_from: Some(brought.since),
                unread_times: brought.times,
                ..queued.clone()
            },
        }
    }
}

/// Let go unread after its last try. Where it began is kept for the next to
/// begin there too; what it brought along as often as that is done is given
/// back, and only its own waits.
fn leave_unread(queued: &mut Queued) -> Option<Given> {
    match queued.brought.take() {
        Some(brought) if brought.times >= BROUGHT_AT_MOST => {
            queued.unread_from = Some(brought.own);
            queued.unread_times = 0;
            return Some(Given(brought));
        }
        Some(brought) => {
            queued.unread_from = Some(brought.since);
            queued.unread_times = brought.times;
        }
        None => {
            let from = queued.from;
            queued.unread_from =
                Some((queued.unread_from).map_or(from, |earlier| earlier.min(from)));
        }
    }
    None
}

/// Done with, whatever came of it: what came meanwhile is next.
fn over(queued: &mut Queued, next: Option<&Next>, now: i64, outcome: String) -> Holds {
    queued.said_from = None;
    queued.brought = None;
    queued.attempts = 0;
    queued.untold = Untold::default();
    queued.ready = now;
    queued.outcome = Some(outcome);
    let Some(next) = next else {
        return Holds::Nothing;
    };
    queued.from = next.from;
    queued.ready = due(next.from.timestamp(), next.waiting, next.group, now);
    Holds::Next
}
