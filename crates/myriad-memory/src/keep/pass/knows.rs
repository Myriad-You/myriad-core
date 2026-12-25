//! What she knows as a pass is shown it: of them for good (the newest she
//! kept here, and what each of their lines brings to mind), what they asked
//! her not to keep and which of that is waiting to be looked at again, and
//! the topics on her nodes the talk most likely touches.

use std::cmp::Reverse;
use std::collections::HashSet;

use myriad_merope::diary::compact_summary;
use myriad_merope::topics::{self, Topic};

use super::super::failure::Failure;
use super::port::OnLane;
use super::{Kind, Line, Node};

/// What she knows of them for good shown beside it: the newest, then what
/// each line of theirs brings to mind (a correction of something old must
/// see the old), at most so many in all.
const KNOWN_NEWEST: usize = 30;
const KNOWN_PER_LINE: usize = 4;
const KNOWN: usize = 60;

pub(super) struct Known {
    /// The newest, then what each line of theirs brings to mind.
    pub known: Vec<String>,
    /// What they asked her not to keep, all of it, beside that: never
    /// crowded out of it, and holding wherever they asked it.
    pub asked: Vec<String>,
    /// Of those, what they may have let her keep again, not looked at yet.
    pub pending: Vec<String>,
}

pub(super) async fn what_she_knows(on: OnLane<'_>, lines: &[Line]) -> Result<Known, Failure> {
    let held = on.asked_not_to_keep().await?;
    let ids = held.iter().map(|one| one.id.clone()).collect();
    let waiting = on.waiting(ids).await?;
    let pending = (held.iter())
        .filter(|one| waiting.contains(&one.id))
        .map(|one| compact_summary(&one.text))
        .collect();
    let asked = held.iter().map(|one| compact_summary(&one.text)).collect();
    // What she kept for good from talks here alone can be changed by this:
    // what another end kept, her events and short notes are not among it.
    let mut newest: Vec<_> = (on.about_them().await?.iter())
        .filter(|memory| memory.for_good)
        .collect();
    let hers: HashSet<String> = (newest.iter())
        .map(|memory| compact_summary(&memory.text))
        .collect();
    newest.sort_by_key(|memory| Reverse(memory.at));
    let mut known: Vec<String> = (newest.into_iter().take(KNOWN_NEWEST))
        .map(|memory| compact_summary(&memory.text))
        .collect();
    for line in lines.iter().filter(|line| !line.gone && line.theirs) {
        for fact in on.brought_to_mind(&line.text, KNOWN_PER_LINE).await? {
            if known.len() < KNOWN
                && !fact.is_empty()
                && !known.contains(fact)
                && hers.contains(fact)
            {
                known.push(fact.clone());
            }
        }
    }
    Ok(Known {
        known,
        asked,
        pending,
    })
}

pub(super) fn topic(node: &Node) -> Topic<'_> {
    Topic {
        name: &node.name,
        aliases: &node.aliases,
        holds: &node.holds,
    }
}

/// The topics a pass shows: those of `nodes` the words of `talk` touch, and
/// first the nodes placing the stretch just used (`used`). None is shown
/// twice.
pub(super) fn shown<'a>(nodes: &'a [Node], talk: &str, used: &[String]) -> Vec<&'a Node> {
    let mut shown: Vec<&Node> = (used.iter())
        .filter_map(|id| (nodes.iter()).find(|node| &node.id == id && node.kind != Kind::Person))
        .collect();
    let of_a_kind: Vec<&Node> = (nodes.iter())
        .filter(|node| node.kind == Kind::Topic)
        .collect();
    let seen: Vec<Topic> = of_a_kind.iter().map(|node| topic(node)).collect();
    for at in topics::offered(talk, &seen) {
        let node = of_a_kind[at];
        let again = (shown.iter())
            .any(|kept| kept.id == node.id || topics::same_name(&kept.name, &node.name));
        if !again {
            shown.push(node);
        }
    }
    shown.truncate(topics::OFFERED.max(used.len()));
    shown
}
