//! Whether a memory's evidence may leave this side (`memory.write`'s
//! `evidence`, `myriad_persona_log::payloads`).
//!
//! Evidence is her words or a small record of what a memory rests on, often
//! JSON with a tool's output in it: held to the rules her texts are held to
//! (no secret, no random-looking key), and beyond them to no local path
//! anywhere in it, not only at its start. The whole of it is held to the
//! known-key rule too, as the wire holds every string of a body
//! (`{"password":"…"}` is a key only whole). Read as JSON when it is an
//! object or an array with no key twice (one twice would hide the first
//! from the reading; such evidence is read whole as words): each string in
//! it is a text, its keys too, but for the ids of what it grew from (the
//! top level's `grewFrom[].id`, `myriad_merope::views`; a want's and a
//! question's `grewFrom` lists the ids alone): one written as the hosts
//! write a memory's id passes though a digest reads as random (`row_id`),
//! and anything else there is a text like the rest.
//!
//! A host checks the evidence with this before it writes the memory and
//! writes it without evidence when it does not pass; on the wire, a row
//! whose evidence does not pass is kept back as a text's would be, by this
//! same check: what passes here is never kept back for its evidence there.

use std::collections::HashSet;

use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::Value;

use crate::wire::{Why, keyed_text, secret};

/// Whether `evidence` may go out with its memory.
pub fn may_leave(evidence: &str) -> bool {
    check(evidence).is_ok()
}

/// Why `evidence` may not go out, if it may not: the one check a host's
/// and the wire's (`crate::wire`) both are.
pub(crate) fn check(evidence: &str) -> Result<(), Why> {
    let once = serde_json::from_str::<Once>(evidence).is_ok();
    match serde_json::from_str::<Value>(evidence) {
        Ok(value @ (Value::Object(_) | Value::Array(_))) if once => walk(&value, true)?,
        _ => text(evidence)?,
    }
    // Whole, as the wire reads every string of a body: a key and its value
    // apart are no key, together they may be.
    if keyed_text(evidence) {
        return Err(Why::Secret);
    }
    Ok(())
}

/// `top`: the evidence itself, whose `grewFrom` holds ids.
fn walk(value: &Value, top: bool) -> Result<(), Why> {
    match value {
        Value::String(words) => text(words),
        Value::Array(items) => items.iter().try_for_each(|item| walk(item, false)),
        Value::Object(fields) => fields.iter().try_for_each(|(key, value)| {
            text(key)?;
            match value {
                Value::Array(items) if top && key == "grewFrom" => {
                    items.iter().try_for_each(grew_from)
                }
                _ => walk(value, false),
            }
        }),
        Value::Null | Value::Bool(_) | Value::Number(_) => Ok(()),
    }
}

/// JSON with no key twice in any one object.
struct Once;

impl<'de> Deserialize<'de> for Once {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(OnceVisitor)
    }
}

struct OnceVisitor;

impl<'de> Visitor<'de> for OnceVisitor {
    type Value = Once;

    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("JSON with no key twice")
    }

    fn visit_bool<E: de::Error>(self, _: bool) -> Result<Once, E> {
        Ok(Once)
    }

    fn visit_i64<E: de::Error>(self, _: i64) -> Result<Once, E> {
        Ok(Once)
    }

    fn visit_u64<E: de::Error>(self, _: u64) -> Result<Once, E> {
        Ok(Once)
    }

    fn visit_f64<E: de::Error>(self, _: f64) -> Result<Once, E> {
        Ok(Once)
    }

    fn visit_str<E: de::Error>(self, _: &str) -> Result<Once, E> {
        Ok(Once)
    }

    fn visit_unit<E: de::Error>(self) -> Result<Once, E> {
        Ok(Once)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Once, A::Error> {
        while seq.next_element::<Once>()?.is_some() {}
        Ok(Once)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Once, A::Error> {
        let mut seen = HashSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if !seen.insert(key) {
                return Err(de::Error::custom("a key twice"));
            }
            map.next_value::<Once>()?;
        }
        Ok(Once)
    }
}

