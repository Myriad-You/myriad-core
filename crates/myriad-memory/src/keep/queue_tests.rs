use super::*;

fn at(minutes: i64) -> At {
    chrono::DateTime::from_timestamp(1_800_000_000 + minutes * 60, 0)
        .unwrap()
        .fixed_offset()
}

const NOW: i64 = 1_800_000_000 + 100 * 60;

/// A stretch of a private talk from minute 50, on its first try.
fn queued() -> Queued {
    Queued {
        from: at(50),
        said_from: None,
        attempts: 1,
        outcome: None,
        ready: 7,
        untold: Untold::default(),
        unread_from: None,
        unread_times: 0,
        brought: None,
    }
}

/// The same, with what an earlier one left from minute 10 brought along.
fn brought(times: u8) -> Queued {
    Queued {
        from: at(10),
        brought: Some(Brought {
            since: at(10),
            own: at(50),
            times,
        }),
        ..queued()
    }
}

fn next() -> Next {
    Next {
        from: at(99),
        waiting: 1,
        group: false,
    }
}

fn ends(queued: &Queued, came: Came) -> Finish<'_> {
    Finish {
        queued,
        next: None,
        now: NOW,
        came,
        holds: true,
        all_there: true,
        gives_up: false,
        wrote: None,
    }
}

fn done(one: Finish) -> Done {
    match finish(one) {
        Finished::Done(done) => *done,
        Finished::Write => panic!("nothing was to be written"),
    }
}

const SETTLED: Came = Came::Settled {
    rest: None,
    lets_go: true,
};
const DROPPED: Came = Came::Failed(Failure::Model(Model::Timeout));
const REJECTED: Came = Came::Failed(Failure::Model(Model::Rejected));

/// What it was taken up under gone while she is off: let go, not put back.
#[test]
fn letting_go_comes_before_putting_back() {
    let queued = brought(1);
    let over = done(Finish {
        holds: false,
        ..ends(&queued, Came::Paused)
    });
    assert_eq!(over.queued.outcome.as_deref(), Some("stale"));
    assert_eq!(over.holds, Holds::Nothing);
    assert_eq!(over.queued.unread_from, None, "none of it waits");
}

/// A message it read forgotten, and what it was taken up under gone too:
/// let go, not tried again.
#[test]
fn letting_go_comes_before_a_message_gone() {
    let queued = queued();
    let gone = Finish {
        all_there: false,
        ..ends(&queued, SETTLED)
    };
    let over = done(Finish {
        holds: false,
        ..gone
    });
    assert_eq!(over.queued.outcome.as_deref(), Some("stale"));
    // Only the message gone: tried again without it, nothing written.
    let again = done(gone);
    assert_eq!(again.queued.outcome.as_deref(), Some("storage_failed"));
    assert_eq!(again.holds, Holds::Same);
    assert!(!again.after.nodes && !again.after.hide);
    // She is off: nothing was read, and it is put back.
    let off = done(Finish {
        all_there: false,
        ..ends(&queued, Came::Paused)
    });
    assert_eq!(off.queued.outcome.as_deref(), Some("paused"));
}

/// What it gives is written before how it ends is told; nothing else is
/// waited on.
#[test]
fn only_what_was_gone_over_is_written_first() {
    let queued = queued();
    assert_eq!(finish(ends(&queued, SETTLED)), Finished::Write);
    for came in [Came::Paused, Came::Stale, Came::NoChange, DROPPED, REJECTED] {
        assert!(matches!(finish(ends(&queued, came)), Finished::Done(_)));
    }
    for (wrote, word) in [(true, "applied"), (false, "no_change")] {
        let over = done(Finish {
            wrote: Some(wrote),
            ..ends(&queued, SETTLED)
        });
        assert_eq!(over.queued.outcome.as_deref(), Some(word));
    }
}

