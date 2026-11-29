//! One row of her log: its envelope and its one byte form.
//!
//! A row never holds content, only a reference to its payload, so a
//! forgotten row can lose what it said and keep its place in the log (a
//! stub). Once written a row is never changed; becoming a stub is the only
//! thing that happens to it.

use std::cmp::Ordering;

use myriad_persona_sync::{
    Rev,
    canonical::{canonical_bytes, digest},
    hlc,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    LogError,
    kinds::{self, Rule},
    payloads::StateAudience,
};

/// The row format this core writes and the newest it reads.
pub const LOG_VERSION: u32 = 1;

/// Longest id, object, subject, audience or payload reference, in bytes.
pub const MAX_TOKEN_BYTES: usize = 512;

/// The most spans one split moves (`takes`): as many as its body names.
pub const MAX_TAKES: usize = 64;
/// The most rows one retract or forget lists (`takes`): a node placed more
/// rows of other nodes than this is taken back in several retract rows, and
/// a home that showed more kept rows in a node forgets it in several rows.
pub const MAX_RETRACT_TAKES: usize = 256;

/// Who wrote a row. Her rows come only from the holder of the lease; the
/// owner's (what they said, set, approved, revoked, had her forget) from
/// any side, offline too. A rule's are what a side wrote by a fixed rule
/// from what a device reported (a coding session began, asked, finished),
/// with no model and nobody deciding: from any side, only about nodes, and
/// never what she concluded. A core below ABI 3 does not read this author.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Author {
    Owner,
    Her,
    Rule,
}

/// Whether a row may leave the side that wrote it. A local row (what the
/// screen or another agent's record gave rise to, unless the owner opens it
/// up) is never encoded for another side and takes no `dseq`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Replicate {
    Shared,
    Local,
}

/// Where a row's content is kept: a reference the writing side resolves,
/// and the id of the key it is sealed with when it is. Never the content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Payload {
    #[serde(rename = "ref")]
    pub reference: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}

