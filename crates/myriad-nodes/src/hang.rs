//! Where a memory row goes on her nodes, by its source: the same row on
//! the same node, as the same thing, on every host. One row, as the host
//! keeps it, and the row it took the place of in; a home out ([`home`]).
//!
//! | source | where | as |
//! | --- | --- | --- |
//! | `about_me` | 「她自己」 (`her`) of the audience it was said in | an entry: the person's words in a private talk, `other_person` in a group |
//! | `us` | 「关于你」 (`person:<id>`) in their private talk; nowhere in a group | her view `us` |
//! | `lands` | 「关于你」 in private; the group's own node in a group | her view `lands` |
//! | `sore` | the person's node where it happened (in a group, their node in the group's audience) | something not wrapped up; let go of, closed |
//! | `bit` | 「关于你」 in private; the group's own node in a group | an entry |
//! | `group_day` | the group's own node | a span, one day |
//! | `jargon` | the group's own node | an entry |
//! | `narrative` | 「她自己」 in her own audience | a span, one day |
//!
//! Every other source, and an audience a source is not in here, has no
//! home. Nothing is ever put in another audience than its own.
//!
//! A view changes only on evidence that counts ([`trust::view_may_change`]):
//! a row counts only as her own words in one person's private talk, or in
//! her own audience ([`counts`]). What does not count is an entry instead,
//! tagged who said it there ([`Hang::settled`]): so how she comes across in
//! a group, which rests on what people there said, is always an entry on
//! the group's node.
//!
//! A row that took the place of a sore spot is the same thing not wrapped
//! up yet (mended), or, when that one was retired as `forgiven`, the spot
//! let go of. Which item of the node that is, is [`sore_item`]; which
//! memories an item closed on the node lets go of, [`sore_closed`].
//!
//! A thread and a want go on her nodes as her intents: what a row says and
//! when it is due is [`row_intent`], how the intent ended when its row is
//! retired, [`row_intent_status`]. The gate is [`crate::intents::admit`].
//!
//! The host's: when a row is put there, which row came before it (a sore
//! spot first, else the latest changed, then by id), a new node's name, the
//! row ids and `base`, and what is written when a sore spot is let go of.
//! It gives the text whole here and gets it back whole: neither scanned
//! for secrets nor cut, but for an intent's, which is cut as every host's
//! intents are.

use std::collections::BTreeSet;

use chrono::{DateTime, NaiveDate, TimeZone};
use myriad_persona_log::row::Audience;
use myriad_persona_sync::memory::MEMORY_REF;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    NodeError,
    body::IntentStatus,
    check_token,
    intents::Zone,
    key::node_id,
    limits::TEXT_CHARS,
    tags::SaidBy,
    trust::{Known, view_may_change},
};

/// 「她自己」, as a host without a word of its own names her node.
pub const HER_NAME: &str = "她自己";
/// How the id of an item a sore spot is kept on begins.
pub const SORE_ITEM: &str = "sore-";

/// A memory row, as the host keeps it.
#[derive(Debug, Clone, Copy)]
pub struct Row<'a> {
    pub id: &'a str,
    pub source: &'a str,
    pub speaker: &'a str,
    pub content: &'a str,
    /// As it is kept: read when it is JSON, else as if there were none (a
    /// chat memory's is a quote).
    pub evidence: Option<&'a str>,
}

/// The row a new one took the place of, and why it was retired.
#[derive(Debug, Clone, Copy)]
pub struct Before<'a> {
    pub id: &'a str,
    pub source: &'a str,
    pub reason: Option<&'a str>,
}

/// Whom a node is, for its name when it is started.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Named {
    Person,
    Group,
    Her,
}

/// What a row is on its node. `said_by` is in order, without repeats.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hang {
    /// An entry, said by these.
    Entry { said_by: Vec<SaidBy> },
    /// A span of experience, said by these, over one day when it is one.
    Span {
        said_by: Vec<SaidBy>,
        day: Option<NaiveDate>,
    },
    /// Her view of this id; when the row is no evidence that counts, an
    /// entry said by `instead` ([`Hang::settled`]).
    View {
        view: &'static str,
        instead: Vec<SaidBy>,
    },
    /// Something not wrapped up: the same as the one kept on the row
    /// `follows` (a sore mended, or let go of when `closed`), or a new one.
    Open {
        follows: Option<String>,
        closed: bool,
    },
}

