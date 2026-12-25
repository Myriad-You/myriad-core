//! How their life stands now, by the facts a stretch kept: on a node none of
//! hers ever stood on, first how it stood before them, then what they change.
//! What is asked, how an answer is read and the rows it makes are
//! `myriad_nodes::stands`'; here is what is read for it, and in what order.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::Duration;

use myriad_merope::diary::compact_summary;
use myriad_nodes::body::MEMORY_REF;
use myriad_nodes::node_id;
use myriad_nodes::stands::{
    self, BatchStepInput, BatchStepReadInput, BuildDueInput, BuildInput, BuildReadInput, FactIn,
    KnownIn, Left, NodeIn, PersonIn, RowOut, StepInput, StepPrepared, StepReadInput, StillSo,
};
use serde_json::Value;

use super::super::super::queue::{MAX_ATTEMPTS, again_in};
use super::super::super::step::{Ask, Cached, Kept, Shape, Voice};
use super::super::port::OnLane;
use super::super::{Moment, Row, Write};
use super::{Begun, Fact, Head, Told, Why};

/// An answer, at most.
const TIMEOUT: Duration = Duration::from_secs(45);
/// How its system prompt is cached: the same throughout.
const CACHED: Cached = Cached {
    until: None,
    session: "memory-standing",
    kept: Kept::Minutes,
};

/// One thing asked, by what it is called, and tokens of its answer at most,
/// thinking included.
struct Of {
    operation: &'static str,
    schema_name: &'static str,
    output: u32,
}

/// A node's first building: at most 1,332 measured.
const BUILD: Of = Of {
    operation: "memory_standing_build",
    schema_name: "standing_build",
    output: 3072,
};
/// One fact: at most 1,002 measured.
const STEP: Of = Of {
    operation: "memory_standing_step",
    schema_name: "standing_step",
    output: 2048,
};
/// Several facts at once.
const BATCH: Of = Of {
    operation: "memory_standing_step",
    schema_name: "standing_step_batch",
    output: 3072,
};

/// How `facts`, where they go already, change how their life stands: how
/// many rows are written of it.
pub(super) async fn after(on: OnLane<'_>, begun: &Begun, facts: &[Fact]) -> Result<usize, Why> {
    let audience = begun.audience.as_str();
    // What rests on a memory they took back goes before anything is read
    // here, also where nothing was kept: forgetting never reached it if it
    // was taken back on another of her ends.
    let taken_back = || Write::TakenBack {
        audience: audience.to_string(),
    };
    if !on.write(taken_back).await {
        return Err(Why::Failed);
    }
    if facts.is_empty() {
        return Ok(0);
    }
    // A node a fact is put on that none of hers ever stood on: first how
    // things stood there before this stretch, so what it changes is changed,
    // not only started.
    let mut touched: Vec<String> = Vec::new();
    for fact in facts {
        for node in put_on(on, &fact.memory).await? {
            if !touched.contains(&node) {
                touched.push(node);
            }
        }
    }
    let standing = on.standing_on(audience, &touched).await?;
    let due = stands::build_due(&BuildDueInput {
        nodes: standing.to_vec(),
    });
    let mut written = 0;
    if due.due {
        written += build(on, begun, facts, &due.nodes).await?;
    }
    // Read again after what was built.
    let heads: HashMap<&str, &Head> = (on.heads(audience).await?.iter())
        .map(|head| (head.id.as_str(), head))
        .collect();
    written += match facts {
        [fact] => one(on, begun, fact, &heads).await?,
        facts => several(on, begun, facts, &heads).await?,
    };
    Ok(written)
}

/// The node `memory` is on, if it is on one.
async fn put_on(on: OnLane<'_>, memory: &str) -> Result<Vec<String>, Why> {
    let place = on.place_of(memory).await?;
    Ok((place.and_then(|place| place.node.clone()))
        .into_iter()
        .collect())
}

/// The days some memories were learned, by her clock.
async fn days(on: OnLane<'_>, learned: &BTreeMap<String, Moment>) -> BTreeMap<String, String> {
    if learned.is_empty() {
        return BTreeMap::new();
    }
    let days = on.her_clock(learned.values().copied().collect(), "%Y-%m-%d");
    learned.keys().cloned().zip(days.await).collect()
}

