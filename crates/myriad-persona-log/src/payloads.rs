//! What the payload of a row says, for the kinds every host core writes of
//! her talk, her memories and her mood: one shape, so a row one side wrote
//! reads the same on every other.
//!
//! A row never holds content ([`crate::Row`]); its payload is kept beside
//! it, sealed, and read back by its reference. These are the payloads'
//! shapes, as canonical JSON. A side that writes one of these kinds writes
//! this shape; a side that reads one takes fields it does not know and
//! ignores them, so a newer side may add a field without breaking an older
//! one. Times are milliseconds since the Unix epoch.
//!
//! The node kinds (`node.*`) are not here: they come with the nodes' own
//! rules.
//!
//! | kind | object | payload |
//! |---|---|---|
//! | `segment.open` | `segment:<id>` | [`SegmentOpen`] |
//! | `segment.line` | `segment:<id>` | [`SegmentLine`] |
//! | `segment.close` | `segment:<id>` | [`SegmentClose`] |
//! | `card.version` | `card:<id>` | [`CardVersion`] |
//! | `card.answered` | `card:<id>` | [`CardAnswered`] |
//! | `memory.write` | `memory:<id>` | [`MemoryWrite`] |
//! | `memory.retire` | `memory:<id>` | [`MemoryRetire`] |
//! | `memory.restore` | `memory:<id>` | [`MemoryRestore`] |
//! | `affect.change` | `affect:<subject>` | [`AffectChange`] |
//! | `speech.said` | `speech:<id>` | [`SpeechSaid`] |
//! | `persona.field` | `persona:<field>` | [`PersonaField`] |
//! | `state.write` | `state:<entity kind>:<id>` | [`StateWrite`] |
//! | `case.*` | `case:<id>` | [`CaseDisagreed`] and the others below |
//!
//! Who said a line, or wrote a memory, is the row's `author` (the owner or
//! her); who a memory or a mood is about is its `subject`, and who she said
//! a `speech.said` line to is its `audience` and `subject`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::LogError;

/// A stretch of talk begins: where it happens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SegmentOpen {
    pub at: i64,
    /// Where the talk is: `web` (the site's page), `app` (one of the
    /// owner's devices), `group` (a group chat), or another surface a side
    /// names.
    pub place: String,
}

/// One line said in a segment, by the row's author.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SegmentLine {
    pub at: i64,
    #[serde(default)]
    pub text: String,
    /// The writing side's own id for the line (a message id), when it has
    /// one: the same line is not shown twice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
    /// The line it answers, by that `line`, when it answers one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<String>,
    /// How many pictures came with it. The pictures themselves stay on the
    /// side that took them; another shows that there were some. A line of
    /// pictures only has no `text`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pictures: Option<u32>,
    /// The card that comes with it (`card.version`, by its id): her line and
    /// the card are one message. A line of a card only has no `text`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<String>,
    /// Where in `text` stand words someone else wrote, that the one who
    /// said the line passed on (a message they forwarded): byte offsets of
    /// `text`, in order, none over another. Those words are not the
    /// author's: a side reads them as passed on, never as what the author
    /// said of themselves. A file that came with the line is named in
    /// `text`, never held in it. A core below ABI 7 takes no such field (it
    /// would withhold the line's body), so the line goes with it only to a
    /// side of 7 (`myriad_nodes::wire`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub passed: Vec<PassedOn>,
}

/// Words in a line that its author passed on ([`SegmentLine::passed`]):
/// `text[start..end]`, and whom they came from as the place it was said
/// named them (empty when it named no one).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PassedOn {
    pub start: usize,
    pub end: usize,
    #[serde(default)]
    pub from: String,
}

/// Whether each of `passed` stands in `text`: not empty, within it, on its
/// characters, each after the one before.
fn passed_stand(text: &str, passed: &[PassedOn]) -> bool {
    let mut at = 0;
    passed.iter().all(|one| {
        let stands = one.start >= at
            && one.start < one.end
            && one.end <= text.len()
            && text.is_char_boundary(one.start)
            && text.is_char_boundary(one.end);
        at = one.end;
        stands
    })
}

/// One card as it stands now (`card.version`): a thing put before the
/// owner in her talk with them, as facts the program can check, her view of
/// it, and what they may answer. An open shape: a side that knows no
/// `kind` shows its `title`, `facts` and `actions` all the same
/// (`myriad_nodes::cards` holds the rules: words, bounds, ids). Unlike the
/// other shapes here, no part of a card takes a field it does not name:
/// every string in it is one the wire checks by name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CardVersion {
    pub at: i64,
    pub id: String,
    pub kind: String,
    pub scene: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub facts: Vec<CardFact>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<CardView>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<CardAction>,
    /// What happens when nobody answers, as she sees it: only on a card
    /// that asks something (ABI 6).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle: Option<String>,
}

