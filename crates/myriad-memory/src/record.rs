//! What one memory is: its kinds, who said it, how much of each part is
//! kept, and how what is about to be kept is cleaned. From the site's
//! `memory/unified.rs`, unchanged; the row itself, where it is stored and
//! whether the same words are held already stay with the host.

use myriad_agent_rules::Concept;
pub use myriad_agent_rules::memory::rank::{
    MAX_CONTENT_CHARS, SHORT_NOTE_SOURCE, normalize_content,
};

/// Active rows kept per person. Past this, the least important and least
/// recently used rows fade (see [`crate::fade`]): excluded from recall, free
/// to be learned again.
pub const MAX_ACTIVE: u64 = 1000;
/// A memory is about a few things, not a topic list.
pub const MAX_CONCEPTS: usize = 5;
pub const MAX_ALIASES: usize = 5;
pub const MAX_CONCEPT_CHARS: usize = 24;
/// Evidence is a quote or a small record of what it was, not the material
/// (kept below, where her log bounds a memory's evidence by it too).
pub use myriad_persona_sync::memory::MAX_EVIDENCE_CHARS;
/// Why a row was retired is a word: `superseded`, `deleted`, `faded`.
pub const MAX_REASON_CHARS: usize = 16;
/// How much a memory matters when what wrote it gave no number.
pub const IMPORTANCE_UNSAID: f64 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Something true about the person ("works nights", "has a cat").
    Fact,
    /// What the person likes or wants done a certain way.
    Preference,
    /// How a kind of task went wrong and what to do instead.
    Lesson,
    /// A way of doing a task that worked.
    Pattern,
    /// A day of her own life, told by her. Belongs to no one else and names
    /// no one.
    Narrative,
    /// Something she found out on her own, in her own words. Kept with the
    /// audience of the conversation that made her curious.
    Knowledge,
    /// Something Work did for the person: what was asked and how it ended,
    /// with the run's record as evidence. One per finished run; recalled
    /// only when what is asked now names it.
    Done,
}

impl Kind {
    pub const ALL: [Self; 7] = [
        Self::Fact,
        Self::Preference,
        Self::Lesson,
        Self::Pattern,
        Self::Narrative,
        Self::Knowledge,
        Self::Done,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fact => "fact",
            Self::Preference => "preference",
            Self::Lesson => "lesson",
            Self::Pattern => "pattern",
            Self::Narrative => "narrative",
            Self::Knowledge => "knowledge",
            Self::Done => "done",
        }
    }

    /// The kind stored as `word`; none for a word that names no kind.
    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == word)
    }

    /// Everything a person told us about themselves.
    pub const ABOUT_PERSON: [Self; 2] = [Self::Fact, Self::Preference];
    /// How Work should go about things for this person.
    pub const FOR_WORK: [Self; 4] = [Self::Preference, Self::Fact, Self::Lesson, Self::Pattern];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speaker {
    User,
    Agent,
}

impl Speaker {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Agent => "agent",
        }
    }
}

fn clean_name(text: &str) -> Option<String> {
    let text: String = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(MAX_CONCEPT_CHARS)
        .collect();
    // A lone Latin letter or digit would match inside almost anything.
    let meaningful = text.chars().filter(|ch| ch.is_alphanumeric()).count() >= 2
        || text
            .chars()
            .any(|ch| ch.is_alphanumeric() && !ch.is_ascii());
    meaningful.then_some(text)
}

/// Trim, cap and de-duplicate model-written concepts. Order is kept.
pub fn clean_concepts(raw: Vec<Concept>) -> Vec<Concept> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for concept in raw {
        let Some(name) = clean_name(&concept.name) else {
            continue;
        };
        if !seen.insert(name.to_lowercase()) {
            continue;
        }
        let mut aliases: Vec<String> = Vec::new();
        for alias in concept.aliases.iter().filter_map(|alias| clean_name(alias)) {
            let key = alias.to_lowercase();
            if key != name.to_lowercase() && !aliases.iter().any(|kept| kept.to_lowercase() == key)
            {
                aliases.push(alias);
            }
            if aliases.len() == MAX_ALIASES {
                break;
            }
        }
        out.push(Concept { name, aliases });
        if out.len() == MAX_CONCEPTS {
            break;
        }
    }
    out
}