/// One record a view grew from: its `id` is an id, the rest texts. One a
/// want or a question grew from is its id alone.
fn grew_from(item: &Value) -> Result<(), Why> {
    match item {
        Value::String(id) => id_or_text(id),
        Value::Object(fields) => fields.iter().try_for_each(|(key, value)| {
            text(key)?;
            match value {
                Value::String(id) if key == "id" => id_or_text(id),
                _ => walk(value, false),
            }
        }),
        _ => walk(item, false),
    }
}

/// A memory's id, or words like any other.
fn id_or_text(words: &str) -> Result<(), Why> {
    if row_id(words) { Ok(()) } else { text(words) }
}

/// The kinds the site names its memories with (`mem_…` a person's, `own_…`
/// hers, `grp_…` a group's). A kind a host starts writing is added here.
const KINDS: [&str; 3] = ["mem_", "own_", "grp_"];

/// Whether `words` is the id of one of her memories as the hosts write them,
/// and nothing else: one of [`KINDS`] then a UUID without its dashes, in
/// lower case (the site), or a UUID with its dashes (the Mac). A bare run of
/// 32 digits or one behind any other word is no id: keys look like that.
fn row_id(words: &str) -> bool {
    let hex = |run: &str, len: usize| {
        run.len() == len && run.bytes().all(|byte| byte.is_ascii_hexdigit())
    };
    if let Some(digest) = KINDS.iter().find_map(|kind| words.strip_prefix(kind)) {
        return hex(digest, 32) && !digest.bytes().any(|byte| byte.is_ascii_uppercase());
    }
    let runs: Vec<&str> = words.split('-').collect();
    runs.len() == 5
        && runs
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(run, len)| hex(run, len))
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

/// Whether a local path starts anywhere in `words`: at its start or after
/// anything that cannot be part of a name in a path (a space, a quote, a
/// bracket, `:`, a Chinese character as in 读了/Users/me…), one of
///
/// - `~/` then more (a lone `~`, as in ~好的, is no path);
/// - `/`, a name, `/`, then more (`/Users/me`; one name alone, as in
///   `/help` or `/tmp`, is not taken for one, nor 和/或 whose 或 is no
///   name, nor `12/15` or a URL's path, which follow a name);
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

