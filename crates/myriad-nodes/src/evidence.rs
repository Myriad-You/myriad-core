//! Whether a memory's evidence may leave this side (`memory.write`'s
//! `evidence`, `myriad_persona_log::payloads`).
//!
//! Evidence is her words or a small record of what a memory rests on, often
//! JSON with a tool's output in it: held to the rules her texts are held to
//! (no secret, no random-looking key), and beyond them to no local path
//! anywhere in it, not only at its start. Read as JSON when it is an object
//! or an array: each string in it is a text, its keys too, but for the ids
//! of what it grew from (`grewFrom[].id`, `myriad_merope::views`), held to
//! the rules ids are (no path, no key of a known shape; a digest reads as
//! random, so the random-run rule is not theirs).
//!
//! A host checks the evidence with this before it writes the memory and
//! writes it without evidence when it does not pass; on the wire, a row
//! whose evidence does not pass is kept back as a text's would be.

use serde_json::Value;

use crate::wire::{Why, keyed_text, local_path, secret};

/// Whether `evidence` may go out with its memory.
pub fn may_leave(evidence: &str) -> bool {
    check(evidence).is_ok()
}

/// Why `evidence` may not go out, if it may not.
pub(crate) fn check(evidence: &str) -> Result<(), Why> {
    match serde_json::from_str::<Value>(evidence) {
        Ok(value @ (Value::Object(_) | Value::Array(_))) => walk(&value),
        _ => text(evidence),
    }
}

fn walk(value: &Value) -> Result<(), Why> {
    match value {
        Value::String(words) => text(words),
        Value::Array(items) => items.iter().try_for_each(walk),
        Value::Object(fields) => fields.iter().try_for_each(|(key, value)| {
            text(key)?;
            match value {
                Value::Array(items) if key == "grewFrom" => items.iter().try_for_each(grew_from),
                _ => walk(value),
            }
        }),
        Value::Null | Value::Bool(_) | Value::Number(_) => Ok(()),
    }
}

/// One record a view grew from: its `id` is an id, the rest texts.
fn grew_from(item: &Value) -> Result<(), Why> {
    let Value::Object(fields) = item else {
        return walk(item);
    };
    fields.iter().try_for_each(|(key, value)| {
        text(key)?;
        match value {
            Value::String(id) if key == "id" => {
                if local_path(id) {
                    Err(Why::LocalRef)
                } else if keyed_text(id) {
                    Err(Why::Secret)
                } else {
                    Ok(())
                }
            }
            _ => walk(value),
        }
    })
}

fn text(words: &str) -> Result<(), Why> {
    if holds_path(words) || holds_path(&words.replace("\\/", "/")) {
        return Err(Why::LocalRef);
    }
    if secret(words) {
        return Err(Why::Secret);
    }
    Ok(())
}

/// Whether a local path starts anywhere in `words`: at its start or after a
/// space, a quote, a bracket, `=`, `,`, `;`, `:` or the like (so not inside
/// a word, as in 和/或, nor a URL's `//`), one of
///
/// - `~/` then more (a lone `~`, as in ~好的, is no path);
/// - `/`, a name, `/`, then more (`/Users/me`; one name alone, as in
///   `/help` or `/tmp`, is not taken for one);
/// - a drive, `C:\` or `C:/`, then more;
/// - `\\` then a name (a share);
///
/// or `file:/` anywhere.
fn holds_path(words: &str) -> bool {
    if words.to_ascii_lowercase().contains("file:/") {
        return true;
    }
    let chars: Vec<char> = words.chars().collect();
    let more = |at: usize| chars.get(at).is_some_and(|c| !c.is_whitespace());
    (0..chars.len()).any(|at| {
        if at > 0 && !boundary(chars[at - 1]) {
            return false;
        }
        match chars[at] {
            '~' => chars.get(at + 1) == Some(&'/') && more(at + 2),
            '/' => {
                let name = chars[at + 1..]
                    .iter()
                    .take_while(|c| path_char(**c))
                    .count();
                name > 0 && chars.get(at + 1 + name) == Some(&'/') && more(at + 2 + name)
            }
            '\\' => {
                chars.get(at + 1) == Some(&'\\') && chars.get(at + 2).is_some_and(|c| path_char(*c))
            }
            drive if drive.is_ascii_alphabetic() => {
                chars.get(at + 1) == Some(&':')
                    && matches!(chars.get(at + 2), Some('\\' | '/'))
                    && chars
                        .get(at + 3)
                        .is_some_and(|c| *c != '/' && !c.is_whitespace())
            }
            _ => false,
        }
    })
}

