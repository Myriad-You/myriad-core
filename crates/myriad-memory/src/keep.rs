//! What a stretch of talk gone over does to the queue it waited in and to
//! what she knows: which try it is and what it brings along ([`take_up`]),
//! what its answer gives to keep ([`given()`]), less what she has already
//! ([`alike_unshown`], [`settle_already`]), how it ends and what is left to
//! do ([`finish`]), and what each thing it gives changes ([`apply_one`],
//! [`apply_hers`]). From the site's `store/memory_jobs.rs`,
//! `memory_jobs_finish.rs`, `memory_jobs_settling.rs`, `store/memory.rs`,
//! `memory_hers.rs`, `chat_remember/settle_raw.rs` and `already.rs`,
//! unchanged.
//!
//! The host keeps the locks, the transaction, the claim and its lease, and
//! reads what each asks: whether she is there, whether what the stretch was
//! taken up under still holds, whether its messages are still kept. It gives
//! the time; no id, moment or random number is made here.
//!
//! What needs a model asked on the way is gone over a step at a time
//! ([`step`]): what they asked her not to keep ([`not_to_keep`]), a pass of a
//! private talk up to what is to be committed of it ([`pass`]), and once it is,
//! what it kept put on her nodes and how their life stands ([`pass::nodes`]).

mod already;
mod failure;
mod given;
pub mod not_to_keep;
mod one;
pub mod pass;
mod queue;
pub mod step;

pub use already::{
    Had, Judged, Left, New, Replacing, Unshown, alike_unshown, judged, settle_already,
};
pub use failure::{Failure, Model};
pub use given::{Given, Rests, Said, Update, asking, given, saying, whole};
pub use one::{
    Applied, Change, HeardBy, Held, Hers, Insert, Keep, Then, Told, apply_hers, apply_one,
};
pub use queue::{
    After, At, BROUGHT_AT_MOST, Brought, Came, Counts, Done, Finish, Finished, GiveBack, Holds,
    MAX_ATTEMPTS, Next, Queued, READ_AGAIN_EVERY, SETTLES_AFTER, SETTLES_AT_MOST, TakenUp,
    UNTIL_DONE_EVERY, Untold, again_in, due, finish, take_up,
};

#[cfg(test)]
#[path = "keep/already_tests.rs"]
mod already_tests;
#[cfg(test)]
#[path = "keep/given_tests.rs"]
mod given_tests;
#[cfg(test)]
#[path = "keep/not_to_keep_tests.rs"]
mod not_to_keep_tests;
#[cfg(test)]
#[path = "keep/one_tests.rs"]
mod one_tests;
#[cfg(test)]
#[path = "keep/pass_nodes_tests.rs"]
mod pass_nodes_tests;
#[cfg(test)]
#[path = "keep/pass_tests.rs"]
mod pass_tests;
#[cfg(test)]
#[path = "keep/queue_tests.rs"]
mod queue_tests;
