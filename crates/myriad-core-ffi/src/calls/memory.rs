//! Recall's arithmetic (`myriad_agent_rules::memory`): BM25 over words and
//! concepts, a memory's strength, spreading activation, and the gap she
//! knows little about; who may hear a memory at all (`memory::audience`);
//! one memory between two ends and her log (`myriad_memory::ends`); and what
//! a chat line keeps (`myriad_merope::diary`).

use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, FixedOffset};
use myriad_agent_rules::{
    Concept,
    memory::{
        association,
        audience::{self, Audience},
        lexical, meaning, rank, recall, strength,
    },
};
use myriad_memory::ends;
use myriad_merope::diary;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{at, input, opt_at, quiet_input, text};
use crate::Failure;

/// A memory as recall reads it: its text and what it is about.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Memory {
    text: String,
    #[serde(default)]
    concepts: Vec<Concept>,
}

fn documents(memories: &[Memory]) -> Vec<lexical::Document<'_>> {
    memories
        .iter()
        .map(|memory| lexical::Document {
            text: &memory.text,
            concepts: &memory.concepts,
        })
        .collect()
}

/// `{learned, present}` → `{admits}`: whether a memory learned in front of
/// one audience may be said in front of another. An audience is
/// `{venue: "private", members}`, `{venue: "group", group, members}` or
/// `{venue: "own"}` (her own: no members, no group); members are the host's
/// ids as strings. Learned as her own, any audience admits it; an audience
/// of her own admits only what was her own.
pub(super) fn admits(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        learned: Audience<String>,
        present: Audience<String>,
    }
    let req: In = quiet_input(raw)?;
    Ok(json!({ "admits": audience::admits(&req.learned, &req.present) }))
}

/// `{present}` → `{audience}`: the audience what she said of herself in
/// front of `present` is kept in (`myriad_merope::own_said::kept_for`):
/// said in a group, her own (`{venue: "own"}`); said in private, that same
/// private audience.
pub(super) fn own_said_audience(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        present: Audience<String>,
    }
    let req: In = quiet_input(raw)?;
    Ok(json!({ "audience": myriad_merope::own_said::kept_for(&req.present) }))
}

pub(super) fn score_all(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        query: String,
        memories: Vec<Memory>,
    }
    let req: In = input(raw)?;
    let scores: Vec<Value> = lexical::score_all(&req.query, &documents(&req.memories))
        .into_iter()
        .map(|score| json!({ "value": score.value, "strong": score.strong }))
        .collect();
    Ok(json!({ "scores": scores }))
}

pub(super) fn overlap(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        a: String,
        b: String,
    }
    let req: In = input(raw)?;
    Ok(json!({ "overlap": lexical::overlap(&req.a, &req.b) }))
}

pub(super) fn gap_in(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        memories: Vec<Memory>,
        query: String,
    }
    let req: In = input(raw)?;
    let gap = recall::gap_in(&documents(&req.memories), &req.query);
    Ok(json!({ "gap": gap.map(|(name, known)| json!({ "name": name, "known": known })) }))
}

/// A UTC moment as the fixed-offset time recall's rules take.
fn fixed(micros: i64) -> Result<DateTime<FixedOffset>, Failure> {
    Ok(at(micros)?.fixed_offset())
}

pub(super) fn spread(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Node {
        #[serde(default)]
        concepts: Vec<Concept>,
        /// When it was learned.
        at: i64,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        seeds: Vec<f64>,
        nodes: Vec<Node>,
    }
    let req: In = input(raw)?;
    if req.seeds.len() != req.nodes.len() {
        return Err(Failure::BadInput(format!(
            "{} seeds for {} nodes",
            req.seeds.len(),
            req.nodes.len()
        )));
    }
    let nodes = req
        .nodes
        .iter()
        .map(|node| {
            Ok(association::Node {
                concepts: &node.concepts,
                at: fixed(node.at)?,
            })
        })
        .collect::<Result<Vec<_>, Failure>>()?;
    Ok(json!({ "activation": association::spread(&req.seeds, &nodes) }))
}

