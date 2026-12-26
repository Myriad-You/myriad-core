//! Her views, decided (`myriad_merope::views`): the going-over's answer
//! shape and limits, what it is given and when it is worth asking, and what
//! she does with what it said. A platform reads and writes the rows; it keeps
//! no copy of any of this.

use myriad_agent_rules::Concept;
use myriad_merope::views::{self, Experience, HeldView};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Nothing, at, input, quiet_input};
use crate::Failure;

/// `{}` → `{name, schema}`: the going-over's answer shape.
pub(super) fn schema(raw: &[u8]) -> Result<Value, Failure> {
    let Nothing {} = input(raw)?;
    Ok(json!({ "name": views::SCHEMA_NAME, "schema": views::schema() }))
}

/// `{}` → `{windowRows, experiences, held, heldInPrompt, maxChanges,
/// grewFrom, triesANight, callWithinSeconds, lookBackSeconds,
/// viewFadesAfterSeconds, fadeAfterSeconds, purgeAfterSeconds}`: how much is
/// read and gone over, how often and how long it may be tried, and when
/// views and her own time fade.
pub(super) fn limits(raw: &[u8]) -> Result<Value, Failure> {
    let Nothing {} = input(raw)?;
    Ok(json!({
        "windowRows": views::WINDOW_ROWS,
        "experiences": views::EXPERIENCES,
        "held": views::HELD,
        "heldInPrompt": views::HELD_IN_PROMPT,
        "maxChanges": views::MAX_CHANGES,
        "grewFrom": views::GREW_FROM,
        "triesANight": views::TRIES_A_NIGHT,
        "callWithinSeconds": views::CALL_WITHIN.as_secs(),
        "lookBackSeconds": views::LOOK_BACK.num_seconds(),
        "viewFadesAfterSeconds": views::VIEW_FADES_AFTER.num_seconds(),
        "fadeAfterSeconds": views::FADE_AFTER.num_seconds(),
        "purgeAfterSeconds": views::PURGE_AFTER.num_seconds(),
    }))
}

/// One of her experiences: its row, when (µs), what stayed with her, its
/// evidence and concepts as kept, and its line (none when it does not read
/// as an experience).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExperienceIn {
    id: String,
    at: i64,
    stayed: String,
    #[serde(default)]
    evidence: Option<String>,
    #[serde(default)]
    concepts: Vec<Concept>,
    #[serde(default)]
    line: Option<String>,
}

/// A view she holds: its row, when it was written (µs), its text and
/// evidence.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HeldIn {
    id: String,
    at: i64,
    content: String,
    #[serde(default)]
    evidence: Option<String>,
}

/// What both calls read: now, her experiences newest first, her views
/// newest first.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rows {
    now: i64,
    experiences: Vec<ExperienceIn>,
    held: Vec<HeldIn>,
}

/// Now, her experiences and her views, as the crate takes them.
type Read = (
    chrono::DateTime<chrono::Utc>,
    Vec<Experience>,
    Vec<HeldView>,
);

impl Rows {
    fn read(self) -> Result<Read, Failure> {
        let experiences = self
            .experiences
            .into_iter()
            .map(|row| {
                Ok(Experience {
                    id: row.id,
                    at: at(row.at)?,
                    stayed: row.stayed,
                    evidence: row.evidence,
                    concepts: row.concepts,
                    line: row.line,
                })
            })
            .collect::<Result<_, Failure>>()?;
        let held = self
            .held
            .into_iter()
            .map(|row| {
                Ok(HeldView {
                    id: row.id,
                    at: at(row.at)?,
                    content: row.content,
                    evidence: row.evidence,
                })
            })
            .collect::<Result<_, Failure>>()?;
        Ok((at(self.now)?, experiences, held))
    }
}

/// `{now, experiences: [{id, at, stayed, evidence?, concepts?, line?}],
/// held: [{id, at, content, evidence?}]}` → `{experiences, shown, goOver,
/// input}`: which experiences and views the going-over is about (by place in
/// what was given), whether it is worth asking (when not, the night is done),
/// and what it is given.
pub(super) fn material(raw: &[u8]) -> Result<Value, Failure> {
    let rows: Rows = quiet_input(raw)?;
    let (now, experiences, held) = rows.read()?;
    Ok(json!(views::material(now, &experiences, &held)))
}

/// The same as `views.material`, with `answer`, what the going-over said →
/// `{refresh: [row], views: [{about, view, evidence, concepts, replaces}]}`,
/// or `null` when the answer is not of its shape. `replaces` is `{held: row}`,
/// `{kept: n}` (the n-th of these views), or `null`.
pub(super) fn plan(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        now: i64,
        experiences: Vec<ExperienceIn>,
        held: Vec<HeldIn>,
        answer: String,
    }
    let req: In = quiet_input(raw)?;
    let rows = Rows {
        now: req.now,
        experiences: req.experiences,
        held: req.held,
    };
    let (now, experiences, held) = rows.read()?;
    let Some(changes) = views::parse(&req.answer) else {
        return Ok(Value::Null);
    };
    let material = views::material(now, &experiences, &held);
    Ok(json!(views::plan(&material, &experiences, &held, &changes)))
}
