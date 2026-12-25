//! What going over a private talk answered, made into what is kept
//! (`myriad_merope::settle_raw`, `myriad_memory::keep`), and the words a
//! memory quotes (`myriad_memory::quoted`). What comes in is what people
//! said, so a refusal quotes none of it.

use std::collections::BTreeSet;

use myriad_agent_rules::Concept;
use myriad_memory::{
    keep::{self, Had, New, Replacing, Unshown, Update},
    quoted,
};
use myriad_merope::{
    chat_remember::{Asked, parse_already, words_of},
    settle_raw::{self, Line, RawSettled, Who, stretch::Spoken},
    topics::Topic,
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{at, quiet_input};
use crate::Failure;

fn unfit() -> Failure {
    Failure::BadInput("input does not fit the call".into())
}

/// Each of `places` is one of `all`.
fn within(places: &BTreeSet<usize>, all: usize) -> Result<(), Failure> {
    match places.last() {
        Some(last) if *last >= all => Err(unfit()),
        _ => Ok(()),
    }
}

/// `{text}` → `{words}`: `chat_remember::words_of`, null with too little in
/// it to be gone over.
pub(super) fn words(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        text: String,
    }
    let req: In = quiet_input(raw)?;
    Ok(json!({ "words": words_of(&req.text) }))
}

/// `{evidence, lines}` → `{quotes: [{text, whole, lines}]}`:
/// `quoted::quotes`, each with which of `lines` it quotes (`Quote::among`).
pub(super) fn quotes(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        evidence: String,
        lines: Vec<String>,
    }
    let req: In = quiet_input(raw)?;
    let said: Vec<String> = req.lines.iter().map(|line| quoted::folded(line)).collect();
    let quotes: Vec<Value> = quoted::quotes(Some(&req.evidence))
        .into_iter()
        .map(|quote| {
            json!({ "text": quote.text, "whole": quote.whole, "lines": quote.among(&said) })
        })
        .collect();
    Ok(json!({ "quotes": quotes }))
}

/// `{asked, newly: [{fact, evidence, said?, replaces}]}` → `{asked}`:
/// `settle_raw::asked_for_again`.
pub(super) fn asked_again(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        asked: Vec<String>,
        newly: Vec<Asked>,
    }
    let req: In = quiet_input(raw)?;
    Ok(json!({ "asked": settle_raw::asked_for_again(&req.asked, &req.newly) }))
}

/// `{settled}` → `{items}`: `RawSettled::items`.
pub(super) fn items(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        settled: RawSettled,
    }
    let req: In = quiet_input(raw)?;
    Ok(json!({ "items": req.settled.items() }))
}

/// `{settled, places}` → `{settled, facts}`: `RawSettled::leave_out`.
pub(super) fn leave_out(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        settled: RawSettled,
        places: BTreeSet<usize>,
    }
    let mut req: In = quiet_input(raw)?;
    within(&req.places, req.settled.items().len())?;
    let facts = req.settled.leave_out(&req.places);
    Ok(json!({ "settled": req.settled, "facts": facts }))
}

/// `{first, again, gone}` → `{settled}`: `RawSettled::put_together`.
pub(super) fn put_together(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        first: RawSettled,
        again: RawSettled,
        gone: BTreeSet<usize>,
    }
    let req: In = quiet_input(raw)?;
    within(&req.gone, req.first.settled.lasting.len())?;
    Ok(json!({ "settled": req.first.put_together(req.again, &req.gone) }))
}

pub(super) fn update(update: &Update) -> Value {
    let mut out = json!({
        "supersedes": update.supersedes,
        "concepts": update.concepts,
        "cues": update.cues,
        "standing": update.standing,
        "from": update.from,
    });
    for (name, words) in [("fact", &update.fact), ("evidence", &update.evidence)] {
        if let Some(words) = words {
            out[name] = json!(words);
        }
    }
    if let Some(topic) = &update.topic {
        out["topic"] = json!(topic);
    }
    if let Some(line) = update.taken_back_in {
        out["takenBackIn"] = json!(line);
    }
    out
}

