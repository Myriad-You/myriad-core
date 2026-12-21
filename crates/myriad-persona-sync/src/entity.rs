//! What crosses between the sides: the envelope, each entity's version, and
//! the shape of each kind's body.
//!
//! Field names are camelCase and times are Unix microseconds, except in the
//! bodies that are her own records as `myriad-merope` keeps them (a day of
//! vitals, a serial, a game of soup): those cross exactly as stored.
//! The person a memory is with is always written `"owner"`, the site's
//! owner; nobody else's id ever crosses.

use std::fmt;

use myriad_merope::{pace, serial, soup, sources, vitals};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;

use crate::{
    SyncError,
    affect::AffectImpulse,
    canonical::{canonical_bytes, digest},
    hlc::{Rev, check_node},
    persona::PersonaBody,
};

/// The envelope's fixed `format`.
pub const FORMAT: &str = "myriad.her";
/// Bumped only for a change an older side cannot read; a new optional
/// field does not bump it. 3 added `speech_said`; `undertone` came later
/// without a bump. 4 added a memory's `when`, `happened`, `refs` and
/// `wordsAt` and the kind `on_mind`: everything is written in 4, and a side that reads only
/// up to 3 refuses it by this number (a Mac of 3 stops syncing when a
/// site's hello says more).
pub const FORMAT_VERSION: u32 = 4;
/// The versions this side reads: what it writes, 3, and 2, which is 3
/// without `speech_said` (a file exported before still comes back). What
/// a later version added is refused in an earlier one.
pub const READ_FORMAT_VERSIONS: [u32; 3] = [2, 3, FORMAT_VERSION];

/// Whether this side reads `myriad.her` version `version`; why not, when
/// not, as an older side would be told.
pub fn check_format_version(version: u32) -> Result<(), SyncError> {
    if READ_FORMAT_VERSIONS.contains(&version) {
        return Ok(());
    }
    Err(SyncError::new(format!(
        "format version {version} is not one this side reads (2, 3, {FORMAT_VERSION})"
    )))
}
/// The one person a synced memory can be with.
pub const OWNER: &str = "owner";
/// Longest entity id.
pub const MAX_ID_CHARS: usize = 160;

/// One batch of her, as sent or saved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Envelope {
    pub format: String,
    pub format_version: u32,
    /// Which birth of her this is; none until the site first gives one.
    #[serde(default)]
    pub lineage: Option<String>,
    /// The side that wrote the batch.
    pub origin: String,
    #[serde(default)]
    pub embedding_model: Option<EmbeddingModel>,
    pub entities: Vec<EntityVersion>,
    #[serde(default)]
    pub embeddings: Vec<Embedding>,
    #[serde(default)]
    pub assets: Vec<AssetRef>,
}

/// The kinds of entity, in the order a snapshot lists them (by name).
///
/// The first thirteen are what two sides compare before they first merge;
/// the rest (since format version 2) cross only when she moves or is
/// exported whole: what she said with the owner, what she proposed, her
/// pace and what she is doing now, which set each end wears, her state
/// toward the owner, the history of her persona's fields, (since format
/// version 3) the ledger of what she said to the owner and (since 4) what
/// stays on her mind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    AffectAnchor,
    AffectEvent,
    Conversation,
    Diary,
    FieldHistory,
    Intention,
    Memory,
    OnMind,
    Outfit,
    OwnerState,
    Pace,
    Persona,
    Present,
    ProactiveLine,
    SerialFollowing,
    SerialPast,
    SerialShelf,
    SerialWork,
    SoupGame,
    SpeechSaid,
    Sticker,
    Undertone,
    VitalsDay,
    Wearing,
}

impl Kind {
    pub const ALL: [Kind; 24] = [
        Kind::AffectAnchor,
        Kind::AffectEvent,
        Kind::Conversation,
        Kind::Diary,
        Kind::FieldHistory,
        Kind::Intention,
        Kind::Memory,
        Kind::OnMind,
        Kind::Outfit,
        Kind::OwnerState,
        Kind::Pace,
        Kind::Persona,
        Kind::Present,
        Kind::ProactiveLine,
        Kind::SerialFollowing,
        Kind::SerialPast,
        Kind::SerialShelf,
        Kind::SerialWork,
        Kind::SoupGame,
        Kind::SpeechSaid,
        Kind::Sticker,
        Kind::Undertone,
        Kind::VitalsDay,
        Kind::Wearing,
    ];

    /// What a pull for the first comparison lists, and what a comparison
    /// reads (format version 1's kinds).
    pub const COMPARED: [Kind; 13] = [
        Kind::AffectAnchor,
        Kind::AffectEvent,
        Kind::Diary,
        Kind::Memory,
        Kind::Outfit,
        Kind::Persona,
        Kind::SerialFollowing,
        Kind::SerialPast,
        Kind::SerialShelf,
        Kind::SerialWork,
        Kind::SoupGame,
        Kind::Sticker,
        Kind::VitalsDay,
    ];