/// Every way a stretch ends, by name, on its first try but for `out`.
fn every_end() -> Vec<(&'static str, Done)> {
    let (first, twice) = (queued(), brought(2));
    let last = Queued {
        attempts: MAX_ATTEMPTS,
        ..queued()
    };
    let wrote = |queued, came, wrote| {
        done(Finish {
            wrote: Some(wrote),
            ..ends(queued, came)
        })
    };
    let rest = Came::Settled {
        rest: Some(at(60)),
        lets_go: false,
    };
    vec![
        ("paused", done(ends(&first, Came::Paused))),
        ("tried again", done(ends(&first, DROPPED))),
        ("out of tries", done(ends(&last, DROPPED))),
        ("never to be told", done(ends(&first, REJECTED))),
        ("given back", done(ends(&twice, REJECTED))),
        ("stale", done(ends(&first, Came::Stale))),
        ("nothing", done(ends(&first, Came::NoChange))),
        ("wrote", wrote(&first, SETTLED, true)),
        ("only let go", wrote(&first, SETTLED, false)),
        ("a pass", wrote(&first, rest, true)),
    ]
}

fn those(which: impl Fn(&Done) -> bool) -> Vec<&'static str> {
    (every_end().iter())
        .filter(|(_, done)| which(done))
        .map(|(name, _)| *name)
        .collect()
}

/// Names read aloud: once a stretch is over, unless it was let go.
#[test]
fn names_are_looked_at_once_a_stretch_is_over() {
    assert_eq!(
        those(|done| done.after.names),
        [
            "out of tries",
            "never to be told",
            "given back",
            "nothing",
            "wrote",
            "only let go"
        ]
    );
}

/// What they took back is looked at again however it ended, but put back.
#[test]
fn what_was_taken_back_is_looked_at_again_however_it_ended() {
    let not: Vec<_> = those(|done| !done.after.look_again);
    assert_eq!(not, ["paused"]);
}

/// Lines taken back are hidden once gone over, whether or not anything was
/// kept.
#[test]
fn lines_taken_back_are_hidden_though_nothing_was_kept() {
    assert_eq!(those(|done| done.after.hide), ["wrote", "only let go"]);
    let queued = queued();
    let none = done(Finish {
        wrote: Some(true),
        ..ends(
            &queued,
            Came::Settled {
                rest: None,
                lets_go: false,
            },
        )
    });
    assert!(!none.after.hide, "none taken back");
}

/// On her nodes, and how their life stands: once gone over, with nothing
/// kept too, each pass.
#[test]
fn her_nodes_follow_each_pass_gone_over() {
    assert_eq!(
        those(|done| done.after.nodes),
        ["wrote", "only let go", "a pass"]
    );
}

/// What was given back goes on her nodes: only what was.
#[test]
fn only_what_was_given_back_goes_on_her_nodes_as_it_was() {
    assert_eq!(those(|done| done.after.given_back), ["given back"]);
    assert_eq!(those(|done| done.give_back.is_some()), ["given back"]);
}

/// Its lines are judged once it is over, whatever came of it.
#[test]
fn its_lines_are_judged_once_it_is_over() {
    let not = those(|done| !done.judge);
    assert_eq!(not, ["paused", "tried again", "a pass"]);
}

/// Put back as it was before it was taken up, what came meanwhile with it.
#[test]
fn put_back_it_is_as_it_was() {
    let queued = brought(2);
    let next = Next {
        from: at(40),
        ..next()
    };
    let back = done(Finish {
        next: Some(&next),
        ..ends(&queued, Came::Paused)
    });
    assert_eq!(back.holds, Holds::Same);
    assert_eq!(
        back.queued,
        Queued {
            from: at(40),
            attempts: 0,
            outcome: Some("paused".into()),
            unread_from: Some(at(10)),
            unread_times: 1,
            ..self::queued()
        }
    );
}

/// What brought along as often as it is and left unread again is given
/// back, only its own waiting; should that fail, all of it waits.
#[test]
fn brought_along_twice_and_unread_it_is_given_back() {
    let queued = brought(2);
    let next = next();
    let over = done(Finish {
        next: Some(&next),
        ..ends(&queued, REJECTED)
    });
    assert_eq!(over.holds, Holds::Next);
    assert_eq!(
        (over.queued.unread_from, over.queued.unread_times),
        (Some(at(50)), 0)
    );
    let given = over.give_back.unwrap();
    assert_eq!((given.since, given.until), (at(10), at(50)));
    assert_eq!(
        given.otherwise,
        Queued {
            unread_from: Some(at(10)),
            unread_times: 2,
            ..over.queued
        }
    );
    // Brought along once: it waits, to be brought along again.
    let queued = brought(1);
    let over = done(ends(&queued, REJECTED));
    assert_eq!(over.give_back, None);
    assert_eq!(
        (over.queued.unread_from, over.queued.unread_times),
        (Some(at(10)), 1)
    );
}