/// At most this many bytes of a card's word (`kind`, `scene`, an action's
/// id).
pub const CARD_WORD_BYTES: usize = 32;

/// A word of a card: 1 to [`CARD_WORD_BYTES`] bytes of `a`–`z`, `0`–`9`,
/// `_`.
pub fn card_word(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= CARD_WORD_BYTES
        && text
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

/// One fact on a card, and what it is about when that is a node or a
/// session (`ref`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CardFact {
    pub text: String,
    #[serde(default, rename = "ref", skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
}

/// Her view on a card, on the facts it rests on (`because`, numbered from
/// 1), and the action she leans to (`leans`, one of the card's actions'
/// ids other than `open`), when she leans to one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CardView {
    pub text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub because: Vec<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leans: Option<String>,
}

/// One thing the owner may answer a card with. Beyond its id and label,
/// what she says comes of it, when she says (ABI 6): its gains and costs
/// (`effects`), whether it can be taken back once done (`undo`: `false`
/// when it cannot; none when she did not say), and a word for its picture
/// (`icon`). A side that draws none of them draws the label.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CardAction {
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<CardEffect>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undo: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
}

impl CardAction {
    /// An action that says only its id and label.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            ..Self::default()
        }
    }
}

/// One thing that comes of an answer: a gain (`good`) or a cost, the fact
/// of the card it rests on (`because`, numbered from 1), and how many
/// times out of how many it went so (`count`), when that was counted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CardEffect {
    pub text: String,
    pub good: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub because: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<CardCount>,
}

/// `hits` times out of `of`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CardCount {
    pub hits: u32,
    pub of: u32,
}

/// The owner's answer to a card (`card.answered`): which action, on which
/// version of it (that version's row id).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CardAnswered {
    pub at: i64,
    pub action: String,
    pub version: String,
}

/// A stretch of talk is over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SegmentClose {
    pub at: i64,
}

/// A memory written: what it says and what kind of thing it is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryWrite {
    pub at: i64,
    pub text: String,
    /// `fact`, `preference`, `lesson`, `pattern`, `narrative`,
    /// `knowledge`, `done`, or another a side names.
    pub kind: String,
    /// The memories (`memory:<id>`) this one takes the place of; each also
    /// gets its own `memory.retire`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub replaces: Vec<String>,
    /// The words it is found by, as the writing side made them when it was
    /// written: another side does not make them again (they come from a
    /// model, and would come out otherwise).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cues: Vec<String>,
    /// Who it came from: she said it or came to it herself (`her`), or the
    /// partner told her (`partner`). What a memory is worth as a fact
    /// about the partner turns on it, so every side keeps it as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker: Option<MemorySpeaker>,
    /// Where the writing side learned it, in that side's own word for it
    /// (a site's `chat` or `bit`, a Mac's own…): no list of them here, so
    /// no side has to speak another's. A side that knows the word keeps
    /// it; one that does not keeps the memory as one another side wrote.
    /// Lowercase letters, digits and `_`, at most [`MAX_MEMORY_SOURCE`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// When it would come to mind: a few moments it was kept for (what
    /// someone might say or ask that it answers), as the writing side's
    /// extraction gave them (`chat_remember`'s `whenFor`). Another side
    /// keeps them and does not ask a model again; a memory without them
    /// comes to mind by its words alone. At most [`MAX_MEMORY_WHEN`], each
    /// at most [`MEMORY_WHEN_CHARS`] chars.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub when: Vec<String>,
    /// Why it is kept, as the writing side kept it: a quote, or a small
    /// record of what it was (a view's JSON says what the view is about,
    /// `myriad_merope::views::view_of`). Not blank, at most
    /// [`MAX_EVIDENCE_CHARS`] chars (ABI 8).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    /// The originals it rests on: `<type>:<id>` of the writing side's own
    /// (`message:<id>`…), never a `memory:`; sorted, each once, at most
    /// [`MAX_MEMORY_REFS`] (ABI 8).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refs: Vec<String>,
    /// When what it tells of happened, not when it was said: as a snapshot's
    /// memory and a node's entry say it (ABI 8).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub happened: Option<Happened>,
    /// When its words (`text` and `kind`) last changed, in milliseconds: not
    /// when this row was written, which may be only to say more of the same
    /// words. Whose words stand goes by it (`myriad_memory::ends`). A row
    /// without it is taken as of its own clock (ABI 8).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub words_at: Option<i64>,
}

/// Who a memory came from ([`MemoryWrite::speaker`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemorySpeaker {
    Her,
    Partner,
}

