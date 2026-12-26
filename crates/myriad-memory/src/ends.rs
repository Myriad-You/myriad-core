//! One memory between two ends and her log: what an end takes in of what
//! was written there, and what it writes. The site and every computer ask
//! here, so whichever is told first, and whichever holds the pen, all come
//! to the same.
//!
//! An end has the rows her log holds of a memory, the memory as it keeps it
//! (maybe none) and what it was last in step with her log by ([`State`]).
//! What stands goes by those alone:
//!
//! - **Its words** (text and kind): of every version there is, the one whose
//!   words changed last ([`WordsKey`]). A write says when (`wordsAt`, held to
//!   its own row's clock); one that does not is as of its row. What an end
//!   keeps is one of the log's versions when it says the same, and a change
//!   of its own when it says something else. So a write made only to say more
//!   of old words never stands over newer ones, whoever knew of them. The
//!   words it is found by go with its words: the newest that a write of those
//!   same words has. With the same words, an end's own later moment of
//!   changing them stays with that end; when other words would stand over
//!   them, that end keeps its own and writes them out at its next comparison.
//!   An end that compares no more never writes it, and a whole merge takes
//!   the earlier moment of the same words.
//! - **When it comes to mind**: what the end keeps and what each end's newest
//!   write says, put together (`myriad_merope::cues::merge`).
//! - **What came beside** (evidence, the originals, when it happened), each on
//!   its own: the newest write that has one. What the end keeps and no write
//!   ever said is its own change: it stands until it is said, unless a write
//!   was forgotten (it may be from that one). Put back to what an older
//!   write says, it is no change: comparing has the end look at the rows
//!   again, which puts the newest in its place. Taking in and comparing go by
//!   the same ([`Aside`]), so either may come first.
//! - **In use or retired**: what the last `memory.retire` or
//!   `memory.restore` says, and in use without one. A write changes nothing
//!   of it. A change made here and not said yet stands until it is; so does
//!   a retire here of one this end kept no state of, when no row ever said
//!   either.
//! - **Who it came from and where it was learned** stay as the end that keeps
//!   it has them. When the first write is another end's and no write says who
//!   it came from, what this end has for that is its own guess: it never goes
//!   out, and gives way to a write that says.
//!
//! One retired that this end never had comes as retired: what took its place
//! names it, and forgetting follows those names back.
//!
//! A write whose body has not come is not there. A retire or a restore counts
//! without its body: its kind says it. Every time here is in milliseconds, as
//! in her log.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::record::bounded_evidence;
use myriad_persona_log::payloads::{self, MemoryRestore, MemoryRetire, MemorySpeaker, MemoryWrite};
use myriad_persona_sync::Rev;
use myriad_persona_sync::memory::{
    Happened, KIND_CHARS, Outgoing, WordsKey, evidence_holds, norm_kind, norm_text, out_digest,
    same_words,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Why a memory was retired when what says so has not come: what both ends
/// read a retired memory without a reason as.
const WHY_UNSAID: &str = "faded";
/// The words of a digest when her log was told, or says, whether a memory is
/// in use, and nothing is known of what it has of its words.
const WORDS_UNKNOWN: &str = "-";
/// A [`State::mark`] this module wrote.
const MARK: &str = "3";

/// Rows or a memory in no shape these rules take. It quotes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndsError(String);

impl EndsError {
    fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for EndsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for EndsError {}

/// One row her log holds of the memory, from any end.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LogRow {
    pub id: String,
    pub hlc: String,
    pub origin: String,
    #[serde(default)]
    pub dseq: Option<u64>,
    /// `memory.write`, `memory.retire` or `memory.restore`.
    pub kind: String,
    #[serde(default)]
    pub forgotten: bool,
    /// Its payload; none while it has not come.
    #[serde(default)]
    pub body: Option<Value>,
}

/// Since when a memory is not in use, why, and the one that holds it now
/// (`memory:<id>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Retired {
    pub at: i64,
    pub why: String,
    #[serde(default)]
    pub by: Option<String>,
}

/// What an end last had of a memory in step with her log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct State {
    /// What her log has of it: `memory:<words>` in use, `retired:<words>`
    /// not, `skipped:<words>` when the log would not take those words, and
    /// `skipped:<words>|memory:<words>` (or `|retired:<words>`) when it has
    /// others of it: those are what it was told.
    pub digest: String,
    /// Which rows were taken in: `3|<seen>|<back>`, where `<seen>` is what
    /// [`seen`] answers for them. One in another form is from before, and
    /// says nothing.
    #[serde(default)]
    pub mark: Option<String>,
}

/// A memory as this end keeps it.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Local {
    pub text: String,
    pub kind: String,
    #[serde(default)]
    pub cues: Vec<String>,
    #[serde(default)]
    pub when: Vec<String>,
    /// The evidence that goes with her log.
    #[serde(default)]
    pub evidence: Option<String>,
    #[serde(default)]
    pub refs: Vec<String>,
    #[serde(default)]
    pub happened: Option<Happened>,
    #[serde(default)]
    pub retired: Option<Retired>,
    /// When its words last changed; none when that was never kept.
    #[serde(default)]
    pub words_at: Option<i64>,
    /// When this end last touched it, whatever for.
    pub changed_at: i64,
    #[serde(default)]
    pub speaker: Option<MemorySpeaker>,
    /// Where it was learned, in the word that goes out; none for one another
    /// end's word did not stay for, or a word the log does not take.
    #[serde(default)]
    pub source: Option<String>,
    /// They asked her not to keep it: nothing of it goes out.
    #[serde(default)]
    pub words_stay: bool,
}

