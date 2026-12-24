//! The form of a name that crosses between sides: an id, an object, a
//! reference. Her log's envelope (`myriad_persona_log::row`) and what a
//! memory points at ([`crate::memory`]) read names the same way, so the
//! rule is kept here, below both, and the log takes it from here.

/// Longest id, object, subject, audience or payload reference, in bytes.
pub const MAX_TOKEN_BYTES: usize = 512;

/// Whether `value` is a name as an envelope holds one: 1 to
/// [`MAX_TOKEN_BYTES`] bytes, no control character.
pub fn is_token(value: &str) -> bool {
    !value.is_empty() && value.len() <= MAX_TOKEN_BYTES && !value.chars().any(char::is_control)
}

/// The type of an object: the part before `:`.
pub fn object_type(object: &str) -> Option<&str> {
    let (kind, id) = object.split_once(':')?;
    let named = !kind.is_empty()
        && kind
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_');
    (named && !id.is_empty()).then_some(kind)
}
