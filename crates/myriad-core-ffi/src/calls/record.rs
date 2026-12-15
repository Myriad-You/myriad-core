//! One memory as it is kept (`myriad_memory::record`), the table of where
//! memories come from (`sources`) and which fade past the limit (`fade`).
//! What comes in is what people said, so a refusal quotes none of it.

use chrono::{DateTime, FixedOffset};
use myriad_agent_rules::Concept;
use myriad_memory::{fade, record, sources};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Nothing, at, opt_at, quiet_input};
use crate::Failure;

fn words(kinds: &[record::Kind]) -> Vec<&'static str> {
    kinds.iter().map(|kind| kind.as_str()).collect()
}

/// `{}` → `{maxActive, contentChars, concepts, aliases, conceptChars,
/// evidenceChars, reasonChars, importanceUnsaid, kinds, aboutPerson,
/// forWork, shortNote}`.
pub(super) fn limits(raw: &[u8]) -> Result<Value, Failure> {
    let Nothing {} = quiet_input(raw)?;
    Ok(json!({
        "maxActive": record::MAX_ACTIVE,
        "contentChars": record::MAX_CONTENT_CHARS,
        "concepts": record::MAX_CONCEPTS,
        "aliases": record::MAX_ALIASES,
        "conceptChars": record::MAX_CONCEPT_CHARS,
        "evidenceChars": record::MAX_EVIDENCE_CHARS,
        "reasonChars": record::MAX_REASON_CHARS,
        "importanceUnsaid": record::IMPORTANCE_UNSAID,
        "kinds": words(&record::Kind::ALL),
        "aboutPerson": words(&record::Kind::ABOUT_PERSON),
        "forWork": words(&record::Kind::FOR_WORK),
        "shortNote": record::SHORT_NOTE_SOURCE,
    }))
}

/// `{kind, content, concepts?, importance?, evidence?}` →
/// `{record: {kind, content, concepts, importance, evidence} | null,
/// refused: "empty" | "unknown_kind" | null}`.
pub(super) fn check(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        kind: String,
        content: String,
        #[serde(default)]
        concepts: Vec<Concept>,
        #[serde(default)]
        importance: Option<f64>,
        #[serde(default)]
        evidence: Option<String>,
    }
    let req: In = quiet_input(raw)?;
    Ok(
        match record::check(
            &req.kind,
            &req.content,
            req.concepts,
            req.importance,
            req.evidence.as_deref(),
        ) {
            Ok(checked) => json!({
                "record": {
                    "kind": checked.kind.as_str(),
                    "content": checked.content,
                    "concepts": checked.concepts,
                    "importance": checked.importance,
                    "evidence": checked.evidence,
                },
                "refused": null,
            }),
            Err(refused) => json!({ "record": null, "refused": refused.as_str() }),
        },
    )
}

/// `{concepts}` → `{concepts}`.
pub(super) fn clean_concepts(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        concepts: Vec<Concept>,
    }
    let req: In = quiet_input(raw)?;
    Ok(json!({ "concepts": record::clean_concepts(req.concepts) }))
}

/// `{evidence}` → `{evidence}`.
pub(super) fn bounded_evidence(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        evidence: String,
    }
    let req: In = quiet_input(raw)?;
    Ok(json!({ "evidence": record::bounded_evidence(&req.evidence) }))
}

/// `{evidence}` → `{ok}`: whether a memory's evidence may go out with it
/// (`myriad_nodes::evidence::may_leave`). A host asks before it writes the
/// memory and writes it without evidence when not.
pub(super) fn evidence_may_leave(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        evidence: String,
    }
    let req: In = quiet_input(raw)?;
    Ok(json!({ "ok": myriad_nodes::evidence::may_leave(&req.evidence) }))
}

/// `{}` → `{sources: [{source, kept, concepts}], keptApart, ownSaid,
/// holdsBack}`.
pub(super) fn sources(raw: &[u8]) -> Result<Value, Failure> {
    let Nothing {} = quiet_input(raw)?;
    let table: Vec<Value> = sources::TABLE
        .iter()
        .map(|row| {
            json!({
                "source": row.name,
                "kept": row.kept.as_str(),
                "concepts": row.concepts,
            })
        })
        .collect();
    Ok(json!({
        "sources": table,
        "keptApart": sources::KEPT_APART,
        "ownSaid": sources::OWN_SAID,
        "holdsBack": sources::HOLDS_BACK,
    }))
}

fn fixed(micros: i64) -> Result<DateTime<FixedOffset>, Failure> {
    Ok(at(micros)?.fixed_offset())
}

/// `{rows: [{id, source, origin?, importance?, createdAt, accessCount,
/// lastAccessedAt?}], now, onlyOrigin?, shortNotes}` → `{fade: [id]}`.
pub(super) fn fade_excess(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Row {
        id: String,
        source: String,
        #[serde(default)]
        origin: Option<String>,
        #[serde(default)]
        importance: Option<f64>,
        created_at: i64,
        access_count: i32,
        #[serde(default)]
        last_accessed_at: Option<i64>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct In {
        rows: Vec<Row>,
        now: i64,
        #[serde(default)]
        only_origin: Option<String>,
        short_notes: bool,
    }
    let req: In = quiet_input(raw)?;
    let rows = req
        .rows
        .iter()
        .map(|row| {
            Ok(fade::Row {
                id: &row.id,
                source: &row.source,
                origin: row.origin.as_deref(),
                // JSON carries no not-a-number: a row whose importance is
                // none is given without it, and ranks as the site ranks one.
                importance: row.importance.unwrap_or(f64::NAN),
                created_at: fixed(row.created_at)?,
                access_count: row.access_count,
                last_accessed_at: opt_at(row.last_accessed_at)?.map(|last| last.fixed_offset()),
            })
        })
        .collect::<Result<Vec<_>, Failure>>()?;
    let whose = fade::Whose {
        origin: req.only_origin.as_deref(),
        short_notes: req.short_notes,
    };
    Ok(json!({ "fade": fade::excess(&rows, fixed(req.now)?, whose) }))
}
