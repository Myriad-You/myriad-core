//! Placing the messages a pass begins to go over on her nodes, before it
//! goes over them: she cuts them into spans, one thing each, and puts each on
//! one of her nodes or, unsure, in the day's inbox. From the site's
//! `memory_nodes/placing.rs`, unchanged; how she is asked is the host's words
//! ([`super::Placing`]), and what she is shown and how her answer is read are
//! `myriad_nodes::place`'s.
//!
//! Each message is placed once. Nothing ends a pass here: what could not be
//! placed is placed later, by the host ([`Write::PlaceLater`]). Where the
//! time was up, or something could not be read or written, or does not hold
//! to the rules of her nodes, that is all of it, and no node is said to be
//! used; where only her answer, or what they asked her not to keep, could not
//! be had, it is what was not on her nodes already, and the nodes the rest is
//! on are.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use myriad_merope::diary::compact_summary;
use myriad_merope::topics::{self, Topic};
use myriad_nodes::place::{self, Candidate, Fallback, Item, Label, PrepareInput, ReadInput};
use myriad_nodes::stands::StillSo;
use myriad_nodes::{BODY_VERSION, NodeError, SaidBy, entries::row_id_from, key};
use serde::Serialize;
use serde_json::{Value, json};

use super::super::not_to_keep::{NotToKeep, Of};
use super::super::step::{Ask, Deadline, Note, Shape, Voice};
use super::knows::topic;
use super::nodes::Placement;
use super::port::OnLane;
use super::{Kind, Message, Moment, Node, Pass};

/// All of it, at most: with what they asked her not to keep told of it
/// first.
const WITHIN: Duration = Duration::from_secs(15);
/// Asking her where it goes, at most.
const TIMEOUT: Duration = Duration::from_secs(10);
/// Tokens of an answer: at most 675 measured, thinking included.
const OUTPUT: u32 = 1536;
/// A span on a node, among its rows.
const SPAN: &str = "node.span";

/// What is written outside what commits a pass, each in one of its own.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "what",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Write {
    /// On her nodes of `audience`, by her while her mind is held: all of it,
    /// or none. A row there already is left as it is.
    OnNodes {
        audience: String,
        rows: Vec<Row>,
        inbox: Vec<InInbox>,
    },
    /// Their talk said from `from` until `until` is to be placed later, with
    /// what was before. Whether that is written changes nothing here.
    PlaceLater { from: Moment, until: Moment },
    /// On her nodes of `audience`, by her while her mind is held, and where
    /// the memories that puts there are put: all of it, or none. Told of by
    /// how many of `rows` are written now
    /// ([`super::super::step::Got::WroteRows`]), a row there already left as
    /// it is and none of them. With `unlessBuilt`, those on a node one of hers
    /// stands on by now are left out.
    PutOnNodes {
        audience: String,
        rows: Vec<Row>,
        placements: Vec<Placement>,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        unless_built: bool,
    },
    /// What rests on a memory they took back, gone from her nodes of
    /// `audience`.
    TakenBack { audience: String },
    /// `node` came to nothing as it was built, holding the entries `seen`
    /// tells of. As of the two after it, whether that is written changes
    /// nothing here.
    BuiltEmpty {
        audience: String,
        node: String,
        seen: String,
    },
    /// Each item these rows started is seen to hold, by the memories it rests
    /// on; not one that is not there.
    StandingStarted { audience: String, rows: Vec<Row> },
    /// `memory` was put to these and left them standing.
    StandingSeen {
        audience: String,
        memory: String,
        still: Vec<StillSo>,
    },
}

/// A row of hers on one of her nodes.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    pub id: String,
    pub node: String,
    pub kind: String,
    pub body: Value,
}

/// What she was unsure where to put, in the inbox of a day by her clock.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InInbox {
    /// `2026-09-21`.
    pub day: String,
    pub id: String,
    pub said_by: Vec<SaidBy>,
    pub text: String,
    pub refs: Vec<String>,
    /// When it was said.
    pub from: Moment,
    pub to: Moment,
}

/// Why a stretch, or some of it, is not on her nodes: nothing said.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NotPlaced {
    /// Its time was up.
    OutOfTime,
    /// Something could not be read or written, as the host was told.
    Failed,
    /// Something does not hold to a rule of her nodes: which.
    Refused(String),
    /// Her mind is on another device.
    MindElsewhere,
    /// Her answer did not read.
    Unread(Fallback),
}

impl From<NodeError> for NotPlaced {
    fn from(error: NodeError) -> Self {
        Self::Refused(error.to_string())
    }
}

/// From when until when some messages were said.
type Span = (Moment, Moment);

/// What placing some messages came to: the nodes they are on, and when those
/// were said that it could not place, and those past what one call is shown.
#[derive(Default)]
struct Placed {
    nodes: Vec<String>,
    missed: Option<Span>,
    left: Option<Span>,
}