    pub fn is_compared(self) -> bool {
        Self::COMPARED.contains(&self)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Kind::AffectAnchor => "affect_anchor",
            Kind::AffectEvent => "affect_event",
            Kind::Conversation => "conversation",
            Kind::Diary => "diary",
            Kind::FieldHistory => "field_history",
            Kind::Intention => "intention",
            Kind::Memory => "memory",
            Kind::OnMind => "on_mind",
            Kind::Outfit => "outfit",
            Kind::OwnerState => "owner_state",
            Kind::Pace => "pace",
            Kind::Persona => "persona",
            Kind::Present => "present",
            Kind::ProactiveLine => "proactive_line",
            Kind::SerialFollowing => "serial_following",
            Kind::SerialPast => "serial_past",
            Kind::SerialShelf => "serial_shelf",
            Kind::SerialWork => "serial_work",
            Kind::SoupGame => "soup_game",
            Kind::SpeechSaid => "speech_said",
            Kind::Sticker => "sticker",
            Kind::Undertone => "undertone",
            Kind::VitalsDay => "vitals_day",
            Kind::Wearing => "wearing",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == raw)
    }

    /// The id of a kind that has exactly one entity.
    pub fn fixed_id(self) -> Option<&'static str> {
        match self {
            Kind::Persona | Kind::Wearing => Some(PERSONA_ID),
            Kind::AffectAnchor | Kind::OwnerState => Some(OWNER),
            Kind::SerialPast => Some("past"),
            Kind::SerialShelf => Some("shelf"),
            Kind::SoupGame => Some(SOUP_GAME_ID),
            Kind::Pace => Some(PACE_ID),
            Kind::Present => Some(PRESENT_ID),
            Kind::Undertone => Some(UNDERTONE_ID),
            _ => None,
        }
    }

    /// The first format version that holds this kind (2 for every kind a
    /// side reads from before: this side reads none older).
    pub fn since(self) -> u32 {
        match self {
            Kind::OnMind => 4,
            Kind::SpeechSaid => 3,
            _ => 2,
        }
    }

    /// The states an entity of this kind can be in.
    fn states(self) -> &'static [State] {
        match self {
            Kind::Memory => &[State::Live, State::Retired],
            // Nothing on her mind is the usual: what was on it goes, and
            // that has to cross too.
            Kind::OnMind => &[State::Live, State::Deleted],
            // The records that can go: written gone in her log (`state.write`
            // deleted, no body), and live again under the same id when they
            // come back. One a side keeps only one of (her persona, her pace,
            // her anchor…) never goes.
            Kind::Outfit
            | Kind::AffectEvent
            | Kind::Diary
            | Kind::Intention
            | Kind::ProactiveLine
            | Kind::SerialFollowing
            | Kind::SerialWork
            | Kind::Sticker
            | Kind::VitalsDay => &[State::Live, State::Deleted],
            _ => &[State::Live],
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Her persona's id.
pub const PERSONA_ID: &str = "her";
/// The game of soup she plays with the owner, by the site's record id.
pub const SOUP_GAME_ID: &str = "p:owner";
/// Her pace's id.
pub const PACE_ID: &str = "pace";
/// Her undertone's id.
pub const UNDERTONE_ID: &str = "undertone";
/// What she is doing now: its id.
pub const PRESENT_ID: &str = "now";
/// What stays on her mind, of her own things: its id, in her own audience
/// (`own:`).
pub const ON_MIND_OWN_ID: &str = "own";
/// What stays on her mind about the owner: its id, between her and the
/// owner (personal). Each audience holds its own one, so a side that holds
/// only one audience folds it whole; at most one of the two is live, which
/// the writing side keeps (it writes the other deleted when it writes a new
/// one) and [`on_mind_now`] settles when both are.
pub const ON_MIND_OWNER_ID: &str = OWNER;
/// The ids of what stays on her mind, sorted.
pub const ON_MIND_IDS: [&str; 2] = [ON_MIND_OWN_ID, ON_MIND_OWNER_ID];

/// Of what is on her mind under both ids, the one it is when both are live
/// (one side wrote a new one and the other's deletion has not come yet, or
/// two sides each wrote one): the one that came to her later (`since`),
/// then the one she thought further later (`thoughtAt`), then the owner's.
/// Every side settles the same way from the bodies alone; none when given
/// none.
pub fn on_mind_now<'a>(
    minds: impl IntoIterator<Item = (&'a str, &'a OnMindBody)>,
) -> Option<(&'a str, &'a OnMindBody)> {
    minds
        .into_iter()
        .max_by_key(|(id, body)| (body.since, body.thought_at, *id == ON_MIND_OWNER_ID))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    #[default]
    Live,
    /// A memory she no longer holds (`invalidReason` says why). Retiring is
    /// one-way unless the owner restores it with a later revision.
    Retired,
    /// A record gone: an outfit the owner removed, a sticker she let go, a
    /// diary entry or a line past its keeping (body `null`). Only the kinds
    /// that can go; one that comes back is live again under its id.
    Deleted,
}

/// One entity at one revision.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EntityVersion {
    pub kind: Kind,
    /// Shared by both sides, never rewritten.
    pub id: String,
    pub rev: Rev,
    /// The side that wrote this revision.
    pub origin: String,
    #[serde(default)]
    pub state: State,
    pub body: Value,
    /// Of the canonical body ([`digest`]). Filled in by [`canonicalize`];
    /// a stated digest that does not match is refused.
    #[serde(default)]
    pub digest: String,
}

impl EntityVersion {
    /// Builds a canonical entity from a typed body.
    pub fn new<B: Serialize>(
        kind: Kind,
        id: impl Into<String>,
        rev: Rev,
        origin: impl Into<String>,
        state: State,
        body: &B,
    ) -> Result<Self, SyncError> {
        let body = serde_json::to_value(body).map_err(SyncError::from_json)?;
        canonicalize(Self {
            kind,
            id: id.into(),
            rev,
            origin: origin.into(),
            state,
            body,
            digest: String::new(),
        })
    }

    /// The canonical bytes of the whole entity.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        // An entity always serializes: every key is a string.
        canonical_bytes(&serde_json::to_value(self).expect("an entity serializes"))
    }

    /// The body as its kind's type.
    pub fn body_as<B: DeserializeOwned>(&self) -> Result<B, SyncError> {
        serde_json::from_value(self.body.clone())
            .map_err(|error| SyncError::new(format!("{} {:?}: body: {error}", self.kind, self.id)))
    }
}

/// Checks an entity and puts it in its one form: the body read as its
/// kind's type and written back, the digest computed. Whatever a side keeps
/// locally, this is what it compares, sends and saves.
pub fn canonicalize(mut entity: EntityVersion) -> Result<EntityVersion, SyncError> {
    let what =
        |message: String| SyncError::new(format!("{} {:?}: {message}", entity.kind, entity.id));
    check_id(&entity.id).map_err(|error| what(error.to_string()))?;
    check_kind_id(entity.kind, &entity.id).map_err(|error| what(error.to_string()))?;
    check_node(&entity.origin).map_err(|error| what(error.to_string()))?;
    if !entity.kind.states().contains(&entity.state) {
        return Err(what(format!(
            "a {} cannot be {:?}",
            entity.kind, entity.state
        )));
    }
    let body = std::mem::take(&mut entity.body);
    entity.body = normalize_body(entity.kind, entity.state, &entity.id, body)
        .map_err(|error| what(error.to_string()))?;
    let computed = digest(&entity.body);
    if !entity.digest.is_empty() && entity.digest != computed {
        return Err(what(format!(
            "digest {} does not match the body ({computed})",
            entity.digest
        )));
    }
    entity.digest = computed;
    Ok(entity)
}

/// Checks one entity's body against its kind, id and state, as
/// [`canonicalize`] does, and gives it in its one form: what her log's
/// `state.write` rows carry (`myriad_persona_log::payloads`).
pub fn check_body(kind: Kind, state: State, id: &str, body: Value) -> Result<Value, SyncError> {
    check_id(id)?;
    check_kind_id(kind, id)?;
    if !kind.states().contains(&state) {
        return Err(SyncError::new(format!("a {kind} cannot be {state:?}")));
    }
    normalize_body(kind, state, id, body)
}

/// Checks a whole batch and puts it in its one form: entities and assets
/// canonical and sorted, each listed once.
pub fn canonicalize_envelope(mut envelope: Envelope) -> Result<Envelope, SyncError> {
    if envelope.format != FORMAT {
        return Err(SyncError::new(format!("format is {FORMAT:?}")));
    }
    check_format_version(envelope.format_version)?;
    check_node(&envelope.origin)?;
    if let Some(model) = &mut envelope.embedding_model {
        model.model = model.model.trim().to_string();
    }
    envelope.entities = envelope
        .entities
        .into_iter()
        .map(canonicalize)
        .collect::<Result<_, _>>()?;
    envelope
        .entities
        .sort_by(|a, b| (a.kind, &a.id).cmp(&(b.kind, &b.id)));
    if envelope
        .entities
        .windows(2)
        .any(|pair| (pair[0].kind, &pair[0].id) == (pair[1].kind, &pair[1].id))
    {
        return Err(SyncError::new("an entity is listed twice"));
    }
    // What a later format added is refused in an earlier one: a side that
    // reads only that one would have refused the whole envelope.
    for entity in &envelope.entities {
        if entity.kind.since() > envelope.format_version {
            return Err(SyncError::new(format!(
                "format version {} has no {}",
                envelope.format_version, entity.kind
            )));
        }
        if envelope.format_version < 4 && holds_later_fields(entity) {
            return Err(SyncError::new(format!(
                "format version {} has no when, happened, refs or wordsAt in a memory",
                envelope.format_version
            )));
        }
    }
    for asset in &mut envelope.assets {
        asset.check()?;
    }
    envelope.assets.sort_by(|a, b| a.id.cmp(&b.id));
    envelope.assets.dedup();
    if envelope
        .assets
        .windows(2)
        .any(|pair| pair[0].id == pair[1].id)
    {
        return Err(SyncError::new("one asset id is listed as two assets"));
    }
    for embedding in &envelope.embeddings {
        if embedding.digest.len() != 32
            || !embedding
                .digest
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit())
        {
            return Err(SyncError::new("an embedding's digest is 32 hex characters"));
        }
    }
    envelope
        .embeddings
        .sort_by(|a, b| a.memory_id.cmp(&b.memory_id));
    Ok(envelope)
}

