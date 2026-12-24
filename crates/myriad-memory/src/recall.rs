//! What comes to mind of her nodes as she answers: the host ranks what she
//! keeps for their words as it always has; `myriad_nodes::recall::pick`
//! picks from that ranking which nodes come, and which entries of each
//! (three nodes, three entries each, five of 「关于你」); what it ranked and
//! showed on none comes as it did before. Moved from the site backend
//! (`merope/memory_nodes/recall.rs` and what `merope/remembering.rs` did
//! after sharing a turn's tries out), so every end brings the same.
//!
//! - **Facts only**: what she may take as a fact ([`crate::shown`]). What
//!   was heard about them from others comes apart, as 「听说」; what was
//!   only seen does not come, though the ranking found it.
//! - **Going through all of a kind** ("which ones", "how many"): code lists
//!   every entry of the nodes of the kind their words found, once each,
//!   in the stretch of time and the state asked about
//!   (`myriad_nodes::listing`), their own words beside a fact where they
//!   add something; instead of the rest of a topic, up to 24, she counts
//!   herself.
//!
//! Pure: the audience as shown, the ranking and the time in; lines out.
//! Which rows are candidates (the audience, what is kept apart, what is
//! still held) are the host's; how a memory row reads as a line is
//! [`known::as_known`], which the host calls for each row it gives.

use std::collections::{HashMap, HashSet};
use std::fmt::Display;

use chrono::{DateTime, Datelike, TimeZone, Utc};
use myriad_merope::happened::{Happened, Range};
use myriad_merope::remembering::{self, Try};
use myriad_nodes::{
    listing::{self, ListEntry, ListInput, ListNode, RangeInput},
    recall::{self, Budget, PickEntry, PickInput, PickNode, PickStanding, Ranked},
    stands,
};
use serde::{Deserialize, Serialize};

use crate::shown::{Entry, Node, Shown, cited};

pub mod known;
pub mod since;

/// Heard pieces about them shown, at most (the native budget).
pub const HEARD: usize = 2;

/// Her own two nodes in the audience, never picked: 「关于你」 and hers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Own {
    #[serde(default)]
    pub about: Option<String>,
    #[serde(default)]
    pub her: Option<String>,
}

/// One memory row still held, as the host would write it for her when
/// nothing ranked it: the host's own reading of its rows (how she came by
/// it, the day), made for this turn.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Row {
    /// The row as a line, dated the day she learned it.
    pub line: String,
    /// Their words it was taken from, where they are their own and add
    /// something to the fact.
    #[serde(default)]
    pub quote: Option<String>,
    /// In a group, the name the row's person goes by there when they are
    /// not the one talking: what is about them is said as theirs.
    #[serde(default)]
    pub about: Option<String>,
}

/// A kept fact about another member of the group, said as theirs.
pub fn about_someone_else(content: &str, name: &str) -> String {
    format!("{content} (this is about {name}, not the one talking to you)")
}

impl Row {
    /// `text` of this row, said as whose it is.
    fn theirs(&self, text: String) -> String {
        match &self.about {
            Some(name) => about_someone_else(&text, name),
            None => text,
        }
    }
}

/// What the host's recall ranked for a turn.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Recalled {
    /// The lines found, most relevant first.
    pub named: Vec<String>,
    /// What their words brought to mind by association: shown apart, and
    /// not said again among what she knows.
    #[serde(default)]
    pub brought_to_mind: Vec<String>,
    /// Of `named`, those only filling the budget as recent context.
    #[serde(default)]
    pub recent: Vec<String>,
    /// The memory behind each line of `named`: (line, id).
    #[serde(default)]
    pub ids: Vec<(String, String)>,
    /// What they said behind a line of `named`, by line, where it was their
    /// own words; shown only going through all of it.
    #[serde(default)]
    pub said: HashMap<String, String>,
}

/// One try of a turn (their words, or one cue): what the host's recall
/// found for it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Tried {
    pub named: Vec<String>,
    #[serde(default)]
    pub recent: Vec<String>,
    #[serde(default)]
    pub ids: Vec<(String, String)>,
    #[serde(default)]
    pub said: HashMap<String, String>,
}