impl Placed {
    fn on(nodes: Vec<String>) -> Self {
        Self {
            nodes,
            ..Self::default()
        }
    }
}

fn said_between<'a>(messages: impl IntoIterator<Item = &'a Message>) -> Option<Span> {
    (messages.into_iter())
        .map(|one| (one.at, one.at))
        .reduce(wider)
}

fn wider((from, until): Span, (other_from, other_until): Span) -> Span {
    (from.min(other_from), until.max(other_until))
}

/// What her nodes cite a message by.
fn reference(message: &Message) -> String {
    format!("message:{}", message.message)
}

/// In a talk of two, whoever is not her is its one partner.
fn said_by(message: &Message) -> SaidBy {
    match message.theirs {
        true => SaidBy::Partner,
        false => SaidBy::Her,
    }
}

/// The nodes `messages` (in order) are on, new and already placed, as they
/// are now.
pub(super) async fn placed(
    on: OnLane<'_>,
    begun: &Pass,
    site_owner: Option<i32>,
    messages: &[Message],
) -> Vec<String> {
    if messages.is_empty() || begun.owner <= 0 {
        return Vec::new();
    }
    let audience = on.kept_under(site_owner).await;
    let placing = place_in(on, begun, audience, messages);
    let came = on.cut_off_after(Deadline::Place, WITHIN, placing).await;
    let placed = (came.unwrap_or(Err(NotPlaced::OutOfTime))).unwrap_or_else(|why| {
        on.note(Note::NotPlaced { why });
        Placed {
            missed: said_between(messages),
            ..Placed::default()
        }
    });
    let later = [placed.missed, placed.left].into_iter().flatten();
    if let Some((from, until)) = later.reduce(wider) {
        on.write(|| Write::PlaceLater { from, until }).await;
    }
    placed.nodes
}

async fn place_in(
    on: OnLane<'_>,
    begun: &Pass,
    audience: &str,
    messages: &[Message],
) -> Result<Placed, NotPlaced> {
    let all = messages.iter().map(|one| one.message.clone()).collect();
    let already = on.on_nodes(audience, all).await?;
    let mut used: Vec<String> = Vec::new();
    for node in already.values().flatten() {
        if let Some(node) = on.landing(audience, node).await?
            && !used.contains(node)
        {
            used.push(node.clone());
        }
    }
    let fresh: Vec<&Message> = (messages.iter())
        .filter(|one| !already.contains_key(&one.message))
        .collect();
    if fresh.is_empty() {
        return Ok(Placed::on(used));
    }
    if !on.hold_mind().await {
        let why = NotPlaced::MindElsewhere;
        on.note(Note::NotPlaced { why });
        return Ok(Placed::on(used));
    }
    let placed = place_fresh(on, begun, audience, fresh, used).await;
    on.let_go_mind();
    placed
}

/// Which of `fresh`, by its place, has any of what they asked her not to
/// keep in it; none, that could not be told.
async fn not_kept(on: OnLane<'_>, owner: i32, fresh: &[&Message]) -> Option<BTreeSet<usize>> {
    let asked = on.asked_not_to_keep().await.ok()?;
    if asked.is_empty() {
        return Some(BTreeSet::new());
    }
    let told = NotToKeep {
        owner,
        asked: asked.iter().map(|one| compact_summary(&one.text)).collect(),
        who: None,
        items: fresh.iter().map(|one| one.text.clone()).collect(),
        of: Of::Again,
        timed: false,
    };
    let told = on.not_to_keep(told, Duration::ZERO).await.told.ok()?;
    Some(told.out.into_iter().chain(told.untold).collect())
}

