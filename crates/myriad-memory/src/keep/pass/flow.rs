//! A pass, from the first line read to what is to be committed.

use std::collections::BTreeSet;
use std::time::Duration;

use myriad_merope::chat_remember::{
    ALREADY_SCHEMA_NAME, Examples, already_input, already_schema, already_system, parse_already,
};
use myriad_merope::diary::compact_summary;
use myriad_merope::settle_raw::{self as raw, RawSettled, stretch};
use myriad_merope::topics;

use super::super::already::{Had, New, Replacing, Unshown, alike_unshown, judged};
use super::super::failure::{Failure, Model};
use super::super::given::{Update, given};
use super::super::step::{Ask, Cached, Deadline, Kept, Lane, Note, Shape, Voice};
use super::knows::{Known, shown, topic, what_she_knows};
use super::lines::{by_part, in_parts, messages, own_words, read_of, spoken, times, up_to};
use super::place::placed;
use super::port::{OnLane, both};
use super::{Line, Moment, Outcome, Partway, Pass, RestsOn, ToCommit, What, again};

/// All of a pass but for its end: a host cuts it off [`KEPT_FOR_AFTER`] past
/// this.
const WITHIN: Duration = Duration::from_secs(110 - KEPT_FOR_AFTER);
/// Of the time a stretch has, what is left for after the last answer: what
/// it gives checked against what she was not shown, and the rest.
const KEPT_FOR_AFTER: u64 = 20;
/// Of that, up to this long is for the check.
pub(super) const CHECKED_AFTER: Duration = Duration::from_secs(15);
/// An answer of going over, at most.
const TIMEOUT: Duration = Duration::from_secs(90);
/// Asked again about lines accounted for nowhere only with this long left.
const ASKED_AGAIN_WITHIN: Duration = Duration::from_secs(15);
/// Telling whether she had it already, at most.
const ALREADY_WITHIN: Duration = Duration::from_secs(15);
/// Output a pass may take, thinking included.
const OUTPUT: u32 = 16_000;
/// Of telling whether she had it already: at most 410 measured.
const ALREADY_OUTPUT: u32 = 1024;
/// What she already said of herself shown beside it, at most.
const YOURS: usize = 5;
/// Its instructions, before what she knows for good.
const CACHED: Cached = Cached {
    until: Some("Known for good:\n"),
    session: "memory-settle",
    kept: Kept::Minutes,
};

/// The stretch's lines from where it begins (and any written late since
/// those read), up to the last's and her answer, placed on her nodes and
/// gone over, as much as one pass is.
pub(super) async fn gone_over(on: OnLane<'_>, begun: &Pass) -> Outcome {
    // What is asked after the first answer has what is left of the time.
    on.start(Deadline::Pass, WITHIN).await;
    let read_at: Vec<_> = begun.read.iter().map(|line| line.at.0).collect();
    let looks_from = Moment(stretch::looks_from(&read_at, begun.from.0));
    let before = What::LinesBefore {
        before: looks_from,
        at_most: raw::BEFORE_SHOWN,
    };
    let mut lines: Vec<Line> = on.lines(before).await?.to_vec();
    for line in &mut lines {
        line.gone = true;
    }
    // Those read already do not crowd out the ones that were not.
    let at_most = stretch::reads(begun.read.len());
    let from = looks_from;
    let found = on.lines(What::LinesFrom { from, at_most }).await?;
    let more = found.len() >= at_most;
    let found_to = found.last().map(|line| line.at.0);
    lines.extend(found.iter().cloned().map(|mut line| {
        line.gone |= (begun.read.iter()).any(|read| read.message == line.message);
        line
    }));
    let here = lines.len();
    let lines = up_to(lines, begun.last.0);
    // As many as are read at once, and the stretch does not end among them:
    // the rest of it is gone over next.
    let next = stretch::more_after(more, lines.len() < here, found_to);
    if !lines.iter().any(|line| line.theirs && !line.gone) {
        return Ok(next.map(|_| ToCommit {
            rest: next,
            read: read_of(&lines),
            ..ToCommit::default()
        }));
    }
    let was_partway = (begun.partway.as_ref()).map(|one| (one.message.as_str(), one.parts));
    let lines = by_part(&lines, was_partway);
    let (pass, left) = {
        let spoken = spoken(&lines);
        let pass = stretch::this_pass(&spoken);
        let left = stretch::left_after(&spoken, pass.end, next);
        // Ending within a long message: its parts up to there are gone over.
        let partway = left.partway.map(|(message, parts)| Partway {
            message: message.to_string(),
            parts,
        });
        (pass, (left.rest, partway))
    };
    let (rest, partway) = left;
    let this = &lines[pass];
    let site_owner = on.site_owner().await;
    let was_in = was_partway.map(|(message, _)| message);
    let begins = messages(this, &lines, was_in);
    let placed = placed(on, begun, site_owner, &begins).await;
    let now = on.now().await;
    let today = on.her_clock(vec![now], "%Y-%m-%d (%A)").await.concat();
    let mut gone = this_gone_over(on, begun.owner, this, &today, site_owner, &placed).await?;
    // Of a message another pass goes over the rest of, only a part is told.
    let ends_in = partway.as_ref().map(|one| one.message.as_str());
    let mut read = read_of(this);
    read.retain(|line| Some(line.message.as_str()) != ends_in);
    (gone.let_go).retain(|message| ![ends_in, was_in].contains(&Some(message.as_str())));
    Ok(Some(ToCommit {
        rest,
        read,
        partway,
        ..gone
    }))
}

