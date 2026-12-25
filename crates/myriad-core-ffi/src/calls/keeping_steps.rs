//! Going over something a step at a time (`myriad_memory::keep::step`): an
//! end begins it, does what it wants, and gives back the state with what it
//! got, till it is done. The state is what people said, so a refusal quotes
//! none of it, and an end keeps it in memory only.

use std::time::Duration;

use myriad_memory::keep::not_to_keep::{NotToKeep, Of, Outcome};
use myriad_memory::keep::pass::nodes::{self, Begun};
use myriad_memory::keep::pass::{Moment, Pass, Read, ToCommit};
use myriad_memory::keep::step::{self, Done, Got, Next, State, Turn};
use myriad_memory::keep::{Failure as Failed, Model};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{quiet_input, settled::update};
use crate::Failure;

fn unfit() -> Failure {
    Failure::BadInput("input does not fit the call".into())
}

/// `{state, wants, turn?, within?, beside?: {wants, turn}}`, or `{wants,
/// done}` with nothing left but notes.
fn next(state: &State, next: &Next) -> Value {
    let done = match &next.done {
        None => {
            let mut out = wants(next);
            out["state"] = json!(state);
            if let Some(beside) = &next.beside {
                out["beside"] = wants(beside);
            }
            return out;
        }
        Some(Done::NotToKeep(outcome)) => told(outcome),
        Some(Done::Pass(outcome)) => match outcome.as_ref() {
            Ok(None) => json!({ "how": "noChange" }),
            Ok(Some(given)) => to_commit(given),
            Err(failure) => failed(*failure),
        },
        Some(Done::Nodes(outcome)) => on_nodes(outcome),
    };
    json!({ "wants": next.wants, "done": done })
}

fn wants(next: &Next) -> Value {
    let mut out = json!({ "wants": next.wants });
    if let Some(turn) = next.turn {
        out["turn"] = json!(turn);
    }
    if let Some(deadline) = next.within {
        out["within"] = json!(deadline);
    }
    out
}

/// What a pass gives, as `settled.given` tells it but for its lines, which
/// are told by their messages here.
fn to_commit(given: &ToCommit) -> Value {
    let said: Vec<Value> = (given.said.iter())
        .map(|said| {
            json!({
                "said": said.said,
                "evidence": said.evidence,
                "hers": said.hers,
                "concepts": said.concepts,
            })
        })
        .collect();
    let rests: Vec<Value> = (given.rests.iter())
        .map(|(evidence, rests)| {
            json!({
                "evidence": evidence,
                "first": Moment(rests.first),
                "messages": rests.messages,
            })
        })
        .collect();
    let updates: Vec<Value> = (given.updates.iter().zip(&given.from).enumerate())
        .map(|(place, (one, from))| {
            let mut out = update(one);
            out["from"] = json!(from);
            if let Some(message) = given.taken_back_in.get(&place) {
                out["takenBackIn"] = json!(message);
            }
            out
        })
        .collect();
    let dropped = &given.dropped;
    let mut out = json!({
        "how": "settled",
        "updates": updates,
        "asked": given.asked,
        "said": said,
        "putOnto": given.put_onto,
        "whatSheHad": given.what_she_had,
        "rests": rests,
        "read": given.read,
        "letGo": given.let_go,
        "askedAgain": given.asked_again,
        "left": given.left,
        "dropped": {
            "parse": dropped.parse,
            "doubtsTakenBack": dropped.doubts_taken_back,
            "againTakenBack": dropped.again_taken_back,
            "alreadyDropped": dropped.already_dropped,
            "notToKeepDropped": dropped.not_to_keep_dropped,
            "keptLasting": dropped.kept_lasting,
        },
    });
    if let Some(rest) = given.rest {
        out["rest"] = json!(Moment(rest));
    }
    if let Some(partway) = &given.partway {
        out["partway"] = json!(partway);
    }
    out
}

/// `placed`, and how many rows are `written` of how things stand or `why`
/// that went no further; nothing said of either, why none is placed.
fn on_nodes(outcome: &nodes::Outcome) -> Value {
    match outcome {
        Err(why) => json!({ "how": "notPut", "why": why }),
        Ok(came) => {
            let mut out = json!({ "how": "onNodes", "placed": came.placed });
            match &came.written {
                Ok(written) => out["written"] = json!(written),
                Err(why) => out["why"] = json!(why),
            }
            out
        }
    }
}