/// Whether an entity in its one form holds a field a later version added
/// to its kind (a memory's `when`, `happened`, `refs` or `wordsAt`, format 4).
fn holds_later_fields(entity: &EntityVersion) -> bool {
    entity.kind == Kind::Memory
        && ["when", "happened", "refs", "wordsAt"]
            .iter()
            .any(|field| entity.body.get(field).is_some_and(|value| !value.is_null()))
}

/// The id a kind's entity must have: its one id, or for what is on her mind
/// one of its two.
fn check_kind_id(kind: Kind, id: &str) -> Result<(), SyncError> {
    if let Some(fixed) = kind.fixed_id()
        && id != fixed
    {
        return Err(SyncError::new(format!("the id of a {kind} is {fixed:?}")));
    }
    if kind == Kind::OnMind && !ON_MIND_IDS.contains(&id) {
        return Err(SyncError::new(format!(
            "the id of an on_mind is one of {ON_MIND_IDS:?}"
        )));
    }
    Ok(())
}

fn check_id(id: &str) -> Result<(), SyncError> {
    if id.is_empty() || id.chars().count() > MAX_ID_CHARS {
        return Err(SyncError::new(format!(
            "id must be 1 to {MAX_ID_CHARS} characters"
        )));
    }
    if id.chars().any(char::is_control) {
        return Err(SyncError::new("id has a control character"));
    }
    Ok(())
}

fn typed<B: DeserializeOwned + Serialize>(body: Value) -> Result<Value, SyncError> {
    let typed: B = serde_json::from_value(body).map_err(SyncError::from_json)?;
    serde_json::to_value(typed).map_err(SyncError::from_json)
}

fn checked<B: DeserializeOwned + Serialize + CheckBody>(body: Value) -> Result<Value, SyncError> {
    let mut typed: B = serde_json::from_value(body).map_err(SyncError::from_json)?;
    typed.check_body()?;
    serde_json::to_value(typed).map_err(SyncError::from_json)
}

fn normalize_body(kind: Kind, state: State, id: &str, body: Value) -> Result<Value, SyncError> {
    if state == State::Deleted {
        return match body {
            Value::Null => Ok(Value::Null),
            _ => Err(SyncError::new("a deleted entity's body is null")),
        };
    }
    let body = match kind {
        Kind::AffectAnchor => checked::<AffectAnchorBody>(body)?,
        Kind::AffectEvent => checked::<AffectEventBody>(body)?,
        Kind::Diary => checked::<DiaryBody>(body)?,
        Kind::Memory => {
            let mut memory: MemoryBody =
                serde_json::from_value(body).map_err(SyncError::from_json)?;
            if memory.invalid_at.is_some() != (state == State::Retired) {
                return Err(SyncError::new(
                    "a memory is retired exactly when it has invalidAt",
                ));
            }
            memory.check_body()?;
            serde_json::to_value(memory).map_err(SyncError::from_json)?
        }
        Kind::OnMind => {
            let body = checked::<OnMindBody>(body)?;
            if (body["about"] == OWNER) != (id == ON_MIND_OWNER_ID) {
                return Err(SyncError::new(format!(
                    "what is on her mind about the owner is {ON_MIND_OWNER_ID:?}, her own \
                     {ON_MIND_OWN_ID:?}"
                )));
            }
            body
        }
        Kind::Outfit => checked::<OutfitBody>(body)?,
        Kind::Persona => checked::<PersonaBody>(body)?,
        Kind::SerialFollowing => {
            let following: serial::Following =
                serde_json::from_value(body).map_err(SyncError::from_json)?;
            if following.id != id {
                return Err(SyncError::new("a serial followed is under its work's id"));
            }
            serde_json::to_value(following).map_err(SyncError::from_json)?
        }
        Kind::SerialPast => typed::<serial::Past>(body)?,
        Kind::SerialShelf => typed::<serial::Shelf>(body)?,
        Kind::SerialWork => {
            let work: serial::Work = serde_json::from_value(body).map_err(SyncError::from_json)?;
            if work.id != id {
                return Err(SyncError::new("a work is under its own id"));
            }
            serde_json::to_value(work).map_err(SyncError::from_json)?
        }
        Kind::SoupGame => typed::<soup::Game>(body)?,
        Kind::Sticker => checked::<StickerBody>(body)?,
        Kind::Conversation => checked::<ConversationBody>(body)?,
        Kind::FieldHistory => {
            let mut history: FieldHistoryBody =
                serde_json::from_value(body).map_err(SyncError::from_json)?;
            history.check_body()?;
            if id != history.id() {
                return Err(SyncError::new(
                    "a field's past value is under <field>@<its revision>",
                ));
            }
            serde_json::to_value(history).map_err(SyncError::from_json)?
        }
        Kind::Intention => checked::<IntentionBody>(body)?,
        Kind::OwnerState => typed::<OwnerStateBody>(body)?,
        Kind::Pace => checked::<PaceBody>(body)?,
        Kind::Undertone => checked::<UndertoneBody>(body)?,
        Kind::Present => typed::<PresentBody>(body)?,
        Kind::ProactiveLine => checked::<ProactiveLineBody>(body)?,
        Kind::SpeechSaid => checked::<SpeechSaidBody>(body)?,
        Kind::Wearing => checked::<WearingBody>(body)?,
        Kind::VitalsDay => {
            let mut day: vitals::Day =
                serde_json::from_value(body).map_err(SyncError::from_json)?;
            strip_groups(&mut day);
            match id.split_once('@') {
                Some((date, origin)) if date == day.day && check_node(origin).is_ok() => {}
                _ => {
                    return Err(SyncError::new(
                        "a day of vitals is under <day>@<the side that counted it>",
                    ));
                }
            }
            serde_json::to_value(day).map_err(SyncError::from_json)?
        }
    };
    Ok(body)
}

/// Which groups talked never leaves the side that counted them: a day
/// crosses with each group's counts (what merging two sides' days needs),
/// not the group's id, in an order that says nothing about which it was.
fn strip_groups(day: &mut vitals::Day) {
    for group in &mut day.groups {
        group.venue.clear();
    }
    day.groups
        .sort_by_key(|group| std::cmp::Reverse((group.lines, group.hers, group.others)));
}

