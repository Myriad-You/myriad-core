//! The persona's own state, not toward anyone: her energy and the facts of
//! her day. The site (`merope/self_state.rs`) and the app (`SelfState`) both
//! derive it here; each reads the facts it is derived from (who talked to
//! her when, when she last learned something, how today has left her) out
//! of its own store.
//!
//! Derived, never stored. It is read off facts that already exist — the hour
//! of her day, when each person last talked to her, when she last learned
//! something — so it cannot drift from what actually happened, survives
//! restarts, and needs no reset.
//!
//! - **Energy** follows her own day (low near her bedtime and when woken,
//!   slow just after she gets up) and drops with how many
//!   different people she has been talking to lately. Five people wear her out
//!   more than five turns with one.
//! - **How long since she learned something new** (a fact about someone,
//!   something looked up or found out, something heard): a fact, not a
//!   score. Her everyday doings are not learning.
//! - **How today has left her**: every push of her emotion toward anyone
//!   since she got up, the older ones fainter ([`crate::elsewhere::
//!   own_feeling`]). Not her feeling toward anyone, which stays with them:
//!   how she is, wherever she goes next.
//!
//! Two different uses, kept apart:
//! - **Mechanical knobs** the system turns from these numbers: how long she
//!   waits between speaking up unprompted, how far recall wanders by
//!   association (narrower when she is tired or low). They budget cost and
//!   intrusion.
//! - **What the model is told** is only the facts underneath ([`FactsView`]):
//!   the time, how many people talked with her lately, how long since anyone
//!   came, how long since she learned something new, and in words how today
//!   has left her. How tired or curious she is, what she does about it and
//!   how she talks, is the model's judgment, never an instruction. Scores
//!   never reach a prompt.

use serde::{Deserialize, Serialize};

use crate::elsewhere;
use crate::timing::DayAt;

/// Energy each recent person costs at the moment they spoke.
pub const FATIGUE_PER_PERSON: f64 = 12.0;
/// A conversation's weight on energy falls by e every this many hours.
pub const FATIGUE_TAU_H: f64 = 1.5;
/// Only this far back counts toward either.
pub const LOOKBACK_H: i64 = 24;
/// The shortest wait between unprompted words; tiredness only lengthens it.
pub const BASE_PROACTIVE_COOLDOWN_SECS: i64 = 180;
/// How far back "lately" reaches for the people count.
pub const RECENT_PEOPLE_H: f64 = 6.0;
/// Below this energy she is tired.
pub const TIRED_BELOW: f64 = 40.0;

/// What happened, as plain facts, for the model to judge from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SelfFacts {
    pub local_hour: u32,
    pub local_minute: u32,
    /// Different people who talked with her in the last few hours.
    pub people_recently: usize,
    /// Since anyone last talked to her; `None` when nobody has in a day.
    pub hours_since_anyone: Option<f64>,
    /// Since she last learned anything new about anyone; `None`: never.
    pub hours_since_learned: Option<f64>,
    /// How today has left her, off even (0 is even); told only in words.
    pub feeling: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SelfState {
    /// 0–100.
    pub energy: f64,
    pub facts: SelfFacts,
}

/// The persona's own day, as plain facts: what a decision model reads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct FactsView {
    /// Her local time, `HH:MM`.
    #[serde(default)]
    pub local_time: String,
    /// Different people who talked with her in the last few hours.
    #[serde(default)]
    pub people_recently: usize,
    #[serde(default)]
    pub hours_since_anyone: Option<f64>,
    #[serde(default)]
    pub hours_since_learned: Option<f64>,
    /// How what happened today has left her, in words; none when even.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub today_left_you: Option<String>,
}

impl SelfState {
    pub fn tired(&self) -> bool {
        self.energy < TIRED_BELOW
    }

    /// The same state, knowing how long ago she last learned something new
    /// (`None`: never).
    pub fn with_last_learned(self, hours_ago: Option<f64>) -> Self {
        let hours = hours_ago
            .filter(|hours| hours.is_finite() && *hours >= 0.0)
            .unwrap_or(f64::INFINITY);
        Self {
            facts: SelfFacts {
                hours_since_learned: hours.is_finite().then_some(hours),
                ..self.facts
            },
            ..self
        }
    }