/// A character a path may start right after.
fn boundary(c: char) -> bool {
    c.is_whitespace()
        || matches!(
            c,
            '"' | '\''
                | '`'
                | '('
                | '['
                | '{'
                | '<'
                | '='
                | ','
                | ';'
                | ':'
                | '|'
                | '，'
                | '。'
                | '、'
                | '；'
                | '：'
                | '（'
                | '「'
                | '『'
                | '【'
                | '《'
                | '“'
                | '‘'
        )
}

/// A character of one name in a path.
fn path_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '~' | '@' | '+')
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// A path or a key anywhere in it keeps it home: in JSON a tool's output
    /// put in, as much as in words.
    #[test]
    fn a_path_or_a_key_anywhere_keeps_it_home() {
        let tool = json!({"tool": "read", "output": "读到了 /Users/me/notes/plan.md 的第三段"});
        assert_eq!(check(&tool.to_string()), Err(Why::LocalRef));
        let escaped = r#"{"output":"saved to \\/Users\\/me\\/a.txt"}"#;
        assert_eq!(check(escaped), Err(Why::LocalRef));
        let token =
            json!({"done": ["拿到了", "拿到了 3f9a2b7c4d1e8f6a0b5c9d2e7f4a1b8c3d6e9f0a11223344"]});
        assert_eq!(check(&token.to_string()), Err(Why::Secret));
        for words in [
            "她说放在 ~/Documents/旧照片 里",
            "cwd=/tmp/build/out",
            "路径：/Users/me/x",
            "打开了 C:\\Users\\me\\a.txt",
            "在 \\\\nas\\photos 里",
            "file:///Users/me/a.md",
            "~/x",
            "/Users/me/a",
        ] {
            assert_eq!(check(words), Err(Why::LocalRef), "{words}");
        }
        // A key of a known shape, wherever.
        let key = json!({"grewFrom": [{"id": "sk-proj-AbCdEfGhIjKlMnOpQrStUvWxYz0123456789", "what": "x"}]});
        assert_eq!(check(&key.to_string()), Err(Why::Secret));
    }

    /// Her words pass, a `~` or `/` that starts no path too; the ids of
    /// what a view grew from pass though a digest reads as random.
    #[test]
    fn words_and_the_ids_it_grew_from_go() {
        for words in [
            "他说周末想去海边，还说要带上那台旧相机。",
            "~好的，那就这样",
            "~",
            "/ 那句我记得",
            "/help 是什么意思",
            "和/或",
            "12/15 见",
            "看 https://example.com/a/b 那篇",
            "/tmp",
            "",
        ] {
            assert_eq!(check(words), Ok(()), "{words}");
        }
        let view = json!({
            "about": "person:12",
            "changed": "她更信他了",
            "grewFrom": [
                {"id": "memory:3b1f9a2c0d4e5f60718293a4b5c6d7e8", "what": "他守了约"},
                {"id": "0123456789abcdef0123456789abcdef", "what": "又一次"}
            ],
            "was": "半信半疑"
        });
        assert_eq!(check(&view.to_string()), Ok(()));
        // The same digest as words is a random run.
        let loose = json!({"what": "0123456789abcdef0123456789abcdef"});
        assert_eq!(check(&loose.to_string()), Err(Why::Secret));
        // A path is no id.
        let path = json!({"grewFrom": [{"id": "record:/Users/me/s.jsonl", "what": "x"}]});
        assert_eq!(check(&path.to_string()), Err(Why::LocalRef));
        assert!(may_leave("记得"));
        assert!(!may_leave("~/x"));
    }
}
