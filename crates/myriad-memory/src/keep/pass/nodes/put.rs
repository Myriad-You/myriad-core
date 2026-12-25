//! Each fact a stretch kept for good, put where it goes: which memory it
//! became, where that goes, and the rows that put it there, a node at a
//! time.

use std::collections::BTreeMap;

use myriad_merope::diary::compact_summary;
use myriad_merope::topics::{self, GoesUnder};
use myriad_nodes::entries::{self, FactRowsInput, Placement as Goes, Start};
use myriad_nodes::{SaidBy, Sync, node_id};

use super::super::knows::topic;
use super::super::port::OnLane;
use super::super::{Kind, Node, Row};
use super::{Committed, Fact, How, Place, Placement, Putting, Told, Why};

/// Where going over a stretch put a fact, on her nodes' side.
fn as_settled(goes: &GoesUnder) -> Goes {
    match goes {
        GoesUnder::Nowhere => Goes::Nowhere,
        GoesUnder::AboutThem => Goes::AboutThem,
        GoesUnder::New { name, aliases } => Goes::Start {
            name: name.clone(),
            aliases: aliases.clone(),
        },
    }
}

/// Where one that takes the place of what was put `there` goes: there.
fn as_before(there: &Place) -> Goes {
    match (there.how, &there.node) {
        (How::About, _) => Goes::AboutThem,
        (How::Node, Some(node)) => Goes::Node { node: node.clone() },
        _ => Goes::Nowhere,
    }
}

/// The memories `committed` became, each once, and where it goes: one that
/// took the place of something she knew, where that was, whatever was
/// decided. One not found, or told no place, is not among them.
pub(super) async fn found(on: OnLane<'_>, committed: &[Committed]) -> Result<Vec<Putting>, Why> {
    let kept = on.kept_about_them().await?;
    let mut facts: Vec<Putting> = Vec::new();
    for one in committed {
        let holds = |row: &&super::Kept| row.for_good && compact_summary(&row.text) == one.fact;
        let Some(holder) = kept.iter().find(holds) else {
            continue;
        };
        if facts.iter().any(|kept| kept.fact.memory == holder.id) {
            continue;
        }
        let before = on.place_before(&holder.id).await?;
        let goes = match before {
            Some(there) => Some(as_before(there)),
            None => one.topic.as_ref().map(as_settled),
        };
        if let Some(goes) = goes {
            facts.push(Putting {
                fact: Fact {
                    memory: holder.id.clone(),
                    text: holder.text.clone(),
                    standing: one.standing.clone(),
                    replaced: before.is_some(),
                },
                // In a talk of two, whoever is not her is its one partner.
                said_by: match holder.hers {
                    true => SaidBy::Her,
                    false => SaidBy::Partner,
                },
                goes,
            });
        }
    }
    Ok(facts)
}

/// A node there already (its key), or one to start.
#[derive(Clone)]
enum Target {
    Key(String),
    Start(Start),
}

/// The key of the node `id`, if it is one of those there.
fn key_of(nodes: &[Node], id: &str) -> Option<Target> {
    let node = nodes.iter().find(|node| node.id == id)?;
    node.key.clone().map(Target::Key)
}

type Lands = Option<(String, Target, How)>;