/// A body's own rules, past its shape.
pub(crate) trait CheckBody {
    fn check_body(&mut self) -> Result<(), SyncError>;
}

/// Where a memory was made: her own life, or alone with the owner. Group
/// memories and anyone else's private ones never cross.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryVenue {
    Own,
    Private,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MemoryAudience {
    pub venue: MemoryVenue,
    /// `["owner"]` in private, `[]` in her own.
    pub members: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Concept {
    pub name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MemoryBody {
    pub kind: String,
    pub content: String,
    /// Opaque: carried as written.
    #[serde(default)]
    pub evidence: Option<String>,
    pub speaker: String,
    pub source: String,
    pub audience: MemoryAudience,
    #[serde(default)]
    pub concepts: Vec<Concept>,
    pub importance: f64,
    pub valid_from: i64,
    pub created_at: i64,
    #[serde(default)]
    pub invalid_at: Option<i64>,
    #[serde(default)]
    pub invalid_reason: Option<String>,
    /// The memory that took this one's place, when one did.
    #[serde(default)]
    pub superseded_by: Option<String>,
    /// When it would come to mind (format version 4): a few moments it was
    /// kept for, as the writing side's extraction gave them
    /// ([`crate::memory::when_holds`]). Absent when none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub when: Vec<String>,
    /// When what it tells of happened (format version 4), as a node's entry
    /// says it: not when it was said. Absent when not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub happened: Option<crate::memory::Happened>,
    /// The originals it rests on (format version 4): `<type>:<id>` of the
    /// writing side's own (`message:<id>`…), never a `memory:`. Sorted and
    /// each once in its one form; absent when none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refs: Vec<String>,
    /// When its words (`content` and `kind`) last changed (format version
    /// 4), as every time here in microseconds: not when it was last touched.
    /// Whose words stand in a merge goes by it. Absent when never kept, and
    /// the entity's revision stands for it then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words_at: Option<i64>,
}

impl CheckBody for MemoryBody {
    fn check_body(&mut self) -> Result<(), SyncError> {
        if self.content.trim().is_empty() {
            return Err(SyncError::new("a memory has content"));
        }
        if !crate::memory::when_holds(&self.when) {
            return Err(SyncError::new(
                "a memory says when it would come to mind out of its bounds",
            ));
        }
        if let Some(happened) = &self.happened {
            happened.check().map_err(SyncError::new)?;
        }
        self.refs.sort();
        self.refs.dedup();
        if !crate::memory::refs_hold(&self.refs) {
            return Err(SyncError::new(
                "a memory's refs are at most 64 originals, each <type>:<id>",
            ));
        }
        if !self.importance.is_finite() {
            return Err(SyncError::new("importance is a number"));
        }
        if self.words_at.is_some_and(|at| at < 0) {
            return Err(SyncError::new("a memory's words changed after 1970"));
        }
        let members = &self.audience.members;
        let ok = match self.audience.venue {
            MemoryVenue::Own => members.is_empty(),
            MemoryVenue::Private => members.len() == 1 && members[0] == OWNER,
        };
        if !ok {
            return Err(SyncError::new(
                "a memory is with nobody (her own) or with the owner alone",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DiaryBody {
    pub content: String,
    pub source: String,
    pub created_at: i64,
    /// Always `"owner"`.
    pub subject: String,
}

impl CheckBody for DiaryBody {
    fn check_body(&mut self) -> Result<(), SyncError> {
        if self.subject != OWNER {
            return Err(SyncError::new("a diary entry crosses only for the owner"));
        }
        Ok(())
    }
}

/// Her mood and emotion.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Affect {
    pub mood: f64,
    pub arousal: f64,
    pub emotion: f64,
    pub emotion_arousal: f64,
}

impl Affect {
    fn check(&self) -> Result<(), SyncError> {
        if [self.mood, self.arousal, self.emotion, self.emotion_arousal]
            .iter()
            .all(|value| value.is_finite())
        {
            Ok(())
        } else {
            Err(SyncError::new("affect values are numbers"))
        }
    }
}

/// Her affect toward the owner at `at`, with every event up to
/// `throughEvent` folded in. Only the site writes it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AffectAnchorBody {
    pub affect: Affect,
    pub at: i64,
    #[serde(default)]
    pub through_event: Option<String>,
}

impl CheckBody for AffectAnchorBody {
    fn check_body(&mut self) -> Result<(), SyncError> {
        self.affect.check()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Baseline {
    pub mood: f64,
    pub arousal: f64,
}

/// One change of her affect toward the owner. Appended, never edited.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AffectEventBody {
    /// Always `"owner"`.
    pub subject: String,
    pub at: i64,
    pub cause: String,
    pub impulse: AffectImpulse,
    /// The baseline used then.
    pub baseline: Baseline,
    /// For audit and display; replay reads neither.
    pub before: Affect,
    pub after: Affect,
    /// Applied at the anchor because it arrived after its time was folded.
    #[serde(default)]
    pub late: bool,
}

impl CheckBody for AffectEventBody {
    fn check_body(&mut self) -> Result<(), SyncError> {
        if self.subject != OWNER {
            return Err(SyncError::new("an affect event crosses only for the owner"));
        }
        self.before.check()?;
        self.after.check()
    }
}

/// The kind of file an asset is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetType {
    /// A compiled rig: `manifest.json` and its atlas. The id is
    /// [`crate::rig_package_id`].
    Rig,
    /// A picture: portrait, sticker, sticker avatar. The id is sha256 of
    /// its bytes.
    Image,
}

/// A file an entity refers to. Fetched on demand by id, never inlined.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AssetRef {
    /// 64 lowercase hex.
    pub id: String,
    #[serde(rename = "type")]
    pub kind: AssetType,
    pub bytes: u64,
    pub media_type: String,
}

impl AssetRef {
    fn check(&mut self) -> Result<(), SyncError> {
        if self.id.len() != 64 || !self.id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(SyncError::new("an asset id is 64 hex characters"));
        }
        self.id.make_ascii_lowercase();
        if self.media_type.trim().is_empty() {
            return Err(SyncError::new("an asset has a media type"));
        }
        Ok(())
    }
}

/// A picture an entity refers to: the image itself, or, when the side has
/// a picture there but cannot read it (an outside address that no longer
/// answers, a file gone missing), a mark saying so. A side shows the mark
/// ("a picture on the site cannot be read") instead of fetching anything.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Picture {
    Image(AssetRef),
    Unreadable(UnreadablePicture),
}

/// `{"unreadable": true}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UnreadablePicture {
    pub unreadable: bool,
}

impl Picture {
    /// The mark for a picture that cannot be read.
    pub fn unreadable() -> Self {
        Self::Unreadable(UnreadablePicture { unreadable: true })
    }

    /// The image, when there is one to fetch.
    pub fn asset(&self) -> Option<&AssetRef> {
        match self {
            Self::Image(asset) => Some(asset),
            Self::Unreadable(_) => None,
        }
    }

    pub fn is_unreadable(&self) -> bool {
        matches!(self, Self::Unreadable(_))
    }

    pub(crate) fn check(&mut self) -> Result<(), SyncError> {
        match self {
            Self::Image(asset) => {
                asset.check()?;
                if asset.kind != AssetType::Image {
                    return Err(SyncError::new("a picture is an image"));
                }
                Ok(())
            }
            Self::Unreadable(mark) if mark.unreadable => Ok(()),
            Self::Unreadable(_) => Err(SyncError::new(
                "a picture is an image or {\"unreadable\": true}",
            )),
        }
    }
}

impl From<AssetRef> for Picture {
    fn from(asset: AssetRef) -> Self {
        Self::Image(asset)
    }
}

/// A saved outfit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OutfitBody {
    #[serde(default)]
    pub name: Option<String>,
    pub clothing_style: String,
    /// What she wears, as the wardrobe keeps it.
    pub outfit: Value,
    #[serde(default)]
    pub visual_identity: Option<Value>,
    /// `bust` or `fullBody`; absent is a bust.
    #[serde(default)]
    pub profile: Option<String>,
    #[serde(default)]
    pub generation_fingerprint: Option<String>,
    /// The bust set a full-body set was drawn from.
    #[serde(default)]
    pub reference_outfit_id: Option<String>,
    /// None when the set has no portrait of its own.
    #[serde(default)]
    pub portrait: Option<Picture>,
    #[serde(default)]
    pub rig: Option<AssetRef>,
}