/// What a turn trying their words (`first`) and each cue besides (`cues`,
/// in order) recalls: the lines shared out
/// (`myriad_merope::remembering::share`; `limit` already the thorough one
/// when answering needs all of it), each with the memory it is; going
/// through all of it, their words are kept for every line any try found,
/// for what her nodes add may be one of them.
pub fn gather(first: Recalled, cues: Vec<Tried>, thorough: bool, limit: usize) -> Recalled {
    let mut tries = vec![Try {
        named: first.named.clone(),
        recent: first.recent.clone(),
    }];
    let mut ids = first.ids.clone();
    let mut said = first.said.clone();
    for cue_found in cues {
        tries.push(Try {
            named: cue_found.named,
            recent: cue_found.recent,
        });
        ids.extend(cue_found.ids);
        said.extend(cue_found.said);
    }
    let remembering::Shared { named, recent } =
        remembering::share(&tries, thorough, limit, first.brought_to_mind.len());
    let named_ids: Vec<String> = named
        .iter()
        .filter_map(|line| ids.iter().find(|(seen, _)| seen == line))
        .map(|(_, id)| id.clone())
        .collect();
    if !thorough {
        said.retain(|line, _| named.contains(line));
    }
    Recalled {
        named,
        brought_to_mind: first.brought_to_mind,
        recent,
        ids: ids
            .into_iter()
            .filter(|(_, id)| named_ids.contains(id))
            .collect(),
        said,
    }
}

/// What of the recall judgment a turn's recollection goes by.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Asked {
    /// Answering needs all she has on it.
    #[serde(default)]
    pub thorough: bool,
    /// The stretch of time the question is about, when it names one.
    #[serde(default)]
    pub range: Option<Range>,
    /// Only what is still open (true), or only what is over (false).
    #[serde(default)]
    pub open: Option<bool>,
}

/// What comes to mind.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Recollection {
    /// What she knows of them, as facts: of the nodes their words touch
    /// (each under its name), what the ranking found on none, and what she
    /// keeps of them as a person.
    pub named: Vec<String>,
    /// 「听说」: heard about them, not confirmed.
    pub heard: Vec<String>,
    /// Going through all of a kind: the list code made.
    pub listed: Option<String>,
    /// The nodes picked, by id.
    pub picked: Vec<String>,
    /// How their life stands, shown every time in a private talk: each
    /// `node name：text`, as the core chose them. None in a group.
    pub resident: Vec<String>,
    /// Thorough topics left unlisted whose kept count still exceeds what
    /// is shown: (name, given, of).
    pub not_all_here: Vec<(String, usize, usize)>,
}

/// How their life stands, as it went with a private talk: counts only.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Went {
    /// How many went with the talk.
    pub shown: usize,
    /// How many were picked that are not shown.
    pub unread: usize,
    /// How many the room left out, in the pick and here.
    pub left_out: usize,
    /// Of those, how many the days beside the words left out here.
    pub host_left_out: usize,
    /// How many were cut short.
    pub cut: usize,
}

/// A turn, as [`compose`] takes it.
#[derive(Debug, Clone, Copy)]
pub struct Turn<'a> {
    /// The audience as she may be shown it.
    pub shown: &'a Shown,
    /// Each memory row still held, as the host writes it: by id.
    pub rows: &'a HashMap<String, Row>,
    pub own: &'a Own,
    /// A private talk; not a group, where how their life stands is never
    /// said.
    pub private: bool,
    pub recalled: &'a Recalled,
    /// The recall judgment, when there was one.
    pub asked: Option<&'a Asked>,
    /// Unix microseconds.
    pub now: i64,
    /// Her zone as `myriad_nodes::listing` takes it: an IANA name or
    /// `±hh:mm`.
    pub zone_name: &'a str,
    pub budget: Budget,
    /// Heard pieces shown, at most ([`HEARD`]).
    pub heard_most: usize,
    /// Their words, by which a node not gone, with something on it, comes
    /// when they say its name or another it goes by, though the ranking
    /// found nothing on it.
    pub query: Option<&'a str>,
}

