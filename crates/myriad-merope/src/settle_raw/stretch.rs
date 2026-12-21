//! Which lines of a private talk are gone over now, and where the next pass
//! goes on: where a stretch looks for its lines from, where it ends, what one
//! pass of it shows, and what is left of it. The host reads the lines (oldest
//! first) and keeps the places; nothing here asks a model, reads a clock or
//! knows how a host keeps a talk. A message is known by the host's own id for
//! it, as text.
//!
//! In the order a host does it: [`looks_from`], read the lines from there (at
//! most [`reads`]), [`up_to`] and [`more_after`], [`by_part`], [`this_pass`],
//! [`left_after`], and [`read_with`], kept together with what the pass wrote.
//! With no line of theirs left to go over there is no pass, but when
//! [`more_after`] says where to read on from, the lines read (those before
//! [`up_to`]) go in with [`read_with`] all the same, and no message is left
//! partway: without them the next stretch reads the same lines again.

use std::ops::Range;

use chrono::{DateTime, Duration, FixedOffset};

use super::{BEFORE_SHOWN, Line, Who, line_parts, own_words, pass_end};

/// How far back from the last line gone over a stretch looks for lines
/// written late, in seconds.
pub const READ_SLACK_SECS: i64 = 120;
/// Lines of a stretch read at once, at most, beside those read already.
pub const READ_AT_ONCE: usize = 80;

/// One line of a talk, or a part of a long one ([`by_part`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spoken<'a> {
    /// Its message, as the host knows it.
    pub message: &'a str,
    pub theirs: bool,
    pub text: &'a str,
    pub at: DateTime<FixedOffset>,
    /// Already gone over, or none of hers to keep here: context only.
    pub gone: bool,
    /// Where in `text` (bytes) the words they passed on are, not their own.
    pub passed: &'a [Range<usize>],
}

impl Spoken<'_> {
    /// Whether all of it is words they passed on: none of it is theirs.
    fn all_passed(&self) -> bool {
        !self.passed.is_empty() && own_words(self.text, self.passed).is_empty()
    }
}

/// A line as [`up_to`] weighs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Said {
    pub at: DateTime<FixedOffset>,
    pub theirs: bool,
    pub gone: bool,
    /// Whether there is enough in it to begin a stretch, as the host judges
    /// it for its queue ('对' begins none).
    pub enough: bool,
}

/// A line gone over: when it was said, and its message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadLine<'a> {
    pub at: DateTime<FixedOffset>,
    pub message: &'a str,
}

/// A part of a line ([`line_parts`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part<'a> {
    /// The index of the line it is of.
    pub line: usize,
    pub text: &'a str,
    pub gone: bool,
    /// Where in this part the words they passed on are.
    pub passed: Vec<Range<usize>>,
}

/// What a pass leaves of its stretch.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Left<'a> {
    /// Where the next pass begins; none, the stretch is gone over.
    pub rest: Option<DateTime<FixedOffset>>,
    /// The message the pass ended within, and how many of its parts are gone
    /// over by now, counted from its first.
    pub partway: Option<(&'a str, usize)>,
}

/// Where a stretch from `from` looks for lines from, `read` being when each
/// line gone over lately was said: a little before the last of them, for
/// lines written late; a little before `from` with none known of, for what
/// was noted as said after its message was kept. Never after `from`.
pub fn looks_from(
    read: &[DateTime<FixedOffset>],
    from: DateTime<FixedOffset>,
) -> DateTime<FixedOffset> {
    let before = |at: DateTime<FixedOffset>| {
        at.checked_sub_signed(Duration::seconds(READ_SLACK_SECS))
            .unwrap_or(at)
    };
    read.iter()
        .copied()
        .max()
        .map_or(before(from), |to| before(to).min(from))
}

/// How many lines a stretch is read at once, `read` of those there being
/// gone over already: they do not crowd out the ones that are not.
pub fn reads(read: usize) -> usize {
    READ_AT_ONCE + read
}

