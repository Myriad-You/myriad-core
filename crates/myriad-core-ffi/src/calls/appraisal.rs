//! Judging what was just said to her for how it moves her
//! (`myriad_merope::appraisal`): the prompt, the answer's shape and reading,
//! and the input it is given. A platform keeps no copy of any of it.

use myriad_merope::appraisal::{self, Hint, Input, Said};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Nothing, input, text};
use crate::Failure;

/// `{}` → `{text}`: the prompt.
pub(super) fn system(raw: &[u8]) -> Result<Value, Failure> {
    let Nothing {} = input(raw)?;
    Ok(text(Some(appraisal::SYSTEM.to_string())))
}

/// `{}` → `{name, schema}`: the answer's shape.
pub(super) fn schema(raw: &[u8]) -> Result<Value, Failure> {
    let Nothing {} = input(raw)?;
    Ok(json!({ "name": appraisal::SCHEMA_NAME, "schema": appraisal::schema() }))
}

/// `{}` → `{callWithinSeconds, totalWithinSeconds, historyChars, saidChars,
/// rememberedKept, rememberedChars}`: how long it may take, and how much of
/// the talk and of what she remembers goes in.
pub(super) fn limits(raw: &[u8]) -> Result<Value, Failure> {
    let Nothing {} = input(raw)?;
    Ok(json!({
        "callWithinSeconds": appraisal::CALL_WITHIN.as_secs_f64(),
        "totalWithinSeconds": appraisal::TOTAL_WITHIN.as_secs_f64(),
        "historyChars": appraisal::HISTORY_CHARS,
        "saidChars": appraisal::SAID_CHARS,
        "rememberedKept": appraisal::REMEMBERED_KEPT,
        "rememberedChars": appraisal::REMEMBERED_CHARS,
    }))
}

/// `{userText, history: [{role, text}], mood, arousal, name?, personality?,
/// remembered, sentImages}` → `{input}`: what the judgment is given, already
/// cut and in the order it is sent.
pub(super) fn build(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct In {
        user_text: String,
        history: Vec<Said>,
        mood: f64,
        arousal: f64,
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        personality: Option<String>,
        remembered: Vec<String>,
        sent_images: usize,
    }
    let req: In = input(raw)?;
    let built = Input::new(
        &req.user_text,
        &req.history,
        req.mood,
        req.arousal,
        req.sent_images,
    )
    .with_persona(req.name.as_deref(), req.personality.as_deref())
    .with_remembered(&req.remembered);
    Ok(json!({ "input": built }))
}

/// `{output}` → `{valence, arousal}`, or `null` when it is not exactly that.
pub(super) fn read(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        output: String,
    }
    let req: In = input(raw)?;
    Ok(match Hint::parse(&req.output) {
        None => Value::Null,
        Some(hint) => json!({ "valence": hint.valence, "arousal": hint.arousal }),
    })
}