/// Mind-wandering over one person's memories (`recall::wander`): rows
/// newest first; `rolls` are the uniform numbers the walk draws, in order
/// (one for the start when nothing is primed, then one per step: give
/// `1 + recall::WANDER_STEPS`, four). Running out of rolls is `bad_input`.
pub(super) fn wander(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Row {
        content: String,
        #[serde(default)]
        concepts: Vec<Concept>,
        /// When it was learned.
        at: i64,
        /// What is still on her mind of it.
        #[serde(default)]
        primed: f64,
        /// When she last thought of it while wandering.
        #[serde(default, rename = "thoughtAt")]
        thought_at: Option<i64>,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        rows: Vec<Row>,
        now: i64,
        rolls: Vec<f64>,
    }
    let req: In = input(raw)?;
    let rows = req
        .rows
        .iter()
        .map(|row| {
            Ok(recall::Musing {
                content: &row.content,
                concepts: &row.concepts,
                at: fixed(row.at)?,
                primed: row.primed,
                thought_at: row.thought_at.map(fixed).transpose()?,
            })
        })
        .collect::<Result<Vec<_>, Failure>>()?;
    let mut rolls = req.rolls.iter().copied();
    let mut ran_out = false;
    let mut roll = || {
        rolls.next().unwrap_or_else(|| {
            ran_out = true;
            0.0
        })
    };
    let landed = recall::wander(&rows, fixed(req.now)?, &mut roll);
    if ran_out {
        return Err(Failure::BadInput(format!(
            "{} rolls ran out (give {})",
            req.rolls.len(),
            1 + recall::WANDER_STEPS
        )));
    }
    Ok(json!({
        "landed": landed.map(|landed| json!({
            "index": landed.index,
            "gap": landed.gap.map(|(name, known)| json!({ "name": name, "known": known })),
        })),
    }))
}

pub(super) fn base_level(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        uses: u32,
        lifetime: f64,
        since: f64,
    }
    let req: In = input(raw)?;
    Ok(json!({ "base": strength::base_level(req.uses, req.lifetime, req.since) }))
}

pub(super) fn readiness(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        base: f64,
    }
    let req: In = input(raw)?;
    Ok(json!({ "readiness": strength::readiness(req.base) }))
}

pub(super) fn of_row(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct In {
        created_at: i64,
        access_count: i32,
        #[serde(default)]
        last_accessed_at: Option<i64>,
        now: i64,
    }
    let req: In = input(raw)?;
    let last = opt_at(req.last_accessed_at)?.map(|last| last.fixed_offset());
    Ok(json!({
        "readiness": strength::of_row(
            fixed(req.created_at)?,
            req.access_count,
            last,
            fixed(req.now)?,
        ),
    }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Row {
    id: String,
    content: String,
    #[serde(default)]
    concepts: Vec<Concept>,
    source: String,
    created_at: i64,
    access_count: i32,
    #[serde(default)]
    last_accessed_at: Option<i64>,
}

fn row_views(rows: &[Row]) -> Result<Vec<rank::Row<'_>>, Failure> {
    let mut view = Vec::with_capacity(rows.len());
    for row in rows {
        view.push(rank::Row {
            id: &row.id,
            content: &row.content,
            concepts: &row.concepts,
            source: &row.source,
            created_at: fixed(row.created_at)?,
            access_count: row.access_count,
            last_accessed_at: opt_at(row.last_accessed_at)?.map(|at| at.fixed_offset()),
        });
    }
    Ok(view)
}

/// What she always has in mind about someone (`recall::always_known`).
pub(super) fn always_known(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        rows: Vec<Row>,
        now: i64,
    }
    let req: In = input(raw)?;
    let view = row_views(&req.rows)?;
    Ok(json!({ "chosen": recall::always_known(&view, fixed(req.now)?) }))
}

fn default_breadth() -> f64 {
    1.0
}

/// Memories brought to mind for a query (`rank::rank_marked`), with indices
/// into the caller's `rows`, priming for the next turn, and recency filler.
pub(super) fn rank_marked(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct In {
        rows: Vec<Row>,
        #[serde(default)]
        query: Option<String>,
        limit: usize,
        #[serde(default)]
        priming: HashMap<String, f64>,
        #[serde(default = "default_breadth")]
        breadth: f64,
        #[serde(default)]
        by_meaning: HashMap<String, f64>,
        now: i64,
    }
    let req: In = input(raw)?;
    if !req.breadth.is_finite()
        || req.priming.values().any(|value| !value.is_finite())
        || req.by_meaning.values().any(|value| !value.is_finite())
    {
        return Err(Failure::BadInput("non-finite weight".into()));
    }
    let view = row_views(&req.rows)?;
    let ranked = rank::rank_marked(
        &view,
        req.query.as_deref(),
        req.limit,
        &req.priming,
        req.breadth,
        &req.by_meaning,
        fixed(req.now)?,
    );
    let chosen: Vec<Value> = ranked
        .chosen
        .into_iter()
        .map(|(index, brought_to_mind)| {
            json!({
                "index": index,
                "broughtToMind": brought_to_mind,
            })
        })
        .collect();
    let next_priming: BTreeMap<String, f64> = ranked.next.into_iter().collect();
    Ok(json!({
        "chosen": chosen,
        "nextPriming": next_priming,
        "filler": ranked.filler,
    }))
}

/// `{closeness: {id: f64}}` → `{standing: {id: f64}}`: how far each memory
/// stands out by meaning from the rest, only those that do
/// (`rank::standing_out`, `AT_LEAST`, `STANDS_OUT`).
pub(super) fn standing_out(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        closeness: HashMap<String, f64>,
    }
    let req: In = input(raw)?;
    if req.closeness.values().any(|value| !value.is_finite()) {
        return Err(Failure::BadInput("non-finite closeness".into()));
    }
    let standing: BTreeMap<String, f64> = rank::standing_out(&req.closeness).into_iter().collect();
    Ok(json!({ "standing": standing }))
}