/// `had` with the lines a pass went over now (`now`) read too: which are
/// kept, as indexes into `had` followed by `now`, in the order they were
/// said (those of one moment as given). One read already is kept once, and
/// only those within [`READ_SLACK_SECS`] of the last.
pub fn read_with(had: &[ReadLine], now: &[ReadLine]) -> Vec<usize> {
    let line = |index: usize| had.get(index).unwrap_or_else(|| &now[index - had.len()]);
    let mut kept: Vec<usize> = (0..had.len()).collect();
    for (index, read) in now.iter().enumerate() {
        if !kept.iter().any(|one| line(*one).message == read.message) {
            kept.push(had.len() + index);
        }
    }
    if let Some(from) = (kept.iter().map(|index| line(*index).at).max())
        .and_then(|to| to.checked_sub_signed(Duration::seconds(READ_SLACK_SECS)))
    {
        kept.retain(|index| line(*index).at >= from);
    }
    kept.sort_by_key(|index| line(*index).at);
    kept
}

/// Of a talk's `lines`, how many are of the stretch that ends with what was
/// said at `last`: up to that and what she said after it, until their next
/// line not gone over with enough in it to begin the next.
pub fn up_to(lines: &[Said], last: DateTime<FixedOffset>) -> usize {
    lines
        .iter()
        .position(|line| line.theirs && !line.gone && line.at > last && line.enough)
        .unwrap_or(lines.len())
}

/// Where the lines not read yet begin: `full`, as many were read as are read
/// at once ([`reads`]), the last of them said at `last`, and the stretch does
/// not end among them (`ended`, [`up_to`]). None otherwise.
pub fn more_after(
    full: bool,
    ended: bool,
    last: Option<DateTime<FixedOffset>>,
) -> Option<DateTime<FixedOffset>> {
    (full && !ended)
        .then_some(last)
        .flatten()
        .and_then(|at| at.checked_add_signed(Duration::microseconds(1)))
}

/// `lines`, each part of a long one ([`line_parts`]) on its own, so a pass
/// may end within it; of the message a pass ended within (`partway`, and how
/// many of its parts were gone over), those parts are gone.
pub fn by_part<'a>(lines: &[Spoken<'a>], partway: Option<(&str, usize)>) -> Vec<Part<'a>> {
    let mut parts = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        // Where the part begins in the line, so what they passed on is where
        // it was in it.
        let mut from = 0;
        for (nth, text) in line_parts(line.text).into_iter().enumerate() {
            let to = from + text.len();
            let done = partway.is_some_and(|(id, done)| line.message == id && nth < done);
            parts.push(Part {
                line: index,
                text,
                gone: line.gone || done,
                passed: (line.passed.iter())
                    .filter(|range| range.start < to && range.end > from)
                    .map(|range| range.start.max(from) - from..range.end.min(to) - from)
                    .collect(),
            });
            from = to;
        }
    }
    parts
}

/// Of a stretch's `lines` ([`by_part`]), what this pass shows: from at most
/// [`BEFORE_SHOWN`] before the first not gone over, up to where the pass ends
/// ([`pass_end`]; one all of which they passed on is not theirs to count).
pub fn this_pass(lines: &[Spoken]) -> Range<usize> {
    let first = lines
        .iter()
        .position(|line| !line.gone)
        .unwrap_or(lines.len());
    let start = first.saturating_sub(BEFORE_SHOWN);
    let shown: Vec<Line> = lines[start..]
        .iter()
        .map(|line| Line {
            who: match (line.theirs, line.theirs && line.all_passed()) {
                (false, _) => Who::You,
                (true, false) => Who::Them,
                (true, true) => Who::Passed,
            },
            text: line.text,
            in_game: false,
            before: line.gone,
            at: None,
            message: None,
        })
        .collect();
    start..start + pass_end(&shown)
}

/// What a pass that ends before `lines[end]` leaves: the next begins with
/// that line, or, all of them gone over, with the lines not read yet
/// (`more`, [`more_after`]).
pub fn left_after<'a>(
    lines: &[Spoken<'a>],
    end: usize,
    more: Option<DateTime<FixedOffset>>,
) -> Left<'a> {
    let next = lines.get(end);
    let last = end.checked_sub(1).and_then(|last| lines.get(last));
    // Ending within a long message: its parts up to there are gone over.
    let partway = match (last, next) {
        (Some(last), Some(next)) if last.message == next.message => Some((
            last.message,
            lines[..end]
                .iter()
                .filter(|line| line.message == last.message)
                .count(),
        )),
        _ => None,
    };
    Left {
        rest: next.map(|line| line.at).or(more),
        partway,
    }
}

#[cfg(test)]
#[path = "stretch_tests.rs"]
mod tests;
