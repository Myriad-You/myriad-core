//! Her own state, not toward anyone (`myriad_merope::self_state`): her
//! energy and the facts of her day, derived from what the platform read out
//! of its store, and what is turned from them. A platform keeps no copy.

use myriad_merope::{
    self_state::{self, SelfFacts, SelfState},
    timing::DayAt,
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::input;
use crate::Failure;

/// Where she is in her own day, as `timing.her_day_at` gives it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DayIn {
    asleep: bool,
    since_up: u32,
    until_bed: u32,
}

/// The facts as `self_state.derive` gives them.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct FactsIn {
    local_hour: u32,
    local_minute: u32,
    people_recently: usize,
    #[serde(default)]
    hours_since_anyone: Option<f64>,
    #[serde(default)]
    hours_since_learned: Option<f64>,
    feeling: f64,
}

fn facts_json(facts: &SelfFacts) -> Value {
    json!({
        "localHour": facts.local_hour,
        "localMinute": facts.local_minute,
        "peopleRecently": facts.people_recently,
        "hoursSinceAnyone": facts.hours_since_anyone,
        "hoursSinceLearned": facts.hours_since_learned,
        "feeling": facts.feeling,
    })
}

/// `{at?: {asleep, sinceUp, untilBed}, hour, minute?, contacts, lastLearned?,
/// feeling?}` → `{energy, facts: {localHour, localMinute, peopleRecently,
/// hoursSinceAnyone, hoursSinceLearned, feeling}}`. `contacts` are, for each
/// person, hours since they last talked to her (only the last day's);
/// `lastLearned` hours since she last learned something new. Without `at`,
/// a day of her usual hours at `hour`.
pub(super) fn derive(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct In {
        #[serde(default)]
        at: Option<DayIn>,
        hour: u32,
        #[serde(default)]
        minute: u32,
        contacts: Vec<f64>,
        #[serde(default)]
        last_learned: Option<f64>,
        #[serde(default)]
        feeling: f64,
    }
    let req: In = input(raw)?;
    let at = req.at.map_or_else(
        || self_state::usual_day_at(req.hour),
        |at| DayAt {
            asleep: at.asleep,
            since_up: at.since_up,
            until_bed: at.until_bed,
        },
    );
    let mut state = self_state::derive_at(at, req.hour, &req.contacts)
        .with_last_learned(req.last_learned)
        .with_feeling(req.feeling);
    state.facts.local_minute = req.minute;
    Ok(json!({ "energy": state.energy, "facts": facts_json(&state.facts) }))
}

/// `{energy, facts}` as `self_state.derive` gave them (the facts may have
/// changed since) → `{tired, proactiveCooldownSecs, recallBreadth, view}`:
/// what the system turns from them, and the facts a decision model reads
/// (`view`: `local_time`, `people_recently`, `hours_since_anyone`,
/// `hours_since_learned`, and `today_left_you` only when today has left her
/// some way).
pub(super) fn readings(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        energy: f64,
        facts: FactsIn,
    }
    let req: In = input(raw)?;
    let state = SelfState {
        energy: req.energy,
        facts: SelfFacts {
            local_hour: req.facts.local_hour,
            local_minute: req.facts.local_minute,
            people_recently: req.facts.people_recently,
            hours_since_anyone: req.facts.hours_since_anyone,
            hours_since_learned: req.facts.hours_since_learned,
            feeling: req.facts.feeling,
        },
    };
    Ok(json!({
        "tired": state.tired(),
        "proactiveCooldownSecs": state.proactive_cooldown_secs(),
        "recallBreadth": state.recall_breadth(),
        "view": state.facts_view(),
    }))
}