/// As `keeping.finish` takes how it came: `how`, and `why` and `shown` of
/// what failed.
fn told(outcome: &Outcome) -> Value {
    let mut out = match &outcome.told {
        Ok(told) => because(
            json!({ "how": "told", "out": told.out, "untold": told.untold }),
            told.failure,
            told.shown,
        ),
        Err(failure) => failed(*failure),
    };
    out["counts"] = json!(outcome.counts);
    out
}

fn failed(failure: Failed) -> Value {
    match failure {
        Failed::Model(why) | Failed::NotTold(why) => {
            because(json!({ "how": "model" }), Some(why), None)
        }
        Failed::Unreached { last, shown } => {
            because(json!({ "how": "unreached" }), Some(last), Some(shown))
        }
        Failed::Storage => json!({ "how": "storage" }),
    }
}

fn because(mut out: Value, why: Option<Model>, shown: Option<Model>) -> Value {
    for (name, failure) in [("why", why), ("shown", shown)] {
        if let Some(failure) = failure {
            out[name] = json!(failure);
        }
    }
    out
}

/// `{owner, asked, items, of, who?, timed?}` → `{state, wants}` or `{wants,
/// done}`: `step::not_to_keep`.
pub(super) fn not_to_keep_begin(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        owner: i32,
        asked: Vec<String>,
        items: Vec<String>,
        of: Of,
        #[serde(default)]
        who: Option<String>,
        #[serde(default)]
        timed: bool,
    }
    let req: In = quiet_input(raw)?;
    let (state, wants) = step::not_to_keep(NotToKeep {
        owner: req.owner,
        asked: req.asked,
        who: req.who,
        items: req.items,
        of: req.of,
        timed: req.timed,
    });
    Ok(next(&state, &wants))
}

/// `{owner, from, last, read?: [{at, message}], partway?: {message, parts},
/// placing: {system, schema}}` → `{state, wants, turn}`: `step::pass`.
pub(super) fn pass_begin(raw: &[u8]) -> Result<Value, Failure> {
    let begun: Pass = quiet_input(raw)?;
    let (state, wants) = step::pass(begun);
    Ok(next(&state, &wants))
}

/// `{owner, audience, of: {committed: {theirKey, facts: [{fact, topic?,
/// standing?}]}} | {put: [{memory, text, standing?, replaced?}]}}` → as
/// [`pass_begin`]: `step::nodes`.
pub(super) fn nodes_begin(raw: &[u8]) -> Result<Value, Failure> {
    let begun: Begun = quiet_input(raw)?;
    let (state, wants) = step::nodes(begun).map_err(|_| unfit())?;
    Ok(next(&state, &wants))
}

/// What was got: one of these.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum GotIn {
    Left(u64),
    Answer(String),
    Failed(Model),
    Waited(bool),
    Started(bool),
    Read(Read),
    Mind(bool),
    Wrote(bool),
    WroteRows(usize),
    Cut(bool),
}

/// `{state, turn?, got: {left} | {answer} | {failed} | {waited: true} |
/// {started: true} | {read} | {mind} | {wrote} | {wroteRows} | {cut: true}}` →
/// as [`not_to_keep_begin`], [`pass_begin`] and [`nodes_begin`]: `step::step`.
pub(super) fn step(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        state: State,
        #[serde(default)]
        turn: Option<Turn>,
        got: GotIn,
    }
    let mut req: In = quiet_input(raw)?;
    let got = match req.got {
        GotIn::Left(micros) => Got::Left(Duration::from_micros(micros)),
        GotIn::Answer(raw) => Got::Answer(Ok(raw)),
        GotIn::Failed(why) => Got::Answer(Err(why)),
        GotIn::Waited(true) => Got::Waited,
        GotIn::Started(true) => Got::Started,
        GotIn::Read(read) => Got::Read(read),
        GotIn::Mind(held) => Got::Mind(held),
        GotIn::Wrote(wrote) => Got::Wrote(wrote),
        GotIn::WroteRows(rows) => Got::WroteRows(rows),
        GotIn::Cut(true) => Got::Cut,
        GotIn::Waited(false) | GotIn::Started(false) | GotIn::Cut(false) => return Err(unfit()),
    };
    let wants = step::step(&mut req.state, req.turn, got).map_err(|_| unfit())?;
    Ok(next(&req.state, &wants))
}