impl CheckBody for OutfitBody {
    fn check_body(&mut self) -> Result<(), SyncError> {
        if let Some(profile) = &self.profile
            && profile != "bust"
            && profile != "fullBody"
        {
            return Err(SyncError::new("an outfit's profile is bust or fullBody"));
        }
        if !self.outfit.is_object() {
            return Err(SyncError::new("an outfit's outfit is an object"));
        }
        if let Some(portrait) = &mut self.portrait {
            portrait.check()?;
        }
        if let Some(rig) = &mut self.rig {
            rig.check()?;
            if rig.kind != AssetType::Rig {
                return Err(SyncError::new("a rig is a rig"));
            }
        }
        Ok(())
    }
}

/// A sticker of her.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StickerBody {
    /// What it shows.
    pub picture: String,
    /// What she sends it for.
    pub meaning: String,
    /// The look it was drawn of (`myriad_merope::stickers::identity_key`):
    /// a sticker of how she no longer looks is not offered.
    pub identity: String,
    pub created_at: i64,
    pub image: Picture,
    /// How many times she has sent it, when the side counts.
    #[serde(default)]
    pub sent: Option<u32>,
    #[serde(default)]
    pub last_sent_at: Option<i64>,
}

impl CheckBody for StickerBody {
    fn check_body(&mut self) -> Result<(), SyncError> {
        self.image.check()
    }
}

/// One of her private conversations with the owner, with every line of it
/// (D14: conversations are kept only where she lives). Not a group's, not
/// Work, not one the owner deleted.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationBody {
    #[serde(default)]
    pub title: Option<String>,
    pub created_at: i64,
    pub last_active_at: i64,
    /// Oldest first.
    pub lines: Vec<ConversationLine>,
}

/// A line of a conversation: the owner's or hers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConversationLine {
    /// Unique within the conversation.
    pub id: String,
    /// `user` (the owner) or `assistant` (her).
    pub role: String,
    /// As written, with the addresses of the pictures in it.
    pub content: String,
    pub at: i64,
    /// Her line was cut off: how (`partial`, `unheard_end`, …), as the side
    /// marked it.
    #[serde(default)]
    pub cut_off: Option<String>,
    /// How many of its characters were heard aloud, when known.
    #[serde(default)]
    pub heard_chars: Option<u64>,
    /// The pictures the content shows, by the address written in it: the
    /// side that takes the line in puts each in its own library and
    /// rewrites the address.
    #[serde(default)]
    pub pictures: Vec<LinePicture>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LinePicture {
    pub url: String,
    pub image: Picture,
}

fn check_role(role: &str) -> Result<(), SyncError> {
    match role {
        "user" | "assistant" => Ok(()),
        _ => Err(SyncError::new(
            "a line is the owner's (user) or hers (assistant)",
        )),
    }
}

impl CheckBody for ConversationBody {
    fn check_body(&mut self) -> Result<(), SyncError> {
        let mut ids = std::collections::BTreeSet::new();
        for line in &mut self.lines {
            check_role(&line.role)?;
            if line.id.is_empty() || !ids.insert(line.id.clone()) {
                return Err(SyncError::new("each line of a conversation has its own id"));
            }
            for picture in &mut line.pictures {
                picture.image.check()?;
            }
        }
        self.lines.sort_by(|a, b| (a.at, &a.id).cmp(&(b.at, &b.id)));
        Ok(())
    }
}

/// A line she said to the owner unprompted (D27: marked when cut off, as
/// her replies are).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProactiveLineBody {
    pub role: String,
    pub content: String,
    pub at: i64,
    /// The `say` it came from, when it came from one.
    #[serde(default)]
    pub say_id: Option<String>,
    /// Why she wrote, as the side keyed it.
    #[serde(default)]
    pub event_key: Option<String>,
    /// The owner was told of it.
    #[serde(default)]
    pub notified: bool,
    #[serde(default)]
    pub cut_off: Option<String>,
    #[serde(default)]
    pub heard_chars: Option<u64>,
}

impl CheckBody for ProactiveLineBody {
    fn check_body(&mut self) -> Result<(), SyncError> {
        check_role(&self.role)
    }
}

/// A line in the ledger of what she said to the owner (her log's
/// `speech.said`, said in private with the owner), called on or not: what
/// every judgment of whether to speak reads, so it goes where she goes.
/// What she said in a group stays with the side that holds the group.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpeechSaidBody {
    pub at: i64,
    /// Her words as they went out.
    pub text: String,
    /// Where it was said: `web`, `app` or another surface.
    pub place: String,
    /// Why she said it, as `myriad_merope::speech::Source` names it.
    pub source: String,
    /// She was called on rather than speaking unasked.
    pub called: bool,
    /// The thing it was about, by its key.
    #[serde(default)]
    pub thing: Option<String>,
    /// The way out it took on the side that said it.
    pub exit: String,
    /// How much of it went out (`myriad_merope::speech::Extent`).
    pub extent: String,
    #[serde(default)]
    pub heard: Option<u32>,
    #[serde(default)]
    pub interrupted: bool,
    /// The side's own id for the line, when it has one.
    #[serde(default)]
    pub line: Option<String>,
}

impl CheckBody for SpeechSaidBody {
    fn check_body(&mut self) -> Result<(), SyncError> {
        if [&self.place, &self.source, &self.exit, &self.extent]
            .into_iter()
            .any(|word| word.trim().is_empty())
        {
            return Err(SyncError::new(
                "a said line names where, why, which way out and how much went out",
            ));
        }
        Ok(())
    }
}

/// Something she proposed to do for the owner, open or settled. The Work
/// it led to is the platform's and stays where it ran; what came of it is
/// `resultSummary`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IntentionBody {
    pub summary: String,
    pub reason_code: String,
    /// `proposed`, `accepted`, `done`, … as the side keeps it.
    pub status: String,
    /// What she would do, where and on which device (`WorkProposal`).
    #[serde(default)]
    pub proposal: Option<Value>,
    #[serde(default)]
    pub result_summary: Option<String>,
    #[serde(default)]
    pub source_event_id: Option<String>,
    #[serde(default)]
    pub accept_source: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(default)]
    pub expires_at: Option<i64>,
}

