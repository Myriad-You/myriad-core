//! What a stretch kept put on her nodes, and how their life stands by it, a
//! step at a time: a host that keeps what is written and reads it back, its
//! state through JSON and back at every step.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::Duration;

use chrono::DateTime;
use myriad_merope::topics::GoesUnder;
use myriad_nodes::stands::{DueNodeIn, StandingRowIn};
use myriad_nodes::{Sync, entries::topic_key, node_id, stands};
use serde_json::{Value, json};

use super::Model;
use super::pass::nodes::{
    Begun, Came, Committed, Fact, Head, How, Kept, Of, Outcome, Place, Placement, Reminded, Told,
    Why,
};
use super::pass::{Kind, Moment, Node, Read, Row, What, Write};
use super::step::{
    Ask, Done, Got, Kept as Cache, Lane, Note, State, Turn, Voice, Want, nodes, step,
};

const HERS: &str = "personal:7";
const THEM: &str = "person:7";
const BUILD: &str = "standing_build";
const STEP: &str = "standing_step";
const BATCH: &str = "standing_step_batch";
const PUT: &str = "write putOnNodes";

/// What a host has, and what it was wanted for.
#[derive(Default)]
struct Host {
    kept: Vec<Kept>,
    /// Where each memory is put, and where the one it took the place of was.
    places: BTreeMap<String, Place>,
    before: BTreeMap<String, Place>,
    /// Her nodes, by id: the oldest first of all in `heads`.
    heads: Vec<Head>,
    folded: BTreeMap<String, Value>,
    /// The node one of them went into.
    into: BTreeMap<String, String>,
    reminded: BTreeMap<String, Vec<Reminded>>,
    /// Memories she no longer has.
    lost: BTreeSet<String>,
    elsewhere: bool,
    holds: bool,
    /// By what an answer is called, in order; `!…` failed so.
    answers: BTreeMap<&'static str, VecDeque<String>>,
    /// The `nth` of this cannot be read or written.
    fails: Option<(&'static str, usize)>,
    /// One of hers stands by the time a node's first building is written.
    built_meanwhile: bool,
    did: Vec<String>,
    asks: Vec<Ask>,
    told: Vec<Told>,
    writes: Vec<Write>,
    waited: Vec<Duration>,
}

fn at(nth: i64) -> Moment {
    let at = DateTime::from_timestamp_micros(1_790_000_000_000_000 + nth * 86_400_000_000);
    Moment(at.unwrap().fixed_offset())
}

/// The id of her node of that topic.
fn topic_id(name: &str) -> String {
    node_id(HERS, &topic_key(HERS, name).unwrap()).unwrap()
}

fn on(how: How, node: Option<String>) -> Place {
    Place { how, node }
}

impl Host {
    /// A node of hers, by its key, with these memories on it.
    fn node(&mut self, key: &str, name: &str, memories: &[(&str, &str)]) -> String {
        let id = node_id(HERS, key).unwrap();
        let person = !key.starts_with("minted:");
        self.heads.push(Head {
            id: id.clone(),
            key: Some(key.into()),
            kind: Some(if person { "person" } else { "topic" }.into()),
            name: Some(name.into()),
            aliases: Vec::new(),
            status: "active".into(),
        });
        let entry = |(memory, text): &(&str, &str)| json!({ "row": format!("r-{memory}"), "text": text, "refs": [format!("memory:{memory}")] });
        let entries: Vec<Value> = memories.iter().map(entry).collect();
        (self.folded).insert(id.clone(), json!({ "entries": entries, "standing": {} }));
        for (memory, _) in memories {
            let place = on(How::Node, Some(id.clone()));
            self.places.insert(memory.to_string(), place);
        }
        id
    }

    fn topic(&mut self, name: &str, memories: &[(&str, &str)]) -> String {
        self.node(&topic_key(HERS, name).unwrap(), name, memories)
    }

    /// Something of theirs that stands on `node` already.
    fn stands(&mut self, node: &str, memory: &str, text: &str) -> String {
        let item = stands::item_id("them", node, memory, 0);
        let folded = self.folded.get_mut(node).unwrap();
        folded["standing"][&item] =
            json!({ "base": [format!("u-{memory}")], "value": { "text": text } });
        item
    }

    fn keeps(&mut self, id: &str, text: &str) {
        self.kept.push(Kept {
            id: id.into(),
            text: text.into(),
            for_good: true,
            hers: false,
        });
    }