/// A memory as this end is to keep it: every field as it is to be written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Kept {
    pub text: String,
    pub kind: String,
    pub cues: Vec<String>,
    pub when: Vec<String>,
    pub evidence: Option<String>,
    pub refs: Vec<String>,
    pub happened: Option<Happened>,
    pub retired: Option<Retired>,
    pub words_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    Here,
    There,
}

/// A row as [`seen`] reads it: nothing of its body but whether it is here.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SeenRow {
    pub id: String,
    pub origin: String,
    pub kind: String,
    #[serde(default)]
    pub forgotten: bool,
    pub bodied: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SeenIn {
    pub here: String,
    pub rows: Vec<SeenRow>,
}

/// What an end would have taken in of `rows`, in one word: the rows of other
/// ends and whether their bodies are here, and the writes forgotten, whoever
/// wrote them. Its own rows are not in it: writing one is nothing to take in.
/// The same as the `<seen>` of a [`State::mark`] while this end keeps the
/// memory: there is nothing new, and no body has to be read.
pub fn seen(input: SeenIn) -> String {
    seen_of(
        &input.here,
        input.rows.iter().map(|row| {
            (
                row.id.as_str(),
                row.origin.as_str(),
                row.kind.as_str(),
                row.forgotten,
                row.bodied,
            )
        }),
    )
}

fn seen_of<'a>(
    here: &str,
    rows: impl Iterator<Item = (&'a str, &'a str, &'a str, bool, bool)>,
) -> String {
    let mut theirs: BTreeMap<&str, bool> = BTreeMap::new();
    let mut gone: BTreeSet<&str> = BTreeSet::new();
    for (id, origin, kind, forgotten, bodied) in rows {
        if forgotten {
            if kind == "memory.write" {
                gone.insert(id);
            }
        } else if origin != here {
            *theirs.entry(id).or_default() |= bodied;
        }
    }
    let theirs: Vec<Value> = theirs
        .into_iter()
        .map(|(id, bodied)| json!([id, bodied]))
        .collect();
    myriad_persona_sync::digest(&json!([theirs, gone]))
}

/// A write whose body is here.
struct Written<'a> {
    row: &'a LogRow,
    key: WordsKey,
    body: MemoryWrite,
}

impl Written<'_> {
    fn says(&self, text: &str, kind: &str) -> bool {
        same_words(&self.body.text, &self.body.kind, text, kind)
    }
}

/// What the last retire or restore says; none without one (in use).
enum Stood {
    InUse,
    /// Its row's clock, and what the row says; none when that has not come.
    Retired(i64, Option<Retired>),
}

/// The rows of a memory, read.
struct Log<'a> {
    /// In log order.
    writes: Vec<Written<'a>>,
    stood: Stood,
    /// A row said whether it is in use, one way or the other.
    turned: bool,
    /// The clock of the last restore.
    restored: Option<i64>,
    /// When the retires said before the last restore say it was retired: one
    /// of those is put back, whatever the clocks that stamped them.
    put_back: Vec<i64>,
    /// When every retire so far says it was retired.
    retire_ats: Vec<i64>,
    /// The latest clock of any row, forgotten or not: a row written after
    /// them has no earlier one, however slow this end's own clock is.
    latest: i64,
    /// A row not forgotten is left.
    alive: bool,
    /// The clock of the newest write forgotten.
    forgotten: Option<i64>,
    /// The newest row of another end, as a mark keeps it.
    newest: Option<String>,
    seen: String,
}

/// A memory's words in her log, and what came beside them.
struct Version {
    text: String,
    kind: String,
    cues: Vec<String>,
    key: WordsKey,
    when: Vec<String>,
    evidence: Option<String>,
    refs: Vec<String>,
    happened: Option<Happened>,
    speaker: Option<MemorySpeaker>,
    source: Option<String>,
}

/// One thing that came beside a memory's words.
struct Aside<T> {
    /// What this end keeps that no write ever said: a change of its own, not
    /// said yet.
    own: Option<T>,
    /// What the newest write that has it says.
    there: Option<T>,
}

impl<T: PartialEq> Aside<T> {
    /// Whether taking in would put something else in the place of `mine`.
    fn gives_way(&self, mine: Option<&T>) -> bool {
        mine.is_some() && self.own.is_none() && self.there.as_ref() != mine
    }

    /// What stands on this end.
    fn stands(self) -> Option<T> {
        self.own.or(self.there)
    }
}

struct Beside {
    /// Something this end keeps is neither its own change nor the newest a
    /// write says.
    old: bool,
    evidence: Aside<String>,
    refs: Aside<Vec<String>>,
    happened: Aside<Happened>,
}

fn wall(hlc: &Rev) -> i64 {
    i64::try_from(hlc.wall_ms).unwrap_or(i64::MAX)
}

/// A row's body as `T`, when it is here and in the shape her log takes. One
/// that is not reads as one that has not come.
fn read<T: serde::de::DeserializeOwned>(row: &LogRow) -> Option<T> {
    let body = row.body.as_ref()?;
    payloads::check(&row.kind, body).ok()?;
    serde_json::from_value(body.clone()).ok()
}