/// `fresh` placed while her mind is held, `used` being the nodes the rest is
/// on.
async fn place_fresh(
    on: OnLane<'_>,
    begun: &Pass,
    audience: &str,
    mut fresh: Vec<&Message>,
    mut used: Vec<String>,
) -> Result<Placed, NotPlaced> {
    let missed = |fresh: &[&Message], nodes| Placed {
        nodes,
        missed: said_between(fresh.iter().copied()),
        left: None,
    };
    // What they asked her not to keep is put nowhere, the whole of a line
    // with any of it; not told which, none is placed yet.
    let Some(not_kept) = not_kept(on, begun.owner, &fresh).await else {
        return Ok(missed(&fresh, used));
    };
    let mut at = 0..;
    fresh.retain(|_| at.next().is_some_and(|place| !not_kept.contains(&place)));
    if fresh.is_empty() {
        return Ok(Placed::on(used));
    }
    let talk: Vec<&str> = fresh.iter().map(|one| one.text.as_str()).collect();
    let nodes = on.nodes(audience).await.ok_or(NotPlaced::Failed)?;
    let prepared = place::prepare(PrepareInput {
        items: (fresh.iter())
            .map(|one| Item {
                id: reference(one),
                said_by: said_by(one),
                text: one.text.clone(),
            })
            .collect(),
        candidates: candidates(&talk.join("\n"), nodes)?,
    })?;
    // Past what one call is shown: placed later, from the first not shown.
    let left = said_between(fresh.iter().skip(prepared.taken).copied());
    let answer = on.ask(|| Ask {
        operation: "memory_node_place",
        voice: Voice::Judge,
        owner: begun.owner,
        source: "merope",
        shape: Shape::ByProvider,
        read_by_asker: false,
        cached: None,
        output_at_most: Some(OUTPUT),
        within: TIMEOUT,
        cut_after: None,
        system: begun.placing.system.clone(),
        input: input(&prepared),
        schema_name: "node_place",
        schema: begun.placing.schema.clone(),
    });
    let Ok(answer) = answer.await else {
        return Ok(missed(&fresh, used));
    };
    let read = place::read(ReadInput {
        items: prepared.items.iter().map(|item| item.id.clone()).collect(),
        candidates: (prepared.candidates.iter())
            .map(|note| Label {
                label: note.label.clone(),
                id: note.id.clone(),
            })
            .collect(),
        output: answer.to_string(),
    })?;
    if let Some(why) = read.fallback {
        let why = NotPlaced::Unread(why);
        on.note(Note::NotPlaced { why });
        return Ok(missed(&fresh, used));
    }
    let now = on.now().await;
    let today = on.her_clock(vec![now], "%Y-%m-%d").await.concat();
    let by_ref: BTreeMap<String, &Message> =
        fresh.iter().map(|one| (reference(one), *one)).collect();
    let (mut rows, mut inbox) = (Vec::new(), Vec::new());
    for span in read.spans {
        let of: Vec<&Message> = (span.items.iter())
            .filter_map(|reference| by_ref.get(reference).copied())
            .collect();
        let (Some(first), Some(last)) = (of.first(), of.last()) else {
            continue;
        };
        let who: BTreeSet<SaidBy> = of.iter().map(|one| said_by(one)).collect();
        let who = Vec::from_iter(who);
        let mut refs: Vec<String> = of.iter().map(|one| reference(one)).collect();
        refs.sort();
        let (id, from, to) = (reference(first), first.at, last.at);
        match span.node {
            Some(node) => {
                rows.push(Row {
                    id: row_id_from(SPAN, &node, &id, ""),
                    node: node.clone(),
                    kind: SPAN.into(),
                    body: json!({
                        "version": BODY_VERSION, "sync": "shared",
                        "saidBy": who, "audience": audience, "text": span.gist,
                        "refs": refs, "from": from, "to": to,
                    }),
                });
                if !used.contains(&node) {
                    used.push(node);
                }
            }
            None => inbox.push(InInbox {
                day: today.clone(),
                id,
                said_by: who,
                text: span.gist,
                refs,
                from,
                to,
            }),
        }
    }
    let write = || Write::OnNodes {
        audience: audience.to_string(),
        rows,
        inbox,
    };
    match on.write(write).await {
        true => Ok(Placed {
            nodes: used,
            missed: None,
            left,
        }),
        false => Err(NotPlaced::Failed),
    }
}

/// Of `nodes`, those `talk` most likely goes on, no person's.
fn candidates(talk: &str, nodes: &[Node]) -> Result<Vec<Candidate>, NotPlaced> {
    let known: Vec<&Node> = (nodes.iter())
        .filter(|node| node.kind != Kind::Person)
        .collect();
    let topics: Vec<Topic> = known.iter().map(|node| topic(node)).collect();
    (topics::offered(talk, &topics).into_iter())
        .map(|at| {
            let node = known[at];
            let kind = match node.kind {
                Kind::Topic | Kind::Untold => key::Kind::Topic,
                Kind::Task => key::Kind::Task,
                Kind::Person => key::Kind::Person,
                Kind::Other => {
                    let what = "a node's kind is not one the core reads";
                    return Err(NotPlaced::Refused(what.into()));
                }
            };
            Ok(Candidate {
                id: node.id.clone(),
                kind,
                name: node.name.clone(),
                summary: String::new(),
            })
        })
        .collect()
}

fn input(prepared: &place::Prepared) -> String {
    let talk = prepared.items.iter().map(|item| {
        json!({
            "n": item.n, "saidBy": item.said_by, "text": item.text,
        })
    });
    let notes = prepared.candidates.iter().map(|note| {
        let mut shown = json!({"label": note.label, "kind": note.kind, "name": note.name});
        if !note.summary.is_empty() {
            shown["summary"] = json!(note.summary);
        }
        shown
    });
    json!({
        "talk": talk.collect::<Vec<_>>(),
        "notes": notes.collect::<Vec<_>>(),
    })
    .to_string()
}