/// The answer to what `prepared` asks; none where there is nothing to ask,
/// or no answer came: what could not be asked is asked again after a wait,
/// as often and after as long as a stretch is tried again.
async fn ask<'a>(on: OnLane<'a>, owner: i32, of: &Of, prepared: &StepPrepared) -> Option<&'a str> {
    if prepared.skip {
        return None;
    }
    let operation = of.operation;
    for asked in 1..=MAX_ATTEMPTS {
        if asked > 1 {
            let long = again_in(asked - 1).unsigned_abs();
            on.wait(Duration::from_secs(long)).await;
        }
        let answer = on.ask(|| Ask {
            operation,
            voice: Voice::Judge,
            owner,
            source: "merope",
            shape: Shape::ByProvider,
            read_by_asker: false,
            cached: Some(CACHED),
            output_at_most: Some(of.output),
            within: TIMEOUT,
            cut_after: None,
            system: prepared.system.clone(),
            input: prepared.input.clone(),
            schema_name: of.schema_name,
            schema: prepared.schema.clone(),
        });
        if let Ok(answer) = answer.await {
            return Some(answer);
        }
        let last = asked == MAX_ATTEMPTS;
        let asked = usize::from(asked);
        on.tell(match last {
            false => Told::AskedAgain { operation, asked },
            true => Told::Unanswered { operation, asked },
        });
    }
    None
}

/// The memories the entries of a node cite.
fn memories_on(folded: &Value) -> Vec<String> {
    let entries = folded["entries"].as_array().into_iter().flatten();
    entries
        .flat_map(|entry| entry["refs"].as_array().into_iter().flatten())
        .filter_map(|cited| cited.as_str()?.strip_prefix(MEMORY_REF))
        .map(str::to_string)
        .collect()
}

/// How things stood on each of `due` before `facts`, from what she knew
/// there. How many rows are written.
async fn build(
    on: OnLane<'_>,
    begun: &Begun,
    facts: &[Fact],
    due: &[String],
) -> Result<usize, Why> {
    let audience = begun.audience.as_str();
    let mut written = 0;
    for head in on.heads(audience).await? {
        if !matches!(head.kind.as_deref(), Some("topic") | Some("person"))
            || !due.contains(&head.id)
        {
            continue;
        }
        let Some(folded) = on.folded(audience, &head.id).await? else {
            continue;
        };
        // Kept with one built to nothing, so it is told when that changes.
        let empty = || Write::BuiltEmpty {
            audience: audience.to_string(),
            node: head.id.clone(),
            seen: stands::seen(folded),
        };
        let memories = memories_on(folded);
        let held = (on.still_held(&memories).await?.iter())
            // The step after reads those as new.
            .filter(|held| !facts.iter().any(|fact| fact.memory == **held))
            .cloned()
            .collect();
        let learned = on.learned_on(&memories).await?;
        let input = BuildInput {
            node: NodeIn {
                id: head.id.clone(),
                name: head.name.clone(),
                kind: head.kind.clone(),
                folded: folded.clone(),
            },
            held,
            learned: days(on, learned).await,
        };
        let prepared = stands::build_prepare(input.clone())?;
        // Nothing on it but these facts, or nothing held: not kept as built
        // to nothing, for the step after reads them.
        if prepared.skip {
            continue;
        }
        let building = true;
        let Some(output) = ask(on, begun.owner, &BUILD, &prepared).await else {
            on.tell(Told::NoAnswer { building });
            continue;
        };
        let read = stands::build_read(BuildReadInput {
            output: output.to_string(),
            sync: on.sync_now().await.clone(),
            node: input.node,
            held: input.held,
            learned: input.learned,
        })?;
        if read.unreadable {
            on.tell(Told::Unreadable { building });
            on.write(empty).await;
            continue;
        }
        if !read.dropped.is_empty() {
            on.tell(Told::ItemsLeftOut {
                node: head.id.clone(),
                kept: read.rows.len(),
                dropped: read.dropped,
            });
        }
        if read.rows.is_empty() {
            on.write(empty).await;
            continue;
        }
        let rows: Vec<Row> = read.rows.into_iter().map(row).collect();
        written += write(on, audience, rows.clone(), building).await;
        // Whichever of them is there now is seen to hold.
        on.write(|| Write::StandingStarted {
            audience: audience.to_string(),
            rows,
        })
        .await;
    }
    Ok(written)
}

fn row(row: RowOut) -> Row {
    Row {
        id: row.id,
        node: row.node,
        kind: row.kind,
        body: row.body,
    }
}

/// `rows` written a node at a time: a node that cannot take its rows leaves
/// the others. A node's first building is left out whole on one that one of
/// hers stands on by the time it is written. How many are written.
async fn write(on: OnLane<'_>, audience: &str, rows: Vec<Row>, building: bool) -> usize {
    let mut by_node: Vec<(String, Vec<Row>)> = Vec::new();
    for row in rows {
        match by_node.iter_mut().find(|(node, _)| *node == row.node) {
            Some((_, rows)) => rows.push(row),
            None => by_node.push((row.node.clone(), vec![row])),
        }
    }
    let mut written = 0;
    for (node, rows) in by_node {
        let of = rows.len();
        match on.put_on(audience, rows, Vec::new(), building).await {
            Some(0) if building => {}
            Some(_) => written += of,
            None => on.tell(Told::NotWritten { node }),
        }
    }
    written
}