impl CheckBody for IntentionBody {
    fn check_body(&mut self) -> Result<(), SyncError> {
        if self.status.trim().is_empty() {
            return Err(SyncError::new("an intention has a status"));
        }
        if self
            .proposal
            .as_ref()
            .is_some_and(|proposal| !proposal.is_object())
        {
            return Err(SyncError::new("a proposal is an object"));
        }
        Ok(())
    }
}

/// A value a persona field had before a write replaced it, kept as her
/// history (it can be put back). Under `<field>@<the value's revision>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FieldHistoryBody {
    pub field: String,
    /// `null` when the field was not set.
    pub value: Value,
    pub rev: Rev,
    pub origin: String,
    pub replaced_at: i64,
    pub replaced_by_rev: Rev,
    /// `edit`, `subject`, `lww`, … (`ReplacedValue::reason`).
    pub reason: String,
}

impl FieldHistoryBody {
    /// The id it crosses under.
    pub fn id(&self) -> String {
        format!("{}@{}", self.field, self.rev)
    }
}

impl CheckBody for FieldHistoryBody {
    fn check_body(&mut self) -> Result<(), SyncError> {
        if self.field.trim().is_empty() || self.reason.trim().is_empty() {
            return Err(SyncError::new(
                "a past value names its field and why it went",
            ));
        }
        check_node(&self.origin)
    }
}

/// Her state toward the owner besides her affect (which is the anchor and
/// its events): what they are doing, when not to disturb them, and when
/// each last wrote or went.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OwnerStateBody {
    #[serde(default)]
    pub activity: Option<String>,
    #[serde(default)]
    pub activity_updated_at: Option<i64>,
    #[serde(default)]
    pub do_not_disturb: bool,
    #[serde(default)]
    pub dnd_start_minute: Option<i32>,
    #[serde(default)]
    pub dnd_end_minute: Option<i32>,
    #[serde(default)]
    pub last_user_message_at: Option<i64>,
    #[serde(default)]
    pub last_proactive_at: Option<i64>,
    /// When listening together last lifted her mood.
    #[serde(default)]
    pub music_mood_credited_at: Option<i64>,
}

/// Her pace (`myriad_merope::pace`): her usual as of a day, and the minutes
/// she lazed about on each day kept.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PaceBody {
    #[serde(default)]
    pub pace: Option<pace::Pace>,
    /// By day (`YYYY-MM-DD`, her day).
    #[serde(default)]
    pub lazed: std::collections::BTreeMap<String, f64>,
}

/// Her undertone (`myriad_merope::undertone`): numbers and a date, made
/// on her host from her own days only.
pub type UndertoneBody = myriad_merope::undertone::Undertone;

impl CheckBody for UndertoneBody {
    fn check_body(&mut self) -> Result<(), SyncError> {
        if self.holds() {
            Ok(())
        } else {
            Err(SyncError::new("an undertone is days lived and leanings in range"))
        }
    }
}

impl CheckBody for PaceBody {
    fn check_body(&mut self) -> Result<(), SyncError> {
        for (day, minutes) in &self.lazed {
            if chrono::NaiveDate::parse_from_str(day, "%Y-%m-%d").is_err() || !minutes.is_finite() {
                return Err(SyncError::new("lazing is minutes by day"));
            }
        }
        if self
            .pace
            .as_ref()
            .is_some_and(|pace| !pace.usual_minutes.is_finite())
        {
            return Err(SyncError::new("her usual is a number"));
        }
        Ok(())
    }
}

/// What stays on her mind (format version 4; the rules are
/// `myriad_merope::on_mind`): the one thing she keeps turning over, as it
/// crosses. Who it is about is nobody (her own things, id
/// [`ON_MIND_OWN_ID`]) or `"owner"` (id [`ON_MIND_OWNER_ID`]): one about
/// anyone else never leaves the side that keeps it, for their id would.
/// Nothing on her mind, the usual, is the entity deleted. Times are Unix
/// microseconds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OnMindBody {
    /// What it is, in her words.
    pub what: String,
    /// Where she has got to with it; absent until she has thought it on.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub so_far: String,
    /// `"owner"` when it is about the owner; absent for her own things.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    /// What it came from: the key of a thing of her own, or `talk`.
    pub from: String,
    pub since: i64,
    /// When she last thought it further (`since` until she has).
    pub thought_at: i64,
    #[serde(default)]
    pub steps: u32,
}

impl OnMindBody {
    /// The id it crosses under: by whom it is about.
    pub fn id(&self) -> &'static str {
        match self.about {
            Some(_) => ON_MIND_OWNER_ID,
            None => ON_MIND_OWN_ID,
        }
    }

    /// The record a side keeps as it crosses; `owner` is the id that side
    /// keeps the owner under. None when it is about anyone else (or about
    /// someone, and the side names no owner).
    pub fn of(on_mind: &myriad_merope::on_mind::OnMind, owner: Option<i32>) -> Option<Self> {
        let about = match on_mind.about {
            None => None,
            Some(them) if Some(them) == owner => Some(OWNER.to_string()),
            Some(_) => return None,
        };
        Some(Self {
            what: on_mind.what.clone(),
            so_far: on_mind.so_far.clone(),
            about,
            from: on_mind.from.clone(),
            since: on_mind.since.timestamp_micros(),
            thought_at: on_mind.thought_at.timestamp_micros(),
            steps: on_mind.steps,
        })
    }

    /// Back to the record a side keeps, the owner under `owner`: None when
    /// it is about the owner and the side names none, or a time is out of
    /// range.
    pub fn to_on_mind(&self, owner: Option<i32>) -> Option<myriad_merope::on_mind::OnMind> {
        let about = match &self.about {
            None => None,
            Some(_) => Some(owner?),
        };
        Some(myriad_merope::on_mind::OnMind {
            what: self.what.clone(),
            so_far: self.so_far.clone(),
            about,
            from: self.from.clone(),
            since: chrono::DateTime::from_timestamp_micros(self.since)?,
            thought_at: chrono::DateTime::from_timestamp_micros(self.thought_at)?,
            steps: self.steps,
        })
    }
}

impl CheckBody for OnMindBody {
    fn check_body(&mut self) -> Result<(), SyncError> {
        use myriad_merope::on_mind::{MAX_SO_FAR_CHARS, MAX_WHAT_CHARS};
        if self.what.trim().is_empty() || self.what.chars().count() > MAX_WHAT_CHARS {
            return Err(SyncError::new(format!(
                "what is on her mind is 1 to {MAX_WHAT_CHARS} characters"
            )));
        }
        if self.so_far.chars().count() > MAX_SO_FAR_CHARS {
            return Err(SyncError::new(format!(
                "where she has got to is at most {MAX_SO_FAR_CHARS} characters"
            )));
        }
        if self.from.trim().is_empty() {
            return Err(SyncError::new("what is on her mind came from something"));
        }
        if self.about.as_deref().is_some_and(|about| about != OWNER) {
            return Err(SyncError::new(
                "what is on her mind is about nobody or the owner",
            ));
        }
        if self.thought_at < self.since {
            return Err(SyncError::new(
                "she thought it further no earlier than it came to her",
            ));
        }
        Ok(())
    }
}

