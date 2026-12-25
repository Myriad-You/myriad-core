//! What a pass asks of the host, as it goes: what was got already is given
//! back at once; at the first thing that was not, it stops there, and that
//! is what is wanted next. Nothing here waits: a pass that stopped is let go
//! of, and gone over again with one thing more.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::future::{pending, poll_fn};
use std::pin::pin;
use std::task::Poll;
use std::time::Duration;

use myriad_persona_log::row::Audience;

use super::super::failure::{Failure, Model};
use super::super::not_to_keep::{self, NotToKeep};
use super::super::step::{Ask, Deadline, Done, Got, Lane, Next, Note, Turn, Want};
use super::{Line, Moment, NotPlaced, Read, What, Write};

/// Of a lane: how much of what was got it took, what it told or wants since,
/// and whether it waits for that.
#[derive(Default)]
struct On {
    took: Cell<usize>,
    wants: RefCell<Vec<Want>>,
    waits: Cell<bool>,
    /// The time what it wants now is cut off at, and whether it just was.
    within: Cell<Option<Deadline>>,
    cut: Cell<bool>,
}

pub(super) struct Port<'a> {
    /// What was got, by lane, in order.
    got: [&'a [Got]; 4],
    lanes: [On; 4],
    /// Something else was got than was wanted there.
    unfit: Cell<bool>,
}

impl<'a> Port<'a> {
    pub(super) fn new(got: [&'a [Got]; 4]) -> Self {
        Self {
            got,
            lanes: Default::default(),
            unfit: Cell::new(false),
        }
    }

    pub(super) fn on(&'a self, lane: Lane) -> OnLane<'a> {
        OnLane { port: self, lane }
    }

    fn lane(&self, lane: Lane) -> &On {
        &self.lanes[lane as usize]
    }

    /// Whether all that was got was wanted.
    pub(super) fn took_all(&self) -> bool {
        !self.unfit.get()
            && (self.lanes.iter().zip(self.got)).all(|(lane, got)| lane.took.get() == got.len())
    }

    pub(super) fn waits(&self, lane: Lane) -> bool {
        self.lane(lane).waits.get()
    }

    /// Which want `lane` waits for, if it does.
    pub(super) fn turn(&self, lane: Lane) -> Option<Turn> {
        self.waits(lane).then(|| Turn {
            lane,
            nth: self.lane(lane).took.get(),
        })
    }

    /// The time what `lane` waits for is cut off at, if it has one.
    pub(super) fn within(&self, lane: Lane) -> Option<Deadline> {
        self.lane(lane).within.get()
    }

    /// What `lane` told or wants since it last got something.
    pub(super) fn told(&self, lane: Lane) -> Vec<Want> {
        self.lane(lane).wants.take()
    }

    pub(super) fn next(&self, lane: Lane) -> Option<Next> {
        let turn = self.turn(lane)?;
        Some(Next {
            wants: self.told(lane),
            turn: Some(turn),
            within: self.within(lane),
            ..Next::default()
        })
    }
}

/// The port, for what goes on one lane.
#[derive(Clone, Copy)]
pub(super) struct OnLane<'a> {
    port: &'a Port<'a>,
    lane: Lane,
}

impl<'a> OnLane<'a> {
    pub(super) fn beside(self, lane: Lane) -> Self {
        Self { lane, ..self }
    }

    /// What was got for `want`; not got yet, it is wanted, and this is where
    /// it stops. Cut off, what it is within ends ([`Self::cut_off_after`]),
    /// and it is never come back to.
    pub(super) async fn got(self, want: impl FnOnce() -> Want) -> &'a Got {
        match self.got_or_cut(want).await {
            Some(got) => got,
            None => pending().await,
        }
    }

