//! A new fact checked against what she had about them but was not shown as
//! the talk was gone over: which look alike, and what the judgment of them
//! changes. The judgment itself (`chat_remember::already_system`) is asked
//! by the host.

use std::collections::{BTreeSet, HashSet};

use myriad_agent_rules::{Concept, memory::lexical::overlap};
use myriad_merope::chat_remember::Already;

/// A fact she had looks like a new one when this much of the shorter is in
/// both, or this much and the new fact's subject is named in it.
const LOOKS_ALIKE: f64 = 0.5;
const LOOKS_ALIKE_SAME_SUBJECT: f64 = 0.25;
/// Facts she had checked against each new one, and in all, at most.
const ALIKE_PER_FACT: usize = 2;
const ALIKE_AT_MOST: usize = 6;

/// One change about to be made: its new fact, and what that is about.
#[derive(Debug, Clone, Copy)]
pub struct New<'a> {
    pub fact: Option<&'a str>,
    pub concepts: &'a [Concept],
}

/// A fact she had but the extraction did not see, with what it is about.
#[derive(Debug, Clone)]
pub struct Unshown {
    pub text: String,
    pub concepts: Vec<Concept>,
}

/// Every name a fact is about answers to, folded for comparison; names of
/// one character say too little to tell two subjects apart.
fn subject_names(concepts: &[Concept]) -> Vec<String> {
    concepts
        .iter()
        .flat_map(|concept| concept.surface_forms())
        .map(|name| name.trim().to_lowercase())
        .filter(|name| name.chars().count() >= 2)
        .collect()
}

/// Two facts that both say what they are about, with no name in common and
/// neither naming the other's, are about different things: one cannot be
/// the other said again, nor what replaces it, however many words they
/// share. A fact that says nothing of what it is about is never kept apart.
fn about_other_things(fact: &str, subject: &[String], known: &str, theirs: &[String]) -> bool {
    if subject.is_empty() || theirs.is_empty() {
        return false;
    }
    let (fact, known) = (fact.to_lowercase(), known.to_lowercase());
    !subject
        .iter()
        .any(|name| theirs.contains(name) || known.contains(name.as_str()))
        && !theirs.iter().any(|name| fact.contains(name.as_str()))
}

/// For each new fact, the facts she had but the extraction did not see that
/// look most like it (by update index), at most a few. What is plainly about
/// something else is not asked about.
pub fn alike_unshown(updates: &[New], unshown: &[Unshown]) -> Vec<(usize, String)> {
    let theirs: Vec<Vec<String>> = unshown
        .iter()
        .map(|known| subject_names(&known.concepts))
        .collect();
    let mut pairs = Vec::new();
    for (index, update) in updates.iter().enumerate() {
        let Some(fact) = update.fact else {
            continue;
        };
        let subject = subject_names(update.concepts);
        let mut alike: Vec<(f64, &String)> = unshown
            .iter()
            .zip(&theirs)
            .filter(|(known, theirs)| !about_other_things(fact, &subject, &known.text, theirs))
            .filter_map(|(known, _)| {
                let score = overlap(fact, &known.text);
                let lower = known.text.to_lowercase();
                let same_subject = subject.iter().any(|name| lower.contains(name.as_str()));
                (score >= LOOKS_ALIKE || (same_subject && score >= LOOKS_ALIKE_SAME_SUBJECT))
                    .then_some((score, &known.text))
            })
            .collect();
        alike.sort_by(|left, right| right.0.total_cmp(&left.0));
        pairs.extend(
            alike
                .into_iter()
                .take(ALIKE_PER_FACT)
                .map(|(_, known)| (index, known.clone())),
        );
    }
    pairs.truncate(ALIKE_AT_MOST);
    pairs
}

/// All the judgment changes of an update: its fact, and what it replaces.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Replacing {
    pub fact: Option<String>,
    pub supersedes: Vec<String>,
}

/// The updates left, each with its place in what was given, and the correction
/// among them: its place there, and what she had that it now says.
pub type Left = (Vec<(usize, Replacing)>, Option<(usize, String)>);

