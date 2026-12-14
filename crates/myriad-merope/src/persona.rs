use serde_json::{Map, Value, json};

use crate::sanitize_onboarding_tags;

const MAX_PERSONA_LIST_ITEMS: usize = 12;

pub fn fallback_persona_draft(name: &str, language: &str, tags: &[String]) -> Value {
    let tags = sanitize_onboarding_tags(tags);
    let summary = fallback_summary(name, language, &tags);
    json!({
        "displayName": bounded_text(name, 50),
        "summary": summary,
        "temperament": tags,
        "likes": [],
        "drives": [],
        "socialStyle": "",
        "speechStyle": "",
        "language": bounded_text(language, 16),
        "draftSource": "fallback",
    })
}

pub fn sanitize_persona_draft(value: &Value, fallback: &Value) -> Option<Value> {
    let source = value.get("persona").unwrap_or(value).as_object()?;
    let mut result = fallback.as_object()?.clone();

    replace_text(&mut result, source, "summary", &["summary"], 1_200);
    replace_list(
        &mut result,
        source,
        "temperament",
        &["temperament", "traits"],
    );
    replace_list(&mut result, source, "likes", &["likes"]);
    replace_list(&mut result, source, "drives", &["drives", "motivations"]);
    replace_text(
        &mut result,
        source,
        "socialStyle",
        &["socialStyle", "social_style"],
        500,
    );
    replace_text(
        &mut result,
        source,
        "speechStyle",
        &["speechStyle", "speech_style", "voice"],
        500,
    );

    result.remove("visualIdentity");
    result.remove("visual_identity");
    result.insert("draftSource".into(), json!("ai"));
    Some(Value::Object(result))
}

pub fn persona_draft_is_complete(value: &Value) -> bool {
    let Some(source) = value.get("persona").unwrap_or(value).as_object() else {
        return false;
    };
    let summary_ready = source
        .get("summary")
        .and_then(Value::as_str)
        .is_some_and(|summary| summary.trim().chars().count() >= 8);
    let temperament_ready =
        list_from(source, &["temperament", "traits"]).is_some_and(|items| !items.is_empty());
    let likes_ready = list_from(source, &["likes"]).is_some_and(|items| !items.is_empty());
    let drives_ready =
        list_from(source, &["drives", "motivations"]).is_some_and(|items| !items.is_empty());
    let social_ready = source
        .get("socialStyle")
        .or_else(|| source.get("social_style"))
        .and_then(Value::as_str)
        .is_some_and(|value| !value.trim().is_empty());
    let speech_ready = source
        .get("speechStyle")
        .or_else(|| source.get("speech_style"))
        .or_else(|| source.get("voice"))
        .and_then(Value::as_str)
        .is_some_and(|value| !value.trim().is_empty());
    summary_ready
        && temperament_ready
        && likes_ready
        && drives_ready
        && social_ready
        && speech_ready
}

/// What a freshly drafted (or imported) persona must have before it is
/// kept at all: a summary this long, this many temperament words, likes and
/// drives, and social and speech guidance this long.
const MIN_SUMMARY_CHARS: usize = 80;
const MIN_TEMPERAMENT_ITEMS: usize = 5;
const MIN_PAIR_ITEMS: usize = 4;
const MIN_GUIDANCE_CHARS: usize = 36;
/// A drafted list item is cut to this, and split only on 、 ; / | (a comma
/// is inside one).
const MAX_DRAFTED_LIST_ITEM_CHARS: usize = 180;

