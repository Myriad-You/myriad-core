//! What they asked not to keep, a step at a time: a host whose answers are
//! given by the test, its state through JSON and back at every step.

use std::collections::{BTreeSet, VecDeque};
use std::time::Duration;

use myriad_merope::not_to_keep::ITEMS_PER_ASK;
use serde_json::Value;

use super::not_to_keep::{NotToKeep, Of, Outcome, Told};
use super::step::{Done, Got, Next, Note, State, Unfit, Want, not_to_keep, step};
use super::{Failure, Model};

const ASK: &str = "不要记和房东吵架的事";
const NONE: &str = r#"{"drop":[]}"#;
const FIRST: &str = r#"{"drop":[0]}"#;
/// Nothing that reads.
const ODD: &str = "没有";

/// What was asked, waited for and seen of the time, in order.
#[derive(Default)]
struct Did {
    all: Vec<String>,
    asked: Vec<Vec<String>>,
}

impl Did {
    fn asks(&self) -> usize {
        self.asked.len()
    }
}

/// An answer as the site's own scenes give it: `!…` failed so, and none
/// left is nothing there.
fn answer(raw: Option<&str>) -> Result<String, Model> {
    match raw {
        None => Err(Model::Unavailable),
        Some(raw) => match raw.strip_prefix('!') {
            Some(word) => Err(Model::named(&format!("model_{word}")).unwrap()),
            None => Ok(raw.to_string()),
        },
    }
}

fn items(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| text.to_string()).collect()
}

fn many(count: usize) -> Vec<String> {
    (0..count).map(|nth| format!("第{nth}件")).collect()
}

/// Gone over to the end, `answers` given in order. With `left`, that much
/// time is left, less what is waited.
fn goes(of: Of, items: &[String], answers: &[&str], left: Option<Duration>) -> (Outcome, Did) {
    let mut answers: VecDeque<&str> = answers.iter().copied().collect();
    let mut left_now = left.unwrap_or_default();
    let mut did = Did::default();
    let (mut state, mut next) = not_to_keep(NotToKeep {
        owner: 7,
        asked: vec![ASK.into()],
        who: None,
        items: items.to_vec(),
        of,
        timed: left.is_some(),
    });
    loop {
        let Next { wants, done, .. } = next;
        let mut got = None;
        for want in wants {
            assert!(got.is_none(), "wanted after what the step is given");
            match want {
                Want::Ask(ask) => {
                    did.all.push(format!("ask {}", ask.within.as_millis()));
                    let input: Value = serde_json::from_str(&ask.input).unwrap();
                    let shown = input["items"].as_array().unwrap().iter();
                    did.asked
                        .push(shown.map(|item| item["text"].to_string()).collect());
                    got = Some(Got::Answer(answer(answers.pop_front())));
                }
                Want::Wait { long } => {
                    did.all.push(format!("wait {}", long.as_millis()));
                    left_now = left_now.saturating_sub(long);
                    got = Some(Got::Waited);
                }
                Want::TimeLeft => {
                    did.all.push("left".into());
                    got = Some(Got::Left(left_now));
                }
                Want::Note { what: Note::Judged } => did.all.push("judged".into()),
                _ => panic!("wants something of a pass"),
            }
        }
        if let Some(Done::NotToKeep(outcome)) = done {
            assert!(got.is_none(), "wanted once it is done");
            assert!(
                step(&mut state, None, Got::Waited).is_err(),
                "on from its end"
            );
            return (outcome, did);
        }
        let kept = serde_json::to_string(&state).unwrap();
        state = serde_json::from_str(&kept).unwrap();
        next = match step(&mut state, None, got.expect("something wanted")) {
            Ok(next) => next,
            Err(Unfit) => panic!("does not fit"),
        };
    }
}

fn told(of: Of, items: &[String], answers: &[&str]) -> (Outcome, usize) {
    let (outcome, did) = goes(of, items, answers, None);
    (outcome, did.asks())
}

