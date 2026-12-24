//! Her own state through the C entry point and straight from the crate: the
//! same bits.

use myriad_merope::{self_state, timing};
use serde_json::{Value, json};

use super::{bits, ok};

pub(super) const TESTED: &[&str] = &["self_state.derive", "self_state.readings"];

fn day_json(at: timing::DayAt) -> Value {
    json!({ "asleep": at.asleep, "sinceUp": at.since_up, "untilBed": at.until_bed })
}

#[test]
fn her_state_is_the_crates_own() {
    let contact_sets: [&[f64]; 4] = [
        &[],
        &[0.1, 0.2, 0.2, 0.3, 0.5],
        &[5.0, 7.0, 23.9],
        &[0.016_666_666_666_666_666, 1.234_567_8, -1.0],
    ];
    for day in [0_u64, 3, 20_000] {
        for minute in (0..1440).step_by(97) {
            let at = timing::day_at(day, minute);
            let hour = minute / 60;
            for contacts in contact_sets {
                for learned in [None, Some(0.0), Some(12.04), Some(-3.0)] {
                    for feeling in [0.0, -10.0, 31.5] {
                        let want = self_state::derive_at(at, hour, contacts)
                            .with_last_learned(learned)
                            .with_feeling(feeling);
                        let got = ok(
                            "self_state.derive",
                            json!({
                                "at": day_json(at), "hour": hour, "minute": minute % 60,
                                "contacts": contacts, "lastLearned": learned, "feeling": feeling,
                            }),
                        );
                        assert_eq!(bits(&got["energy"]), want.energy.to_bits());
                        let facts = &got["facts"];
                        assert_eq!(facts["localHour"], hour);
                        assert_eq!(facts["localMinute"], minute % 60);
                        assert_eq!(facts["peopleRecently"], want.facts.people_recently);
                        assert_eq!(
                            facts["hoursSinceAnyone"],
                            json!(want.facts.hours_since_anyone)
                        );
                        assert_eq!(
                            facts["hoursSinceLearned"],
                            json!(want.facts.hours_since_learned)
                        );
                        assert_eq!(bits(&facts["feeling"]), want.facts.feeling.to_bits());
                        let mut state = want;
                        state.facts.local_minute = minute % 60;
                        let read = ok(
                            "self_state.readings",
                            json!({ "energy": got["energy"], "facts": facts }),
                        );
                        assert_eq!(
                            read,
                            json!({
                                "tired": state.tired(),
                                "proactiveCooldownSecs": state.proactive_cooldown_secs(),
                                "recallBreadth": state.recall_breadth(),
                                "view": state.facts_view(),
                            })
                        );
                    }
                }
            }
        }
    }
}

/// Without a reading of her day, her usual hours at that hour; only what was
/// needed is asked for.
#[test]
fn without_her_day_it_is_her_usual_one() {
    for hour in 0..24 {
        let want = self_state::derive(hour, &[0.5]);
        let got = ok(
            "self_state.derive",
            json!({ "hour": hour, "contacts": [0.5] }),
        );
        assert_eq!(bits(&got["energy"]), want.energy.to_bits(), "{hour}");
        assert_eq!(got["facts"]["localMinute"], 0);
        assert_eq!(got["facts"]["hoursSinceLearned"], Value::Null);
        assert_eq!(got["facts"]["feeling"], json!(0.0));
    }
    let even = ok(
        "self_state.readings",
        json!({ "energy": 75.0, "facts": {
            "localHour": 14, "localMinute": 5, "peopleRecently": 0, "feeling": 0.0,
        }}),
    );
    assert_eq!(
        even["view"],
        json!({
            "local_time": "14:05", "people_recently": 0,
            "hours_since_anyone": null, "hours_since_learned": null,
        }),
        "today_left_you absent when even"
    );
    assert_eq!(even["proactiveCooldownSecs"], 214);
    let low = ok(
        "self_state.readings",
        json!({ "energy": 75.0, "facts": {
            "localHour": 14, "localMinute": 5, "peopleRecently": 0, "feeling": -40.0,
        }}),
    );
    assert_eq!(low["recallBreadth"], json!(0.5));
    assert_eq!(low["view"]["today_left_you"], "hurting");
}