    fn answers(mut self, answers: &[(&'static str, &[String])]) -> Self {
        for (of, all) in answers {
            (self.answers).insert(*of, all.iter().cloned().collect());
        }
        self
    }

    fn does(&mut self, wants: Vec<Want>) -> Option<Got> {
        let mut got = None;
        for want in wants {
            assert!(got.is_none(), "wanted after what the step is given");
            got = match want {
                Want::Note {
                    what: Note::Nodes(told),
                } => {
                    self.told.push(told);
                    None
                }
                Want::LetGoMind => {
                    assert!(std::mem::take(&mut self.holds), "let go of, and not held");
                    self.did.push("letGoMind".into());
                    None
                }
                Want::HoldMind => {
                    assert!(!self.holds, "held already");
                    self.holds = !self.elsewhere;
                    self.did.push("holdMind".into());
                    Some(Got::Mind(self.holds))
                }
                Want::Wait { long } => {
                    self.did.push("wait".into());
                    self.waited.push(long);
                    Some(Got::Waited)
                }
                Want::Read(what) => {
                    let name = named(&what);
                    let fails = self.fails_now(&name);
                    self.did.push(name);
                    Some(Got::Read(if fails {
                        Read::Failed
                    } else {
                        self.reads(what)
                    }))
                }
                Want::Write(write) => {
                    assert!(self.holds, "written with her mind not held");
                    let name = format!("write {}", named(&write));
                    let fails = self.fails_now(&name);
                    self.did.push(name);
                    self.writes.push(write.clone());
                    Some(if fails {
                        Got::Wrote(false)
                    } else {
                        self.writes(write)
                    })
                }
                Want::Ask(ask) => {
                    let of = ask.schema_name;
                    self.did.push(of.into());
                    self.asks.push(*ask);
                    let answer = self.answers.get_mut(of).and_then(VecDeque::pop_front);
                    let answer = answer.unwrap_or_else(|| panic!("no answer for {of}"));
                    Some(Got::Answer(match answer.strip_prefix('!') {
                        Some("timeout") => Err(Model::Timeout),
                        Some(other) => panic!("{other}"),
                        None => Ok(answer),
                    }))
                }
                _ => panic!("never of putting it on her nodes"),
            };
        }
        got
    }

    fn fails_now(&self, name: &str) -> bool {
        let times = self.did.iter().filter(|did| *did == name).count();
        self.fails == Some((name, times))
    }

    fn reads(&self, what: What) -> Read {
        let here = |audience: &str| assert_eq!(audience, HERS);
        match what {
            What::KeptAboutThem => Read::Kept(self.kept.clone()),
            What::PlaceOf { memory } => Read::Place(self.places.get(&memory).cloned()),
            What::PlaceBefore { memory } => Read::Place(self.before.get(&memory).cloned()),
            What::Nodes { audience } => {
                here(&audience);
                Read::Nodes(self.shown())
            }
            What::Landing { audience, node } => {
                here(&audience);
                let node = self.into.get(&node).unwrap_or(&node);
                let there = |head: &&Head| head.id == *node && head.status == "active";
                Read::Landing(self.heads.iter().find(there).map(|head| head.id.clone()))
            }
            What::FoldedNode { audience, node } => {
                here(&audience);
                Read::FoldedNode(self.folded.get(&node).cloned())
            }
            What::FoldedNodes { audience, nodes } => {
                here(&audience);
                let there = |id: String| Some((id.clone(), self.folded.get(&id)?.clone()));
                Read::FoldedNodes(nodes.into_iter().filter_map(there).collect())
            }
            What::Heads { audience } => {
                here(&audience);
                Read::Heads(self.heads.clone())
            }
            What::StandingOn { audience, nodes } => {
                here(&audience);
                Read::StandingOn(nodes.into_iter().map(|id| self.standing(id)).collect())
            }
            What::StillHeld { memories } => Read::Held(
                (memories.into_iter())
                    .filter(|id| !self.lost.contains(id))
                    .collect(),
            ),
            What::LearnedOn { memories } => {
                Read::Learned(memories.into_iter().map(|id| (id, at(0))).collect())
            }
            What::HerClock { times } => Read::Offsets(vec![8 * 3600; times.len()]),
            What::RemindedOf { said, at_most } => {
                assert_eq!(at_most, 2 * stands::KNOWN);
                Read::Reminded(self.reminded.get(&said).cloned().unwrap_or_default())
            }
            What::TheirName => Read::TheirName("若溪".into()),
            What::NewTopicKey => Read::TopicKey("minted:another".into()),
            What::SyncNow => Read::Sync(Sync::Shared),
            _ => panic!("never read for this"),
        }
    }

    /// Her nodes as they are shown: those still there.
    fn shown(&self) -> Vec<Node> {
        (self.heads.iter())
            .filter(|head| head.status == "active")
            .map(|head| Node {
                id: head.id.clone(),
                key: head.key.clone(),
                kind: match head.kind.as_deref() {
                    Some("topic") => Kind::Topic,
                    _ => Kind::Person,
                },
                name: head.name.clone().unwrap(),
                aliases: head.aliases.clone(),
                holds: Vec::new(),
            })
            .collect()
    }

    fn standing(&self, node: String) -> DueNodeIn {
        let items = self.folded[&node]["standing"].as_object();
        let standing = (items.into_iter().flatten())
            .map(|(item, _)| StandingRowIn {
                author: "her".into(),
                item: Some(item.clone()),
            })
            .collect();
        DueNodeIn { node, standing }
    }

    fn writes(&mut self, write: Write) -> Got {
        let Write::PutOnNodes {
            audience,
            rows,
            placements,
            unless_built,
        } = write
        else {
            return Got::Wrote(true);
        };
        assert_eq!(audience, HERS);
        if unless_built && self.built_meanwhile {
            return Got::WroteRows(0);
        }
        let wrote = rows.len();
        for row in rows {
            self.row(row);
        }
        for placement in placements {
            let had = self.places.insert(placement.memory, placement.at);
            assert!(had.is_none(), "put twice");
        }
        Got::WroteRows(wrote)
    }

    fn row(&mut self, row: Row) {
        let body = &row.body;
        match row.kind.as_str() {
            "node.created" => {
                let made = self.node(
                    body["key"].as_str().unwrap(),
                    body["name"].as_str().unwrap(),
                    &[],
                );
                assert_eq!(made, row.node);
            }
            "node.entry" => {
                let entry = json!({ "row": row.id, "text": body["text"], "refs": body["refs"] });
                let folded = self.folded.get_mut(&row.node).unwrap();
                folded["entries"].as_array_mut().unwrap().push(entry);
            }
            "node.standing" => {
                let item = body["item"].as_str().unwrap();
                let folded = self.folded.get_mut(&row.node).unwrap();
                folded["standing"][item] = json!({ "base": [row.id], "value": body });
            }
            "node.revised" => {}
            other => panic!("{other}"),
        }
    }

    fn put(&self) -> Vec<(&[Row], &[Placement])> {
        (self.writes.iter())
            .filter_map(|write| match write {
                Write::PutOnNodes {
                    rows, placements, ..
                } => Some((&rows[..], &placements[..])),
                _ => None,
            })
            .collect()
    }

    /// What was wanted from the `nth` of `from` on.
    fn did_from(&self, from: &str) -> Vec<&str> {
        let at = self.did.iter().position(|did| did == from).unwrap();
        self.did[at..].iter().map(String::as_str).collect()
    }

    fn input(&self, nth: usize) -> Value {
        serde_json::from_str(&self.asks[nth].input).unwrap()
    }

    fn asked(&self) -> Vec<&str> {
        self.asks.iter().map(|ask| ask.schema_name).collect()
    }
}

/// What it is told apart by among those of its kind.
fn named(of: &impl serde::Serialize) -> String {
    let of = serde_json::to_value(of).unwrap();
    of["what"].as_str().unwrap().to_string()
}

fn committed(facts: &[(&str, Option<GoesUnder>)]) -> Of {
    let facts = (facts.iter())
        .map(|(fact, topic)| Committed {
            fact: fact.to_string(),
            topic: topic.clone(),
            standing: Default::default(),
        })
        .collect();
    Of::Committed {
        their_key: THEM.into(),
        facts,
    }
}

fn put(facts: &[(&str, &str)]) -> Of {
    let facts = (facts.iter())
        .map(|(memory, text)| Fact {
            memory: memory.to_string(),
            text: text.to_string(),
            standing: Default::default(),
            replaced: false,
        })
        .collect();
    Of::Put(facts)
}

fn new(name: &str) -> Option<GoesUnder> {
    Some(GoesUnder::New {
        name: name.into(),
        aliases: Vec::new(),
    })
}

fn begun(of: Of) -> Begun {
    Begun {
        owner: 7,
        audience: HERS.into(),
        of,
    }
}

/// An answer that something of theirs starts, on `topic`.
fn starts(topic: &str, text: &str) -> String {
    let add = json!([{ "topic": topic, "text": text }]);
    json!({ "whose": "them", "set": [], "end": [], "add": add }).to_string()
}

fn nothing() -> String {
    json!({ "whose": "them", "set": [], "end": [], "add": [] }).to_string()
}

fn builds(text: &str) -> String {
    let item = json!({ "whose": "them", "text": text, "because": [1] });
    json!({ "items": [item] }).to_string()
}

/// To the end. Whatever is given that is not of what is wanted is refused,
/// and nothing changes by it.
fn goes(host: &mut Host, of: Of) -> Outcome {
    let holds_already = matches!(of, Of::Put(_));
    host.holds = holds_already;
    let Ok((mut state, mut next)) = nodes(begun(of)) else {
        panic!("not begun");
    };
    loop {
        assert!(next.beside.is_none() && next.within.is_none());
        let got = host.does(next.wants);
        if let Some(done) = next.done {
            assert!(got.is_none(), "wanted, and done");
            assert_eq!(host.holds, holds_already, "held as it was before");
            let Done::Nodes(outcome) = done else {
                panic!("done with something else");
            };
            return *outcome;
        }
        let (turn, got) = (next.turn.unwrap(), got.expect("something wanted"));
        assert_eq!(turn.lane, Lane::Nodes);
        state = through_json(&state);
        let nth = turn.nth + 1;
        let lane = Lane::Pass;
        for other in [
            None,
            Some(Turn { nth, ..turn }),
            Some(Turn { lane, ..turn }),
        ] {
            assert!(step(&mut state, other, got.clone()).is_err());
        }
        for other in [Got::Started, Got::Cut, Got::Left(Duration::ZERO)] {
            assert!(step(&mut state, Some(turn), other).is_err());
        }
        next = match step(&mut state, Some(turn), got) {
            Ok(next) => next,
            Err(_) => panic!("what was wanted is refused"),
        };
    }
}

fn through_json(state: &State) -> State {
    serde_json::from_str(&serde_json::to_string(state).unwrap()).unwrap()
}

/// Given at the `nth` read or write of that name, `other` is refused; what
/// was wanted is then taken all the same.
fn refuses(host: &mut Host, of: Of, name: &str, other: impl Fn() -> Got) {
    host.holds = matches!(of, Of::Put(_));
    let Ok((mut state, mut next)) = nodes(begun(of)) else {
        panic!("not begun");
    };
    loop {
        let got = host.does(next.wants).expect("over, and never wanted");
        let here = host.did.last().unwrap() == name;
        if here {
            assert!(step(&mut state, next.turn, other()).is_err(), "{name}");
        }
        next = match step(&mut state, next.turn, got) {
            Ok(next) => next,
            Err(_) => panic!("what was wanted is refused"),
        };
        if here {
            return;
        }
    }
}

fn came(placed: usize, written: usize) -> Outcome {
    let written = Ok(written);
    Ok(Came { placed, written })
}

/// One fact, on a topic started for it: found by its words, put there, and
/// then what it does to how things stand, asked of the judging model.
#[test]
fn a_fact_starts_a_topic_and_how_things_stand_there() {
    let mut host = Host::default().answers(&[(STEP, &[starts("陶艺", "每周六学陶艺")])]);
    host.keeps("other", "养了一只猫");
    host.keeps("m1", "每周六去学陶艺");
    let of = committed(&[("每周六去学陶艺", new("陶艺"))]);
    assert_eq!(goes(&mut host, of), came(1, 1));
    let node = topic_id("陶艺");
    assert_eq!(
        host.did,
        [
            "holdMind",
            "keptAboutThem",
            "placeBefore",
            "nodes",
            "placeOf",
            "foldedNode",
            // What goes nowhere, though there is none.
            PUT,
            PUT,
            "write takenBack",
            "placeOf",
            "standingOn",
            // To be built, and nothing there but the fact itself.
            "heads",
            "foldedNode",
            "stillHeld",
            "learnedOn",
            "herClock",
            "heads",
            "placeOf",
            "remindedOf",
            "foldedNodes",
            "learnedOn",
            "herClock",
            STEP,
            "syncNow",
            PUT,
            "write standingSeen",
            "letGoMind",
        ]
    );
    let [(none, nowhere), (rows, places), (standing, no_places)] = host.put()[..] else {
        panic!("written {} times", host.put().len());
    };
    assert!(none.is_empty() && nowhere.is_empty() && no_places.is_empty());
    let kinds: Vec<&str> = rows.iter().map(|row| row.kind.as_str()).collect();
    assert_eq!(kinds, ["node.created", "node.entry"]);
    assert!(rows.iter().chain(standing).all(|row| row.node == node));
    assert_eq!(rows[1].body["saidBy"], json!(["partner"]));
    let at = on(How::Node, Some(node.clone()));
    let memory = "m1".to_string();
    assert_eq!(places, [Placement { memory, at }]);
    assert_eq!(standing[0].body["text"], "每周六学陶艺");
    let ask = &host.asks[0];
    assert_eq!(
        (ask.operation, ask.voice, ask.owner, ask.source),
        ("memory_standing_step", Voice::Judge, 7, "merope")
    );
    assert_eq!(ask.output_at_most, Some(2048));
    let within = Duration::from_secs(45);
    assert_eq!((ask.within, ask.cut_after), (within, None));
    let cached = ask.cached.unwrap();
    assert_eq!(
        (cached.until, cached.session, cached.kept),
        (None, "memory-standing", Cache::Minutes)
    );
    assert_eq!(host.input(0)["topics"], json!(["陶艺"]));
    assert!(host.told.is_empty());
}

/// On a node none of hers ever stood on, how things stood before this
/// stretch is written first, and the step is shown it: what it says to change
/// is changed.
#[test]
fn what_she_knew_before_stands_first_and_the_step_reads_it() {
    let changes = json!({
        "whose": "them", "set": [{ "item": 1, "text": "改到周日学陶艺" }], "end": [], "add": [],
    });
    let answers = [
        (BUILD, &[builds("每周六学陶艺")][..]),
        (STEP, &[changes.to_string()][..]),
    ];
    let mut host = Host::default().answers(&answers);
    // One she no longer has is not gone by.
    let had = [("gone", "想学剑道"), ("m0", "每周六去学陶艺")];
    let node = host.topic("陶艺", &had);
    host.lost.insert("gone".into());
    host.keeps("m1", "陶艺课改到周日了");
    let of = committed(&[("陶艺课改到周日了", new("陶艺"))]);
    assert_eq!(goes(&mut host, of), came(1, 2));
    assert_eq!(host.asked(), [BUILD, STEP]);
    assert_eq!(
        (host.asks[0].operation, host.asks[0].output_at_most),
        ("memory_standing_build", Some(3072))
    );
    // Not the fact itself: the step reads that as new.
    let before = host.input(0)["memories"].clone();
    assert_eq!(before.as_array().unwrap().len(), 1);
    assert_eq!(before[0]["text"], "每周六去学陶艺");
    assert_eq!(host.input(1)["list"][0]["text"], "每周六学陶艺");
    let standing = host.folded[&node]["standing"].as_object().unwrap();
    let texts: Vec<&Value> = (standing.values())
        .map(|held| &held["value"]["text"])
        .collect();
    assert_eq!(texts, ["改到周日学陶艺"]);
    // Her nodes are read again after it is built.
    let after = [
        BUILD,
        "syncNow",
        PUT,
        "write standingStarted",
        "heads",
        "placeOf",
        "remindedOf",
        "foldedNodes",
    ];
    assert_eq!(host.did_from(BUILD)[..after.len()], after);
}

/// One that takes the place of something she knew goes where that was,
/// whatever was decided of it; and it is told to be such.
#[test]
fn what_takes_the_place_of_another_goes_where_that_was() {
    let mut host = Host::default().answers(&[(STEP, &[nothing()])]);
    let clay = host.topic("陶艺", &[]);
    host.stands(&clay, "m0", "每周六学陶艺");
    host.keeps("m1", "陶艺课停了");
    let there = on(How::Node, Some(clay.clone()));
    host.before.insert("m1".into(), there.clone());
    let of = committed(&[("陶艺课停了", new("停课"))]);
    // Nothing the answer changes: it stands in its own words.
    assert_eq!(goes(&mut host, of), came(1, 1));
    assert_eq!(host.places["m1"], there);
    assert_eq!(host.heads.len(), 1, "none is started");
    // Where that was put on none, on none; on their own node, there.
    for (how, goes_on) in [
        (How::Nowhere, None),
        (How::About, Some(node_id(HERS, THEM).unwrap())),
    ] {
        let mut host = Host::default().answers(&[(STEP, &[nothing()])]);
        host.keeps("m1", "陶艺课停了");
        host.before.insert("m1".into(), on(how, goes_on.clone()));
        goes(&mut host, committed(&[("陶艺课停了", new("停课"))])).unwrap();
        assert_eq!(host.places["m1"], on(how, goes_on));
    }
}

/// What was not told a place, or is no memory of hers, is left for later;
/// two facts of one memory are one; what is placed already stays.
#[test]
fn what_is_told_no_place_is_left_for_later() {
    let mut host = Host::default().answers(&[(STEP, &[nothing()])]);
    let cat = host.topic("猫", &[("m2", "猫三岁了")]);
    host.stands(&cat, "m2", "养着一只猫");
    host.keeps("m1", "住在三楼");
    host.keeps("m2", "猫三岁了");
    host.kept.insert(
        0,
        Kept {
            id: "short".into(),
            text: "猫三岁了".into(),
            for_good: false,
            hers: false,
        },
    );
    let of = committed(&[
        ("住在三楼", None),
        ("没有这一条", new("猫")),
        ("猫三岁了", new("别处")),
        ("猫三岁了", Some(GoesUnder::Nowhere)),
    ]);
    assert_eq!(goes(&mut host, of), came(0, 0));
    assert!(!host.places.contains_key("m1"));
    assert_eq!(host.places["m2"], on(How::Node, Some(cat)));
    assert_eq!(host.heads.len(), 1);
}

/// Put nowhere is a place too. Where that cannot be written it goes no
/// further: no node is written, and nothing is said of how things stand.
#[test]
fn what_goes_nowhere_is_written_first_and_all_ends_where_it_is_not() {
    let facts = [
        ("下雨了", Some(GoesUnder::Nowhere)),
        ("学陶艺", new("陶艺")),
    ];
    let host = || {
        let mut host = Host::default().answers(&[(
            BATCH,
            &[json!({
                "whose": [], "set": [], "end": [], "add": [],
            })
            .to_string()],
        )]);
        host.keeps("m1", "下雨了");
        host.keeps("m2", "学陶艺");
        host
    };
    let mut written = host();
    assert_eq!(goes(&mut written, committed(&facts)), came(2, 0));
    assert_eq!(written.places["m1"], on(How::Nowhere, None));
    let mut not = host();
    not.fails = Some((PUT, 0));
    assert_eq!(goes(&mut not, committed(&facts)), Err(Why::Failed));
    assert_eq!(not.writes.len(), 1);
    assert!(not.did.ends_with(&[PUT.into(), "letGoMind".into()]));
    assert!(not.places.is_empty() && not.asks.is_empty());
}

/// Kept nothing, what rests on what they took back goes all the same.
#[test]
fn with_nothing_kept_what_was_taken_back_still_goes() {
    let mut host = Host::default();
    assert_eq!(goes(&mut host, committed(&[])), came(0, 0));
    let did = [
        "holdMind",
        "keptAboutThem",
        "nodes",
        PUT,
        "write takenBack",
        "letGoMind",
    ];
    assert_eq!(host.did, did);
    let mut host = Host::default();
    assert_eq!(goes(&mut host, put(&[])), came(0, 0));
    assert_eq!(host.did, ["write takenBack"]);
}

/// A node that cannot take what goes on it is left, and the others go on;
/// both in the order of their ids.
#[test]
fn a_node_that_cannot_be_written_leaves_the_others() {
    let nothing = json!({ "whose": [], "set": [], "end": [], "add": [] }).to_string();
    let facts = [("学陶艺", new("陶艺")), ("猫三岁了", new("猫"))];
    for fails in [None, Some((PUT, 1))] {
        let mut host = Host::default().answers(&[(BATCH, std::slice::from_ref(&nothing))]);
        host.keeps("m1", "学陶艺");
        host.keeps("m2", "猫三岁了");
        host.fails = fails;
        let left = usize::from(fails.is_some());
        assert_eq!(goes(&mut host, committed(&facts)), came(2 - left, 0));
        let mut ids = vec![topic_id("陶艺"), topic_id("猫")];
        ids.sort();
        let put: Vec<&str> = (host.put()[1..].iter())
            .map(|(rows, _)| rows[0].node.as_str())
            .collect();
        assert_eq!(put, ids);
        let told = Told::NotPut {
            node: ids[0].clone(),
        };
        assert_eq!(host.told, vec![told; left]);
    }
}

/// A topic kept under that name before, and forgotten: one of its own.
#[test]
fn a_forgotten_topic_is_started_under_a_key_of_its_own() {
    let mut host = Host::default().answers(&[(STEP, &[nothing()])]);
    let gone = host.topic("陶艺", &[]);
    host.heads[0].status = "forgotten".into();
    host.keeps("m1", "学陶艺");
    goes(&mut host, committed(&[("学陶艺", new("陶艺"))])).unwrap();
    let another = node_id(HERS, "minted:another").unwrap();
    assert_ne!(another, gone);
    assert_eq!(host.places["m1"], on(How::Node, Some(another)));
    let from = host.did_from("foldedNode");
    assert_eq!(from[..3], ["foldedNode", "landing", "newTopicKey"]);
}

/// A topic kept under that name before, and gone into another: there, under
/// no key of its own; and so is what took the place of something on it.
#[test]
fn a_topic_gone_into_another_is_followed_there() {
    for replaces in [false, true] {
        let mut host = Host::default().answers(&[(STEP, &[nothing()])]);
        let clay = host.topic("陶艺", &[]);
        let crafts = host.topic("手作", &[]);
        host.heads[0].status = "absorbed".into();
        host.into.insert(clay.clone(), crafts.clone());
        host.keeps("m1", "学陶艺");
        if replaces {
            let before = on(How::Node, Some(clay.clone()));
            host.before.insert("m1".into(), before);
        }
        goes(&mut host, committed(&[("学陶艺", new("陶艺"))])).unwrap();
        assert_eq!(host.places["m1"], on(How::Node, Some(crafts.clone())));
        assert_eq!(host.heads.len(), 2, "none is started");
        assert!(!host.did.contains(&"newTopicKey".to_string()));
        let rows: Vec<&Row> = host.put().iter().flat_map(|(rows, _)| *rows).collect();
        assert!(!rows.is_empty() && rows.iter().all(|row| row.node == crafts));
    }
}

/// Their own node is started once, by the name they go by.
#[test]
fn what_is_only_about_them_is_on_their_own_node() {
    for there in [false, true] {
        let mut host = Host::default().answers(&[(STEP, &[nothing()])]);
        if there {
            host.node(THEM, "若溪", &[]);
        }
        host.keeps("m1", "生日是三月一日");
        let of = committed(&[("生日是三月一日", Some(GoesUnder::AboutThem))]);
        goes(&mut host, of).unwrap();
        let theirs = node_id(HERS, THEM).unwrap();
        assert_eq!(host.places["m1"], on(How::About, Some(theirs)));
        assert_eq!(host.did.contains(&"theirName".to_string()), !there);
        let name = host.heads[0].name.as_deref();
        assert_eq!((host.heads.len(), name), (1, Some("若溪")));
    }
}

/// What is asked and not answered is asked again after as long as a stretch
/// is tried again after, twice at most; and each is told.
#[test]
fn an_ask_that_fails_is_asked_again_after_a_wait() {
    let operation = "memory_standing_step";
    let again = |asked| Told::AskedAgain { operation, asked };
    let secs = Duration::from_secs;
    let fails = || "!timeout".to_string();
    for (answers, waited, told, written) in [
        (
            vec![fails(), starts("陶艺", "在学陶艺")],
            vec![secs(5)],
            vec![again(1)],
            1,
        ),
        (
            vec![fails(), fails(), fails()],
            vec![secs(5), secs(30)],
            vec![
                again(1),
                again(2),
                Told::Unanswered {
                    operation,
                    asked: 3,
                },
                Told::NoAnswer { building: false },
            ],
            0,
        ),
    ] {
        let mut host = Host::default().answers(&[(STEP, &answers)]);
        let clay = host.topic("陶艺", &[("m1", "学陶艺")]);
        host.stands(&clay, "m0", "喜欢手工");
        assert_eq!(goes(&mut host, put(&[("m1", "学陶艺")])), came(0, written));
        assert_eq!((host.waited, host.told), (waited, told));
        assert_eq!(host.asks.len(), answers.len());
    }
}

/// A node built to nothing, or whose answer does not read, is kept so, by
/// what it holds; one that cannot be asked of is not, nor one stood on by
/// then. The step goes on after each.
#[test]
fn a_node_built_to_nothing_is_kept_so() {
    let empty = json!({ "items": [] }).to_string();
    let no_rest = json!({ "items": [{ "whose": "them", "text": "学陶艺", "because": [] }] });
    let building = true;
    let node = topic_id("陶艺");
    let left_out = Told::ItemsLeftOut {
        node: node.clone(),
        kept: 0,
        dropped: BTreeMap::from([("rests_on_nothing".to_string(), 1)]),
    };
    let cases = [
        (vec![empty], true, vec![]),
        (vec![no_rest.to_string()], true, vec![left_out]),
        (
            vec!["一时说不好".to_string()],
            true,
            vec![Told::Unreadable { building }],
        ),
        (
            vec!["!timeout".to_string(); 3],
            false,
            vec![Told::NoAnswer { building }],
        ),
    ];
    for (answers, kept, told) in cases {
        let mut host = Host::default().answers(&[(BUILD, &answers), (STEP, &[nothing()])]);
        host.topic("陶艺", &[("m0", "学过陶艺"), ("m1", "又去学陶艺")]);
        let folded = host.folded[&node].clone();
        assert_eq!(goes(&mut host, put(&[("m1", "又去学陶艺")])), came(0, 0));
        let seen = stands::seen(&folded);
        let empty = Write::BuiltEmpty {
            audience: HERS.into(),
            node: node.clone(),
            seen,
        };
        assert_eq!(host.writes.contains(&empty), kept);
        assert!(host.told.ends_with(&told));
        assert_eq!(host.asked().last(), Some(&STEP));
    }
    let answers = [(BUILD, &[builds("学着陶艺")][..]), (STEP, &[nothing()][..])];
    let mut host = Host::default().answers(&answers);
    host.built_meanwhile = true;
    host.topic("陶艺", &[("m0", "学过陶艺"), ("m1", "又去学陶艺")]);
    assert_eq!(goes(&mut host, put(&[("m1", "又去学陶艺")])), came(0, 0));
    assert!(host.told.is_empty(), "left to who built it");
}

/// Several are read together: what each brings to mind in turn, those on no
/// node first, as many as a step is shown and none twice; and what each was
/// put to is seen to hold.
#[test]
fn several_facts_are_read_together_in_turn() {
    let answer = json!({
        "whose": [{ "fact": 1, "whose": "them" }, { "fact": 2, "whose": "them" }],
        "set": [], "end": [], "add": [],
    });
    let mut host = Host::default().answers(&[(BATCH, &[answer.to_string()])]);
    let clay = host.topic("陶艺", &[("m1", "学陶艺")]);
    let item = host.stands(&clay, "m0", "喜欢手工");
    let cat = host.topic("猫", &[]);
    host.places.insert("m2".into(), on(How::Nowhere, None));
    host.places.insert("b0".into(), on(How::Node, Some(cat)));
    let bring = |of: &str, more: &[&str]| -> Vec<Reminded> {
        let ids = (0..8).map(|nth| format!("{of}{nth}"));
        (more.iter().map(|id| id.to_string()).chain(ids))
            .map(|id| Reminded {
                text: format!("想起 {id}"),
                id,
            })
            .collect()
    };
    // Of this stretch, or brought by another already.
    (host.reminded).insert("学陶艺".into(), bring("a", &["m2", "b0"]));
    (host.reminded).insert("下雨了".into(), bring("b", &["m1"]));
    let of = put(&[("m1", "学陶艺"), ("m2", "下雨了")]);
    assert_eq!(goes(&mut host, of), came(0, 0));
    assert_eq!(host.asked(), [BATCH]);
    assert_eq!(host.asks[0].operation, "memory_standing_step");
    assert_eq!(host.asks[0].output_at_most, Some(3072));
    let known: Vec<String> = (host.input(0)["known"].as_array().unwrap().iter())
        .map(|known| known["text"].as_str().unwrap().replace("想起 ", ""))
        .collect();
    // The second of what is on one was brought first by what is on none.
    assert_eq!(known, ["b0", "b1", "a0", "b2", "a1", "b3", "a2", "b4"]);
    let seen = |write: &&Write| matches!(write, Write::StandingSeen { .. });
    let seen: Vec<&Write> = host.writes.iter().filter(seen).collect();
    let [Write::StandingSeen { memory, still, .. }] = &seen[..] else {
        panic!("seen {} times", seen.len());
    };
    assert_eq!(memory, "m1");
    assert_eq!((&still[0].node, &still[0].item), (&clay, &item));
}

/// Whatever cannot be read ends it there, her mind let go of: before all is
/// put where it goes nothing is said of how things stand; after, what was
/// put stays.
#[test]
fn what_cannot_be_read_ends_it() {
    let host = || {
        let answers = [(BUILD, &[builds("喜欢手工")][..]), (STEP, &[nothing()][..])];
        let mut host = Host::default().answers(&answers);
        host.topic("陶艺", &[("m0", "喜欢手工")]);
        host.keeps("m1", "学陶艺");
        host.keeps("m2", "生日是三月一日");
        host
    };
    let whole = || {
        let about = Some(GoesUnder::AboutThem);
        committed(&[("学陶艺", new("陶艺")), ("生日是三月一日", about)])
    };
    for (name, nth) in [
        ("keptAboutThem", 0),
        ("placeBefore", 0),
        ("nodes", 0),
        ("placeOf", 1),
        ("foldedNode", 0),
        ("theirName", 0),
    ] {
        let mut host = host();
        host.fails = Some((name, nth));
        assert_eq!(goes(&mut host, whole()), Err(Why::Failed), "{name}");
        assert_eq!(host.did[host.did.len() - 2..], [name, "letGoMind"]);
        assert!(host.writes.is_empty() && host.told.is_empty());
    }
    let one = || committed(&[("学陶艺", new("陶艺"))]);
    for (name, nth) in [
        ("write takenBack", 0),
        ("placeOf", 1),
        ("standingOn", 0),
        ("heads", 0),
        ("foldedNode", 0),
        ("stillHeld", 0),
        ("learnedOn", 0),
        ("heads", 1),
        ("placeOf", 2),
        ("remindedOf", 0),
        ("foldedNodes", 0),
        ("learnedOn", 1),
    ] {
        let mut host = host();
        host.fails = Some((name, nth));
        let ended = Came {
            placed: 1,
            written: Err(Why::Failed),
        };
        assert_eq!(goes(&mut host, one()), Ok(ended), "{name} {nth}");
        assert_eq!(host.did[host.did.len() - 2..], [name, "letGoMind"]);
        assert!(host.places.contains_key("m1"), "it stays put");
    }
}

/// A node that cannot take how things stand leaves the rest; what is only
/// kept beside it changes nothing.
#[test]
fn how_things_stand_not_written_is_told() {
    for (fails, told, written) in [((PUT, 0), true, 0), (("write standingSeen", 0), false, 1)] {
        let mut host = Host::default().answers(&[(STEP, &[starts("陶艺", "在学陶艺")])]);
        let node = host.topic("陶艺", &[("m1", "学陶艺")]);
        host.stands(&node, "m0", "喜欢手工");
        host.fails = Some(fails);
        assert_eq!(goes(&mut host, put(&[("m1", "学陶艺")])), came(0, written));
        let told = told.then_some(Told::NotWritten { node });
        assert_eq!(host.told, told.into_iter().collect::<Vec<_>>());
        assert_eq!(host.did.last().unwrap(), "write standingSeen");
    }
}

/// What comes back of something else than was asked, or of one thing twice,
/// is refused.
#[test]
fn what_was_not_asked_of_is_refused() {
    let host = || {
        let answers = [(BUILD, &[builds("喜欢手工")][..]), (STEP, &[nothing()][..])];
        let mut host = Host::default().answers(&answers);
        host.topic("陶艺", &[("m0", "喜欢手工")]);
        host.topic("忘了", &[]);
        host.heads[1].status = "forgotten".into();
        host.keeps("m1", "学陶艺");
        host
    };
    let head = || host().heads[0].clone();
    let kept = || host().kept[0].clone();
    let one = |id: &str| Reminded {
        id: id.into(),
        text: "想起".into(),
    };
    let other = || "other".to_string();
    type Gives<'a> = Box<dyn Fn() -> Read + 'a>;
    let cases: Vec<(&str, Gives)> = vec![
        (
            "keptAboutThem",
            Box::new(|| Read::Kept(vec![kept(), kept()])),
        ),
        ("keptAboutThem", Box::new(|| Read::Memories(Vec::new()))),
        (
            "placeBefore",
            Box::new(|| Read::Place(Some(on(How::Nowhere, Some(other()))))),
        ),
        ("nodes", Box::new(|| Read::Heads(Vec::new()))),
        ("standingOn", Box::new(|| Read::StandingOn(Vec::new()))),
        (
            "standingOn",
            Box::new(|| {
                let (node, standing) = (other(), Vec::new());
                Read::StandingOn(vec![DueNodeIn { node, standing }])
            }),
        ),
        ("heads", Box::new(|| Read::Heads(vec![head(), head()]))),
        ("stillHeld", Box::new(|| Read::Held([other()].into()))),
        (
            "learnedOn",
            Box::new(|| Read::Learned([(other(), at(0))].into())),
        ),
        ("herClock", Box::new(|| Read::Offsets(Vec::new()))),
        ("herClock", Box::new(|| Read::Failed)),
        (
            "remindedOf",
            Box::new(|| Read::Reminded(vec![one("a"), one("a")])),
        ),
        (
            "remindedOf",
            Box::new(|| Read::Reminded((0..17).map(|nth| one(&nth.to_string())).collect())),
        ),
        (
            "foldedNodes",
            Box::new(|| Read::FoldedNodes([(other(), json!({}))].into())),
        ),
        ("syncNow", Box::new(|| Read::Failed)),
    ];
    let of = |topic: &str| committed(&[("学陶艺", new(topic))]);
    for (name, gives) in &cases {
        refuses(&mut host(), of("陶艺"), name, || Got::Read(gives()));
    }
    for key in [Read::TopicKey(THEM.into()), Read::Failed] {
        let gives = || Got::Read(key.clone());
        refuses(&mut host(), of("忘了"), "newTopicKey", gives);
    }
    // More than there were, or not how many.
    for got in [Got::WroteRows(1), Got::Wrote(true)] {
        refuses(&mut host(), of("陶艺"), PUT, || got.clone());
    }
    refuses(&mut host(), of("陶艺"), "write takenBack", || {
        Got::WroteRows(0)
    });
}

/// Only of a private talk, and by a person's key; her mind elsewhere,
/// nothing is read; of no one, nothing is wanted.
#[test]
fn it_is_of_a_private_talk_with_her_mind_here() {
    for audience in ["group:7:telegram:1", "everyone", ""] {
        let of = Begun {
            audience: audience.into(),
            ..begun(put(&[]))
        };
        assert!(nodes(of).is_err(), "{audience}");
    }
    let of = Of::Committed {
        their_key: "her".into(),
        facts: Vec::new(),
    };
    assert!(nodes(begun(of)).is_err());
    let mut host = Host {
        elsewhere: true,
        ..Host::default()
    };
    let of = committed(&[("学陶艺", new("陶艺"))]);
    assert_eq!(goes(&mut host, of), Err(Why::MindElsewhere));
    assert_eq!(host.did, ["holdMind"]);
    let Ok((_, next)) = nodes(Begun {
        owner: 0,
        ..begun(committed(&[]))
    }) else {
        panic!("not begun");
    };
    assert!(next.wants.is_empty() && next.turn.is_none());
    let Some(Done::Nodes(outcome)) = next.done else {
        panic!("not over");
    };
    assert_eq!(*outcome, came(0, 0));
}