/// Taken up, it brings along what one before it left; out of tries, it is
/// let go, and what it leaves waits only while what it was taken up under
/// holds.
#[test]
fn taken_up_it_brings_along_what_was_left() {
    let waiting = Queued {
        attempts: 0,
        unread_from: Some(at(10)),
        unread_times: 1,
        ..queued()
    };
    let TakenUp::Taken(taken) = take_up(&waiting, None, NOW, None) else {
        panic!("taken up");
    };
    assert_eq!(taken, brought(2));
    let out = Queued {
        attempts: MAX_ATTEMPTS,
        ..brought(1)
    };
    assert_eq!(take_up(&out, None, NOW, None), TakenUp::AskHolds);
    for (holds, waits) in [(true, Some(at(10))), (false, None)] {
        let TakenUp::Spent(spent) = take_up(&out, None, NOW, Some(holds)) else {
            panic!("its tries are spent");
        };
        assert_eq!(spent.queued.unread_from, waits);
        assert_eq!(spent.queued.outcome.as_deref(), Some("attempts_exhausted"));
        assert!(spent.judge, "whatever holds");
        assert_eq!(spent.counts.left_unread, holds);
        assert_eq!(spent.after, After::default());
    }
}

/// Not told by what they asked not to keep: its tries are not spent on it,
/// and it is tried on, till it is given up on.
#[test]
fn not_told_it_waits_without_spending_its_tries() {
    let refused = Came::Failed(Failure::NotTold(Model::Refused));
    let unread = Came::Failed(Failure::NotTold(Model::InvalidOutput));
    let mut one = Queued {
        attempts: MAX_ATTEMPTS,
        ..queued()
    };
    for (came, waits, times) in [
        (unread, 5, 1),
        (unread, 30, 2),
        (refused, READ_AGAIN_EVERY, 2),
        (unread, 30, 3),
        (unread, READ_AGAIN_EVERY, 4),
    ] {
        let again = done(ends(&one, came));
        assert_eq!(again.queued.ready, NOW + waits);
        assert_eq!(again.queued.untold.times, times);
        assert_eq!(again.queued.attempts, MAX_ATTEMPTS - 1);
        one = Queued {
            attempts: MAX_ATTEMPTS,
            ..again.queued
        };
    }
    let given_up = done(Finish {
        gives_up: true,
        ..ends(&one, unread)
    });
    assert!(given_up.judge && given_up.counts.left_unread);
    // Away for more than a day, it is counted from the start.
    let later = done(Finish {
        now: NOW + A_DAY_AND_MORE,
        ..ends(&one, unread)
    });
    assert_eq!(later.queued.untold.times, 1);
}

const A_DAY_AND_MORE: i64 = 86_401;

/// Quiet for three minutes, or twenty after it began; at once when a
/// private talk's box is full.
#[test]
fn a_stretch_is_due_once_quiet_or_long_or_full() {
    assert_eq!(due(NOW, 1, false, NOW), NOW + 180);
    assert_eq!(due(NOW - 1_150, 1, false, NOW), NOW + 50);
    assert_eq!(due(NOW - 9_000, 1, false, NOW), NOW);
    assert_eq!(due(NOW, 12, false, NOW), NOW);
    assert_eq!(due(NOW, 12, true, NOW), NOW + 180);
}

/// Each failure is named by its word, and named back.
#[test]
fn every_failure_is_named() {
    for one in Model::ALL {
        assert_eq!(Model::named(one.as_str()), Some(one));
    }
    assert_eq!(Model::named("我住在三楼"), None);
    assert_eq!(
        Failure::NotTold(Model::CutOff).to_string(),
        "not_told_model_cut_off"
    );
}