/// A character a path may start right after: one that is no part of a
/// name in a path, nor a `/`.
fn boundary(c: char) -> bool {
    !(path_char(c) || c == '/')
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
            // Right after a Chinese character or a mark.
            "读了/Users/me/plan.md",
            "放在~/Documents/x里",
            "看——/Users/me/a",
            "好！/Users/me/a",
            "（见）/Users/me/a",
            "*~/notes/a",
            ">/tmp/out/a",
        ] {
            assert_eq!(check(words), Err(Why::LocalRef), "{words}");
        }
        let saved = json!({"output": "已保存到/Users/hitomi/a.md"});
        assert_eq!(check(&saved.to_string()), Err(Why::LocalRef));
        // A key of a known shape, wherever.
        let key = json!({"grewFrom": [{"id": "sk-proj-AbCdEfGhIjKlMnOpQrStUvWxYz0123456789", "what": "x"}]});
        assert_eq!(check(&key.to_string()), Err(Why::Secret));
        // A key only whole: its name and its value apart are words.
        for whole in [
            r#"{"password":"hunter22"}"#,
            r#"{"session_token":"abcdef123"}"#,
        ] {
            assert!(keyed_text(whole), "{whole}");
            assert_eq!(check(whole), Err(Why::Secret), "{whole}");
        }
    }

    /// A key twice hides the first from a JSON reading: such evidence is
    /// read whole as words.
    #[test]
    fn a_key_twice_is_read_whole() {
        let twice = r#"{"q":"放在 /Users/me/x","q":"好"}"#;
        assert_eq!(
            serde_json::from_str::<Value>(twice).unwrap()["q"],
            "好",
            "a reading keeps the last"
        );
        assert_eq!(check(twice), Err(Why::LocalRef));
        let deeper = r#"{"a":{"q":"commit 9fQ2","q":"好"},"b":[{"x":1,"x":2}]}"#;
        assert!(serde_json::from_str::<Once>(deeper).is_err());
        assert!(serde_json::from_str::<Once>(r#"{"a":{"q":1},"b":{"q":2}}"#).is_ok());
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
            "看https://example.com/a/b",
            "和/或、是/否",
            "TCP/IP/UDP",
            "1/2/3 都行",
            "放在/tmp里",
            "/tmp",
            "",
        ] {
            assert_eq!(check(words), Ok(()), "{words}");
        }
        let view = json!({
            "about": "person:12",
            "changed": "她更信他了",
            "grewFrom": [
                {"id": "mem_3b1f9a2c0d4e5f60718293a4b5c6d7e8", "what": "他守了约"},
                {"id": "0C2573A2-514B-3B8E-C39D-DB60F133E266", "what": "又一次"}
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
        // Only the evidence's own grewFrom holds ids: one deeper is words.
        let deeper =
            json!({"output": {"grewFrom": [{"id": "own_0123456789abcdef0123456789abcdef"}]}});
        assert_eq!(check(&deeper.to_string()), Err(Why::Secret));
        let listed = json!([{"grewFrom": [{"id": "own_0123456789abcdef0123456789abcdef"}]}]);
        assert_eq!(check(&listed.to_string()), Err(Why::Secret));
        assert!(may_leave("记得"));
        assert!(!may_leave("~/x"));
    }

    /// A want or a question of hers names the rows it grew from by their ids
    /// alone: they pass as a view's do. What is no row's id is words, there
    /// too.
    #[test]
    fn rows_named_by_their_ids_alone_go() {
        let want = json!({
            "why": "他说起过",
            "grewFrom": [
                "own_0c2573a2514b3b8ec39ddb60f133e266",
                "mem_3b1f9a2c0d4e5f60718293a4b5c6d7e8",
                "grp_3b1f9a2c0d4e5f60718293a4b5c6d7e8",
                "0C2573A2-514B-3B8E-C39D-DB60F133E266",
                "first_words"
            ]
        });
        assert_eq!(check(&want.to_string()), Ok(()));
        for (words, why) in [
            (
                "拿到了 3f9a2b7c4d1e8f6a0b5c9d2e7f4a1b8c3d6e9f0a11223344",
                Why::Secret,
            ),
            (
                "3f9a2b7c4d1e8f6a0b5c9d2e7f4a1b8c3d6e9f0a11223344",
                Why::Secret,
            ),
            ("sk-proj-AbCdEfGhIjKlMnOpQrStUvWxYz0123456789", Why::Secret),
            ("/Users/me/notes/plan.md", Why::LocalRef),
            // The shape of an id with no kind of hers, or another word
            // before it, is a key's as well.
            ("0c2573a2514b3b8ec39ddb60f133e266", Why::Secret),
            ("token_0c2573a2514b3b8ec39ddb60f133e266", Why::Secret),
            ("key:0c2573a2514b3b8ec39ddb60f133e266", Why::Secret),
            ("memory:mem_0c2573a2514b3b8ec39ddb60f133e266", Why::Secret),
            ("record:/Users/me/s.jsonl", Why::LocalRef),
            ("看了/Users/me/s.jsonl", Why::LocalRef),
        ] {
            // The same rule for an id a view names and one listed alone.
            for grew_from in [json!([words]), json!([{"id": words, "what": "x"}])] {
                let evidence = json!({"why": "x", "grewFrom": grew_from});
                assert_eq!(check(&evidence.to_string()), Err(why), "{words}");
            }
        }
        // A key shaped like an id is a key, written out or escaped.
        for key in [
            concat!("sk_", "live_3f9a2b7c4d1e8f6a0b5c9d2e7f4a1b8c"),
            "\\u0073k_live_3f9a2b7c4d1e8f6a0b5c9d2e7f4a1b8c",
        ] {
            let evidence = format!(r#"{{"why":"x","grewFrom":["{key}"]}}"#);
            assert_eq!(check(&evidence), Err(Why::Secret), "{key}");
        }
        // Only there: the same id anywhere else reads as random.
        let loose = json!({"why": "own_0c2573a2514b3b8ec39ddb60f133e266"});
        assert_eq!(check(&loose.to_string()), Err(Why::Secret));
    }
}