/// One row of the log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Row {
    /// The format it was written in ([`LOG_VERSION`] or older).
    pub version: u32,
    /// Unique across every side: dedupe is by id.
    pub id: String,
    /// The side that wrote it: `site`, `dev_…`, `loc_…` (the clock's node).
    pub origin: String,
    pub author: Author,
    /// Her rows only: the lease epoch the writer held when it wrote it;
    /// [`crate::lease::ALONE`] (0) before the writer ever held or saw one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub epoch: Option<u64>,
    /// Shared rows only: the how-manyth shared row of `origin` in
    /// `audience`, from 1, without gaps, so a version vector of that
    /// audience says what is missing. Counted per audience because sides
    /// keep different audiences (a group's log is the server's alone): one
    /// count across them would leave holes no side can fill.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dseq: Option<u64>,
    /// The writer's clock when it wrote it; its node is `origin`.
    pub hlc: Rev,
    /// `personal:<owner>`, `own:` or `group:<id>`.
    pub audience: String,
    /// Who it is about, when it is about someone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    /// What it is about: `<type>:<id>` (`node:…`, `memory:…`, `persona:<field>`).
    pub object: String,
    /// One of [`kinds::all`].
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload: Option<Payload>,
    pub replicate: Replicate,
    /// A stub: what it said is gone, its place in the log stays.
    #[serde(default, skip_serializing_if = "is_false")]
    pub forgotten: bool,
    /// The other node a row names its object as going to (`node:<id>`):
    /// the node it went into (`node.absorbed`), or the part split off it
    /// (`node.split_off`). In the envelope, so a stub keeps it and every
    /// side reads the same names from its own log ([`crate::forget`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// A `node.split_off`'s spans: the ids of the rows it moves to `to`,
    /// sorted. A `retract`'s rows: those of other nodes its writer's fold
    /// placed in the node it takes back, sorted. A `forget` written on a
    /// home: the rows it keeps that its fold showed in the node forgotten,
    /// sorted; they count only from a home of a retract that reaches them
    /// ([`crate::forget`]). Elsewhere it forgets its target as any other
    /// forget does.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub takes: Vec<String>,
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// Whose audience a row is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Audience<'a> {
    /// The owner's private talk; the members joined by `,`.
    Personal(&'a str),
    /// Her own.
    Own,
    /// One group.
    Group(&'a str),
}

impl<'a> Audience<'a> {
    pub fn parse(raw: &'a str) -> Result<Self, LogError> {
        let bad = || LogError::new(format!("audience {raw:?} is not personal:, own: or group:"));
        let (venue, rest) = raw.split_once(':').ok_or_else(bad)?;
        match venue {
            "personal" if !rest.is_empty() && rest.split(',').all(|one| !one.is_empty()) => {
                Ok(Self::Personal(rest))
            }
            "own" if rest.is_empty() => Ok(Self::Own),
            "group" if !rest.is_empty() => Ok(Self::Group(rest)),
            _ => Err(bad()),
        }
    }

    /// Whether `subject` may be the subject of a row here. Who is in a
    /// group is the caller's to say ([`crate::admit`]).
    pub fn admits(&self, subject: Option<&str>) -> bool {
        match (self, subject) {
            (_, None) => true,
            (Self::Personal(members), Some(subject)) => members.split(',').any(|m| m == subject),
            (Self::Own, Some(_)) => false,
            (Self::Group(_), Some(_)) => true,
        }
    }
}

fn check_token(what: &str, value: &str) -> Result<(), LogError> {
    if value.is_empty() || value.len() > MAX_TOKEN_BYTES {
        return Err(LogError::new(format!(
            "{what} must be 1 to {MAX_TOKEN_BYTES} bytes"
        )));
    }
    if value.chars().any(char::is_control) {
        return Err(LogError::new(format!("{what} holds a control character")));
    }
    Ok(())
}

/// Whether `value` would pass as a token of an envelope (an id, an object).
pub(crate) fn is_token(value: &str) -> bool {
    check_token("", value).is_ok()
}

/// The type of an object: the part before `:`.
pub fn object_type(object: &str) -> Option<&str> {
    let (kind, id) = object.split_once(':')?;
    let named = !kind.is_empty()
        && kind
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_');
    (named && !id.is_empty()).then_some(kind)
}

impl Row {
    /// How it folds. Only for a row that passed [`Row::check`].
    pub fn rule(&self) -> Rule {
        kinds::rule(&self.kind).unwrap_or(Rule::Event)
    }

    /// Whether the envelope is whole and consistent. Says nothing about
    /// the log it goes into: that is [`crate::admit`].
    pub fn check(&self) -> Result<(), LogError> {
        if self.version == 0 || self.version > LOG_VERSION {
            return Err(LogError::new(format!(
                "row version {} is not one this core reads (1 to {LOG_VERSION})",
                self.version
            )));
        }
        check_token("id", &self.id)?;
        hlc::check_node(&self.origin).map_err(|error| LogError::new(error.to_string()))?;
        if self.hlc.node != self.origin {
            return Err(LogError::new(format!(
                "hlc node {:?} is not the origin {:?}",
                self.hlc.node, self.origin
            )));
        }
        match (self.author, self.epoch) {
            (Author::Her, None) => {
                return Err(LogError::new(
                    "her row carries no lease epoch (0 while there is none yet)",
                ));
            }
            (Author::Owner, Some(_)) => {
                return Err(LogError::new("the owner's row carries no lease epoch"));
            }
            (Author::Rule, Some(_)) => {
                return Err(LogError::new("a rule's row carries no lease epoch"));
            }
            _ => {}
        }
        match (self.replicate, self.dseq) {
            (Replicate::Shared, None | Some(0)) => {
                return Err(LogError::new("a shared row needs a dseq from 1"));
            }
            (Replicate::Local, Some(_)) => {
                return Err(LogError::new("a local row takes no dseq"));
            }
            _ => {}
        }
        check_token("audience", &self.audience)?;
        let audience = Audience::parse(&self.audience)?;
        if let Some(subject) = &self.subject {
            check_token("subject", subject)?;
        }
        if !audience.admits(self.subject.as_deref()) {
            return Err(LogError::new(format!(
                "subject is not one of audience {:?}",
                self.audience
            )));
        }
        check_token("object", &self.object)?;
        let object = object_type(&self.object)
            .ok_or_else(|| LogError::new(format!("object {:?} is not <type>:<id>", self.object)))?;
        let rule = kinds::rule(&self.kind).ok_or_else(|| {
            LogError::new(format!("kind {:?} is not one the log holds", self.kind))
        })?;
        match kinds::object_type(&self.kind) {
            Some(wanted) if wanted != object => {
                return Err(LogError::new(format!(
                    "a {} row is about a {wanted}, not {object:?}",
                    self.kind
                )));
            }
            _ => {}
        }
        if object == kinds::SUBJECT && rule != Rule::Forget {
            return Err(LogError::new("only a forget is about a whole subject"));
        }
        if object == kinds::ROW && rule != Rule::Forget {
            return Err(LogError::new("only a forget is about one row"));
        }
        if object == kinds::REFUSED && rule != Rule::Forget && self.kind != kinds::PLACE {
            return Err(LogError::new("only a refused row's place and a forget are about one"));
        }
        if self.kind == kinds::PLACE {
            self.check_place()?;
        }
        if self.author == Author::Rule
            && self.kind != "card.version"
            && (object != "node" || rule != Rule::Event)
        {
            return Err(LogError::new(
                "a rule's row is about a node, and only adds to it (no forget, no retract)",
            ));
        }
        // A card is hers or a rule's; the answer to it is the owner's.
        match (self.kind.as_str(), self.author) {
            ("card.version", Author::Owner) => {
                return Err(LogError::new("a card is hers or a rule's, not the owner's"));
            }
            ("card.answered", Author::Her | Author::Rule) => {
                return Err(LogError::new("only the owner answers a card"));
            }
            _ => {}
        }
        // What an envelope names counts whoever wrote it (forgetting follows
        // it), so a rule names no other node.
        if self.author == Author::Rule
            && (self.to.is_some()
                || !self.takes.is_empty()
                || kinds::names(&self.kind) != kinds::Names::None)
        {
            return Err(LogError::new(
                "a rule's row names no other node (no to, no takes, no absorbed or split_off)",
            ));
        }
        if self.kind == "state.write" {
            let entity = self
                .object
                .strip_prefix("state:")
                .and_then(|rest| rest.split_once(':'))
                .map(|(entity, _)| entity)
                .unwrap_or_default();
            let fits = match crate::payloads::state_audience(entity) {
                None => {
                    return Err(LogError::new(
                        "a state.write row is about no entity kind it carries",
                    ));
                }
                Some(StateAudience::Own) => audience == Audience::Own,
                Some(StateAudience::Partner) => {
                    matches!(audience, Audience::Personal(members) if !members.contains(','))
                }
                Some(StateAudience::Either) => {
                    audience == Audience::Own
                        || matches!(audience, Audience::Personal(members) if !members.contains(','))
                }
            };
            if !fits {
                return Err(LogError::new(format!(
                    "a {entity} is not for audience {:?}",
                    self.audience
                )));
            }
        }
        if let Some(payload) = &self.payload {
            check_token("payload ref", &payload.reference)?;
            if let Some(key) = &payload.key {
                check_token("payload key", key)?;
            }
        }
        if rule == Rule::Forget && self.payload.is_some() {
            return Err(LogError::new("a forget holds no payload"));
        }
        if rule == Rule::Forget && self.forgotten {
            return Err(LogError::new("a forget is never forgotten"));
        }
        if rule == Rule::Retract {
            if self.author != Author::Owner {
                return Err(LogError::new("a retract is the owner's row"));
            }
            if self.replicate != Replicate::Shared {
                return Err(LogError::new(
                    "a retract is shared: it must reach every side",
                ));
            }
            if self.payload.is_some() || self.forgotten {
                return Err(LogError::new(
                    "a retract holds no payload and is never forgotten",
                ));
            }
        }
        if rule == Rule::Home {
            if self.author != Author::Owner {
                return Err(LogError::new("a retract's home is the owner's row"));
            }
            if self.replicate != Replicate::Local {
                return Err(LogError::new(
                    "a retract's home is local: it never leaves the side that keeps the node",
                ));
            }
            if self.payload.is_some() || self.forgotten {
                return Err(LogError::new(
                    "a retract's home holds no payload and is never forgotten",
                ));
            }
        }
        self.check_names()?;
        if self.forgotten && self.payload.is_some() {
            return Err(LogError::new("a stub keeps no payload"));
        }
        Ok(())
    }

    /// A refused row's place ([`Row::place_of_refused`]): shared, the
    /// owner's, about `refused:<its own id>`, with no subject and no
    /// payload. It says nothing; it keeps a count whole.
    fn check_place(&self) -> Result<(), LogError> {
        if self.author != Author::Owner || self.replicate != Replicate::Shared {
            return Err(LogError::new("a refused row's place is shared and the owner's"));
        }
        if self.object != format!("{}:{}", kinds::REFUSED, self.id) {
            return Err(LogError::new("a refused row's place is about refused:<its own id>"));
        }
        if self.subject.is_some() || self.payload.is_some() {
            return Err(LogError::new("a refused row's place has no subject and no payload"));
        }
        Ok(())
    }

    /// `to` and `takes`: only where a kind names another node, never the
    /// row's own object, the spans sorted and each once. A merge always
    /// names the node it went into, and a split the part and the spans it
    /// moves: no node row was written before envelopes held them.
    fn check_names(&self) -> Result<(), LogError> {
        let names = kinds::names(&self.kind);
        // A retract lists what it reaches; a forget, the kept rows a home
        // showed in the node.
        let lists = matches!(self.rule(), kinds::Rule::Retract | kinds::Rule::Forget);
        if names != kinds::Names::None && self.to.is_none() {
            return Err(LogError::new(format!(
                "a {} row names the other node (to)",
                self.kind
            )));
        }
        if names == kinds::Names::Split && self.takes.is_empty() {
            return Err(LogError::new("a split names the spans it moves (takes)"));
        }
        if let Some(to) = &self.to {
            if names == kinds::Names::None {
                return Err(LogError::new(format!(
                    "a {} row names no other node (to)",
                    self.kind
                )));
            }
            check_token("to", to)?;
            if object_type(to) != Some("node") {
                return Err(LogError::new("to is a node:<id>"));
            }
            if *to == self.object {
                return Err(LogError::new("to is another node than the row's own"));
            }
        }
        if names != kinds::Names::Split && !lists && !self.takes.is_empty() {
            return Err(LogError::new(format!(
                "a {} row lists no rows (takes)",
                self.kind
            )));
        }
        let most = if lists { MAX_RETRACT_TAKES } else { MAX_TAKES };
        if self.takes.len() > most {
            return Err(LogError::new(format!("takes holds at most {most} rows")));
        }
        for id in &self.takes {
            check_token("takes", id)?;
        }
        if self.takes.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err(LogError::new("takes is sorted, each row once"));
        }
        Ok(())
    }

    /// Its JSON, as the format writes it.
    pub fn to_value(&self) -> Value {
        // Every field serializes: strings, numbers and a `Rev`.
        serde_json::to_value(self).expect("a row serializes")
    }

    /// Its one byte form: canonical JSON.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        canonical_bytes(&self.to_value())
    }

    /// The first 16 bytes of sha256 of its canonical bytes, in hex.
    pub fn digest(&self) -> String {
        digest(&self.to_value())
    }

    /// The row once forgotten: no payload, marked.
    pub fn stub(&self) -> Self {
        Self {
            payload: None,
            forgotten: true,
            ..self.clone()
        }
    }

    /// The place `self`, a row refused for good, keeps in this side's log
    /// ([`crate::admit`]): its id, side, count, clock and audience, and
    /// nothing it said. The same on every side that refuses it, whatever
    /// else that side holds. `None` when the row holds no place to keep (a
    /// local row, no count, a side or clock that does not read), when its
    /// place would not pass [`Row::check`] (an id too long to name it), and
    /// unless the row is of a kind this core knows to say only what it
    /// says ([`Row::may_place`]).
    pub fn place_of_refused(&self) -> Option<Self> {
        if self.replicate != Replicate::Shared || !self.may_place() {
            return None;
        }
        let place = Self {
            version: LOG_VERSION,
            id: self.id.clone(),
            origin: self.origin.clone(),
            author: Author::Owner,
            epoch: None,
            dseq: self.dseq,
            hlc: self.hlc.clone(),
            audience: self.audience.clone(),
            subject: None,
            object: format!("{}:{}", kinds::REFUSED, self.id),
            kind: kinds::PLACE.to_string(),
            payload: None,
            replicate: Replicate::Shared,
            // A stub refused keeps a stub's place.
            forgotten: self.forgotten,
            to: None,
            takes: Vec::new(),
        };
        place.check().is_ok().then_some(place)
    }

    /// Whether a row, read or not, may forget or take back what other rows
    /// say, or reach them: a forget or a retract (or a kind named like one,
    /// which a newer core may hold), a row about a subject or one row, or a
    /// row naming another node (`to`) or listing rows (`takes`). Such a row
    /// is never taken as a place ([`crate::admit`]).
    pub fn may_forget(&self) -> bool {
        let named = |prefix: &str| {
            self.kind == prefix
                || self
                    .kind
                    .strip_prefix(prefix)
                    .is_some_and(|rest| rest.starts_with(['.', '_']))
        };
        let object = object_type(&self.object);
        named("forget")
            || named("retract")
            || matches!(
                kinds::rule(&self.kind),
                Some(Rule::Forget | Rule::Retract | Rule::Home)
            )
            || object == Some(kinds::SUBJECT)
            || object == Some(kinds::ROW)
            || self.to.is_some()
            || !self.takes.is_empty()
    }

    /// Whether a refused row may be taken as its place: an allow-list. Its
    /// kind is one this core holds ([`kinds::rule`]) that only adds to its
    /// object (`Event`) or sets a value of it (`Latest`), names no other
    /// node, and nothing else about it may forget ([`Row::may_forget`]). A
    /// kind this core does not know is never placed, whatever it is named:
    /// it may forget, retire or reach other rows in a way this core cannot
    /// tell, and a place would let every count move past it for good. What
    /// is placed is a row of a kind known here whose envelope this core
    /// refuses (a newer row version, a field a writer got wrong).
    pub fn may_place(&self) -> bool {
        matches!(kinds::rule(&self.kind), Some(Rule::Event | Rule::Latest))
            && kinds::names(&self.kind) == kinds::Names::None
            && self.kind != kinds::PLACE
            && !self.may_forget()
    }

    /// Whether this is the place of `other`, refused
    /// ([`Row::place_of_refused`]), either of them forgotten or not.
    pub fn is_place_of(&self, other: &Self) -> bool {
        self.kind == kinds::PLACE
            && other.kind != kinds::PLACE
            && other
                .place_of_refused()
                .is_some_and(|place| self.stub() == place.stub())
    }

    /// Whether this is `other` forgotten.
    pub fn is_stub_of(&self, other: &Self) -> bool {
        self.forgotten && !other.forgotten && *self == other.stub()
    }

    /// Log order: the clock, then the side, then its count. The clock
    /// follows causality (a side observes what it receives before writing),
    /// so a row written after seeing another sorts after it.
    pub fn log_order(&self, other: &Self) -> Ordering {
        (&self.hlc, &self.origin, self.dseq, &self.id).cmp(&(
            &other.hlc,
            &other.origin,
            other.dseq,
            &other.id,
        ))
    }
}

/// Sorts rows into log order.
pub fn sort(rows: &mut [Row]) {
    rows.sort_by(Row::log_order);
}
