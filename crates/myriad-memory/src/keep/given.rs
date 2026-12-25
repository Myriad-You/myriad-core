//! What the answer of a pass gone over gives to keep: each change of what
//! she knows, one at a time, with the lines it comes from; what she said
//! worth keeping having said; which of their messages are let go; and what
//! each rests on, by what it quotes.

use std::collections::{BTreeMap, BTreeSet};

use myriad_agent_rules::Concept;
use myriad_merope::{
    chat_remember::Asked,
    diary::compact_summary,
    happened::Standing,
    settle_raw::{Line, RawSettled, stretch::Spoken},
    topics::{GoesUnder, Topic, goes_under},
};

use super::At;
use crate::{
    quoted::{Quote, folded, quotes},
    record::clean_concepts,
};

/// One change of what she knows. Lines are told by their place in the pass.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Update {
    /// None, `supersedes` is only taken back.
    pub fact: Option<String>,
    pub supersedes: Vec<String>,
    pub evidence: Option<String>,
    /// What `fact` is about, for recall to find it by other names.
    pub concepts: Vec<Concept>,
    /// When it would be worth remembering, as the model gave them.
    pub cues: Vec<String>,
    pub topic: Option<GoesUnder>,
    pub standing: Standing,
    /// The lines it comes from; of a taking back, the line taking it back.
    pub from: Vec<usize>,
    /// The line that took back what it lets go of, for the second look
    /// before forgetting. None known, it is only let go.
    pub taken_back_in: Option<usize>,
}

/// Something she told them that she would remember having said; or, when
/// `hers`, something she said about herself (what she watched and how far,
/// what she likes, what she did, what she thinks): kept as her own, with
/// what it is about, so she says the same to anyone, anywhere
/// (`myriad_merope::own_said`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    pub said: String,
    pub evidence: String,
    pub hers: bool,
    pub concepts: Vec<Concept>,
}

/// The lines something to keep rests on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rests {
    /// When the first of them was said.
    pub first: At,
    /// Those that say what it quotes, one of each message.
    pub lines: Vec<usize>,
}

/// What a pass gives ([`given`]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Given {
    /// What they took back first, then what is kept for good.
    pub updates: Vec<Update>,
    /// What they asked her not to keep: put after `updates` once those are
    /// checked against what she has, for it stands on its own words.
    pub asked: Vec<Update>,
    pub said: Vec<Said>,
    /// Public things they suggested she try herself.
    pub put_onto: Vec<String>,
    /// Of each message they let go of whole, the line of it told so.
    pub let_go: Vec<usize>,
    /// What each thing to keep rests on, by what it quotes (its evidence,
    /// which no check rewrites as it does a fact's words).
    pub rests: BTreeMap<String, Rests>,
}

impl Given {
    /// What quotes `evidence` rests on the line at `place` too, and is told
    /// of it when `told`.
    fn rests_on(&mut self, evidence: &str, lines: &[Spoken], place: usize, told: bool) {
        let line = &lines[place];
        let rests = self
            .rests
            .entry(evidence.to_string())
            .or_insert_with(|| Rests {
                first: line.at,
                lines: Vec::new(),
            });
        rests.first = rests.first.min(line.at);
        if told && !holds(&rests.lines, lines, line.message) {
            rests.lines.push(place);
        }
    }
}

/// Whether a line of `message` is among those at `places`.
fn holds(places: &[usize], lines: &[Spoken], message: &str) -> bool {
    (places.iter()).any(|place| lines[*place].message == message)
}

/// What they asked her not to keep from now on, in place of what it
/// replaces of what they asked before.
pub fn asking(asked: Asked) -> Update {
    Update {
        fact: Some(compact_summary(&asked.fact)),
        supersedes: asked.replaces,
        evidence: Some(asked.evidence),
        ..Update::default()
    }
}

/// Of the lines at `places`, those that say what `evidence` quotes, each
/// part of it on its own: few words are all a line says, not a part of
/// another, unless none says only them.
pub fn saying(evidence: &str, lines: &[Spoken], places: &[usize]) -> Vec<usize> {
    let said: Vec<String> = (places.iter())
        .map(|place| folded(lines[*place].text))
        .collect();
    let mut saying = BTreeSet::new();
    for quote in quotes(Some(evidence)) {
        let surely = quote.strictly();
        let mut of: Vec<usize> = (0..said.len())
            .filter(|at| surely.is_in(&said[*at]))
            .collect();
        if of.is_empty() {
            of.extend((0..said.len()).filter(|at| said[*at].contains(&quote.text)));
        }
        saying.extend(of);
    }
    saying.into_iter().map(|at| places[at]).collect()
}

