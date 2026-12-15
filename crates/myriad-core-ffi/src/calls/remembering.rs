//! Scrolling back through the chat (`myriad_merope::remembering`): the
//! pieces a search looks for, how much of a text a query names, the part of
//! a long message worth showing, the section saying what she found, and
//! whether their words reach back or ask about her. The site calls the
//! crate; a platform keeps no copy of these rules or word lists.

use myriad_merope::remembering::{self, Who};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{quiet_input, text};
use crate::Failure;

/// `{text}` → `{pieces}`: the pieces a search looks for in `text`
/// (`remembering::pieces`), each once, in byte order.
pub(super) fn pieces(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        text: String,
    }
    let req: In = quiet_input(raw)?;
    let mut pieces: Vec<String> = remembering::pieces(&req.text).into_iter().collect();
    pieces.sort();
    Ok(json!({ "pieces": pieces }))
}

/// `{query, texts}` → `{overlap}`: how many pieces of `query` each of
/// `texts` has (`remembering::overlap`), in order.
pub(super) fn overlap(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        query: String,
        texts: Vec<String>,
    }
    let req: In = quiet_input(raw)?;
    let asked = remembering::pieces(&req.query);
    let overlap: Vec<usize> = req
        .texts
        .iter()
        .map(|text| asked.intersection(&remembering::pieces(text)).count())
        .collect();
    Ok(json!({ "overlap": overlap }))
}

/// `{message, query, maxChars}` → `{text}`: the part of `message` worth
/// showing for `query` (`remembering::excerpt`); empty for a message with
/// no line that says anything.
pub(super) fn excerpt(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct In {
        message: String,
        query: String,
        max_chars: usize,
    }
    let req: In = quiet_input(raw)?;
    Ok(text(Some(remembering::excerpt(
        &req.message,
        &req.query,
        req.max_chars,
    ))))
}

/// `{found: [{date, who, text}], group}` → `{text}`: what she found
/// scrolling back, as a section (`remembering::looked_back_section`, in a
/// group `looked_back_in_group_section`); `null` with nothing found. `who`
/// is `you` (her own words), `they`, or `day` (what a day she turned to was
/// about).
pub(super) fn looked_back_section(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    enum WhoIn {
        You,
        They,
        Day,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Found {
        date: String,
        who: WhoIn,
        text: String,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        found: Vec<Found>,
        group: bool,
    }
    let req: In = quiet_input(raw)?;
    let found: Vec<(String, Who, String)> = req
        .found
        .into_iter()
        .map(|found| {
            let who = match found.who {
                WhoIn::You => Who::You,
                WhoIn::They => Who::They,
                WhoIn::Day => Who::TheDay,
            };
            (found.date, who, found.text)
        })
        .collect();
    Ok(text(if req.group {
        remembering::looked_back_in_group_section(&found)
    } else {
        remembering::looked_back_section(&found)
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Message {
    message: String,
}

/// `{message}` → `{reachesBack}`: whether `message` asks back to something
/// before (`remembering::reaches_back`), so she stops to recall.
pub(super) fn reaches_back(raw: &[u8]) -> Result<Value, Failure> {
    let req: Message = quiet_input(raw)?;
    Ok(json!({ "reachesBack": remembering::reaches_back(&req.message) }))
}

/// `{message}` → `{aboutHer}`: whether `message` asks about her
/// (`remembering::about_her`), so her own life comes to mind.
pub(super) fn about_her(raw: &[u8]) -> Result<Value, Failure> {
    let req: Message = quiet_input(raw)?;
    Ok(json!({ "aboutHer": remembering::about_her(&req.message) }))
}