fn short_why(why: &str) -> String {
    let why: String = why.chars().take(KIND_CHARS).collect();
    if why.trim().is_empty() {
        WHY_UNSAID.to_string()
    } else {
        why
    }
}

impl<'a> Log<'a> {
    fn read(here: &str, rows: &'a [LogRow]) -> Result<Self, EndsError> {
        // Each row once: forgotten if any says so, else with its body if any
        // has it.
        let mut once: BTreeMap<&str, &LogRow> = BTreeMap::new();
        for row in rows {
            let kept = once.entry(&row.id).or_insert(row);
            if !kept.forgotten && (row.forgotten || (kept.body.is_none() && row.body.is_some())) {
                *kept = row;
            }
        }
        let mut ordered = once
            .into_values()
            .map(|row| {
                let hlc: Rev = row
                    .hlc
                    .parse()
                    .map_err(|_| EndsError::new("a row's clock does not read"))?;
                Ok((hlc, row))
            })
            .collect::<Result<Vec<_>, EndsError>>()?;
        ordered.sort_by(|(a_hlc, a), (b_hlc, b)| {
            (a_hlc, &a.origin, a.dseq, &a.id).cmp(&(b_hlc, &b.origin, b.dseq, &b.id))
        });
        let mut log = Self {
            writes: Vec::new(),
            stood: Stood::InUse,
            turned: false,
            restored: None,
            put_back: Vec::new(),
            retire_ats: Vec::new(),
            latest: ordered.last().map_or(0, |(hlc, _)| wall(hlc)),
            alive: false,
            forgotten: None,
            newest: None,
            seen: seen_of(
                here,
                ordered.iter().map(|(_, row)| {
                    (
                        row.id.as_str(),
                        row.origin.as_str(),
                        row.kind.as_str(),
                        row.forgotten,
                        row.body.is_some(),
                    )
                }),
            ),
        };
        for (order, (hlc, row)) in ordered.iter().enumerate() {
            if row.forgotten {
                if row.kind == "memory.write" {
                    log.forgotten = Some(wall(hlc));
                }
                continue;
            }
            log.alive = true;
            if row.origin != here {
                log.newest = Some(myriad_persona_sync::digest(&json!(row.id)));
            }
            match row.kind.as_str() {
                "memory.write" => {
                    if let Some(body) = read::<MemoryWrite>(row) {
                        let clock = wall(hlc);
                        log.writes.push(Written {
                            row,
                            key: WordsKey {
                                at: body.words_at.unwrap_or(clock).min(clock),
                                node: row.origin.clone(),
                                order: order as u64,
                            },
                            body,
                        });
                    }
                }
                "memory.retire" => {
                    let said = read::<MemoryRetire>(row).map(|retire| Retired {
                        at: retire.at,
                        why: short_why(&retire.why),
                        by: retire.by,
                    });
                    log.retire_ats.extend(said.as_ref().map(|said| said.at));
                    log.stood = Stood::Retired(wall(hlc), said);
                    log.turned = true;
                }
                "memory.restore" => {
                    log.stood = Stood::InUse;
                    log.turned = true;
                    log.restored = Some(wall(hlc));
                    log.put_back.clone_from(&log.retire_ats);
                }
                _ => {}
            }
        }
        Ok(log)
    }

    fn retired(&self) -> bool {
        matches!(self.stood, Stood::Retired(..))
    }

    /// The memory as her log has it; none while no write's body is here.
    fn version(&self) -> Option<Version> {
        let words = self.writes.iter().max_by(|a, b| a.key.cmp(&b.key))?;
        let same = |write: &&Written| write.says(&words.body.text, &words.body.kind);
        let cues = self
            .writes
            .iter()
            .rev()
            .filter(same)
            .map(|write| &write.body.cues)
            .find(|cues| !cues.is_empty())
            .cloned()
            .unwrap_or_default();
        // Of each end, what its newest write says, in the ends' own order.
        let newest: BTreeMap<&str, &Vec<String>> = self
            .writes
            .iter()
            .map(|write| (write.row.origin.as_str(), &write.body.when))
            .collect();
        let when = newest.into_values().fold(Vec::new(), |both, when| {
            myriad_merope::cues::merge(&both, when)
        });
        Some(Version {
            text: norm_text(&words.body.text),
            kind: norm_kind(&words.body.kind),
            cues,
            key: words.key.clone(),
            when,
            evidence: self.newest_with(|body| body.evidence.clone()),
            refs: self.newest_with(refs_said).unwrap_or_default(),
            happened: self.newest_with(|body| body.happened.clone()),
            speaker: words.body.speaker,
            source: words.body.source.clone(),
        })
    }

    fn newest_with<T>(&self, of: impl Fn(&MemoryWrite) -> Option<T>) -> Option<T> {
        self.writes.iter().rev().find_map(|write| of(&write.body))
    }

    /// One thing beside its words, `mine` as this end keeps it (none when it
    /// is blank), against what the writes say of it.
    fn aside<T: Clone + PartialEq>(
        &self,
        mine: Option<T>,
        of: impl Fn(&MemoryWrite) -> Option<T>,
    ) -> Aside<T> {
        let own = self.forgotten.is_none()
            && mine.as_ref().is_some_and(|mine| {
                !self
                    .writes
                    .iter()
                    .any(|write| of(&write.body).as_ref() == Some(mine))
            });
        Aside {
            own: mine.filter(|_| own),
            there: self.newest_with(of),
        }
    }

