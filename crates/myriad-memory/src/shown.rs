//! What of one audience's nodes she may be shown before she speaks: every
//! node as its head stands, each entry sorted by how far she may take it
//! (decision D4, `myriad_nodes::trust`), and what is known of the memory
//! rows they name. Moved from the site backend
//! (`merope/memory_nodes/shown.rs`), which reads the rows and builds this.
//!
//! - **Live only**: an entry whose memory was replaced, faded or let go is
//!   never shown; one naming no memory stands on its own.
//! - **By trust**, in a private talk: what counts (the person's own words,
//!   hers) is a fact; what was heard about them from others and they never
//!   confirmed is 「听说」, kept apart; what was only seen, or is not for this
//!   talk at all (`trust::usable_in_private`), is not brought. In a group or
//!   her own audience everything said there is that audience's own, brought
//!   as it always was there (N4).
//!
//! Pure: the host reads one account's one audience (two never mix) and
//! gives what it read.

use std::collections::{BTreeSet, HashMap, HashSet};

use myriad_merope::happened::Happened;
use myriad_nodes::{
    SaidBy,
    body::{MEMORY_REF, Status},
    trust::{self, Provenance, Tier},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One entry, as she may be shown it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Entry {
    /// The memory row it is the place of, else its own row: the id recall
    /// knows it by.
    pub id: String,
    pub row: String,
    #[serde(default)]
    pub memory: Option<String>,
    pub text: String,
    #[serde(default)]
    pub said_by: Vec<SaidBy>,
    /// The row's clock, Unix microseconds.
    pub at: i64,
    #[serde(default)]
    pub happened: Option<Happened>,
    #[serde(default)]
    pub state: Option<String>,
    #[serde(default)]
    pub open: Option<bool>,
}

/// One node of the audience.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Node {
    pub id: String,
    /// `topic`, `task` or `person`.
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    /// Other names or aliases this node goes by in the same audience.
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Absent: active. Only for a node still there.
    #[serde(default)]
    pub status: Option<Status>,
    /// Forgotten, taken back, or gone into another.
    #[serde(default)]
    pub gone: bool,
    /// The head as the core folded it.
    #[serde(default)]
    pub head: Value,
    /// What counts: facts.
    #[serde(default)]
    pub facts: Vec<Entry>,
    /// Heard about them, not confirmed: 「听说」.
    #[serde(default)]
    pub heard: Vec<Entry>,
    /// Its newest entry or span, Unix microseconds.
    #[serde(default)]
    pub latest: i64,
}

/// What is known of one memory row still held, of those the heads name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Held {
    /// The day she learned it, Unix microseconds: the day the host keeps
    /// for it, else when its row was written.
    pub learned: i64,
    /// One of her other sources that has a place of its own when she
    /// speaks (a bit, what they told her about herself: the host's table of
    /// sources kept apart), not an ordinary memory.
    #[serde(default)]
    pub apart: bool,
}

/// An audience as she may be shown it.
#[derive(Debug, Clone, Default)]
pub struct Shown {
    pub nodes: Vec<Node>,
    /// The live memory rows its entries, views and open items name, by id.
    pub held: HashMap<String, Held>,
    /// The day she learned each memory a head names, Unix microseconds:
    /// of those held, and of those a later fact replaced, for what rests on
    /// one was still said that day.
    pub learned: HashMap<String, i64>,
    /// Those a head names that they took back or had her let go.
    pub taken_back: HashSet<String>,
    /// The words an ended item stood in, by (node, item): the version its
    /// ending was written over, which the head no longer keeps. None of one
    /// whose earlier version is forgotten, or is not to be found.
    pub stood: HashMap<(String, String), String>,
    /// Every memory any version of an item of 「现在」 ever rested on, by
    /// (node, item): a version is written with the one before it in view,
    /// so its words may carry what an earlier one rested on.
    pub grounds: HashMap<(String, String), Vec<String>>,
    /// The memories that showed an item of 「现在」 still holding, by (node,
    /// item), latest learned first.
    pub kept: HashMap<(String, String), Vec<String>>,
    /// Those a head or a note of 「现在」 names that a later fact replaced:
    /// what they were put to, they were corrected on.
    pub replaced: HashSet<String>,
}