/// What she is in the middle of now, if anything: a thing of her own, or
/// lazing about. Kept briefly; a side that takes an old one lets it go by.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PresentBody {
    #[serde(default)]
    pub doing: Option<PresentDoing>,
    #[serde(default)]
    pub lazing: Option<PresentLazing>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PresentDoing {
    pub thing: sources::Thing,
    pub started: i64,
    pub ends: i64,
    pub why: String,
    #[serde(default)]
    pub had_before: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PresentLazing {
    pub kind: String,
    pub started: i64,
    pub ends: i64,
}

/// Which set each end wears (D7), by end: `site` (its bust set and its
/// full-body set), `app:<device>` (the set that app wears), `local` (an
/// app with no site).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WearingBody {
    pub ends: std::collections::BTreeMap<String, Worn>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Worn {
    /// The set worn (a bust, or the only set an app wears).
    #[serde(default)]
    pub outfit: Option<String>,
    /// The full-body set, where the end has one.
    #[serde(default)]
    pub full_body: Option<String>,
}

impl CheckBody for WearingBody {
    fn check_body(&mut self) -> Result<(), SyncError> {
        for end in self.ends.keys() {
            let ok = match end.strip_prefix("app:") {
                Some(device) => check_node(device).is_ok(),
                None => end == "site" || end == "local",
            };
            if !ok {
                return Err(SyncError::new("an end is site, local or app:<device>"));
            }
        }
        Ok(())
    }
}

/// Which model a memory's vector came from. Two sides share vectors only
/// when this is equal; where the model is served from and with whose key
/// is no part of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EmbeddingModel {
    /// The model name, trimmed.
    pub model: String,
    pub dims: u32,
}

