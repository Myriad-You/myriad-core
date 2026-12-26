//! How she says it, the same on every end: her soul and where she lives
//! (`myriad_merope::speaking::soul`), her personality from its fields
//! (`personality`), what goes out of a reply (`sending`), when she sees a
//! message (`timing`), the look before it goes (`draft`), and the prompts
//! she writes her bits, her story and a new persona with (`bits`,
//! `self_story`, `onboarding_prompts`).

use myriad_merope::{
    bits, draft, onboarding_prompts, personality, self_story, sending,
    speaking::{self, Home},
    talk_shape::Shape,
    timing::{self, Where},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Nothing, at, input, quiet_input, text};
use crate::Failure;

pub(super) fn home(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(tag = "at", rename_all = "camelCase", deny_unknown_fields)]
    enum In {
        /// The site, by its name as people say it (`speaking::site_name`).
        Site {
            name: String,
        },
        Mac,
    }
    let home = match input(raw)? {
        In::Site { name } => Home::site(&name),
        In::Mac => Home::mac(),
    };
    Ok(json!({ "home": home }))
}

pub(super) fn soul(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        name: String,
        personality: String,
        home: Home,
    }
    let req: In = input(raw)?;
    Ok(text(speaking::soul(&req.name, &req.personality, &req.home)))
}

pub(super) fn contract_at(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        place: String,
    }
    let req: In = input(raw)?;
    Ok(text(Some(speaking::speaking_contract_at(&req.place))))
}

pub(super) fn day_section(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct In {
        /// Hours since anyone last talked to her; absent when nobody has in
        /// a day.
        #[serde(default)]
        hours_since_anyone: Option<f64>,
        /// Hours since she last learned something new; absent: never.
        #[serde(default)]
        hours_since_learned: Option<f64>,
        /// How today has left her (`elsewhere::own_feeling`); absent when
        /// the end does not know.
        #[serde(default)]
        feeling: f64,
    }
    let req: In = input(raw)?;
    Ok(text(Some(speaking::format_day_section(
        req.hours_since_anyone,
        req.hours_since_learned,
        req.feeling,
    ))))
}

pub(super) fn flatten(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        /// Her persona's fields as saved, as they are (older ones with
        /// `traits` and `voice`); what it holds besides them is not read.
        persona: Value,
        language: String,
    }
    let req: In = input(raw)?;
    Ok(text(Some(personality::flatten_saved(
        &req.persona,
        &req.language,
    ))))
}

pub(super) fn goes_out(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        reply: String,
        /// How people there type (`talk_shape::Shape`); how people in a
        /// chat app usually do when absent.
        #[serde(default)]
        room: Option<Shape>,
        rolls: sending::Rolls,
    }
    let req: In = input(raw)?;
    serde_json::to_value(sending::goes_out(&req.reply, req.room.as_ref(), &req.rolls))
        .map_err(|error| Failure::BadInput(error.to_string()))
}

pub(super) fn limit_take(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        /// Tokens said before `piece`, as the last answer gave them.
        used: f64,
        piece: String,
        /// All of the reply so far, `piece` with it.
        raw: String,
    }
    let req: In = input(raw)?;
    let mut limit = sending::Limit { used: req.used };
    Ok(match limit.take(&req.piece, &req.raw) {
        Some((stop, kept)) => json!({ "used": limit.used, "stop": stop, "kept": kept }),
        None => json!({ "used": limit.used, "stop": null, "kept": null }),
    })
}

/// [`Where`] with its fields in camelCase.
#[derive(Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum At {
    InTalk,
    Free,
    Busy { free_in: f64 },
    Asleep { wakes_in: f64 },
}

impl From<Where> for At {
    fn from(at: Where) -> Self {
        match at {
            Where::InTalk => Self::InTalk,
            Where::Free => Self::Free,
            Where::Busy { free_in } => Self::Busy { free_in },
            Where::Asleep { wakes_in } => Self::Asleep { wakes_in },
        }
    }
}

impl From<At> for Where {
    fn from(at: At) -> Self {
        match at {
            At::InTalk => Self::InTalk,
            At::Free => Self::Free,
            At::Busy { free_in } => Self::Busy { free_in },
            At::Asleep { wakes_in } => Self::Asleep { wakes_in },
        }
    }
}

pub(super) fn where_she_is(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct In {
        in_talk: bool,
        may_sleep: bool,
        /// Seconds until she wakes, when she is asleep now
        /// (`timing.asleep_at`).
        #[serde(default)]
        wakes_in: Option<f64>,
        /// Seconds until what she is doing is done.
        #[serde(default)]
        free_in: Option<f64>,
    }
    let req: In = input(raw)?;
    let at = timing::where_she_is(req.in_talk, req.may_sleep, req.wakes_in, req.free_in);
    Ok(json!({ "at": At::from(at) }))
}

