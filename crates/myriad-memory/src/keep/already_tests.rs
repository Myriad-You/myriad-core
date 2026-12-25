use myriad_agent_rules::Concept;
use myriad_merope::chat_remember::Already;

use super::*;

fn about(name: &str) -> Vec<Concept> {
    vec![Concept {
        name: name.into(),
        aliases: Vec::new(),
    }]
}

fn unshown(text: &str, concepts: &[Concept]) -> Unshown {
    Unshown {
        text: text.into(),
        concepts: concepts.to_vec(),
    }
}

fn change(fact: Option<&str>, supersedes: &[&str]) -> Replacing {
    Replacing {
        fact: fact.map(Into::into),
        supersedes: supersedes.iter().map(|old| old.to_string()).collect(),
    }
}

fn pair(index: usize, known: &str) -> (usize, String) {
    (index, known.into())
}

/// Said another way, or the same subject with something changed; at most
/// two for each, six in all, those most alike first.
#[test]
fn only_what_looks_alike_is_asked_about() {
    let exam = about("考试");
    let new = |fact| New {
        fact: Some(fact),
        concepts: &exam,
    };
    let had =
        ["喜欢喝咖啡", "周五要考试", "周六要考试了", "周六考试"].map(|text| unshown(text, &[]));
    let two = [pair(0, "周六考试"), pair(0, "周六要考试了")];
    assert_eq!(alike_unshown(&[new("周六考试")], &had), two);
    assert_eq!(alike_unshown(&[new("周六考试"); 4], &had).len(), 6);
    let taking_back = New {
        fact: None,
        concepts: &exam,
    };
    assert!(alike_unshown(&[taking_back], &had).is_empty());
}

/// Many words in common are not enough when both say they are about
/// different things; naming the other's is.
#[test]
fn what_is_about_something_else_is_not_asked_about() {
    let (again, teeth) = (about("复查"), about("看牙"));
    let new = [New {
        fact: Some("周五要去医院复查"),
        concepts: &again,
    }];
    let asked =
        |concepts: &[Concept]| alike_unshown(&new, &[unshown("周五要去医院看牙", concepts)]).len();
    assert_eq!(asked(&teeth), 0);
    assert_eq!(asked(&[]), 1);
    assert_eq!(asked(&about("医院")), 1);
    // A name of one character tells nothing apart.
    assert_eq!(asked(&about("牙")), 1);
}

/// Already had: gone. How it is now: replaces it, once. Not agreeing: one
/// holding both. Each keeps its place in what was given.
#[test]
fn each_verdict_changes_what_it_may() {
    let updates = vec![
        change(Some("猫叫豆豆"), &[]),
        change(Some("考试改到周六"), &[]),
        change(Some("周六在本部考试"), &[]),
        change(Some("是独生子"), &[]),
    ];
    let pairs = [
        pair(0, "养了只叫豆豆的猫"),
        pair(1, "周五要考试"),
        pair(2, "周五要考试"),
        pair(3, "有一个姐姐"),
        pair(3, "有个弟弟"),
    ];
    let verdicts = [
        Already::Same,
        Already::Replaces,
        Already::Replaces,
        Already::Unclear("有姐姐还是独生子，不清楚".into()),
        Already::Unclear("有弟弟还是独生子，不清楚".into()),
    ];
    for going_over in [false, true] {
        let (left, corrected) = settle_already(updates.clone(), &pairs, &verdicts, going_over);
        assert_eq!(
            left,
            [
                (1, change(Some("考试改到周六"), &["周五要考试"])),
                (2, change(Some("周六在本部考试"), &[])),
                (3, change(Some("有姐姐还是独生子，不清楚"), &["有一个姐姐"])),
            ]
        );
        assert_eq!(corrected, None);
    }
}

/// Of a talk gone over, only a fact that says itself what it replaces
/// corrects anything; of one line, what it lets go of does too, when the
/// line says nothing else new and there is one she had it could be.
#[test]
fn a_correction_is_to_the_one_she_had() {
    let moved = || vec![change(Some("搬到上海了"), &["住在杭州"])];
    let same = [pair(0, "住在上海")];
    let (left, corrected) = settle_already(moved(), &same, &[Already::Same], true);
    assert_eq!(left, [(0, change(Some("住在上海"), &["住在杭州"]))]);
    assert_eq!(corrected, None);

    let line = || vec![change(None, &["周五考试"]), change(Some("改到周六"), &[])];
    let one = [pair(1, "周六考试")];
    let (left, corrected) = settle_already(line(), &one, &[Already::Same], true);
    assert_eq!(left, [(0, change(None, &["周五考试"]))]);
    assert_eq!(corrected, None);
    let (left, corrected) = settle_already(line(), &one, &[Already::Same], false);
    assert_eq!(left, [(0, change(Some("周六考试"), &["周五考试"]))]);
    assert_eq!(corrected, Some((0, "周六考试".into())));
    let two = [pair(1, "周六考试"), pair(1, "周六考数学")];
    let (left, corrected) = settle_already(line(), &two, &[Already::Same, Already::Same], false);
    assert_eq!(left, [(0, change(None, &["周五考试"]))]);
    assert_eq!(corrected, None);
}

/// One she had said again beside what is let go of is no correction to it
/// unless the two are about the same; and only one she knows for good is
/// told as what she had.
#[test]
fn a_correction_is_about_what_it_lets_go_of() {
    let (teeth, cat) = (about("看牙"), about("猫咪"));
    let ends = |known: &str, concepts: &[Concept], for_good: bool| {
        let had = [
            Had {
                text: "周五看牙".into(),
                concepts: &teeth,
                for_good: true,
            },
            Had {
                text: known.into(),
                concepts,
                for_good,
            },
        ];
        let line = vec![change(None, &["周五看牙"]), change(Some("新的"), &[])];
        let out = judged(line, &[pair(1, known)], &[Already::Same], false, &had);
        assert_eq!(out.updates.len(), 1);
        (out.updates[0].1.fact.clone(), out.what_she_had)
    };
    assert_eq!(
        ends("周六看牙", &teeth, true),
        (Some("周六看牙".into()), true)
    );
    assert_eq!(
        ends("周六看牙", &teeth, false),
        (Some("周六看牙".into()), false)
    );
    assert_eq!(ends("养了猫", &cat, true), (None, false));
}