/// Where one row goes, in its own audience.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Home {
    /// The key of its node ([`crate::key`]). Not checked here: a group id
    /// no key can hold is the caller's to refuse, at [`node_id`].
    pub key: String,
    pub named: Named,
    pub hang: Hang,
    /// [`clean`], whole.
    pub text: String,
}

/// A row's text as a node keeps it: no space at the ends, and every control
/// character but a line break left out (not made a space, as
/// [`crate::place`] does).
pub fn clean(text: &str) -> String {
    text.chars()
        .filter(|ch| !ch.is_control() || *ch == '\n')
        .collect::<String>()
        .trim()
        .to_string()
}

fn evidence(raw: Option<&str>) -> Value {
    raw.and_then(|raw| serde_json::from_str(raw).ok())
        .unwrap_or(Value::Null)
}

/// A bit's text: its handle with how it goes, as she would say it again.
fn bit_text(row: &Row) -> String {
    let how = clean(row.content);
    match evidence(row.evidence)["handle"].as_str().map(clean) {
        Some(handle) if !handle.is_empty() && !how.contains(&handle) => {
            format!("{handle}：{how}")
        }
        _ => how,
    }
}

/// The day a day's row is of: its evidence's `day`, or its id (`day_…`)
/// when the evidence names none. One named that does not read is no day.
fn day_of(row: &Row) -> Option<NaiveDate> {
    evidence(row.evidence)["day"]
        .as_str()
        .or_else(|| row.id.strip_prefix("day_"))
        .and_then(|day| NaiveDate::parse_from_str(day, "%Y-%m-%d").ok())
}

/// Where an audience's rows were said.
enum Said<'a> {
    Private,
    Group(&'a str),
    Own,
}

/// Where `row`, kept in `audience` (`personal:…`, `group:<id>` or `own:`),
/// goes on her nodes, if anywhere. `person` is the id of the one it is
/// about as their node there is keyed (`person:<id>`), when there is one;
/// `before` the row it took the place of, if any.
pub fn home(
    row: &Row,
    audience: &str,
    person: Option<&str>,
    before: Option<&Before>,
) -> Option<Home> {
    let said = match audience.split_once(':')? {
        ("personal", _) => Said::Private,
        ("group", group) if !group.is_empty() => Said::Group(group),
        ("own", _) => Said::Own,
        _ => return None,
    };
    let them = || Some((format!("person:{}", person?), Named::Person));
    let the_group = |group: &str| (format!("group:{group}"), Named::Group);
    let herself = || ("her".to_string(), Named::Her);
    let entry = |said_by: &[SaidBy]| Hang::Entry {
        said_by: said_by.to_vec(),
    };
    const HER_IN_GROUP: &[SaidBy] = &[SaidBy::Her, SaidBy::OtherPerson];
    let ((key, named), hang) = match (row.source, said) {
        // What they told her about herself.
        ("about_me", Said::Private) => (herself(), entry(&[SaidBy::Partner])),
        ("about_me", Said::Group(_)) => (herself(), entry(&[SaidBy::OtherPerson])),
        ("us", Said::Private) => (
            them()?,
            Hang::View {
                view: "us",
                instead: vec![SaidBy::Her],
            },
        ),
        ("lands", Said::Private) => (
            them()?,
            Hang::View {
                view: "lands",
                instead: vec![SaidBy::Her],
            },
        ),
        ("lands", Said::Group(group)) => (
            the_group(group),
            Hang::View {
                view: "lands",
                instead: vec![SaidBy::OtherPerson],
            },
        ),
        ("sore", Said::Private | Said::Group(_)) => (
            them()?,
            Hang::Open {
                follows: before
                    .filter(|before| before.source == "sore")
                    .map(|before| before.id.to_string()),
                closed: false,
            },
        ),
        // A sore spot let go of: what happened, behind them now.
        ("chat", Said::Private | Said::Group(_)) => {
            let sore = before
                .filter(|before| before.source == "sore" && before.reason == Some("forgiven"))?;
            (
                them()?,
                Hang::Open {
                    follows: Some(sore.id.to_string()),
                    closed: true,
                },
            )
        }
        ("bit", Said::Private) => (them()?, entry(&[SaidBy::Her, SaidBy::Partner])),
        ("bit", Said::Group(group)) => (the_group(group), entry(HER_IN_GROUP)),
        ("group_day", Said::Group(group)) => (
            the_group(group),
            Hang::Span {
                said_by: HER_IN_GROUP.to_vec(),
                day: day_of(row),
            },
        ),
        // As someone there told it, or as she made it out there.
        ("jargon", Said::Group(group)) => (
            the_group(group),
            entry(if evidence(row.evidence).get("told").is_some() {
                &[SaidBy::OtherPerson]
            } else {
                HER_IN_GROUP
            }),
        ),
        ("narrative", Said::Own) => (
            herself(),
            Hang::Span {
                said_by: vec![SaidBy::Her],
                day: day_of(row),
            },
        ),
        _ => return None,
    };
    let text = if row.source == "bit" {
        bit_text(row)
    } else {
        clean(row.content)
    };
    (!text.is_empty()).then_some(Home {
        key,
        named,
        hang,
        text,
    })
}

