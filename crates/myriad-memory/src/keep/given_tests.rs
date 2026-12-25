use myriad_merope::{
    chat_remember::{Asked, Lasting, TookBack},
    settle_raw::{Line, RawSettled, SaidLine, Who, stretch::Spoken},
    topics::{GoesUnder, Topic, Under},
};
use serde_json::json;

use super::*;

fn at(minute: i64) -> At {
    chrono::DateTime::from_timestamp(1_790_000_000 + minute * 60, 0)
        .unwrap()
        .fixed_offset()
}

/// A line of `message`, said at its `minute`.
fn line<'a>(message: &'a str, theirs: bool, minute: i64, text: &'a str) -> Spoken<'a> {
    Spoken {
        message,
        theirs,
        text,
        at: at(minute),
        gone: false,
        passed: &[],
    }
}

/// `lines` as they are shown, each whole.
fn shown<'a>(lines: &[Spoken<'a>]) -> (Vec<Line<'a>>, Vec<usize>) {
    let parts = (lines.iter())
        .map(|line| Line {
            who: if line.theirs { Who::Them } else { Who::You },
            text: line.text,
            in_game: false,
            before: line.gone,
            at: None,
            message: Some(line.message),
        })
        .collect();
    (parts, (0..lines.len()).collect())
}

fn gives(got: RawSettled, lines: &[Spoken]) -> Given {
    let (parts, of) = shown(lines);
    given(got, lines, &parts, &of, &[])
}

fn fact(fact: &str, evidence: &str, from: &[usize]) -> Lasting {
    Lasting {
        fact: fact.into(),
        evidence: evidence.into(),
        from: from.to_vec(),
        concepts: json!([]),
        when_for: Vec::new(),
        topic: Under::Nowhere,
        standing: Default::default(),
        replaces: Vec::new(),
    }
}

fn keeps(lasting: Vec<Lasting>) -> RawSettled {
    let mut got = RawSettled::default();
    got.settled.lasting = lasting;
    got
}

fn asks(evidence: &str, said: Option<usize>) -> Asked {
    Asked {
        fact: "别记  体重".into(),
        evidence: evidence.into(),
        said,
        replaces: vec!["别记身材".into()],
    }
}

/// What they took back comes first, each on its own and with the line that
/// took it back, then what is kept, as it is kept: its words put plainly,
/// its concepts cleaned, its topic by name.
#[test]
fn what_is_taken_back_goes_before_what_is_kept() {
    let lines = [
        line("7", true, 0, "我搬到上海了"),
        line("8", true, 1, "猫的事当我没说"),
    ];
    let mut moved = fact("现在  住在上海", "我搬到上海了", &[0]);
    moved.replaces = vec!["住在杭州".into()];
    moved.when_for = vec!["问住哪".into()];
    moved.topic = Under::Offered(0);
    moved.concepts = json!([{ "name": " 上海 ", "aliases": ["上海", "a"] }]);
    let mut got = keeps(vec![moved]);
    got.settled.took_back = vec![
        TookBack {
            entry: "养了一只猫".into(),
            said: Some(1),
        },
        TookBack {
            entry: "猫叫年糕".into(),
            said: None,
        },
    ];
    let (parts, of) = shown(&lines);
    let offered = [Topic {
        name: "住处",
        aliases: &[],
        holds: &[],
    }];
    let out = given(got, &lines, &parts, &of, &offered);
    let [cat, name, moved] = &out.updates[..] else {
        panic!("{out:?}");
    };
    assert_eq!(
        (&cat.fact, cat.supersedes[0].as_str()),
        (&None, "养了一只猫")
    );
    assert_eq!((&cat.from[..], cat.taken_back_in), (&[1][..], Some(1)));
    assert_eq!((name.from.len(), name.taken_back_in), (0, None));
    assert_eq!(moved.fact.as_deref(), Some("现在 住在上海"));
    assert_eq!(moved.supersedes, ["住在杭州"]);
    assert_eq!(moved.evidence.as_deref(), Some("我搬到上海了"));
    assert_eq!(moved.cues, ["问住哪"]);
    assert_eq!(moved.concepts[0].name, "上海");
    assert!(moved.concepts[0].aliases.is_empty());
    assert_eq!(
        moved.topic,
        Some(GoesUnder::New {
            name: "住处".into(),
            aliases: Vec::new()
        })
    );
    assert_eq!((&moved.from[..], moved.taken_back_in), (&[0][..], None));
    // Concepts it did not give as asked are none, and the fact is kept.
    let mut odd = fact("养了龟", "养了龟", &[0]);
    odd.concepts = json!("龟");
    let odd = gives(keeps(vec![odd]), &lines);
    assert!(odd.updates[0].concepts.is_empty() && odd.updates[0].fact.is_some());
}