/// What every ask of going over is shown alike.
struct Shown<'a> {
    owner: i32,
    lines: &'a [raw::Line<'a>],
    today: &'a str,
    topics: serde_json::Value,
    offered: usize,
    yours: &'a [String],
    known: &'a Known,
}

impl Shown<'_> {
    /// Asked of all of it, or `only` of those lines, with what they `asked`
    /// her not to keep told of in `system`.
    async fn ask(
        &self,
        on: OnLane<'_>,
        within: Duration,
        only: Option<&[usize]>,
        system: impl FnOnce() -> String,
        asked: &[String],
    ) -> Result<RawSettled, Model> {
        let answer = on
            .ask(|| Ask {
                operation: "chat_settle",
                voice: Voice::Keeping,
                owner: self.owner,
                source: "merope",
                shape: Shape::ByProvider,
                read_by_asker: false,
                cached: Some(CACHED),
                output_at_most: Some(OUTPUT),
                within,
                cut_after: None,
                system: system(),
                input: raw::raw_settle_input(
                    self.lines,
                    self.today,
                    &self.topics,
                    self.yours,
                    only,
                ),
                schema_name: raw::RAW_SETTLE_SCHEMA_NAME,
                schema: raw::raw_settle_schema(),
            })
            .await?;
        let Known { known, pending, .. } = self.known;
        let read = |asked: &[String]| {
            raw::parse_raw_settle(answer, self.lines, known, asked, self.offered, only)
        };
        let mut got = read(asked).ok_or(Model::InvalidOutput)?;
        // Asked for over again while it waits for that second look: it is
        // held to, whatever they let her before.
        if !pending.is_empty() {
            let others: Vec<String> = (asked.iter())
                .filter(|one| !pending.contains(one))
                .cloned()
                .collect();
            let again = read(&others).map(|got| got.asked).unwrap_or_default();
            (got.asked).extend(again.into_iter().filter(|one| pending.contains(&one.fact)));
        }
        Ok(got)
    }
}