/// The words an ended thing stood in, at most: a line says which thing it
/// was, not all of it.
const STOOD_CHARS: usize = 80;

impl Shown {
    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|node| node.id == id && !node.gone)
    }

    /// Whether `entry` is an ordinary memory, not one of her other sources
    /// that has a place of its own when she speaks ([`Held::apart`]).
    pub fn ordinary(&self, entry: &Entry) -> bool {
        entry
            .memory
            .as_ref()
            .and_then(|id| self.held.get(id))
            .is_none_or(|row| !row.apart)
    }

    /// When she learned `entry`: its memory's day when it names one still
    /// held, else its row's clock. Not when it was put on the node.
    pub fn learned(&self, entry: &Entry) -> i64 {
        entry
            .memory
            .as_ref()
            .and_then(|id| self.learned_of(id))
            .unwrap_or(entry.at)
    }

    /// When she learned the memory row `id`, while it is held.
    pub fn learned_of(&self, id: &str) -> Option<i64> {
        self.held.get(id).map(|row| row.learned)
    }

    /// When they told her what the memory row `id` keeps, held or since
    /// replaced by a later fact; none for one they took back.
    pub fn told_of(&self, id: &str) -> Option<i64> {
        (!self.taken_back.contains(id))
            .then(|| self.learned.get(id).copied())
            .flatten()
    }

    /// The latest day `item` of `node`'s 「现在」 was seen to still hold:
    /// when she learned the latest memory that showed it, of those neither
    /// taken back nor replaced by a later fact: a corrected one showed
    /// nothing, as the core trusts none of the fact that corrected it.
    /// Gone over into another note, it still counts.
    pub fn still_so(&self, node: &str, item: &str) -> Option<i64> {
        self.kept
            .get(&(node.to_string(), item.to_string()))?
            .iter()
            .filter(|id| !self.replaced.contains(*id))
            .filter_map(|id| self.told_of(id))
            .max()
    }

    /// Whether what rests on the memories `because` names is no longer to
    /// be said: they took any one of them back, for its words may carry
    /// what was taken back (the rule forgetting keeps).
    /// One replaced by a later fact is not taken back: what rests on it
    /// stands.
    pub fn unsaid(&self, because: &Value) -> bool {
        cited(because).iter().any(|id| self.taken_back.contains(id))
    }

    /// Whether `item` of `node`'s 「现在」, resting now on `because`, is no
    /// longer to be said: they took back a memory it rests on, or one any
    /// earlier version of it rested on ([`Shown::grounds`]). This hides an
    /// item whose words were since rewritten clear of what was taken back,
    /// until it is written again: too much hidden, never too little.
    pub fn unsaid_item(&self, node: &str, item: &str, because: &Value) -> bool {
        self.unsaid(because)
            || self
                .grounds
                .get(&(node.to_string(), item.to_string()))
                .is_some_and(|ids| ids.iter().any(|id| self.taken_back.contains(id)))
    }
}

/// The memory rows a list of references names, without `memory:`.
pub fn cited(references: &Value) -> Vec<String> {
    references
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|reference| reference.as_str()?.strip_prefix(MEMORY_REF))
        .map(str::to_string)
        .collect()
}

/// How far she may take what `said_by` said in `said_in`, shown in
/// `audience`; `about_partner`: it is on 「关于你」 there. `None`: not
/// brought at all.
pub fn tier_of(
    said_by: &[SaidBy],
    said_in: &str,
    audience: &str,
    about_partner: bool,
    provenance: Option<&Provenance>,
) -> Option<Tier> {
    if !trust::is_private(audience) {
        return Some(Tier::Counts);
    }
    if !trust::usable_in_private(said_by, said_in, audience, provenance) {
        return None;
    }
    trust::tier(said_by, provenance, about_partner)
}