/// What `fact` brings to mind, none of `facts`, each by its memory and with
/// the nodes it is on.
async fn reminded_of(
    on: OnLane<'_>,
    facts: &[Fact],
    fact: &Fact,
) -> Result<Vec<(String, KnownIn)>, Why> {
    let mut known = Vec::new();
    for one in on.reminded_of(&fact.text, stands::KNOWN * 2).await? {
        if facts.iter().any(|fact| fact.memory == one.id) {
            continue;
        }
        let text = compact_summary(&one.text);
        let there = put_on(on, &one.id).await?;
        known.push((one.id.clone(), KnownIn { text, on: there }));
    }
    Ok(known)
}

/// The nodes a step is given: those `near` (the facts are on them, or what
/// they bring to mind is), then all others of hers still there, by id; her
/// own never. With none near, none at all.
fn nodes_of(audience: &str, near: &[String], heads: &HashMap<&str, &Head>) -> Vec<String> {
    let her = node_id(audience, "her").ok();
    let is_her = |id: &str| {
        her.as_deref() == Some(id)
            || (heads.get(id)).is_some_and(|head| head.key.as_deref() == Some("her"))
    };
    let mut seen = BTreeSet::new();
    let mut nodes: Vec<String> = (near.iter())
        .filter(|id| !is_her(id) && seen.insert(id.as_str()))
        .cloned()
        .collect();
    if nodes.is_empty() {
        return nodes;
    }
    let gone = ["absorbed", "forgotten", "retracted", "dormant", "set_aside"];
    let others: BTreeSet<&str> = (heads.values())
        .filter(|head| !gone.contains(&head.status.as_str()))
        .map(|head| head.id.as_str())
        .filter(|id| !is_her(id) && !seen.contains(id))
        .collect();
    nodes.extend(others.into_iter().map(str::to_string));
    nodes
}

async fn folded(
    on: OnLane<'_>,
    audience: &str,
    near: &[String],
    heads: &HashMap<&str, &Head>,
) -> Result<Vec<NodeIn>, Why> {
    let nodes = nodes_of(audience, near, heads);
    let folded = on.all_folded(audience, &nodes).await?;
    Ok((nodes.into_iter())
        .filter_map(|id| {
            let folded = folded.get(&id)?.clone();
            let head = heads.get(id.as_str());
            Some(NodeIn {
                name: head.and_then(|head| head.name.clone()),
                kind: head.and_then(|head| head.kind.clone()),
                id,
                folded,
            })
        })
        .collect())
}

/// The people of theirs she keeps a node for, each with its other names, by
/// node id: a fact naming one of them another way still changes what stands
/// of them. A node gone names no one.
fn people(heads: &HashMap<&str, &Head>) -> Vec<PersonIn> {
    let gone = ["absorbed", "forgotten", "retracted"];
    let people: BTreeMap<&str, PersonIn> = (heads.values())
        .filter(|head| head.kind.as_deref() == Some("person"))
        .filter(|head| !gone.contains(&head.status.as_str()))
        .filter_map(|head| {
            let person = PersonIn {
                name: head.name.clone()?,
                aliases: head.aliases.clone(),
            };
            Some((head.id.as_str(), person))
        })
        .collect();
    people.into_values().collect()
}

fn fact_in(fact: &Fact, on: Vec<String>, learned: &BTreeMap<String, String>) -> FactIn {
    let happened = fact.standing.happened.as_ref();
    FactIn {
        memory: fact.memory.clone(),
        text: fact.text.clone(),
        happened: happened.map(|happened| happened.from.clone()),
        learned: learned.get(&fact.memory).cloned(),
        replaced: fact.replaced,
        on,
    }
}

/// The answer to what is asked of the facts, with how its rows are marked;
/// none, nothing is written, and that is told.
async fn answered(
    on: OnLane<'_>,
    owner: i32,
    of: &Of,
    prepared: &StepPrepared,
) -> Option<(String, myriad_nodes::Sync)> {
    let Some(output) = ask(on, owner, of, prepared).await else {
        if !prepared.skip {
            on.tell(Told::NoAnswer { building: false });
        }
        return None;
    };
    Some((output.to_string(), on.sync_now().await.clone()))
}

fn tell_left(on: OnLane<'_>, memory: Option<&Fact>, left: Vec<Left>) {
    if !left.is_empty() {
        let memory = memory.map(|fact| fact.memory.clone());
        on.tell(Told::LeftAsItIs { memory, left });
    }
}