/// Whether a persona the model drafted (or imported from a write-up) is
/// full enough to keep: checked on what the model wrote, before it is
/// sanitized over a fallback.
pub fn persona_draft_meets_generation_quality(value: &Value) -> bool {
    let Some(source) = value.get("persona").unwrap_or(value).as_object() else {
        return false;
    };
    let summary_ready = source
        .get("summary")
        .and_then(Value::as_str)
        .is_some_and(|summary| summary.trim().chars().count() >= MIN_SUMMARY_CHARS);
    let temperament_ready = drafted_list_from(source, &["temperament", "traits"])
        .is_some_and(|items| items.len() >= MIN_TEMPERAMENT_ITEMS);
    let likes_ready =
        drafted_list_from(source, &["likes"]).is_some_and(|items| items.len() >= MIN_PAIR_ITEMS);
    let drives_ready = drafted_list_from(source, &["drives", "motivations"])
        .is_some_and(|items| items.len() >= MIN_PAIR_ITEMS);
    let social_ready = ["socialStyle", "social_style"]
        .iter()
        .find_map(|key| source.get(*key).and_then(Value::as_str))
        .is_some_and(|value| value.trim().chars().count() >= MIN_GUIDANCE_CHARS);
    let speech_ready = ["speechStyle", "speech_style", "voice"]
        .iter()
        .find_map(|key| source.get(*key).and_then(Value::as_str))
        .is_some_and(|value| value.trim().chars().count() >= MIN_GUIDANCE_CHARS);
    summary_ready
        && temperament_ready
        && likes_ready
        && drives_ready
        && social_ready
        && speech_ready
}

/// Whether a drafted persona is written in the interface language: Latin
/// letters for `en-US`, Han and kana for the rest, at least half of them.
/// Under 8 such letters in all says nothing, and passes.
pub fn persona_matches_ui_language(value: &Value, language: &str) -> bool {
    let source = value.get("persona").unwrap_or(value);
    let mut text = String::new();
    for key in ["summary", "socialStyle", "speechStyle"] {
        if let Some(part) = source.get(key).and_then(Value::as_str) {
            text.push_str(part);
        }
    }
    for key in ["temperament", "likes", "drives", "traits"] {
        if let Some(items) = source.get(key).and_then(drafted_list) {
            for item in items {
                text.push_str(&item);
            }
        }
    }
    let mut latin = 0usize;
    let mut cjk = 0usize;
    for ch in text.chars() {
        if ch.is_ascii_alphabetic() {
            latin += 1;
        } else if is_cjk_han(ch) || is_hiragana(ch) || is_katakana_letter(ch) {
            cjk += 1;
        }
    }
    let total = latin + cjk;
    if total < 8 {
        return true;
    }
    match language {
        "en-US" => latin * 2 >= total,
        _ => cjk * 2 >= total,
    }
}

fn drafted_list_from(source: &Map<String, Value>, keys: &[&str]) -> Option<Vec<String>> {
    let value = keys.iter().find_map(|key| source.get(*key))?;
    drafted_list(value)
}

fn drafted_list(value: &Value) -> Option<Vec<String>> {
    let raw = match value {
        Value::Array(items) => items
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect::<Vec<_>>(),
        // Items are separated by 、 (or ; in English); a comma is inside one.
        Value::String(value) => value
            .split(['、', ';', '/', '|'])
            .map(str::to_string)
            .collect(),
        _ => return None,
    };
    let mut sanitized = Vec::new();
    for item in raw {
        let item = bounded_text(&item, MAX_DRAFTED_LIST_ITEM_CHARS);
        if item.is_empty() || sanitized.iter().any(|existing| existing == &item) {
            continue;
        }
        sanitized.push(item);
        if sanitized.len() == MAX_PERSONA_LIST_ITEMS {
            break;
        }
    }
    Some(sanitized)
}

fn is_cjk_han(ch: char) -> bool {
    matches!(
        ch,
        '\u{4E00}'..='\u{9FFF}' | '\u{3400}'..='\u{4DBF}' | '\u{F900}'..='\u{FAFF}'
    )
}

fn is_hiragana(ch: char) -> bool {
    matches!(ch, '\u{3041}'..='\u{3096}')
}

fn is_katakana_letter(ch: char) -> bool {
    matches!(ch, '\u{30A1}'..='\u{30FA}' | '\u{30FC}')
}

