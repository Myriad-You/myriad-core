//! What a turn brings of what she keeps: how near what is asked is to each
//! memory by meaning (`rank::cosine`), a turn's tries gathered, and what
//! comes to mind of her nodes (`myriad_memory::recall`). The host reads its
//! rows and ranks them; a platform keeps no copy of what is made of them.

use std::collections::{BTreeMap, HashMap, HashSet};

use base64::Engine as _;
use chrono::Datelike;
use myriad_agent_rules::memory::rank;
use myriad_memory::{
    recall::{self, Asked, Own, Recalled, Row, Tried, Turn},
    shown::{Held, Node, Shown},
};
use myriad_nodes::recall::Budget;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Nothing, Zone, at, input, on_zone, quiet_input};
use crate::Failure;

/// A vector as an end stores it: each `f32` as four bytes, low byte first,
/// the bytes as base64. Empty, or not a whole number of them, is no vector.
fn vector(encoded: &str) -> Result<Vec<f32>, Failure> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map_err(|_| Failure::BadInput("a vector is base64".into()))?;
    if bytes.len() % 4 != 0 {
        return Err(Failure::BadInput(
            "a vector is four bytes to a number".into(),
        ));
    }
    Ok(bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| f32::from_le_bytes(*word))
        .collect())
}

/// `{left, right: [..]}` → `{cosine: [..]}`: the cosine of the angle
/// between `left` and each of `right`, in order (`rank::cosine`): 0 for two
/// that cannot be compared (not the same length, either empty, either all
/// zero), and for one holding a number that is none (not finite), which
/// JSON has no word for. Vectors are bytes, not JSON numbers: a turn
/// compares what is asked with every memory she keeps of them.
pub(super) fn cosine(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        left: String,
        right: Vec<String>,
    }
    let req: In = quiet_input(raw)?;
    let left = vector(&req.left)?;
    let cosine = req
        .right
        .iter()
        .map(|right| {
            let near = rank::cosine(&left, &vector(right)?);
            Ok(if near.is_finite() { near } else { 0.0 })
        })
        .collect::<Result<Vec<f64>, Failure>>()?;
    Ok(json!({ "cosine": cosine }))
}

/// `{content, source, speaker, evidence?, at, now, zone}` → `{text}`: one
/// memory row as a line for her (`recall::known::as_known`), dated the day
/// of `at` (microseconds, when she came to know it) in `zone` (an IANA name
/// or `±HH:MM`), the year left out when it is the year of `now` there. An
/// empty `text` is no line: what is left of the words is nothing. What
/// comes in is what people said, so a refusal quotes none of it.
pub(super) fn as_known(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        content: String,
        source: String,
        speaker: String,
        #[serde(default)]
        evidence: Option<String>,
        at: i64,
        now: i64,
        zone: String,
    }
    let req: In = quiet_input(raw)?;
    let learned_at = at(req.at)?;
    let now = at(req.now)?;
    let zone = Zone::parse(&req.zone)?;
    let (learned, year) = on_zone!(zone, |zone| (
        learned_at.with_timezone(&zone).date_naive(),
        now.with_timezone(&zone).year()
    ));
    Ok(json!({
        "text": recall::known::as_known(
            &req.content,
            learned,
            year,
            &req.source,
            &req.speaker,
            req.evidence.as_deref(),
        )
    }))
}

/// `{}` → `{picked, entries, aboutThem, together, resident, residentChars,
/// residentSuffixChars, standing, heard, ended, listed}`: how much a turn
/// brings of her nodes (`myriad_nodes::recall::Budget::default`, what
/// `recall.compose` goes by when given none), heard pieces at most
/// (`recall::HEARD`), ended things said of one node at most
/// (`since::MOST_ENDED`), and entries listed at most going through all of a
/// kind (`listing::LIMIT`).
pub(super) fn budget(raw: &[u8]) -> Result<Value, Failure> {
    let Nothing {} = input(raw)?;
    let mut out = serde_json::to_value(Budget::default())
        .map_err(|_| Failure::BadInput("budget does not serialize".into()))?;
    out["heard"] = json!(recall::HEARD);
    out["ended"] = json!(recall::since::MOST_ENDED);
    out["listed"] = json!(myriad_nodes::listing::LIMIT);
    Ok(out)
}

/// What the host's recall found, as `recall.gather` and `recall.compose`
/// take it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GatherIn {
    first: Recalled,
    #[serde(default)]
    cues: Vec<Tried>,
    thorough: bool,
    limit: usize,
}