/// A memory's vector.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Embedding {
    pub memory_id: String,
    /// Of the text embedded: the first 16 bytes of sha256, in hex, of the
    /// memory as recall reads it, trimmed: `myriad_merope::cues::as_read`
    /// of its content and its `when` (the content, then each `when` a
    /// line; the content alone when it has none). A side that takes a
    /// vector whose digest is not that of the memory it takes embeds it
    /// again.
    pub digest: String,
    /// f32 little-endian, base64.
    pub vector: String,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn entity(kind: Kind, id: &str, state: State, body: Value) -> EntityVersion {
        EntityVersion {
            kind,
            id: id.into(),
            rev: "001760000000123-000000-site".parse().unwrap(),
            origin: "site".into(),
            state,
            body,
            digest: String::new(),
        }
    }

    fn memory(venue: &str, members: Value) -> Value {
        json!({
            "kind": "fact", "content": "她喜欢雨天", "speaker": "user", "source": "chat",
            "audience": {"venue": venue, "members": members},
            "importance": 0.5, "validFrom": 1, "createdAt": 1,
        })
    }

    #[test]
    fn a_memory_is_with_the_owner_or_nobody() {
        assert!(
            canonicalize(entity(
                Kind::Memory,
                "m1",
                State::Live,
                memory("private", json!(["owner"]))
            ))
            .is_ok()
        );
        assert!(
            canonicalize(entity(
                Kind::Memory,
                "m1",
                State::Live,
                memory("own", json!([]))
            ))
            .is_ok()
        );
        for (venue, members) in [
            ("private", json!(["7"])),
            ("private", json!([])),
            ("own", json!(["owner"])),
            ("group", json!(["owner"])),
        ] {
            assert!(
                canonicalize(entity(
                    Kind::Memory,
                    "m1",
                    State::Live,
                    memory(venue, members.clone())
                ))
                .is_err(),
                "{venue} {members}"
            );
        }
    }

    #[test]
    fn retired_is_exactly_having_invalid_at() {
        let mut body = memory("own", json!([]));
        assert!(canonicalize(entity(Kind::Memory, "m", State::Retired, body.clone())).is_err());
        body["invalidAt"] = json!(5);
        body["invalidReason"] = json!("superseded");
        assert!(canonicalize(entity(Kind::Memory, "m", State::Live, body.clone())).is_err());
        let retired = canonicalize(entity(Kind::Memory, "m", State::Retired, body)).unwrap();
        assert_eq!(retired.body["invalidReason"], "superseded");
    }

    /// A side that kept a memory as retired without saying when (native
    /// rows from before retirement times) gives its last write time as
    /// `invalidAt` (R9), with or without a reason, even the moment it was
    /// written; the format takes it like any other retirement.
    #[test]
    fn a_retirement_time_taken_from_the_last_write_is_a_retirement_time() {
        let mut body = memory("own", json!([]));
        body["createdAt"] = json!(1_760_000_000_000_000_i64);
        body["validFrom"] = json!(1_760_000_000_000_000_i64);
        body["invalidAt"] = json!(1_760_000_000_000_000_i64);
        let retired = canonicalize(entity(Kind::Memory, "m", State::Retired, body)).unwrap();
        assert_eq!(retired.body["invalidAt"], 1_760_000_000_000_000_i64);
        assert_eq!(retired.body["invalidReason"], Value::Null);
    }

    #[test]
    fn missing_optionals_and_key_order_do_not_change_the_digest() {
        let terse = canonicalize(entity(
            Kind::Memory,
            "m",
            State::Live,
            memory("own", json!([])),
        ))
        .unwrap();
        let mut spelled = memory("own", json!([]));
        spelled["evidence"] = Value::Null;
        spelled["concepts"] = json!([]);
        spelled["supersededBy"] = Value::Null;
        let spelled = canonicalize(entity(Kind::Memory, "m", State::Live, spelled)).unwrap();
        assert_eq!(terse.digest, spelled.digest);
        assert_eq!(terse.canonical_bytes(), spelled.canonical_bytes());
    }

    #[test]
    fn unknown_fields_wrong_ids_and_wrong_digests_are_refused() {
        let mut body = memory("own", json!([]));
        body["strength"] = json!(3);
        assert!(canonicalize(entity(Kind::Memory, "m", State::Live, body)).is_err());
        let persona = json!({"fields": {}});
        assert!(canonicalize(entity(Kind::Persona, "site", State::Live, persona.clone())).is_err());
        let mut stated = entity(Kind::Persona, "her", State::Live, persona);
        stated.digest = "00".repeat(16);
        assert!(canonicalize(stated).is_err());
        assert!(
            canonicalize(entity(
                Kind::Memory,
                "",
                State::Live,
                memory("own", json!([]))
            ))
            .is_err()
        );
    }

    #[test]
    fn only_an_outfit_is_deleted_and_then_its_body_is_null() {
        assert!(canonicalize(entity(Kind::Outfit, "coat", State::Deleted, Value::Null)).is_ok());
        assert!(canonicalize(entity(Kind::Outfit, "coat", State::Deleted, json!({}))).is_err());
        assert!(canonicalize(entity(Kind::Diary, "d", State::Deleted, Value::Null)).is_ok());
        assert!(canonicalize(entity(Kind::Diary, "d", State::Deleted, json!({}))).is_err());
        // One a side keeps only one of never goes.
        assert!(canonicalize(entity(Kind::Pace, "pace", State::Deleted, Value::Null)).is_err());
        assert!(canonicalize(entity(Kind::Persona, "her", State::Deleted, Value::Null)).is_err());
    }

    #[test]
    fn a_day_of_vitals_is_under_its_day_and_side() {
        let day = json!({
            "day": "2026-10-08", "calls": 3, "failedCalls": 0, "inputTokens": 10,
            "busiest": [], "kept": {}, "unreadable": 0, "things": 1, "ownMinutes": 12.5,
            "lazedMinutes": 0.0, "landed": {}, "replies": 0, "replyP50": null, "replyP90": null,
            "notesLeanOn": [], "repliesLeanOn": [], "alerts": [],
        });
        assert!(
            canonicalize(entity(
                Kind::VitalsDay,
                "2026-10-08@site",
                State::Live,
                day.clone()
            ))
            .is_ok()
        );
        assert!(
            canonicalize(entity(
                Kind::VitalsDay,
                "2026-10-09@site",
                State::Live,
                day.clone()
            ))
            .is_err()
        );
        assert!(canonicalize(entity(Kind::VitalsDay, "2026-10-08", State::Live, day)).is_err());
    }

    #[test]
    fn a_day_crosses_with_each_groups_counts_and_not_which_group() {
        let mut day = json!({
            "day": "2026-10-08", "calls": 0, "failedCalls": 0, "inputTokens": 0,
            "busiest": [], "kept": {}, "unreadable": 0, "things": 0, "ownMinutes": 0.0,
            "lazedMinutes": 0.0, "landed": {}, "replies": 0, "replyP50": null, "replyP90": null,
            "notesLeanOn": [], "repliesLeanOn": [], "alerts": [],
        });
        day["groups"] = json!([
            {"venue": "telegram:-100123", "lines": 4, "hers": 1, "others": 2},
            {"venue": "qq:998877", "lines": 30, "hers": 6, "others": 5},
        ]);
        let crossed =
            canonicalize(entity(Kind::VitalsDay, "2026-10-08@site", State::Live, day)).unwrap();
        assert_eq!(
            crossed.body["groups"],
            json!([
                {"lines": 30, "hers": 6, "others": 5},
                {"lines": 4, "hers": 1, "others": 2},
            ])
        );
        let text = String::from_utf8(crossed.canonical_bytes()).unwrap();
        assert!(
            !text.contains("venue") && !text.contains("998877"),
            "{text}"
        );
        // Crossing again changes nothing.
        assert_eq!(canonicalize(crossed.clone()).unwrap(), crossed);
    }

    #[test]
    fn a_picture_is_an_image_or_marked_unreadable() {
        let sticker = |image: Value| {
            json!({
                "picture": "waving", "meaning": "hi", "identity": "abc", "createdAt": 1,
                "image": image,
            })
        };
        let gone = canonicalize(entity(
            Kind::Sticker,
            "s",
            State::Live,
            sticker(json!({"unreadable": true})),
        ))
        .unwrap();
        assert_eq!(gone.body["image"], json!({"unreadable": true}));
        for bad in [
            json!({"unreadable": false}),
            json!(null),
            json!({"unreadable": true, "id": "ab"}),
            json!({"id": "ab".repeat(32), "type": "rig", "bytes": 1, "mediaType": "x"}),
        ] {
            assert!(
                canonicalize(entity(
                    Kind::Sticker,
                    "s",
                    State::Live,
                    sticker(bad.clone())
                ))
                .is_err(),
                "{bad}"
            );
        }
        let outfit = json!({
            "clothingStyle": "everyday", "outfit": {}, "portrait": {"unreadable": true},
        });
        let outfit = canonicalize(entity(Kind::Outfit, "coat", State::Live, outfit)).unwrap();
        let body: OutfitBody = outfit.body_as().unwrap();
        assert!(body.portrait.unwrap().is_unreadable());
        let persona = json!({"fields": {"stickerAvatar": {
            "value": {"unreadable": true}, "rev": "001760000000123-000000-site", "origin": "site",
        }}});
        assert!(canonicalize(entity(Kind::Persona, "her", State::Live, persona)).is_ok());
    }

    /// What crosses only when she moves keeps its own rules: a line is the
    /// owner's or hers and has its own id, a field's past value is under
    /// its field and revision, an end is named as one, lazing is by day.
    #[test]
    fn the_kinds_a_move_carries_check_their_bodies() {
        let fixture = |kind: Kind| -> EntityVersion {
            let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join(format!("fixtures/entities/{kind}.json"));
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
        };
        let fresh = |kind: Kind, edit: &dyn Fn(&mut Value)| {
            let mut entity = fixture(kind);
            entity.digest.clear();
            edit(&mut entity.body);
            canonicalize(entity)
        };
        for kind in Kind::ALL.into_iter().filter(|kind| !kind.is_compared()) {
            assert!(fresh(kind, &|_| {}).is_ok(), "{kind}");
        }
        assert!(
            fresh(Kind::Conversation, &|body| body["lines"][0]["role"] =
                json!("system"))
            .is_err()
        );
        assert!(
            fresh(Kind::Conversation, &|body| body["lines"][1]["id"] =
                json!("msg_41"))
            .is_err()
        );
        // Lines come back oldest first whatever order they were listed in.
        let reversed = fresh(Kind::Conversation, &|body| {
            body["lines"].as_array_mut().unwrap().reverse()
        })
        .unwrap();
        assert_eq!(reversed.body["lines"][0]["id"], "msg_41");
        assert!(fresh(Kind::FieldHistory, &|body| body["field"] = json!("zone")).is_err());
        assert!(fresh(Kind::Wearing, &|body| body["ends"]["phone"] = json!({})).is_err());
        assert!(fresh(Kind::Pace, &|body| body["lazed"]["yesterday"] = json!(3.0)).is_err());
        assert!(fresh(Kind::ProactiveLine, &|body| body["role"] = json!("tool")).is_err());
        assert!(fresh(Kind::SpeechSaid, &|body| body["extent"] = json!(" ")).is_err());
        assert!(fresh(Kind::SpeechSaid, &|body| body["venue"] = json!("group:1")).is_err());
        assert!(fresh(Kind::Intention, &|body| body["proposal"] = json!("x")).is_err());
        let mut elsewhere = fixture(Kind::Pace);
        elsewhere.id = "pace2".into();
        assert!(canonicalize(elsewhere).is_err());
    }

    #[test]
    fn asset_ids_are_hex_and_lowercased() {
        let sticker = |id: &str| {
            json!({
                "picture": "waving", "meaning": "hi", "identity": "abc", "createdAt": 1,
                "image": {"id": id, "type": "image", "bytes": 10, "mediaType": "image/png"},
            })
        };
        let upper = canonicalize(entity(
            Kind::Sticker,
            "s",
            State::Live,
            sticker(&"AB".repeat(32)),
        ))
        .unwrap();
        assert_eq!(upper.body["image"]["id"], "ab".repeat(32));
        assert!(canonicalize(entity(Kind::Sticker, "s", State::Live, sticker("abc"))).is_err());
    }
}