/// Of the messages `lines` are of, those said whole in `let_go` (places in
/// `parts`), each by the line of it told first: one only a part of which
/// they took back is not let go. `of` is of each of `parts` its line's
/// place in `lines`.
pub fn whole(lines: &[Spoken], parts: &[Line], of: &[usize], let_go: &[usize]) -> Vec<usize> {
    let mut gone: Vec<usize> = Vec::new();
    for place in let_go.iter().filter_map(|part| of.get(*part)) {
        let message = lines[*place].message;
        let all = (0..parts.len())
            .filter(|part| lines[of[*part]].message == message)
            .all(|part| let_go.contains(&part) || (!parts[part].before && !parts[part].to_place()));
        if all && !holds(&gone, lines, message) {
            gone.push(*place);
        }
    }
    gone
}

/// What `got` gives, read of `parts`: the `lines` of the pass as the model
/// was shown them, a long one part by part, `of` being of each part its
/// line's place in `lines`. `offered` is the topics it was shown.
pub fn given(
    got: RawSettled,
    lines: &[Spoken],
    parts: &[Line],
    of: &[usize],
    offered: &[Topic],
) -> Given {
    let mut out = Given::default();
    let local = |part: usize| of.get(part).copied();
    // What they took back first, with nothing in its place, each on its own.
    for one in got.settled.took_back {
        let line = one.said.and_then(local);
        out.updates.push(Update {
            supersedes: vec![one.entry],
            from: line.into_iter().collect(),
            taken_back_in: line,
            ..Update::default()
        });
    }
    // A line that only asks her not to keep something goes with what they
    // took back, unless something is kept of it; any other is judged by what
    // is asked, as every line is.
    let kept_from: BTreeSet<usize> = (got.settled.lasting.iter())
        .flat_map(|fact| fact.from.iter().copied())
        .collect();
    let mut going = got.let_go;
    going.extend((got.asked.iter()).filter_map(|one| {
        let part = one.said.filter(|part| !kept_from.contains(part))?;
        let said = folded(parts.get(part)?.text);
        let mut quotes = quotes(Some(&one.evidence)).into_iter();
        quotes
            .any(|quote| {
                Quote {
                    whole: true,
                    ..quote
                }
                .is_in(&said)
            })
            .then_some(part)
    }));
    out.let_go = whole(lines, parts, of, &going);
    for item in got.settled.lasting {
        let mut from: Vec<usize> = item.from.iter().filter_map(|part| local(*part)).collect();
        from.dedup();
        let quoting = saying(&item.evidence, lines, &from);
        for place in &from {
            let told = quoting.is_empty() || holds(&quoting, lines, lines[*place].message);
            out.rests_on(&item.evidence, lines, *place, told);
        }
        out.updates.push(Update {
            fact: Some(compact_summary(&item.fact)),
            supersedes: item.replaces,
            evidence: Some(item.evidence),
            concepts: concepts_of(item.concepts),
            cues: item.when_for,
            topic: goes_under(&item.topic, offered),
            standing: item.standing,
            from,
            taken_back_in: None,
        });
    }
    for said in got.said {
        let hers: Vec<usize> = (0..lines.len())
            .filter(|place| {
                let line = &lines[*place];
                !line.gone && !line.theirs && folded(line.text).contains(&said.evidence)
            })
            .collect();
        let mut quoting = saying(&said.evidence, lines, &hers);
        if quoting.is_empty() {
            quoting.extend(hers.first());
        }
        for place in hers {
            let told = holds(&quoting, lines, lines[place].message);
            out.rests_on(&said.evidence, lines, place, told);
        }
        out.said.push(Said {
            said: compact_summary(&said.said),
            evidence: said.evidence,
            hers: said.hers,
            concepts: concepts_of(said.concepts),
        });
    }
    out.put_onto = got.put_onto;
    // What they asked her not to keep, each in the line asking it.
    for one in got.asked {
        let line = one.said.and_then(local);
        if let Some(line) = line {
            out.rests_on(&one.evidence, lines, line, true);
        }
        out.asked.push(Update {
            from: line.into_iter().collect(),
            ..asking(one)
        });
    }
    out
}

/// As the model gave them, cleaned; none when it gave no list of them.
fn concepts_of(given: serde_json::Value) -> Vec<Concept> {
    clean_concepts(serde_json::from_value(given).unwrap_or_default())
}
