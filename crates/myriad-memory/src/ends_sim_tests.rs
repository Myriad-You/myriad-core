//! Three ends, one log and one pen, by chance and by the four ways that went
//! wrong before: whatever the order, every end comes to the same memory, it
//! is the one last changed, and then nothing more is written.
//!
//! Chance here is a fixed sequence ([`Dice`]): a run is the same every time,
//! and a failure names its seed.

use std::collections::{BTreeMap, BTreeSet};

use myriad_persona_sync::{
    EntityVersion, Kind,
    entity::{MemoryAudience, MemoryBody, MemoryVenue},
    merge::{self, MergeInput},
};
use serde_json::{Value, json};

use super::*;

const ENDS: [&str; 3] = ["dev_mac", "site", "v_ipad"];
/// Where the site's clock starts, in milliseconds.
const START: i64 = 1_797_000_000_000;
const MINUTE: i64 = 60_000;

/// A small generator of its own, the same everywhere.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: u64) -> usize {
        (self.next() % n) as usize
    }
    fn one_in(&mut self, n: u64) -> bool {
        self.below(n) == 0
    }
}

/// A row as the log has it.
#[derive(Clone)]
struct Said {
    object: String,
    row: LogRow,
    /// Its body reaches no end but the one that wrote it.
    withheld: bool,
}

/// A change of a memory's words.
#[derive(Clone, Debug)]
struct Edit {
    object: String,
    text: String,
    at: i64,
    node: String,
    /// What it said here before.
    over: Option<String>,
    /// It went into the log, so it is not lost with the end's own copy.
    said: bool,
    /// How long her log was when it was made: its rows come after.
    logged: usize,
}

/// A memory retired or put back in use at an end.
#[derive(Clone, Debug)]
struct Turn {
    retired: bool,
    at: i64,
    /// Its own row says it, or what it had taken in said the same already.
    said: bool,
}

#[derive(Default)]
struct End {
    node: &'static str,
    /// How far its raw clock is off.
    off: i64,
    /// It has no anchor to correct its clock by: what it stamps is off too.
    loose: bool,
    memories: BTreeMap<String, Local>,
    states: BTreeMap<String, State>,
    /// Memories whose speaker it only guessed.
    guessed: BTreeSet<String>,
    /// The rows that reached it, and whether their body did.
    held: BTreeMap<usize, bool>,
    /// Memories it forgot, itself or by taking that in.
    forgot_here: BTreeSet<String>,
    /// Memories it let go of (taken back, cleared away).
    let_go: BTreeSet<String>,
    /// What its ledger of her log says is forgotten: whole memories, every
    /// row of them there is or will be, and single rows.
    forgot: BTreeSet<String>,
    forgot_rows: BTreeSet<usize>,
    /// Rows it wrote itself of a memory on its ledger: whole here until the
    /// ledger is gone over again, stubs everywhere else.
    since: BTreeSet<usize>,
}

impl End {
    fn clock(&self, now: i64) -> i64 {
        if self.loose { now + self.off } else { now }
    }

    /// Its ledger hears of a memory forgotten; as it grows, what it takes
    /// away goes.
    fn hears(&mut self, object: &str) {
        if self.forgot.insert(object.into()) {
            self.since.clear();
        }
    }

    fn hears_row(&mut self, index: usize) {
        if self.forgot_rows.insert(index) {
            self.since.clear();
        }
    }
}

struct World {
    seed: u64,
    /// What happened, to say when something went wrong.
    trace: Vec<String>,
    dice: Dice,
    now: i64,
    ends: Vec<End>,
    log: Vec<Said>,
    pen: usize,
    edits: Vec<Edit>,
    /// Memories forgotten whole, with the end that forgot each first: only
    /// that one makes it again.
    forgets: BTreeSet<String>,
    forgetter: BTreeMap<String, usize>,
    /// Rows forgotten alone.
    forgotten_rows: BTreeSet<usize>,
    /// One forget in so many is of one write only.
    partial: Option<u64>,
    /// An end that forgot one may make it again under its id.
    reborn: bool,
    /// What such an end made since.
    remade: BTreeSet<String>,
    /// What an end last changed beside the words of a memory it keeps: the
    /// memory, the end, and which of the things.
    beside: BTreeMap<(String, usize, &'static str), Value>,
    /// Whether an end last retired a memory it keeps or put it back.
    turns: BTreeMap<(String, usize), Turn>,
    /// One change in so many does not keep when its words changed, as on an
    /// older end.
    legacy: Option<u64>,
    /// Memories one end's write of was withheld, with that end.
    withheld: BTreeSet<(String, usize)>,
    /// One write in so many goes without `wordsAt`, as an older end's.
    old: Option<u64>,
    /// One write in so many has its body withheld.
    kept_back: Option<u64>,
    /// How many texts there have been.
    texts: usize,
    /// How many comparisons asked to take in again at once.
    looked_again: usize,
    /// Whole merges: (into, from).
    merged: Vec<(&'static str, &'static str)>,
    /// Whether a memory's end result can still be told from `edits`.
    told: bool,
}

impl World {
    fn new(seed: u64) -> Self {
        Self {
            seed,
            trace: Vec::new(),
            dice: Dice(seed),
            now: START,
            ends: ENDS
                .iter()
                .map(|node| End {
                    node,
                    ..End::default()
                })
                .collect(),
            log: Vec::new(),
            pen: 1,
            edits: Vec::new(),
            forgets: BTreeSet::new(),
            forgetter: BTreeMap::new(),
            forgotten_rows: BTreeSet::new(),
            partial: None,
            reborn: false,
            remade: BTreeSet::new(),
            beside: BTreeMap::new(),
            turns: BTreeMap::new(),
            legacy: None,
            withheld: BTreeSet::new(),
            old: None,
            kept_back: None,
            texts: 0,
            looked_again: 0,
            merged: Vec::new(),
            told: true,
        }
    }

    fn tick(&mut self) {
        self.now += 1 + self.dice.below(MINUTE as u64) as i64;
    }