    /// [`Self::got`]; none where it was cut off, for what is still told of it
    /// before it is let go of.
    async fn got_or_cut(self, want: impl FnOnce() -> Want) -> Option<&'a Got> {
        let on = self.port.lane(self.lane);
        let nth = on.took.get();
        let Some(got) = self.port.got[self.lane as usize].get(nth) else {
            on.wants.borrow_mut().push(want());
            on.waits.set(true);
            return pending().await;
        };
        // What was told before it was told with it.
        on.wants.borrow_mut().clear();
        on.took.set(nth + 1);
        if !matches!(got, Got::Cut) {
            return Some(got);
        }
        if on.within.get().is_none() {
            return self.unfit().await;
        }
        on.cut.set(true);
        None
    }

    /// `work`, begun now and cut off by the host `after` from now, whatever
    /// it is doing: none then.
    pub(super) async fn cut_off_after<T>(
        self,
        deadline: Deadline,
        after: Duration,
        work: impl Future<Output = T>,
    ) -> Option<T> {
        self.start(deadline, after).await;
        let on = self.port.lane(self.lane);
        on.within.set(Some(deadline));
        let mut work = pin!(work);
        let came = poll_fn(|cx| match work.as_mut().poll(cx) {
            Poll::Ready(came) => Poll::Ready(Some(came)),
            Poll::Pending if on.cut.take() => Poll::Ready(None),
            Poll::Pending => Poll::Pending,
        });
        let came = came.await;
        on.within.set(None);
        came
    }

    /// What was got is not what was wanted.
    pub(super) async fn unfit<T>(self) -> T {
        self.port.unfit.set(true);
        pending().await
    }

    pub(super) fn note(self, what: Note) {
        let on = self.port.lane(self.lane);
        on.wants.borrow_mut().push(Want::Note { what });
    }

    pub(super) async fn start(self, deadline: Deadline, after: Duration) {
        match self.got(|| Want::StartDeadline { deadline, after }).await {
            Got::Started => {}
            _ => self.unfit().await,
        }
    }

    /// How long is left until `more` after `deadline`, at most `longest`.
    pub(super) async fn left(
        self,
        deadline: Deadline,
        more: Duration,
        longest: Duration,
    ) -> Duration {
        match self.got(|| Want::LeftUntil { deadline, more }).await {
            Got::Left(left) => longest.min(*left),
            _ => self.unfit().await,
        }
    }

    pub(super) async fn ask(self, ask: impl FnOnce() -> Ask) -> Result<&'a str, Model> {
        match self.got(|| Want::Ask(Box::new(ask()))).await {
            Got::Answer(answer) => answer.as_deref().map_err(|failure| *failure),
            _ => self.unfit().await,
        }
    }

    pub(super) async fn read(self, what: impl FnOnce() -> What) -> &'a Read {
        match self.got(|| Want::Read(what())).await {
            Got::Read(read) => read,
            _ => self.unfit().await,
        }
    }

    pub(super) async fn lines(self, what: What) -> Result<&'a [Line], Failure> {
        match self.read(|| what).await {
            Read::Lines(lines) => Ok(lines),
            Read::Failed => Err(Failure::Storage),
            _ => self.unfit().await,
        }
    }

    pub(super) async fn site_owner(self) -> Option<i32> {
        match self.read(|| What::SiteOwner).await {
            Read::SiteOwner(owner) => *owner,
            Read::Failed => None,
            _ => self.unfit().await,
        }
    }

    /// Always at hand: no failure is taken of it, nor an audience that is no
    /// private talk's, for only such a talk is gone over.
    pub(super) async fn kept_under(self, site_owner: Option<i32>) -> &'a str {
        match self.read(|| What::KeptUnder { site_owner }).await {
            Read::KeptUnder(audience)
                if matches!(Audience::parse(audience), Ok(Audience::Personal(_))) =>
            {
                audience
            }
            _ => self.unfit().await,
        }
    }

    /// Only of `messages`: anything of another is not what was asked.
    pub(super) async fn on_nodes(
        self,
        audience: &str,
        messages: Vec<String>,
    ) -> Result<&'a BTreeMap<String, Option<String>>, NotPlaced> {
        let what = || What::OnNodes {
            audience: audience.to_string(),
            messages: messages.clone(),
        };
        match self.read(what).await {
            Read::OnNodes(placed) if placed.keys().all(|one| messages.contains(one)) => Ok(placed),
            Read::Failed => Err(NotPlaced::Failed),
            _ => self.unfit().await,
        }
    }

    pub(super) async fn landing(
        self,
        audience: &str,
        node: &str,
    ) -> Result<Option<&'a String>, NotPlaced> {
        let what = || What::Landing {
            audience: audience.to_string(),
            node: node.to_string(),
        };
        match self.read(what).await {
            Read::Landing(node) => Ok(node.as_ref()),
            Read::Failed => Err(NotPlaced::Failed),
            _ => self.unfit().await,
        }
    }

    /// Whether her mind is held now. Cut off, the host lets go of it.
    pub(super) async fn hold_mind(self) -> bool {
        match self.got(|| Want::HoldMind).await {
            Got::Mind(held) => *held,
            _ => self.unfit().await,
        }
    }

    pub(super) fn let_go_mind(self) {
        let on = self.port.lane(self.lane);
        on.wants.borrow_mut().push(Want::LetGoMind);
    }

    /// Whether it is written.
    pub(super) async fn write(self, write: impl FnOnce() -> Write) -> bool {
        match self.got(|| Want::Write(write())).await {
            Got::Wrote(wrote) => *wrote,
            _ => self.unfit().await,
        }
    }

    /// Always at hand, as her clock is: no failure is taken of either.
    pub(super) async fn now(self) -> Moment {
        match self.read(|| What::Now).await {
            Read::Now(now) => *now,
            _ => self.unfit().await,
        }
    }

    /// Each of `times` by her clock, written as `format` has it.
    pub(super) async fn her_clock(self, times: Vec<Moment>, format: &str) -> Vec<String> {
        let read = self.read(|| What::HerClock {
            times: times.clone(),
        });
        let written = match read.await {
            Read::Offsets(offsets) if offsets.len() == times.len() => (times.iter().zip(offsets))
                .map(|(at, offset)| {
                    let zone = chrono::FixedOffset::east_opt(*offset)?;
                    Some(at.0.with_timezone(&zone).format(format).to_string())
                })
                .collect::<Option<Vec<_>>>(),
            _ => None,
        };
        match written {
            Some(written) => written,
            None => self.unfit().await,
        }
    }

    pub(super) async fn asked_not_to_keep(self) -> Result<&'a [super::AskedBefore], Failure> {
        match self.read(|| What::AskedNotToKeep).await {
            Read::Asked(asked) => Ok(asked),
            Read::Failed => Err(Failure::Storage),
            _ => self.unfit().await,
        }
    }

    pub(super) async fn waiting(
        self,
        memories: Vec<String>,
    ) -> Result<&'a std::collections::BTreeSet<String>, Failure> {
        match self.read(|| What::AwaitingSecondLook { memories }).await {
            Read::Waiting(waiting) => Ok(waiting),
            Read::Failed => Err(Failure::Storage),
            _ => self.unfit().await,
        }
    }

    pub(super) async fn about_them(self) -> Result<&'a [super::Memory], Failure> {
        match self.read(|| What::AboutThem).await {
            Read::Memories(memories) => Ok(memories),
            Read::Failed => Err(Failure::Storage),
            _ => self.unfit().await,
        }
    }

    pub(super) async fn brought_to_mind(
        self,
        said: &str,
        at_most: usize,
    ) -> Result<&'a [String], Failure> {
        let what = || What::BroughtToMind {
            said: said.to_string(),
            at_most,
        };
        match self.read(what).await {
            Read::Brought(brought) => Ok(brought),
            Read::Failed => Err(Failure::Storage),
            _ => self.unfit().await,
        }
    }

    /// None when they cannot be read.
    pub(super) async fn nodes(self, audience: &str) -> Option<&'a [super::Node]> {
        let audience = audience.to_string();
        match self.read(|| What::Nodes { audience }).await {
            Read::Nodes(nodes) => Some(nodes),
            Read::Failed => None,
            _ => self.unfit().await,
        }
    }

    /// None when it cannot be read.
    pub(super) async fn said_of_herself(
        self,
        talk: impl FnOnce() -> String,
        at_most: usize,
    ) -> &'a [String] {
        let what = || What::SaidOfHerself {
            talk: talk(),
            at_most,
        };
        match self.read(what).await {
            Read::Said(said) => said,
            Read::Failed => &[],
            _ => self.unfit().await,
        }
    }

    /// What they asked her not to keep told of some items, its own steps
    /// gone through here; the time it is told by, if it has one, is `more`
    /// after the pass's.
    pub(super) async fn not_to_keep(
        self,
        asked: NotToKeep,
        more: Duration,
    ) -> not_to_keep::Outcome {
        let (mut going, mut next) = not_to_keep::Going::begin(asked);
        loop {
            let mut got = None;
            for want in next.wants {
                let want = match want {
                    Want::Note { what } => {
                        self.note(what);
                        continue;
                    }
                    Want::TimeLeft => {
                        let deadline = Deadline::Pass;
                        Want::LeftUntil { deadline, more }
                    }
                    want => want,
                };
                let Some(came) = self.got_or_cut(|| want).await else {
                    self.note(Note::Counted(going.so_far()));
                    return pending().await;
                };
                got = Some(came);
            }
            if let Some(Done::NotToKeep(outcome)) = next.done {
                self.note(Note::Counted(outcome.counts));
                return outcome;
            }
            let stepped = got.and_then(|got| going.step(got.clone()).ok());
            next = match stepped {
                Some(next) => next,
                None => self.unfit().await,
            };
        }
    }
}

/// Both, side by side, the first begun first: over once both are.
pub(super) async fn both<A, B>(
    one: impl Future<Output = A>,
    other: impl Future<Output = B>,
) -> (A, B) {
    let (mut one, mut other) = (pin!(one), pin!(other));
    let (mut a, mut b) = (None, None);
    poll_fn(|cx| {
        if a.is_none()
            && let Poll::Ready(came) = one.as_mut().poll(cx)
        {
            a = Some(came);
        }
        if b.is_none()
            && let Poll::Ready(came) = other.as_mut().poll(cx)
        {
            b = Some(came);
        }
        match (a.take(), b.take()) {
            (Some(a), Some(b)) => Poll::Ready((a, b)),
            still => {
                (a, b) = still;
                Poll::Pending
            }
        }
    })
    .await
}
