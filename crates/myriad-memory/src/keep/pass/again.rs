//! What is looked at once more: what the first answer doubts, what is asked
//! again about the lines it accounted for nowhere, and the two put together.

use std::collections::BTreeSet;
use std::time::Duration;

use myriad_merope::chat_remember::{Asked, Lasting};
use myriad_merope::settle_raw::{Line, RawSettled, Who};
use myriad_merope::take_back_check::{self as check, Says};
use serde_json::Value;

use super::super::not_to_keep::{NotToKeep, Of};
use super::super::step::{Ask, Deadline, Note, Shape, Voice};
use super::port::OnLane;
use super::{Dropped, flow::CHECKED_AFTER};
use crate::quoted::folded;

/// Looking once more whether something was taken back, at most.
const TIMEOUT: Duration = Duration::from_secs(30);
/// Longest line of theirs asked about: whole, so what it takes back is read
/// with all they said beside it.
const LINE_CHARS: usize = 12_000;

/// How long looking once more may take, by what is left of the pass.
pub(super) async fn check_within(on: OnLane<'_>) -> Duration {
    on.left(Deadline::Pass, CHECKED_AFTER, TIMEOUT).await
}

/// What of `again` says anything of what they asked her not to keep in the
/// first answer (`newly`) left out of it, and how many facts that was. When
/// that cannot be told, none of it is kept: the first stands as it is.
async fn without_newly_asked(
    on: OnLane<'_>,
    owner: i32,
    newly: &[Asked],
    mut again: RawSettled,
) -> (Option<RawSettled>, usize) {
    if newly.is_empty() {
        return (Some(again), 0);
    }
    let items = again.items();
    if items.is_empty() {
        return (Some(again), 0);
    }
    let mut asked: Vec<String> = Vec::with_capacity(newly.len());
    for one in newly {
        if !asked.contains(&one.fact) {
            asked.push(one.fact.clone());
        }
    }
    let count = items.len();
    let told = NotToKeep {
        owner,
        asked,
        who: None,
        items,
        of: Of::Again,
        timed: true,
    };
    let told = match on.not_to_keep(told, CHECKED_AFTER).await.told {
        Ok(told) => told,
        Err(why) => {
            on.note(Note::NotJudged { items: count, why });
            return (None, 0);
        }
    };
    let drop: BTreeSet<usize> = told.out.into_iter().chain(told.untold).collect();
    let facts = again.leave_out(&drop);
    (Some(again), facts)
}