fn said_by_of(value: &Value) -> Vec<SaidBy> {
    serde_json::from_value(value.clone()).unwrap_or_default()
}

/// The entries of `head` on node `about` of `audience`, sorted by trust:
/// (facts, heard). `held`: the memory rows still held; `provenance`: what
/// the host knows of where an entry came from, by its row.
pub fn sort_entries(
    head: &Value,
    audience: &str,
    about_partner: bool,
    held: &BTreeSet<String>,
    provenance: &HashMap<String, Provenance>,
) -> (Vec<Entry>, Vec<Entry>) {
    let (mut facts, mut heard) = (Vec::new(), Vec::new());
    for entry in head["entries"].as_array().into_iter().flatten() {
        let memories = cited(&entry["refs"]);
        if !memories.is_empty() && !memories.iter().any(|memory| held.contains(memory)) {
            continue;
        }
        let row = entry["row"].as_str().unwrap_or_default().to_string();
        let said_by = said_by_of(&entry["saidBy"]);
        let said_in = entry["audience"].as_str().unwrap_or(audience);
        let memory = memories.into_iter().find(|memory| held.contains(memory));
        let shown = Entry {
            id: memory.clone().unwrap_or_else(|| row.clone()),
            memory,
            text: entry["text"].as_str().unwrap_or_default().to_string(),
            at: entry["at"].as_i64().unwrap_or_default(),
            happened: serde_json::from_value(entry["happened"].clone()).ok(),
            state: entry["state"].as_str().map(str::to_string),
            open: entry["open"].as_bool(),
            row,
            said_by,
        };
        match tier_of(
            &shown.said_by,
            said_in,
            audience,
            about_partner,
            provenance.get(&shown.row),
        ) {
            Some(Tier::Counts) => facts.push(shown),
            Some(Tier::Heard) => heard.push(shown),
            Some(Tier::Seen) | None => {}
        }
    }
    (facts, heard)
}

/// A head's newest entry or span, else when it was made, Unix
/// microseconds.
pub fn latest_of(head: &Value) -> i64 {
    ["entries", "spans"]
        .iter()
        .flat_map(|field| head[field].as_array().into_iter().flatten())
        .filter_map(|item| item["at"].as_i64())
        .chain(head["createdAt"].as_i64())
        .max()
        .unwrap_or(0)
}

/// Every memory row a head names: on its entries and spans, views and
/// open items, and what stands or ended there (so since when it does, and
/// whether what it rests on is still held, can be told).
pub fn named_by(head: &Value) -> Vec<String> {
    let entries = ["entries", "spans"]
        .iter()
        .flat_map(|field| head[field].as_array().into_iter().flatten())
        .flat_map(|item| cited(&item["refs"]));
    let items = ["views", "open", "standing"]
        .iter()
        .flat_map(|field| head[field].as_object().into_iter().flatten())
        .flat_map(|(_, item)| cited(&item["value"]["because"]));
    entries.chain(items).collect()
}

/// One version of an item of 「现在」: a `node.standing` row of the
/// audience, with its body (a forgotten one, a stub, has none and is not
/// given).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Version {
    pub node: String,
    pub row: String,
    pub body: Value,
}

/// The items of 「现在」 on `head`, each with what the head keeps of it.
fn standing_items(head: &Value) -> Vec<(String, Value)> {
    head["standing"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(item, held)| (item.clone(), held.clone()))
        .collect()
}

/// Of `heads` (node id, head), the nodes with something in 「现在」 and
/// the names of those items: the rows a host reads the versions of. A node
/// gone into another keeps its rows under its old id: nothing is found for
/// it, and its ended line says only that it is no longer as it stood.
pub fn standing_named(heads: &[(&str, &Value)]) -> (Vec<String>, BTreeSet<String>) {
    let nodes = heads
        .iter()
        .filter(|head| !standing_items(head.1).is_empty())
        .map(|head| head.0.to_string())
        .collect();
    let names = heads
        .iter()
        .flat_map(|head| standing_items(head.1))
        .map(|(item, _)| item)
        .collect();
    (nodes, names)
}