/// The ranking as the pick takes it: each memory once, most relevant
/// first, named when their words found it (not when it only fills); and
/// each memory's line.
fn ranking(recalled: &Recalled) -> (Vec<Ranked>, HashMap<String, String>) {
    let mut ranked = Vec::new();
    let mut lines = HashMap::new();
    for line in &recalled.named {
        let Some((_, id)) = recalled.ids.iter().find(|(seen, _)| seen == line) else {
            continue;
        };
        if lines.contains_key(id) {
            continue;
        }
        lines.insert(id.clone(), line.clone());
        ranked.push(Ranked {
            id: id.clone(),
            named: !recalled.recent.contains(line),
        });
    }
    (ranked, lines)
}

/// The day of `micros` in `zone`, `2026-11-15`.
fn day_of<Tz: TimeZone>(micros: i64, zone: &Tz) -> Option<String>
where
    Tz::Offset: Display,
{
    DateTime::from_timestamp_micros(micros)
        .map(|at| at.with_timezone(zone).format("%Y-%m-%d").to_string())
}

/// The line of an entry as she reads it: the ranking's own when it found
/// it, else its memory's as the host writes it, else its text; going
/// through all of it, with their words beside it. A memory whose line is
/// empty (nothing of it is left to say, `known::as_known`) is not said: never
/// its entry's text instead, which nothing was taken out of.
struct Lines<'a, Tz: TimeZone> {
    shown: &'a Shown,
    rows: &'a HashMap<String, Row>,
    ranked: HashMap<String, String>,
    said: &'a HashMap<String, String>,
    thorough: bool,
    zone: &'a Tz,
    /// The year it is as she speaks: left out of a day in it.
    year: i32,
}

impl<Tz: TimeZone> Lines<'_, Tz>
where
    Tz::Offset: Display,
{
    /// The line itself, and with its happened mark and their words beside it
    /// when shown; both empty when its memory has nothing to say.
    fn of(
        &self,
        entry_id: &str,
        text: &str,
        at: i64,
        happened: Option<&Happened>,
    ) -> (String, String) {
        let (line, said) = match self.ranked.get(entry_id) {
            Some(line) => (line.clone(), self.said.get(line).cloned()),
            None => match self.rows.get(entry_id) {
                Some(row) if row.line.trim().is_empty() => return Default::default(),
                Some(row) => (row.theirs(row.line.clone()), row.quote.clone()),
                None => {
                    let day = DateTime::from_timestamp_micros(at)
                        .unwrap_or_default()
                        .with_timezone(self.zone);
                    (format!("[{}] {}", day.format("%m-%d"), text.trim()), None)
                }
            },
        };
        let shown = match happened {
            Some(happened) => myriad_merope::speaking::with_happened(&line, happened),
            None => line.clone(),
        };
        let shown = match said.filter(|_| self.thorough) {
            Some(said) => myriad_merope::speaking::with_their_words(&shown, &said),
            None => shown,
        };
        (line, shown)
    }

    /// How one thing on `node` stands now (`node.standing` `item`), with
    /// since when ([`since`]): dated as every other line she reads, by what
    /// was said, not by when the row was written.
    fn standing(&self, node: &Node, item: &str) -> Option<(String, String)> {
        let standing = node.head.get("standing")?.get(item)?;
        let text = standing.get("value")?.get("text")?.as_str()?.trim();
        if text.is_empty() {
            return None;
        }
        let by_rule = standing.get("author").and_then(|author| author.as_str()) == Some("rule");
        let line = since::now(text, &self.since(node, item)?, by_rule);
        Some((line.clone(), line))
    }

    /// What ended on `node` ([`since::ended_lines`]): the words of each and its
    /// line, with since when and what stood before it. One resting on
    /// nothing is not said; nor one any version of which rested on a memory
    /// they took back ([`Lines::since`]): the whole line goes, what stood
    /// and what ended it.
    fn ended(&self, node: &Node) -> Vec<(String, String)> {
        let since = |item: &str| {
            let rests_on = cited(&node.head["standing"][item]["value"]["because"]);
            if rests_on.is_empty() {
                return None;
            }
            let was = self.shown.stood.get(&(node.id.clone(), item.to_string()));
            Some((self.since(node, item)?, was.cloned()))
        };
        since::ended_lines(node, since, since::MOST_ENDED)
    }

    /// Since when `item` on `node` stands or ended, as its line says it
    /// ([`since::dated`]): told the latest day she learned a memory
    /// it rests on, held or since replaced, and seen to still hold the latest
    /// day one not since corrected showed it so ([`Shown::still_so`]). None when any of them, or any
    /// an earlier version of it rested on, was taken back
    /// ([`Shown::unsaid_item`]): it is then not said at all, standing or
    /// ended.
    fn since(&self, node: &Node, item: &str) -> Option<String> {
        let standing = node.head.get("standing")?.get(item)?;
        let value = standing.get("value")?;
        let because = value.get("because").unwrap_or(&serde_json::Value::Null);
        if self.shown.unsaid_item(&node.id, item, because) {
            return None;
        }
        let learned = cited(because)
            .iter()
            .filter_map(|id| self.shown.told_of(id))
            .max();
        Some(since::dated(
            value.get("since"),
            learned,
            // Ended, it holds no longer: whatever was noted of it says
            // nothing (its notes go as it ends, but not always first).
            (value.get("ended").and_then(|ended| ended.as_bool()) != Some(true))
                .then(|| self.shown.still_so(&node.id, item))
                .flatten(),
            standing.get("at")?.as_i64()?,
            self.zone,
            self.year,
        ))
    }
}

