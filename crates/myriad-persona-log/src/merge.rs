//! Merging is a union: the log only grows, and no order of arrival loses a
//! row. A row seen twice counts once (by id); a stub beats the row it was,
//! except on a home of the node it is about, where the whole row stays (and
//! fills a stub held): a retract keeps everything there; after the union
//! every row the ledger takes away here becomes a stub. A refused row's
//! place (`log.refused`, [`crate::admit`]) never stands in for the row: a
//! place that comes for a row held is a duplicate, and the row coming to a
//! place held takes it up (`filled`), so a side that takes the row ends
//! with the row whichever came first. A forgotten place is a stub: it beats
//! the row both ways, which then stands as the row's own stub.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    LogError, Row, forget,
    row::{Replicate, sort},
};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MergeInput {
    /// This side's log, or the part of it that matters: the rows sharing an
    /// id or a place (`audience`, `origin`, `dseq`) with `incoming`, and the
    /// rows any forget, retract or name in `incoming` reaches.
    pub log: Vec<Row>,
    /// Rows already through [`crate::admit`].
    pub incoming: Vec<Row>,
    /// This side's ledger ([`crate::forget`]): the forgets, retracts, homes
    /// and names held here that the rows given may not show. Always given
    /// (empty when there is none): a later batch without the retract never
    /// stubs a row a home keeps.
    pub ledger: Vec<forget::Entry>,
    /// This side, when it goes by a partner id: a stub it holds of a row
    /// about the partner under `local-owner` (held back from a side that
    /// had not moved, a host's fault) is filled by that row moved to this
    /// id ([`crate::partner::row`]), as a move here would have made it.
    #[serde(default)]
    pub holder: Option<crate::Holder>,
}

/// Why an incoming row was not taken. Either means a side broke the format
/// (an id or a count used twice); the row already held stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Clash {
    /// The same id with another envelope.
    SameIdDiffers,
    /// Another row already holds this side's count in this audience.
    SamePlace,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conflict {
    pub id: String,
    pub clash: Clash,
    /// The row already held, for [`Clash::SamePlace`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub with: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Merged {
    /// The union, in log order.
    pub log: Vec<Row>,
    /// Incoming rows that were new here.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub added: Vec<String>,
    /// Rows of this side's log that are stubs now: delete their payloads.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub stubbed: Vec<String>,
    /// Stubs held that an incoming whole row filled, on a home of their
    /// node, or that a row moved to this side's id filled (`holder`), and
    /// refused rows' places the row itself took up: store their envelopes
    /// and payloads. Never a row the ledger takes away here.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub filled: Vec<String>,
    /// Stubs held back under `local-owner` that the same row moved to this
    /// side's id (`holder`) came in for as a stub too, or whole but taken
    /// away here by the ledger, and a forgotten place a row taken away here
    /// took up: they take its envelope. Store the envelope; there is no
    /// payload either way.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub relabelled: Vec<String>,
    /// Incoming rows already held.
    pub duplicates: u64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub conflicts: Vec<Conflict>,
}