/// Which are left out of `items`, told or not told, or why it failed.
fn out(of: Of, items: &[String], answers: &[&str]) -> (Result<Vec<usize>, Failure>, usize) {
    let (outcome, asks) = told(of, items, answers);
    let all = |told: Told| {
        let all: BTreeSet<usize> = told.out.into_iter().chain(told.untold).collect();
        all.into_iter().collect()
    };
    (outcome.told.map(all), asks)
}

#[test]
fn nothing_is_asked_of_nothing() {
    let two = items(&["跟楼上那位又闹僵了", "周末去爬山"]);
    assert_eq!(told(Of::Again, &[], &[]).1, 0);
    let blank = items(&["", "  "]);
    assert_eq!(out(Of::Again, &blank, &[]), (Ok(vec![]), 0));
    let (_, next) = not_to_keep(NotToKeep {
        owner: 7,
        asked: Vec::new(),
        who: None,
        items: two.clone(),
        of: Of::Held,
        timed: true,
    });
    let Some(Done::NotToKeep(outcome)) = next.done else {
        panic!("asked something");
    };
    assert!(next.wants.is_empty());
    assert_eq!(outcome.told, Ok(Told::default()));
    // The places are those among all of them.
    let gaps = items(&["", "跟楼上那位又闹僵了", " ", "周末去爬山"]);
    assert_eq!(
        out(Of::Again, &gaps, &[r#"{"drop":[1]}"#]),
        (Ok(vec![3]), 1)
    );
}

/// All of it to be left out is looked at again, and only what both say is.
#[test]
fn all_of_it_is_looked_at_again() {
    let two = items(&["跟楼上那位又闹僵了", "周末去爬山"]);
    let all = r#"{"drop":[0,1]}"#;
    assert_eq!(out(Of::Again, &two, &[FIRST]), (Ok(vec![0]), 1));
    let (outcome, asks) = told(Of::Again, &two, &[all, FIRST]);
    assert_eq!((outcome.told.unwrap().out, asks), ([0].into(), 2));
    let counts = outcome.counts;
    assert_eq!((counts.asks, counts.looked_again), (2, 1));
    assert_eq!((counts.all_left_out, counts.left_out, counts.of), (0, 1, 2));
    let (outcome, _) = told(Of::Again, &two, &[all, all]);
    assert_eq!(outcome.counts.all_left_out, 1);
    assert_eq!(outcome.told.unwrap().out, [0, 1].into());
    // Not answered the second time, it is not told.
    let failed = Err(Failure::Model(Model::Unavailable));
    assert_eq!(out(Of::Again, &two, &[all]), (failed, 2));
}

/// What a part was told stands whatever comes of the next; one refused is
/// asked about one by one, and once all of a part is refused so, the next
/// is not till anything is answered.
#[test]
fn each_part_stands_whatever_comes_of_the_next() {
    let two = many(ITEMS_PER_ASK + 2);
    let rest: BTreeSet<usize> = (ITEMS_PER_ASK..ITEMS_PER_ASK + 2).collect();
    let held = |items: &[String], answers: &[&str]| {
        let (outcome, asks) = told(Of::Held, items, answers);
        (outcome.told.unwrap(), asks)
    };
    let (told, asks) = held(&two, &[r#"{"drop":[3]}"#, "!rejected"]);
    assert_eq!((told.out, told.untold, asks), ([3].into(), rest, 2));
    assert_eq!((told.failure, told.shown), (Some(Model::Rejected), None));
    // The first refused: one by one, the first of it and the last refused.
    let mut answers = vec!["!refused", FIRST, FIRST];
    answers.extend(vec![NONE; ITEMS_PER_ASK - 2]);
    answers.extend(["!refused", r#"{"drop":[1]}"#]);
    let (told, _) = held(&two, &answers);
    assert_eq!(told.out, [0, ITEMS_PER_ASK + 1].into());
    assert_eq!(told.untold, [ITEMS_PER_ASK - 1].into());
    assert_eq!(told.failure, Some(Model::Refused));
    // Nothing answered yet, all of the next refused: one by one too once
    // something is.
    let three = many(2 * ITEMS_PER_ASK + 1);
    let mut answers = vec!["!refused"; ITEMS_PER_ASK + 2];
    answers.push(NONE);
    answers.extend([FIRST, FIRST, "!refused"]);
    answers.extend(vec![NONE; ITEMS_PER_ASK - 2]);
    let (told, asks) = held(&three, &answers);
    assert_eq!(asks, 2 * ITEMS_PER_ASK + 4);
    assert_eq!(told.out, [ITEMS_PER_ASK].into());
    let mut untold: BTreeSet<usize> = (0..ITEMS_PER_ASK).collect();
    untold.insert(ITEMS_PER_ASK + 1);
    assert_eq!(told.untold, untold);
    // All of it refused.
    let (told, asks) = held(&two, &vec!["!refused"; 2 * two.len()]);
    assert_eq!((told.out.len(), told.untold.len()), (0, two.len()));
    assert_eq!(asks, ITEMS_PER_ASK + 2);
}

/// Before one refused is let go of, it is asked about once more, and one
/// told already must be answered: that of one told alone, when any was.
#[test]
fn one_refused_is_let_go_of_only_beside_an_answer() {
    let three = items(&["周末去爬山", "不能说的那句", "跟楼上那位又闹僵了"]);
    let refused = "!refused";
    let once_more = [refused, NONE, refused, NONE, refused, FIRST];
    let (outcome, did) = goes(Of::Again, &three, &once_more, None);
    assert_eq!(outcome.counts.not_written, 1);
    assert_eq!(outcome.told.unwrap().untold, [1].into());
    assert_eq!(did.asked[5], [format!("{:?}", three[0])]);
    // Told once more, it is as told.
    let answers = [refused, NONE, refused, NONE, NONE];
    assert_eq!(out(Of::Again, &three, &answers), (Ok(vec![]), 5));
    // Nothing answered at last: none is let go of when it comes again; what
    // was told stands when it does not.
    for last in [refused, ODD, "!quota", "!unavailable"] {
        let mut answers = vec![refused, NONE, refused, NONE, refused];
        answers.extend([last; 3]);
        let (failed, _) = out(Of::Again, &three, &answers);
        let why = match failed.unwrap_err() {
            Failure::Unreached { shown, last } => {
                assert!(!last.of_what_was_shown());
                shown
            }
            Failure::Model(why) => why,
            other => panic!("{other}"),
        };
        assert_eq!(why, Model::Refused, "{last}");
        assert_eq!(out(Of::Now, &three, &answers).0, Ok(vec![1]), "{last}");
    }
    // Asked of one told alone, not of one told with others.
    let more = many(ITEMS_PER_ASK + 2);
    let answers = [NONE, refused, refused, NONE, refused, NONE];
    let (outcome, did) = goes(Of::Again, &more, &answers, None);
    assert_eq!(outcome.told.unwrap().untold, [ITEMS_PER_ASK].into());
    assert_eq!(did.asks(), 6);
    assert_eq!(did.asked[5], [format!("{:?}", more[ITEMS_PER_ASK + 1])]);
    // One that never reads was answered, and is not asked about once more.
    let answers = [refused, NONE, ODD, ODD, ODD, NONE];
    assert_eq!(out(Of::Again, &three, &answers), (Ok(vec![1]), 6));
    // None told at all: it may be who asks.
    for last in [refused, "!rejected"] {
        let answers = [refused, refused, refused, last];
        assert!(out(Of::Now, &three, &answers).0.is_err());
    }
}

/// How each ask is tried: again only what may do so, and told as answered
/// only once it reads.
#[test]
fn an_ask_is_tried_three_times_at_most() {
    let two = items(&["跟楼上那位又闹僵了", "周末去爬山"]);
    let did = |answers: &[&str]| goes(Of::Held, &two, answers, None).1.all;
    let beyond = r#"{"drop":[2]}"#;
    assert_eq!(did(&[NONE]), ["ask 30000", "judged"]);
    assert_eq!(
        did(&["!timeout", beyond, NONE]),
        [
            "ask 30000",
            "wait 2000",
            "ask 30000",
            "wait 4000",
            "ask 30000",
            "judged"
        ]
    );
    // Refused, or not to be asked now: not asked again.
    for failure in ["!rejected", "!quota", "!unavailable", "!rate_limited"] {
        assert_eq!(did(&[failure]), ["ask 30000"], "{failure}");
    }
    // Never read: not told once of any answer.
    let never = did(&[beyond, ODD, beyond, ODD, ODD, ODD, ODD, ODD, ODD]);
    assert_eq!(never.len(), 15);
    assert!(!never.contains(&"judged".to_string()));
}

/// How much time is left is seen after the wait and not before it: with
/// less than two seconds then, it is not asked.
#[test]
fn time_is_seen_once_the_wait_is_over() {
    let one = items(&["周末去爬山"]);
    let within = |left: u64| {
        let left = Some(Duration::from_millis(left));
        let (outcome, did) = goes(Of::Held, &one, &[ODD, ODD, ODD], left);
        (outcome.told.unwrap(), did.all)
    };
    let (told, did) = within(3_999);
    assert_eq!(did, ["left", "ask 3999", "wait 2000", "left"]);
    // Out of time, whatever the last of them came to; and what it was shown
    // did not read all the same.
    assert_eq!(told.failure, Some(Model::Timeout));
    assert_eq!(told.shown, Some(Model::InvalidOutput));
    let (told, did) = within(4_000);
    let again = ["left", "ask 4000", "wait 2000", "left", "ask 2000"];
    assert_eq!(did[..5], again);
    assert_eq!(did[5..], ["wait 4000", "left"]);
    assert_eq!(told.failure, Some(Model::Timeout));
    let (told, did) = within(60_000);
    assert_eq!(did[1], "ask 30000");
    assert_eq!(did.len(), 8);
    assert_eq!(told.failure, Some(Model::InvalidOutput));
    assert_eq!(within(1_999).1, ["left"]);
}

/// One that could not be asked about now, beside one that did not read.
#[test]
fn out_of_time_is_told_from_what_it_was_shown() {
    let three = items(&["周末去爬山", "不能说的那句", "跟楼上那位又闹僵了"]);
    let answers = ["!refused", NONE, ODD];
    let left = Some(Duration::from_millis(3_500));
    let (outcome, _) = goes(Of::Again, &three, &answers, left);
    let failed = Failure::Unreached {
        last: Model::Timeout,
        shown: Model::Refused,
    };
    assert_eq!(outcome.told, Err(failed));
    assert_eq!(outcome.counts.not_written, 0);
}

/// A state that points at nothing of its own is refused, and not gone on
/// with.
#[test]
fn a_state_that_does_not_fit_is_refused() {
    let begun = || {
        let (state, _) = not_to_keep(NotToKeep {
            owner: 7,
            asked: vec![ASK.into()],
            who: None,
            items: many(3),
            of: Of::Again,
            timed: false,
        });
        serde_json::to_value(&state).unwrap()
    };
    let fits = |state: Value| {
        let mut state: State = serde_json::from_value(state).unwrap();
        step(&mut state, None, Got::Answer(Ok(NONE.into()))).is_ok()
    };
    assert!(fits(begun()));
    for (at, wrong) in [
        ("/notToKeep/items", serde_json::json!(["一件"])),
        ("/notToKeep/look/len", 4.into()),
        ("/notToKeep/look/len", 0.into()),
        ("/notToKeep/look/first", u64::MAX.into()),
        ("/notToKeep/look/tried", 4.into()),
        // Of its part, and not all of it.
        ("/notToKeep/look/len", 2.into()),
        ("/notToKeep/places", serde_json::json!([0, 0, 1])),
        ("/notToKeep/places", serde_json::json!([1, 0, 2])),
        ("/notToKeep/out", serde_json::json!([3])),
        ("/notToKeep/untold", serde_json::json!([3])),
        ("/notToKeep/refused", serde_json::json!([3])),
        ("/notToKeep/together", serde_json::json!([3])),
        ("/notToKeep/at", serde_json::json!({ "part": 1 })),
        (
            "/notToKeep/at",
            serde_json::json!({ "alone": { "why": "together", "left": [] } }),
        ),
    ] {
        let mut state = begun();
        *state.pointer_mut(at).unwrap() = wrong.clone();
        assert!(!fits(state), "{at} {wrong}");
    }
}