    /// How long to wait after speaking up before speaking up again. Never
    /// shorter than the base; a tired persona leaves people alone longer.
    pub fn proactive_cooldown_secs(&self) -> i64 {
        let spent = 1.0 - self.energy.clamp(0.0, 100.0) / 100.0;
        (BASE_PROACTIVE_COOLDOWN_SECS as f64 * (1.0 + 3.0 * spent * spent)).round() as i64
    }

    /// The same state, left by today as `feeling` (see
    /// [`elsewhere::own_feeling`]).
    pub fn with_feeling(self, feeling: f64) -> Self {
        Self {
            facts: SelfFacts {
                feeling: if feeling.is_finite() { feeling } else { 0.0 },
                ..self.facts
            },
            ..self
        }
    }

    /// How far recall may wander by association, `0..=1`. Tiredness and a
    /// low mood narrow thought to what was actually said (a bad mood
    /// narrows attention; Gasper & Clore 2002).
    pub fn recall_breadth(&self) -> f64 {
        if self.tired() || elsewhere::own_feeling_is_low(self.facts.feeling) {
            0.5
        } else {
            1.0
        }
    }

    /// The facts for a decision model, which judges for itself.
    pub fn facts_view(&self) -> FactsView {
        let facts = self.facts;
        FactsView {
            local_time: format!("{:02}:{:02}", facts.local_hour, facts.local_minute),
            people_recently: facts.people_recently,
            hours_since_anyone: facts.hours_since_anyone.map(round_tenth),
            hours_since_learned: facts.hours_since_learned.map(round_tenth),
            today_left_you: elsewhere::own_feeling_words(facts.feeling).map(str::to_string),
        }
    }
}

/// Energy at this point of her own day, before anyone has tired her: by
/// how long until she goes to bed and since she got up, not the clock, so
/// it moves with her hours.
pub fn day_energy(at: DayAt) -> f64 {
    if at.asleep {
        return 25.0;
    }
    if at.since_up < 60 {
        return 55.0;
    }
    match at.until_bed {
        0..=90 => 25.0,
        91..=150 => 35.0,
        151..=210 => 50.0,
        211..=450 => 65.0,
        _ => 75.0,
    }
}

/// Where she is in a day of her usual hours (to bed 01:30, up 08:30) at
/// `hour` o'clock: for when there is no reading of her own day.
pub fn usual_day_at(hour: u32) -> DayAt {
    let minute = hour * 60;
    DayAt {
        asleep: (90..510).contains(&minute),
        since_up: (minute + 1440 - 510) % 1440,
        until_bed: (90 + 1440 - minute) % 1440,
    }
}

/// [`derive_at`] on a day of her usual hours ([`usual_day_at`]).
pub fn derive(hour: u32, contacts: &[f64]) -> SelfState {
    derive_at(usual_day_at(hour), hour, contacts)
}

/// `at` is where she is in her own day, `hour` the clock's; `contacts`
/// are, for each person, hours since they last talked to her.
pub fn derive_at(at: DayAt, hour: u32, contacts: &[f64]) -> SelfState {
    let load: f64 = contacts
        .iter()
        .filter(|hours| hours.is_finite() && **hours >= 0.0)
        .map(|hours| (-hours / FATIGUE_TAU_H).exp())
        .sum();
    let energy = (day_energy(at) - FATIGUE_PER_PERSON * load).clamp(5.0, 100.0);
    let valid: Vec<f64> = contacts
        .iter()
        .copied()
        .filter(|hours| hours.is_finite() && *hours >= 0.0)
        .collect();
    SelfState {
        energy,
        facts: SelfFacts {
            local_hour: hour,
            local_minute: 0,
            people_recently: valid
                .iter()
                .filter(|hours| **hours <= RECENT_PEOPLE_H)
                .count(),
            hours_since_anyone: valid.iter().copied().reduce(f64::min),
            hours_since_learned: None,
            feeling: 0.0,
        },
    }
}