    /// Changes the words of `object` at `end`, or makes it.
    fn edit(&mut self, end: usize, object: &str) {
        self.tick();
        self.texts += 1;
        // Now and then back to words it had before (not the ones it has).
        let now_says = self.ends[end]
            .memories
            .get(object)
            .map(|memory| memory.text.clone());
        let used: Vec<String> = self
            .edits
            .iter()
            .filter(|edit| edit.object == object && Some(&edit.text) != now_says.as_ref())
            .map(|edit| edit.text.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let text = if !used.is_empty() && self.dice.one_in(5) {
            used[self.dice.below(used.len() as u64)].clone()
        } else {
            format!("第 {} 版", self.texts)
        };
        // One moment after the words it changes at least: whoever changed
        // those, and by whatever clock, this comes after.
        let before = self.ends[end]
            .memories
            .get(object)
            .and_then(|memory| memory.words_at);
        let over = self.ends[end]
            .memories
            .get(object)
            .map(|memory| memory.text.clone());
        let stamp = self.ends[end]
            .clock(self.now)
            .max(before.map_or(i64::MIN, |before| before + 1));
        let touched = self.now + self.ends[end].off;
        let node = self.ends[end].node;
        let speaker =
            [None, Some(MemorySpeaker::Her), Some(MemorySpeaker::Partner)][self.dice.below(3)];
        if !self.ends[end].memories.contains_key(object) {
            self.ends[end].guessed.remove(object);
        }
        self.ends[end]
            .memories
            .entry(object.into())
            .or_insert_with(|| Local {
                speaker,
                source: Some(format!("word_of_{node}")),
                ..blank()
            });
        self.trace
            .push(format!("{node} edits {object} to {text} at {stamp}"));
        let memory = self.ends[end].memories.get_mut(object).expect("just made");
        memory.text = text.clone();
        memory.cues = vec![format!("找 {text}")];
        memory.words_at = Some(stamp);
        memory.changed_at = touched;
        if self.legacy.is_some_and(|n| self.dice.one_in(n)) {
            memory.words_at = None;
            self.told = false;
        }
        if self.forgets.contains(object) && self.forgetter.get(object) == Some(&end) {
            self.remade.insert(text.clone());
        }
        self.edits.push(Edit {
            object: object.into(),
            text,
            at: stamp,
            node: node.into(),
            over,
            said: false,
            logged: self.log.len(),
        });
    }

    /// Retires `object` at `end`, or puts it back in use; nothing when it is
    /// that already.
    fn turn(&mut self, end: usize, object: &str, why: Option<&str>) {
        let was = self.ends[end]
            .memories
            .get(object)
            .map(|memory| memory.retired.is_some());
        if was.is_none() || was == Some(why.is_some()) {
            return;
        }
        // One taken over names what took its place.
        let by = (why == Some("superseded")).then(|| format!("memory:m{}", self.dice.below(4)));
        self.touch(end, object, |memory, now, _| {
            memory.retired = why.map(|why| Retired {
                at: now,
                why: why.into(),
                by,
            });
        });
        // Back to what her log was last told (in use, when nothing was) there
        // is nothing to say.
        let told = self.ends[end]
            .states
            .get(object)
            .and_then(|state| in_log(&state.digest))
            .is_some_and(|(retired, _)| retired);
        self.turns.insert(
            (object.into(), end),
            Turn {
                retired: why.is_some(),
                at: self.now,
                said: told == why.is_some(),
            },
        );
    }

    fn touch(&mut self, end: usize, object: &str, how: impl FnOnce(&mut Local, i64, usize)) {
        self.tick();
        self.texts += 1;
        let (now, n) = (self.now, self.texts);
        let touched = now + self.ends[end].off;
        let node = self.ends[end].node;
        if let Some(memory) = self.ends[end].memories.get_mut(object) {
            how(memory, now, n);
            memory.changed_at = touched;
            self.trace.push(format!(
                "{node} touches {object}: retired {:?} evidence {:?} when {:?}",
                memory.retired, memory.evidence, memory.when
            ));
        }
    }

    /// Changes one thing beside the words of `object` at `end`: sometimes
    /// back to what a write said before.
    fn beside(&mut self, end: usize, object: &str, field: &'static str) {
        let mut value = Value::Null;
        let before: Vec<Value> = self
            .log
            .iter()
            .filter(|said| said.object == object && !said.withheld)
            .filter_map(|said| said.row.body.as_ref())
            .filter(|body| body.get(field).is_some())
            .cloned()
            .collect();
        if !before.is_empty() && self.dice.one_in(3) {
            let was = before[self.dice.below(before.len() as u64)].clone();
            self.touch(end, object, |memory, _, _| {
                if field == "evidence" {
                    memory.evidence = was["evidence"].as_str().map(str::to_string);
                } else {
                    memory.refs = serde_json::from_value(was["refs"].clone()).unwrap();
                    if let Some(happened) = was.get("happened") {
                        memory.happened = serde_json::from_value(happened.clone()).unwrap();
                    }
                }
            });
            // A change of its own not said yet is no longer there to say.
            self.beside.remove(&(object.to_string(), end, field));
            return;
        }
        self.touch(end, object, |memory, _, n| {
            if field == "evidence" {
                memory.evidence = Some(format!("依据 {n}"));
                value = json!(memory.evidence);
            } else {
                memory.refs = vec![format!("message:{n}")];
                memory.happened = Some(Happened {
                    from: format!("{}-{:02}", 2000 + n / 12, n % 12 + 1),
                    to: None,
                    about: false,
                });
                value = json!(memory.refs);
            }
        });
        if !value.is_null() {
            self.beside.insert((object.into(), end, field), value);
        }
    }

    fn beside_goes(&mut self, end: usize, object: &str) {
        self.beside
            .retain(|(one, at, _), _| one != object || *at != end);
        self.turns.remove(&(object.to_string(), end));
    }

    /// Lets go of this end's copy; a change of its words never said goes
    /// with it.
    fn drop_here(&mut self, end: usize, object: &str) {
        self.trace
            .push(format!("{} lets go of {object}", self.ends[end].node));
        self.ends[end].memories.remove(object);
        self.ends[end].let_go.insert(object.into());
        self.beside_goes(end, object);
        let node = self.ends[end].node;
        self.edits
            .retain(|edit| edit.said || edit.object != object || edit.node != node);
    }

    /// The rows of `object` that reached `end`, as that end has them.
    fn rows(&self, end: usize, object: &str) -> Vec<LogRow> {
        self.ends[end]
            .held
            .iter()
            .filter(|(index, _)| self.log[**index].object == object)
            .map(|(index, bodied)| {
                let mut row = self.log[*index].row.clone();
                let here = &self.ends[end];
                row.forgotten = here.forgot_rows.contains(index)
                    || (here.forgot.contains(object) && !here.since.contains(index));
                if row.forgotten || !bodied {
                    row.body = None;
                }
                row
            })
            .collect()
    }

    /// What the end with the pen writes of all it keeps. How many rows.
    fn compare(&mut self) -> usize {
        let end = self.pen;
        self.tick();
        let mut objects: BTreeSet<String> = self.ends[end].memories.keys().cloned().collect();
        objects.extend(self.ends[end].states.keys().cloned());
        let mut wrote = 0;
        for object in objects {
            let mut asked = Compare {
                here: self.ends[end].node.into(),
                local: self.ends[end].memories.get(&object).cloned(),
                state: self.ends[end].states.get(&object).cloned(),
                rows: None,
                replaces: Vec::new(),
                created_at: START,
                now: self.ends[end].clock(self.now),
                legacy_digest: None,
            };
            let mut answer = compare(asked.clone()).unwrap();
            if answer == Compared::NeedRows {
                let rows = self.rows(end, &object);
                let turned = rows
                    .iter()
                    .any(|row| !row.forgotten && row.kind != "memory.write");
                let unknown = asked
                    .state
                    .as_ref()
                    .is_none_or(|state| in_log(&state.digest).is_none());
                asked.rows = Some(rows);
                answer = compare(asked).unwrap();
                if turned && unknown {
                    // It keeps no state of it, and a row says: as the log,
                    // and nothing of it is said from here.
                    if let Compared::Write { rows, .. } = &answer {
                        assert!(
                            rows.iter().all(|row| row.kind == "memory.write"),
                            "seed {}: {object} at {} said against the log: {rows:?}",
                            self.seed,
                            self.ends[end].node
                        );
                    }
                    if let Some(turn) = self.turns.get_mut(&(object.clone(), end)) {
                        turn.said = true;
                    }
                }
            }
            match answer {
                Compared::Nothing => {}
                Compared::NeedRows => panic!("asked for rows twice"),
                Compared::Skip { .. } => panic!("everything here can be written"),
                Compared::Write {
                    rows,
                    state,
                    words_at,
                    look_again,
                } => {
                    self.trace.push(format!(
                        "{} writes {object}: {}",
                        self.ends[end].node,
                        serde_json::to_string(&rows).unwrap()
                    ));
                    for row in rows {
                        self.append(end, &object, row);
                        wrote += 1;
                    }
                    self.ends[end].states.insert(object.clone(), state);
                    if let Some(at) = words_at {
                        self.ends[end].memories.get_mut(&object).unwrap().words_at = Some(at);
                    }
                    if look_again {
                        self.looked_again += 1;
                        // As a host does: taken in at once, not with the
                        // next batch.
                        self.take_one(end, &object);
                    }
                }
            }
        }
        wrote
    }

    fn append(&mut self, end: usize, object: &str, row: OutRow) {
        self.now += 1;
        let node = self.ends[end].node;
        let index = self.log.len();
        let mut payload = row.payload;
        let mut withheld = false;
        if row.kind == "memory.write" {
            // With the first write forgotten alone, nothing here tells that
            // it did not say (a limit).
            let told_by_none = self.forgotten_rows.iter().any(|index| {
                self.log[*index].object == object && self.ends[end].forgot_rows.contains(index)
            });
            assert!(
                payload.get("speaker").is_none()
                    || !self.ends[end].guessed.contains(object)
                    || told_by_none,
                "seed {}: a guess of {node}'s went out, {object}, row {index}",
                self.seed
            );
            if self.old.is_some_and(|n| self.dice.one_in(n)) {
                payload.as_object_mut().unwrap().remove("wordsAt");
                self.told = false;
            }
            withheld = self.kept_back.is_some_and(|n| self.dice.one_in(n));
            if withheld {
                self.withheld.insert((object.into(), end));
            }
            for edit in &mut self.edits {
                if edit.object == object && payload["text"] == json!(edit.text) {
                    edit.said = true;
                }
            }
        } else if let Some(turn) = self.turns.get_mut(&(object.to_string(), end)) {
            turn.said |= turn.retired == (row.kind == "memory.retire");
        }
        self.log.push(Said {
            object: object.into(),
            row: LogRow {
                id: format!("r{index}"),
                hlc: format!("{:015}-000000-{node}", self.now),
                origin: node.into(),
                dseq: Some(index as u64),
                kind: row.kind,
                forgotten: false,
                body: Some(payload),
            },
            withheld,
        });
        self.ends[end].held.insert(index, true);
        if self.ends[end].forgot.contains(object) {
            self.ends[end].since.insert(index);
        }
    }

    /// Brings `end` some of what it has not (all of it with `all`), bodies
    /// or not.
    fn deliver(&mut self, end: usize, all: bool) {
        for index in 0..self.log.len() {
            let withheld = self.log[index].withheld;
            let had = self.ends[end].held.get(&index).copied();
            if had == Some(true) || (had == Some(false) && withheld) {
                continue;
            }
            if !all && self.dice.one_in(2) {
                continue;
            }
            let bodied = !withheld && (all || !self.dice.one_in(4));
            self.ends[end].held.insert(index, bodied);
            if !all {
                self.trace.push(format!(
                    "{} gets r{index} bodied {bodied}",
                    self.ends[end].node
                ));
            }
        }
        for object in self.forgets.clone() {
            if all || self.dice.one_in(2) {
                self.ends[end].hears(&object);
            }
        }
        for index in self.forgotten_rows.clone() {
            if (all || self.dice.one_in(2)) && self.another_whole(end, index) {
                self.ends[end].hears_row(index);
            }
        }
    }

    /// `end` takes in what reached it, as a host does: only what [`seen`]
    /// says is new. How many memories changed.
    fn take(&mut self, end: usize) -> usize {
        let objects: BTreeSet<String> = self.ends[end]
            .held
            .keys()
            .map(|index| self.log[*index].object.clone())
            .collect();
        let mut changed = 0;
        for object in objects {
            changed += usize::from(self.take_one(end, &object));
        }
        changed
    }

    fn take_one(&mut self, end: usize, object: &str) -> bool {
        let rows = self.rows(end, object);
        let here = &self.ends[end];
        let local = here.memories.get(object).cloned();
        let state = here.states.get(object).cloned();
        let looked = seen(SeenIn {
            here: here.node.into(),
            rows: rows
                .iter()
                .map(|row| SeenRow {
                    id: row.id.clone(),
                    origin: row.origin.clone(),
                    kind: row.kind.clone(),
                    forgotten: row.forgotten,
                    bodied: row.body.is_some(),
                })
                .collect(),
        });
        let turned = rows
            .iter()
            .filter(|row| !row.forgotten && row.kind != "memory.write")
            .max_by(|a, b| a.hlc.cmp(&b.hlc))
            .map(|row| row.kind == "memory.retire");
        let told = state
            .as_ref()
            .is_some_and(|state| in_log(&state.digest).is_some());
        let mark = state.as_ref().and_then(|state| state.mark.clone());
        let nothing_new = local.is_some()
            && mark.is_some_and(|mark| mark.split('|').nth(1) == Some(looked.as_str()))
            && rows.iter().any(|row| !row.forgotten);
        let asked = TakeIn {
            here: here.node.into(),
            rows,
            local: local.clone(),
            state,
            follows: end != self.pen,
            forgotten_here: here.forgot_here.contains(object),
            // The site and the iPad know each other's words for it, the Mac
            // only its own.
            sources: if end == 0 {
                Vec::new()
            } else {
                vec!["word_of_site".into(), "word_of_v_ipad".into()]
            },
            now: here.clock(self.now),
        };
        if nothing_new {
            // Nothing has to be read: what the rules would say cannot change
            // what is kept, unless something was changed here since.
            return false;
        }
        if let (Some(turned), Some(turn)) = (turned, self.turns.get_mut(&(object.to_string(), end)))
        {
            // What it is there already is not said again; and one this end
            // keeps no state of goes by the log, where a row says.
            turn.said |= turn.retired == turned || !told;
        }
        let answer = take_in(asked).unwrap();
        self.trace.push(format!(
            "{} takes {object}: {}",
            self.ends[end].node,
            serde_json::to_string(&answer).unwrap()
        ));
        let here = &mut self.ends[end];
        match answer {
            Taken::Nothing => return false,
            Taken::Mark { state, words_at } => {
                here.states.insert(object.into(), state);
                if let (Some(at), Some(memory)) = (words_at, here.memories.get_mut(object)) {
                    memory.words_at = Some(at);
                }
                return false;
            }
            Taken::Forget => {
                here.states.remove(object);
                here.memories.remove(object);
                here.forgot_here.insert(object.into());
                self.beside_goes(end, object);
            }
            Taken::Keep {
                memory,
                new,
                speaker,
                source,
                origin,
                state,
                ..
            } => {
                assert_eq!(new, local.is_none());
                let mut kept = local.unwrap_or_else(blank);
                if new {
                    kept.source = source;
                    // The site takes one another end wrote first and that
                    // does not say for the person's; one it wrote itself
                    // first is no guess, and it keeps that it does not know.
                    let guess = end == 1 && origin.as_deref() != Some(here.node);
                    kept.speaker = speaker.or(guess.then_some(MemorySpeaker::Partner));
                    here.guessed.remove(object);
                    if guess && speaker.is_none() {
                        here.guessed.insert(object.into());
                    }
                } else if speaker.is_some() {
                    kept.speaker = speaker;
                    here.guessed.remove(object);
                }
                here.memories.insert(
                    object.into(),
                    Local {
                        text: memory.text,
                        kind: memory.kind,
                        cues: memory.cues,
                        when: memory.when,
                        evidence: memory.evidence,
                        refs: memory.refs,
                        happened: memory.happened,
                        retired: memory.retired,
                        words_at: Some(memory.words_at),
                        ..kept
                    },
                );
                here.states.insert(object.into(), state);
            }
        }
        true
    }

    /// `other`'s memories merged whole into `host`'s, as when she comes home.
    fn merge(&mut self, host: usize, other: usize) {
        self.tick();
        self.trace
            .push(format!("{} merges {}", ENDS[host], ENDS[other]));
        self.merged.push((ENDS[host], ENDS[other]));
        let side = |end: &End| -> Vec<EntityVersion> {
            let mut out = vec![her()];
            out.extend(end.memories.iter().map(|(id, memory)| {
                let retired = memory.retired.clone();
                let body = MemoryBody {
                    kind: memory.kind.clone(),
                    content: memory.text.clone(),
                    evidence: memory.evidence.clone(),
                    speaker: "user".into(),
                    source: "chat".into(),
                    audience: MemoryAudience {
                        venue: MemoryVenue::Private,
                        members: vec!["owner".into()],
                    },
                    concepts: memory
                        .cues
                        .iter()
                        .map(|cue| myriad_persona_sync::entity::Concept {
                            name: cue.clone(),
                            aliases: Vec::new(),
                        })
                        .collect(),
                    importance: 0.5,
                    valid_from: 1,
                    created_at: 1,
                    invalid_at: retired.as_ref().map(|gone| gone.at * 1000),
                    invalid_reason: retired.as_ref().map(|gone| gone.why.clone()),
                    superseded_by: retired
                        .as_ref()
                        .and_then(|gone| gone.by.as_deref())
                        .map(|by| by.trim_start_matches("memory:").to_string()),
                    when: memory.when.clone(),
                    happened: memory.happened.clone(),
                    refs: memory.refs.clone(),
                    words_at: memory.words_at.map(|at| at * 1000),
                };
                EntityVersion::new(
                    Kind::Memory,
                    id,
                    Rev::new(memory.changed_at as u64, 0, end.node).unwrap(),
                    end.node,
                    if retired.is_some() {
                        myriad_persona_sync::State::Retired
                    } else {
                        myriad_persona_sync::State::Live
                    },
                    &body,
                )
                .unwrap()
            }));
            out
        };
        let plan = merge::plan(MergeInput {
            host: side(&self.ends[host]),
            other: side(&self.ends[other]),
            subject: None,
            same_lineage: true,
            rev: Rev::new(self.now as u64, 0, ENDS[host]).unwrap(),
            other_end: "local".into(),
            other_end_on_host: None,
            host_end: "site".into(),
            other_device: None,
        })
        .unwrap();
        for entity in plan.entities {
            if entity.kind != Kind::Memory || self.ends[host].forgot_here.contains(&entity.id) {
                continue;
            }
            let body: MemoryBody = entity.body_as().unwrap();
            // Kept here too now: it does not go with the other's copy.
            let host_node = self.ends[host].node;
            for edit in &mut self.edits {
                if edit.object == entity.id && edit.text == body.content && edit.node != host_node {
                    edit.said = true;
                }
            }
            // Read against the whole log again: a copy that comes may be
            // without what this end's own rows say.
            if let Some(state) = self.ends[host].states.get_mut(&entity.id) {
                state.mark = None;
            }
            let object = entity.id;
            let here = self.ends[host]
                .memories
                .entry(object.clone())
                .or_insert_with(blank);
            here.text = body.content;
            here.kind = body.kind;
            here.cues = body.concepts.into_iter().map(|one| one.name).collect();
            here.when = body.when;
            here.evidence = body.evidence;
            here.refs = body.refs;
            here.happened = body.happened;
            here.retired = body.invalid_at.map(|at| Retired {
                at: at / 1000,
                why: body.invalid_reason.unwrap_or_default(),
                by: body.superseded_by.clone().map(|by| format!("memory:{by}")),
            });
            here.words_at = body.words_at.map(|at| at / 1000);
            here.changed_at = entity.rev.wall_ms as i64;
            let retired = here.retired.is_some();
            // What the merge decided takes the place of what this end did.
            self.turns.retain(|(one, end), turn| {
                (one, *end) != (&object, host) || turn.retired == retired
            });
        }
    }

    /// One write of `object` forgotten, when another of its writes is left:
    /// its words go where no write left says them.
    fn forget_one(&mut self, end: usize, object: &str) {
        let writes: Vec<usize> = (0..self.log.len())
            .filter(|index| {
                let said = &self.log[*index];
                said.object == object
                    && said.row.kind == "memory.write"
                    && !said.withheld
                    && !self.forgotten_rows.contains(index)
            })
            .collect();
        if writes.len() < 2 {
            return;
        }
        let index = writes[self.dice.below(writes.len() as u64)];
        if !self.another_whole(end, index) {
            return;
        }
        self.trace.push(format!(
            "{} forgets r{index} of {object}",
            self.ends[end].node
        ));
        self.forgotten_rows.insert(index);
        self.ends[end].hears_row(index);
    }

    /// Whether `end` holds a write of the memory of row `index` other than
    /// it, whole: no host forgets a memory's row on its own, so one that
    /// would leave an end none reads there as the memory forgotten.
    fn another_whole(&self, end: usize, index: usize) -> bool {
        let object = &self.log[index].object;
        let here = &self.ends[end];
        here.held.iter().any(|(other, bodied)| {
            *other != index
                && *bodied
                && self.log[*other].object == *object
                && self.log[*other].row.kind == "memory.write"
                && !here.forgot_rows.contains(other)
        })
    }

    /// Memories as an older end kept them: written without when their words
    /// changed, kept without it everywhere, and touched since.
    fn old_start(&mut self) {
        let old = self.old.replace(1);
        for object in ["m0", "m1"] {
            self.edit(1, object);
        }
        self.pen = 1;
        self.compare();
        self.old = old;
        for end in 0..self.ends.len() {
            self.deliver(end, true);
            self.take(end);
        }
        for end in 0..self.ends.len() {
            for object in ["m0", "m1"] {
                self.tick();
                let touched = self.now + self.ends[end].off;
                let memory = self.ends[end].memories.get_mut(object).unwrap();
                memory.words_at = None;
                memory.changed_at = touched;
                if self.dice.one_in(2) {
                    // Nor what it was last in step by.
                    self.ends[end].states.remove(object);
                }
            }
        }
        self.told = false;
        self.trace.push("kept as older ends kept them".into());
    }

    /// One thing that happens.
    fn step(&mut self) {
        let end = self.dice.below(3);
        let object = format!("m{}", self.dice.below(4));
        let here = self.ends[end].memories.get(&object).cloned();
        match self.dice.below(20) {
            0..=2 => {
                // One another end made is not made again here under its id;
                // one forgotten may be, by an end that forgot it.
                let made = self.edits.iter().any(|edit| edit.object == object);
                if here.is_some()
                    || !made
                    || (self.reborn && self.forgetter.get(&object) == Some(&end))
                {
                    self.edit(end, &object);
                }
            }
            3 => {
                let why = ["faded", "deleted", "superseded"][self.dice.below(3)];
                self.turn(end, &object, Some(why));
            }
            4 => self.turn(end, &object, None),
            5 => self.beside(end, &object, "evidence"),
            6 => self.touch(end, &object, |memory, _, n| {
                memory.when = myriad_merope::cues::merge(&memory.when, &[format!("说起 {n} 时")]);
            }),
            7 => self.beside(end, &object, "refs"),
            // Taken back where she lives.
            8 if end == self.pen && here.is_some() => self.drop_here(end, &object),
            // Cleared away after its time, wherever.
            9 if here.as_ref().is_some_and(|here| {
                here.retired
                    .as_ref()
                    .is_some_and(|gone| gone.why == "faded")
            }) =>
            {
                self.drop_here(end, &object);
            }
            10 if self.partial.is_some_and(|n| self.dice.one_in(n)) => {
                self.forget_one(end, &object);
            }
            // Only what it knows of; where one may be made again, once.
            10 if self.dice.one_in(6)
                && !(self.reborn && self.forgets.contains(&object))
                && (here.is_some() || !self.rows(end, &object).is_empty()) =>
            {
                self.trace
                    .push(format!("{} forgets {object}", self.ends[end].node));
                self.forgets.insert(object.clone());
                self.forgetter.entry(object.clone()).or_insert(end);
                let here = &mut self.ends[end];
                here.hears(&object);
                here.forgot_here.insert(object.clone());
                here.memories.remove(&object);
                here.states.remove(&object);
                self.beside_goes(end, &object);
            }
            11 => {
                self.pen = self.dice.below(3);
                self.trace.push(format!("pen to {}", ENDS[self.pen]));
            }
            // Whether or not it took in first what reached it.
            12 | 13 => {
                if self.dice.one_in(2) {
                    self.take(self.pen);
                }
                self.compare();
            }
            14..=16 => self.deliver(end, false),
            _ => {
                self.take(end);
            }
        }
    }

    /// Everything reaches everyone and each has the pen in turn, until a
    /// whole round writes nothing. How many rounds wrote. Each round starts
    /// with everything taken in: what an end takes can give it something to
    /// say (words changed back to what it last said, and others written
    /// since), so a round that writes nothing is one asked after that.
    fn settle(&mut self) -> usize {
        for round in 0..12 {
            for end in 0..self.ends.len() {
                self.take(end);
            }
            let mut wrote = 0;
            for pen in 0..self.ends.len() {
                self.pen = pen;
                wrote += self.compare();
                for end in 0..self.ends.len() {
                    self.deliver(end, true);
                }
                for end in 0..self.ends.len() {
                    if self.dice.one_in(2) {
                        self.take(end);
                    }
                }
            }
            for end in 0..self.ends.len() {
                self.take(end);
            }
            self.trace
                .push(format!("settle round {round}: {wrote} written"));
            if wrote == 0 {
                return round;
            }
        }
        panic!("it never settles")
    }

    /// Every end has come to the same, and it is what it should be.
    fn check(&mut self, what: &str) {
        let rounds = self.settle();
        assert!(rounds <= 4, "{what}: {rounds} rounds");
        self.trace.push("ledger read over again".into());
        // Her ledger gone over again: what an end wrote of one it heard was
        // forgotten goes too, but what one made again after its own forget.
        for end in 0..self.ends.len() {
            let (log, forgetter, reborn) = (&self.log, &self.forgetter, self.reborn);
            let here = &mut self.ends[end];
            here.since
                .retain(|index| reborn && forgetter.get(&log[*index].object) == Some(&end));
            self.take(end);
        }
        let rows = self.log.len();
        self.trace.push("asked once more: nothing to write".into());
        self.looked_again = 0;
        for pen in 0..self.ends.len() {
            self.pen = pen;
            assert_eq!(self.compare(), 0, "{what}: more to write");
        }
        assert_eq!(self.looked_again, 0, "{what}: still asks to look again");
        assert_eq!(self.log.len(), rows);
        let objects: BTreeSet<String> = self.log.iter().map(|said| said.object.clone()).collect();
        for object in &objects {
            let what = format!("{what}, {object}");
            for end in 0..self.ends.len() {
                // Read whole, with nothing new, it is nothing to do.
                let here = &self.ends[end];
                let again = take_in(TakeIn {
                    here: here.node.into(),
                    rows: self.rows(end, object),
                    local: here.memories.get(object).cloned(),
                    state: here.states.get(object).cloned(),
                    follows: true,
                    forgotten_here: here.forgot_here.contains(object),
                    sources: Vec::new(),
                    now: here.clock(self.now),
                })
                .unwrap();
                // What it would keep otherwise, when that is all it says.
                let other = match (&again, here.memories.get(object)) {
                    (
                        Taken::Keep {
                            memory,
                            new: false,
                            words_from: Side::Here,
                            words_changed: false,
                            drop_derived: false,
                            speaker: None,
                            ..
                        },
                        Some(local),
                    ) => Some(others(memory, local)),
                    _ => None,
                };
                // Its own write that said no moment of its words, or a later
                // one than its row's clock, is no other end's news. And
                // retired here and in the log, for another reason this end
                // never said: still retired was all it said (a limit).
                let known = other.is_some_and(|other| {
                    !other.is_empty()
                        && other.iter().all(|field| match *field {
                            "words_at" => !self.told,
                            "why" => true,
                            _ => false,
                        })
                });
                // Kept without when its words changed: given, to keep.
                let filled = matches!(
                    &again,
                    Taken::Mark { state, words_at: Some(_) }
                        if here.states.get(object) == Some(state)
                            && here.memories.get(object).is_some_and(|kept| kept.words_at.is_none())
                );
                assert!(
                    again == Taken::Nothing || known || filled,
                    "{what} at {}: {again:?}",
                    here.node
                );
            }
            if self.forgets.contains(object) {
                // Gone from every end. Where it may be made again under its
                // id (what comes of that is not settled yet: a limit), that
                // end alone may keep it, and none of the words forgotten.
                for end in 0..self.ends.len() {
                    let here = &self.ends[end];
                    let maker = self.reborn && self.forgetter.get(object) == Some(&end);
                    if let Some(memory) = here.memories.get(object) {
                        assert!(
                            maker && self.remade.contains(&memory.text),
                            "{what} at {}: forgotten, and still kept",
                            here.node
                        );
                    }
                    for row in self.rows(end, object) {
                        let Some(body) = row.body.filter(|_| row.kind == "memory.write") else {
                            continue;
                        };
                        let text = body["text"].as_str().unwrap();
                        assert!(
                            maker && self.remade.contains(text),
                            "{what} at {}: forgotten, and still in the log",
                            here.node
                        );
                    }
                }
                continue;
            }
            // In use or not: the log's last word, and every end that keeps it
            // says so; one that keeps none has let it go, which was said.
            let alive = |(index, said): &(usize, &Said)| {
                said.object == *object && !self.forgotten_rows.contains(index)
            };
            let last = self
                .log
                .iter()
                .enumerate()
                .filter(alive)
                .map(|(_, said)| said)
                .filter(|said| said.row.kind != "memory.write")
                .max_by(|a, b| a.row.hlc.cmp(&b.row.hlc))
                .is_some_and(|said| said.row.kind == "memory.retire");
            let carried = self
                .log
                .iter()
                .enumerate()
                .filter(alive)
                .any(|(_, said)| said.row.kind == "memory.write" && !said.withheld);
            for end in &self.ends {
                let Some(memory) = end.memories.get(object) else {
                    // Retired or not, every end has it but one that let it
                    // go, and one that no words of it ever reached.
                    assert!(
                        end.let_go.contains(object) || !carried,
                        "{what}: gone from {}",
                        end.node
                    );
                    continue;
                };
                assert_eq!(memory.retired.is_some(), last, "{what} at {}", end.node);
            }
            // What took its place: one name everywhere it is kept retired, or
            // none on an end the log never named one to. An end that put it
            // back and retired it again between two comparisons, not said (a
            // new reason or name alone is not), keeps its own: a retire the
            // log never had.
            let said_ats: BTreeSet<i64> = self
                .log
                .iter()
                .enumerate()
                .filter(alive)
                .filter(|(_, said)| said.row.kind == "memory.retire")
                .filter_map(|(_, said)| said.row.body.as_ref()?["at"].as_i64())
                .collect();
            let names: BTreeSet<Option<String>> = self
                .ends
                .iter()
                .filter_map(|end| end.memories.get(object)?.retired.as_ref())
                .filter(|gone| said_ats.contains(&gone.at))
                .map(|gone| gone.by.clone())
                .collect();
            let named_in_log = self.log.iter().enumerate().filter(alive).any(|(_, said)| {
                said.row.kind == "memory.retire"
                    && said
                        .row
                        .body
                        .as_ref()
                        .is_some_and(|body| body.get("by").is_some())
            });
            assert!(
                names.is_empty()
                    || (names.iter().flatten().count() <= 1 && (names.len() == 1 || !named_in_log)),
                "{what}: named as taken over by {names:?}"
            );
            // Every retire and every restore was said, or a later one was.
            for ((one, end), turn) in &self.turns {
                assert!(
                    one != object
                        || turn.said
                        || self
                            .log
                            .iter()
                            .enumerate()
                            .filter(alive)
                            .any(|(_, said)| said.row.kind != "memory.write"
                                && said.row.hlc > format!("{:015}", turn.at)),
                    "{what}: {turn:?} at {} was never said",
                    self.ends[*end].node
                );
            }
            // What it says. An end whose own words the log would not carry
            // keeps them: no other has them.
            let same: Vec<(&str, &Local)> = self
                .ends
                .iter()
                .enumerate()
                .filter(|(end, _)| !self.withheld.contains(&(object.clone(), *end)))
                .filter_map(|(_, end)| Some((end.node, end.memories.get(object)?)))
                .collect();
            let told = self.told;
            let says = |memory: &Local| {
                (
                    memory.text.clone(),
                    memory.kind.clone(),
                    memory.cues.clone(),
                    memory.when.clone(),
                    memory.evidence.clone(),
                    memory.refs.clone(),
                    memory.happened.clone(),
                )
            };
            for pair in same.windows(2) {
                assert_eq!(
                    says(pair[0].1),
                    says(pair[1].1),
                    "{what}: {} and {}",
                    pair[0].0,
                    pair[1].0
                );
            }
            // When its words changed: as the version that stands in her log
            // has it, or later where this end itself (or one merged into it
            // whole) changed them to these same words then (said when other
            // words would stand over them).
            // As its row's clock says where that one did not: the end that
            // wrote it still has its own.
            if told && let Some((_, first)) = same.first() {
                let stands = self
                    .log
                    .iter()
                    .enumerate()
                    .filter(alive)
                    .filter(|(_, said)| said.row.kind == "memory.write" && !said.withheld)
                    .filter_map(|(_, said)| {
                        let body = said.row.body.as_ref()?;
                        let clock: i64 = said.row.hlc[..15].parse().ok()?;
                        (body["text"] == json!(first.text))
                            .then(|| body["wordsAt"].as_i64().unwrap_or(clock).min(clock))
                    })
                    .max();
                let none = same.iter().all(|(_, memory)| memory.words_at.is_none());
                for (node, memory) in &same {
                    // This end's own, or one merged in whole from an end
                    // that had it.
                    let mut from = vec![*node];
                    while let Some(more) = self
                        .merged
                        .iter()
                        .find(|(into, other)| from.contains(into) && !from.contains(other))
                    {
                        from.push(more.1);
                    }
                    let fits = none
                        || memory.words_at == stands
                        || memory.words_at.is_some_and(|at| {
                            stands.is_some_and(|stands| at > stands)
                                && (self.edits.iter().any(|edit| {
                                    edit.object == *object
                                        && from.contains(&edit.node.as_str())
                                        && edit.text == memory.text
                                        && edit.at == at
                                })
                                // Or as a write of these same words said it,
                                // one forgotten since: the words are still
                                // said, the moment stays where it was taken.
                                || self.forgotten_rows.iter().any(|index| {
                                    let said = &self.log[*index];
                                    said.object == *object
                                        && said.row.kind == "memory.write"
                                        && said.row.body.as_ref().is_some_and(|body| {
                                            let clock: i64 =
                                                said.row.hlc[..15].parse().unwrap_or(i64::MAX);
                                            body["text"] == json!(memory.text)
                                                && body["wordsAt"]
                                                    .as_i64()
                                                    .unwrap_or(clock)
                                                    .min(clock)
                                                    == at
                                        })
                                }))
                        });
                    assert!(
                        fits,
                        "{what}: {node} has its words as of {:?}, her log {stands:?}",
                        memory.words_at
                    );
                }
            }
            // Of the changes of its words the last; where a write was
            // forgotten alone, the last of those some write still says.
            let whole: Vec<&Value> = self
                .log
                .iter()
                .enumerate()
                .filter(alive)
                .filter(|(_, said)| said.row.kind == "memory.write" && !said.withheld)
                .filter_map(|(_, said)| said.row.body.as_ref())
                .collect();
            let forgotten = self
                .forgotten_rows
                .iter()
                .any(|index| self.log[*index].object == *object);
            let newest = self
                .edits
                .iter()
                .filter(|edit| edit.object == *object)
                // Where a write was forgotten, one some write left says: a
                // write made since the change (the same words written before
                // it are not it).
                .filter(|edit| {
                    !forgotten
                        || self.log[edit.logged..]
                            .iter()
                            .enumerate()
                            .any(|(at, said)| {
                                alive(&(at + edit.logged, said))
                                    && said.row.kind == "memory.write"
                                    && !said.withheld
                                    && said
                                        .row
                                        .body
                                        .as_ref()
                                        .is_some_and(|body| body["text"] == json!(edit.text))
                            })
                })
                // At the same moment, the later in the log: where those words
                // were last written since (one never written last), then the
                // end.
                .max_by_key(|edit| {
                    let place = self.log[edit.logged..].iter().rposition(|said| {
                        said.object == *object
                            && said.row.kind == "memory.write"
                            && said
                                .row
                                .body
                                .as_ref()
                                .is_some_and(|body| body["text"] == json!(edit.text))
                    });
                    (
                        edit.at,
                        place.map_or(usize::MAX, |place| place + edit.logged),
                        edit.node.clone(),
                    )
                });
            let withheld = self.withheld.iter().any(|(one, _)| one == object);
            if withheld {
                continue;
            }
            if let (true, Some((_, memory)), Some(newest)) = (self.told, same.first(), newest) {
                assert_eq!(memory.text, newest.text, "{what}: not the last change");
                let undone = self.edits.iter().find(|edit| {
                    edit.object == *object
                        && edit.said
                        && !forgotten
                        && edit.over.as_ref() == Some(&memory.text)
                        // Not where those words were made again since.
                        && !self.edits.iter().any(|later| {
                            later.object == *object
                                && later.text == memory.text
                                && later.at >= edit.at
                        })
                });
                assert!(undone.is_none(), "{what}: put back over {undone:?}");
            }
            // Beside its words, what was said last; and every change an end
            // made of it was said, unless a write was forgotten.
            if let Some((_, memory)) = same.first() {
                for (field, kept) in [
                    ("evidence", json!(memory.evidence)),
                    (
                        "refs",
                        json!(Some(&memory.refs).filter(|refs| !refs.is_empty())),
                    ),
                    ("happened", json!(memory.happened)),
                ] {
                    let said = whole.iter().rev().find_map(|body| body.get(field));
                    assert_eq!(&kept, said.unwrap_or(&Value::Null), "{what}: {field}");
                }
            }
            for ((one, end, field), value) in &self.beside {
                assert!(
                    one != object
                        || forgotten
                        || whole.iter().any(|body| body.get(field) == Some(value)),
                    "{what}: {field} changed at {} was never said",
                    self.ends[*end].node
                );
            }
        }
    }
}

/// What of `memory` is not as `local` has it.
fn others(memory: &Kept, local: &Local) -> Vec<&'static str> {
    [
        (
            "words",
            memory.text == local.text && memory.kind == local.kind && memory.cues == local.cues,
        ),
        ("when", memory.when == local.when),
        ("evidence", memory.evidence == local.evidence),
        ("refs", memory.refs == local.refs),
        ("happened", memory.happened == local.happened),
        (
            "retired",
            memory.retired.is_some() == local.retired.is_some(),
        ),
        (
            "why",
            memory.retired.is_none() || local.retired.is_none() || memory.retired == local.retired,
        ),
        ("words_at", Some(memory.words_at) == local.words_at),
    ]
    .into_iter()
    .filter_map(|(field, same)| (!same).then_some(field))
    .collect()
}

fn blank() -> Local {
    Local {
        text: String::new(),
        kind: "fact".into(),
        cues: Vec::new(),
        when: Vec::new(),
        evidence: None,
        refs: Vec::new(),
        happened: None,
        retired: None,
        words_at: None,
        changed_at: 0,
        speaker: None,
        source: None,
        words_stay: false,
    }
}

/// Her, for a merge to have someone to bring together.
fn her() -> EntityVersion {
    let body: Value = json!({"fields": {"name": {"value": "Merope", "rev": "000000000000001-000000-site", "origin": "site"}}});
    EntityVersion::new(
        Kind::Persona,
        "her",
        Rev::new(1, 0, "site").unwrap(),
        "site",
        myriad_persona_sync::State::Live,
        &body,
    )
    .unwrap()
}

/// Seeds of each kind of run: each is a different order of everything.
const SEEDS: u64 = 400;
const STEPS: usize = 90;

/// Runs `go` on `world`; when it fails, says what happened first.
fn traced(world: &mut World, go: impl FnOnce(&mut World)) {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| go(&mut *world)));
    if let Err(panic) = result {
        eprintln!("seed {}:\n  {}", world.seed, world.trace.join("\n  "));
        std::panic::resume_unwind(panic);
    }
}