/// `{rows: [{content, cues}]}` → `{texts}`: each memory as recall reads it,
/// what it says and then when it would come to mind (`cues::as_read`), in
/// order.
pub(super) fn as_read(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Read {
        content: String,
        #[serde(default)]
        cues: Vec<String>,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        rows: Vec<Read>,
    }
    let req: In = input(raw)?;
    let texts: Vec<String> = req
        .rows
        .iter()
        .map(|row| myriad_merope::cues::as_read(&row.content, &row.cues))
        .collect();
    Ok(json!({ "texts": texts }))
}

/// `{here, there}` → `{when}`: the cues of one memory two ends keep, put
/// together (`cues::merge`): neither end's stands over the other's.
pub(super) fn merge_when(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        here: Vec<String>,
        there: Vec<String>,
    }
    let req: In = quiet_input(raw)?;
    Ok(json!({ "when": myriad_merope::cues::merge(&req.here, &req.there) }))
}

/// Rows that do not read, without a word of them.
fn ends_refused(error: ends::EndsError) -> Failure {
    Failure::BadInput(error.to_string())
}

/// `{here, rows: [{id, origin, kind, forgotten?, bodied}]}` → `{seen}`: what
/// an end would have taken in of a memory's rows, in one word (`ends::seen`).
/// While the end keeps the memory and its `mark` says the same between the
/// first two `|`, there is nothing to take in and no body to read.
pub(super) fn ends_seen(raw: &[u8]) -> Result<Value, Failure> {
    Ok(json!({ "seen": ends::seen(quiet_input(raw)?) }))
}

/// One memory's rows in her log, the memory as this end keeps it and what it
/// was last in step by → what the end keeps of it now (`ends::take_in`,
/// docs/SHARED_CORE.md has every field). Times in milliseconds, as in her
/// log.
pub(super) fn ends_take_in(raw: &[u8]) -> Result<Value, Failure> {
    let taken = ends::take_in(quiet_input(raw)?).map_err(ends_refused)?;
    serde_json::to_value(taken).map_err(|_| Failure::BadInput("no answer".into()))
}

/// One memory as this end keeps it, or that it keeps it no more → the rows
/// to write to her log (`ends::compare`, docs/SHARED_CORE.md has every
/// field); `needRows` asks for the same with `rows`. Times in milliseconds.
pub(super) fn ends_compare(raw: &[u8]) -> Result<Value, Failure> {
    let compared = ends::compare(quiet_input(raw)?).map_err(ends_refused)?;
    serde_json::to_value(compared).map_err(|_| Failure::BadInput("no answer".into()))
}