/// The longest word a side names where it learned a memory with.
pub const MAX_MEMORY_SOURCE: usize = 32;
/// How many moments a memory is kept for, and how long each is: the same
/// bounds as the extraction that writes them (`chat_remember`'s `whenFor`),
/// and as a snapshot's memory (`myriad_persona_sync::memory`).
pub use myriad_persona_sync::memory::{
    Happened, MAX_EVIDENCE_CHARS, MAX_REFS as MAX_MEMORY_REFS, MAX_WHEN as MAX_MEMORY_WHEN,
    WHEN_CHARS as MEMORY_WHEN_CHARS,
};

/// A memory retired: why, and the one that holds it now when another does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryRetire {
    pub at: i64,
    /// `superseded`, `deleted` (the owner took it back), `faded`, or
    /// another a side names.
    pub why: String,
    /// The memory (`memory:<id>`) that holds what it held.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

/// A retired memory back in use.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryRestore {
    pub at: i64,
}

/// Her mood toward the row's subject changed: where it is now, and why.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AffectChange {
    pub at: i64,
    /// How she feels, 0 to 100.
    pub valence: f64,
    /// How stirred she is, 0 to 100.
    pub arousal: f64,
    /// The band `valence` falls in, by the mood rules.
    pub band: String,
    /// What moved it: a category, never what was said.
    pub cause: String,
}

/// One line she said, wherever and however it came to be said, and how far
/// it got: a row of the ledger of what she said (`myriad_merope::speech`).
/// Who it was said to is the row's audience (and subject, in private).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeechSaid {
    pub at: i64,
    /// Her words as they went out.
    pub text: String,
    /// Where it was said, as `segment.open` names it: `web`, `app`, `group`
    /// or another surface.
    pub place: String,
    /// Why she said it: one of [`SPEECH_SOURCES`], the names
    /// `myriad_merope::speech::Source` goes by.
    pub source: String,
    /// Whether she was called on (a reply, an @, a touch, her turn in a
    /// game), rather than speaking unasked.
    pub called: bool,
    /// The thing it was about, by its key: the same key is the same thing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thing: Option<String>,
    /// The way out it took on the side that said it: `face`, `voice`,
    /// `notice`, `im`, ... a side names its own.
    pub exit: String,
    /// How much of it went out: `full`, `gist`, `marker` (only her mark
    /// lit), `notice` (only a notification), or `none` (not sent).
    pub extent: String,
    /// How many of its characters were heard, when a voice said it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heard: Option<u32>,
    /// Whether it was cut off partway.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub interrupted: bool,
    /// The writing side's own id for the line (a message id), when it has
    /// one, as in `segment.line`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
    /// The group's name as it was when she said it there: what she is told
    /// of it when the same thing comes up elsewhere. Only on a group's row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_name: Option<String>,
}

/// How much of a said line went out, the words [`SpeechSaid::extent`] takes.
pub const SPEECH_EXTENTS: [&str; 5] = ["full", "gist", "marker", "notice", "none"];

/// Why she said a line, the words [`SpeechSaid::source`] takes: the names
/// of `myriad_merope::speech::Source`, sorted (`myriad-core-ffi`'s tests
/// hold the two to each other). A row is append-only, so a word not here
/// is refused when written, not found out when read.
pub const SPEECH_SOURCES: [&str; 18] = [
    "event",
    "first_line",
    "game_remark",
    "game_turn",
    "greeting",
    "group_at",
    "group_first",
    "group_interject",
    "group_share",
    "live_lull",
    "other_ai",
    "reach",
    "reply",
    "screen",
    "share",
    "touch",
    "wander",
    "work_done",
];

/// One field of her persona, as it is now (`persona:<field>`, the field
/// named here too): `value` is the field's value as `myriad-persona-sync`
/// writes it, `null` when it was cleared. The earlier rows are its history.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonaField {
    pub at: i64,
    pub field: String,
    pub value: Value,
}

/// One of her records as it is now, as `myriad-persona-sync` writes the
/// entity (`kind`, `id`, `state`, `body`; its revision and origin are the
/// row's own clock and side): her outfits, diary, what she proposed, her
/// pace, what she is doing, her vitals, her serials, the game of soup, her
/// stickers, her state toward the owner, the mood it settles from and each
/// change of that mood (whole, to replay from: `affect.change` says where it
/// went, to read). The earlier rows are its history. A record that went is
/// written `deleted` (body `null`, only the kinds that can go) and is live
/// again under its id when it comes back: never a `forget`, which takes every
/// row of its object, those after it too. Only the kinds of [`STATE_KINDS`]:
/// the others have rows of their own (memories, what she said, talk), are the
/// row's history already (a field's past values) or stay on each side (which
/// set it wears).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StateWrite {
    pub at: i64,
    /// The entity format the body is written in
    /// ([`myriad_persona_sync::FORMAT_VERSION`] where it was written).
    pub format: u32,
    pub kind: String,
    pub id: String,
    #[serde(default)]
    pub state: myriad_persona_sync::State,
    /// In its one form ([`myriad_persona_sync::entity::check_body`]).
    pub body: Value,
}

