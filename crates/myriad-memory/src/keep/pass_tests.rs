//! A pass of a private talk, a step at a time: a host whose lines and
//! answers are given by the test, its state through JSON and back at every
//! step.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::Duration;

use chrono::{DateTime, FixedOffset};
use myriad_merope::topics::GoesUnder;
use serde_json::{Value, json};

use super::pass::{
    AskedBefore, Kind, Line, Memory, Moment, Node, Outcome, Pass, Placing, Read, ToCommit, What,
    Write,
};
use super::step::{Ask, Deadline, Done, Got, Lane, Next, Note, State, Turn, Want, pass, step};
use super::{Failure, Model};

#[path = "pass_place_tests.rs"]
mod placing;

const START: i64 = 1_790_000_000_000_000;

fn minute(nth: i64) -> Moment {
    let at: DateTime<FixedOffset> = DateTime::from_timestamp_micros(START + nth * 60_000_000)
        .unwrap()
        .fixed_offset();
    Moment(at)
}

fn line(nth: usize, theirs: bool, text: &str) -> Line {
    Line {
        message: format!("m{nth}"),
        theirs,
        text: text.into(),
        at: minute(nth as i64),
        gone: false,
        in_game: false,
        passed: Vec::new(),
    }
}

fn theirs(texts: &[&str]) -> Vec<Line> {
    (texts.iter().enumerate())
        .map(|(nth, text)| line(nth, true, text))
        .collect()
}

fn fact(text: &str, evidence: &str, from: &[usize]) -> Value {
    json!({
        "fact": text, "evidence": evidence, "from": from, "concepts": [], "whenFor": [],
        "topic": { "on": "", "name": "" },
        "happened": { "from": "", "to": "", "about": false },
        "state": "", "open": null, "replaces": [],
    })
}

fn answer(lasting: &[Value], let_go: &[usize], asked: &[Value]) -> String {
    json!({
        "lasting": lasting, "tookBack": [], "moment": [], "known": [], "letGo": let_go,
        "said": [], "own": [], "putOnto": [], "notToKeep": asked,
    })
    .to_string()
}

/// What a host has, and what it was wanted for.
#[derive(Default)]
struct Host {
    owner: i32,
    lines: Vec<Line>,
    asked_before: Vec<AskedBefore>,
    memories: Vec<Memory>,
    nodes: Vec<Node>,
    /// The messages on her nodes, and on which; none told, all of them are,
    /// in the inbox. A node of these that went into another: which.
    placed: Option<BTreeMap<String, Option<String>>>,
    went_into: BTreeMap<&'static str, &'static str>,
    /// Her mind is on another device; or here, and held now.
    elsewhere: bool,
    holds: bool,
    /// By operation, in order; `!…` failed so, and none left is nothing
    /// there.
    answers: BTreeMap<&'static str, VecDeque<String>>,
    /// What is left of the pass's time, and taken from it by each ask.
    left: Duration,
    an_ask_takes: Duration,
    /// This of what is read or written cannot be, once it was so often; and
    /// can be again after so many times.
    fails: Option<&'static str>,
    fails_after: usize,
    fails_times: Option<usize>,
    /// The time of what this is wanted within is up as it is done.
    cut_at: Option<&'static str>,
    /// By lane, what was wanted, in order.
    did: BTreeMap<Lane, Vec<String>>,
    asks: Vec<(Lane, Ask)>,
    notes: Vec<Note>,
    writes: Vec<Write>,
}