fn round_tenth(hours: f64) -> f64 {
    (hours * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_night_and_many_people_tire_her() {
        assert!(derive(14, &[]).energy >= 65.0);
        assert!(derive(3, &[]).tired(), "night");
        // Her own hours, not the clock's: still up at 00:30 an hour before
        // bed is tired; at 09:00, two hours after getting up, she is not.
        let up_late = DayAt {
            asleep: false,
            since_up: 16 * 60,
            until_bed: 60,
        };
        assert!(derive_at(up_late, 0, &[]).tired());
        let morning = DayAt {
            asleep: false,
            since_up: 120,
            until_bed: 16 * 60,
        };
        assert_eq!(derive_at(morning, 9, &[]).energy, 75.0);
        let woken = DayAt {
            asleep: true,
            since_up: 20 * 60,
            until_bed: 22 * 60,
        };
        assert!(derive_at(woken, 9, &[]).tired(), "woken before she gets up");
        let one = derive(14, &[0.1]);
        assert!(!one.tired());
        let crowd = derive(14, &[0.1, 0.2, 0.2, 0.3, 0.5]);
        assert!(crowd.tired(), "{crowd:?}");
        let long_ago = derive(14, &[10.0, 11.0, 12.0, 13.0, 14.0]);
        assert!(long_ago.energy >= 65.0, "rested since: {long_ago:?}");
        let odd = derive(14, &[f64::NAN, -1.0, f64::INFINITY]);
        assert_eq!(odd, derive(14, &[]), "only real times count");
    }

    #[test]
    fn her_usual_day_by_the_hour() {
        let energies: Vec<f64> = (0..24).map(|hour| derive(hour, &[]).energy).collect();
        assert_eq!(
            energies,
            [
                25.0, 25.0, 25.0, 25.0, 25.0, 25.0, 25.0, 25.0, 25.0, 55.0, 75.0, 75.0, 75.0, 75.0,
                75.0, 75.0, 75.0, 75.0, 65.0, 65.0, 65.0, 65.0, 50.0, 35.0
            ]
        );
    }

    #[test]
    fn silence_is_a_fact_she_is_told() {
        assert_eq!(derive(14, &[]).facts.hours_since_anyone, None);
        assert_eq!(derive(14, &[5.0, 7.0]).facts.hours_since_anyone, Some(5.0));
        assert_eq!(derive(14, &[5.0, 7.0]).facts.people_recently, 1);
    }

    #[test]
    fn tiredness_only_lengthens_the_wait_and_narrows_recall() {
        let fresh = SelfState {
            energy: 100.0,
            ..derive(14, &[])
        };
        let spent = SelfState {
            energy: 5.0,
            ..derive(14, &[])
        };
        assert_eq!(
            fresh.proactive_cooldown_secs(),
            BASE_PROACTIVE_COOLDOWN_SECS
        );
        assert!(spent.proactive_cooldown_secs() > 3 * BASE_PROACTIVE_COOLDOWN_SECS);
        assert_eq!(fresh.recall_breadth(), 1.0);
        assert!(spent.recall_breadth() < 1.0);
    }

    #[test]
    fn how_long_since_she_learned_something_is_a_fact_not_a_score() {
        let base = derive(14, &[]);
        assert_eq!(base.with_last_learned(None).facts.hours_since_learned, None);
        assert_eq!(
            base.with_last_learned(Some(f64::NAN))
                .facts
                .hours_since_learned,
            None
        );
        assert_eq!(
            base.with_last_learned(Some(12.04))
                .facts_view()
                .hours_since_learned,
            Some(12.0)
        );
    }

    #[test]
    fn how_today_left_her_is_told_in_words_and_narrows_her_when_low() {
        let even = derive(14, &[]);
        assert_eq!(even.facts_view().today_left_you, None);
        assert_eq!(even.recall_breadth(), 1.0);
        let low = even.with_feeling(-30.0);
        assert_eq!(low.facts_view().today_left_you.as_deref(), Some("hurting"));
        assert_eq!(low.recall_breadth(), 0.5, "a bad mood narrows her");
        assert_eq!(even.with_feeling(30.0).recall_breadth(), 1.0);
        assert_eq!(even.with_feeling(f64::NAN).facts.feeling, 0.0);
        let view = serde_json::to_value(even.facts_view()).unwrap();
        assert!(view.get("today_left_you").is_none(), "absent, not null");
    }

    #[test]
    fn the_view_is_the_facts_rounded() {
        let night = derive(2, &[0.2, 0.5, 1.0, 3.0, 7.0]).with_last_learned(Some(9.25));
        let view = night.facts_view();
        assert_eq!(view.local_time, "02:00");
        assert_eq!(view.people_recently, 4);
        assert_eq!(view.hours_since_anyone, Some(0.2));
        assert_eq!(view.hours_since_learned, Some(9.3));
    }
}
