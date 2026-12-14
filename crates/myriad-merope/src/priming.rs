//! What was on her mind in each conversation a moment ago: how long it
//! holds and how many are held at once.
//!
//! A chat turn hands its recall's leftover activation to the next turn of the
//! same conversation. This is attention, not memory: a platform holds it in
//! process memory only, by conversation, and it lapses when the talk goes
//! quiet. These are the rules a platform holds it by; where and how it is
//! held stays with the platform.

use std::time::Duration;

/// A pause this long ends the conversation's train of thought.
pub const IDLE: Duration = Duration::from_secs(30 * 60);
/// Upper bound on conversations held at once; the stalest go first.
pub const MAX_HELD: usize = 10_000;

/// Whether what a turn left `ago` is still on her mind.
pub fn warm(ago: Duration) -> bool {
    ago < IDLE
}

/// What keeping one turn's priming does to what is held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keeping<K> {
    /// The conversations to let go of, in the order they are held.
    pub drop: Vec<K>,
    /// Whether the turn's priming is then held for its conversation, from now.
    pub keep: bool,
}

/// Keeping what a turn of `key` left active (`empty` when nothing was) for
/// the next one, given each conversation held and how long ago it was kept:
/// nothing left clears that conversation's; otherwise every conversation gone
/// quiet is let go of, and when as many as `MAX_HELD` still are and this one
/// is not among them, the stalest (the first of them on a tie) goes too.
pub fn keeping<K: PartialEq + Clone>(held: &[(K, Duration)], key: &K, empty: bool) -> Keeping<K> {
    if empty {
        return Keeping {
            drop: held
                .iter()
                .filter(|(held, _)| held == key)
                .map(|(held, _)| held.clone())
                .collect(),
            keep: false,
        };
    }
    let mut drop: Vec<K> = Vec::new();
    let mut still: Vec<&(K, Duration)> = Vec::new();
    for entry in held {
        if warm(entry.1) {
            still.push(entry);
        } else {
            drop.push(entry.0.clone());
        }
    }
    if still.len() >= MAX_HELD && !still.iter().any(|(held, _)| held == key) {
        let mut stalest: Option<&(K, Duration)> = None;
        for entry in still {
            if stalest.is_none_or(|(_, ago)| entry.1 > *ago) {
                stalest = Some(entry);
            }
        }
        if let Some((held, _)) = stalest {
            drop.push(held.clone());
        }
    }
    Keeping { drop, keep: true }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: Duration = Duration::from_secs(60);

    #[test]
    fn a_turn_hands_its_priming_on_until_the_talk_goes_quiet() {
        assert!(warm(Duration::ZERO));
        assert!(warm(IDLE - Duration::from_micros(1)));
        assert!(!warm(IDLE));
        let held = [("a", MINUTE), ("b", IDLE), ("c", 45 * MINUTE)];
        assert_eq!(
            keeping(&held, &"a", false),
            Keeping {
                drop: vec!["b", "c"],
                keep: true
            }
        );
        // Nothing left clears only that conversation's.
        assert_eq!(
            keeping(&held, &"c", true),
            Keeping {
                drop: vec!["c"],
                keep: false
            }
        );
        assert_eq!(
            keeping(&held, &"d", true),
            Keeping {
                drop: vec![],
                keep: false
            }
        );
    }

    #[test]
    fn when_full_the_stalest_goes_for_a_new_one() {
        let mut held: Vec<(usize, Duration)> = (0..MAX_HELD)
            .map(|n| (n, Duration::from_secs((n % 7) as u64)))
            .collect();
        // Two as stale as any: the first of them goes.
        held[3].1 = 10 * MINUTE;
        held[9].1 = 10 * MINUTE;
        assert_eq!(
            keeping(&held, &MAX_HELD, false),
            Keeping {
                drop: vec![3],
                keep: true
            }
        );
        // One already held makes no room.
        assert_eq!(
            keeping(&held, &5, false),
            Keeping {
                drop: vec![],
                keep: true
            }
        );
        // One gone quiet makes room by itself.
        held[0].1 = IDLE;
        assert_eq!(
            keeping(&held, &MAX_HELD, false),
            Keeping {
                drop: vec![0],
                keep: true
            }
        );
    }
}
