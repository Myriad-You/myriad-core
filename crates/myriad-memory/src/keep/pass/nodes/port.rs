//! What putting a stretch on her nodes asks of the host beside what a pass
//! does. What comes back is held to what was asked: told of anything else,
//! or of one thing twice, it is refused.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use myriad_nodes::Sync;
use myriad_nodes::key::Key;
use myriad_nodes::stands::DueNodeIn;
use serde_json::Value;

use super::super::super::step::{Got, Note, Want};
use super::super::port::OnLane;
use super::super::{Moment, Node, Read, Row, What, Write};
use super::{Head, How, Kept, Place, Placement, Reminded, Told, Why};

/// Whether each of `told` is one of `asked`.
fn among<'a>(told: impl IntoIterator<Item = &'a String>, asked: &[String]) -> bool {
    told.into_iter().all(|one| asked.contains(one))
}

fn each_once<'a>(told: impl IntoIterator<Item = &'a String>) -> bool {
    let mut seen = BTreeSet::new();
    told.into_iter().all(|one| seen.insert(one))
}

impl<'a> OnLane<'a> {
    pub(super) fn tell(self, what: Told) {
        self.note(Note::Nodes(what));
    }

    pub(super) async fn wait(self, long: Duration) {
        match self.got(|| Want::Wait { long }).await {
            Got::Waited => {}
            _ => self.unfit().await,
        }
    }

    pub(super) async fn kept_about_them(self) -> Result<&'a [Kept], Why> {
        match self.read(|| What::KeptAboutThem).await {
            Read::Kept(kept) if each_once(kept.iter().map(|one| &one.id)) => Ok(kept),
            Read::Failed => Err(Why::Failed),
            _ => self.unfit().await,
        }
    }

    /// Where `what` was put, if it was.
    async fn place(self, what: What) -> Result<Option<&'a Place>, Why> {
        match self.read(|| what).await {
            Read::Place(None) => Ok(None),
            Read::Place(Some(at)) if at.how != How::Nowhere || at.node.is_none() => Ok(Some(at)),
            Read::Failed => Err(Why::Failed),
            _ => self.unfit().await,
        }
    }

    pub(super) async fn place_of(self, memory: &str) -> Result<Option<&'a Place>, Why> {
        let memory = memory.to_string();
        self.place(What::PlaceOf { memory }).await
    }

    pub(super) async fn place_before(self, memory: &str) -> Result<Option<&'a Place>, Why> {
        let memory = memory.to_string();
        self.place(What::PlaceBefore { memory }).await
    }

    pub(super) async fn her_nodes(self, audience: &str) -> Result<&'a [Node], Why> {
        self.nodes(audience).await.ok_or(Why::Failed)
    }

    pub(super) async fn where_now(
        self,
        audience: &str,
        node: &str,
    ) -> Result<Option<&'a String>, Why> {
        let landing = self.landing(audience, node).await;
        landing.map_err(|_| Why::Failed)
    }

    pub(super) async fn folded(self, audience: &str, node: &str) -> Result<Option<&'a Value>, Why> {
        let what = || What::FoldedNode {
            audience: audience.to_string(),
            node: node.to_string(),
        };
        match self.read(what).await {
            Read::FoldedNode(folded) => Ok(folded.as_ref()),
            Read::Failed => Err(Why::Failed),
            _ => self.unfit().await,
        }
    }

    pub(super) async fn all_folded(
        self,
        audience: &str,
        nodes: &[String],
    ) -> Result<&'a BTreeMap<String, Value>, Why> {
        let what = || What::FoldedNodes {
            audience: audience.to_string(),
            nodes: nodes.to_vec(),
        };
        match self.read(what).await {
            Read::FoldedNodes(folded) if among(folded.keys(), nodes) => Ok(folded),
            Read::Failed => Err(Why::Failed),
            _ => self.unfit().await,
        }
    }

    pub(super) async fn heads(self, audience: &str) -> Result<&'a [Head], Why> {
        let audience = audience.to_string();
        match self.read(|| What::Heads { audience }).await {
            Read::Heads(heads) if each_once(heads.iter().map(|head| &head.id)) => Ok(heads),
            Read::Failed => Err(Why::Failed),
            _ => self.unfit().await,
        }
    }

    /// Each of `nodes` told of, as they were asked of: one left out would be
    /// taken for built.
    pub(super) async fn standing_on(
        self,
        audience: &str,
        nodes: &[String],
    ) -> Result<&'a [DueNodeIn], Why> {
        let what = || What::StandingOn {
            audience: audience.to_string(),
            nodes: nodes.to_vec(),
        };
        match self.read(what).await {
            Read::StandingOn(on) if on.iter().map(|one| &one.node).eq(nodes) => Ok(on),
            Read::Failed => Err(Why::Failed),
            _ => self.unfit().await,
        }
    }

    pub(super) async fn still_held(self, memories: &[String]) -> Result<&'a BTreeSet<String>, Why> {
        let what = || What::StillHeld {
            memories: memories.to_vec(),
        };
        match self.read(what).await {
            Read::Held(held) if among(held, memories) => Ok(held),
            Read::Failed => Err(Why::Failed),
            _ => self.unfit().await,
        }
    }

    pub(super) async fn learned_on(
        self,
        memories: &[String],
    ) -> Result<&'a BTreeMap<String, Moment>, Why> {
        let what = || What::LearnedOn {
            memories: memories.to_vec(),
        };
        match self.read(what).await {
            Read::Learned(learned) if among(learned.keys(), memories) => Ok(learned),
            Read::Failed => Err(Why::Failed),
            _ => self.unfit().await,
        }
    }

    pub(super) async fn reminded_of(
        self,
        said: &str,
        at_most: usize,
    ) -> Result<&'a [Reminded], Why> {
        let what = || What::RemindedOf {
            said: said.to_string(),
            at_most,
        };
        match self.read(what).await {
            Read::Reminded(of)
                if of.len() <= at_most && each_once(of.iter().map(|one| &one.id)) =>
            {
                Ok(of)
            }
            Read::Failed => Err(Why::Failed),
            _ => self.unfit().await,
        }
    }

    pub(super) async fn their_name(self) -> Result<&'a str, Why> {
        match self.read(|| What::TheirName).await {
            Read::TheirName(name) => Ok(name),
            Read::Failed => Err(Why::Failed),
            _ => self.unfit().await,
        }
    }

    /// Always at hand, as how a row is marked is: no failure is taken of
    /// either.
    pub(super) async fn new_topic_key(self) -> &'a str {
        match self.read(|| What::NewTopicKey).await {
            Read::TopicKey(key) if matches!(Key::parse(key), Ok(Key::Minted(_))) => key,
            _ => self.unfit().await,
        }
    }

    pub(super) async fn sync_now(self) -> &'a Sync {
        match self.read(|| What::SyncNow).await {
            Read::Sync(sync) => sync,
            _ => self.unfit().await,
        }
    }

    /// How many of `rows` are written now, those there already not among
    /// them; none, it could not be written.
    pub(super) async fn put_on(
        self,
        audience: &str,
        rows: Vec<Row>,
        placements: Vec<Placement>,
        unless_built: bool,
    ) -> Option<usize> {
        let of = rows.len();
        let write = Write::PutOnNodes {
            audience: audience.to_string(),
            rows,
            placements,
            unless_built,
        };
        match self.got(|| Want::Write(write)).await {
            Got::WroteRows(wrote) if *wrote <= of => Some(*wrote),
            Got::Wrote(false) => None,
            _ => self.unfit().await,
        }
    }
}
