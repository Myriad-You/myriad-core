//! Her memories in a merge. One both sides have is not the later revision
//! whole: a side touches a memory without changing what it says (it comes
//! to mind again, it is taken in from her log), so a revision says nothing
//! of whose words are newer.
//!
//! - **Its words** (`content`, `kind`, and the words it is found by): the
//!   side whose words changed later (`wordsAt`; the revision, when that was
//!   never kept). The host's on a tie, and when both say the same. The
//!   other's clock is held to the merge's own; words said to be from more
//!   than [`MAX_AHEAD_MS`] ahead of it do not win (`ahead`).
//! - **What came beside them** (`evidence`, `refs`, `happened`): only what
//!   the host has none of is filled. Her log has an order to go by, a merge
//!   has none, and the other side's references are its own ids.
//! - **When it comes to mind** (`when`): both, put together
//!   (`myriad_merope::cues::merge`).
//! - **In use or not**: as the side whose words stand. One the other side
//!   retired after those words changed, for a reason, is retired too. What
//!   the other side let fade is not let fade here.
//! - Everything else (what it is worth, who said it, where it was learned,
//!   when it was made) stays the host's.
//! - **When its words changed** (`wordsAt`), as it is kept: only what a side
//!   said, never a revision (one only touched would read as changed then):
//!   the side's whose words stand, the earlier of the two for the same
//!   words, none when neither said.
//!
//! One only the other side has comes as it is, but one that faded and that
//! the host itself wrote first: the host let it go since (`faded`).

use std::collections::BTreeSet;

use super::{Dropped, Map, Out, Side, SyncError, of_kind};
use crate::{
    entity::{EntityVersion, Kind, MemoryBody, State},
    hlc::{MAX_AHEAD_MS, Rev},
    memory::same_words,
};

const FADED: &str = "faded";

fn faded(body: &MemoryBody) -> bool {
    body.invalid_at.is_some() && body.invalid_reason.as_deref() == Some(FADED)
}

/// When a memory's words changed, in milliseconds, as its side says.
fn words_ms(entity: &EntityVersion, body: &MemoryBody) -> i64 {
    body.words_at
        .map_or(entity.rev.wall_ms as i64, |at| at.div_euclid(1000))
}

/// When its words changed as a body says it, held to `now` (milliseconds).
/// None when it never said: its revision moves when it is only touched.
fn said_at(body: &MemoryBody, now: i64) -> Option<i64> {
    body.words_at.map(|at| at.min(now.saturating_mul(1000)))
}

/// A revision no later than the merge's own.
fn held(rev: &Rev, to: &Rev) -> Rev {
    rev.clone().min(to.clone())
}