/// `{settled, lines: [{message, theirs, text, at, gone?}], parts: [{line,
/// who, text, inGame?, before?}], offered: [{name, aliases?}]}` → `{updates,
/// asked, said, putOnto, letGo, rests: [{evidence, first, lines}]}`:
/// `keep::given`. `parts` is what the model was shown, each with the place of
/// its line in `lines`.
pub(super) fn given(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct LineIn {
        message: String,
        theirs: bool,
        text: String,
        at: i64,
        #[serde(default)]
        gone: bool,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct PartIn {
        line: usize,
        who: String,
        text: String,
        #[serde(default)]
        in_game: bool,
        #[serde(default)]
        before: bool,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct TopicIn {
        name: String,
        #[serde(default)]
        aliases: Vec<String>,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        settled: RawSettled,
        lines: Vec<LineIn>,
        parts: Vec<PartIn>,
        offered: Vec<TopicIn>,
    }
    let req: In = quiet_input(raw)?;
    let lines = (req.lines.iter())
        .map(|line| {
            Ok(Spoken {
                message: &line.message,
                theirs: line.theirs,
                text: &line.text,
                at: at(line.at)?.fixed_offset(),
                gone: line.gone,
                passed: &[],
            })
        })
        .collect::<Result<Vec<_>, Failure>>()?;
    let parts = (req.parts.iter())
        .map(|part| {
            Ok(Line {
                who: match part.who.as_str() {
                    "them" => Who::Them,
                    "you" => Who::You,
                    "passed" => Who::Passed,
                    _ => return Err(unfit()),
                },
                text: &part.text,
                in_game: part.in_game,
                before: part.before,
                at: None,
                message: Some(lines.get(part.line).ok_or_else(unfit)?.message),
            })
        })
        .collect::<Result<Vec<_>, Failure>>()?;
    let of: Vec<usize> = req.parts.iter().map(|part| part.line).collect();
    let offered: Vec<Topic> = (req.offered.iter())
        .map(|topic| Topic {
            name: &topic.name,
            aliases: &topic.aliases,
            holds: &[],
        })
        .collect();
    let given = keep::given(req.settled, &lines, &parts, &of, &offered);
    let updates = |all: &[Update]| -> Vec<Value> { all.iter().map(update).collect() };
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
                "first": rests.first.timestamp_micros(),
                "lines": rests.lines,
            })
        })
        .collect();
    Ok(json!({
        "updates": updates(&given.updates),
        "asked": updates(&given.asked),
        "said": said,
        "putOnto": given.put_onto,
        "letGo": given.let_go,
        "rests": rests,
    }))
}

/// Two alike: the place of the new one among the updates, and the one she
/// had.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PairIn {
    update: usize,
    known: String,
}

/// `{updates: [{fact?, concepts?}], unshown: [{text, concepts?}]}` →
/// `{pairs: [{update, known}]}`: `keep::alike_unshown`.
pub(super) fn alike(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct UpdateIn {
        #[serde(default)]
        fact: Option<String>,
        #[serde(default)]
        concepts: Vec<Concept>,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct UnshownIn {
        text: String,
        #[serde(default)]
        concepts: Vec<Concept>,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        updates: Vec<UpdateIn>,
        unshown: Vec<UnshownIn>,
    }
    let req: In = quiet_input(raw)?;
    let updates: Vec<New> = (req.updates.iter())
        .map(|update| New {
            fact: update.fact.as_deref(),
            concepts: &update.concepts,
        })
        .collect();
    let unshown: Vec<Unshown> = (req.unshown.into_iter())
        .map(|known| Unshown {
            text: known.text,
            concepts: known.concepts,
        })
        .collect();
    let pairs: Vec<Value> = keep::alike_unshown(&updates, &unshown)
        .into_iter()
        .map(|(update, known)| json!({ "update": update, "known": known }))
        .collect();
    Ok(json!({ "pairs": pairs }))
}

/// `{updates: [{fact?, supersedes?}], pairs: [{update, known}], answer,
/// goingOver, had: [{text, concepts?, forGood?}]}` → `{updates: [{of, fact?,
/// supersedes}], whatSheHad}`: `keep::judged`, `answer` being the judgment as
/// it came (`chat_remember::parse_already`).
pub(super) fn already(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct UpdateIn {
        #[serde(default)]
        fact: Option<String>,
        #[serde(default)]
        supersedes: Vec<String>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct HadIn {
        text: String,
        #[serde(default)]
        concepts: Vec<Concept>,
        #[serde(default)]
        for_good: bool,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct In {
        updates: Vec<UpdateIn>,
        pairs: Vec<PairIn>,
        answer: String,
        going_over: bool,
        had: Vec<HadIn>,
    }
    let req: In = quiet_input(raw)?;
    if (req.pairs.iter()).any(|pair| pair.update >= req.updates.len()) {
        return Err(unfit());
    }
    let updates = (req.updates.into_iter())
        .map(|update| Replacing {
            fact: update.fact,
            supersedes: update.supersedes,
        })
        .collect();
    let pairs: Vec<(usize, String)> = (req.pairs.into_iter())
        .map(|pair| (pair.update, pair.known))
        .collect();
    let had: Vec<Had> = (req.had.iter())
        .map(|had| Had {
            text: had.text.clone(),
            concepts: &had.concepts,
            for_good: had.for_good,
        })
        .collect();
    let verdicts = parse_already(&req.answer, pairs.len());
    let judged = keep::judged(updates, &pairs, &verdicts, req.going_over, &had);
    let updates: Vec<Value> = (judged.updates.iter())
        .map(|(of, update)| {
            let mut out = json!({ "of": of, "supersedes": update.supersedes });
            if let Some(fact) = &update.fact {
                out["fact"] = json!(fact);
            }
            out
        })
        .collect();
    Ok(json!({ "updates": updates, "whatSheHad": judged.what_she_had }))
}