/// The entity kinds a `state.write` row carries, sorted.
pub const STATE_KINDS: [&str; 18] = [
    "affect_anchor",
    "affect_event",
    "diary",
    "intention",
    "on_mind",
    "outfit",
    "owner_state",
    "pace",
    "present",
    "proactive_line",
    "serial_following",
    "serial_past",
    "serial_shelf",
    "serial_work",
    "soup_game",
    "sticker",
    "undertone",
    "vitals_day",
];

/// Whom a `state.write` row of an entity kind is for: fixed by the kind,
/// never by the side that writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateAudience {
    /// Her own (`own`): what she is, wears, does and keeps for herself.
    Own,
    /// Between her and the partner alone (`personal:<partner>`, one member).
    Partner,
    /// Either: a diary of her own day, or of a conversation with them.
    Either,
}

/// Each kind of [`STATE_KINDS`] and whom its rows are for.
pub const STATE_AUDIENCES: [(&str, StateAudience); 18] = [
    ("affect_anchor", StateAudience::Partner),
    // A change of her mood toward the owner (the only one that crosses,
    // `AffectEventBody.subject`), as `affect.change` toward them is.
    ("affect_event", StateAudience::Partner),
    ("diary", StateAudience::Either),
    ("intention", StateAudience::Partner),
    // Her own (id `own`), or between her and the owner when it is about
    // them (id `owner`): by its id ([`state_fits`]). One about anyone else
    // never crosses.
    ("on_mind", StateAudience::Either),
    ("outfit", StateAudience::Own),
    ("owner_state", StateAudience::Partner),
    ("pace", StateAudience::Own),
    ("present", StateAudience::Own),
    ("proactive_line", StateAudience::Partner),
    ("serial_following", StateAudience::Own),
    ("serial_past", StateAudience::Own),
    ("serial_shelf", StateAudience::Own),
    ("serial_work", StateAudience::Own),
    ("soup_game", StateAudience::Partner),
    ("sticker", StateAudience::Own),
    // Made of her own days only (`myriad_merope::undertone`).
    ("undertone", StateAudience::Own),
    ("vitals_day", StateAudience::Own),
];

/// Whom a `state.write` row of entity `kind` is for; none for a kind it
/// does not carry.
pub fn state_audience(kind: &str) -> Option<StateAudience> {
    STATE_AUDIENCES
        .iter()
        .find(|(named, _)| *named == kind)
        .map(|(_, audience)| *audience)
}

/// Whether a `state.write` payload fits the audience of its row, past what
/// its kind allows ([`state_audience`]): what is on her mind about the owner
/// (id `owner`) is between her and the owner alone, and her own (id `own`)
/// is hers, gone or not: each id lives in one audience. Every other kind
/// fits by its kind.
pub fn state_fits(audience: &str, payload: &Value) -> bool {
    if payload["kind"] != "on_mind" {
        return true;
    }
    let audience = crate::row::Audience::parse(audience);
    if payload["id"] == myriad_persona_sync::entity::ON_MIND_OWNER_ID {
        matches!(
            audience,
            Ok(crate::row::Audience::Personal(members)) if !members.contains(',')
        )
    } else {
        matches!(audience, Ok(crate::row::Audience::Own))
    }
}

/// The object a `state.write` row of entity `kind` and `id` is about.
pub fn state_object(kind: &str, id: &str) -> String {
    format!("state:{kind}:{id}")
}

/// She told the owner she disagrees with what they want to do or decided
/// (a judged case begins, `case:<id>`). Ids are the writing side's own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaseDisagreed {
    pub at: i64,
    /// What they want, and what she thinks, in her words.
    pub about: String,
    pub view: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation: Option<String>,
    /// Her reply that said it, and their message it answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theirs: Option<String>,
    /// The node the talk was tagged with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
    /// Opened before work they asked her to do: the kind of asking, her
    /// words then, and the act and its doer when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub act: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doer: Option<String>,
}

/// A case line with only its time (`case.insisted`: they had her go
/// ahead anyway).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaseAt {
    pub at: i64,
}

/// A case line that names one message (`case.persuaded`: a reason changed
/// her mind; `case.owned`: she told them herself she was wrong).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaseMessage {
    pub at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// A separate check of their pushback, without what she remembers of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaseReconsidered {
    pub at: i64,
    pub new_reason: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Their words that carry the reason, a short quote.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quote: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// The work under way when she said it: the files, paths only. A path
/// never leaves the side it is on, so these rows travel without a body.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaseWork {
    pub at: i64,
    pub files: Vec<String>,
}

/// A test run over that work: `passed` or `failed`, and where it came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaseTested {
    pub at: i64,
    pub result: String,
    pub source: String,
}

