//! What a stretch gone over does to the queue it waited in and to what she
//! knows (`myriad_memory::keep`). What comes in is what people said, so a
//! refusal quotes none of it.
//!
//! The queue's own clock is whole seconds: `now`, `ready` and `untold`'s
//! times lose what is under one, and come back as whole ones. Where lines
//! begin keeps its microseconds.

use chrono::{DateTime, FixedOffset};
use myriad_memory::keep::{
    self, Brought, Came, Done, Failure as Failed, Finish, Finished, Held, Hers, Holds, Insert,
    Keep, Model, Next, Queued, TakenUp, Then, Told, Untold,
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{at, opt_at, quiet_input};
use crate::Failure;

type At = DateTime<FixedOffset>;

fn unfit() -> Failure {
    Failure::BadInput("input does not fit the call".into())
}

fn moment(micros: i64) -> Result<At, Failure> {
    at(micros).map(|at| at.fixed_offset())
}

fn opt_moment(micros: Option<i64>) -> Result<Option<At>, Failure> {
    Ok(opt_at(micros)?.map(|at| at.fixed_offset()))
}

fn seconds(micros: i64) -> Result<i64, Failure> {
    at(micros).map(|at| at.timestamp())
}

fn micros(seconds: i64) -> i64 {
    seconds * 1_000_000
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UntoldIn {
    times: u8,
    #[serde(default)]
    since: Option<i64>,
    #[serde(default)]
    last: Option<i64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BroughtIn {
    since: i64,
    own: i64,
    times: u8,
}

/// A stretch in the queue, as both calls take it and give it back.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct QueuedIn {
    from: i64,
    #[serde(default)]
    said_from: Option<i64>,
    attempts: u8,
    #[serde(default)]
    outcome: Option<String>,
    ready: i64,
    #[serde(default)]
    untold: Option<UntoldIn>,
    #[serde(default)]
    unread_from: Option<i64>,
    #[serde(default)]
    unread_times: u8,
    #[serde(default)]
    brought: Option<BroughtIn>,
}

impl QueuedIn {
    fn read(self) -> Result<Queued, Failure> {
        let untold = match self.untold {
            Some(untold) => Untold {
                times: untold.times,
                since: untold.since.map(seconds).transpose()?,
                last: untold.last.map(seconds).transpose()?,
            },
            None => Untold::default(),
        };
        let brought = match self.brought {
            Some(brought) => Some(Brought {
                since: moment(brought.since)?,
                own: moment(brought.own)?,
                times: brought.times,
            }),
            None => None,
        };
        Ok(Queued {
            from: moment(self.from)?,
            said_from: opt_moment(self.said_from)?,
            attempts: self.attempts,
            outcome: self.outcome,
            ready: seconds(self.ready)?,
            untold,
            unread_from: opt_moment(self.unread_from)?,
            unread_times: self.unread_times,
            brought,
        })
    }
}

/// [`QueuedIn`] again: what is not there is left out, and where it begins
/// when the job `holds` nothing.
fn queued(queued: &Queued, holds: Holds) -> Value {
    let mut out = json!({
        "attempts": queued.attempts,
        "ready": micros(queued.ready),
        "unreadTimes": queued.unread_times,
    });
    if holds != Holds::Nothing {
        out["from"] = json!(queued.from.timestamp_micros());
    }
    if let Some(outcome) = &queued.outcome {
        out["outcome"] = json!(outcome);
    }
    for (name, at) in [
        ("saidFrom", queued.said_from),
        ("unreadFrom", queued.unread_from),
    ] {
        if let Some(at) = at {
            out[name] = json!(at.timestamp_micros());
        }
    }
    if queued.untold != Untold::default() {
        let mut untold = json!({ "times": queued.untold.times });
        for (name, at) in [("since", queued.untold.since), ("last", queued.untold.last)] {
            if let Some(at) = at {
                untold[name] = json!(micros(at));
            }
        }
        out["untold"] = untold;
    }
    if let Some(brought) = &queued.brought {
        out["brought"] = json!({
            "since": brought.since.timestamp_micros(),
            "own": brought.own.timestamp_micros(),
            "times": brought.times,
        });
    }
    out
}

/// What they said while it was gone over.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NextIn {
    from: i64,
    waiting: usize,
    #[serde(default)]
    group: bool,
}

fn next(next: Option<NextIn>) -> Result<Option<Next>, Failure> {
    let Some(next) = next else {
        return Ok(None);
    };
    Ok(Some(Next {
        from: moment(next.from)?,
        waiting: next.waiting,
        group: next.group,
    }))
}

/// The names of those that are so, in the order given.
fn those(all: &[(&str, bool)]) -> Value {
    (all.iter())
        .filter(|(_, so)| *so)
        .map(|(name, _)| *name)
        .collect()
}

fn done(done: &Done) -> Value {
    let mut out = json!({
        "do": "done",
        "stretch": queued(&done.queued, done.holds),
        "holds": match done.holds {
            Holds::Same => "same",
            Holds::Next => "next",
            Holds::Nothing => "nothing",
        },
        "judge": done.judge,
        "after": those(&[
            ("names", done.after.names),
            ("lookAgain", done.after.look_again),
            ("hide", done.after.hide),
            ("nodes", done.after.nodes),
            ("givenBack", done.after.given_back),
        ]),
        "counts": those(&[
            ("unreadable", done.counts.unreadable),
            ("askedAgain", done.counts.asked_again),
            ("leftUnread", done.counts.left_unread),
            ("broughtAlong", done.counts.brought_along),
        ]),
    });
    if let Some(given) = &done.give_back {
        out["giveBack"] = json!({
            "since": given.since.timestamp_micros(),
            "until": given.until.timestamp_micros(),
            "otherwise": queued(&given.otherwise, done.holds),
        });
    }
    out
}

/// `{stretch, next?: {from, waiting, group?}, now, holds?}` →
/// `{do: "askHolds"}`, `{do: "take", stretch}` or `{do: "done", …}` as
/// `keeping.finish` gives it: `keep::take_up`.
pub(super) fn take_up(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        stretch: QueuedIn,
        #[serde(default)]
        next: Option<NextIn>,
        now: i64,
        #[serde(default)]
        holds: Option<bool>,
    }
    let req: In = quiet_input(raw)?;
    let stretch = req.stretch.read()?;
    let next = next(req.next)?;
    Ok(
        match keep::take_up(&stretch, next.as_ref(), seconds(req.now)?, req.holds) {
            TakenUp::AskHolds => json!({ "do": "askHolds" }),
            TakenUp::Taken(taken) => {
                json!({ "do": "take", "stretch": queued(&taken, Holds::Same) })
            }
            TakenUp::Spent(spent) => done(&spent),
        },
    )
}