/// Apply the judgment: a new fact she already had is not kept again; one
/// that is how it is now replaces what she had; one that cannot be true
/// with what she had, with nothing to say which is, is kept as the fact
/// holding both, in place of the one she had (the first such pair says it).
/// A fact both already had and replacing something is already had: nothing
/// is replaced on its account, and one she had is replaced once, by the
/// first of them. A short note takes the place only of short
/// notes; what she knows for good waits for the stretch to be gone over.
/// When the line, its new fact one she already had and nothing else new,
/// now corrects what it lets go of to that one: where the correction is
/// among those left, and the one she had. Of a talk gone over
/// (`going_over`), only a fact that says itself what it replaces corrects
/// anything: to the one she had, when it is one.
///
/// Gives the updates left, each with its place in `updates`.
pub fn settle_already(
    updates: Vec<Replacing>,
    pairs: &[(usize, String)],
    verdicts: &[Already],
    going_over: bool,
) -> Left {
    let mut updates: Vec<(usize, Replacing)> = updates.into_iter().enumerate().collect();
    let had: BTreeSet<usize> = pairs
        .iter()
        .zip(verdicts)
        .filter(|(_, verdict)| **verdict == Already::Same)
        .map(|((index, _), _)| *index)
        .collect();
    // What she already had of each new fact found already had.
    let had_known: BTreeSet<&String> = pairs
        .iter()
        .zip(verdicts)
        .filter(|(_, verdict)| **verdict == Already::Same)
        .map(|((_, known), _)| known)
        .collect();
    let mut held_both = HashSet::new();
    // Replaced by one fact: another that would is kept beside it.
    let mut replaced: HashSet<&String> = HashSet::new();
    for ((index, known), verdict) in pairs.iter().zip(verdicts) {
        if had.contains(index) {
            continue;
        }
        let Some((_, update)) = updates.get_mut(*index) else {
            continue;
        };
        match verdict {
            Already::Replaces if replaced.insert(known) => {}
            Already::Unclear(together) if !replaced.contains(known) && held_both.insert(*index) => {
                replaced.insert(known);
                update.fact = Some(together.clone());
            }
            _ => continue,
        }
        if !update.supersedes.contains(known) {
            update.supersedes.push(known.clone());
        }
    }
    let correction = updates
        .iter()
        .position(|(_, update)| !update.supersedes.is_empty());
    for index in had {
        if let Some((_, update)) = updates.get_mut(index) {
            update.fact = None;
            // Of a talk gone over, a fact says itself what it replaces: that
            // is replaced by the one she had, whatever else is told, never
            // taken back.
            if going_over && !update.supersedes.is_empty() {
                update.fact = pairs
                    .iter()
                    .zip(verdicts)
                    .find(|((of, _), verdict)| *of == index && **verdict == Already::Same)
                    .map(|((_, known), _)| known.clone());
            }
        }
    }
    // A correction whose new fact she already had, and nothing else new:
    // what it lets go of is replaced by the one she had, not taken back.
    // With more than one she had, which it is goes unsaid. Of a talk gone
    // over, what a line lets go of is its own.
    let mut corrected = None;
    if !going_over
        && let [known] = had_known.into_iter().collect::<Vec<_>>()[..]
        && updates.iter().all(|(_, update)| update.fact.is_none())
        && let Some((_, correction)) = correction.and_then(|index| updates.get_mut(index))
    {
        correction.fact = Some(known.clone());
        corrected = Some(known.clone());
    }
    updates.retain(|(_, update)| update.fact.is_some() || !update.supersedes.is_empty());
    let corrected = corrected.and_then(|known| {
        let place = updates
            .iter()
            .position(|(_, update)| update.fact.as_ref() == Some(&known))?;
        Some((place, known))
    });
    (updates, corrected)
}

/// One she has, as a correction to it is looked at: its words, what it is
/// about, and whether she knows it for good (a correction replaces that
/// only by the same).
#[derive(Debug, Clone)]
pub struct Had<'a> {
    pub text: String,
    pub concepts: &'a [Concept],
    pub for_good: bool,
}

/// What the judgment leaves of the updates ([`judged`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judged {
    /// Those left, each with its place in what was given.
    pub updates: Vec<(usize, Replacing)>,
    /// What the line lets go of is corrected to what she had for good, and
    /// it says nothing else new.
    pub what_she_had: bool,
}

/// [`settle_already`], and of a correction to one she had, whether it is one
/// after all, by all she has (`had`): only when that is about what it lets
/// go of. Something she had said again beside what is let go of is no
/// correction to it.
pub fn judged(
    updates: Vec<Replacing>,
    pairs: &[(usize, String)],
    verdicts: &[Already],
    going_over: bool,
    had: &[Had],
) -> Judged {
    let (mut updates, corrected) = settle_already(updates, pairs, verdicts, going_over);
    let mut what_she_had = false;
    if let Some((place, known)) = corrected {
        // The last said so, where two say the same.
        let about = |text: &String| {
            (had.iter().rev())
                .find(|one| one.text == *text)
                .map(|one| subject_names(one.concepts))
        };
        let names = about(&known).unwrap_or_default();
        let update = &mut updates[place].1;
        let related = update.supersedes.iter().any(|old| {
            about(old).is_some_and(|theirs| theirs.iter().any(|name| names.contains(name)))
        });
        if !related {
            update.fact = None;
        } else {
            what_she_had = had.iter().any(|one| one.for_good && one.text == known);
        }
    }
    Judged {
        updates,
        what_she_had,
    }
}