fn fallback_summary(name: &str, language: &str, tags: &[String]) -> String {
    let name = bounded_text(name, 50);
    let traits = tags.iter().take(5).cloned().collect::<Vec<_>>();
    if traits.is_empty() {
        return match language {
            "ja-JP" => format!("{name}は、これから個性を育てていきます。"),
            "en-US" => format!("{name}'s personality will grow through shared experiences."),
            "zh-TW" => format!("{name}會在相處中逐漸形成獨特個性。"),
            _ => format!("{name}会在相处中逐渐形成独特个性。"),
        };
    }
    match language {
        "ja-JP" => format!("{name}は、{}という気質を持っています。", traits.join("、")),
        "en-US" => format!("{name} has a {} temperament.", traits.join(", ")),
        "zh-TW" => format!("{name}帶有{}氣質。", traits.join("、")),
        _ => format!("{name}带有{}气质。", traits.join("、")),
    }
}

fn replace_text(
    target: &mut Map<String, Value>,
    source: &Map<String, Value>,
    target_key: &str,
    source_keys: &[&str],
    max_chars: usize,
) {
    if let Some(value) = source_keys
        .iter()
        .find_map(|key| source.get(*key).and_then(Value::as_str))
        .map(|value| bounded_text(value, max_chars))
        .filter(|value| !value.is_empty())
    {
        target.insert(target_key.to_string(), json!(value));
    }
}

fn replace_list(
    target: &mut Map<String, Value>,
    source: &Map<String, Value>,
    target_key: &str,
    source_keys: &[&str],
) {
    if let Some(values) = list_from(source, source_keys).filter(|values| !values.is_empty()) {
        target.insert(target_key.to_string(), json!(values));
    }
}

/// A list as a draft keeps it, whether given as an array or typed as one
/// line split on 、 , ， ; / |: each item trimmed, cut to 120, no repeats, at
/// most 12. Anything else is no items.
pub fn persona_list(value: &Value) -> Vec<String> {
    list_value(value).unwrap_or_default()
}

fn list_from(source: &Map<String, Value>, keys: &[&str]) -> Option<Vec<String>> {
    let value = keys.iter().find_map(|key| source.get(*key))?;
    list_value(value)
}

fn list_value(value: &Value) -> Option<Vec<String>> {
    let raw = match value {
        Value::Array(items) => items
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect::<Vec<_>>(),
        Value::String(value) => value
            .split(['、', ',', '，', ';', '/', '|'])
            .map(str::to_string)
            .collect(),
        _ => return None,
    };
    let mut sanitized = Vec::new();
    for item in raw {
        let item = bounded_text(&item, 120);
        if item.is_empty() || sanitized.iter().any(|existing| existing == &item) {
            continue;
        }
        sanitized.push(item);
        if sanitized.len() == MAX_PERSONA_LIST_ITEMS {
            break;
        }
    }
    Some(sanitized)
}