/// How it came: `how`, with `rest` and `letsGo` of one gone over, `why` of
/// one that failed asking a model, and `shown` of one not all asked about.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CameIn {
    how: String,
    #[serde(default)]
    rest: Option<i64>,
    #[serde(default)]
    lets_go: bool,
    #[serde(default)]
    why: Option<String>,
    #[serde(default)]
    shown: Option<String>,
}

impl CameIn {
    fn read(&self) -> Result<Came, Failure> {
        let model = |word: &Option<String>| {
            (word.as_deref())
                .map(|word| Model::named(word).ok_or_else(unfit))
                .transpose()
        };
        let (rest, why, shown) = (
            opt_moment(self.rest)?,
            model(&self.why)?,
            model(&self.shown)?,
        );
        let settled = rest.is_some() || self.lets_go;
        Ok(match (self.how.as_str(), why, shown) {
            ("settled", None, None) => Came::Settled {
                rest,
                lets_go: self.lets_go,
            },
            _ if settled => return Err(unfit()),
            ("paused", None, None) => Came::Paused,
            ("stale", None, None) => Came::Stale,
            ("noChange", None, None) => Came::NoChange,
            ("storage", None, None) => Came::Failed(Failed::Storage),
            ("model", Some(why), None) => Came::Failed(Failed::Model(why)),
            ("notTold", Some(why), None) => Came::Failed(Failed::NotTold(why)),
            ("unreached", Some(last), Some(shown)) => {
                Came::Failed(Failed::Unreached { last, shown })
            }
            _ => return Err(unfit()),
        })
    }
}