/// What one fact changes, read alone.
async fn one(
    on: OnLane<'_>,
    begun: &Begun,
    fact: &Fact,
    heads: &HashMap<&str, &Head>,
) -> Result<usize, Why> {
    let audience = begun.audience.as_str();
    let own = put_on(on, &fact.memory).await?;
    let facts = std::slice::from_ref(fact);
    let known: Vec<KnownIn> = (reminded_of(on, facts, fact).await?.into_iter())
        .take(stands::KNOWN)
        .map(|(_, known)| known)
        .collect();
    let near: Vec<String> = (own.iter())
        .chain(known.iter().flat_map(|known| &known.on))
        .cloned()
        .collect();
    let nodes = folded(on, audience, &near, heads).await?;
    let memory = vec![fact.memory.clone()];
    let learned = days(on, on.learned_on(&memory).await?).await;
    let step = StepInput {
        fact: fact_in(fact, own, &learned),
        known,
        nodes,
        people: people(heads),
    };
    let prepared = stands::step_prepare(step.clone())?;
    let Some((output, sync)) = answered(on, begun.owner, &STEP, &prepared).await else {
        return Ok(0);
    };
    let read = stands::step_read(StepReadInput {
        output,
        sync,
        fact: step.fact,
        known: step.known,
        nodes: step.nodes,
        people: step.people,
    })?;
    if read.unreadable {
        on.tell(Told::Unreadable { building: false });
        return Ok(0);
    }
    tell_left(on, Some(fact), read.left);
    let rows = read.rows.into_iter().map(row).collect();
    let written = write(on, audience, rows, false).await;
    on.write(|| Write::StandingSeen {
        audience: audience.to_string(),
        memory: fact.memory.clone(),
        still: read.still_so,
    })
    .await;
    Ok(written)
}

/// What each fact of `own` brings to mind, in turn, the first of each before
/// the second of any, up to as many as a step is shown; those of a fact on
/// no node first, or what is on one would leave them no room.
fn in_turn(own: &[Vec<String>], reminded: &[Vec<(String, KnownIn)>]) -> Vec<KnownIn> {
    let (nowhere, placed): (Vec<usize>, Vec<usize>) =
        (0..own.len()).partition(|at| own[*at].is_empty());
    let order = Vec::from_iter(nowhere.into_iter().chain(placed));
    let longest = reminded.iter().map(Vec::len).max().unwrap_or(0);
    let mut seen = BTreeSet::new();
    (0..longest)
        .flat_map(|round| order.iter().filter_map(move |at| reminded[*at].get(round)))
        .filter(|(memory, _)| seen.insert(memory.as_str()))
        .map(|(_, known)| known.clone())
        .take(stands::KNOWN)
        .collect()
}

/// What several facts of one stretch change, read together.
async fn several(
    on: OnLane<'_>,
    begun: &Begun,
    facts: &[Fact],
    heads: &HashMap<&str, &Head>,
) -> Result<usize, Why> {
    let audience = begun.audience.as_str();
    let mut own: Vec<Vec<String>> = Vec::with_capacity(facts.len());
    let mut reminded = Vec::with_capacity(facts.len());
    for fact in facts {
        own.push(put_on(on, &fact.memory).await?);
        reminded.push(reminded_of(on, facts, fact).await?);
    }
    let known = in_turn(&own, &reminded);
    let near: Vec<String> = (own.iter().flatten())
        .chain(known.iter().flat_map(|known| &known.on))
        .cloned()
        .collect();
    let nodes = folded(on, audience, &near, heads).await?;
    let memories: Vec<String> = facts.iter().map(|fact| fact.memory.clone()).collect();
    let learned = days(on, on.learned_on(&memories).await?).await;
    let batch = BatchStepInput {
        facts: (facts.iter().zip(own))
            .map(|(fact, on)| fact_in(fact, on, &learned))
            .collect(),
        known,
        nodes,
        people: people(heads),
    };
    let prepared = stands::step_batch_prepare(batch.clone())?;
    let Some((output, sync)) = answered(on, begun.owner, &BATCH, &prepared).await else {
        return Ok(0);
    };
    let read = stands::step_batch_read(BatchStepReadInput {
        output,
        sync,
        facts: batch.facts,
        known: batch.known,
        nodes: batch.nodes,
        people: batch.people,
    })?;
    if read.unreadable {
        on.tell(Told::Unreadable { building: false });
        return Ok(0);
    }
    tell_left(on, None, read.left);
    let mut seen: Vec<(String, Vec<StillSo>)> = Vec::new();
    for one in read.still_so {
        let item = StillSo {
            node: one.node,
            item: one.item,
        };
        match seen.iter_mut().find(|(memory, _)| *memory == one.memory) {
            Some((_, still)) if still.contains(&item) => {}
            Some((_, still)) => still.push(item),
            None => seen.push((one.memory, vec![item])),
        }
    }
    let rows = read.rows.into_iter().map(row).collect();
    let written = write(on, audience, rows, false).await;
    for (memory, still) in seen {
        on.write(|| Write::StandingSeen {
            audience: audience.to_string(),
            memory,
            still,
        })
        .await;
    }
    Ok(written)
}
