//! The words a memory quotes, as its evidence gives them, and which lines
//! say them: how forgetting finds the lines a memory came from and the
//! memories a line taught, and going over a talk the lines a fact is told
//! of ([`crate::keep::given()`]). A quote is plain text with runs of space as
//! one; a few words alone are held to more, for they are said in many lines.
//! From the site's `memory/origins/quoted.rs`, unchanged.

/// Fewer characters than this say too little to be found by: a quote this
/// short is not looked for.
pub const SHORTEST_QUOTE: usize = 2;
/// Fewer letters or characters than this ('不是', '好的') are said in many
/// lines: one of several a memory quotes is then a whole line's words, never
/// found inside another's.
const TELLS_ALONE: usize = 6;

/// The words as said, with runs of space as one: a quote is plain text (a
/// record's evidence is JSON and quotes nothing).
pub fn quote(evidence: Option<&str>) -> Option<String> {
    let evidence = evidence?.trim();
    if evidence.starts_with('{') || evidence.starts_with('[') {
        return None;
    }
    let quote = evidence.split_whitespace().collect::<Vec<_>>().join(" ");
    (quote.chars().count() >= SHORTEST_QUOTE).then_some(quote)
}

/// Runs of space as one.
pub fn folded(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether `text` says too little to tell a line by ([`TELLS_ALONE`]).
pub fn few(text: &str) -> bool {
    text.chars().filter(|ch| ch.is_alphanumeric()).count() < TELLS_ALONE
}

/// Words a memory quotes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quote {
    pub text: String,
    /// All a line says, not a part of one: too few to be found inside one.
    pub whole: bool,
}

impl Quote {
    /// Whether a line saying `said` ([`folded`]) is one it quotes.
    pub fn is_in(&self, said: &str) -> bool {
        let letters =
            |text: &str| -> Vec<char> { text.chars().filter(|ch| ch.is_alphanumeric()).collect() };
        said.contains(self.text.as_str()) && (!self.whole || letters(said) == letters(&self.text))
    }

    /// Of lines saying `said` ([`folded`], each within its reach), which it
    /// quotes: for a few words alone, those that say only them, else the one
    /// they are in when they are in no other.
    pub fn among(&self, said: &[String]) -> Vec<usize> {
        let those = |quote: &Self| -> Vec<usize> {
            (0..said.len())
                .filter(|at| quote.is_in(&said[*at]))
                .collect()
        };
        let mut of = those(&self.strictly());
        if of.is_empty() {
            of = those(self);
            of.truncate(if of.len() == 1 { 1 } else { 0 });
        }
        of
    }

    /// Whether it is a few words alone: in many lines, it may be.
    pub fn few(&self) -> bool {
        !self.whole && few(&self.text)
    }

    /// Held to more: few words are a whole line's, alone or not.
    pub fn strictly(&self) -> Self {
        Self {
            text: self.text.clone(),
            whole: self.whole || few(&self.text),
        }
    }
}

/// What a memory quotes, each as [`quote`] reads one: one put together from
/// several lines quotes each of them, with ` / ` between
/// (`myriad_merope::chat_remember::settle_evidence_holds`), and may be one
/// line that has that in it.
pub fn quotes(evidence: Option<&str>) -> Vec<Quote> {
    let Some(all) = quote(evidence) else {
        return Vec::new();
    };
    let parts: Vec<String> = all
        .split(" / ")
        .filter_map(|part| quote(Some(part)))
        .collect();
    let mut quotes = vec![Quote {
        text: all.clone(),
        whole: false,
    }];
    if all.contains(" / ") {
        for text in parts {
            let part = Quote {
                whole: few(&text),
                text,
            };
            if !quotes.contains(&part) {
                quotes.push(part);
            }
        }
    }
    quotes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(evidence: &str) -> Vec<(String, bool)> {
        (quotes(Some(evidence)).into_iter())
            .map(|quote| (quote.text, quote.whole))
            .collect()
    }

    #[test]
    fn only_plain_words_long_enough_are_quotes() {
        assert_eq!(quote(Some("  养了一只\n猫  ")), Some("养了一只 猫".into()));
        for nothing in ["{\"day\":\"2026-10-01\"}", "[1, 2]", "嗯", "  "] {
            assert_eq!(quote(Some(nothing)), None, "{nothing}");
            assert!(all(nothing).is_empty());
        }
        assert_eq!(quote(None), None);
    }

    /// Several joined are each quoted, once, and all of them as one line;
    /// one of them that is a few words is a whole line's.
    #[test]
    fn several_joined_are_quoted_each_on_its_own() {
        let evidence = "上周养了一只猫 / 叫年糕 / 嗯 / 叫年糕";
        assert_eq!(
            all(evidence),
            [
                (evidence.into(), false),
                ("上周养了一只猫".into(), false),
                ("叫年糕".into(), true)
            ]
        );
        assert_eq!(all("养了 猫"), [("养了 猫".into(), false)]);
    }

    /// Few words are of a line that says only them; with none, of the one
    /// line they are in, and of none when they are in several.
    #[test]
    fn a_few_words_are_of_the_lines_that_say_only_them() {
        let few = quotes(Some("不是")).remove(0);
        assert!(few.few() && !few.whole && few.strictly().whole);
        let said =
            |lines: &[&str]| -> Vec<String> { lines.iter().map(|one| folded(one)).collect() };
        assert_eq!(
            few.among(&said(&["这不是我的", "不是。", " 不是 "])),
            [1, 2]
        );
        assert_eq!(few.among(&said(&["这不是我的", "好的"])), [0]);
        assert!(few.among(&said(&["这不是我的", "那不是他的"])).is_empty());
        let long = quotes(Some("我周五有考试")).remove(0);
        assert!(!long.few() && !long.strictly().whole);
        assert_eq!(
            long.among(&said(&["对了我周五有考试呢", "我周五有考试"])),
            [0, 1]
        );
    }
}