pub(super) fn until_read(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        at: At,
        text: String,
        u1: f64,
        u2: f64,
    }
    let req: In = input(raw)?;
    let seconds = timing::until_read(req.at.into(), req.text.chars().count(), req.u1, req.u2);
    Ok(json!({ "seconds": seconds }))
}

pub(super) fn draft_ask(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Came {
        who: String,
        text: String,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        said: String,
        draft: String,
        /// What came while she wrote it, oldest first.
        came: Vec<Came>,
    }
    let req: In = input(raw)?;
    if !draft::asks(&req.came) {
        return Ok(json!({ "ask": null }));
    }
    let came: Vec<(String, String)> = req.came.into_iter().map(|c| (c.who, c.text)).collect();
    Ok(json!({ "ask": {
        "system": draft::system(),
        "input": draft::input(&req.said, &req.draft, &came),
        "schemaName": draft::SCHEMA_NAME,
        "schema": draft::schema(),
        "withinSeconds": draft::LOOK_WITHIN_SECONDS,
    } }))
}

pub(super) fn draft_send(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        /// Her raw answer; absent when none came in time.
        #[serde(default)]
        answer: Option<String>,
    }
    let req: In = input(raw)?;
    Ok(json!({ "send": draft::send(req.answer.as_deref()) }))
}