/// Every memory any version of each item ever rested on, by (node, item).
pub type Grounds = HashMap<(String, String), Vec<String>>;
/// The words an ended item stood in, by (node, item).
pub type Stood = HashMap<(String, String), String>;

/// Of the items of 「现在」 on `heads` (node id, head): every memory any
/// version of each ever rested on, and of an ended one the words it stood
/// in. `versions`: the rows read for [`standing_named`], in the order
/// read; one whose body names no item gives nothing.
pub fn versions(heads: &[(&str, &Value)], versions: &[Version]) -> (Grounds, Stood) {
    let (mut grounds, mut stood): (Grounds, Stood) = (HashMap::new(), HashMap::new());
    // Each version by its row: its node and item, and its body.
    let mut by_row: HashMap<&str, (&str, String, &Value)> = HashMap::new();
    for version in versions {
        let body = &version.body;
        let Some(item) = body["item"].as_str().map(str::to_string) else {
            continue;
        };
        let rests_on: &mut Vec<String> = grounds
            .entry((version.node.clone(), item.clone()))
            .or_default();
        for id in cited(&body["because"]) {
            if !rests_on.contains(&id) {
                rests_on.push(id);
            }
        }
        by_row.insert(version.row.as_str(), (version.node.as_str(), item, body));
    }
    // What an ended item stood in: the version its ending names as the one
    // it was written over (`base`), not whichever was written last.
    for &(node, head) in heads {
        for (item, held) in standing_items(head) {
            if held["value"]["ended"].as_bool() != Some(true) {
                continue;
            }
            let over = held["row"]
                .as_str()
                .and_then(|row| by_row.get(row))
                .map(|(_, _, ending)| ending["base"].clone())
                .unwrap_or_default();
            let was = over
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|row| by_row.get(row.as_str()?))
                .filter(|(on, of, body)| {
                    *on == node && *of == item && body["ended"].as_bool() != Some(true)
                })
                .filter_map(|(_, _, body)| body["text"].as_str().map(str::trim))
                .find(|text| !text.is_empty());
            if let Some(was) = was {
                let cut: String = was.chars().take(STOOD_CHARS).collect();
                let was = if cut.len() < was.len() {
                    format!("{cut}…")
                } else {
                    cut
                };
                stood.insert((node.to_string(), item), was);
            }
        }
    }
    (grounds, stood)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn head(entries: Value) -> Value {
        json!({ "entries": entries })
    }

    /// The memories what stands or ended rests on are read with the head,
    /// though no entry names them: since when it stands is their day.
    #[test]
    fn what_stands_names_the_memories_it_rests_on() {
        let head = json!({
            "entries": [{"refs": ["memory:m1"]}],
            "standing": {"them-1": {"value": {"because": ["memory:m2", "row:r"]}}},
            "views": {"v": {"value": {"because": ["memory:m3"]}}},
        });
        let mut named = named_by(&head);
        named.sort();
        assert_eq!(named, ["m1", "m2", "m3"]);
        let shown = Shown {
            taken_back: ["m2".to_string()].into(),
            ..Default::default()
        };
        // Any it rests on taken back: not said, though another is held.
        // None taken back, or none named: it is.
        assert!(shown.unsaid(&json!(["memory:m2"])));
        assert!(shown.unsaid(&json!(["memory:m1", "memory:m2"])));
        assert!(!shown.unsaid(&json!(["memory:m1"])));
        assert!(!shown.unsaid(&json!([])));
        // Told when it was learned, held or replaced; never when taken
        // back.
        let shown = Shown {
            learned: [("m1".to_string(), 5), ("m2".to_string(), 7)].into(),
            ..shown
        };
        assert_eq!(shown.told_of("m1"), Some(5));
        assert_eq!(shown.told_of("m2"), None);
        assert_eq!(shown.learned_of("m1"), None, "not held: no entry of it");
        // Held: the day the host gave for it; one kept apart is no
        // ordinary memory.
        let shown = Shown {
            held: [
                (
                    "m1".to_string(),
                    Held {
                        learned: 5,
                        apart: false,
                    },
                ),
                (
                    "m3".to_string(),
                    Held {
                        learned: 9,
                        apart: true,
                    },
                ),
            ]
            .into(),
            ..shown
        };
        assert_eq!(shown.learned_of("m1"), Some(5));
        let entry = |memory: Option<&str>| Entry {
            id: "e".into(),
            row: "r".into(),
            memory: memory.map(str::to_string),
            text: String::new(),
            said_by: Vec::new(),
            at: 3,
            happened: None,
            state: None,
            open: None,
        };
        assert!(shown.ordinary(&entry(Some("m1"))));
        assert!(!shown.ordinary(&entry(Some("m3"))));
        assert!(shown.ordinary(&entry(Some("gone"))) && shown.ordinary(&entry(None)));
        assert_eq!(shown.learned(&entry(Some("m3"))), 9);
        assert_eq!(shown.learned(&entry(Some("gone"))), 3);
    }

    #[test]
    fn in_a_private_talk_only_what_counts_is_a_fact_and_heard_is_apart() {
        let talk = "personal:7";
        let held: BTreeSet<String> = ["m1", "m2", "m3", "m4"].map(String::from).into();
        let head = head(json!([
            {"row": "r1", "text": "养了两只猫", "saidBy": ["partner"], "audience": talk,
             "refs": ["memory:m1"], "at": 1},
            {"row": "r2", "text": "她说他升职了", "saidBy": ["third_party"], "audience": talk,
             "refs": ["memory:m2"], "at": 2},
            {"row": "r3", "text": "群里有人说他胖", "saidBy": ["other_person"], "audience": "group:qq:5",
             "refs": ["memory:m3"], "at": 3},
            {"row": "r4", "text": "换了工作", "saidBy": ["partner"], "audience": talk,
             "refs": ["memory:gone"], "at": 4},
            {"row": "r5", "text": "在群里说自己戒烟了", "saidBy": ["partner"], "audience": "group:qq:5",
             "refs": ["memory:m4"], "at": 5}
        ]));
        let none = HashMap::new();
        let (facts, heard) = sort_entries(&head, talk, true, &held, &none);
        let texts: Vec<&str> = facts.iter().map(|entry| entry.text.as_str()).collect();
        // Their own words, here or about themselves in a group; never a
        // group member's, never one whose memory went.
        assert_eq!(texts, ["养了两只猫", "在群里说自己戒烟了"]);
        assert_eq!(facts[0].id, "m1");
        // Without anyone knowing they were there, someone else's word is
        // only seen: not brought.
        assert!(heard.is_empty());
        // Seen with them, about them: heard, apart.
        let together = HashMap::from([(
            "r2".to_string(),
            Provenance {
                together: true,
                ..Default::default()
            },
        )]);
        let (facts, heard) = sort_entries(&head, talk, true, &held, &together);
        assert_eq!(facts.len(), 2);
        assert_eq!(heard.len(), 1);
        assert_eq!(heard[0].text, "她说他升职了");
        // Not on 「关于你」, the same is only seen.
        let (_, heard) = sort_entries(&head, talk, false, &held, &together);
        assert!(heard.is_empty());
    }

    #[test]
    fn what_names_no_memory_stands_on_its_own() {
        let head = head(json!([
            {"row": "r9", "text": "一起想的名字", "saidBy": ["her", "partner"],
             "audience": "personal:7", "at": 9}
        ]));
        let (facts, _) = sort_entries(
            &head,
            "personal:7",
            false,
            &BTreeSet::new(),
            &HashMap::new(),
        );
        assert_eq!(facts.len(), 1);
        assert_eq!(
            (facts[0].id.as_str(), facts[0].memory.as_ref()),
            ("r9", None)
        );
    }
}