/// `got` with what was `told` of what it doubts, and `again`, if there is a
/// second answer: judged by what they asked her not to keep in the first,
/// looked at for what it doubts itself, and put together with it.
pub(super) async fn with_second_pass(
    on: OnLane<'_>,
    owner: i32,
    mut got: RawSettled,
    again: Option<RawSettled>,
    told: &[Option<bool>],
    lines: &[Line<'_>],
) -> (RawSettled, Dropped) {
    let mut dropped = Dropped::default();
    let else_said = told_something_else(&got, told);
    let before = got.settled.lasting.len();
    got.doubts_told(told);
    dropped.doubts_taken_back += before - got.settled.lasting.len();
    if let Some(again) = again {
        let (again, left_out) = without_newly_asked(on, owner, &got.asked, again).await;
        dropped.not_to_keep_dropped += left_out;
        if let Some(mut again) = again {
            let within = check_within(on).await;
            let told = doubts(on, owner, &again, lines, within).await;
            let before = again.settled.lasting.len();
            again.doubts_told(&told);
            dropped.doubts_taken_back += before - again.settled.lasting.len();
            let within = check_within(on).await;
            let gone = taken_back(on, owner, &got, &again.let_go, &else_said, lines, within).await;
            dropped.again_taken_back = gone.len();
            got = got.put_together(again, &gone);
        }
    }
    dropped.parse = got.dropped.clone();
    (got, dropped)
}

/// What `got` keeps that it doubted and was `told` to be something else they
/// said.
fn told_something_else(got: &RawSettled, told: &[Option<bool>]) -> Vec<String> {
    (got.doubted.iter().zip(told))
        .filter(|(_, told)| **told == Some(false))
        .filter_map(|(doubt, _)| got.settled.lasting.get(doubt.fact))
        .map(|fact| fact.fact.clone())
        .collect()
}

/// Which of the facts `first` keeps, taken from the lines `let_go` (by their
/// place) alone, the second look says they took back in the lines asked
/// about again. Unanswered, or told already to be something else
/// (`else_said`), they are kept.
async fn taken_back(
    on: OnLane<'_>,
    owner: i32,
    first: &RawSettled,
    let_go: &[usize],
    else_said: &[String],
    lines: &[Line<'_>],
    within: Duration,
) -> BTreeSet<usize> {
    let said = texts(lines, first.left.iter());
    let kept = &first.settled.lasting;
    let places: Vec<usize> = (0..kept.len())
        .filter(|place| {
            let fact = &kept[*place];
            !else_said.contains(&fact.fact)
                && !fact.from.is_empty()
                && fact.from.iter().all(|index| let_go.contains(index))
        })
        .collect();
    let after = vec![said; places.len()];
    let told = told(on, owner, kept, lines, &places, &after, within).await;
    (places.into_iter().zip(told))
        .filter(|(_, told)| *told == Some(true))
        .map(|(place, _)| place)
        .collect()
}

fn texts<'a>(lines: &[Line<'_>], places: impl Iterator<Item = &'a usize>) -> String {
    places
        .filter_map(|index| lines.get(*index))
        .map(|line| line.text)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Of each fact `got` doubts, whether they took it back in what they said
/// from its lines on, in the time `within`: None when no answer came.
pub(super) async fn doubts(
    on: OnLane<'_>,
    owner: i32,
    got: &RawSettled,
    lines: &[Line<'_>],
    within: Duration,
) -> Vec<Option<bool>> {
    let kept = &got.settled.lasting;
    let places: Vec<usize> = got.doubted.iter().map(|doubt| doubt.fact).collect();
    let after: Vec<String> = (places.iter())
        .map(|place| {
            let from = &kept[*place].from;
            let first = from.iter().min().copied().unwrap_or(0);
            (lines.iter().enumerate().skip(first))
                .filter(|(index, line)| {
                    line.who == Who::Them && !line.before && !line.in_game && !from.contains(index)
                })
                .map(|(_, line)| line.text)
                .collect::<Vec<_>>()
                .join("\n")
        })
        .collect();
    told(on, owner, kept, lines, &places, &after, within).await
}

fn shares(one: &Lasting, other: &Lasting) -> bool {
    one.from.iter().any(|index| other.from.contains(index))
}

/// Whether another of the facts `kept` is from a line of the one at `place`.
fn shared(kept: &[Lasting], place: usize) -> bool {
    (0..kept.len()).any(|other| other != place && shares(&kept[place], &kept[other]))
}

/// Whether they took back each of the facts `places`: shown its lines whole
/// ("what I said of work, forget it") and what they said `after`; and where
/// something else is from its lines and none of it is, shown what it quotes
/// of them ("forget all that"). None when no answer came.
async fn told(
    on: OnLane<'_>,
    owner: i32,
    kept: &[Lasting],
    lines: &[Line<'_>],
    places: &[usize],
    after: &[String],
    within: Duration,
) -> Vec<Option<bool>> {
    if within.is_zero() {
        return vec![None; places.len()];
    }
    on.start(Deadline::Look, within).await;
    let mut whole = Vec::new();
    for (place, after) in places.iter().zip(after) {
        let theirs = texts(lines, kept[*place].from.iter());
        whole.push(says(on, owner, &theirs, after, &kept[*place]).await);
    }
    let mut told = whole.clone();
    for (at, place) in places.iter().enumerate() {
        let taken = (places.iter().zip(&whole))
            .any(|(other, whole)| *whole == Some(true) && shares(&kept[*place], &kept[*other]));
        if taken || !shared(kept, *place) {
            continue;
        }
        let evidence = &kept[*place].evidence;
        match says(on, owner, evidence, &after[at], &kept[*place]).await {
            Some(false) => {}
            said => told[at] = said,
        }
    }
    told
}

/// Whether `theirs` and then `said` takes back `fact`, all of it; None when
/// no answer came, or it is too long to be read as one.
async fn says(
    on: OnLane<'_>,
    owner: i32,
    theirs: &str,
    said: &str,
    fact: &Lasting,
) -> Option<bool> {
    let left = on.left(Deadline::Look, Duration::ZERO, Duration::MAX).await;
    if left.is_zero() {
        return None;
    }
    let line = format!("{theirs}\n{said}");
    let line = line.trim();
    if line.chars().count() > LINE_CHARS {
        return None;
    }
    let answer = on.ask(|| Ask {
        operation: "take_back_check",
        voice: Voice::Judge,
        owner,
        source: "merope",
        shape: Shape::ByProvider,
        read_by_asker: false,
        cached: None,
        output_at_most: None,
        within: TIMEOUT.min(left),
        cut_after: Some(left),
        system: check::system(),
        input: shown(line, &fact.fact),
        schema_name: check::SCHEMA_NAME,
        schema: check::schema(),
    });
    let says = check::read(answer.await.ok()?)?;
    Some(says == Says::TakesBack)
}

/// Their line, whole, and what she kept.
fn shown(line: &str, kept: &str) -> String {
    let mut input: Value = serde_json::from_str(&check::input("", kept)).unwrap_or_default();
    input["line"] = folded(line).into();
    input.to_string()
}