/// Every seed run to the end, its failures put together by what failed
/// (the first line, numbers left out): how many, the first three seeds and
/// the first one's whole trace; red once all are run.
fn every_seed(what: &str, make: impl Fn(u64) -> World, go: impl Fn(&mut World, u64)) {
    let mut failed: BTreeMap<String, (usize, Vec<u64>, String, String)> = BTreeMap::new();
    for seed in 0..SEEDS {
        let mut world = make(seed);
        let result =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| go(&mut world, seed)));
        let Err(panic) = result else {
            continue;
        };
        let message = panic
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| panic.downcast_ref::<&str>().map(|said| said.to_string()))
            .unwrap_or_default();
        let mut kind = String::new();
        for c in message.lines().next().unwrap_or_default().chars() {
            if !c.is_ascii_digit() {
                kind.push(c);
            } else if !kind.ends_with('#') {
                kind.push('#');
            }
        }
        let one = failed
            .entry(kind)
            .or_insert_with(|| (0, Vec::new(), message, world.trace.join("\n  ")));
        one.0 += 1;
        if one.1.len() < 3 {
            one.1.push(seed);
        }
    }
    if failed.is_empty() {
        return;
    }
    for (kind, (count, seeds, message, trace)) in &failed {
        eprintln!(
            "{what}: {count} of {SEEDS} seeds: {kind}\n  seeds {seeds:?}\n  first: {message}\n  seed {}:\n  {trace}",
            seeds[0]
        );
    }
    panic!(
        "{what}: {} seeds failed, {} kinds",
        failed.values().map(|one| one.0).sum::<usize>(),
        failed.len()
    );
}