pub(super) fn should_write_chat_diary(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct In {
        text: String,
        /// Minutes since her last chat entry, if she has one.
        #[serde(default)]
        last_age_minutes: Option<i64>,
    }
    let req: In = input(raw)?;
    Ok(json!({ "write": diary::should_write_chat_diary(&req.text, req.last_age_minutes) }))
}

pub(super) fn compact_summary(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        text: String,
    }
    let req: In = input(raw)?;
    Ok(text(Some(diary::compact_summary(&req.text))))
}

pub(super) fn redact(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        text: String,
    }
    let req: In = input(raw)?;
    Ok(text(Some(diary::redact_event_text(&req.text))))
}

/// `{}` → `{askWithinSeconds, fillPerAsk, fillBehindWithinSeconds,
/// fillPieceByKind, fillEveryPieces, failedAloneInARow, atLeast, standsOut}`:
/// how long what is asked may take before recall goes by words, how memories
/// without a vector are embedded behind a reply, how far one run of the
/// upkeep that gives every memory one goes, and how many memories and how far
/// out one must be before any stands out by meaning.
pub(super) fn meaning_limits(raw: &[u8]) -> Result<Value, Failure> {
    let super::Nothing {} = input(raw)?;
    Ok(json!({
        "askWithinSeconds": meaning::ASK_WITHIN.as_secs_f64(),
        "fillPerAsk": meaning::FILL_PER_ASK,
        "fillBehindWithinSeconds": meaning::FILL_BEHIND_WITHIN.as_secs_f64(),
        "fillPieceByKind": meaning::FILL_PIECE_BY_KIND,
        "fillEveryPieces": meaning::FILL_EVERY_PIECES,
        "failedAloneInARow": meaning::FAILED_ALONE_IN_A_ROW,
        "atLeast": rank::AT_LEAST,
        "standsOut": rank::STANDS_OUT,
    }))
}

/// `{model, missing}` → `{byKind, askedAs, keptAs, piece}`: whether `model`
/// is asked by kind of text, the names a question and a memory go under,
/// and how many of `missing` memories go in one request.
pub(super) fn meaning_for(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        model: String,
        missing: usize,
    }
    let req: In = input(raw)?;
    Ok(json!({
        "byKind": meaning::by_kind(&req.model),
        "askedAs": meaning::asked_as(&req.model, meaning::Kind::Asked),
        "keptAs": meaning::asked_as(&req.model, meaning::Kind::Kept),
        "piece": meaning::piece_for(&req.model, req.missing),
    }))
}

/// `{held: [{scope, keptAt}], now, keep?: {scope, empty}}` → `{warm, drop,
/// keep}`: what was on her mind a moment ago (`myriad_merope::priming`),
/// held by a platform per conversation. `warm` is the held scopes still on
/// her mind at `now`; with `keep` (a turn of `scope` left something active,
/// or nothing when `empty`), `drop` is the scopes to let go of and `keep`
/// whether that turn's is then held from `now`. Times in microseconds since
/// the epoch.
pub(super) fn priming(raw: &[u8]) -> Result<Value, Failure> {
    use myriad_merope::priming;
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Held {
        scope: String,
        kept_at: i64,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Keep {
        scope: String,
        empty: bool,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        held: Vec<Held>,
        now: i64,
        #[serde(default)]
        keep: Option<Keep>,
    }
    let req: In = input(raw)?;
    let now = at(req.now)?;
    let ago = req
        .held
        .into_iter()
        .map(|held| {
            let ago = (now - at(held.kept_at)?).to_std().unwrap_or_default();
            Ok((held.scope, ago))
        })
        .collect::<Result<Vec<_>, Failure>>()?;
    let warm: Vec<&String> = ago
        .iter()
        .filter(|(_, ago)| priming::warm(*ago))
        .map(|(scope, _)| scope)
        .collect();
    let plan = match &req.keep {
        Some(keep) => priming::keeping(&ago, &keep.scope, keep.empty),
        None => priming::Keeping {
            drop: Vec::new(),
            keep: false,
        },
    };
    Ok(json!({ "warm": warm, "drop": plan.drop, "keep": plan.keep }))
}
