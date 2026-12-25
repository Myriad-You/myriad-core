use super::*;
use crate::chat_remember::{Lasting, TookBack};
use crate::settle_raw::{Doubted, RawDropped, SaidLine};
use crate::topics::Under;

fn words(all: &[&str]) -> Vec<String> {
    all.iter().map(|one| one.to_string()).collect()
}

fn places(all: &[usize]) -> BTreeSet<usize> {
    all.iter().copied().collect()
}

fn asks(fact: &str, replaces: &[&str]) -> Asked {
    Asked {
        fact: fact.into(),
        evidence: fact.into(),
        said: Some(0),
        replaces: words(replaces),
    }
}

fn fact(fact: &str, from: &[usize], replaces: &[&str]) -> Lasting {
    Lasting {
        fact: fact.into(),
        evidence: fact.into(),
        from: from.to_vec(),
        concepts: serde_json::json!([]),
        when_for: Vec::new(),
        topic: Under::AboutThem,
        standing: Default::default(),
        replaces: words(replaces),
    }
}

fn took(entry: &str) -> TookBack {
    TookBack {
        entry: entry.into(),
        said: Some(1),
    }
}

fn doubt(fact: usize) -> Doubted {
    Doubted {
        fact,
        replaces: vec![format!("旧的{fact}")],
    }
}

fn facts(settled: &RawSettled) -> Vec<&str> {
    (settled.settled.lasting.iter())
        .map(|fact| fact.fact.as_str())
        .collect()
}

#[test]
fn asked_again_with_what_they_just_asked_in_view() {
    let before = words(&["别记体重", "别记工作"]);
    assert_eq!(asked_for_again(&before, &[]), before);
    let newly = [
        asks("别记身材", &["别记体重"]),
        asks("别记工作", &[]),
        asks("别记身材", &[]),
    ];
    assert_eq!(
        asked_for_again(&before, &newly),
        words(&["别记工作", "别记身材"])
    );
}

/// What is left out is told by its place among all of it, and a doubt keeps
/// to its fact wherever that has moved.
#[test]
fn a_doubt_keeps_to_its_fact_when_others_are_left_out() {
    let mut again = RawSettled::default();
    again.settled.lasting = ["甲", "乙", "丙", "丁"]
        .map(|one| fact(one, &[0], &[]))
        .to_vec();
    again.said = ["我说过一", "我说过二"]
        .map(|said| SaidLine {
            said: said.into(),
            evidence: said.into(),
            hers: false,
            concepts: serde_json::Value::Null,
        })
        .to_vec();
    again.put_onto = words(&["一部片", "一首歌"]);
    again.doubted = vec![doubt(0), doubt(2), doubt(3), doubt(9)];
    assert_eq!(
        again.items(),
        words(&[
            "甲",
            "乙",
            "丙",
            "丁",
            "我说过一",
            "我说过二",
            "一部片",
            "一首歌"
        ])
    );
    let whole = again.clone();
    assert_eq!(again.leave_out(&places(&[0, 2, 5, 6])), 2);
    assert_eq!(facts(&again), ["乙", "丁"]);
    assert_eq!(again.items()[2..], words(&["我说过一", "一首歌"]));
    let left: Vec<(usize, &str)> = (again.doubted.iter())
        .map(|doubt| (doubt.fact, doubt.replaces[0].as_str()))
        .collect();
    assert_eq!(left, [(1, "旧的3")]);
    // None left out: as it was, but for a doubt about no fact of it.
    let mut same = whole.clone();
    assert_eq!(same.leave_out(&places(&[])), 0);
    assert_eq!(same.settled, whole.settled);
    assert_eq!(same.doubted, whole.doubted[..3]);
}

/// The first answer has the say on what it replaced or took back; what it
/// kept from lines taken back after goes when told so, and a line something
/// is still kept from stays.
#[test]
fn the_first_answer_stands_and_the_second_adds_to_it() {
    let mut first = RawSettled::default();
    first.settled.lasting = vec![
        fact("住在上海", &[0], &["住在杭州"]),
        fact("养了猫", &[1], &[]),
        fact("在学琴", &[2], &[]),
    ];
    first.settled.took_back = vec![took("喜欢茶"), took("别记体重")];
    first.let_go = vec![4];
    first.asked = vec![asks("别记工作", &["别记加班"])];
    first.left = vec![5, 6];
    first.dropped = RawDropped {
        raw_lasting: 3,
        ..Default::default()
    };
    let mut again = RawSettled::default();
    again.settled.lasting = vec![fact("不喝茶了", &[5], &["住在杭州", "喜欢茶", "喜欢咖啡"])];
    again.settled.took_back = vec![took("住在杭州"), took("喜欢茶"), took("有个弟弟")];
    again.let_go = vec![1, 2, 4];
    again.asked = vec![
        asks("别记工作", &["有个弟弟"]),
        asks("别记身材", &["别记加班", "别记体重"]),
    ];
    again.left = vec![6];
    again.dropped = RawDropped {
        raw_lasting: 1,
        over_limit: 2,
        ..Default::default()
    };
    let both = first.put_together(again, &places(&[1]));
    assert_eq!(facts(&both), ["住在上海", "在学琴", "不喝茶了"]);
    assert_eq!(both.settled.lasting[2].replaces, ["喜欢咖啡"]);
    assert_eq!(both.settled.took_back, [took("喜欢茶"), took("有个弟弟")]);
    assert_eq!(both.let_go, [4, 1]);
    assert_eq!(
        both.asked,
        [
            asks("别记工作", &["别记加班"]),
            asks("别记身材", &["别记体重"])
        ]
    );
    assert_eq!(both.left, [6]);
    assert_eq!((both.dropped.raw_lasting, both.dropped.over_limit), (4, 2));
}

/// Counts come from outside through the C calls: one that would run over
/// stays at the most, and nothing panics.
#[test]
fn a_count_that_would_run_over_stays_at_the_most() {
    let mut first = RawSettled::default();
    first.dropped.raw_lasting = usize::MAX;
    let mut again = RawSettled::default();
    again.dropped.raw_lasting = 1;
    let both = first.put_together(again, &BTreeSet::new());
    assert_eq!(both.dropped.raw_lasting, usize::MAX);
}