/// Whether `row`, kept in `audience`, is evidence that counts for a view:
/// her own words in one person's private talk, or in her own audience.
pub fn counts(row: &Row, audience: &str) -> bool {
    let cite = format!("{MEMORY_REF}{}", row.id);
    let mut known = Known::default();
    if row.speaker == "agent" && (audience.starts_with("personal:") || audience == "own:") {
        known.her.insert(cite.clone());
    }
    view_may_change(&[cite], &known)
}

impl Hang {
    /// As it is written: a view its row does not count for ([`counts`]) is
    /// an entry instead.
    pub fn settled(self, counts: bool) -> Self {
        match self {
            Self::View { instead, .. } if !counts => Self::Entry { said_by: instead },
            hang => hang,
        }
    }
}

/// `day` from its first midnight to the next one's in `zone`, Unix
/// microseconds: of two midnights (the clocks going back) the earlier, and
/// none when either is skipped (the clocks going forward at midnight).
pub fn day_bounds<Z: TimeZone>(day: NaiveDate, zone: &Z) -> Option<(i64, i64)> {
    let at = |day: NaiveDate| {
        zone.from_local_datetime(&day.and_hms_opt(0, 0, 0)?)
            .earliest()
            .map(|at| at.timestamp_micros())
    };
    Some((at(day)?, at(day.succ_opt()?)?))
}

/// Something not wrapped up on a node: its id, and what every version of it
/// rests on (the ones before and the ones beside it too, for her upkeep may
/// have written it since for its own reason).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OpenItem {
    pub id: String,
    #[serde(default)]
    pub because: Vec<String>,
}

/// The item the sore spot of the row `memory` is kept on: the first of
/// `items`, a sore spot's own ([`SORE_ITEM`]; not another that only names
/// it), that rests on the row `follows`; else one named after `follows`, or
/// after `memory` when it follows none.
pub fn sore_item(items: &[OpenItem], follows: Option<&str>, memory: &str) -> String {
    if let Some(follows) = follows {
        let cite = format!("{MEMORY_REF}{follows}");
        let found = items
            .iter()
            .find(|item| item.id.starts_with(SORE_ITEM) && item.because.contains(&cite));
        if let Some(found) = found {
            return found.id.clone();
        }
    }
    let of = follows
        .unwrap_or(memory)
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '-' || *ch == '_');
    SORE_ITEM.chars().chain(of).take(64).collect()
}

/// The memories closing `item`, resting on `because` ([`OpenItem`]), lets
/// go of: the ones it names when it is a sore spot's own, else none. Which
/// of them are a sore spot still there is the host's to look up.
pub fn sore_closed(item: &str, because: &[String]) -> BTreeSet<String> {
    if !item.starts_with(SORE_ITEM) {
        return BTreeSet::new();
    }
    because
        .iter()
        .filter_map(|cite| cite.strip_prefix(MEMORY_REF))
        .map(str::to_string)
        .collect()
}