/// How it turned out: `worked` or `failed`, on what basis (`rollback`,
/// `tests`, `they_said`), and where it came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaseOutcome {
    pub at: i64,
    pub result: String,
    pub basis: String,
    pub source: String,
}

/// What the outcome says of her view: right or not, on the outcome's basis.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaseVerdict {
    pub at: i64,
    pub right: bool,
    pub basis: String,
}

/// The bases a case's outcome and verdict take.
pub const CASE_BASES: [&str; 3] = ["rollback", "tests", "they_said"];

fn read<T: for<'de> Deserialize<'de>>(kind: &str, value: &Value) -> Result<T, LogError> {
    serde_json::from_value(value.clone())
        .map_err(|_| LogError::new(format!("a {kind} payload is not of its shape")))
}

fn check_text(kind: &str, text: &str) -> Result<(), LogError> {
    if text.trim().is_empty() {
        return Err(LogError::new(format!("a {kind} payload has no text")));
    }
    Ok(())
}

fn check_memory(kind: &str, object: &str) -> Result<(), LogError> {
    if crate::row::object_type(object) != Some("memory") {
        return Err(LogError::new(format!(
            "a {kind} payload names something that is not a memory"
        )));
    }
    Ok(())
}

fn check_scale(value: f64) -> Result<(), LogError> {
    if !(0.0..=100.0).contains(&value) {
        return Err(LogError::new("an affect.change payload is off its scale"));
    }
    Ok(())
}