/// `{stretch, next?, now, came: {how, rest?, letsGo?, why?, shown?}, holds,
/// allThere?, givesUp?, wrote?}` → `{do: "write"}` or `{do: "done", stretch,
/// holds, giveBack?: {since, until, otherwise}, judge, after, counts}`:
/// `keep::finish`. One `settled` with no `allThere` is refused: what it gives
/// may say what they had forgotten meanwhile.
pub(super) fn finish(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct In {
        stretch: QueuedIn,
        #[serde(default)]
        next: Option<NextIn>,
        now: i64,
        came: CameIn,
        holds: bool,
        #[serde(default)]
        all_there: Option<bool>,
        #[serde(default)]
        gives_up: bool,
        #[serde(default)]
        wrote: Option<bool>,
    }
    let req: In = quiet_input(raw)?;
    let stretch = req.stretch.read()?;
    let next = next(req.next)?;
    let came = req.came.read()?;
    let all_there = match (came, req.all_there) {
        (Came::Settled { .. }, None) => return Err(unfit()),
        (_, all_there) => all_there.unwrap_or(true),
    };
    Ok(
        match keep::finish(Finish {
            queued: &stretch,
            next: next.as_ref(),
            now: seconds(req.now)?,
            came,
            holds: req.holds,
            all_there,
            gives_up: req.gives_up,
            wrote: req.wrote,
        }) {
            Finished::Write => json!({ "do": "write" }),
            Finished::Done(over) => done(&over),
        },
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HeldIn {
    id: String,
    content: String,
    source: String,
}

fn held(rows: &[HeldIn]) -> Vec<Held<'_>> {
    rows.iter()
        .map(|row| Held {
            id: &row.id,
            content: &row.content,
            source: &row.source,
        })
        .collect()
}

fn insert(insert: &Insert) -> Value {
    json!({
        "kind": insert.kind.as_str(),
        "source": insert.source,
        "speaker": insert.speaker.as_str(),
        "importance": insert.importance,
        "heardBy": insert.heard_by.as_str(),
    })
}

/// `{held?: [{id, content, source}], asked?: [as held], told: {keep, fact?,
/// supersedes?, settling?}}` → `{holdAsked, change: {superseded, settled,
/// then, applied, mark} | null}`: `keep::apply_one`. Or `{held?, hers:
/// {what, text}}` → `{insert | null}`: `keep::apply_hers`.
pub(super) fn apply_one(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct ToldIn {
        keep: String,
        #[serde(default)]
        fact: Option<String>,
        #[serde(default)]
        supersedes: Vec<String>,
        #[serde(default)]
        settling: Vec<String>,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct HersIn {
        what: String,
        text: String,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        #[serde(default)]
        held: Vec<HeldIn>,
        #[serde(default)]
        asked: Vec<HeldIn>,
        #[serde(default)]
        told: Option<ToldIn>,
        #[serde(default)]
        hers: Option<HersIn>,
    }
    let req: In = quiet_input(raw)?;
    let told = match (req.told, req.hers) {
        (Some(told), None) => told,
        (None, Some(hers)) if req.asked.is_empty() => {
            let one = match hers.what.as_str() {
                "said" => Hers::Said(&hers.text),
                "ofHerself" => Hers::OfHerself(&hers.text),
                "putOnto" => Hers::PutOnto(&hers.text),
                _ => return Err(unfit()),
            };
            let has: Vec<String> = req.held.into_iter().map(|row| row.content).collect();
            return Ok(json!({ "insert": keep::apply_hers(&has, one).as_ref().map(insert) }));
        }
        _ => return Err(unfit()),
    };
    let one = Told {
        fact: told.fact.as_deref(),
        supersedes: &told.supersedes,
        settling: &told.settling,
        keep: Keep::named(&told.keep).ok_or_else(unfit)?,
    };
    let applied = keep::apply_one(&held(&req.held), &held(&req.asked), &one);
    let change = applied.change.map(|change| {
        let then = match change.then {
            Then::Insert(one) => json!({ "do": "insert", "insert": insert(&one) }),
            Then::Held { by, held_to } => json!({ "do": "held", "by": by, "heldTo": held_to }),
            Then::LetGo { hold } => json!({ "do": "letGo", "hold": hold }),
        };
        json!({
            "superseded": change.superseded,
            "settled": change.settled,
            "then": then,
            "applied": change.applied,
            "mark": change.mark,
        })
    });
    Ok(json!({ "holdAsked": applied.hold_asked, "change": change }))
}