    /// What this end keeps beside its words, against what the writes say.
    fn beside(&self, local: &Local) -> Beside {
        // As a write has it, which is held to what the log takes.
        let evidence = local
            .evidence
            .as_deref()
            .filter(|evidence| !evidence.trim().is_empty())
            .map(bounded_evidence);
        let refs = Some(refs_out(&local.refs)).filter(|refs| !refs.is_empty());
        let happened = &local.happened;
        let evidences = self.aside(evidence.clone(), |body| body.evidence.clone());
        let originals = self.aside(refs.clone(), refs_said);
        let times = self.aside(happened.clone(), |body| body.happened.clone());
        Beside {
            old: evidences.gives_way(evidence.as_ref())
                || originals.gives_way(refs.as_ref())
                || times.gives_way(happened.as_ref()),
            evidence: evidences,
            refs: originals,
            happened: times,
        }
    }

    /// Who the newest write that says so says it came from.
    fn said_speaker(&self) -> Option<MemorySpeaker> {
        self.newest_with(|body| body.speaker)
    }

    /// Whether what this end has for who it came from is its own guess: the
    /// first write is another end's and does not say.
    fn guessed(&self, here: &str) -> bool {
        self.writes
            .first()
            .is_some_and(|first| first.row.origin != here && first.body.speaker.is_none())
    }

    /// Whether the words of `local`, changed at `at` (its key), may be ones
    /// forgotten: a write was, and they did not change since.
    fn may_be_forgotten(&self, local: &Local, at: i64) -> bool {
        self.forgotten
            .is_some_and(|gone| local.words_at.is_none() || at <= gone)
    }

    /// Whether what `local` says is in her log.
    fn says(&self, local: &Local) -> bool {
        self.writes
            .iter()
            .any(|write| write.says(&local.text, &local.kind))
    }

    /// When the words of `local` changed, against her log's versions: it is
    /// one of them when it says the same and nothing says it changed at
    /// another time; else a change of this end's own, no later than `now` or
    /// than a row here, as the row it goes out in will be.
    fn key_of(&self, local: &Local, here: &str, now: i64) -> WordsKey {
        self.writes
            .iter()
            .filter(|write| {
                write.says(&local.text, &local.kind)
                    && local
                        .words_at
                        .is_none_or(|at| at == write.key.at || Some(at) == write.body.words_at)
            })
            .map(|write| &write.key)
            .max()
            .cloned()
            .unwrap_or_else(|| WordsKey {
                at: local
                    .words_at
                    .unwrap_or(local.changed_at)
                    .min(now.max(self.latest)),
                node: here.to_string(),
                order: u64::MAX,
            })
    }
}

/// What a digest says her log has: whether it is retired there, and the
/// digest of its words. None when the log was never given it.
fn in_log(digest: &str) -> Option<(bool, &str)> {
    match digest.split_once(':')? {
        ("memory", words) => Some((false, words)),
        ("retired", words) => Some((true, words)),
        ("skipped", rest) => in_log(rest.split_once('|')?.1),
        _ => None,
    }
}

/// The digest of the words her log would not take, when a digest says that.
fn not_taken(digest: &str) -> Option<&str> {
    let rest = digest.strip_prefix("skipped:")?;
    Some(rest.split_once('|').map_or(rest, |(words, _)| words))
}

fn in_use(retired: bool, words: &str) -> String {
    format!("{}:{words}", if retired { "retired" } else { "memory" })
}

fn speaker_word(speaker: MemorySpeaker) -> String {
    match speaker {
        MemorySpeaker::Her => "her",
        MemorySpeaker::Partner => "partner",
    }
    .to_string()
}

/// The evidence as it may go out with its memory: whole, it may leave; held
/// to what the log takes, so one too long goes out shorter and not never, it
/// may still. A key cut in two where it is held is no key to read, and still
/// one.
fn evidence_out(evidence: Option<&str>) -> Option<String> {
    evidence
        .filter(|whole| myriad_nodes::evidence::may_leave(whole))
        .map(bounded_evidence)
        .filter(|evidence| evidence_holds(evidence) && myriad_nodes::evidence::may_leave(evidence))
}

fn refs_out(refs: &[String]) -> Vec<String> {
    let each: BTreeSet<&String> = refs.iter().collect();
    each.into_iter().cloned().collect()
}

fn refs_said(body: &MemoryWrite) -> Option<Vec<String>> {
    Some(refs_out(&body.refs)).filter(|refs| !refs.is_empty())
}

/// A memory of this end as it goes out.
fn outgoing(local: &Local, speaker: Option<MemorySpeaker>) -> Outgoing {
    Outgoing {
        kind: norm_kind(&local.kind),
        text: norm_text(&local.text),
        cues: local.cues.clone(),
        speaker: speaker.map(speaker_word),
        source: local.source.clone(),
        when: myriad_merope::cues::clean(&local.when),
        evidence: evidence_out(local.evidence.as_deref()),
        refs: refs_out(&local.refs),
        happened: local.happened.clone(),
    }
}

impl Version {
    /// As it goes out of an end that has `speaker` and `source` for it.
    fn outgoing(&self, speaker: Option<MemorySpeaker>, source: Option<&str>) -> Outgoing {
        Outgoing {
            kind: self.kind.clone(),
            text: self.text.clone(),
            cues: self.cues.clone(),
            speaker: speaker.map(speaker_word),
            source: source.map(str::to_string),
            when: self.when.clone(),
            evidence: self.evidence.clone(),
            refs: self.refs.clone(),
            happened: self.happened.clone(),
        }
    }
}

