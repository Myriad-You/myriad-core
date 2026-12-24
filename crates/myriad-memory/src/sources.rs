//! The table of where memories come from: which sources are kept apart
//! from ordinary recall, which only hold her back, and which are given
//! concepts after the fact. A source not in the table is an ordinary one:
//! recalled with the rest and given concepts.
//!
//! Only these columns are here yet. Whether a source crosses to her other
//! ends, how long it lasts, whose words it counts as and where it hangs on
//! her nodes are still with the hosts.

use myriad_merope::{not_to_keep, own_said};

/// Sources of rows recalled on their own, not with ordinary memories: bits,
/// notes on people outside the community, what she meant to come back to
/// with someone, what a group told her about herself, what someone is to
/// her, what days in a group were like, what still stings with someone, whom
/// she takes someone in a group for, her speaking up unasked in a group, how
/// she comes across, the line for each day with someone, and a group's own
/// words.
pub const KEPT_APART: [&str; 12] = [
    "bit",
    "stranger",
    "thread",
    "about_me",
    "us",
    "group_day",
    "sore",
    "maybe_is",
    "spoke_up",
    "lands",
    "day_with",
    "jargon",
];

/// What someone asked of her (not to keep something from now on, to be left
/// alone for a while), read only where it holds her back, never to say
/// anything from.
pub const HOLDS_BACK: [&str; 2] = [not_to_keep::ASKED_SOURCE, not_to_keep::LEFT_ALONE_SOURCE];

/// What she said of herself in a private talk, kept under the one she said
/// it to: hers, read as what she said of herself and not as what she knows
/// of them.
pub const OWN_SAID: &str = own_said::SOURCE;

/// What she herself told someone and would remember saying (a
/// recommendation, a promise, an answer they may come back to): an
/// ordinary source, read as what she told them.
pub const SAID_SOURCE: &str = "said";

/// How a source's rows are read. None of the three comes to mind with
/// ordinary memories. The site's ordinary recall leaves out only
/// [`KEPT_APART`] by this table (what holds her back it never reads as a
/// person's rows, what she said of herself it leaves out where that is
/// shown); a host that leaves all three out of every read does so itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kept {
    /// Recalled on their own ([`KEPT_APART`]).
    Apart,
    /// Hers, read as what she said of herself ([`OWN_SAID`]).
    OwnSaid,
    /// Only holds her back ([`HOLDS_BACK`]).
    HoldsBack,
}

impl Kept {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Apart => "apart",
            Self::OwnSaid => "ownSaid",
            Self::HoldsBack => "holdsBack",
        }
    }
}

/// One row of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Source {
    pub name: &'static str,
    pub kept: Kept,
    /// Whether a row of it written without concepts is given them later.
    /// What is kept apart is never recalled by association, and what holds
    /// her back says nothing; what she said of herself is given them.
    pub concepts: bool,
}

const fn row(name: &'static str, kept: Kept) -> Source {
    Source {
        name,
        kept,
        concepts: matches!(kept, Kept::OwnSaid),
    }
}

/// Every source that is not an ordinary one: [`KEPT_APART`] in its order,
/// then [`OWN_SAID`], then [`HOLDS_BACK`].
pub const TABLE: [Source; 15] = [
    row(KEPT_APART[0], Kept::Apart),
    row(KEPT_APART[1], Kept::Apart),
    row(KEPT_APART[2], Kept::Apart),
    row(KEPT_APART[3], Kept::Apart),
    row(KEPT_APART[4], Kept::Apart),
    row(KEPT_APART[5], Kept::Apart),
    row(KEPT_APART[6], Kept::Apart),
    row(KEPT_APART[7], Kept::Apart),
    row(KEPT_APART[8], Kept::Apart),
    row(KEPT_APART[9], Kept::Apart),
    row(KEPT_APART[10], Kept::Apart),
    row(KEPT_APART[11], Kept::Apart),
    row(OWN_SAID, Kept::OwnSaid),
    row(HOLDS_BACK[0], Kept::HoldsBack),
    row(HOLDS_BACK[1], Kept::HoldsBack),
];

/// The table's row for `source`; none for an ordinary source.
pub fn of(source: &str) -> Option<&'static Source> {
    TABLE.iter().find(|row| row.name == source)
}

/// Whether a row of `source` written without concepts is given them later,
/// by the table. `own_said_too` is false for a host that does not give them
/// to what she said of herself.
pub fn given_concepts(source: &str, own_said_too: bool) -> bool {
    match of(source) {
        None => true,
        Some(row) => row.concepts && (own_said_too || row.kept != Kept::OwnSaid),
    }
}

/// The sources never given concepts ([`given_concepts`]), in the table's
/// order: what a host leaves out when it looks for rows still lacking them.
pub fn never_given_concepts(own_said_too: bool) -> Vec<&'static str> {
    TABLE
        .iter()
        .map(|row| row.name)
        .filter(|name| !given_concepts(name, own_said_too))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_names_each_source_once_and_as_its_list_does() {
        let names: std::collections::HashSet<&str> = TABLE.iter().map(|row| row.name).collect();
        assert_eq!(names.len(), TABLE.len());
        for row in TABLE {
            assert_eq!(row.kept == Kept::Apart, KEPT_APART.contains(&row.name));
            assert_eq!(row.kept == Kept::HoldsBack, HOLDS_BACK.contains(&row.name));
            assert_eq!(row.kept == Kept::OwnSaid, row.name == OWN_SAID);
            assert_eq!(of(row.name), Some(&row));
        }
        assert_eq!(HOLDS_BACK, ["asked", "left_alone"]);
        assert_eq!(OWN_SAID, "self_said");
        assert_eq!(of("chat"), None);
    }

    #[test]
    fn what_she_said_of_herself_is_given_concepts_where_the_host_says_so() {
        assert!(given_concepts("chat", false) && given_concepts(OWN_SAID, true));
        assert!(!given_concepts(OWN_SAID, false));
        assert!(!given_concepts("jargon", true) && !given_concepts("left_alone", true));
        let mut site: Vec<&str> = KEPT_APART.to_vec();
        site.extend(HOLDS_BACK);
        assert_eq!(never_given_concepts(true), site);
        let other = never_given_concepts(false);
        assert_eq!(other.len(), 15);
        assert!(other.contains(&OWN_SAID));
    }
}