fn bounded_text(value: &str, max_chars: usize) -> String {
    value
        .trim()
        .chars()
        .filter(|character| !character.is_control())
        .take(max_chars)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_persona_is_character_only() {
        let draft = fallback_persona_draft("Nova", "en-US", &["calm".into(), "curious".into()]);
        assert!(!persona_draft_is_complete(&draft));
        assert_eq!(draft["draftSource"], "fallback");
        assert!(draft.get("visualIdentity").is_none());
        for forbidden in ["room", "world", "furniture", "environment"] {
            assert!(draft.get(forbidden).is_none());
        }
    }

    #[test]
    fn sanitizes_model_persona_and_drops_visual_fields() {
        let fallback = fallback_persona_draft("Nova", "zh-CN", &["安静".into()]);
        let draft = sanitize_persona_draft(
            &json!({
                "persona": {
                    "summary": "安静但会认真回应重要事情。",
                    "temperament": ["克制", "细心", "克制"],
                    "likes": "雨声、旧书",
                    "drives": ["理解别人"],
                    "socialStyle": "先听，再回应。",
                    "speechStyle": "简洁但温和。",
                    "visualIdentity": { "hair": "银灰短发" }
                }
            }),
            &fallback,
        )
        .unwrap();
        assert_eq!(draft["displayName"], "Nova");
        assert_eq!(draft["temperament"], json!(["克制", "细心"]));
        assert!(draft.get("visualIdentity").is_none());
        assert!(persona_draft_is_complete(&draft));
        assert_eq!(draft["draftSource"], "ai");
    }

    #[test]
    fn a_drafted_persona_must_be_full_and_in_the_interface_language() {
        let parsed: Value = serde_json::from_str(
            r#"{"persona":{"summary":"安静但会认真回应对自己重要的事情。想靠近，又把话说得很短。认定谁值得之后，锋会收起来，把事情一件件安排妥。不爱解释自己为什么忽然变软，也不肯把私人节奏交给别人来定。","temperament":["克制","细心","慢热","嘴硬心软","边界感强"],"likes":["夜里听雨","把桌面重新排好","长时间安静地做事","把一件小事做到位"],"drives":["理解彼此","守住边界","把节奏握在自己手里","对认定的人认真"],"socialStyle":"先听，不抢着说话。熟了之后才会把句子拉长，把真正在意的人留在自己定的距离里。","speechStyle":"话少，用词干净。对在意的人会把锋收起来，把事说清楚，也不用漂亮句子掩饰不耐烦。"}}"#,
        )
        .unwrap();
        assert!(persona_draft_meets_generation_quality(&parsed));
        assert!(persona_matches_ui_language(&parsed, "zh-CN"));
        assert!(!persona_matches_ui_language(&parsed, "en-US"));
        assert!(!persona_draft_meets_generation_quality(&json!({
            "persona": { "summary": "只有一句，没有性格数组" }
        })));
        assert!(!persona_draft_meets_generation_quality(&json!({
            "persona": {
                "summary": "安静但会认真回应对自己重要的事情。",
                "temperament": ["克制"]
            }
        })));
        assert!(!persona_draft_meets_generation_quality(&json!({
            "persona": {
                "summary": "安静但会认真回应对自己重要的事情。想靠近，又把门留一条缝。",
                "temperament": ["克制","细心","慢热","嘴硬心软","边界感强"],
                "likes": ["夜里听雨","把桌面重新排好","长时间安静地做事","把一件小事做到位"],
                "drives": ["理解彼此","守住边界","把节奏握在自己手里","对认定的人认真"],
                "socialStyle": "先听，不抢着说话。熟了之后才会把句子拉长，把真正在意的人留在自己定的距离里。",
                "speechStyle": "话少，用词干净。对在意的人会把锋收起来，把事说清楚，也不用漂亮句子掩饰不耐烦。"
            }
        })));
        // A comma is inside a drafted item, not between two.
        let mut commas = parsed.clone();
        commas["persona"]["temperament"] = json!("克制, 细心, 慢热, 嘴硬心软, 边界感强");
        assert!(!persona_draft_meets_generation_quality(&commas));
        let english = json!({
            "persona": {
                "summary": "Quiet, but answers the things that matter.",
                "temperament": ["restrained", "careful"],
                "likes": ["rain"],
                "drives": ["understand people"],
                "socialStyle": "does not interrupt",
                "speechStyle": "brief and warm"
            }
        });
        assert!(persona_matches_ui_language(&english, "en-US"));
        assert!(!persona_matches_ui_language(&english, "ja-JP"));
        assert!(
            persona_matches_ui_language(&json!({"summary": "短い"}), "en-US"),
            "too little to say"
        );
    }

    #[test]
    fn a_typed_list_is_kept_as_a_draft_keeps_it() {
        assert_eq!(
            persona_list(&json!(" 雨声、旧书,旧书 ；猫|  ")),
            vec!["雨声", "旧书", "旧书 ；猫"]
        );
        assert_eq!(persona_list(&json!(["a", 1, " a ", "b"])), vec!["a", "b"]);
        assert!(persona_list(&json!(null)).is_empty());
    }

    #[test]
    fn incomplete_model_payload_is_detected_before_sanitized_fallback() {
        assert!(!persona_draft_is_complete(&json!({"summary": "短"})));
        assert!(!persona_draft_is_complete(
            &json!({"temperament": ["calm"]})
        ));
    }
}