fn run(what: &str, set: impl Fn(&mut World)) {
    every_seed(
        what,
        |seed| {
            let mut world = World::new(seed);
            set(&mut world);
            world
        },
        |world, seed| {
            for _ in 0..STEPS {
                world.step();
            }
            world.check(&format!("{what}, seed {seed}"));
        },
    );
}

#[test]
fn whatever_the_order_every_end_comes_to_the_last_change() {
    run("plain", |_| {});
}

/// What each touches is stamped by a clock ten minutes off either way; what
/// its words are stamped by is corrected.
#[test]
fn clocks_apart_change_nothing() {
    run("clocks apart", |world| {
        world.ends[0].off = 10 * MINUTE;
        world.ends[2].off = -10 * MINUTE;
    });
}

/// One that cannot correct its own clock, ten minutes ahead: a change of its
/// own may stand over one made elsewhere after it, and still every end comes
/// to the same.
#[test]
fn a_clock_ahead_leaves_every_end_alike() {
    run("one clock ahead", |world| {
        world.ends[0].off = 10 * MINUTE;
        world.ends[0].loose = true;
        world.told = false;
    });
}

/// The same, ten minutes behind: what it changes of words it has seen comes
/// after them all the same, and of two changes made apart the later by those
/// clocks stands.
#[test]
fn a_clock_behind_leaves_every_end_alike() {
    run("one clock behind", |world| {
        world.ends[0].off = -10 * MINUTE;
        world.ends[0].loose = true;
    });
    // Kept by older ends: nothing says when the words it changes changed.
    run("behind, and older ends", |world| {
        world.ends[0].off = -10 * MINUTE;
        world.ends[0].loose = true;
        world.old = Some(4);
        world.legacy = Some(4);
        world.told = false;
    });
}