impl Host {
    fn of(lines: Vec<Line>, answers: &[(&'static str, &[&str])]) -> Self {
        Self {
            owner: 7,
            lines,
            answers: (answers.iter())
                .map(|(of, all)| (*of, all.iter().map(|one| one.to_string()).collect()))
                .collect(),
            left: Duration::from_secs(90),
            ..Self::default()
        }
    }

    fn does(&mut self, wants: Vec<Want>, lane: Lane, within: Option<Deadline>) -> Option<Got> {
        let mut got = None;
        for want in wants {
            assert!(got.is_none(), "wanted after what the step is given");
            let (name, came) = match want {
                Want::Note { what } => {
                    self.notes.push(what);
                    continue;
                }
                Want::LetGoMind => {
                    assert!(std::mem::take(&mut self.holds), "let go of, and not held");
                    self.did.entry(lane).or_default().push("letGoMind".into());
                    continue;
                }
                Want::HoldMind => {
                    assert!(!self.holds, "held already");
                    self.holds = !self.elsewhere;
                    ("holdMind".into(), Got::Mind(self.holds))
                }
                Want::Write(write) => {
                    let name = serde_json::to_value(&write).unwrap()["what"].clone();
                    let name = format!("write {}", name.as_str().unwrap());
                    assert_eq!(self.holds, matches!(write, Write::OnNodes { .. }));
                    let wrote = !self.fails_now(&name, lane);
                    let done = wrote && self.cut_at != Some(name.as_str());
                    self.writes.extend(done.then_some(write));
                    (name, Got::Wrote(wrote))
                }
                Want::StartDeadline { deadline, after } => {
                    match deadline {
                        Deadline::Pass => assert_eq!(after, Duration::from_secs(90)),
                        Deadline::Place => assert_eq!(after, Duration::from_secs(15)),
                        Deadline::Look => {}
                    }
                    ("start".into(), Got::Started)
                }
                Want::LeftUntil { deadline, more } => {
                    let more = if deadline == Deadline::Pass {
                        more
                    } else {
                        Duration::ZERO
                    };
                    (
                        format!("left {}", more.as_secs()),
                        Got::Left(self.left + more),
                    )
                }
                Want::Read(what) => {
                    let name = serde_json::to_value(&what).unwrap()["what"].clone();
                    let name = name.as_str().unwrap().to_string();
                    let read = match self.fails_now(&name, lane) {
                        true => Read::Failed,
                        false => self.reads(what),
                    };
                    (name, Got::Read(read))
                }
                Want::Ask(ask) => {
                    let answers = self.answers.entry(ask.operation).or_default();
                    let came = match answers.pop_front() {
                        None => Err(Model::Unavailable),
                        Some(raw) => match raw.strip_prefix('!') {
                            Some(word) => Err(Model::named(&format!("model_{word}")).unwrap()),
                            None => Ok(raw),
                        },
                    };
                    self.left = self.left.saturating_sub(self.an_ask_takes);
                    let name = ask.operation.to_string();
                    self.asks.push((lane, *ask));
                    (name, Got::Answer(came))
                }
                Want::TimeLeft | Want::Wait { .. } => panic!("never of a pass"),
            };
            assert!(within.is_some() || !self.holds, "held past its time");
            let cut = within.is_some() && self.cut_at == Some(name.as_str());
            let came = match cut {
                true => {
                    self.holds = false;
                    Got::Cut
                }
                false => came,
            };
            self.did.entry(lane).or_default().push(name);
            got = Some(came);
        }
        got
    }

    /// Whether this one of `name` cannot be.
    fn fails_now(&self, name: &str, lane: Lane) -> bool {
        let before = self.did(lane).into_iter().filter(|one| *one == name);
        let since = before.count().checked_sub(self.fails_after);
        self.fails == Some(name)
            && since.is_some_and(|since| self.fails_times.is_none_or(|times| since < times))
    }

    fn reads(&self, what: What) -> Read {
        match what {
            What::LinesBefore { before, at_most } => {
                let before: Vec<Line> = (self.lines.iter())
                    .filter(|line| line.at < before)
                    .cloned()
                    .collect();
                Read::Lines(before[before.len().saturating_sub(at_most)..].to_vec())
            }
            What::LinesFrom { from, at_most } => Read::Lines(
                (self.lines.iter().filter(|line| line.at >= from))
                    .take(at_most)
                    .cloned()
                    .collect(),
            ),
            What::SiteOwner => Read::SiteOwner(Some(1)),
            What::KeptUnder { site_owner } => {
                assert_eq!(site_owner, (self.fails != Some("siteOwner")).then_some(1));
                Read::KeptUnder("personal:7".into())
            }
            What::OnNodes { audience, messages } => {
                assert!(audience == "personal:7" && !messages.is_empty());
                Read::OnNodes(match &self.placed {
                    None => messages.into_iter().map(|one| (one, None)).collect(),
                    Some(placed) => placed.clone(),
                })
            }
            What::Landing { audience, node } => {
                assert_eq!(audience, "personal:7");
                Read::Landing(match self.went_into.get(node.as_str()) {
                    None => Some(node),
                    Some(&"") => None,
                    Some(other) => Some(other.to_string()),
                })
            }
            What::Now => Read::Now(minute(60)),
            What::HerClock { times } => Read::Offsets(vec![8 * 3600; times.len()]),
            What::AskedNotToKeep => Read::Asked(self.asked_before.clone()),
            What::AwaitingSecondLook { .. } => Read::Waiting(BTreeSet::new()),
            What::AboutThem => Read::Memories(self.memories.clone()),
            What::BroughtToMind { .. } => Read::Brought(Vec::new()),
            What::Nodes { audience } => {
                assert_eq!(audience, "personal:7");
                Read::Nodes(self.nodes.clone())
            }
            What::SaidOfHerself { .. } => Read::Said(Vec::new()),
            _ => panic!("never read in a pass"),
        }
    }

    fn did(&self, lane: Lane) -> Vec<&str> {
        let did = self.did.get(&lane).into_iter().flatten();
        did.map(String::as_str).collect()
    }

    fn input(&self, nth: usize) -> Value {
        serde_json::from_str(&self.asks[nth].1.input).unwrap()
    }
}

fn begun(host: &Host) -> Pass {
    Pass {
        owner: host.owner,
        from: minute(0),
        last: host.lines.last().unwrap().at,
        read: Vec::new(),
        partway: None,
        placing: Placing {
            system: "Where each goes.".into(),
            schema: json!({ "type": "object", "required": ["spans"] }),
        },
    }
}

fn through_json(state: &State) -> State {
    serde_json::from_str(&serde_json::to_string(state).unwrap()).unwrap()
}

/// Gone over to the end; where two lanes are open, what is wanted on `first`
/// is done before the other.
fn goes(host: &mut Host, first: Lane) -> Outcome {
    let (mut state, next) = pass(begun(host));
    let mut open = vec![next];
    loop {
        let lane = |next: &Next| next.turn.expect("a lane still open").lane;
        let at = open.iter().position(|next| lane(next) == first);
        let now = open.remove(at.unwrap_or(0));
        let turn = now.turn.unwrap();
        let got = (host.does(now.wants, turn.lane, now.within)).expect("something wanted");
        state = through_json(&state);
        // Of another want, or of none: refused, and nothing changed.
        let later = Turn {
            nth: turn.nth + 1,
            ..turn
        };
        assert!(step(&mut state, Some(later), got.clone()).is_err());
        assert!(step(&mut state, None, got.clone()).is_err());
        assert!(step(&mut state, Some(turn), Got::Waited).is_err());
        // Cut off by the time of nothing.
        assert!(now.within.is_some() || step(&mut state, Some(turn), Got::Cut).is_err());
        let Ok(mut next) = step(&mut state, Some(turn), got.clone()) else {
            panic!("what was wanted is refused");
        };
        assert!(
            step(&mut state, Some(turn), got).is_err(),
            "given over again"
        );
        let beside = next.beside.take();
        if let Some(done) = next.done {
            assert!(open.is_empty(), "done with a lane still open");
            assert!(host.does(next.wants, Lane::Pass, None).is_none());
            let Done::Pass(outcome) = done else {
                panic!("done with something else");
            };
            return *outcome;
        }
        match next.turn {
            Some(_) => open.push(next),
            None => {
                assert!(!open.is_empty(), "nothing wanted, and not done");
                assert!(host.does(next.wants, turn.lane, None).is_none());
            }
        }
        open.extend(beside.map(|beside| *beside));
    }
}

fn given(outcome: Outcome) -> ToCommit {
    match outcome {
        Ok(Some(given)) => given,
        Ok(None) => panic!("nothing to go over"),
        Err(failure) => panic!("{failure}"),
    }
}

fn facts(given: &ToCommit) -> Vec<&str> {
    (given.updates.iter())
        .filter_map(|update| update.fact.as_deref())
        .collect()
}

/// Two of the first answer's facts doubted, and a line it left asked about
/// again.
fn two_doubted_and_one_left() -> Host {
    let first = answer(
        &[
            fact("下个月要去东京", "我下个月要去东京", &[0]),
            fact("周末要去学做东西", "我周末还要去学", &[1]),
        ],
        &[0, 1, 2],
        &[],
    );
    let again = answer(
        &[fact("猫今天满三岁", "我家的猫今天满三岁了", &[3])],
        &[],
        &[],
    );
    Host::of(
        theirs(&[
            "我下个月要去东京出差一周",
            "我周末还要去学做陶艺课",
            "前面那两句当我没说",
            "我家的猫今天满三岁了",
        ]),
        &[
            ("chat_settle", &[&first, &again]),
            (
                "take_back_check",
                &[r#"{"says":"takes_back"}"#, r#"{"says":"neither"}"#],
            ),
        ],
    )
}

/// Each lane wants the same in the same order, whichever is done first, and
/// it comes to the same.
#[test]
fn what_is_doubted_and_what_is_left_go_side_by_side() {
    let mut ends = Vec::new();
    for first in [Lane::Doubts, Lane::Again] {
        let mut host = two_doubted_and_one_left();
        let given = given(goes(&mut host, first));
        assert_eq!(
            host.did(Lane::Pass),
            [
                "start",
                "linesBefore",
                "linesFrom",
                "siteOwner",
                // Put on her nodes already, all of it.
                "keptUnder",
                "start",
                "onNodes",
                "now",
                "herClock",
                "askedNotToKeep",
                "awaitingSecondLook",
                "aboutThem",
                "broughtToMind",
                "broughtToMind",
                "broughtToMind",
                "broughtToMind",
                "herClock",
                "keptUnder",
                "nodes",
                "saidOfHerself",
                "left 0",
                "chat_settle",
                // How long asking again may take, and looking once more.
                "left 0",
                "left 15",
                // What the second answer doubts, and takes back.
                "left 15",
                "start",
                "left 15",
                "start",
                // Whether she had it already.
                "left 15",
                "aboutThem",
            ]
        );
        assert_eq!(
            host.did(Lane::Doubts),
            [
                "start",
                "left 0",
                "take_back_check",
                "left 0",
                "take_back_check"
            ]
        );
        assert_eq!(host.did(Lane::Again), ["chat_settle"]);
        // The first of them was over before the other was asked anything.
        let asked: Vec<Lane> = host.asks.iter().map(|(lane, _)| *lane).collect();
        let order = match first {
            Lane::Doubts => [Lane::Pass, Lane::Doubts, Lane::Doubts, Lane::Again],
            _ => [Lane::Pass, Lane::Again, Lane::Doubts, Lane::Doubts],
        };
        assert_eq!(asked, order);
        assert_eq!(host.notes, [Note::AskedAgain { lines: 1 }]);
        assert_eq!(facts(&given), ["周末要去学做东西", "猫今天满三岁"]);
        assert_eq!(given.from, [vec![1], vec![3]]);
        assert_eq!(given.let_go, ["m0", "m2"]);
        assert_eq!((given.asked_again, given.left), (1, 0));
        assert_eq!(given.dropped.doubts_taken_back, 1);
        assert_eq!(given.dropped.kept_lasting, 2);
        assert_eq!(given.read.len(), 4);
        assert_eq!(given.rests["我家的猫今天满三岁了"].messages, ["m3"]);
        assert!(given.rest.is_none() && given.partway.is_none());
        ends.push(given);
    }
    assert!(ends[0] == ends[1], "by which lane was done first");
}

/// How each is asked: how long, let go of when, and with what in view.
#[test]
fn each_is_asked_for_as_long_as_there_is() {
    let mut host = two_doubted_and_one_left();
    host.left = Duration::from_secs(20);
    given(goes(&mut host, Lane::Doubts));
    let of = |operation: &str| -> Vec<&Ask> {
        (host.asks.iter())
            .filter(|(_, ask)| ask.operation == operation)
            .map(|(_, ask)| ask)
            .collect()
    };
    let secs = Duration::from_secs;
    for ask in of("chat_settle") {
        assert_eq!((ask.within, ask.cut_after), (secs(20), None));
        assert_eq!(ask.output_at_most, Some(16_000));
        assert_eq!(ask.cached.unwrap().session, "memory-settle");
    }
    for ask in of("take_back_check") {
        assert_eq!((ask.within, ask.cut_after), (secs(20), Some(secs(20))));
    }
    let shown = |nth: usize| host.input(nth)["conversation"][3]["at"].clone();
    assert_eq!(shown(0), "2026-09-21 22:16", "by her clock");
    assert_eq!(host.input(0)["today"], "2026-09-21 (Monday)");
}

/// Two facts of one line, both doubted: where neither is said to be taken
/// back with the line whole, each is asked about once more by what it quotes;
/// where one is, that is what they took back, and no more is asked.
#[test]
fn a_fact_that_shares_its_line_is_asked_about_twice() {
    let first = answer(
        &[
            fact("下个月要去东京出差", "我下个月要去东京出差一周", &[0]),
            fact("要把猫寄养在朋友家", "还要把猫寄养在朋友家", &[0]),
        ],
        &[0, 1],
        &[],
    );
    let (neither, takes_back) = (r#"{"says":"neither"}"#, r#"{"says":"takes_back"}"#);
    let asks = |looks: &[&str]| {
        let lines = [
            "我下个月要去东京出差一周，还要把猫寄养在朋友家",
            "前面那句当我没说",
        ];
        let answers: &[(&'static str, &[&str])] =
            &[("chat_settle", &[&first]), ("take_back_check", looks)];
        let mut host = Host::of(theirs(&lines), answers);
        let given = given(goes(&mut host, Lane::Doubts));
        let shown: Vec<String> = (1..host.asks.len())
            .map(|nth| host.input(nth)["line"].as_str().unwrap().to_string())
            .collect();
        (given.updates.len(), shown)
    };
    let (kept, shown) = asks(&[neither; 4]);
    assert_eq!((kept, shown.len()), (2, 4));
    assert!(shown[0].contains("东京") && shown[0].contains("寄养"));
    assert!(shown[2].contains("东京") && !shown[2].contains("寄养"));
    assert!(shown[3].contains("寄养") && !shown[3].contains("东京"));
    let (kept, shown) = asks(&[neither, takes_back]);
    assert_eq!((kept, shown.len()), (1, 2));
}

/// Nothing is asked again, or looked at once more, without the time for it.
#[test]
fn nothing_more_is_asked_once_the_time_is_gone() {
    let mut host = two_doubted_and_one_left();
    host.an_ask_takes = Duration::from_secs(80);
    let given = given(goes(&mut host, Lane::Doubts));
    // Ten seconds of it, and fifteen for looking: looked at, till those are
    // gone too.
    assert!(host.did(Lane::Again).is_empty());
    assert_eq!(host.notes, [Note::LeftOut { lines: 1 }]);
    assert_eq!((given.asked_again, given.left), (0, 1));
    assert_eq!(
        host.did(Lane::Doubts),
        ["start", "left 0", "take_back_check", "left 0"]
    );
    assert_eq!(facts(&given), ["周末要去学做东西"]);
}

/// What they ask her not to keep in the first answer is in view of the
/// second, and what that gives is judged by it.
#[test]
fn what_is_asked_again_is_judged_by_what_they_just_asked() {
    let asked = json!({
        "fact": "不要记花钱的事", "evidence": "以后别记我花钱的事", "said": 0, "replaces": [],
    });
    let first = answer(&[], &[], &[asked]);
    let again = answer(
        &[
            fact("在画水彩", "在画水彩", &[1]),
            fact("买颜料花了三千多", "这个月光买颜料就花了三千多", &[1]),
        ],
        &[],
        &[],
    );
    let lines = || theirs(&["以后别记我花钱的事", "在画水彩，这个月光买颜料就花了三千多"]);
    let mut host = Host::of(
        lines(),
        &[
            ("chat_settle", &[&first, &again]),
            ("not_to_keep", &[r#"{"drop":[1]}"#]),
        ],
    );
    let got = given(goes(&mut host, Lane::Again));
    assert_eq!(facts(&got), ["在画水彩", "不要记花钱的事"]);
    assert_eq!(got.asked, BTreeSet::from([1]));
    assert_eq!(got.dropped.not_to_keep_dropped, 1);
    let counted = |note: &Note| matches!(note, Note::Counted(counts) if counts.asks == 1);
    assert_eq!(host.notes.iter().filter(|note| counted(note)).count(), 1);
    assert_eq!(host.notes[1], Note::Judged);
    assert!(host.asks[1].1.system.contains("不要记花钱的事"));
    assert!(!host.asks[0].1.system.contains("不要记花钱的事"));

    // Not told, none of the second answer is kept, and that is said.
    let mut host = Host::of(
        lines(),
        &[
            ("chat_settle", &[&first, &again]),
            ("not_to_keep", &["!rejected"]),
        ],
    );
    let got = given(goes(&mut host, Lane::Again));
    assert_eq!(facts(&got), ["不要记花钱的事"]);
    let why = Failure::Model(Model::Rejected);
    assert!(host.notes.contains(&Note::NotJudged { items: 2, why }));
    assert!(host.notes.contains(&Note::LeftOut { lines: 1 }));
}

/// A new fact like one she had and was not shown is asked about once, and
/// what the answer says of it is done.
#[test]
fn what_she_had_and_was_not_shown_is_looked_at() {
    let first = answer(&[fact("在学陶艺", "我在学陶艺", &[0])], &[], &[]);
    let had = |nth: i64, text: &str| Memory {
        text: text.into(),
        for_good: true,
        at: minute(-nth),
        concepts: Vec::new(),
    };
    let same = json!({ "pairs": [{ "i": 0, "verdict": "same", "together": null }] }).to_string();
    let mut host = Host::of(
        theirs(&["我在学陶艺"]),
        &[("chat_settle", &[&first]), ("chat_already", &[&same])],
    );
    // Thirty newer ones are shown, and that one is not.
    host.memories = (0..30).map(|nth| had(nth, &format!("第{nth}件"))).collect();
    host.memories.push(had(40, "最近在学陶艺"));
    let got = given(goes(&mut host, Lane::Doubts));
    assert_eq!(facts(&got), [""; 0]);
    assert_eq!(got.dropped.already_dropped, 1);
    assert_eq!(host.did(Lane::Pass).last(), Some(&"chat_already"));
}

/// What they took back is told by its place, and stays there when a fact
/// after it is dropped, for she had it: what is taken back comes first.
#[test]
fn what_took_something_back_is_told_when_a_fact_after_it_goes() {
    let mut first: Value = serde_json::from_str(&answer(
        &[
            fact("在学陶艺", "我在学陶艺", &[1]),
            fact("养了一只龟", "我养了一只龟", &[2]),
        ],
        &[],
        &[],
    ))
    .unwrap();
    first["tookBack"] = json!([{ "entry": "讨厌香菜", "said": 0 }]);
    let same = json!({ "pairs": [{ "i": 0, "verdict": "same", "together": null }] }).to_string();
    let mut host = Host::of(
        theirs(&["讨厌香菜那句当我没说", "我在学陶艺", "我养了一只龟"]),
        &[
            ("chat_settle", &[&first.to_string()]),
            ("chat_already", &[&same]),
        ],
    );
    let had = |nth: i64, text: &str| Memory {
        text: text.into(),
        for_good: true,
        at: minute(-nth),
        concepts: Vec::new(),
    };
    host.memories = vec![had(0, "讨厌香菜")];
    (host.memories).extend((1..30).map(|nth| had(nth, &format!("第{nth}件"))));
    host.memories.push(had(40, "最近在学陶艺"));
    let got = given(goes(&mut host, Lane::Doubts));
    assert_eq!(got.dropped.already_dropped, 1);
    assert_eq!(facts(&got), ["养了一只龟"]);
    assert_eq!(got.updates.len(), 2);
    assert_eq!(got.updates[0].supersedes, ["讨厌香菜"]);
    assert_eq!(got.taken_back_in, BTreeMap::from([(0, "m0".to_string())]));
}

/// What cannot be read ends it, where nothing can be told without it; what
/// is only shown beside it, or who owns the site, does not.
#[test]
fn what_cannot_be_read_ends_it_or_is_gone_without() {
    let first = answer(&[fact("在学陶艺", "我在学陶艺", &[0])], &[], &[]);
    let host = |fails: &'static str| Host {
        fails: Some(fails),
        ..Host::of(theirs(&["我在学陶艺"]), &[("chat_settle", &[&first])])
    };
    for fails in [
        "linesBefore",
        "linesFrom",
        "askedNotToKeep",
        "awaitingSecondLook",
        "aboutThem",
        "broughtToMind",
    ] {
        let mut host = host(fails);
        let ended = goes(&mut host, Lane::Doubts).err();
        assert_eq!(ended, Some(Failure::Storage), "{fails}");
        assert_eq!(host.did(Lane::Pass).last(), Some(&fails));
        assert!(host.asks.is_empty());
    }
    for fails in ["siteOwner", "onNodes", "nodes", "saidOfHerself"] {
        let given = given(goes(&mut host(fails), Lane::Doubts));
        assert_eq!(facts(&given), ["在学陶艺"], "{fails}");
    }
    let mut unanswered = Host::of(theirs(&["我在学陶艺"]), &[]);
    let ended = goes(&mut unanswered, Lane::Doubts).err();
    assert_eq!(ended, Some(Failure::Model(Model::Unavailable)));
}

/// Where what she has cannot be read again to look whether she had a new
/// fact already, it is kept, and nothing is asked.
#[test]
fn a_fact_that_cannot_be_looked_at_again_is_kept() {
    let first = answer(&[fact("在学陶艺", "我在学陶艺", &[0])], &[], &[]);
    let mut host = Host::of(theirs(&["我在学陶艺"]), &[("chat_settle", &[&first])]);
    (host.fails, host.fails_after) = (Some("aboutThem"), 1);
    let got = given(goes(&mut host, Lane::Doubts));
    assert_eq!(facts(&got), ["在学陶艺"]);
    assert_eq!(got.dropped.already_dropped, 0);
    let did = host.did(Lane::Pass);
    assert_eq!(did.iter().filter(|one| **one == "aboutThem").count(), 2);
    assert_eq!(did.last(), Some(&"aboutThem"));
}

/// What time it is, and by her clock, and what her nodes are kept under is
/// always at hand: that it could not be read is refused, nothing changed, and
/// what is given then is taken.
#[test]
fn no_clock_fails_to_be_read() {
    let mut host = Host::of(theirs(&["我在学陶艺"]), &[]);
    let (mut state, mut next) = pass(begun(&host));
    let mut refused = Vec::new();
    while let Some(turn) = next.turn {
        let got = (host.does(next.wants, turn.lane, next.within)).expect("something wanted");
        if let Got::Read(Read::KeptUnder(_) | Read::Now(_) | Read::Offsets(_)) = got {
            let before = serde_json::to_string(&state).unwrap();
            assert!(step(&mut state, Some(turn), Got::Read(Read::Failed)).is_err());
            assert!(serde_json::to_string(&state).unwrap() == before);
            refused.push(host.did(turn.lane).last().unwrap().to_string());
        }
        let Ok(on) = step(&mut state, Some(turn), got) else {
            panic!("what was wanted is refused");
        };
        next = on;
    }
    assert!(next.done.is_some());
    let at_hand = ["keptUnder", "now", "herClock", "herClock", "keptUnder"];
    assert_eq!(refused, at_hand);
}

/// With nothing of theirs left, there is no pass; with more lines than are
/// read at once and none of theirs among them, it goes on from there.
#[test]
fn nothing_of_theirs_is_no_pass() {
    let hers =
        |many: usize| -> Vec<Line> { (0..many).map(|nth| line(nth, false, "嗯嗯")).collect() };
    let mut host = Host::of(hers(3), &[]);
    assert!(matches!(goes(&mut host, Lane::Doubts), Ok(None)));
    assert_eq!(host.did(Lane::Pass), ["start", "linesBefore", "linesFrom"]);
    let mut host = Host::of(hers(90), &[]);
    let given = given(goes(&mut host, Lane::Doubts));
    assert!(given.updates.is_empty() && given.read.len() == 80);
    let next = minute(79).0 + chrono::Duration::microseconds(1);
    assert_eq!(given.rest, Some(next));
}

/// A long message is gone over as far as a pass goes, and the next goes on
/// within it.
#[test]
fn a_pass_ends_within_a_long_message() {
    let long = "今天去看了海。".repeat(2_000);
    let nothing = answer(&[], &[], &[]);
    let mut host = Host::of(theirs(&[&long]), &[("chat_settle", &[&nothing])]);
    let got = given(goes(&mut host, Lane::Doubts));
    let partway = got.partway.expect("ended within it");
    assert_eq!(
        (partway.message.as_str(), got.rest),
        ("m0", Some(minute(0).0))
    );
    assert!(partway.parts > 1);
    assert!(got.read.is_empty(), "not all of it is gone over");
}

/// A state that holds what was never wanted there is none of ours.
#[test]
fn a_state_holding_more_than_was_wanted_is_refused() {
    let host = two_doubted_and_one_left();
    let (state, _) = pass(begun(&host));
    let turn = Turn {
        lane: Lane::Pass,
        nth: 0,
    };
    let begun = serde_json::to_value(&state).unwrap();
    let refuses = |change: &dyn Fn(&mut Value), nth: usize| {
        let mut state = begun.clone();
        change(&mut state["pass"]["got"]);
        let mut state: State = serde_json::from_value(state).unwrap();
        step(&mut state, Some(Turn { nth, ..turn }), Got::Started).is_err()
    };
    assert!(!refuses(&|_| {}, 0));
    assert!(refuses(&|got| got["pass"] = json!(["waited"]), 1));
    assert!(refuses(&|got| got["pass"] = json!(["started"]), 0));
    assert!(refuses(&|got| got["doubts"] = json!(["started"]), 0));
    assert!(refuses(&|got| got["again"] = json!([{ "left": 5 }]), 0));
    // On a lane not begun.
    let mut state: State = serde_json::from_value(begun.clone()).unwrap();
    let lane = Lane::Doubts;
    assert!(step(&mut state, Some(Turn { lane, nth: 0 }), Got::Started).is_err());
}

/// Her nodes are shown beside it, those it is on already first, and a fact
/// goes under the one it names.
#[test]
fn her_nodes_are_shown_beside_it() {
    let mut on_first = fact("在学陶艺", "我在学陶艺", &[0]);
    on_first["topic"] = json!({ "on": "t1", "name": "" });
    let first = answer(&[on_first], &[], &[]);
    let mut lines = theirs(&["我在学陶艺"]);
    lines.push(line(1, false, "好呀"));
    let mut host = Host::of(lines, &[("chat_settle", &[&first])]);
    let node = |id: &str, kind: Kind, name: &str| Node {
        id: id.into(),
        key: None,
        kind,
        name: name.into(),
        aliases: Vec::new(),
        holds: Vec::new(),
    };
    host.nodes = vec![
        node("n0", Kind::Person, "若溪"),
        node("n1", Kind::Other, "手工"),
        node("n2", Kind::Topic, "陶艺"),
    ];
    let on = |message: &str, node: &str| (message.to_string(), Some(node.to_string()));
    host.placed = Some(BTreeMap::from([on("m0", "n0"), on("m1", "n1")]));
    let got = given(goes(&mut host, Lane::Doubts));
    let under = Some(GoesUnder::New {
        name: "手工".into(),
        aliases: Vec::new(),
    });
    assert_eq!(got.updates[0].topic, under);
    let topics = host.input(0)["topics"].clone();
    let names: Vec<&Value> = (topics.as_array().unwrap().iter())
        .map(|topic| &topic["name"])
        .collect();
    assert_eq!(names, ["手工", "陶艺"], "used first, none twice, no person");
}