/// Evidence as kept: whole, since a record cut mid-way cannot be read back.
/// Past the cap, a JSON object loses its largest fields (never `key` or
/// `thing`, what it is) until it fits; anything else is cut.
pub fn bounded_evidence(evidence: &str) -> String {
    if evidence.chars().count() <= MAX_EVIDENCE_CHARS {
        return evidence.to_string();
    }
    if let Ok(serde_json::Value::Object(mut record)) = serde_json::from_str(evidence) {
        // Each field written once: how long it is by itself, and what it
        // takes of the whole (`"field":value,`).
        let mut whole = 1;
        let mut fields: Vec<(usize, String, usize)> = Vec::new();
        for (field, value) in &record {
            let value = value.to_string();
            let takes = serde_json::Value::from(field.as_str())
                .to_string()
                .chars()
                .count()
                + value.chars().count()
                + 2;
            whole += takes;
            if !matches!(field.as_str(), "key" | "thing") {
                fields.push((value.len(), field.clone(), takes));
            }
        }
        // The largest last, of two as large the one named later.
        fields.sort_unstable();
        while whole > MAX_EVIDENCE_CHARS
            && let Some((_, field, takes)) = fields.pop()
        {
            record.remove(&field);
            whole -= takes;
        }
        let text = serde_json::Value::Object(record).to_string();
        if text.chars().count() <= MAX_EVIDENCE_CHARS {
            return text;
        }
    }
    evidence.chars().take(MAX_EVIDENCE_CHARS).collect()
}

/// How much a memory matters, as kept: within 0 and 1.
pub fn importance(given: f64) -> f64 {
    given.clamp(0.0, 1.0)
}

/// Why a row was retired, as kept.
pub fn reason(given: &str) -> String {
    given.chars().take(MAX_REASON_CHARS).collect()
}

/// What is about to be kept, cleaned: the parts of a row its writer gave.
#[derive(Debug, Clone, PartialEq)]
pub struct Checked {
    pub kind: Kind,
    pub content: String,
    pub concepts: Vec<Concept>,
    pub importance: f64,
    pub evidence: Option<String>,
}

/// Why nothing is kept of what was given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// Nothing is left of its text: not an error, there is nothing to keep.
    Empty,
    /// Its kind is none of [`Kind::ALL`].
    UnknownKind,
}

impl Refused {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::UnknownKind => "unknown_kind",
        }
    }
}

