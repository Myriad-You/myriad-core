//! What is asked again about the lines the first answer accounted for
//! nowhere, put together with it. From the site's `settle_raw/again.rs`,
//! unchanged; what a model is asked on the way stays with the host.

use std::collections::BTreeSet;

use super::RawSettled;
use crate::chat_remember::Asked;

/// The `asked` list shown when asking again: `asked` with anything `newly`
/// replaces removed and any newly recognized `notToKeep` added.
pub fn asked_for_again(asked: &[String], newly: &[Asked]) -> Vec<String> {
    let mut next: Vec<String> = asked
        .iter()
        .filter(|old| !newly.iter().any(|one| one.replaces.contains(old)))
        .cloned()
        .collect();
    for one in newly {
        if !next.contains(&one.fact) {
            next.push(one.fact.clone());
        }
    }
    next
}

/// Takes out of `items` those at `places`.
fn leave_out<T>(items: &mut Vec<T>, places: &BTreeSet<usize>) {
    let mut place = 0..;
    items.retain(|_| place.next().is_none_or(|place| !places.contains(&place)));
}

impl RawSettled {
    /// All it would keep, each in its words: the facts, what she said, then
    /// what they suggested. The host judges them, by their place here,
    /// against what they asked her not to keep.
    pub fn items(&self) -> Vec<String> {
        (self.settled.lasting.iter().map(|fact| &fact.fact))
            .chain(self.said.iter().map(|said| &said.said))
            .chain(&self.put_onto)
            .cloned()
            .collect()
    }

    /// Without those of [`Self::items`] at `places`: a doubt about a fact
    /// left out goes with it, the others keep to theirs. Gives how many of
    /// them were facts.
    pub fn leave_out(&mut self, places: &BTreeSet<usize>) -> usize {
        let facts = self.settled.lasting.len();
        let said = facts + self.said.len();
        let all = said + self.put_onto.len();
        let within = |from: usize, to: usize| -> BTreeSet<usize> {
            places.range(from..to).map(|place| place - from).collect()
        };
        let lasting = within(0, facts);
        leave_out(&mut self.settled.lasting, &lasting);
        leave_out(&mut self.said, &within(facts, said));
        leave_out(&mut self.put_onto, &within(said, all));
        self.doubted.retain_mut(|doubt| {
            if doubt.fact >= facts || lasting.contains(&doubt.fact) {
                return false;
            }
            doubt.fact -= lasting.range(..doubt.fact).count();
            true
        });
        lasting.len()
    }

    /// `again`, asked about the lines this left, added to it: what the first
    /// answer replaced or took back stays as it has it, and its facts at the
    /// places `gone`, told to be what `again` takes back, are not kept.
    pub fn put_together(mut self, again: Self, gone: &BTreeSet<usize>) -> Self {
        self.dropped.merge(&again.dropped);
        leave_out(&mut self.settled.lasting, gone);
        // A line something of it is kept from is not let go.
        let kept =
            |index: &usize| (self.settled.lasting.iter()).any(|fact| fact.from.contains(index));
        let let_go: Vec<usize> = again
            .let_go
            .into_iter()
            .filter(|index| !self.let_go.contains(index) && !kept(index))
            .collect();
        self.let_go.extend(let_go);
        // Replaced or taken back once, as the first answer has it.
        let replaced: Vec<String> = self
            .settled
            .lasting
            .iter()
            .flat_map(|fact| fact.replaces.iter().cloned())
            .collect();
        let taken: Vec<String> = self
            .settled
            .took_back
            .iter()
            .map(|one| one.entry.clone())
            .collect();
        for mut fact in again.settled.lasting {
            fact.replaces
                .retain(|old| !replaced.contains(old) && !taken.contains(old));
            self.settled.lasting.push(fact);
        }
        self.settled.took_back.extend(
            again
                .settled
                .took_back
                .into_iter()
                .filter(|one| !replaced.contains(&one.entry) && !taken.contains(&one.entry)),
        );
        // What they ask of it, each once.
        for mut one in again.asked {
            if self.asked.iter().any(|held| held.fact == one.fact) {
                continue;
            }
            one.replaces
                .retain(|old| !self.asked.iter().any(|held| held.replaces.contains(old)));
            self.settled
                .took_back
                .retain(|taken| !one.replaces.contains(&taken.entry));
            self.asked.push(one);
        }
        self.left = again.left;
        self
    }
}

#[cfg(test)]
#[path = "again_tests.rs"]
mod tests;