pub(super) fn bits_ask(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        soul: String,
        group: bool,
    }
    let req: In = input(raw)?;
    Ok(json!({
        "system": bits::system(&req.soul, req.group),
        "schemaName": bits::SCHEMA_NAME,
        "schema": bits::schema(req.group),
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    id: String,
    row: String,
    line: String,
    missed: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Claim {
    text: String,
    rests_on: Vec<String>,
}

fn records(records: &[Record]) -> Vec<self_story::Record> {
    records
        .iter()
        .map(|record| self_story::Record {
            id: record.id.clone(),
            row: record.row.clone(),
            line: record.line.clone(),
            missed: record.missed,
        })
        .collect()
}

fn claims(before: &[Claim]) -> Vec<self_story::Claim> {
    before
        .iter()
        .map(|claim| self_story::Claim {
            text: claim.text.clone(),
            rests_on: claim.rests_on.clone(),
        })
        .collect()
}

pub(super) fn self_story_ask(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        soul: String,
        records: Vec<Record>,
        tally: Value,
        /// Last time's claims.
        before: Vec<Claim>,
    }
    let req: In = input(raw)?;
    Ok(json!({
        "system": self_story::system(&req.soul),
        "input": self_story::input(&records(&req.records), &req.tally, &claims(&req.before)),
        "schemaName": self_story::SCHEMA_NAME,
        "schema": self_story::schema(),
    }))
}

pub(super) fn self_story_checked(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        /// Her raw answer.
        answer: String,
        records: Vec<Record>,
        tally: Value,
        before: Vec<Claim>,
    }
    let req: In = input(raw)?;
    let kept = self_story::parse(&req.answer).and_then(|written| {
        self_story::checked(
            written,
            &records(&req.records),
            &req.tally,
            &claims(&req.before),
        )
    });
    let kept: Option<Vec<Claim>> = kept.map(|claims| {
        claims
            .into_iter()
            .map(|claim| Claim {
                text: claim.text,
                rests_on: claim.rests_on,
            })
            .collect()
    });
    Ok(json!({ "claims": kept }))
}

/// `{}` → `{windowRows, experiencesRead, correctedRead, viewsRead,
/// endedRead, daysRead, madeRead, everySeconds, longestSeconds, fewest,
/// callWithinSeconds, tries}`: how much of each kind of row her story reads
/// (newest first), how often she looks back and how far, how few records say
/// nothing, and how long and how often she may try to write it.
pub(super) fn self_story_limits(raw: &[u8]) -> Result<Value, Failure> {
    let Nothing {} = input(raw)?;
    Ok(json!({
        "windowRows": self_story::WINDOW_ROWS,
        "experiencesRead": self_story::EXPERIENCES_READ,
        "correctedRead": self_story::CORRECTED_READ,
        "viewsRead": self_story::VIEWS_READ,
        "endedRead": self_story::ENDED_READ,
        "daysRead": self_story::DAYS_READ,
        "madeRead": self_story::MADE_READ,
        "everySeconds": self_story::EVERY.num_seconds(),
        "longestSeconds": self_story::LONGEST.num_seconds(),
        "fewest": self_story::FEWEST,
        "callWithinSeconds": self_story::CALL_WITHIN.as_secs(),
        "tries": self_story::TRIES,
    }))
}

/// `{since, experiences: [{at, row, line?, missed?}], corrected, views,
/// ended, days, made: [{at, id, content, evidence?}], others: [{at, row,
/// line, missed}], othersTally}` → `{records: [{id, row, line, missed}],
/// tally}`: what happened since `since`, oldest first and numbered, and the
/// counts. Each list is newest first as kept (`made` by when each was made,
/// `at` when it last changed); an experience with no `line` does not read as
/// one. Times are µs.
pub(super) fn self_story_records(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct ExperienceIn {
        at: i64,
        row: String,
        #[serde(default)]
        line: Option<String>,
        #[serde(default)]
        missed: bool,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct RowIn {
        at: i64,
        id: String,
        content: String,
        #[serde(default)]
        evidence: Option<String>,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct FoundIn {
        at: i64,
        row: String,
        line: String,
        missed: bool,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct In {
        since: i64,
        experiences: Vec<ExperienceIn>,
        corrected: Vec<RowIn>,
        views: Vec<RowIn>,
        ended: Vec<RowIn>,
        days: Vec<RowIn>,
        made: Vec<RowIn>,
        others: Vec<FoundIn>,
        others_tally: Value,
    }
    let when = |micros: i64| at(micros).map(|at| at.fixed_offset());
    let rows = |rows: Vec<RowIn>| -> Result<Vec<self_story::Row>, Failure> {
        rows.into_iter()
            .map(|row| {
                Ok(self_story::Row {
                    at: when(row.at)?,
                    id: row.id,
                    content: row.content,
                    evidence: row.evidence,
                })
            })
            .collect()
    };
    let req: In = quiet_input(raw)?;
    let gathered = self_story::Gathered {
        experiences: req
            .experiences
            .into_iter()
            .map(|row| {
                Ok(self_story::Experience {
                    at: when(row.at)?,
                    row: row.row,
                    looked_back: row.line.map(|line| (line, row.missed)),
                })
            })
            .collect::<Result<_, Failure>>()?,
        corrected: rows(req.corrected)?,
        views: rows(req.views)?,
        ended: rows(req.ended)?,
        days: rows(req.days)?,
        made: rows(req.made)?,
        others: req
            .others
            .into_iter()
            .map(|found| Ok((when(found.at)?, found.row, found.line, found.missed)))
            .collect::<Result<_, Failure>>()?,
        others_tally: req.others_tally,
    };
    let (records, tally) = self_story::records(when(req.since)?, gathered);
    let records: Vec<Value> = records
        .into_iter()
        .map(|record| {
            json!({ "id": record.id, "row": record.row, "line": record.line, "missed": record.missed })
        })
        .collect();
    Ok(json!({ "records": records, "tally": tally }))
}

pub(super) fn onboarding_tags(raw: &[u8]) -> Result<Value, Failure> {
    let Nothing {} = input(raw)?;
    Ok(text(Some(
        onboarding_prompts::TAGS_SYSTEM_PROMPT.to_string(),
    )))
}

pub(super) fn onboarding_name(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct In {
        /// `chinese`, `japanese`, `european` or `mythic`; any other is
        /// `chinese`.
        name_style: String,
    }
    let req: In = input(raw)?;
    Ok(text(Some(onboarding_prompts::name_system_prompt(
        &req.name_style,
    ))))
}

pub(super) fn onboarding_persona(raw: &[u8]) -> Result<Value, Failure> {
    let Nothing {} = input(raw)?;
    Ok(text(Some(
        onboarding_prompts::PERSONA_SYSTEM_PROMPT.to_string(),
    )))
}

pub(super) fn onboarding_import(raw: &[u8]) -> Result<Value, Failure> {
    let Nothing {} = input(raw)?;
    Ok(text(Some(
        onboarding_prompts::IMPORT_PERSONA_SYSTEM_PROMPT.to_string(),
    )))
}

pub(super) fn onboarding_visual_design(raw: &[u8]) -> Result<Value, Failure> {
    let Nothing {} = input(raw)?;
    Ok(text(
        Some(onboarding_prompts::visual_design_system_prompt()),
    ))
}

pub(super) fn onboarding_observe_portrait(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        language: String,
        gender: String,
    }
    let req: In = input(raw)?;
    Ok(text(Some(
        onboarding_prompts::observe_portrait_visual_prompt(&req.language, &req.gender),
    )))
}