#[test]
fn words_that_never_come_leave_every_other_end_alike() {
    run("withheld", |world| world.kept_back = Some(5));
}

#[test]
fn an_older_ends_writes_leave_every_end_alike() {
    run("older ends", |world| world.old = Some(4));
}

/// Kept by older ends: some from the start, some changed later, without when
/// their words changed.
#[test]
fn what_older_ends_kept_leaves_every_end_alike() {
    every_seed(
        "kept old",
        |seed| {
            let mut world = World::new(seed);
            world.legacy = Some(4);
            world
        },
        |world, seed| {
            world.old_start();
            for _ in 0..STEPS {
                world.step();
            }
            world.check(&format!("kept old, seed {seed}"));
        },
    );
}

#[test]
fn one_write_forgotten_leaves_every_end_alike() {
    run("one write forgotten", |world| world.partial = Some(2));
}

#[test]
fn one_forgotten_and_made_again_leaves_every_end_alike() {
    run("made again", |world| world.reborn = true);
}

#[test]
fn a_whole_merge_between_two_leaves_every_end_alike() {
    every_seed("merged", World::new, |world, seed| {
        for step in 0..STEPS {
            world.step();
            if step == STEPS / 2 {
                world.merge(1, 0);
            }
        }
        world.check(&format!("merged, seed {seed}"));
    });
}

