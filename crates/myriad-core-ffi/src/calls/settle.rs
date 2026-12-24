//! Which lines of a private talk are gone over now, and where the next pass
//! goes on (`myriad_merope::settle_raw::stretch`). What comes in is what
//! people said, so a refusal quotes none of it.

use std::ops::Range;

use chrono::{DateTime, FixedOffset};
use myriad_merope::settle_raw::{
    BEFORE_SHOWN,
    stretch::{self, ReadLine, Said, Spoken},
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{at, opt_at, quiet_input};
use crate::Failure;

fn moment(micros: i64) -> Result<DateTime<FixedOffset>, Failure> {
    at(micros).map(|at| at.fixed_offset())
}

/// A line gone over, as `settle.looks_from` and `settle.read_with` take it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadIn {
    at: i64,
    message: String,
}

/// `{read?: [{at, message}], from}` → `{at, before, atMost}`: where a stretch
/// looks for its lines from (`stretch::looks_from`), how many before that are
/// shown as what came before it (`BEFORE_SHOWN`), and how many are read from
/// there on at once (`stretch::reads`).
pub(super) fn looks_from(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        #[serde(default)]
        read: Vec<ReadIn>,
        from: i64,
    }
    let req: In = quiet_input(raw)?;
    let read = req
        .read
        .iter()
        .map(|line| moment(line.at))
        .collect::<Result<Vec<_>, Failure>>()?;
    let from = stretch::looks_from(&read, moment(req.from)?);
    Ok(json!({
        "at": from.timestamp_micros(),
        "before": BEFORE_SHOWN,
        "atMost": stretch::reads(read.len()),
    }))
}

/// `{had?: [{at, message}], read: [{at, message}]}` → `{read: [{at,
/// message}]}`: `stretch::read_with`.
pub(super) fn read_with(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        #[serde(default)]
        had: Vec<ReadIn>,
        read: Vec<ReadIn>,
    }
    fn lines(read: &[ReadIn]) -> Result<Vec<ReadLine<'_>>, Failure> {
        read.iter()
            .map(|line| {
                Ok(ReadLine {
                    at: moment(line.at)?,
                    message: &line.message,
                })
            })
            .collect()
    }
    let req: In = quiet_input(raw)?;
    let kept = stretch::read_with(&lines(&req.had)?, &lines(&req.read)?);
    let all: Vec<&ReadIn> = req.had.iter().chain(&req.read).collect();
    let read: Vec<Value> = kept
        .into_iter()
        .map(|index| json!({ "at": all[index].at, "message": all[index].message }))
        .collect();
    Ok(json!({ "read": read }))
}

/// `{lines: [{at, theirs, gone?, enough}], last, full?}` → `{end, more?}`:
/// `stretch::up_to`, and with `full` where the lines not read yet begin
/// (`stretch::more_after`).
pub(super) fn up_to(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct SaidIn {
        at: i64,
        theirs: bool,
        #[serde(default)]
        gone: bool,
        enough: bool,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        lines: Vec<SaidIn>,
        last: i64,
        #[serde(default)]
        full: bool,
    }
    let req: In = quiet_input(raw)?;
    let lines = req
        .lines
        .iter()
        .map(|line| {
            Ok(Said {
                at: moment(line.at)?,
                theirs: line.theirs,
                gone: line.gone,
                enough: line.enough,
            })
        })
        .collect::<Result<Vec<_>, Failure>>()?;
    let end = stretch::up_to(&lines, moment(req.last)?);
    let mut out = json!({ "end": end });
    let last = lines.last().map(|line| line.at);
    if let Some(more) = stretch::more_after(req.full, end < lines.len(), last) {
        out["more"] = json!(more.timestamp_micros());
    }
    Ok(out)
}

/// Where in a line the words they passed on are, in bytes of UTF-8, as
/// `segment.line` has them (`passed`).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PassedIn {
    start: usize,
    end: usize,
}

/// A line of the talk, or a part of one, as `settle.by_part` and
/// `settle.pass` take it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LineIn {
    message: String,
    theirs: bool,
    text: String,
    at: i64,
    #[serde(default)]
    gone: bool,
    #[serde(default)]
    passed: Vec<PassedIn>,
}

/// The message a pass ended within, and how many of its parts are gone over.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PartwayIn {
    message: String,
    parts: usize,
}

fn passed(lines: &[LineIn]) -> Vec<Vec<Range<usize>>> {
    let ranges = |line: &LineIn| line.passed.iter().map(|one| one.start..one.end).collect();
    lines.iter().map(ranges).collect()
}

fn spoken<'a>(
    lines: &'a [LineIn],
    passed: &'a [Vec<Range<usize>>],
) -> Result<Vec<Spoken<'a>>, Failure> {
    lines
        .iter()
        .zip(passed)
        .map(|(line, passed)| {
            Ok(Spoken {
                message: &line.message,
                theirs: line.theirs,
                text: &line.text,
                at: moment(line.at)?,
                gone: line.gone,
                passed,
            })
        })
        .collect()
}

/// `{lines: [{message, theirs, text, at, gone?, passed?: [{start, end}]}],
/// partway?: {message, parts}}` → `{parts: [{line, text, gone, passed?}]}`:
/// `stretch::by_part`. `line` is the index of the line a part is of.
pub(super) fn by_part(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        lines: Vec<LineIn>,
        #[serde(default)]
        partway: Option<PartwayIn>,
    }
    let req: In = quiet_input(raw)?;
    let passed = passed(&req.lines);
    let partway = (req.partway.as_ref()).map(|partway| (partway.message.as_str(), partway.parts));
    let parts: Vec<Value> = stretch::by_part(&spoken(&req.lines, &passed)?, partway)
        .into_iter()
        .map(|part| {
            let mut out = json!({ "line": part.line, "text": part.text, "gone": part.gone });
            if !part.passed.is_empty() {
                out["passed"] = part
                    .passed
                    .iter()
                    .map(|range| json!({ "start": range.start, "end": range.end }))
                    .collect();
            }
            out
        })
        .collect();
    Ok(json!({ "parts": parts }))
}

/// `{lines: [as settle.by_part], more?}` → `{from, to, rest?, partway?:
/// {message, parts}}`: what this pass shows (`stretch::this_pass`, `to` not
/// of it) and what it leaves (`stretch::left_after`). `lines` are the parts
/// `settle.by_part` gave, each with its line's message, side and time;
/// `more` is what `settle.up_to` gave.
pub(super) fn pass(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        lines: Vec<LineIn>,
        #[serde(default)]
        more: Option<i64>,
    }
    let req: In = quiet_input(raw)?;
    let passed = passed(&req.lines);
    let lines = spoken(&req.lines, &passed)?;
    let more = opt_at(req.more)?.map(|at| at.fixed_offset());
    let pass = stretch::this_pass(&lines);
    let left = stretch::left_after(&lines, pass.end, more);
    let mut out = json!({ "from": pass.start, "to": pass.end });
    if let Some(rest) = left.rest {
        out["rest"] = json!(rest.timestamp_micros());
    }
    if let Some((message, parts)) = left.partway {
        out["partway"] = json!({ "message": message, "parts": parts });
    }
    Ok(out)
}