/// `lines` gone over (those `gone` shown as context only, each with when it
/// was said): what she knows of them, what they asked her not to keep, the
/// topics on her nodes it most likely touches (`placed` it there first) and
/// what she already said of herself. Their lines it accounts for nowhere are
/// asked about once more, alone, in the time left.
async fn this_gone_over(
    on: OnLane<'_>,
    owner: i32,
    lines: &[Line],
    today: &str,
    site_owner: Option<i32>,
    placed: &[String],
) -> Result<ToCommit, Failure> {
    let knows = what_she_knows(on, lines).await?;
    let new = || lines.iter().filter(|line| !line.gone);
    let at = on.her_clock(times(lines), "%Y-%m-%d %H:%M").await;
    let (parts, of) = in_parts(lines, &at);
    // Their own words: what they passed on is no topic of theirs.
    let theirs = (new().filter(|line| line.theirs).map(own_words))
        .collect::<Vec<_>>()
        .join("\n");
    if theirs.trim().is_empty() {
        return Ok(ToCommit::default());
    }
    let offered = if owner > 0 {
        let audience = on.kept_under(site_owner).await;
        let nodes = on.nodes(audience).await.unwrap_or_default();
        shown(nodes, &theirs, placed)
    } else {
        Vec::new()
    };
    let offered: Vec<topics::Topic> = offered.into_iter().map(topic).collect();
    let talk = || {
        let texts: Vec<&str> = new().map(|line| line.text.as_str()).collect();
        texts.join("\n")
    };
    let yours = on.said_of_herself(talk, YOURS).await;
    let all: Vec<usize> = (0..offered.len()).collect();
    let asks = Shown {
        owner,
        lines: &parts,
        today,
        topics: topics::shown(&offered, &all),
        offered: offered.len(),
        yours,
        known: &knows,
    };
    let Known { known, asked, .. } = &knows;
    let examples = Examples::for_words(&theirs);
    let system = |asked: &[String]| raw::raw_settle_system_prompt(known, asked, examples);
    let settle_within = || on.left(Deadline::Pass, Duration::ZERO, TIMEOUT);
    let within = settle_within().await;
    let got = asks.ask(on, within, None, || system(asked), asked).await;
    let got = got.map_err(Failure::Model)?;

    // What they asked in the first answer is in view of the second.
    let asked_now = raw::asked_for_again(asked, &got.asked);
    let within = settle_within().await;
    let check_within = again::check_within(on).await;
    let ask_again = async {
        if got.left.is_empty() || within < ASKED_AGAIN_WITHIN {
            return (0, None);
        }
        let on = on.beside(Lane::Again);
        let lines = got.left.len();
        on.note(Note::AskedAgain { lines });
        // Asked again only about those: what it gives is added; failing, they
        // stay accounted for nowhere, as they were.
        let only = Some(got.left.as_slice());
        let system = || system(&asked_now);
        let again = asks.ask(on, within, only, system, &asked_now).await;
        (lines, again.ok())
    };
    let doubts = again::doubts(on.beside(Lane::Doubts), owner, &got, &parts, check_within);
    let (told, (asked_again, again)) = both(doubts, ask_again).await;
    let (got, mut dropped) = again::with_second_pass(on, owner, got, again, &told, &parts).await;
    let left = got.left.len();
    if left > 0 {
        on.note(Note::LeftOut { lines: left });
    }

    let mut given = given(got, &spoken(lines), &parts, &of, &offered);
    let not_to_keep = std::mem::take(&mut given.asked);
    let message = |place: usize| lines[place].message.clone();
    let mut from: Vec<Vec<usize>> = (given.updates.iter()).map(|one| one.from.clone()).collect();
    let taken_back_in = (given.updates.iter().enumerate())
        .filter_map(|(place, one)| Some((place, message(one.taken_back_in?))))
        .collect();
    let mut updates = given.updates;
    // What she has but was not shown: the same thing said another way is
    // not kept twice.
    let before = kept_facts(&updates);
    let what_she_had = check_for_good(on, owner, known, &mut updates).await;
    dropped.kept_lasting = kept_facts(&updates);
    dropped.already_dropped = before.saturating_sub(dropped.kept_lasting);
    // Checking may drop or merge facts: where each came from is kept only
    // while they still line up.
    if from.len() != updates.len() {
        from = vec![Vec::new(); updates.len()];
    }
    // What they asked her not to keep, each in the line asking it; after
    // what is checked, for each is known by its place.
    let checked = updates.len();
    from.extend(not_to_keep.iter().map(|one| one.from.clone()));
    updates.extend(not_to_keep);
    let asked: BTreeSet<usize> = (checked..updates.len()).collect();
    for update in &mut updates {
        // Told in `from` and `taken_back_in`, which are of before the check.
        update.from = Vec::new();
        update.taken_back_in = None;
    }
    let rests = (given.rests.into_iter())
        .map(|(evidence, rests)| {
            let messages = rests.lines.into_iter().map(message).collect();
            let first = rests.first;
            (evidence, RestsOn { first, messages })
        })
        .collect();
    Ok(ToCommit {
        updates,
        asked,
        said: given.said,
        put_onto: given.put_onto,
        what_she_had,
        taken_back_in,
        rests,
        let_go: given.let_go.into_iter().map(message).collect(),
        from,
        asked_again,
        left,
        dropped,
        ..ToCommit::default()
    })
}