/// An end given the pen without the other's newest change writes the old
/// words again to add when they come to mind, not knowing of the evidence
/// written since either.
#[test]
fn a_pen_taken_before_all_had_come() {
    let mut world = World::new(1);
    traced(&mut world, |w| {
        w.edit(1, "m0");
        w.touch(1, "m0", |memory, _, _| {
            memory.evidence = Some("旧依据".into());
        });
        w.compare();
        w.deliver(0, true);
        w.take(0);
        // Changed and written where she lives; the Mac has not heard.
        w.edit(1, "m0");
        let last = w.edits.last().unwrap().text.clone();
        w.touch(1, "m0", |memory, _, _| {
            memory.evidence = Some("新依据".into());
        });
        w.compare();
        w.pen = 0;
        w.touch(0, "m0", |memory, _, _| {
            memory.when = vec!["说起它时".into()]
        });
        assert_eq!(w.compare(), 1);
        w.check("the pen came early");
        for end in &w.ends {
            let memory = &end.memories["m0"];
            assert_eq!(memory.text, last);
            assert_eq!(memory.evidence.as_deref(), Some("新依据"));
            assert_eq!(memory.when, ["说起它时"]);
        }
    });
}

/// A write whose words never come, and then a retire: retired everywhere,
/// with the newest words that did come where its own did not.
#[test]
fn a_write_withheld_for_good_and_then_retired() {
    let mut world = World::new(2);
    world.edit(1, "m0");
    let first = world.edits[0].text.clone();
    world.compare();
    world.deliver(0, true);
    world.take(0);
    world.kept_back = Some(1);
    world.edit(1, "m0");
    world.compare();
    world.touch(1, "m0", |memory, now, _| {
        memory.retired = Some(Retired {
            at: now,
            why: "deleted".into(),
            by: None,
        });
    });
    world.compare();
    world.kept_back = None;
    world.check("withheld, then retired");
    assert_eq!(world.ends[0].memories["m0"].text, first);
    assert!(world.ends[0].memories["m0"].retired.is_some());
    // One that never kept it brings it back retired, as her log has it.
    let memory = &world.ends[2].memories["m0"];
    assert_eq!(memory.text, first);
    assert!(memory.retired.is_some());
}

