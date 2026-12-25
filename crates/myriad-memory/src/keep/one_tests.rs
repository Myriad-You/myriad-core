use super::*;

fn held<'a>(id: &'a str, content: &'a str, source: &'a str) -> Held<'a> {
    Held {
        id,
        content,
        source,
    }
}

fn told<'a>(keep: Keep, fact: Option<&'a str>, supersedes: &'a [String]) -> Told<'a> {
    Told {
        fact,
        supersedes,
        settling: &[],
        keep,
    }
}

fn words(all: &[&str]) -> Vec<String> {
    all.iter().map(|one| one.to_string()).collect()
}

/// Each way of keeping takes the place only of what it may: a short note of
/// short notes, what is kept for good of what they said here and asked.
/// What another end kept, and an event, stay.
#[test]
fn each_takes_the_place_only_of_what_it_may() {
    let rows: Vec<Held> = ["chat_note", "chat", "asked", "sync", "event"]
        .map(|source| held(source, "住在三楼", source))
        .to_vec();
    let old = words(&["住在三楼"]);
    for (keep, takes) in [
        (Keep::Note, vec!["chat_note"]),
        (Keep::LetGo, vec!["chat_note", "chat", "asked"]),
        (Keep::Lasting, vec!["chat", "asked"]),
        (Keep::Asked, vec!["chat", "asked"]),
    ] {
        let one = apply_one(&rows, &[], &told(keep, Some("搬到五楼"), &old));
        let change = one.change.unwrap();
        assert_eq!(change.superseded, takes, "{keep:?}");
        let Then::Insert(insert) = change.then else {
            panic!("{keep:?}: written");
        };
        assert_eq!(insert.source, keep.source());
        assert_eq!(change.mark, !keep.for_good());
    }
}

/// Said already, it is not written twice: a short note not taken of what
/// she knows anywhere, what is kept for good not kept twice there; the
/// notes that say it go for it.
#[test]
fn what_is_held_already_is_not_written_again() {
    let rows = [
        held("n", "养了一只猫", "chat_note"),
        held("g", "养了一只猫", "chat"),
    ];
    let one = apply_one(&rows, &[], &told(Keep::Lasting, Some("养了一只猫"), &[]));
    let change = one.change.unwrap();
    assert_eq!(change.settled, ["n"]);
    assert_eq!(
        change.then,
        Then::Held {
            by: "g".into(),
            held_to: false
        }
    );
    assert!(!change.applied && !change.mark);
    // Only a note says it: kept for good, and the note points at it.
    let one = apply_one(
        &rows[..1],
        &[],
        &told(Keep::Lasting, Some("养了一只猫"), &[]),
    );
    let change = one.change.unwrap();
    assert_eq!(change.settled, ["n"]);
    assert!(matches!(change.then, Then::Insert(_)) && change.applied);
    // As a note, the note will do.
    let one = apply_one(&rows[..1], &[], &told(Keep::Note, Some("养了一只猫"), &[]));
    assert!(matches!(one.change.unwrap().then, Then::Held { by, .. } if by == "n"));
}

/// What they asked her not to keep: taken back with nothing told, it waits
/// for a second look and nothing else goes; narrowed, it goes at once;
/// asked again, it is held to. It is found wherever it was asked.
#[test]
fn what_they_asked_waits_for_a_second_look() {
    let asked = [held("a", "以后不要记房东的事", "asked")];
    let old = words(&["以后不要记房东的事"]);
    let one = apply_one(&[], &asked, &told(Keep::Lasting, None, &old));
    assert_eq!(one.hold_asked, ["a"]);
    assert_eq!(one.change, None);
    let one = apply_one(
        &asked,
        &asked,
        &told(Keep::Asked, Some("以后不要记吵架"), &old),
    );
    assert!(one.hold_asked.is_empty());
    let change = one.change.unwrap();
    assert_eq!(change.superseded, ["a"], "once, though told of twice");
    assert!(matches!(
        change.then,
        Then::Insert(Insert {
            importance: 1.0,
            heard_by: HeardBy::NoOne,
            ..
        })
    ));
    let one = apply_one(&[], &asked, &told(Keep::Asked, Some(&old[0]), &[]));
    let held_to = matches!(one.change.unwrap().then, Then::Held { held_to: true, .. });
    assert!(held_to);
}

/// Taken back plainly, it waits for a second look; beside a new fact kept
/// as a note it is only corrected. What is not there changes nothing.
#[test]
fn only_taken_back_it_is_held_for_a_second_look() {
    let note = [held("n", "周末搬家", "chat_note")];
    let old = words(&["周末搬家", "没有这条"]);
    for (keep, hold) in [(Keep::Note, false), (Keep::LetGo, true)] {
        let change = apply_one(&note, &[], &told(keep, None, &old)).change;
        assert_eq!(change.unwrap().then, Then::LetGo { hold });
    }
    let none = apply_one(&note, &[], &told(Keep::Note, None, &old[1..]));
    assert_eq!((none.hold_asked.len(), none.change), (0, None));
    // The fact it tells is kept though what it names is gone.
    let told = told(Keep::Lasting, Some("下周搬家"), &old[1..]);
    let change = apply_one(&note, &[], &told).change.unwrap();
    assert!(change.superseded.is_empty() && change.applied);
}

/// The notes a fact was put together from go for it, by which they are.
#[test]
fn the_notes_it_was_put_together_from_go_for_it() {
    let rows = [
        held("1", "养了猫", "chat_note"),
        held("2", "猫叫年糕", "chat_note"),
        held("3", "在学吉他", "chat_note"),
    ];
    let from = words(&["1", "2"]);
    let mut one = told(Keep::Lasting, Some("养了一只叫年糕的猫"), &[]);
    one.settling = &from;
    assert_eq!(apply_one(&rows, &[], &one).change.unwrap().settled, from);
    one.keep = Keep::Note;
    let change = apply_one(&rows, &[], &one).change.unwrap();
    assert!(change.settled.is_empty(), "a note keeps nothing for good");
}

/// What she said of herself, and what they put her onto, once; what she
/// told them, each time.
#[test]
fn what_is_hers_is_written_once() {
    let has = words(&["在追一部剧"]);
    assert_eq!(apply_hers(&has, Hers::OfHerself("在追一部剧")), None);
    assert_eq!(apply_hers(&has, Hers::PutOnto("在追一部剧")), None);
    let written = |one| {
        let insert: Insert = apply_hers(&has, one).expect("written");
        (insert.source, insert.heard_by)
    };
    let said = written(Hers::Said("在追一部剧"));
    assert_eq!(said, ("said", HeardBy::Here));
    let of_herself = written(Hers::OfHerself("喜欢雨天"));
    assert_eq!(of_herself, ("self_said", HeardBy::AsOwnSaid));
    assert_eq!(written(Hers::PutOnto("一首歌")), ("heard", HeardBy::Own));
}
