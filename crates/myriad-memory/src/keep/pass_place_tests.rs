//! Placing the stretch a pass is of on her nodes, before it is gone over:
//! by the host of `pass_tests`.

use myriad_nodes::SaidBy;
use myriad_nodes::place::Fallback;

use super::super::pass::{InInbox, NotPlaced, Row};
use super::super::step::Voice;
use super::*;

const PLACE: &str = "memory_node_place";

/// Three topics or tasks of hers and a person's own node; the first message
/// is on the task already, which is shown beside a talk only for that.
fn her_nodes(host: &mut Host) {
    let node = |id: &str, kind: Kind, name: &str| Node {
        id: id.into(),
        key: None,
        kind,
        name: name.into(),
        aliases: Vec::new(),
        holds: Vec::new(),
    };
    host.nodes = vec![
        node("node:move", Kind::Task, "搬家"),
        node("node:clay", Kind::Topic, "陶艺"),
        node("node:them", Kind::Person, "若溪"),
    ];
    let on = Some("node:old".to_string());
    host.placed = Some(BTreeMap::from([("m0".to_string(), on)]));
    host.went_into = BTreeMap::from([("node:old", "node:move")]);
}

/// Four messages, the first on her nodes already; nothing in them to keep.
fn four(answers: &[(&'static str, &[&str])]) -> Host {
    let mut settled: Value = serde_json::from_str(&answer(&[], &[], &[])).unwrap();
    settled["moment"] = json!([0, 1, 2, 3]);
    let mut host = Host::of(
        vec![
            line(0, true, "月底要搬家了"),
            line(1, true, "今天去学了陶艺"),
            line(2, false, "捏了什么呀"),
            line(3, true, "对了明天可能下雨"),
        ],
        answers,
    );
    let settled = settled.to_string();
    (host.answers).insert("chat_settle", [settled].into());
    her_nodes(&mut host);
    host
}

/// Two spans: on the pottery, whichever label it was given, and in the inbox.
fn two_spans() -> String {
    json!({ "spans": [
        { "start": 1, "node": "n1", "gist": "去学了陶艺" },
        { "start": 3, "node": null, "gist": "明天可能下雨" },
    ] })
    .to_string()
}

fn later(host: &Host) -> Vec<(Moment, Moment)> {
    (host.writes.iter())
        .filter_map(|write| match write {
            Write::PlaceLater { from, until } => Some((*from, *until)),
            _ => None,
        })
        .collect()
}

fn not_placed(host: &Host) -> Vec<NotPlaced> {
    (host.notes.iter())
        .filter_map(|note| match note {
            Note::NotPlaced { why } => Some(why.clone()),
            _ => None,
        })
        .collect()
}

/// The names of the topics the pass was shown: the task among them only for
/// being said to be used by placing.
fn shown_topics(host: &Host) -> Vec<String> {
    let (_, ask) = (host.asks.iter())
        .find(|(_, ask)| ask.operation == "chat_settle")
        .unwrap();
    let input: Value = serde_json::from_str(&ask.input).unwrap();
    (input["topics"].as_array().unwrap().iter())
        .map(|topic| topic["name"].as_str().unwrap().to_string())
        .collect()
}

/// What was wanted from where the placing begins to where it is over.
fn placing(host: &Host) -> Vec<&str> {
    let did = host.did(Lane::Pass);
    let from = did.iter().position(|one| *one == "keptUnder").unwrap();
    let after = did.iter().position(|one| *one == "siteOwner").unwrap() + 1;
    assert_eq!(from, after, "right after who owns the site");
    let to = did.iter().rposition(|one| *one == "awaitingSecondLook");
    // The time, her clock, and what they asked not to keep: of the pass.
    did[from..to.unwrap() - 3].to_vec()
}

/// What is new is put on her nodes, a span at a time, while her mind is
/// held; what is there already is not shown again.
#[test]
fn a_stretch_is_put_on_her_nodes_span_by_span() {
    let mut host = four(&[(PLACE, &[&two_spans()])]);
    given(goes(&mut host, Lane::Doubts));
    assert_eq!(
        placing(&host),
        [
            "keptUnder",
            "start",
            "onNodes",
            "landing",
            "holdMind",
            "askedNotToKeep",
            "nodes",
            PLACE,
            "now",
            "herClock",
            "write onNodes",
            "letGoMind",
        ]
    );
    let (lane, ask) = &host.asks[0];
    assert_eq!((*lane, ask.operation), (Lane::Pass, PLACE));
    assert_eq!((ask.voice, ask.source), (Voice::Judge, "merope"));
    let within = Duration::from_secs(10);
    assert_eq!((ask.within, ask.cut_after), (within, None));
    assert_eq!(ask.output_at_most, Some(1536));
    // In the host's words, as they are.
    let words = begun(&host).placing;
    assert!(ask.system == words.system && ask.schema == words.schema);
    assert_eq!(ask.schema_name, "node_place");
    let input: Value = serde_json::from_str(&ask.input).unwrap();
    assert_eq!(
        input,
        json!({
            "talk": [
                { "n": 1, "saidBy": "partner", "text": "今天去学了陶艺" },
                { "n": 2, "saidBy": "her", "text": "捏了什么呀" },
                { "n": 3, "saidBy": "partner", "text": "对了明天可能下雨" },
            ],
            "notes": [
                { "label": "n1", "kind": "topic", "name": "陶艺" },
                { "label": "n2", "kind": "task", "name": "搬家" },
            ],
        })
    );
    let at = |nth: i64| minute(nth).0.timestamp_micros();
    let row = Row {
        id: myriad_nodes::entries::row_id_from("node.span", "node:clay", "message:m1", ""),
        node: "node:clay".into(),
        kind: "node.span".into(),
        body: json!({
            "version": 1, "sync": "shared", "saidBy": ["her", "partner"],
            "audience": "personal:7", "text": "去学了陶艺",
            "refs": ["message:m1", "message:m2"], "from": at(1), "to": at(2),
        }),
    };
    let unsure = InInbox {
        day: "2026-09-21".into(),
        id: "message:m3".into(),
        said_by: vec![SaidBy::Partner],
        text: "明天可能下雨".into(),
        refs: vec!["message:m3".into()],
        from: minute(3),
        to: minute(3),
    };
    let on_nodes = Write::OnNodes {
        audience: "personal:7".into(),
        rows: vec![row],
        inbox: vec![unsure],
    };
    assert!(host.writes == [on_nodes]);
    assert!(not_placed(&host).is_empty());
    assert_eq!(shown_topics(&host), ["搬家", "陶艺"], "used, in that order");
}

/// A node no kind is told of is offered as a topic is, and shown beside the
/// talk only where it is on it already.
#[test]
fn a_node_of_no_kind_is_offered_as_a_topic() {
    for on_it in [true, false] {
        let mut host = four(&[(PLACE, &[&two_spans()])]);
        host.nodes[0].kind = Kind::Untold;
        if !on_it {
            host.placed = Some(BTreeMap::from([("m0".to_string(), None)]));
        }
        given(goes(&mut host, Lane::Doubts));
        let notes = &host.input(0)["notes"];
        assert_eq!(notes[1]["name"], "搬家");
        assert_eq!(notes[1]["kind"], "topic");
        // Used, it comes first.
        let first = if on_it { "搬家" } else { "陶艺" };
        let shown = shown_topics(&host);
        assert_eq!(
            (shown[0].as_str(), shown.len()),
            (first, 1 + usize::from(on_it))
        );
    }
}

/// Something that could not be read or written, or does not hold to the
/// rules of her nodes: none is said to be used, and all of it is placed
/// later, what was there already too.
#[test]
fn what_breaks_leaves_all_of_it_for_later() {
    let all = [(minute(0), minute(3))];
    for fails in ["onNodes", "landing", "nodes", "write onNodes"] {
        let mut host = four(&[(PLACE, &[&two_spans()])]);
        (host.fails, host.fails_times) = (Some(fails), Some(1));
        given(goes(&mut host, Lane::Doubts));
        assert_eq!(not_placed(&host), [NotPlaced::Failed], "{fails}");
        assert_eq!(later(&host), all, "{fails}");
        assert_eq!(shown_topics(&host), ["陶艺"], "{fails}");
        let held = ["nodes", "write onNodes"].contains(&fails);
        assert_eq!(placing(&host).contains(&"letGoMind"), held, "{fails}");
        assert_eq!(placing(&host).last(), Some(&"write placeLater"));
    }
    // A kind the rules do not know, on a node it may go on.
    let mut host = four(&[]);
    host.nodes[0].kind = Kind::Other;
    given(goes(&mut host, Lane::Doubts));
    let why = "a node's kind is not one the core reads";
    assert_eq!(not_placed(&host), [NotPlaced::Refused(why.into())]);
    assert_eq!(later(&host), all);
    assert_eq!(shown_topics(&host), ["陶艺"]);
    // Two nodes by one id.
    let mut host = four(&[]);
    host.nodes[0].id = "node:clay".into();
    given(goes(&mut host, Lane::Doubts));
    let why = "candidate ids repeat";
    assert_eq!(not_placed(&host), [NotPlaced::Refused(why.into())]);
    assert_eq!(later(&host), all);
    assert!(host.asks.iter().all(|(_, ask)| ask.operation != PLACE));
}

/// Where only an answer could not be had, the nodes found are kept, and what
/// is placed later is what was not on them.
#[test]
fn what_is_not_answered_leaves_the_rest_as_it_is() {
    let asked = AskedBefore {
        id: "a".into(),
        text: "不要记搬家的事".into(),
    };
    let unread = [NotPlaced::Unread(Fallback::NotJson)];
    // What is answered, and cannot be read; whether they asked her not to
    // keep something, and that could not be told; and why.
    type Case<'a> = (
        (&'static str, &'static str),
        Option<&'static str>,
        bool,
        &'a [NotPlaced],
    );
    let cases: [Case; 4] = [
        ((PLACE, "!timeout"), None, false, &[]),
        ((PLACE, "一时说不好"), None, false, &unread),
        (("not_to_keep", "!rejected"), None, true, &[]),
        ((PLACE, "!timeout"), Some("askedNotToKeep"), true, &[]),
    ];
    for ((of, answer), fails, told, why) in cases {
        let mut host = four(&[(of, &[answer])]);
        (host.fails, host.fails_times) = (fails, Some(1));
        host.asked_before = told.then(|| asked.clone()).into_iter().collect();
        given(goes(&mut host, Lane::Doubts));
        assert_eq!(not_placed(&host), why);
        assert_eq!(later(&host), [(minute(1), minute(3))]);
        assert_eq!(shown_topics(&host), ["搬家", "陶艺"]);
        let asks = host.asks.iter().filter(|(_, ask)| ask.operation == PLACE);
        assert_eq!(asks.count(), usize::from(!told));
        let over = ["letGoMind", "write placeLater"];
        assert!(placing(&host).ends_with(&over), "let go of first");
    }
}

/// Her mind on another device, nothing is asked and nothing waits: it is
/// placed there.
#[test]
fn with_her_mind_elsewhere_nothing_is_placed() {
    let mut host = four(&[(PLACE, &[&two_spans()])]);
    host.elsewhere = true;
    given(goes(&mut host, Lane::Doubts));
    let did = ["keptUnder", "start", "onNodes", "landing", "holdMind"];
    assert_eq!(placing(&host), did);
    assert_eq!(not_placed(&host), [NotPlaced::MindElsewhere]);
    assert!(host.writes.is_empty());
    assert_eq!(shown_topics(&host), ["搬家", "陶艺"]);
    // A node that is gone, and went into none, is none it is on.
    let mut host = four(&[]);
    (host.elsewhere, host.went_into) = (true, BTreeMap::from([("node:old", "")]));
    given(goes(&mut host, Lane::Doubts));
    assert_eq!(shown_topics(&host), ["陶艺"]);
}

/// Its time up, at whatever it was doing: all of it is placed later, the
/// host is not told to let go of her mind, for it did, and the pass goes on.
#[test]
fn cut_off_anywhere_all_of_it_is_placed_later() {
    for cut_at in [
        "onNodes",
        "landing",
        "holdMind",
        "askedNotToKeep",
        "not_to_keep",
        "nodes",
        PLACE,
        "now",
        "herClock",
        "write onNodes",
    ] {
        let none = r#"{"drop":[]}"#;
        let mut host = four(&[(PLACE, &[&two_spans()]), ("not_to_keep", &[none])]);
        host.asked_before = vec![AskedBefore {
            id: "a".into(),
            text: "不要记体重".into(),
        }];
        host.cut_at = Some(cut_at);
        given(goes(&mut host, Lane::Doubts));
        let did = placing(&host);
        assert_eq!(did[did.len() - 2..], [cut_at, "write placeLater"]);
        assert!(!did.contains(&"letGoMind"));
        assert_eq!(not_placed(&host), [NotPlaced::OutOfTime], "{cut_at}");
        assert_eq!(later(&host), [(minute(0), minute(3))]);
        assert_eq!(host.writes.len(), 1);
        assert_eq!(shown_topics(&host), ["陶艺"]);
        // The ask it was cut off in is counted, as one that was answered is.
        let asks: Vec<u64> = (host.notes.iter())
            .filter_map(|note| match note {
                Note::Counted(counts) => Some(counts.asks),
                _ => None,
            })
            .collect();
        let before = ["onNodes", "landing", "holdMind", "askedNotToKeep"];
        let counted: &[u64] = if before.contains(&cut_at) { &[] } else { &[1] };
        assert_eq!(asks, counted, "{cut_at}");
    }
}

/// What they asked her not to keep is put nowhere, and does not wait: the
/// whole of a message with any of it. With nothing else, nothing is asked.
#[test]
fn what_they_asked_not_to_keep_is_put_nowhere() {
    let one = json!({ "spans": [{ "start": 1, "node": null, "gist": "明天可能下雨" }] });
    let all = r#"{"drop":[0,1,2]}"#;
    let told: [(&[&str], usize); 2] = [(&[r#"{"drop":[0,1]}"#], 1), (&[all, all], 0)];
    for (told, asks) in told {
        let mut host = four(&[(PLACE, &[&one.to_string()]), ("not_to_keep", told)]);
        host.asked_before = vec![AskedBefore {
            id: "a".into(),
            text: "不要记陶艺的事".into(),
        }];
        given(goes(&mut host, Lane::Doubts));
        let shown: Vec<&Ask> = (host.asks.iter())
            .filter(|(_, ask)| ask.operation == PLACE)
            .map(|(_, ask)| ask)
            .collect();
        assert_eq!(shown.len(), asks);
        assert!(shown.iter().all(|ask| !ask.input.contains("去学了陶艺")));
        assert!(later(&host).is_empty() && not_placed(&host).is_empty());
        assert_eq!(host.writes.len(), asks);
        assert_eq!(placing(&host).last(), Some(&"letGoMind"));
    }
}

/// Past what one call is shown is placed later, from the first not shown.
#[test]
fn what_one_call_is_not_shown_is_placed_later() {
    let shown = myriad_nodes::limits::PLACE_ITEMS;
    let mut lines = theirs(&["今天去学了陶艺"]);
    lines.extend((1..shown + 3).map(|nth| line(nth, false, "嗯嗯")));
    let one = json!({ "spans": [{ "start": 1, "node": null, "gist": "去学了陶艺" }] });
    let mut host = Host::of(lines, &[(PLACE, &[&one.to_string()])]);
    let mut settled: Value = serde_json::from_str(&answer(&[], &[], &[])).unwrap();
    settled["moment"] = json!([0]);
    (host.answers).insert("chat_settle", [settled.to_string()].into());
    host.placed = Some(BTreeMap::new());
    given(goes(&mut host, Lane::Doubts));
    let (first, last) = (minute(shown as i64), minute(shown as i64 + 2));
    assert_eq!(later(&host), [(first, last)]);
    let Write::OnNodes { inbox, .. } = &host.writes[0] else {
        panic!("placed first");
    };
    assert_eq!(inbox[0].refs.len(), shown);
    assert!(not_placed(&host).is_empty());
}

/// Of no one's talk, nothing is placed, and nothing is asked for it.
#[test]
fn no_ones_talk_is_not_placed() {
    let mut host = four(&[(PLACE, &[&two_spans()])]);
    host.owner = 0;
    given(goes(&mut host, Lane::Doubts));
    let did = host.did(Lane::Pass);
    assert!(!did.contains(&"keptUnder") && !did.contains(&"onNodes"));
    assert!(host.writes.is_empty());
}

/// Gone over with each of what `wrong` makes of what is got given first:
/// refused, nothing changed, and what was got is taken after it. How many
/// were refused.
fn refused(mut host: Host, wrong: impl Fn(&Got) -> Vec<Got>) -> usize {
    let (mut state, mut next) = pass(begun(&host));
    let mut refused = 0;
    while let Some(turn) = next.turn {
        let got = (host.does(next.wants, turn.lane, next.within)).expect("something wanted");
        for wrong in wrong(&got) {
            let before = serde_json::to_string(&state).unwrap();
            assert!(step(&mut state, Some(turn), wrong).is_err());
            assert!(serde_json::to_string(&state).unwrap() == before);
            refused += 1;
        }
        let Ok(on) = step(&mut state, Some(turn), got) else {
            panic!("what was wanted is refused");
        };
        next = on;
    }
    assert!(next.done.is_some());
    refused
}

/// Said to be on her nodes, a message that was not asked about is refused.
#[test]
fn a_message_not_asked_about_is_on_no_node() {
    let host = four(&[(PLACE, &[&two_spans()])]);
    let another = |got: &Got| -> Vec<Got> {
        let Got::Read(Read::OnNodes(on)) = got else {
            return Vec::new();
        };
        let with = |node| {
            let mut on = on.clone();
            on.insert("m9".into(), node);
            Got::Read(Read::OnNodes(on))
        };
        vec![with(None), with(Some("node:clay".into()))]
    };
    assert_eq!(refused(host, another), 2);
}

/// Only a private talk is gone over: what it is kept under is one's, and not
/// her own, a group's, or none the log knows.
#[test]
fn a_talk_is_kept_under_a_private_ones_name() {
    let host = four(&[(PLACE, &[&two_spans()])]);
    let names = ["own:", "group:telegram:1", "personal:", "7", ""];
    let another = |got: &Got| -> Vec<Got> {
        let Got::Read(Read::KeptUnder(_)) = got else {
            return Vec::new();
        };
        let under = |name: &&str| Got::Read(Read::KeptUnder(name.to_string()));
        names.iter().map(under).collect()
    };
    // Asked as it is placed, and as her nodes are shown beside it.
    assert_eq!(refused(host, another), 2 * names.len());
}