/// A took B's place and B took C's on the site; the others get it all in one
/// batch: every end keeps all three, each naming the one that took its place.
#[test]
fn a_chain_of_places_taken_comes_whole() {
    let mut world = World::new(6);
    traced(&mut world, |w| {
        w.edit(1, "m0");
        w.compare();
        for (old, new) in [("m0", "m1"), ("m1", "m2")] {
            w.edit(1, new);
            w.touch(1, old, |memory, now, _| {
                memory.retired = Some(Retired {
                    at: now,
                    why: "superseded".into(),
                    by: Some(format!("memory:{new}")),
                });
            });
            w.compare();
        }
        for end in [0, 2] {
            w.deliver(end, true);
            w.take(end);
        }
        for end in &w.ends {
            for (old, new) in [("m0", Some("m1")), ("m1", Some("m2")), ("m2", None)] {
                let memory = &end.memories[old];
                assert_eq!(
                    memory.retired.as_ref().and_then(|gone| gone.by.clone()),
                    new.map(|new| format!("memory:{new}")),
                    "{old} at {}",
                    end.node
                );
            }
        }
        w.check("a chain");
    });
}

/// She moves to the Mac, lives there, and is brought together with the site
/// again whole; then her log goes on.
#[test]
fn a_move_and_a_merge_back() {
    let mut world = World::new(3);
    for object in ["m0", "m1", "m2"] {
        world.edit(1, object);
    }
    world.compare();
    world.deliver(0, true);
    world.take(0);
    // Off the log: the site changes one, the Mac another, both the third.
    world.edit(1, "m0");
    world.edit(0, "m1");
    world.edit(0, "m2");
    world.edit(1, "m2");
    let want: Vec<String> = ["m0", "m1", "m2"]
        .iter()
        .map(|object| {
            let last = world.edits.iter().rfind(|edit| edit.object == *object);
            last.unwrap().text.clone()
        })
        .collect();
    world.merge(1, 0);
    for (object, want) in ["m0", "m1", "m2"].iter().zip(&want) {
        assert_eq!(&world.ends[1].memories[*object].text, want, "{object}");
    }
    world.check("merged back");
    for (object, want) in ["m0", "m1", "m2"].iter().zip(&want) {
        for end in &world.ends {
            assert_eq!(&end.memories[*object].text, want, "{object}");
        }
    }
}