fn kept_facts(updates: &[Update]) -> usize {
    updates.iter().filter(|one| one.fact.is_some()).count()
}

/// Each new fact checked, at no cost, against what she kept for good from
/// talks here and was not shown (`known` was): one that looks alike may be
/// the same thing said another way, or what it now replaces. Only then is
/// the judgment asked, once for all of them. Unsure or unanswered, both are
/// kept. Whether what is let go of is corrected to what she had.
async fn check_for_good(
    on: OnLane<'_>,
    owner: i32,
    known: &[String],
    updates: &mut Vec<Update>,
) -> bool {
    let within = on.left(Deadline::Pass, CHECKED_AFTER, ALREADY_WITHIN).await;
    if within.is_zero() || kept_facts(updates) == 0 {
        return false;
    }
    let Ok(memories) = on.about_them().await else {
        return false;
    };
    // All she has, for what a correction is made to: what it is about, and
    // whether she knows it for good.
    let had: Vec<Had> = (memories.iter())
        .map(|memory| Had {
            text: compact_summary(&memory.text),
            concepts: &memory.concepts,
            for_good: memory.for_good,
        })
        .collect();
    let replaced = |text: &String| updates.iter().any(|one| one.supersedes.contains(text));
    let unshown: Vec<Unshown> = (had.iter())
        .filter(|had| had.for_good && !had.text.is_empty())
        .filter(|had| !known.contains(&had.text) && !replaced(&had.text))
        .map(|had| Unshown {
            text: had.text.clone(),
            concepts: had.concepts.to_vec(),
        })
        .collect();
    let new: Vec<New> = (updates.iter())
        .map(|update| New {
            fact: update.fact.as_deref(),
            concepts: &update.concepts,
        })
        .collect();
    let pairs = alike_unshown(&new, &unshown);
    if pairs.is_empty() {
        return false;
    }
    let texts: Vec<(&str, &str)> = (pairs.iter())
        .filter_map(|(place, known)| Some((updates[*place].fact.as_deref()?, known.as_str())))
        .collect();
    let answer = on.ask(|| Ask {
        operation: "chat_already",
        voice: Voice::Judge,
        owner,
        source: "merope",
        shape: Shape::ByProvider,
        read_by_asker: false,
        cached: None,
        output_at_most: Some(ALREADY_OUTPUT),
        within,
        cut_after: None,
        system: already_system(),
        input: already_input(&texts),
        schema_name: ALREADY_SCHEMA_NAME,
        schema: already_schema(),
    });
    let Ok(answer) = answer.await else {
        return false;
    };
    let verdicts = parse_already(answer, pairs.len());
    let replacing = (updates.iter())
        .map(|update| Replacing {
            fact: update.fact.clone(),
            supersedes: update.supersedes.clone(),
        })
        .collect();
    let judged = judged(replacing, &pairs, &verdicts, true, &had);
    let mut before: Vec<Option<Update>> = updates.drain(..).map(Some).collect();
    *updates = (judged.updates.into_iter())
        .filter_map(|(place, now)| {
            Some(Update {
                fact: now.fact,
                supersedes: now.supersedes,
                ..before.get_mut(place)?.take()?
            })
        })
        .collect();
    judged.what_she_had
}