/// A fact rests on every line it is from, the first of them said first, and
/// is told of those that say what it quotes; of all, when none does.
#[test]
fn a_fact_is_told_of_the_lines_that_say_what_it_quotes() {
    let lines = [
        line("7", true, 3, "我周五考试，数学那门"),
        line("8", true, 1, "不是"),
        line("9", true, 2, "那件事不是这样的"),
    ];
    let evidence = "我周五考试，数学 / 不是";
    let out = gives(
        keeps(vec![fact("周五考数学", evidence, &[0, 1, 2])]),
        &lines,
    );
    assert_eq!(
        out.rests[evidence],
        Rests {
            first: at(1),
            lines: vec![0, 1]
        }
    );
    let out = gives(
        keeps(vec![fact("周五考数学", "没有这句话", &[0, 2])]),
        &lines,
    );
    assert_eq!(out.rests["没有这句话"].lines, [0, 2]);
}

/// Parts of one long message are lines of their own and one message: told
/// once, and let go only when all of it that counts is taken back.
#[test]
fn the_parts_of_a_message_are_one_message() {
    let mut lines = [
        line("7", true, 0, "我先说第一件事"),
        line("7", true, 0, "再说第二件事"),
        line("8", true, 1, "嗯，就这样吧"),
        line("8", true, 1, "对"),
    ];
    let evidence = "我先说第一件事 / 再说第二件事";
    let mut got = keeps(vec![fact("说了两件事", evidence, &[0, 1])]);
    got.let_go = vec![2];
    let out = gives(got, &lines);
    assert_eq!(out.rests[evidence].lines, [0]);
    // What is too short to be accounted for does not keep it.
    assert_eq!(out.let_go, [2]);
    let let_go = |lines: &[Spoken], parts: &[usize]| {
        gives(
            RawSettled {
                let_go: parts.to_vec(),
                ..Default::default()
            },
            lines,
        )
        .let_go
    };
    assert!(let_go(&lines, &[0]).is_empty());
    assert_eq!(let_go(&lines, &[1, 0]), [1]);
    // A part gone over before keeps its message unless it is taken back too.
    lines[0].gone = true;
    assert!(let_go(&lines, &[1]).is_empty());
    assert_eq!(let_go(&lines, &[1, 0]), [1]);
}

/// A line that says only that something is not to be kept goes; one that
/// says more, or that something is kept of, stays to be judged.
#[test]
fn a_line_only_asking_not_to_keep_something_is_let_go() {
    let asked = |text: &str, kept: bool| {
        let lines = [line("7", true, 0, text)];
        let mut got = keeps(if kept {
            vec![fact("在减肥", "体重", &[0])]
        } else {
            Vec::new()
        });
        got.asked = vec![asks("体重的事以后别记", Some(0))];
        gives(got, &lines)
    };
    assert_eq!(asked("体重的事以后别记。", false).let_go, [0]);
    assert!(asked("体重的事以后别记。", true).let_go.is_empty());
    let more = asked("今天累死了，体重的事以后别记", false);
    assert!(more.let_go.is_empty());
    // Kept beside the updates, never among them, and rests on its line.
    assert!(more.updates.is_empty());
    let [one] = &more.asked[..] else {
        panic!("{more:?}");
    };
    assert_eq!(one.fact.as_deref(), Some("别记 体重"));
    assert_eq!(one.supersedes, ["别记身材"]);
    assert_eq!((&one.from[..], one.taken_back_in), (&[0][..], None));
    assert_eq!(more.rests["体重的事以后别记"].lines, [0]);
    // Asked in no line known of: it stands, resting on none.
    let got = RawSettled {
        asked: vec![asks("体重的事以后别记", None)],
        ..Default::default()
    };
    let out = gives(got, &[line("7", true, 0, "体重的事以后别记")]);
    assert!(out.asked[0].from.is_empty() && out.rests.is_empty() && out.let_go.is_empty());
}

/// What she said rests on her own lines of this pass that say it.
#[test]
fn what_she_said_rests_on_her_lines_of_this_pass() {
    let mut lines = [
        line("7", false, 0, "推荐你看《海边》"),
        line("8", true, 1, "推荐你看《海边》"),
        line("9", false, 2, "推荐你看\n《海边》，真的"),
        line("10", false, 3, "推荐你看《海边》"),
    ];
    lines[0].gone = true;
    let said = |evidence: &str| RawSettled {
        said: vec![SaidLine {
            said: "我推荐了  《海边》".into(),
            evidence: evidence.into(),
            hers: true,
            concepts: json!([{ "name": "海边", "aliases": [] }]),
        }],
        put_onto: vec!["一首歌".into()],
        ..Default::default()
    };
    let out = gives(said("推荐你看《海边》"), &lines);
    assert_eq!(out.rests["推荐你看《海边》"].lines, [3]);
    assert_eq!(out.said[0].said, "我推荐了 《海边》");
    assert!(out.said[0].hers);
    assert_eq!(out.said[0].concepts[0].name, "海边");
    assert_eq!(out.put_onto, ["一首歌"]);
    // One character quotes nothing to find it by: of the first saying it.
    let out = gives(said("真"), &lines);
    assert_eq!(out.rests["真"].lines, [2]);
}