/// Whether `payload` is of the shape rows of `kind` carry. `Ok(false)` for
/// a kind whose payload is not one of these (`node.*`, ...).
pub fn check(kind: &str, payload: &Value) -> Result<bool, LogError> {
    match kind {
        "segment.open" => {
            let open: SegmentOpen = read(kind, payload)?;
            if open.place.is_empty() {
                return Err(LogError::new("a segment.open payload has no place"));
            }
        }
        "segment.line" => {
            let line: SegmentLine = read(kind, payload)?;
            if line.pictures == Some(0) {
                return Err(LogError::new("a segment.line payload counts no pictures"));
            }
            if let Some(card) = &line.card
                && !crate::row::is_token(card)
            {
                return Err(LogError::new("a segment.line payload names no card"));
            }
            if line.pictures.is_none() && line.card.is_none() {
                check_text(kind, &line.text)?;
            }
            if !passed_stand(&line.text, &line.passed) {
                return Err(LogError::new(
                    "a segment.line payload passes on words that do not stand in its text",
                ));
            }
        }
        "segment.close" => {
            read::<SegmentClose>(kind, payload)?;
        }
        "card.version" => {
            read::<CardVersion>(kind, payload)?;
        }
        "card.answered" => {
            let answered: CardAnswered = read(kind, payload)?;
            if !card_word(&answered.action) || !crate::row::is_token(&answered.version) {
                return Err(LogError::new(
                    "a card.answered payload names no action or version",
                ));
            }
        }
        "memory.write" => {
            let memory: MemoryWrite = read(kind, payload)?;
            check_text(kind, &memory.text)?;
            for replaced in &memory.replaces {
                check_memory(kind, replaced)?;
            }
            if memory.cues.iter().any(|cue| cue.trim().is_empty()) {
                return Err(LogError::new("a memory.write payload has an empty cue"));
            }
            if let Some(source) = &memory.source
                && (source.is_empty()
                    || source.len() > MAX_MEMORY_SOURCE
                    || !source.bytes().all(|byte| {
                        byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_'
                    }))
            {
                return Err(LogError::new(
                    "a memory.write payload names where it was learned with another kind of word",
                ));
            }
            if !myriad_persona_sync::memory::when_holds(&memory.when) {
                return Err(LogError::new(
                    "a memory.write payload says when it would come to mind out of its bounds",
                ));
            }
            if memory
                .evidence
                .as_deref()
                .is_some_and(|evidence| !myriad_persona_sync::memory::evidence_holds(evidence))
            {
                return Err(LogError::new(
                    "a memory.write payload's evidence is blank or too long",
                ));
            }
            if !myriad_persona_sync::memory::refs_hold(&memory.refs) {
                return Err(LogError::new(
                    "a memory.write payload's refs are not originals, sorted, each once",
                ));
            }
            if memory
                .happened
                .as_ref()
                .is_some_and(|happened| happened.check().is_err())
            {
                return Err(LogError::new(
                    "a memory.write payload says when it happened in no form it takes",
                ));
            }
            if memory.words_at.is_some_and(|at| at < 0) {
                return Err(LogError::new(
                    "a memory.write payload says its words changed before 1970",
                ));
            }
        }
        "memory.retire" => {
            let retire: MemoryRetire = read(kind, payload)?;
            if retire.why.is_empty() {
                return Err(LogError::new("a memory.retire payload has no why"));
            }
            if let Some(by) = &retire.by {
                check_memory(kind, by)?;
            }
        }
        "memory.restore" => {
            read::<MemoryRestore>(kind, payload)?;
        }
        "affect.change" => {
            let change: AffectChange = read(kind, payload)?;
            check_scale(change.valence)?;
            check_scale(change.arousal)?;
        }
        "speech.said" => {
            let said: SpeechSaid = read(kind, payload)?;
            check_text(kind, &said.text)?;
            if said.place.is_empty() || said.exit.is_empty() {
                return Err(LogError::new("a speech.said payload has no place or exit"));
            }
            if !SPEECH_SOURCES.contains(&said.source.as_str()) {
                return Err(LogError::new("a speech.said payload has no known source"));
            }
            if !SPEECH_EXTENTS.contains(&said.extent.as_str()) {
                return Err(LogError::new("a speech.said payload has no known extent"));
            }
        }
        "persona.field" => {
            let field: PersonaField = read(kind, payload)?;
            if field.field.is_empty()
                || field.field.chars().count() > myriad_persona_sync::persona::MAX_FIELD_CHARS
            {
                return Err(LogError::new("a persona.field payload names no field"));
            }
        }
        "state.write" => {
            let state: StateWrite = read(kind, payload)?;
            if !STATE_KINDS.contains(&state.kind.as_str()) {
                return Err(LogError::new(
                    "a state.write payload is of no kind it carries",
                ));
            }
            let entity = myriad_persona_sync::Kind::parse(&state.kind)
                .ok_or_else(|| LogError::new("a state.write payload is of no kind it carries"))?;
            // A body in a later format than this core's is one it cannot
            // check: not taken until this side reads that format. One in an
            // earlier format it still reads is read as it was written.
            if state.format > myriad_persona_sync::FORMAT_VERSION {
                return Ok(false);
            }
            if !myriad_persona_sync::READ_FORMAT_VERSIONS.contains(&state.format) {
                return Err(LogError::new(
                    "a state.write payload is in no format this core reads",
                ));
            }
            if entity.since() > state.format {
                return Err(LogError::new(
                    "a state.write payload is of a kind its format does not hold",
                ));
            }
            let body = myriad_persona_sync::entity::check_body(
                entity,
                state.state,
                &state.id,
                state.body.clone(),
            )
            .map_err(|_| LogError::new("a state.write payload's body is not of its kind"))?;
            // One in this side's format is in its one form; one in an
            // earlier format is read as that format's shape.
            if state.format == myriad_persona_sync::FORMAT_VERSION && body != state.body {
                return Err(LogError::new(
                    "a state.write payload's body is not in its one form",
                ));
            }
        }
        "case.disagreed" => {
            let case: CaseDisagreed = read(kind, payload)?;
            check_text(kind, &case.about)?;
            check_text(kind, &case.view)?;
        }
        "case.insisted" => {
            read::<CaseAt>(kind, payload)?;
        }
        "case.persuaded" | "case.owned" => {
            read::<CaseMessage>(kind, payload)?;
        }
        "case.reconsidered" => {
            read::<CaseReconsidered>(kind, payload)?;
        }
        "case.work" => {
            read::<CaseWork>(kind, payload)?;
        }
        "case.tested" => {
            let tested: CaseTested = read(kind, payload)?;
            if !["passed", "failed"].contains(&tested.result.as_str()) {
                return Err(LogError::new("a case.tested payload has no known result"));
            }
        }
        "case.outcome" => {
            let outcome: CaseOutcome = read(kind, payload)?;
            if !["worked", "failed"].contains(&outcome.result.as_str())
                || !CASE_BASES.contains(&outcome.basis.as_str())
            {
                return Err(LogError::new("a case.outcome payload has no known result"));
            }
        }
        "case.verdict" => {
            let verdict: CaseVerdict = read(kind, payload)?;
            if !CASE_BASES.contains(&verdict.basis.as_str()) {
                return Err(LogError::new("a case.verdict payload has no known basis"));
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn each_kind_reads_its_shape_and_ignores_fields_it_does_not_know() {
        let cases = [
            ("segment.open", json!({"at": 1, "place": "web"})),
            (
                "segment.line",
                json!({"at": 2, "text": "早", "line": "m_1", "later": true}),
            ),
            (
                "segment.line",
                json!({"at": 2, "text": "看这个：明天见。好", "line": "m_2",
                    "passed": [{"start": 12, "end": 24, "from": "妈妈"}, {"start": 24, "end": 27}]}),
            ),
            ("segment.close", json!({"at": 3})),
            (
                "memory.write",
                json!({"at": 4, "text": "喜欢热可可", "kind": "preference", "replaces": ["memory:m-1"]}),
            ),
            (
                "memory.write",
                json!({"at": 4, "text": "第一次一起看雨", "kind": "narrative",
                    "speaker": "her", "source": "spoke_up", "when": ["有人说起下雨天时"]}),
            ),
            (
                "memory.retire",
                json!({"at": 5, "why": "superseded", "by": "memory:m-2"}),
            ),
            ("memory.restore", json!({"at": 6})),
            (
                "affect.change",
                json!({"at": 7, "valence": 62.5, "arousal": 40.0, "band": "warm", "cause": "chat"}),
            ),
            (
                "speech.said",
                json!({"at": 8, "text": "早", "place": "app", "source": "event", "called": false,
                    "thing": "event:e-1", "exit": "voice", "extent": "full", "heard": 1, "later": 1}),
            ),
            (
                "speech.said",
                json!({"at": 9, "text": "群里说一声", "place": "group", "source": "group_share",
                    "called": false, "exit": "im", "extent": "full", "groupName": "猫猫群"}),
            ),
        ];
        for (kind, payload) in cases {
            assert_eq!(check(kind, &payload), Ok(true), "{kind}");
        }
        assert_eq!(check("node.noted", &json!({"anything": 1})), Ok(false));
    }

    /// A line keeps where in it words passed on stand, by that name and
    /// shape; a line with none is written as before, byte for byte.
    #[test]
    fn a_line_says_what_in_it_was_passed_on_and_one_without_is_as_before() {
        let line = SegmentLine {
            at: 1,
            text: "看这个：明天见。".into(),
            line: Some("m_1".into()),
            reply_to: None,
            pictures: None,
            card: None,
            passed: vec![PassedOn {
                start: 12,
                end: 24,
                from: "妈妈".into(),
            }],
        };
        let written = serde_json::to_value(&line).unwrap();
        assert_eq!(
            written["passed"],
            json!([{"start": 12, "end": 24, "from": "妈妈"}])
        );
        assert_eq!(serde_json::from_value::<SegmentLine>(written).unwrap(), line);
        let plain = SegmentLine {
            passed: Vec::new(),
            ..line
        };
        assert_eq!(
            serde_json::to_value(&plain).unwrap(),
            json!({"at": 1, "text": "看这个：明天见。", "line": "m_1"})
        );
        let unnamed: SegmentLine = serde_json::from_value(
            json!({"at": 1, "text": "明天见", "passed": [{"start": 0, "end": 9}]}),
        )
        .unwrap();
        assert_eq!(unnamed.passed[0].from, "");
    }

    /// A memory says why it is kept, what it rests on and when it happened
    /// (ABI 8), by those names and shapes; one without them is written as
    /// before, byte for byte.
    #[test]
    fn a_memory_says_its_evidence_refs_and_when_it_happened_and_one_without_is_as_before() {
        let plain = json!({"at": 4, "text": "第一次一起看雨", "kind": "narrative",
            "speaker": "her", "source": "spoke_up", "when": ["有人说起下雨天时"]});
        let read: MemoryWrite = serde_json::from_value(plain.clone()).unwrap();
        assert_eq!(serde_json::to_value(&read).unwrap(), plain);
        let mut more = plain.clone();
        more["evidence"] = json!("{\"about\":\"雨天\"}");
        more["refs"] = json!(["message:m_1", "message:m_2"]);
        more["happened"] = json!({"from": "2026-10-18"});
        more["wordsAt"] = json!(1_760_000_000_000_i64);
        assert_eq!(check("memory.write", &more), Ok(true));
        let read: MemoryWrite = serde_json::from_value(more.clone()).unwrap();
        assert_eq!(read.refs, ["message:m_1", "message:m_2"]);
        assert_eq!(read.happened.as_ref().unwrap().from, "2026-10-18");
        assert_eq!(serde_json::to_value(&read).unwrap(), more);
        for (field, bad) in [
            ("evidence", json!("  ")),
            ("evidence", json!("字".repeat(MAX_EVIDENCE_CHARS + 1))),
            ("refs", json!(["memory:m-1"])),
            ("refs", json!(["message:b", "message:a"])),
            ("refs", json!(["message:a", "message:a"])),
            ("refs", json!(["m_1"])),
            ("happened", json!({"from": "上个月"})),
            ("happened", json!({"from": "2026-10", "to": "2026-10"})),
            ("wordsAt", json!(-1)),
            ("wordsAt", json!("2026-10")),
        ] {
            let mut body = plain.clone();
            body[field] = bad.clone();
            assert!(check("memory.write", &body).is_err(), "{field} {bad}");
        }
    }

    /// What is on her mind is a record of format 4: refused in 3, read in 4,
    /// not taken in a format past this core's. Its id says its audience,
    /// gone or not, and who it is about.
    #[test]
    fn what_is_on_her_mind_is_a_record_of_format_4() {
        let mind = |format: u32| {
            json!({"at": 1, "format": format, "kind": "on_mind", "id": "own", "state": "live",
                "body": {"what": "那首歌最后一句", "from": "song:x", "since": 1, "thoughtAt": 1, "steps": 0}})
        };
        assert_eq!(check("state.write", &mind(4)), Ok(true));
        assert!(check("state.write", &mind(3)).is_err());
        assert_eq!(check("state.write", &mind(5)), Ok(false));
        let gone = |id: &str| {
            json!({"at": 1, "format": 4, "kind": "on_mind", "id": id, "state": "deleted",
                "body": null})
        };
        assert_eq!(check("state.write", &gone("own")), Ok(true));
        assert_eq!(check("state.write", &gone("owner")), Ok(true));
        assert!(check("state.write", &gone("mind")).is_err());
        let mut about = mind(4);
        about["body"]["about"] = json!("owner");
        // About the owner under her own id, or her own under the owner's.
        assert!(check("state.write", &about).is_err());
        about["id"] = json!("owner");
        assert_eq!(check("state.write", &about), Ok(true));
        let mut unsaid = about.clone();
        unsaid["body"]["about"] = Value::Null;
        assert!(check("state.write", &unsaid).is_err());
        assert!(state_fits("personal:partner_x", &about));
        assert!(!state_fits("personal:partner_x,partner_y", &about));
        assert!(!state_fits("own:", &about));
        assert!(state_fits("own:", &mind(4)));
        assert!(!state_fits("personal:partner_x", &mind(4)));
        assert!(
            state_fits("own:", &gone("own")) && !state_fits("personal:partner_x", &gone("own"))
        );
        assert!(
            state_fits("personal:partner_x", &gone("owner")) && !state_fits("own:", &gone("owner"))
        );
        // Every other kind fits by its kind alone.
        assert!(state_fits("own:", &json!({"kind": "pace", "body": {}})));
    }

    #[test]
    fn speech_sources_are_sorted_and_unique() {
        assert!(SPEECH_SOURCES.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn a_payload_off_its_shape_is_refused() {
        for (kind, payload) in [
            ("segment.open", json!({"at": 1, "place": ""})),
            ("segment.line", json!({"at": 2, "text": "  "})),
            ("segment.line", json!({"text": "no time"})),
            (
                "segment.line",
                json!({"at": 2, "text": "看", "passed": [{"start": 0, "end": 4}]}),
            ),
            (
                "segment.line",
                json!({"at": 2, "text": "看看", "passed": [{"start": 0, "end": 2}]}),
            ),
            (
                "segment.line",
                json!({"at": 2, "text": "看看", "passed": [{"start": 3, "end": 3}]}),
            ),
            (
                "segment.line",
                json!({"at": 2, "text": "ab cd", "passed": [{"start": 3, "end": 5}, {"start": 0, "end": 2}]}),
            ),
            (
                "segment.line",
                json!({"at": 2, "text": "ab cd", "passed": [{"start": 0, "end": 3}, {"start": 2, "end": 5}]}),
            ),
            (
                "segment.line",
                json!({"at": 2, "text": "ab", "passed": [{"end": 2}]}),
            ),
            (
                "memory.write",
                json!({"at": 4, "text": "x", "kind": "fact", "replaces": ["node:a"]}),
            ),
            (
                "memory.write",
                json!({"at": 4, "text": "x", "kind": "fact", "source": "Chat Room"}),
            ),
            (
                "memory.write",
                json!({"at": 4, "text": "x", "kind": "fact", "source": ""}),
            ),
            (
                "memory.write",
                json!({"at": 4, "text": "x", "kind": "fact", "speaker": "someone"}),
            ),
            (
                "memory.write",
                json!({"at": 4, "text": "x", "kind": "fact", "when": ["a", "b", "c", "d"]}),
            ),
            (
                "memory.write",
                json!({"at": 4, "text": "x", "kind": "fact", "when": [" "]}),
            ),
            ("memory.retire", json!({"at": 5, "why": ""})),
            (
                "affect.change",
                json!({"at": 7, "valence": 120.0, "arousal": 40.0, "band": "x", "cause": "y"}),
            ),
            (
                "speech.said",
                json!({"at": 8, "text": "早", "place": "app", "source": "event", "called": false,
                    "exit": "voice", "extent": "half"}),
            ),
            (
                "speech.said",
                json!({"at": 8, "text": "早", "place": "", "source": "event", "called": false,
                    "exit": "voice", "extent": "full"}),
            ),
            (
                "speech.said",
                json!({"at": 8, "text": "早", "place": "app", "source": "daydream", "called": false,
                    "exit": "voice", "extent": "full"}),
            ),
        ] {
            assert!(check(kind, &payload).is_err(), "{kind} {payload}");
        }
    }
}
