//! The lines of a pass: which are gone over now, and how she is shown them.

use myriad_merope::chat_remember::words_of;
use myriad_merope::settle_raw::{self as raw, Who, stretch};

use super::super::queue::At;
use super::{Line, Message, Moment, ReadLine};

/// As they are told apart ([`stretch`]).
pub(super) fn spoken(lines: &[Line]) -> Vec<stretch::Spoken<'_>> {
    lines
        .iter()
        .map(|line| stretch::Spoken {
            message: &line.message,
            theirs: line.theirs,
            text: &line.text,
            at: line.at.0,
            gone: line.gone,
            passed: &line.passed,
        })
        .collect()
}

/// Of `lines` (oldest first), those up to `last`'s and what she said after
/// it, until their next line not gone over: what came after is the next
/// stretch's. A line too short to be one of a stretch ('对') begins none: it
/// is of this.
pub(super) fn up_to(mut lines: Vec<Line>, last: At) -> Vec<Line> {
    let said: Vec<stretch::Said> = lines
        .iter()
        .map(|line| stretch::Said {
            at: line.at.0,
            theirs: line.theirs,
            gone: line.gone,
            enough: words_of(&line.text).is_some(),
        })
        .collect();
    lines.truncate(stretch::up_to(&said, last));
    lines
}

/// `lines`, each part of a long one a line of its own of the same message,
/// so a pass may end within it; of the one gone over in part, the parts that
/// were are gone.
pub(super) fn by_part(lines: &[Line], partway: Option<(&str, usize)>) -> Vec<Line> {
    stretch::by_part(&spoken(lines), partway)
        .into_iter()
        .map(|part| {
            let line = &lines[part.line];
            Line {
                message: line.message.clone(),
                theirs: line.theirs,
                text: part.text.to_string(),
                at: line.at,
                gone: part.gone,
                in_game: line.in_game,
                passed: part.passed,
            }
        })
        .collect()
}

/// Of `lines`, read now: each is gone over once.
pub(super) fn read_of(lines: &[Line]) -> Vec<ReadLine> {
    let mut read: Vec<ReadLine> = (lines.iter())
        .map(|line| ReadLine {
            at: line.at,
            message: line.message.clone(),
        })
        .collect();
    read.dedup();
    read
}

/// What of it is theirs, or hers: all of it, but for what they passed on.
pub(super) fn own_words(line: &Line) -> String {
    if line.passed.is_empty() {
        return line.text.clone();
    }
    raw::own_words(&line.text, &line.passed)
}

/// The messages this pass begins to go over, each with the whole of what it
/// says in `stretch`: what is gone over now or was before in a pass that
/// ended within it (`begun`) is not given again. Of theirs, only their own
/// words: one all of which they passed on is not given.
pub(super) fn messages(this: &[Line], stretch: &[Line], begun: Option<&str>) -> Vec<Message> {
    let mut messages: Vec<Message> = Vec::new();
    let mut seen: Vec<&str> = begun.into_iter().collect();
    for line in this.iter().filter(|line| !line.gone) {
        if seen.contains(&line.message.as_str()) {
            continue;
        }
        let of: Vec<&Line> = (stretch.iter())
            .filter(|part| part.message == line.message)
            .collect();
        let whole = if of.iter().all(|part| part.passed.is_empty()) {
            of.iter().map(|part| part.text.as_str()).collect()
        } else {
            let own = of.iter().map(|part| own_words(part));
            own.filter(|own| !own.is_empty())
                .collect::<Vec<_>>()
                .join("\n")
        };
        if whole.is_empty() && of.iter().any(|part| !part.passed.is_empty()) {
            continue;
        }
        seen.push(&line.message);
        messages.push(Message {
            message: line.message.clone(),
            theirs: line.theirs,
            text: whole,
            at: line.at,
        });
    }
    messages
}

/// `lines` as a pass is shown them, a long one part by part, and what they
/// passed on in one apart from their own words beside it: the parts, and of
/// each its line's place. `at` is when each line was said, as she is shown
/// it.
pub(super) fn in_parts<'a>(
    lines: &'a [Line],
    at: &'a [String],
) -> (Vec<raw::Line<'a>>, Vec<usize>) {
    let mut parts = Vec::new();
    let mut of = Vec::new();
    for (index, (line, at)) in lines.iter().zip(at).enumerate() {
        for (passed, said) in raw::passed_parts(&line.text, &line.passed) {
            if !line.passed.is_empty() && said.trim().is_empty() {
                continue;
            }
            for text in raw::line_parts(said) {
                parts.push(raw::Line {
                    who: match (line.theirs, passed) {
                        (false, _) => Who::You,
                        (true, false) => Who::Them,
                        (true, true) => Who::Passed,
                    },
                    text,
                    in_game: line.in_game,
                    before: line.gone,
                    at: Some(at),
                    message: Some(&line.message),
                });
                of.push(index);
            }
        }
    }
    (parts, of)
}

/// When each of `lines` was said.
pub(super) fn times(lines: &[Line]) -> Vec<Moment> {
    lines.iter().map(|line| line.at).collect()
}
