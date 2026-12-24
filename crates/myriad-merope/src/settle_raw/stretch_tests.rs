use super::*;
use crate::settle_raw::{PART_CHARS, PASS_CHARS, THEIRS_PER_PASS};

/// `seconds` into the talk.
fn at(seconds: i64) -> DateTime<FixedOffset> {
    DateTime::from_timestamp(1_790_000_000 + seconds, 0)
        .unwrap()
        .fixed_offset()
}

fn said(seconds: i64, theirs: bool) -> Said {
    Said {
        at: at(seconds),
        theirs,
        gone: false,
        enough: true,
    }
}

fn line<'a>(message: &'a str, theirs: bool, text: &'a str, seconds: i64) -> Spoken<'a> {
    Spoken {
        message,
        theirs,
        text,
        at: at(seconds),
        gone: false,
        passed: &[],
    }
}

/// `parts` as lines of their own, each of the line it is a part of.
fn as_lines<'a>(lines: &[Spoken<'a>], parts: &'a [Part<'a>]) -> Vec<Spoken<'a>> {
    parts
        .iter()
        .map(|part| Spoken {
            text: part.text,
            gone: part.gone,
            passed: &part.passed,
            ..lines[part.line]
        })
        .collect()
}

#[test]
fn a_stretch_looks_a_little_back_for_lines_written_late() {
    // None known of: a little before where it begins.
    assert_eq!(looks_from(&[], at(600)), at(480));
    // A little before the last gone over, whatever order they are kept in.
    assert_eq!(looks_from(&[at(590), at(580)], at(600)), at(470));
    // Never after where it begins.
    assert_eq!(looks_from(&[at(900)], at(600)), at(600));
    assert_eq!(looks_from(&[at(720)], at(600)), at(600));
}

#[test]
fn what_was_read_is_kept_once_and_only_lately() {
    let read = |seconds, message| ReadLine {
        at: at(seconds),
        message,
    };
    let had = [read(0, "a"), read(100, "b")];
    // "b" again is kept once; "a" is out of the slack of the last.
    assert_eq!(read_with(&had, &[read(100, "b"), read(121, "c")]), [1, 3]);
    // Just within it stays.
    assert_eq!(read_with(&had, &[read(120, "c")]), [0, 1, 2]);
    // In the order they were said, one written late among them.
    assert_eq!(read_with(&had, &[read(50, "late")]), [0, 2, 1]);
    // Twice in one pass: once.
    assert_eq!(read_with(&[], &[read(1, "a"), read(1, "a")]), [0]);
    assert!(read_with(&[], &[]).is_empty());
}

#[test]
fn a_stretch_ends_before_their_next_line_that_begins_one() {
    let lines = [
        said(0, true),
        said(1, false),
        said(60, true),
        said(61, false),
    ];
    // Up to her answer, not to the line itself.
    assert_eq!(up_to(&lines, at(0)), 2);
    assert_eq!(up_to(&lines, at(60)), 4);
    // Too short to begin one, or gone over: of this one.
    let mut short = lines;
    short[2].enough = false;
    assert_eq!(up_to(&short, at(0)), 4);
    let mut gone = lines;
    gone[2].gone = true;
    assert_eq!(up_to(&gone, at(0)), 4);
}

#[test]
fn a_stretch_read_full_goes_on_after_its_last_line() {
    assert_eq!(reads(0), 80);
    assert_eq!(reads(7), 87);
    let next = at(5) + Duration::microseconds(1);
    assert_eq!(more_after(true, false, Some(at(5))), Some(next));
    assert_eq!(more_after(true, true, Some(at(5))), None);
    assert_eq!(more_after(false, false, Some(at(5))), None);
    assert_eq!(more_after(true, false, None), None);
}