/// What a thread's or a want's row says as her intent, and when it is due.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowIntent {
    pub text: String,
    /// Unix microseconds; a want has none.
    pub due: Option<i64>,
}

fn cut_intent(text: &str) -> String {
    clean(text)
        .chars()
        .take(TEXT_CHARS)
        .collect::<String>()
        .trim()
        .to_string()
}

/// The row of `source` (`thread` or `want`) as her intent; none when it
/// says nothing. A thread says what it is about first, and is due when its
/// evidence says so, whether or not it says what it is about.
pub fn row_intent(source: &str, content: &str, raw: Option<&str>) -> Option<RowIntent> {
    let text = cut_intent(content);
    if text.is_empty() {
        return None;
    }
    if source == "want" {
        return Some(RowIntent { text, due: None });
    }
    let evidence = evidence(raw);
    let about = evidence["about"].as_str().map(clean).unwrap_or_default();
    Some(RowIntent {
        text: if about.is_empty() {
            text
        } else {
            cut_intent(&format!("{about} — {text}"))
        },
        due: evidence["due"]
            .as_str()
            .and_then(|due| DateTime::parse_from_rfc3339(due).ok())
            .map(|due| due.timestamp_micros()),
    })
}

/// How the intent of a row of `source` (`thread` or `want`) ended when the
/// row is retired as `reason`: as the intent itself did when that is why
/// (`intent_<status>`), said when she wrote first about it, done when it
/// was taken up or a want came true, else dropped.
pub fn row_intent_status(source: &str, reason: Option<&str>) -> IntentStatus {
    if let Some(word) = reason.and_then(|reason| reason.strip_prefix("intent_"))
        && let Ok(status) = serde_json::from_value::<IntentStatus>(json!(word))
        && status != IntentStatus::Waiting
    {
        return status;
    }
    match (source, reason) {
        ("thread", Some("reached_out")) => IntentStatus::Said,
        ("thread", Some("taken_up")) => IntentStatus::Done,
        ("want", Some("came_true")) => IntentStatus::Done,
        _ => IntentStatus::Dropped,
    }
}

// MARK: The calls

/// `nodes.hang`: {row, audience, person?, before?, zone}.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HangInput {
    pub row: RowIn,
    pub audience: String,
    #[serde(default)]
    pub person: Option<String>,
    #[serde(default)]
    pub before: Option<BeforeIn>,
    /// Her zone: an IANA name or a fixed offset.
    pub zone: String,
}

/// [`Row`], as it comes in.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RowIn {
    pub id: String,
    pub source: String,
    pub speaker: String,
    pub content: String,
    #[serde(default)]
    pub evidence: Option<String>,
}

/// [`Before`], as it comes in.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BeforeIn {
    pub id: String,
    pub source: String,
    #[serde(default)]
    pub reason: Option<String>,
}

/// `nodes.hang` answered: `home` is null when the row goes nowhere.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hung {
    pub home: Option<HungHome>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HungHome {
    pub key: String,
    pub named: Named,
    pub text: String,
    #[serde(flatten)]
    pub hang: HungAs,
}

/// [`Hang`], settled, as it goes out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "as", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum HungAs {
    Entry {
        said_by: Vec<SaidBy>,
    },
    Span {
        said_by: Vec<SaidBy>,
        #[serde(skip_serializing_if = "Option::is_none")]
        day: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        from: Option<i64>,
        #[serde(skip_serializing_if = "Option::is_none")]
        to: Option<i64>,
    },
    View {
        view: &'static str,
    },
    Open {
        #[serde(skip_serializing_if = "Option::is_none")]
        follows: Option<String>,
        closed: bool,
    },
}