fn recalled_json(recalled: &Recalled) -> Value {
    let said: BTreeMap<&String, &String> = recalled.said.iter().collect();
    json!({
        "named": recalled.named,
        "broughtToMind": recalled.brought_to_mind,
        "recent": recalled.recent,
        "ids": recalled.ids,
        "said": said,
    })
}

/// `{first: {named, broughtToMind, recent, ids, said}, cues: [{named,
/// recent, ids, said}], thorough, limit}` → `{named, broughtToMind, recent,
/// ids, said}`: what a turn trying their words (`first`) and each cue
/// recalls, shared out as `remembering.share` does, each line with the
/// memory it is (`recall::gather`). `ids` are `[line, id]` pairs, `said`
/// their words by line.
pub(super) fn gather(raw: &[u8]) -> Result<Value, Failure> {
    let req: GatherIn = quiet_input(raw)?;
    Ok(recalled_json(&recall::gather(
        req.first,
        req.cues,
        req.thorough,
        req.limit,
    )))
}

/// The words an ended item of 「现在」 stood in.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StoodIn {
    node: String,
    item: String,
    text: String,
}

/// The memories an item of 「现在」 rested on, or that showed it still
/// holding.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MemoriesIn {
    node: String,
    item: String,
    memories: Vec<String>,
}

fn by_item(all: Vec<MemoriesIn>) -> HashMap<(String, String), Vec<String>> {
    all.into_iter()
        .map(|one| ((one.node, one.item), one.memories))
        .collect()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ShownIn {
    nodes: Vec<Node>,
    #[serde(default)]
    held: HashMap<String, Held>,
    #[serde(default)]
    learned: HashMap<String, i64>,
    #[serde(default)]
    taken_back: HashSet<String>,
    #[serde(default)]
    stood: Vec<StoodIn>,
    #[serde(default)]
    grounds: Vec<MemoriesIn>,
    #[serde(default)]
    kept: Vec<MemoriesIn>,
    #[serde(default)]
    replaced: HashSet<String>,
}

fn heard_most() -> usize {
    recall::HEARD
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ComposeIn {
    shown: ShownIn,
    #[serde(default)]
    rows: HashMap<String, Row>,
    #[serde(default)]
    own: Own,
    private: bool,
    recalled: Recalled,
    #[serde(default)]
    asked: Option<Asked>,
    now: i64,
    zone: String,
    #[serde(default)]
    budget: Budget,
    #[serde(default = "heard_most")]
    heard_most: usize,
    #[serde(default)]
    query: Option<String>,
}

/// `{shown, rows, own, private, recalled, asked?, now, zone, budget?,
/// heardMost?, query?}` → `{named, heard, listed, picked, resident,
/// notAllHere, went}`: what comes to mind of her nodes this turn
/// (`recall::compose`; docs/SHARED_CORE.md has every field).
pub(super) fn compose(raw: &[u8]) -> Result<Value, Failure> {
    let req: ComposeIn = quiet_input(raw)?;
    at(req.now)?;
    let zone = Zone::parse(&req.zone)?;
    let shown = Shown {
        nodes: req.shown.nodes,
        held: req.shown.held,
        learned: req.shown.learned,
        taken_back: req.shown.taken_back,
        stood: req
            .shown
            .stood
            .into_iter()
            .map(|one| ((one.node, one.item), one.text))
            .collect(),
        grounds: by_item(req.shown.grounds),
        kept: by_item(req.shown.kept),
        replaced: req.shown.replaced,
    };
    let turn = Turn {
        shown: &shown,
        rows: &req.rows,
        own: &req.own,
        private: req.private,
        recalled: &req.recalled,
        asked: req.asked.as_ref(),
        now: req.now,
        zone_name: &req.zone,
        budget: req.budget,
        heard_most: req.heard_most,
        query: req.query.as_deref(),
    };
    let (recollection, went) = on_zone!(zone, |zone| recall::compose(&turn, &zone));
    let not_all_here: Vec<Value> = recollection
        .not_all_here
        .iter()
        .map(|(name, given, of)| json!({ "name": name, "given": given, "of": of }))
        .collect();
    Ok(json!({
        "named": recollection.named,
        "heard": recollection.heard,
        "listed": recollection.listed,
        "picked": recollection.picked,
        "resident": recollection.resident,
        "notAllHere": not_all_here,
        "went": went,
    }))
}