#[test]
fn a_pass_shows_two_lines_before_and_counts_only_what_is_theirs() {
    let texts: Vec<String> = (0..30).map(|n| format!("第{n}句话")).collect();
    let mut lines: Vec<Spoken> = texts
        .iter()
        .enumerate()
        .map(|(n, text)| line("m", n % 2 == 0, text, n as i64))
        .collect();
    assert_eq!(this_pass(&lines), 0..2 * THEIRS_PER_PASS);
    for gone in &mut lines[..3] {
        gone.gone = true;
    }
    assert_eq!(this_pass(&lines), 1..28);
    // One all of which they passed on is not counted.
    let whole = 0..texts[6].len();
    lines[6].passed = std::slice::from_ref(&whole);
    assert_eq!(this_pass(&lines), 1..30);
    // Nothing left to go over: the last two, as context.
    for gone in &mut lines {
        gone.gone = true;
    }
    assert_eq!(this_pass(&lines), 28..30);
    assert_eq!(this_pass(&[]), 0..0);
}

#[test]
fn what_they_passed_on_is_where_it_was_in_each_part() {
    let typed = "你看这个。".repeat(250);
    let text = format!("{typed}{}", "转来的话。".repeat(100));
    let passed = [3..6, typed.len()..text.len()];
    let whole = [Spoken {
        passed: &passed,
        ..line("m", true, &text, 0)
    }];
    let parts = by_part(&whole, None);
    assert!(parts.len() > 1);
    let on: Vec<&str> = parts
        .iter()
        .flat_map(|part| part.passed.iter().map(|range| &part.text[range.clone()]))
        .collect();
    assert_eq!(on[0], "看");
    assert_eq!(on[1..].concat(), text[typed.len()..]);
    let joined: String = parts.iter().map(|part| part.text).collect();
    assert_eq!(joined, text);
}

/// A pass ends within a long message, and the next goes on from there: every
/// part is gone over once, and the count is always from the message's first.
#[test]
fn a_long_message_is_gone_over_pass_by_pass_each_part_once() {
    let long = "说来话长，这是其中一句。".repeat(3 * PASS_CHARS / 12);
    let lines = [
        line("1", true, "先说一件小事", 0),
        line("2", true, &long, 1),
        line("3", false, "嗯，我听着", 2),
    ];
    let count = line_parts(&long).len();
    assert!(count > 2 * PASS_CHARS / PART_CHARS);
    let mut partway: Option<(&str, usize)> = None;
    let mut over: Vec<usize> = Vec::new();
    let mut passes = 0;
    loop {
        passes += 1;
        assert!(passes < 20);
        // Read again from where the pass ended: the long message, whole, and
        // what was read before it is gone.
        let mut read = lines;
        read[0].gone = passes > 1;
        let parts = by_part(&read, partway);
        let shown = as_lines(&read, &parts);
        let pass = this_pass(&shown);
        over.extend(pass.clone().filter(|index| !shown[*index].gone));
        let left = left_after(&shown, pass.end, None);
        if left.rest.is_none() {
            assert_eq!(left.partway, None);
            break;
        }
        // The next begins with the same message, so it is read again.
        assert_eq!(left.rest, Some(at(1)));
        let (message, done) = left.partway.unwrap();
        assert_eq!((message, done), ("2", pass.end - 1));
        assert!(partway.is_none_or(|(_, before)| before < done));
        partway = Some(("2", done));
    }
    assert!(passes >= 3);
    assert_eq!(over, (0..count + 2).collect::<Vec<_>>());
}

#[test]
fn a_pass_ending_between_messages_leaves_none_partway() {
    let lines = [
        line("1", true, "一", 0),
        line("2", true, "二", 1),
        line("3", true, "三", 2),
    ];
    let more = Some(at(9));
    let left = left_after(&lines, 2, more);
    assert_eq!((left.rest, left.partway), (Some(at(2)), None));
    // To the end: what was not read yet is next.
    assert_eq!(left_after(&lines, 3, more).rest, more);
    assert_eq!(left_after(&lines, 3, None), Left::default());
}