/// Where one row goes ([`home`]), settled, a day with its bounds in `zone`.
/// Refused: an audience the core does not read, a zone it does not know, a
/// row (or the one before it) with no id or source, a home no node of that
/// audience can be.
pub fn hang(input: HangInput) -> Result<Hung, NodeError> {
    let HangInput {
        row,
        audience,
        person,
        before,
        zone,
    } = input;
    check_token("audience", &audience)?;
    Audience::parse(&audience)
        .map_err(|_| NodeError::new("audience is not personal:, own: or group:"))?;
    let zone = Zone::parse(&zone)?;
    check_token("row id", &row.id)?;
    check_token("row source", &row.source)?;
    if let Some(before) = &before {
        check_token("before id", &before.id)?;
        check_token("before source", &before.source)?;
    }
    let row = Row {
        id: &row.id,
        source: &row.source,
        speaker: &row.speaker,
        content: &row.content,
        evidence: row.evidence.as_deref(),
    };
    let before = before.as_ref().map(|before| Before {
        id: &before.id,
        source: &before.source,
        reason: before.reason.as_deref(),
    });
    let Some(home) = home(&row, &audience, person.as_deref(), before.as_ref()) else {
        return Ok(Hung { home: None });
    };
    node_id(&audience, &home.key)?;
    let hang = match home.hang.settled(counts(&row, &audience)) {
        Hang::Entry { said_by } => HungAs::Entry { said_by },
        Hang::Span { said_by, day } => {
            let bounds = day.and_then(|day| match zone {
                Zone::Named(zone) => day_bounds(day, &zone),
                Zone::Fixed(zone) => day_bounds(day, &zone),
            });
            HungAs::Span {
                said_by,
                day: day.map(|day| day.format("%Y-%m-%d").to_string()),
                from: bounds.map(|(from, _)| from),
                to: bounds.map(|(_, to)| to),
            }
        }
        Hang::View { view, .. } => HungAs::View { view },
        Hang::Open { follows, closed } => HungAs::Open { follows, closed },
    };
    Ok(Hung {
        home: Some(HungHome {
            key: home.key,
            named: home.named,
            text: home.text,
            hang,
        }),
    })
}

/// `nodes.sore_item`: {items, follows?, memory}.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SoreItemInput {
    pub items: Vec<OpenItem>,
    #[serde(default)]
    pub follows: Option<String>,
    pub memory: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SoreItem {
    pub item: String,
}

/// [`sore_item`]. Refused: a row with no id.
pub fn sore_item_call(input: SoreItemInput) -> Result<SoreItem, NodeError> {
    check_token("memory", &input.memory)?;
    if let Some(follows) = &input.follows {
        check_token("follows", follows)?;
    }
    Ok(SoreItem {
        item: sore_item(&input.items, input.follows.as_deref(), &input.memory),
    })
}

/// `nodes.sore_closed`: {item, because}.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SoreClosedInput {
    pub item: String,
    pub because: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SoreClosed {
    pub memories: BTreeSet<String>,
}

/// [`sore_closed`].
pub fn sore_closed_call(input: &SoreClosedInput) -> SoreClosed {
    SoreClosed {
        memories: sore_closed(&input.item, &input.because),
    }
}

/// The sources whose rows are her intents too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntentSource {
    Thread,
    Want,
}

impl IntentSource {
    pub fn word(self) -> &'static str {
        match self {
            Self::Thread => "thread",
            Self::Want => "want",
        }
    }
}

/// `nodes.row_intent`: {source, content, evidence?}.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RowIntentInput {
    pub source: IntentSource,
    pub content: String,
    #[serde(default)]
    pub evidence: Option<String>,
}

/// `text` is null when the row says nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RowIntentOut {
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due: Option<i64>,
}

/// [`row_intent`].
pub fn row_intent_call(input: &RowIntentInput) -> RowIntentOut {
    let said = row_intent(
        input.source.word(),
        &input.content,
        input.evidence.as_deref(),
    );
    let due = said.as_ref().and_then(|said| said.due);
    RowIntentOut {
        text: said.map(|said| said.text),
        due,
    }
}

/// `nodes.row_intent_status`: {source, reason?}.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RowIntentStatusInput {
    pub source: IntentSource,
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RowIntentStatus {
    pub status: IntentStatus,
}

/// [`row_intent_status`].
pub fn row_intent_status_call(input: &RowIntentStatusInput) -> RowIntentStatus {
    RowIntentStatus {
        status: row_intent_status(input.source.word(), input.reason.as_deref()),
    }
}