/// The site wrote its words to her log at t1 without when they changed, and
/// touched them since (tR); the Mac changed them at t2, t1 < t2 < tR. The
/// site merges the Mac (and takes its evidence), then the Mac's row comes:
/// the Mac's words, everywhere.
#[test]
fn a_touch_kept_by_a_merge_does_not_stand_over_words_changed_later() {
    let mut world = World::new(5);
    world.old = Some(1);
    world.edit(1, "m0");
    world.compare();
    world.old = None;
    world.deliver(0, true);
    world.take(0);
    world.ends[1].memories.get_mut("m0").unwrap().words_at = None;
    world.pen = 0;
    world.edit(0, "m0");
    let last = world.edits.last().unwrap().text.clone();
    world.touch(0, "m0", |memory, _, _| {
        memory.evidence = Some("那边的依据".into());
    });
    world.compare();
    world.touch(1, "m0", |_, _, _| {});
    world.merge(1, 0);
    let site = &world.ends[1].memories["m0"];
    assert_ne!(site.text, last, "weighed by the touch, the site's stand");
    assert_eq!(site.evidence.as_deref(), Some("那边的依据"));
    assert_eq!(site.words_at, None);
    world.check("touched, merged");
    for end in &world.ends {
        assert_eq!(end.memories["m0"].text, last, "{}", end.node);
    }
}

/// Rows from an end that does not say when words changed: each is as of its
/// own clock, on every end.
#[test]
fn rows_without_words_at_are_as_of_their_clock() {
    let mut world = World::new(4);
    world.old = Some(1);
    world.edit(1, "m0");
    world.compare();
    world.deliver(0, true);
    world.take(0);
    world.pen = 0;
    world.edit(0, "m0");
    let last = world.edits.last().unwrap().text.clone();
    world.compare();
    world.check("older rows");
    assert!(world.ends.iter().all(|end| end.memories["m0"].text == last));
}
