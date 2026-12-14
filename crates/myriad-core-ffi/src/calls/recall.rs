//! What a turn brings of what she keeps: how near what is asked is to each
//! memory by meaning (`rank::cosine`). A platform keeps no copy.

use base64::Engine as _;
use myriad_agent_rules::memory::rank;
use serde::Deserialize;
use serde_json::{Value, json};

use super::input;
use crate::Failure;

/// A vector as an end stores it: each `f32` as four bytes, low byte first,
/// the bytes as base64. Empty, or not a whole number of them, is no vector.
fn vector(encoded: &str) -> Result<Vec<f32>, Failure> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map_err(|_| Failure::BadInput("a vector is base64".into()))?;
    if bytes.len() % 4 != 0 {
        return Err(Failure::BadInput(
            "a vector is four bytes to a number".into(),
        ));
    }
    Ok(bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| f32::from_le_bytes(*word))
        .collect())
}

/// `{left, right: [..]}` → `{cosine: [..]}`: the cosine of the angle
/// between `left` and each of `right`, in order (`rank::cosine`): 0 for two
/// that cannot be compared (not the same length, either empty, either all
/// zero), and for one holding a number that is none (not finite), which
/// JSON has no word for. Vectors are bytes, not JSON numbers: a turn
/// compares what is asked with every memory she keeps of them.
pub(super) fn cosine(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        left: String,
        right: Vec<String>,
    }
    let req: In = input(raw)?;
    let left = vector(&req.left)?;
    let cosine = req
        .right
        .iter()
        .map(|right| {
            let near = rank::cosine(&left, &vector(right)?);
            Ok(if near.is_finite() { near } else { 0.0 })
        })
        .collect::<Result<Vec<f64>, Failure>>()?;
    Ok(json!({ "cosine": cosine }))
}