/// One memory as it would be kept: its text collapsed and capped
/// ([`normalize_content`]), its concepts cleaned, its evidence bounded, how
/// much it matters within 0 and 1 ([`IMPORTANCE_UNSAID`] when no number was
/// given). Text with nothing left is told before a kind that is none: an
/// empty memory is passed over whatever it was called.
pub fn check(
    kind: &str,
    content: &str,
    concepts: Vec<Concept>,
    matters: Option<f64>,
    evidence: Option<&str>,
) -> Result<Checked, Refused> {
    let content = normalize_content(content);
    if content.is_empty() {
        return Err(Refused::Empty);
    }
    let kind = Kind::named(kind).ok_or(Refused::UnknownKind)?;
    Ok(Checked {
        kind,
        content,
        concepts: clean_concepts(concepts),
        importance: matters.map_or(IMPORTANCE_UNSAID, importance),
        evidence: evidence.map(bounded_evidence),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn concept(name: &str, aliases: &[&str]) -> Concept {
        Concept {
            name: name.into(),
            aliases: aliases.iter().map(|alias| alias.to_string()).collect(),
        }
    }

    #[test]
    fn every_kind_is_named_by_its_own_word_and_no_other() {
        for kind in Kind::ALL {
            assert_eq!(Kind::named(kind.as_str()), Some(kind));
        }
        assert_eq!(Kind::named("Fact"), None);
        assert_eq!(Kind::named(""), None);
    }

    #[test]
    fn concepts_are_trimmed_capped_and_said_once() {
        let cleaned = clean_concepts(vec![
            concept("  猫  咪 ", &["喵", "猫 咪", "Cat", "cat", "a"]),
            concept("猫 咪", &["又一次"]),
            concept("x", &[]),
            concept(&"长".repeat(40), &[]),
        ]);
        assert_eq!(
            cleaned,
            vec![
                concept("猫 咪", &["喵", "Cat"]),
                concept(&"长".repeat(MAX_CONCEPT_CHARS), &[]),
            ]
        );
        let many: Vec<Concept> = (0..9)
            .map(|one| concept(&format!("概念{one}"), &["一", "二", "三", "四", "五", "六"]))
            .collect();
        let cleaned = clean_concepts(many);
        assert_eq!(cleaned.len(), MAX_CONCEPTS);
        assert_eq!(cleaned[0].aliases.len(), MAX_ALIASES);
    }

    /// As it was first written: the whole made again for each field let go.
    fn one_at_a_time(evidence: &str) -> String {
        if evidence.chars().count() <= MAX_EVIDENCE_CHARS {
            return evidence.to_string();
        }
        if let Ok(serde_json::Value::Object(mut record)) = serde_json::from_str(evidence) {
            loop {
                let text = serde_json::Value::Object(record.clone()).to_string();
                if text.chars().count() <= MAX_EVIDENCE_CHARS {
                    return text;
                }
                let largest = record
                    .iter()
                    .filter(|(field, _)| !matches!(field.as_str(), "key" | "thing"))
                    .max_by_key(|(_, value)| value.to_string().len())
                    .map(|(field, _)| field.clone());
                let Some(field) = largest else { break };
                record.remove(&field);
            }
        }
        evidence.chars().take(MAX_EVIDENCE_CHARS).collect()
    }

    #[test]
    fn evidence_is_cut_to_the_same_bytes_as_field_by_field() {
        let mut given: Vec<serde_json::Value> = Vec::new();
        // As large as each other, in one, two and three bytes a letter, and
        // names and values that are written longer than they are.
        for (letters, long) in [("a", 900), ("é", 450), ("猫", 330), ("\"\n", 260)] {
            let mut record = serde_json::Map::new();
            for at in 0..12 {
                record.insert(format!("字段\"{at}"), letters.repeat(long + at % 3).into());
            }
            record.insert("key".into(), "run_1".into());
            given.push(record.into());
        }
        // Around the cap, a letter at a time.
        for more in 0..12 {
            let long = MAX_EVIDENCE_CHARS / 2 - 12 + more;
            given
                .push(serde_json::json!({"a": "x".repeat(long), "b": "猫".repeat(long), "n": 1.5}));
            given.push(serde_json::json!({"key": "x".repeat(MAX_EVIDENCE_CHARS - 14 + more), "b": [1, {"c": null}]}));
        }
        given.push(serde_json::json!({"key": "x".repeat(5000), "thing": "y", "b": "z"}));
        given.push(serde_json::json!(["x".repeat(5000)]));
        for record in given {
            let text = record.to_string();
            assert_eq!(
                bounded_evidence(&text),
                one_at_a_time(&text),
                "{}",
                &text[..40]
            );
        }
    }

    #[test]
    fn evidence_of_very_many_fields_is_cut_at_once() {
        let record: serde_json::Map<String, serde_json::Value> = (0..40_000)
            .map(|at| (format!("f{at}"), "短".repeat(at % 9).into()))
            .collect();
        let text = serde_json::Value::Object(record).to_string();
        let started = std::time::Instant::now();
        assert!(bounded_evidence(&text).chars().count() <= MAX_EVIDENCE_CHARS);
        // Made again for each field this takes many minutes.
        assert!(started.elapsed() < std::time::Duration::from_secs(20));
    }

    #[test]
    fn evidence_past_the_cap_loses_its_largest_fields_but_never_what_it_is() {
        let short = "他说：周六去爬山";
        assert_eq!(bounded_evidence(short), short);
        let record = serde_json::json!({
            "key": "run_1", "thing": "x".repeat(3000), "log": "y".repeat(3000), "note": "短",
        });
        let kept: serde_json::Value =
            serde_json::from_str(&bounded_evidence(&record.to_string())).unwrap();
        assert_eq!(
            kept,
            serde_json::json!({ "key": "run_1", "thing": "x".repeat(3000), "note": "短" })
        );
        let plain = "字".repeat(MAX_EVIDENCE_CHARS + 10);
        assert_eq!(bounded_evidence(&plain).chars().count(), MAX_EVIDENCE_CHARS);
    }

    #[test]
    fn what_is_kept_is_cleaned_and_nothing_is_kept_of_nothing() {
        let checked = check(
            "fact",
            &format!("  养了\n一只猫 {}", "啊".repeat(500)),
            vec![concept("猫", &[])],
            Some(1.7),
            Some("养了一只猫"),
        )
        .unwrap();
        assert_eq!(checked.kind, Kind::Fact);
        assert_eq!(checked.content.chars().count(), MAX_CONTENT_CHARS);
        assert!(checked.content.starts_with("养了 一只猫 啊"));
        assert_eq!(checked.importance, 1.0);
        assert_eq!(checked.evidence.as_deref(), Some("养了一只猫"));
        assert_eq!(
            check("fact", "x", vec![], None, None).unwrap().importance,
            IMPORTANCE_UNSAID
        );
        assert_eq!(
            check("nothing", " \n ", vec![], None, None),
            Err(Refused::Empty)
        );
        assert_eq!(
            check("nothing", "x", vec![], None, None),
            Err(Refused::UnknownKind)
        );
        assert_eq!(reason("superseded_by_another"), "superseded_by_an");
    }
}