/// The row a memory gone from this end was last brought back with.
fn back_of(state: Option<&State>) -> &str {
    let mark = state.and_then(|state| state.mark.as_deref()).unwrap_or("");
    let mut parts = mark.split('|');
    if parts.next() == Some(MARK) {
        parts.nth(1).unwrap_or("")
    } else {
        ""
    }
}

fn mark(seen: &str, back: &str) -> Option<String> {
    Some(format!("{MARK}|{seen}|{back}"))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TakeIn {
    /// This end's node.
    pub here: String,
    /// Every row her log holds here of the memory, from any end.
    pub rows: Vec<LogRow>,
    #[serde(default)]
    pub local: Option<Local>,
    #[serde(default)]
    pub state: Option<State>,
    /// She does not live on this end.
    pub follows: bool,
    /// She was made to forget it on this end.
    #[serde(default)]
    pub forgotten_here: bool,
    /// The words for where a memory was learned, of those the rows name, that
    /// this end keeps as they are. One not listed goes no further than this:
    /// the end keeps its own word for one another end learned.
    pub sources: Vec<String>,
    pub now: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Taken {
    /// Nothing to write, not even the state.
    Nothing,
    /// The memory stays as it is, here or not; only the state is written,
    /// and `words_at` when it is given: when its words changed, as her log
    /// says, for one kept without that (an older end's).
    Mark { state: State, words_at: Option<i64> },
    /// Every row of it was forgotten: it goes, with what the end takes with
    /// one forgotten.
    Forget,
    Keep {
        memory: Box<Kept>,
        /// This end keeps none yet.
        new: bool,
        /// `there`: its text, kind and cues are to be written as they are in
        /// `memory`. `here`: they are this end's own already, and what it
        /// keeps of them stays as it is.
        words_from: Side,
        /// What it says is other than what this end had.
        words_changed: bool,
        /// What the end made out of the words it had goes: they were
        /// forgotten.
        drop_derived: bool,
        /// Who it came from: of a new one, as the log says (none: the end
        /// puts what it does, but no guess on one `origin` says is its own:
        /// that would be said); of one kept already, only when the log says
        /// what this end had guessed, and to be written then.
        speaker: Option<MemorySpeaker>,
        /// Of a new one: where it was learned, in a word this end keeps.
        source: Option<String>,
        /// Of a new one: the end that wrote it first, and when it was made.
        origin: Option<String>,
        at: Option<i64>,
        state: State,
    },
}

/// What this end takes in of a memory's rows.
pub fn take_in(input: TakeIn) -> Result<Taken, EndsError> {
    let log = Log::read(&input.here, &input.rows)?;
    if !log.alive {
        // No row at all is no word of its going. One this end forgot itself
        // and made again under the same id stays.
        let kept = input.state.is_some() || (input.local.is_some() && !input.forgotten_here);
        return Ok(if kept && !input.rows.is_empty() {
            Taken::Forget
        } else {
            Taken::Nothing
        });
    }
    match &input.local {
        None => Ok(take_new(&input, &log)),
        Some(local) => Ok(take_beside(&input, &log, local)),
    }
}

/// The state with `mark` of now, when that is another; its digest as it was.
fn marked(state: Option<&State>, log: &Log) -> Taken {
    let Some(had) = state else {
        return Taken::Nothing;
    };
    let mark = mark(&log.seen, back_of(state));
    if had.mark == mark {
        return Taken::Nothing;
    }
    Taken::Mark {
        state: State {
            digest: had.digest.clone(),
            mark,
        },
        words_at: None,
    }
}

/// Of a memory this end does not keep.
fn take_new(input: &TakeIn, log: &Log) -> Taken {
    if input.forgotten_here {
        return Taken::Nothing;
    }
    let state = input.state.as_ref();
    let said = state.and_then(|state| in_log(&state.digest));
    let mut back = back_of(state).to_string();
    if let Some((false, words)) = said {
        // Her log was told it is in use, and it is gone from here.
        if !input.follows {
            // Let go where she lives: the next comparison says so.
            return marked(state, log);
        }
        if log.retired() {
            return Taken::Mark {
                state: State {
                    digest: in_use(true, words),
                    mark: mark(&log.seen, &back),
                },
                words_at: None,
            };
        }
        let newest = log.newest.clone().unwrap_or_else(|| WORDS_UNKNOWN.into());
        if back == newest {
            // Brought back with this row once already.
            return marked(state, log);
        }
        back = newest;
    }
    let Some(version) = log.version() else {
        return marked(state, log);
    };
    // Retired there and never here: it comes, retired, so that what took its
    // place can be followed back to it (forgetting goes along that). One this
    // end let go of after its log was told it is retired does not.
    let retired = match &log.stood {
        Stood::InUse => None,
        Stood::Retired(..) if said.is_some() => return marked(state, log),
        Stood::Retired(clock, there) => Some(there.clone().unwrap_or(Retired {
            at: *clock,
            why: WHY_UNSAID.into(),
            by: None,
        })),
    };
    let source = version
        .source
        .clone()
        .filter(|source| input.sources.contains(source));
    // What its words' own write says, unless the first write left it to a
    // guess: then as an end that kept that guess is told (`take_beside`).
    let speaker = version
        .speaker
        .filter(|_| !log.guessed(&input.here))
        .or_else(|| log.said_speaker());
    let words = out_digest(&version.outgoing(speaker, source.as_deref()));
    let first = &log.writes[0];
    Taken::Keep {
        new: true,
        words_from: Side::There,
        words_changed: true,
        drop_derived: false,
        speaker,
        source,
        origin: Some(first.row.origin.clone()),
        at: Some(first.body.at),
        state: State {
            digest: in_use(retired.is_some(), &words),
            mark: mark(&log.seen, &back),
        },
        memory: Box::new(Kept {
            text: version.text,
            kind: version.kind,
            cues: version.cues,
            when: version.when,
            evidence: version.evidence,
            refs: version.refs,
            happened: version.happened,
            retired,
            words_at: version.key.at,
        }),
    }
}

/// Of a memory this end keeps.
fn take_beside(input: &TakeIn, log: &Log, local: &Local) -> Taken {
    let state = input.state.as_ref();
    let said = state.and_then(|state| in_log(&state.digest));
    let version = log.version();
    let known = log.says(local);
    let mine = log.key_of(local, &input.here, input.now);
    // A write of it was forgotten, and what is here is none of those left nor
    // changed since: it may be the words that were forgotten.
    let forgot = !known && log.may_be_forgotten(local, mine.at);
    if forgot && version.is_none() {
        return marked(state, log);
    }
    let own = |words_at: i64| Kept {
        text: local.text.clone(),
        kind: local.kind.clone(),
        cues: local.cues.clone(),
        when: Vec::new(),
        evidence: None,
        refs: Vec::new(),
        happened: None,
        retired: None,
        words_at,
    };
    let (mut memory, words_from) = match &version {
        None => (own(mine.at), Side::Here),
        Some(version) if same_words(&local.text, &local.kind, &version.text, &version.kind) => {
            let mut memory = own(mine.at.max(version.key.at));
            if version.cues.is_empty() || version.cues == local.cues {
                (memory, Side::Here)
            } else {
                memory.cues = version.cues.clone();
                (memory, Side::There)
            }
        }
        Some(version) if !forgot && mine > version.key => (own(mine.at), Side::Here),
        Some(version) => {
            let mut memory = own(version.key.at);
            memory.text = version.text.clone();
            memory.kind = version.kind.clone();
            memory.cues = version.cues.clone();
            (memory, Side::There)
        }
    };
    let words_changed = !same_words(&local.text, &local.kind, &memory.text, &memory.kind);
    if let Some(version) = &version {
        memory.when = version.when.clone();
    }
    if !forgot {
        memory.when = myriad_merope::cues::merge(&local.when, &memory.when);
    }
    let beside = log.beside(local);
    memory.evidence = beside.evidence.stands();
    if local.evidence.as_deref().map(bounded_evidence) == memory.evidence {
        // One longer than the log takes stays whole here.
        memory.evidence.clone_from(&local.evidence);
    }
    memory.refs = beside.refs.stands().unwrap_or_default();
    memory.happened = beside.happened.stands();

    // Retired or put back here, and her log not told yet: that stands, and
    // the next comparison writes it.
    let retired_here = local.retired.is_some();
    let unsaid = said.is_some_and(|(retired, _)| retired != retired_here);
    memory.retired = match &log.stood {
        _ if unsaid && log.retired() != retired_here => local.retired.clone(),
        // Nothing says this end ever told her log, nor did any row say.
        Stood::InUse if said.is_none() && !log.turned => local.retired.clone(),
        Stood::InUse => None,
        Stood::Retired(clock, there) => Some(match (&local.retired, there) {
            // The same reason, where the log names none of what holds it
            // now: the name here stays (a retire written without one, by an
            // end that did not have it then), while it is still that retire:
            // put back in use since (or at that same moment: no name is
            // better than a wrong one), it is the log's whole. Since: by the
            // clocks, or by the log's order where the retire kept here is one
            // said before the last restore (an end's own clock may run ahead
            // of the log's).
            (Some(here), Some(there))
                if short_why(&here.why) != there.why
                    || (there.by.is_some() && here.by != there.by)
                    || (there.at != here.at
                        && (log.restored.is_some_and(|restored| restored >= here.at)
                            || log.put_back.contains(&here.at))) =>
            {
                there.clone()
            }
            (Some(here), _) => here.clone(),
            (None, Some(there)) => there.clone(),
            (None, None) => Retired {
                at: *clock,
                why: WHY_UNSAID.into(),
                by: None,
            },
        }),
    };

    // Who it came from, when that was this end's guess and a write says.
    let guessed = log.guessed(&input.here);
    let told = log
        .said_speaker()
        .filter(|told| guessed && local.speaker != Some(*told));
    let speaker = if guessed {
        log.said_speaker()
    } else {
        local.speaker
    };

    let words_at_stays = match local.words_at {
        Some(at) => at == memory.words_at,
        // Her log says when: nothing to keep here for that alone.
        None => known,
    };
    let stays = words_at_stays
        && told.is_none()
        && memory
            == Kept {
                text: local.text.clone(),
                kind: local.kind.clone(),
                cues: local.cues.clone(),
                when: local.when.clone(),
                evidence: local.evidence.clone(),
                refs: local.refs.clone(),
                happened: local.happened.clone(),
                retired: local.retired.clone(),
                words_at: memory.words_at,
            };

    // What her log has of its words.
    let had = said.map(|(_, words)| words.to_string());
    let words = match &version {
        None => had.unwrap_or_else(|| WORDS_UNKNOWN.into()),
        Some(version) => {
            let there = version.outgoing(speaker, local.source.as_deref());
            match had {
                // As here, and it stays so: what the end was in step with it
                // by stays too, in whatever form it was made.
                Some(had) if stays && outgoing(local, speaker) == there => had,
                _ => out_digest(&there),
            }
        }
    };
    let state_now = State {
        digest: in_use(log.retired(), &words),
        mark: mark(&log.seen, back_of(state)),
    };
    if stays {
        // Kept without when its words changed: her log says.
        let words_at = local.words_at.is_none().then_some(memory.words_at);
        return if state == Some(&state_now) && words_at.is_none() {
            Taken::Nothing
        } else {
            Taken::Mark {
                state: state_now,
                words_at,
            }
        };
    }
    Taken::Keep {
        memory: Box::new(memory),
        new: false,
        words_from,
        words_changed,
        drop_derived: forgot,
        speaker: told,
        source: None,
        origin: None,
        at: None,
        state: state_now,
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Compare {
    /// This end's node.
    pub here: String,
    #[serde(default)]
    pub local: Option<Local>,
    #[serde(default)]
    pub state: Option<State>,
    /// Every row her log holds here of the memory, from any end. Left out
    /// when first asked: [`Compared::NeedRows`] asks for them.
    #[serde(default)]
    pub rows: Option<Vec<LogRow>>,
    /// The memories (`memory:<id>`) this one took the place of.
    #[serde(default)]
    pub replaces: Vec<String>,
    /// When the memory was made.
    pub created_at: i64,
    pub now: i64,
    /// What this end's own older digest of the memory says, in the form
    /// [`State::digest`] has: from an end that made digests of its own.
    #[serde(default)]
    pub legacy_digest: Option<String>,
}

/// A row to write to her log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OutRow {
    pub kind: String,
    pub payload: Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Compared {
    /// Her log has it as it is.
    Nothing,
    /// Ask again with [`Compare::rows`].
    NeedRows,
    /// The rows to write, in this order (none when only the state is another
    /// form of the same), then the state.
    Write {
        rows: Vec<OutRow>,
        state: State,
        /// When its words changed, for the end to keep with it, and nothing
        /// else of it: none when the end has that already.
        words_at: Option<i64>,
        /// Take the memory in again as soon as this is written, not with the
        /// next batch: what her log has stands over something here.
        #[serde(skip_serializing_if = "is_false")]
        look_again: bool,
    },
    /// Her log would not take its words, and nothing else of it is to be
    /// said: only the state is written, and it is not looked at again until
    /// it says something else.
    Skip { state: State },
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn out_row(kind: &str, payload: impl Serialize) -> OutRow {
    OutRow {
        kind: kind.to_string(),
        payload: serde_json::to_value(payload).unwrap_or_default(),
    }
}

/// A retire as her log takes it: with a reason, short as every end keeps it,
/// and without the one that holds it now when that is no memory's name.
fn retire_row(gone: &Retired) -> OutRow {
    let row = |by: Option<String>| {
        out_row(
            "memory.retire",
            MemoryRetire {
                at: gone.at,
                why: short_why(&gone.why),
                by,
            },
        )
    };
    let whole = row(gone.by.clone());
    if payloads::check(&whole.kind, &whole.payload).is_ok() {
        whole
    } else {
        row(None)
    }
}

/// What this end, holding the pen, writes of a memory to her log.
pub fn compare(input: Compare) -> Result<Compared, EndsError> {
    let mut mark = input.state.as_ref().and_then(|state| state.mark.clone());
    let had = input.state.as_ref().map(|state| state.digest.as_str());
    let said = had.and_then(in_log);
    let Some(local) = &input.local else {
        // Gone from here: retired as taken back.
        return Ok(match said {
            Some((false, words)) => Compared::Write {
                rows: vec![retire_row(&Retired {
                    at: input.now,
                    why: "deleted".into(),
                    by: None,
                })],
                state: State {
                    digest: in_use(true, words),
                    mark,
                },
                words_at: None,
                look_again: false,
            },
            _ => Compared::Nothing,
        });
    };
    if local.words_stay {
        return Ok(Compared::Nothing);
    }
    let retired = local.retired.is_some();
    let mut speaker = local.speaker;
    let mut out = outgoing(local, speaker);
    let mut words = out_digest(&out);
    let as_said = |words: &str| {
        had.is_some_and(|had| {
            had == in_use(retired, words)
                || (not_taken(had) == Some(words) && said.is_none_or(|(there, _)| there == retired))
        })
    };
    if as_said(&words) {
        return Ok(Compared::Nothing);
    }
    // The same words, in this end's own older form of a digest.
    let older = input.legacy_digest.as_deref().and_then(in_log);
    let mut known = said
        .is_some_and(|(_, said)| said == words || older.is_some_and(|(_, older)| older == said));
    let mut words_at = None;
    let mut rows = Vec::new();
    let mut was_retired = said.is_some_and(|(retired, _)| retired);
    let mut look_again = false;
    let mut follow_log = false;
    // The digest of the words her log has, when it would not take these.
    let mut stays_there: Option<String> = None;
    if !known {
        let Some(given) = &input.rows else {
            return Ok(Compared::NeedRows);
        };
        let log = Log::read(&input.here, given)?;
        if !log.alive
            && !given.is_empty()
            && (input.state.is_some()
                || log.may_be_forgotten(local, log.key_of(local, &input.here, input.now).at))
        {
            // Every row of it forgotten, and these may be its words: they are
            // not written back (taking in forgets it here too).
            return Ok(Compared::Nothing);
        }
        if log.guessed(&input.here) {
            // This end's own guess is not said, nor over what a write says.
            speaker = log.said_speaker();
            out.speaker = speaker.map(speaker_word);
        }
        // Beside its words only what no write ever said is said now: her log
        // has the rest, or newer. What may not leave stays here.
        let version = log.version();
        let Beside {
            old,
            evidence,
            refs,
            happened,
        } = log.beside(local);
        // What is said is the whole as this end keeps it, looked at whole:
        // the shortened one only tells whether a write said it.
        let said_now = (
            evidence
                .own
                .as_ref()
                .and_then(|_| evidence_out(local.evidence.as_deref())),
            refs.own.unwrap_or_default(),
            happened.own,
        );
        out.evidence = said_now.0.clone().or(evidence.there);
        out.refs = if said_now.1.is_empty() {
            refs.there.unwrap_or_default()
        } else {
            said_now.1.clone()
        };
        out.happened = said_now.2.clone().or(happened.there);
        words = out_digest(&out);
        // Something here is as an older write says: that is not said again,
        // and the newest is to take its place. Only the state is written for
        // it: its mark goes, and the rows are taken in again at once (that
        // puts the newest here, so this is asked for no more).
        let old = old && version.is_some();
        let nothing = || match had {
            Some(had) if old => Compared::Write {
                rows: Vec::new(),
                state: State {
                    digest: had.to_string(),
                    mark: None,
                },
                words_at: None,
                look_again: true,
            },
            _ => Compared::Nothing,
        };
        if as_said(&words) {
            return Ok(nothing());
        }
        known = said.is_some_and(|(_, said)| said == words);
        let there = version
            .as_ref()
            .map(|version| version.outgoing(log.said_speaker(), version.source.as_deref()));
        if there.as_ref() == Some(&out) {
            // Written already, by another end or before this one kept a state.
            known = true;
        }
        let key = log.key_of(local, &input.here, input.now);
        let at = key.at;
        if !known && log.alive && !log.says(local) && log.may_be_forgotten(local, at) {
            // These may be the words that were forgotten: they are not
            // written again, only whether it is in use.
            words = said.map_or(WORDS_UNKNOWN, |(_, words)| words).to_string();
            if as_said(&words) || (said.is_none() && !retired) {
                return Ok(nothing());
            }
            known = true;
        }
        if old {
            mark = None;
            look_again = true;
        }
        // No state says what this end told her log of whether it is in use,
        // and a row of the log says: that stands, as taking in has it. The
        // state says what is here, so that taking in reads it as the log's.
        if said.is_none() && log.turned {
            follow_log = true;
            mark = None;
            look_again = true;
        }
        if !known {
            // Her log was told it is retired, but has no such row.
            was_retired &= log.turned;
            let (evidence, refs, happened) = said_now;
            rows.push(out_row(
                "memory.write",
                MemoryWrite {
                    at: input.created_at,
                    text: out.text.clone(),
                    kind: out.kind.clone(),
                    replaces: input.replaces.clone(),
                    cues: out.cues.clone(),
                    speaker,
                    source: out.source.clone(),
                    when: out.when.clone(),
                    evidence,
                    refs,
                    happened,
                    words_at: Some(at),
                },
            ));
            if payloads::check(&rows[0].kind, &rows[0].payload).is_err() {
                // Not said. What her log has of it stays, and whether that is
                // in use is said all the same.
                rows.clear();
                stays_there = said
                    .map(|(_, words)| words.to_string())
                    .or_else(|| there.as_ref().map(out_digest));
                if stays_there.is_none() {
                    return Ok(Compared::Skip {
                        state: State {
                            digest: format!("skipped:{words}"),
                            mark,
                        },
                    });
                }
            } else {
                words_at = (local.words_at != Some(at)).then_some(at);
            }
            if stays_there.is_none()
                && version.is_some_and(|there| {
                    key < there.key
                        && !same_words(&local.text, &local.kind, &there.text, &there.kind)
                })
            {
                // Said, and still the log's are the later: every end keeps
                // those, and this one is to look again too.
                mark = None;
                look_again = true;
            }
        }
    }
    match &local.retired {
        _ if follow_log => {}
        // One said retired already is not again when it is written: a write
        // changes nothing of it, and another end may have put it back since.
        Some(gone) if !was_retired => rows.push(retire_row(gone)),
        None if was_retired => {
            rows.push(out_row("memory.restore", MemoryRestore { at: input.now }));
        }
        _ => {}
    }
    let digest = match stays_there {
        None => in_use(retired, &words),
        Some(there) => {
            let digest = format!("skipped:{words}|{}", in_use(retired, &there));
            if rows.is_empty() && !look_again {
                return Ok(Compared::Skip {
                    state: State { digest, mark },
                });
            }
            digest
        }
    };
    Ok(Compared::Write {
        rows,
        state: State { digest, mark },
        words_at,
        look_again,
    })
}

#[cfg(test)]
#[path = "ends_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "ends_sim_tests.rs"]
mod sim;