/// The words `items` of `node`'s 「现在」 stand on, trimmed.
fn standing_texts(node: &Node, items: &[String]) -> HashSet<String> {
    items
        .iter()
        .filter_map(|item| {
            let text = node
                .head
                .get("standing")?
                .get(item)?
                .get("value")?
                .get("text")?;
            Some(text.as_str()?.trim().to_string())
        })
        .filter(|text| !text.is_empty())
        .collect()
}

/// That more stands on a node than she is shown (`left_out`, the pick's
/// count, less those the list of how their life stands shows: `elsewhere`)
/// said plainly, so she knows not all of it is in front of her.
fn more_standing(left_out: usize, elsewhere: usize) -> Option<(String, String)> {
    let left_out = left_out.saturating_sub(elsewhere);
    (left_out > 0).then(|| {
        let line = format!("now: {left_out} more about how things stand here, not shown");
        (line.clone(), line)
    })
}

/// What stands now on `node` as the fold gave it: each item of its
/// `standing`, when it was written, whether the whole of it ended, and the
/// days of the memories its version rests on (what it tells of, from the
/// entry on the node; when she learned it), by which the pick says when it
/// is due. A memory not on the node, or not held, has no days.
fn standing_of<Tz: TimeZone>(shown: &Shown, node: &Node, zone: &Tz) -> Vec<PickStanding>
where
    Tz::Offset: Display,
{
    let rests_on = |value: Option<&serde_json::Value>| -> Vec<stands::RestsOn> {
        cited(
            value
                .and_then(|value| value.get("because"))
                .unwrap_or(&serde_json::Value::Null),
        )
        .into_iter()
        .map(|id| {
            let happened = node
                .facts
                .iter()
                .find(|entry| entry.memory.as_deref() == Some(id.as_str()))
                .and_then(|entry| entry.happened.as_ref());
            stands::RestsOn {
                from: happened.map(|happened| happened.from.clone()),
                to: happened.and_then(|happened| happened.to.clone()),
                learned: shown
                    .learned_of(&id)
                    .and_then(|learned| day_of(learned, zone)),
            }
        })
        .collect()
    };
    node.head
        .get("standing")
        .and_then(|standing| standing.as_object())
        .map(|standing| {
            standing
                .iter()
                // One resting on what they took back is not hers to say:
                // the pick never counts or picks it.
                .filter(|(item, version)| {
                    !shown.unsaid_item(&node.id, item, &version["value"]["because"])
                })
                .filter_map(|(item, version)| {
                    let value = version.get("value");
                    Some(PickStanding {
                        item: item.clone(),
                        at: version.get("at")?.as_i64()?,
                        ended: value
                            .and_then(|value| value.get("ended"))
                            .and_then(|ended| ended.as_bool())
                            .unwrap_or(false),
                        text: value
                            .and_then(|value| value.get("text"))
                            .and_then(|text| text.as_str())
                            .unwrap_or_default()
                            .trim()
                            .to_string(),
                        because: value
                            .and_then(|value| value.get("because"))
                            .and_then(|because| because.as_array())
                            .map(|because| {
                                because
                                    .iter()
                                    .filter_map(|reference| reference.as_str().map(str::to_string))
                                    .collect()
                            })
                            .unwrap_or_default(),
                        rests_on: rests_on(value),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn pick_node<Tz: TimeZone>(shown: &Shown, node: &Node, zone: &Tz) -> PickNode
where
    Tz::Offset: Display,
{
    PickNode {
        id: node.id.clone(),
        name: node.name.clone(),
        aliases: node.aliases.clone(),
        status: node.status,
        gone: node.gone,
        entries: node
            .facts
            .iter()
            .filter(|entry| shown.ordinary(entry))
            .map(|entry| PickEntry {
                id: entry.id.clone(),
                at: shown.learned(entry),
            })
            .collect(),
        standing: standing_of(shown, node, zone),
    }
}

fn find<'a>(shown: &'a Shown, node: &str, id: &str) -> Option<&'a Entry> {
    shown.node(node)?.facts.iter().find(|entry| entry.id == id)
}

/// What comes to mind of the turn's audience for what its recall ranked;
/// going through all of a kind when the recall judgment says so. `zone`:
/// her zone, the one `turn.zone_name` names. With it, how their life stands
/// as it went with a private talk (none in a group, nor when the pick will
/// not take the ids: then what was ranked comes as before).
pub fn compose<Tz: TimeZone>(turn: &Turn<'_>, zone: &Tz) -> (Recollection, Option<Went>)
where
    Tz::Offset: Display,
{
    let Turn {
        shown,
        rows,
        own,
        private,
        recalled,
        asked,
        now,
        zone_name,
        budget,
        heard_most,
        query,
    } = *turn;
    let thorough = asked.is_some_and(|asked| asked.thorough);
    let (mut ranked, lines) = ranking(recalled);
    // What is on a node here but not to be taken as a fact never comes,
    // whatever found it: heard comes apart, seen not at all.
    let on_nodes: HashSet<String> = shown
        .nodes
        .iter()
        .filter(|node| !node.gone)
        .flat_map(|node| node.head["entries"].as_array().into_iter().flatten())
        .flat_map(|entry| cited(&entry["refs"]))
        .collect();
    let facts: HashSet<&str> = shown
        .nodes
        .iter()
        .flat_map(|node| node.facts.iter().map(|entry| entry.id.as_str()))
        .collect();
    ranked.retain(|one| !on_nodes.contains(&one.id) || facts.contains(one.id.as_str()));
    let at = DateTime::<Utc>::from_timestamp_micros(now).unwrap_or_default();
    let lines = Lines {
        shown,
        rows,
        ranked: lines,
        said: &recalled.said,
        thorough,
        zone,
        year: at.with_timezone(zone).year(),
    };
    let resident_chars = budget.resident_chars;
    let Ok(pick) = recall::pick(PickInput {
        ranked: ranked.clone(),
        nodes: shown
            .nodes
            .iter()
            .map(|node| pick_node(shown, node, zone))
            .collect(),
        about_them: own.about.clone(),
        her: own.her.clone(),
        thorough,
        budget,
        today: day_of(now, zone),
        query: query.map(str::to_string),
    }) else {
        // Ids the pick will not take: what was ranked, as before.
        return (
            Recollection {
                named: recalled.named.clone(),
                ..Default::default()
            },
            None,
        );
    };
    // What their words brought to mind stays there, as it always did: not
    // said again among what she knows.
    let mut named: Vec<String> = Vec::new();
    let mut push = |(line, shown): (String, String), under: &str| {
        if line.is_empty() {
            return;
        }
        let shown = if under.is_empty() {
            shown
        } else {
            format!("{under}: {shown}")
        };
        if !recalled.brought_to_mind.contains(&line) && !named.contains(&shown) {
            named.push(shown);
        }
    };
    // How their life stands, every time: in a private talk only, each
    // under its node's name with since when, as on a picked node. Within
    // the room the pick counted its words in: the days beside them are
    // counted here, and one that no longer fits is left out for the next
    // that does, as the pick leaves one out.
    let mut room = resident_chars;
    let mut host_left_out = 0usize;
    let resident: Vec<(&str, String)> = pick
        .resident
        .iter()
        .filter(|_| private)
        .filter_map(|one| {
            let node = shown.node(&one.node)?;
            let name = node.name.as_deref().unwrap_or_default().trim();
            let dated = lines.since(node, &one.item)?;
            let line = since::resident(name, &one.text, &dated);
            let chars = line.chars().count();
            if chars <= room {
                room -= chars;
                Some((one.node.as_str(), line))
            } else {
                host_left_out += 1;
                None
            }
        })
        .collect();
    // How many of a node's stands that list shows: those are not counted
    // again as left out on the node.
    let elsewhere = |node: &str| resident.iter().filter(|(on, _)| *on == node).count();
    for picked in &pick.picked {
        let node = shown.node(&picked.node);
        let name = node
            .and_then(|node| node.name.as_deref())
            .unwrap_or_default();
        // How it stands now comes before what happened on it, and an entry
        // that says the very words it stands on is not said again.
        let standing = node
            .map(|node| standing_texts(node, &picked.standing))
            .unwrap_or_default();
        for item in &picked.standing {
            if let Some(line) = node.and_then(|node| lines.standing(node, item)) {
                push(line, name);
            }
        }
        if let Some(line) = more_standing(picked.standing_left_out, elsewhere(&picked.node)) {
            push(line, name);
        }
        // And what ended on it, before the entries from when it still
        // stood; the fact that ended it is not said again as an entry.
        let ended = node.map(|node| lines.ended(node)).unwrap_or_default();
        for (_, line) in &ended {
            push((line.clone(), line.clone()), name);
        }
        for id in &picked.entries {
            if let Some(entry) = find(shown, &picked.node, id)
                && !standing.contains(entry.text.trim())
                && !ended.iter().any(|(text, _)| text == entry.text.trim())
            {
                push(
                    lines.of(id, &entry.text, entry.at, entry.happened.as_ref()),
                    name,
                );
            }
        }
    }
    for id in &pick.loose {
        if lines.ranked.contains_key(id) {
            push(lines.of(id, "", 0, None), "");
        }
    }
    if let Some(about) = &own.about {
        let standing = shown
            .node(about)
            .map(|node| standing_texts(node, &pick.about_them_standing))
            .unwrap_or_default();
        if let Some(node) = shown.node(about) {
            for item in &pick.about_them_standing {
                if let Some(line) = lines.standing(node, item) {
                    push(line, "");
                }
            }
            if let Some(line) = more_standing(pick.about_them_standing_left_out, elsewhere(about)) {
                push(line, "");
            }
        }
        for id in &pick.about_them {
            if let Some(entry) = find(shown, about, id)
                && !standing.contains(entry.text.trim())
            {
                push(
                    lines.of(id, &entry.text, entry.at, entry.happened.as_ref()),
                    "",
                );
            }
        }
    }
    let heard = own
        .about
        .as_deref()
        .and_then(|about| shown.node(about))
        .map(|node| {
            let mut heard: Vec<&Entry> = node.heard.iter().collect();
            heard.sort_by(|a, b| {
                shown
                    .learned(b)
                    .cmp(&shown.learned(a))
                    .then_with(|| a.id.cmp(&b.id))
            });
            heard
                .into_iter()
                .take(heard_most)
                .map(|entry| {
                    lines
                        .of(&entry.id, &entry.text, entry.at, entry.happened.as_ref())
                        .1
                })
                .filter(|line| !line.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let listed = thorough
        .then(|| {
            let kind: Vec<&str> = pick
                .together
                .iter()
                .map(|together| together.node.as_str())
                .collect();
            listed(shown, rows, &kind, asked?, now, zone_name)
        })
        .flatten();
    let not_all_here = if thorough {
        pick.together
            .iter()
            .filter_map(|t| {
                let node = shown.node(&t.node)?;
                let name = node.name.as_deref().unwrap_or_default().trim();
                let covered = listed.is_some() && node.kind.as_deref() != Some("person");
                let given = t.shown.saturating_sub(t.entries.len());
                (!name.is_empty() && !covered && given < t.of)
                    .then(|| (name.to_string(), given, t.of))
            })
            .collect()
    } else {
        Vec::new()
    };
    // Counts only: how many went with the talk, how many the pick chose
    // that are not shown, and how many its room left out or cut short.
    let went = private.then(|| Went {
        shown: resident.len(),
        unread: pick.resident.len() - resident.len(),
        left_out: pick.resident_left_out + host_left_out,
        host_left_out,
        cut: pick.resident_cut,
    });
    let resident = resident.into_iter().map(|(_, line)| line).collect();
    (
        Recollection {
            named,
            heard,
            listed,
            picked: pick
                .picked
                .iter()
                .map(|picked| picked.node.clone())
                .collect(),
            resident,
            not_all_here,
        },
        went,
    )
}

/// All of a kind, listed by code: every fact on `kind` (the nodes their
/// words found, in the order they rank; never a person's own node, which is
/// no kind of thing), in the stretch of time and the state `asked` names,
/// their own words beside each where they add something, and in a
/// group what is about someone else said as theirs. None when she keeps
/// nothing of it, or nothing of a kind was found.
fn listed(
    shown: &Shown,
    rows: &HashMap<String, Row>,
    kind: &[&str],
    asked: &Asked,
    now: i64,
    zone: &str,
) -> Option<String> {
    if kind.is_empty() {
        return None;
    }
    let zone = zone.to_string();
    let (from, to) = asked
        .range
        .clone()
        .and_then(|range| {
            listing::range_dates(RangeInput {
                range,
                now,
                zone: zone.clone(),
            })
            .ok()
        })
        .map_or((None, None), |dates| (dates.from, dates.to));
    let nodes = kind
        .iter()
        .filter_map(|id| shown.node(id))
        .filter(|node| node.kind.as_deref() != Some("person"))
        .map(|node| ListNode {
            id: node.id.clone(),
            gone: false,
            entries: node
                .facts
                .iter()
                .filter(|entry| shown.ordinary(entry))
                .map(|entry| {
                    let row = entry.memory.as_deref().and_then(|memory| rows.get(memory));
                    (entry, row)
                })
                // One with nothing left to say is not listed either.
                .filter(|(_, row)| row.is_none_or(|row| !row.line.trim().is_empty()))
                .map(|(entry, row)| ListEntry {
                    id: entry.row.clone(),
                    at: shown.learned(entry),
                    text: match row {
                        Some(row) => row.theirs(entry.text.clone()),
                        None => entry.text.clone(),
                    },
                    memory: entry.memory.clone(),
                    quote: row.and_then(|row| row.quote.clone()),
                    happened: entry.happened.clone(),
                    state: entry.state.clone(),
                    open: entry.open,
                })
                .collect(),
        })
        .collect();
    listing::list(ListInput {
        nodes,
        zone,
        from,
        to,
        open: asked.open,
        limit: listing::LIMIT,
    })
    .ok()?
    .section
}

#[cfg(test)]
mod tests;