pub fn merge(input: MergeInput) -> Result<Merged, LogError> {
    let MergeInput {
        log,
        mut incoming,
        ledger,
        holder,
    } = input;
    // The move a held-back stub may have been made before.
    let moved = holder
        .filter(|holder| crate::partner::check(&holder.owner).is_ok())
        .map(|holder| crate::partner::Move {
            from: crate::partner::LEGACY.to_string(),
            to: holder.owner,
        });
    // A local row stays on the side that wrote it: one in `incoming` came
    // from elsewhere (it would make another side's home this one's).
    if incoming.iter().any(|row| row.replicate == Replicate::Local) {
        return Err(LogError::new(
            "a local row never comes in from another side",
        ));
    }
    let ledger = forget::given(
        Some(&ledger),
        &[log.as_slice(), incoming.as_slice()].concat(),
    )?;
    let view = forget::View::new(&ledger);
    let mut by_id: BTreeMap<String, Row> = BTreeMap::new();
    let mut places: BTreeMap<(String, String, u64), String> = BTreeMap::new();
    let mut held_payload = Vec::new();
    for row in log {
        if let Some(at) = place(&row) {
            places.insert(at, row.id.clone());
        }
        if !row.forgotten {
            held_payload.push(row.id.clone());
        }
        by_id.insert(row.id.clone(), row);
    }
    sort(&mut incoming);
    let mut added = Vec::new();
    let mut filled = Vec::new();
    let mut relabelled = Vec::new();
    // Stubs a whole row moved to this side's id filled: filled, or
    // relabelled if the ledger stubs them again here.
    let mut moved_whole = Vec::new();
    // Places of refused rows the row itself took up.
    let mut placed_whole = Vec::new();
    let mut duplicates = 0;
    let mut conflicts = Vec::new();
    for row in incoming {
        if let Some(held) = by_id.get(&row.id) {
            let home = view.kept_home(&row);
            if *held == row {
                duplicates += 1;
            } else if held.is_stub_of(&row) {
                duplicates += 1;
                if home {
                    filled.push(row.id.clone());
                    by_id.insert(row.id.clone(), row);
                }
            } else if row.is_stub_of(held) {
                duplicates += 1;
                if !home {
                    by_id.insert(row.id.clone(), row);
                }
            } else if row.is_place_of(held) {
                // The place another side keeps of a row refused there: the
                // row stays here; forgotten there, it is forgotten here too
                // (a stub beats the row it was), as the row's own stub.
                duplicates += 1;
                if row.forgotten && !held.forgotten && !home {
                    let stub = held.stub();
                    by_id.insert(stub.id.clone(), stub);
                }
            } else if held.is_place_of(&row) {
                // A row refused here before (another core, or its place
                // from another side), taken now: it takes its own place;
                // the place forgotten, only as the row's stub.
                let row = if held.forgotten && !home { row.stub() } else { row };
                placed_whole.push(row.id.clone());
                by_id.insert(row.id.clone(), row);
            } else if held.forgotten
                && !crate::forget::on_ledger(&row)
                && moved.as_ref().is_some_and(|by| {
                    let held = crate::partner::row(held, by);
                    held.is_stub_of(&row) || held == row
                })
            {
                // A stub held back under `local-owner`, and the same row
                // moved to this side's id: whole, it fills the stub;
                // forgotten there too, the stub takes its envelope, so both
                // sides hold one row. Either way the row stands in its moved
                // place, which no other row may hold.
                let before = place(held);
                if let Some(other) = place(&row)
                    .and_then(|at| places.get(&at))
                    .filter(|other| **other != row.id)
                {
                    conflicts.push(Conflict {
                        id: row.id.clone(),
                        clash: Clash::SamePlace,
                        with: Some(other.clone()),
                    });
                    continue;
                }
                if let Some(before) = before.filter(|at| places.get(at) == Some(&row.id)) {
                    places.remove(&before);
                }
                if let Some(at) = place(&row) {
                    places.insert(at, row.id.clone());
                }
                duplicates += 1;
                match row.forgotten {
                    true => relabelled.push(row.id.clone()),
                    false => moved_whole.push(row.id.clone()),
                }
                by_id.insert(row.id.clone(), row);
            } else {
                conflicts.push(Conflict {
                    id: row.id.clone(),
                    clash: Clash::SameIdDiffers,
                    with: None,
                });
            }
            continue;
        }
        if let Some(at) = place(&row) {
            if let Some(other) = places.get(&at) {
                conflicts.push(Conflict {
                    id: row.id.clone(),
                    clash: Clash::SamePlace,
                    with: Some(other.clone()),
                });
                continue;
            }
            places.insert(at, row.id.clone());
        }
        added.push(row.id.clone());
        by_id.insert(row.id.clone(), row);
    }
    let rows: Vec<Row> = by_id.into_values().collect();
    let (mut log, _) = forget::absorb(rows, &ledger, forget::Side::Here);
    sort(&mut log);
    let forgotten: BTreeMap<&str, bool> = log
        .iter()
        .map(|row| (row.id.as_str(), row.forgotten))
        .collect();
    let mut stubbed: Vec<String> = held_payload
        .into_iter()
        .filter(|id| forgotten.get(id.as_str()) == Some(&true))
        .collect();
    stubbed.sort();
    added.sort();
    // A stub filled above that the ledger takes away here is a stub again:
    // its payload is not stored. Filled by a row moved to this side's id,
    // it still takes the moved envelope: relabelled.
    filled.retain(|id| forgotten.get(id.as_str()) == Some(&false));
    for id in moved_whole {
        match forgotten.get(id.as_str()) == Some(&false) {
            true => filled.push(id),
            false => relabelled.push(id),
        }
    }
    // A place the row took up: its payload stored; forgotten here, its
    // envelope at least (a place held whole is listed as stubbed already).
    for id in placed_whole {
        if forgotten.get(id.as_str()) == Some(&false) {
            filled.push(id);
        } else if !stubbed.contains(&id) {
            relabelled.push(id);
        }
    }
    filled.sort();
    relabelled.sort();
    Ok(Merged {
        log,
        added,
        stubbed,
        filled,
        relabelled,
        duplicates,
        conflicts,
    })
}

/// Where a shared row stands: its audience, its side and that side's count
/// there. No two rows stand in one place.
fn place(row: &Row) -> Option<(String, String, u64)> {
    match (row.replicate, row.dseq) {
        (Replicate::Shared, Some(dseq)) => Some((row.audience.clone(), row.origin.clone(), dseq)),
        _ => None,
    }
}