pub(super) fn merge(
    host: &Map,
    other: &Map,
    rev: &Rev,
    out: &mut Out,
    dropped: &mut Vec<Dropped>,
) -> Result<(), SyncError> {
    let now = rev.wall_ms as i64;
    // Whose standing (in use or not, and what took its place) the other side
    // said.
    let mut standing_from_other: BTreeSet<String> = BTreeSet::new();
    for entity in of_kind(host, Kind::Memory) {
        out.put(entity.clone(), Some(Side::Host));
    }
    for entity in of_kind(other, Kind::Memory) {
        let mut leave = |why: &str| {
            dropped.push(Dropped {
                kind: Kind::Memory,
                id: entity.id.clone(),
                side: Side::Other,
                why: why.into(),
            });
        };
        let theirs: MemoryBody = entity.body_as()?;
        let Some(kept) = host.get(&(Kind::Memory, entity.id.clone())) else {
            if faded(&theirs) && entity.origin == rev.node {
                leave(FADED);
                continue;
            }
            let mut body = theirs;
            body.words_at = body.words_at.map(|at| at.min(now.saturating_mul(1000)));
            out.put(
                EntityVersion::new(
                    Kind::Memory,
                    &entity.id,
                    held(&entity.rev, rev),
                    &entity.origin,
                    entity.state,
                    &body,
                )?,
                Some(Side::Other),
            );
            standing_from_other.insert(entity.id.clone());
            continue;
        };
        if kept.digest == entity.digest && kept.state == entity.state {
            continue;
        }
        let ours: MemoryBody = kept.body_as()?;
        // Where a side never said when its words changed, its revision is
        // all there is to weigh by.
        let ours_at = words_ms(kept, &ours).min(now);
        let said = words_ms(entity, &theirs);
        let theirs_at = said.min(now);
        let same = same_words(&ours.content, &ours.kind, &theirs.content, &theirs.kind);
        let ahead = said.saturating_sub(now) > MAX_AHEAD_MS as i64;
        if ahead && !same {
            leave("ahead");
        }
        let words_from_other = !same && !ahead && theirs_at > ours_at;
        let (loser, winner_at) = if words_from_other {
            (&ours, theirs_at)
        } else {
            (&theirs, ours_at)
        };
        // In use or not: from the side whose words stand, then the other.
        let mut stands = if words_from_other && !faded(&theirs) {
            Side::Other
        } else {
            Side::Host
        };
        let of = |side: Side| if side == Side::Host { &ours } else { &theirs };
        if of(stands).invalid_at.is_none()
            && !faded(loser)
            && loser
                .invalid_at
                .is_some_and(|at| at.div_euclid(1000).min(now) > winner_at)
        {
            stands = if words_from_other {
                Side::Host
            } else {
                Side::Other
            };
        }

        let mut body = ours.clone();
        if words_from_other {
            body.content = theirs.content.clone();
            body.kind = theirs.kind.clone();
            if !theirs.concepts.is_empty() {
                body.concepts = theirs.concepts.clone();
            }
        }
        if body
            .evidence
            .as_deref()
            .is_none_or(|evidence| evidence.trim().is_empty())
        {
            body.evidence = theirs.evidence.clone().or(body.evidence);
        }
        if body.refs.is_empty() {
            body.refs = theirs.refs.clone();
        }
        if body.happened.is_none() {
            body.happened = theirs.happened.clone();
        }
        body.when = myriad_merope::cues::merge(&ours.when, &theirs.when);
        let standing = of(stands);
        body.invalid_at = standing.invalid_at.map(|at| {
            if stands == Side::Other {
                at.min(now.saturating_mul(1000))
            } else {
                at
            }
        });
        body.invalid_reason = standing.invalid_reason.clone();
        body.superseded_by = standing.superseded_by.clone();
        // When its words changed, only as a side said it: the earlier of the
        // two for the same words.
        let (ours_said, theirs_said) = (said_at(&ours, now), said_at(&theirs, now));
        body.words_at = if same {
            ours_said.into_iter().chain(theirs_said).min()
        } else if words_from_other {
            theirs_said
        } else {
            ours_said
        };
        if body == ours {
            // Nothing of it changed: as the host has it.
            continue;
        }
        let state = if body.invalid_at.is_some() {
            State::Retired
        } else {
            State::Live
        };
        if stands == Side::Other {
            standing_from_other.insert(entity.id.clone());
        }
        let (rev, origin, side) = if words_from_other {
            (held(&entity.rev, rev), &entity.origin, Some(Side::Other))
        } else {
            (rev.clone(), &kept.origin, None)
        };
        out.put(
            EntityVersion::new(Kind::Memory, &entity.id, rev, origin, state, &body)?,
            side,
        );
    }
    // What took a memory's place on the other side and did not come with it
    // is not named: a name of nothing reads as taken back.
    for id in standing_from_other {
        let key = (Kind::Memory, id);
        let entity = &out.merged[&key];
        let mut body: MemoryBody = entity.body_as()?;
        let gone = body
            .superseded_by
            .as_ref()
            .is_some_and(|by| !out.merged.contains_key(&(Kind::Memory, by.clone())));
        if gone {
            body.superseded_by = None;
            let entity = EntityVersion::new(
                Kind::Memory,
                &entity.id,
                entity.rev.clone(),
                &entity.origin,
                entity.state,
                &body,
            )?;
            out.merged.insert(key, entity);
        }
    }
    Ok(())
}