/// Where `goes` puts a fact; none for nowhere, or a node gone with nothing
/// in its place (left to be placed).
async fn target(
    on: OnLane<'_>,
    audience: &str,
    their_key: &str,
    nodes: &[Node],
    goes: &Goes,
) -> Result<Lands, Why> {
    let there = |node: &String| Some((node.clone(), key_of(nodes, node)?, How::Node));
    match goes {
        Goes::Nowhere => Ok(None),
        Goes::Node { node } => Ok(on.where_now(audience, node).await?.and_then(there)),
        Goes::Start { name, aliases } => {
            let kept =
                |node: &&Node| node.kind == Kind::Topic && topics::goes_by(name, &topic(node));
            if let Some(node) = nodes.iter().find(kept)
                && let Some(key) = &node.key
            {
                return Ok(Some((node.id.clone(), Target::Key(key.clone()), How::Node)));
            }
            let start = |key| Start {
                key,
                name: name.clone(),
                aliases: aliases.clone(),
            };
            let key = entries::topic_key(audience, name)?;
            let id = node_id(audience, &key)?;
            if on.folded(audience, &id).await?.is_none() {
                return Ok(Some((id, Target::Start(start(None)), How::Node)));
            }
            // Kept under that key, and gone into another since: there.
            match on.where_now(audience, &id).await? {
                Some(node) if *node == id => Ok(Some((id, Target::Key(key), How::Node))),
                Some(node) => Ok(there(node)),
                // Forgotten under that name: a topic of its own now.
                None => {
                    let key = on.new_topic_key().await.to_string();
                    let id = node_id(audience, &key)?;
                    Ok(Some((id, Target::Start(start(Some(key))), How::Node)))
                }
            }
        }
        Goes::AboutThem => {
            let key = their_key.to_string();
            let id = node_id(audience, &key)?;
            if on.folded(audience, &id).await?.is_some() {
                return Ok(Some((id, Target::Key(key), How::About)));
            }
            let start = Start {
                key: Some(key),
                name: on.their_name().await?.to_string(),
                aliases: Vec::new(),
            };
            Ok(Some((id, Target::Start(start), How::About)))
        }
    }
}

/// `facts` put on her nodes of `audience`, as hers; how many were placed.
/// One already placed is left where it is.
pub(super) async fn put(
    on: OnLane<'_>,
    audience: &str,
    their_key: &str,
    facts: &[Putting],
) -> Result<usize, Why> {
    let nodes = on.her_nodes(audience).await?;
    let mut nowhere: Vec<Placement> = Vec::new();
    let mut groups: BTreeMap<String, (Target, How, Vec<&Putting>)> = BTreeMap::new();
    for one in facts {
        if on.place_of(&one.fact.memory).await?.is_some() {
            continue;
        }
        match target(on, audience, their_key, nodes, &one.goes).await? {
            Some((node, target, how)) => {
                let group = groups
                    .entry(node)
                    .or_insert_with(|| (target.clone(), how, Vec::new()));
                // A topic started by two facts under one name keeps the
                // other names of both.
                if let (Target::Start(kept), Target::Start(more)) = (&mut group.0, &target) {
                    kept.aliases.extend(more.aliases.iter().cloned());
                }
                group.2.push(one);
            }
            None if one.goes == Goes::Nowhere => nowhere.push(Placement {
                memory: one.fact.memory.clone(),
                at: Place {
                    how: How::Nowhere,
                    node: None,
                },
            }),
            None => {}
        }
    }
    let mut placed = nowhere.len();
    // With none of them there is nothing in it, and it is wanted all the
    // same, as the site has always asked for it.
    if on
        .put_on(audience, Vec::new(), nowhere, false)
        .await
        .is_none()
    {
        return Err(Why::Failed);
    }
    for (node, (target, how, facts)) in groups {
        let made = entries::fact_rows(rows_of(audience, target, &facts))?;
        let rows = (made.rows.into_iter())
            .map(|row| Row {
                id: row.id,
                node: made.node.clone(),
                kind: row.kind,
                body: row.body,
            })
            .collect();
        let placements = (facts.iter())
            .map(|one| Placement {
                memory: one.fact.memory.clone(),
                at: Place {
                    how,
                    node: Some(made.node.clone()),
                },
            })
            .collect();
        match on.put_on(audience, rows, placements, false).await {
            Some(_) => placed += facts.len(),
            None => on.tell(Told::NotPut { node }),
        }
    }
    Ok(placed)
}

fn rows_of(audience: &str, target: Target, facts: &[&Putting]) -> FactRowsInput {
    let (start, key) = match target {
        Target::Key(key) => (None, Some(key)),
        Target::Start(start) => (Some(start), None),
    };
    let fact = |one: &&Putting| {
        let standing = one.fact.standing.clone();
        entries::Fact {
            memory: one.fact.memory.clone(),
            text: one.fact.text.clone(),
            said_by: vec![one.said_by],
            refs: Vec::new(),
            revision: String::new(),
            audience: None,
            happened: standing.happened,
            state: standing.state,
            open: standing.open,
        }
    };
    FactRowsInput {
        audience: audience.to_string(),
        sync: Sync::Shared,
        start,
        key,
        facts: facts.iter().map(fact).collect(),
    }
}
