use serde_json::{Value, json};

use super::*;

/// A moment these tests count from, in milliseconds.
const T: i64 = 1_797_000_000_000;

fn hlc(at: i64, origin: &str) -> String {
    format!("{at:015}-000000-{origin}")
}

fn row(id: &str, at: i64, origin: &str, kind: &str, body: Option<Value>) -> LogRow {
    LogRow {
        id: id.into(),
        hlc: hlc(at, origin),
        origin: origin.into(),
        dseq: Some(1),
        kind: kind.into(),
        forgotten: false,
        body,
    }
}

/// A write at `at` of words that changed at `words_at`.
fn write(id: &str, at: i64, origin: &str, text: &str, words_at: Option<i64>) -> LogRow {
    let mut body = json!({"at": T, "text": text, "kind": "fact"});
    if let Some(words_at) = words_at {
        body["wordsAt"] = json!(words_at);
    }
    row(id, at, origin, "memory.write", Some(body))
}

fn with(mut row: LogRow, field: &str, value: Value) -> LogRow {
    row.body.as_mut().unwrap()[field] = value;
    row
}

fn to_come(mut row: LogRow) -> LogRow {
    row.body = None;
    row
}

fn forgotten(mut row: LogRow) -> LogRow {
    row.body = None;
    row.forgotten = true;
    row
}

fn retire(id: &str, at: i64, origin: &str, why: &str) -> LogRow {
    let body = json!({"at": at, "why": why});
    row(id, at, origin, "memory.retire", Some(body))
}

fn restore(id: &str, at: i64, origin: &str) -> LogRow {
    row(id, at, origin, "memory.restore", Some(json!({"at": at})))
}

fn local(text: &str, words_at: Option<i64>) -> Local {
    Local {
        text: text.into(),
        kind: "fact".into(),
        cues: Vec::new(),
        when: Vec::new(),
        evidence: None,
        refs: Vec::new(),
        happened: None,
        retired: None,
        words_at,
        changed_at: T,
        speaker: None,
        source: None,
        words_stay: false,
    }
}

fn gone(at: i64, why: &str) -> Option<Retired> {
    Some(Retired {
        at,
        why: why.into(),
        by: None,
    })
}

/// The site, asked an hour after [`T`] where she does not live.
fn take(rows: Vec<LogRow>, local: Option<Local>, state: Option<State>) -> TakeIn {
    TakeIn {
        here: "site".into(),
        rows,
        local,
        state,
        follows: true,
        forgotten_here: false,
        sources: Vec::new(),
        now: T + 3_600_000,
    }
}

fn weigh(rows: Option<Vec<LogRow>>, local: Option<Local>, state: Option<State>) -> Compare {
    Compare {
        here: "site".into(),
        local,
        state,
        rows,
        replaces: Vec::new(),
        created_at: T,
        now: T + 3_600_000,
        legacy_digest: None,
    }
}

/// What a `Keep` says, or what came instead.
#[track_caller]
fn kept(taken: Taken) -> (Kept, State) {
    match taken {
        Taken::Keep { memory, state, .. } => (*memory, state),
        other => panic!("not kept: {other:?}"),
    }
}

/// `memory` as the end keeps it once it was written.
fn stored(memory: &Kept, before: Option<&Local>) -> Local {
    Local {
        text: memory.text.clone(),
        kind: memory.kind.clone(),
        cues: memory.cues.clone(),
        when: memory.when.clone(),
        evidence: memory.evidence.clone(),
        refs: memory.refs.clone(),
        happened: memory.happened.clone(),
        retired: memory.retired.clone(),
        words_at: Some(memory.words_at),
        changed_at: T,
        speaker: before.and_then(|before| before.speaker),
        source: before.and_then(|before| before.source.clone()),
        words_stay: false,
    }
}

/// What her log would have of `local` as it is.
fn said_of(local: &Local) -> State {
    let words = out_digest(&outgoing(local, local.speaker));
    State {
        digest: in_use(local.retired.is_some(), &words),
        mark: None,
    }
}

#[track_caller]
fn written(compared: Compared) -> (Vec<OutRow>, State, Option<i64>) {
    match compared {
        Compared::Write {
            rows,
            state,
            words_at,
            ..
        } => (rows, state, words_at),
        other => panic!("nothing written: {other:?}"),
    }
}

/// Whether the end is to take the memory in again at once.
fn again(compared: &Compared) -> bool {
    matches!(
        compared,
        Compared::Write {
            look_again: true,
            ..
        }
    )
}

fn kinds(rows: &[OutRow]) -> Vec<&str> {
    rows.iter().map(|row| row.kind.as_str()).collect()
}

// ---- Its words ----

#[test]
fn a_write_back_with_old_words_does_not_win() {
    // Changed here, not said yet; the Mac wrote the old words again to add
    // evidence, later by the clock.
    let rows = vec![
        write("w1", T, "dev_mac", "养了一只猫", Some(T)),
        with(
            write("w2", T + 120_000, "dev_mac", "养了一只猫", Some(T)),
            "evidence",
            json!("她说的"),
        ),
    ];
    let here = local("养了两只猫", Some(T + 60_000));
    let state = said_of(&local("养了一只猫", Some(T)));
    let (memory, state) = kept(take_in(take(rows.clone(), Some(here), Some(state))).unwrap());
    assert_eq!(memory.text, "养了两只猫");
    assert_eq!(memory.words_at, T + 60_000);
    assert_eq!(memory.evidence.as_deref(), Some("她说的"));
    // What her log has is the old words: the next comparison says the new,
    // and when they changed.
    let here = stored(&memory, None);
    assert_eq!(
        compare(weigh(None, Some(here.clone()), Some(state.clone()))).unwrap(),
        Compared::NeedRows
    );
    let (out, _, words_at) =
        written(compare(weigh(Some(rows.clone()), Some(here), Some(state))).unwrap());
    assert_eq!(kinds(&out), ["memory.write"]);
    assert_eq!(out[0].payload["text"], "养了两只猫");
    assert_eq!(out[0].payload["wordsAt"], json!(T + 60_000));
    assert_eq!(words_at, None);

    // The change was said, and an end that never saw it wrote the old words
    // again after it: every end keeps the change.
    let said = vec![
        write("w1", T, "site", "养了一只猫", Some(T)),
        write("w2", T + 60_000, "site", "养了两只猫", Some(T + 50_000)),
        write("w3", T + 120_000, "dev_mac", "养了一只猫", Some(T)),
    ];
    for here in [Some(local("养了一只猫", Some(T))), None] {
        let (memory, _) = kept(take_in(take(said.clone(), here, None)).unwrap());
        assert_eq!(memory.text, "养了两只猫");
    }
}

#[test]
fn a_retire_and_restore_do_not_move_when_words_changed() {
    // Kept since T, retired and put back here an hour later (touched, not
    // changed); the Mac's own change came in between.
    let rows = vec![
        write("w1", T, "site", "住在杭州", Some(T)),
        write(
            "w2",
            T + 600_000,
            "dev_mac",
            "搬到上海了",
            Some(T + 600_000),
        ),
    ];
    let mut here = local("住在杭州", Some(T));
    here.changed_at = T + 3_000_000;
    let state = said_of(&here);
    let (memory, _) = kept(take_in(take(rows.clone(), Some(here), Some(state.clone()))).unwrap());
    assert_eq!(memory.text, "搬到上海了");
    // One from before that was kept, too: it says what the log's first write
    // does, so it is as old as that.
    let mut before = local("住在杭州", None);
    before.changed_at = T + 3_000_000;
    let (memory, _) = kept(take_in(take(rows, Some(before), Some(state))).unwrap());
    assert_eq!(memory.text, "搬到上海了");
}

#[test]
fn a_fast_clock_is_held_to_the_row_and_to_now() {
    let ahead = T + 7_200_000;
    // The Mac's clock was two hours ahead when it wrote; the site changed it
    // ten minutes after that row.
    let rows = vec![write("w1", T, "dev_mac", "喜欢晴天", Some(ahead))];
    let here = local("喜欢雨天", Some(T + 600_000));
    let state = said_of(&local("喜欢晴天", Some(T)));
    let taken = take_in(take(rows, Some(here), Some(state))).unwrap();
    assert!(matches!(taken, Taken::Mark { .. }), "it stands: {taken:?}");
    // This end's own was ahead: held to now, and kept and said as that.
    let rows = vec![write("w1", T, "dev_mac", "喜欢晴天", Some(T))];
    let mut asked = take(rows.clone(), Some(local("喜欢雨天", Some(ahead))), None);
    asked.now = T + 60_000;
    let (memory, state) = kept(take_in(asked).unwrap());
    assert_eq!(memory.words_at, T + 60_000);
    let mut asked = weigh(
        Some(rows),
        Some(local("喜欢雨天", Some(ahead))),
        Some(state),
    );
    asked.now = T + 60_000;
    let (out, _, words_at) = written(compare(asked).unwrap());
    assert_eq!(out[0].payload["wordsAt"], json!(T + 60_000));
    assert_eq!(words_at, Some(T + 60_000));
}

/// This end's clock is behind: what it says of words it changed comes before
/// what her log has.
#[test]
fn words_said_that_do_not_stand_are_looked_at_again() {
    let rows = vec![
        write("w1", T, "dev_mac", "甲", Some(T)),
        write("w2", T + 600_000, "dev_mac", "乙", Some(T + 599_000)),
    ];
    let (memory, state) = kept(take_in(take(rows.clone(), None, None)).unwrap());
    let mut here = stored(&memory, None);
    here.text = "丙".into();
    for (words_at, stands) in [(T + 420_000, false), (T + 599_001, true)] {
        here.words_at = Some(words_at);
        let mut asked = weigh(Some(rows.clone()), Some(here.clone()), Some(state.clone()));
        asked.now = T + 430_000;
        let answer = compare(asked).unwrap();
        assert_eq!(again(&answer), !stands);
        let (out, after, _) = written(answer);
        assert_eq!(kinds(&out), ["memory.write"]);
        // One moment after the words it was changed from is after them, by
        // whatever clock.
        assert_eq!(out[0].payload["wordsAt"], json!(words_at));
        assert_eq!(after.mark.is_some(), stands, "{after:?}");
        let mut rows = rows.clone();
        rows.push(row(
            "w3",
            T + 600_000,
            "site",
            "memory.write",
            Some(out[0].payload.clone()),
        ));
        let mut asked = take(rows.clone(), Some(here.clone()), Some(after));
        asked.now = T + 430_000;
        let taken = take_in(asked).unwrap();
        // Another end reads the same from those rows.
        let mut there = take(rows, None, None);
        there.here = "dev_ipad".into();
        let (there, _) = kept(take_in(there).unwrap());
        if stands {
            assert_eq!(taken, Taken::Nothing);
            assert_eq!(there.text, "丙");
        } else {
            assert_eq!(kept(taken).0.text, "乙");
            assert_eq!(there.text, "乙");
        }
    }
    // Changed here and not said, it is not lost to the slow clock first.
    let mut asked = take(rows, Some(here), Some(state));
    asked.now = T + 430_000;
    assert_eq!(take_in(asked).unwrap(), Taken::Nothing);
}

/// Two versions whose words changed at the same moment: the later in her
/// log, whatever end wrote it; one not written yet is later than all.
#[test]
fn the_same_moment_goes_by_the_log() {
    let rows = vec![
        write("w1", T + 5, "v", "甲", Some(T)),
        write("w2", T + 9, "dev_mac", "乙", Some(T)),
    ];
    let (memory, _) = kept(take_in(take(rows.clone(), None, None)).unwrap());
    assert_eq!(memory.text, "乙");
    let taken = take_in(take(rows.clone(), Some(local("丙", Some(T))), None)).unwrap();
    let Taken::Mark { state, .. } = taken else {
        panic!("its own stands: {taken:?}")
    };
    // What the log has is another's, so its own is said next, and stands.
    let next = compare(weigh(Some(rows), Some(local("丙", Some(T))), Some(state))).unwrap();
    assert!(!again(&next));
    assert_eq!(kinds(&written(next).0), ["memory.write"]);

    // A row that says no moment is as of its clock; changed one moment after
    // that by a clock behind, held to that same moment, the change still
    // comes after it, here and elsewhere.
    let rows = vec![write("w1", T + 600_000, "v", "乙", None)];
    let mut here = local("丙", Some(T + 600_001));
    here.changed_at = T + 420_000;
    let mut asked = take(rows.clone(), Some(here), None);
    asked.now = T + 430_000;
    let (memory, state) = kept(take_in(asked).unwrap());
    assert_eq!((memory.text.as_str(), memory.words_at), ("丙", T + 600_000));
    let here = stored(&memory, None);
    let mut asked = weigh(Some(rows.clone()), Some(here), Some(state));
    asked.now = T + 430_000;
    let answer = compare(asked).unwrap();
    assert!(!again(&answer));
    let (out, _, _) = written(answer);
    assert_eq!(out[0].payload["wordsAt"], json!(T + 600_000));
    // Its row's clock: the wall it has seen, the count past that row's.
    let mut said = row(
        "w2",
        T + 600_000,
        "site",
        "memory.write",
        Some(out[0].payload.clone()),
    );
    said.hlc = format!("{:015}-000001-site", T + 600_000);
    let mut all = rows;
    all.push(said);
    let mut there = take(all, None, None);
    there.here = "dev_ipad".into();
    assert_eq!(kept(take_in(there).unwrap()).0.text, "丙");
}

/// One end as a host runs it: what it keeps, and the state it keeps.
struct Host {
    here: &'static str,
    local: Option<Local>,
    state: Option<State>,
}

impl Host {
    fn new(here: &'static str, local: Option<Local>) -> Self {
        Host {
            here,
            local,
            state: None,
        }
    }

    fn take(&mut self, rows: &[LogRow]) {
        let mut asked = take(rows.to_vec(), self.local.clone(), self.state.clone());
        asked.here = self.here.into();
        match take_in(asked).unwrap() {
            Taken::Nothing => {}
            Taken::Mark { state, words_at } => {
                self.state = Some(state);
                if let Some(at) = words_at {
                    self.local.as_mut().unwrap().words_at = Some(at);
                }
            }
            Taken::Keep { memory, state, .. } => {
                self.local = Some(stored(&memory, self.local.as_ref()));
                self.state = Some(state);
            }
            other => panic!("{}: {other:?}", self.here),
        }
    }

    /// Asked; what it writes goes into her log with its clock at `at`.
    fn ask(&mut self, rows: &mut Vec<LogRow>, at: i64) {
        let mut asked = weigh(Some(rows.clone()), self.local.clone(), self.state.clone());
        asked.here = self.here.into();
        let answer = compare(asked).unwrap();
        let look = again(&answer);
        if let Compared::Write {
            rows: out,
            state,
            words_at,
            ..
        } = answer
        {
            for (n, one) in out.into_iter().enumerate() {
                let id = format!("{}-{}", self.here, rows.len());
                let mut said = row(&id, at, self.here, &one.kind, Some(one.payload));
                said.hlc = format!("{at:015}-{n:06}-{}", self.here);
                rows.push(said);
            }
            self.state = Some(state);
            if let Some(at) = words_at {
                self.local.as_mut().unwrap().words_at = Some(at);
            }
            if look {
                self.take(rows);
            }
        }
    }

    /// Changed here to these words at this moment.
    fn change(&mut self, text: &str, at: i64) {
        let local = self.local.as_mut().unwrap();
        local.text = text.into();
        local.words_at = Some(at);
        local.changed_at = at;
    }

    fn words(&self) -> (&str, Option<i64>) {
        let local = self.local.as_ref().unwrap();
        (local.text.as_str(), local.words_at)
    }
}

/// The same words changed here later than her log has them: that moment
/// stays here, and is said once other words would stand over them, so every
/// end comes to the same words as of the same moment, whichever it asks or
/// takes in first.
#[test]
fn the_same_words_later_here_are_said_when_other_words_come() {
    let (t1, t2, t3) = (T + 1_000, T + 2_000, T + 3_000);
    for compare_first in [false, true] {
        let mut rows = Vec::new();
        let mut site = Host::new("site", Some(local("第 4 版", Some(T + 500))));
        site.ask(&mut rows, T + 500);
        rows.push(write("w1", t1, "dev_mac", "第 5 版", Some(t1)));
        let mut mac = Host::new("dev_mac", None);
        mac.take(&rows);
        // Changed here to those same words, later, before they came.
        site.change("第 5 版", t3);
        site.take(&rows);
        site.ask(&mut rows, t3);
        assert_eq!(site.words(), ("第 5 版", Some(t3)));
        // Other words, made between.
        mac.change("第 7 版", t2);
        mac.ask(&mut rows, t2);
        if compare_first {
            site.ask(&mut rows, t3 + 10);
        }
        site.take(&rows);
        site.ask(&mut rows, t3 + 20);
        mac.take(&rows);
        site.take(&rows);
        let mut ipad = Host::new("dev_ipad", None);
        ipad.take(&rows);
        for end in [&site, &mac, &ipad] {
            assert_eq!(
                end.words(),
                ("第 5 版", Some(t3)),
                "{} (asked first: {compare_first})",
                end.here
            );
        }
    }
}

/// Changed and changed back between two comparisons: nothing is said for
/// it, as the words are what was said; once other words come between, those
/// words are said as of their last moment here.
#[test]
fn changed_and_back_between_two_comparisons_said_when_other_words_come() {
    let (t1, t2, t3) = (T + 1_000, T + 2_000, T + 3_000);
    for compare_first in [false, true] {
        let mut rows = vec![write("w1", t1, "dev_mac", "第 5 版", Some(t1))];
        let mut site = Host::new("site", None);
        site.take(&rows);
        let mut mac = Host::new("dev_mac", None);
        mac.take(&rows);
        site.change("第 6 版", t3 - 500);
        site.change("第 5 版", t3);
        site.ask(&mut rows, t3);
        assert_eq!(rows.len(), 1, "the words are as said");
        mac.change("第 7 版", t2);
        mac.ask(&mut rows, t2);
        if compare_first {
            site.ask(&mut rows, t3 + 10);
        }
        site.take(&rows);
        site.ask(&mut rows, t3 + 20);
        mac.take(&rows);
        site.take(&rows);
        let mut ipad = Host::new("dev_ipad", None);
        ipad.take(&rows);
        for end in [&site, &mac, &ipad] {
            assert_eq!(
                end.words(),
                ("第 5 版", Some(t3)),
                "{} (asked first: {compare_first})",
                end.here
            );
        }
    }
}

/// Changed and changed back by a clock behind, every change held to the
/// moment of the row it changed, asked and taken in between: the last
/// change stands, here and elsewhere.
#[test]
fn changed_and_changed_back_by_a_clock_behind() {
    let now = T + 430_000;
    let mut rows = vec![write("w1", T + 600_000, "v", "乙", None)];
    let mut asked = take(rows.clone(), None, None);
    asked.now = now;
    let (memory, mut state) = kept(take_in(asked).unwrap());
    let mut here = stored(&memory, None);
    for (n, text) in ["丙", "乙"].into_iter().enumerate() {
        // As the host stamps it: max(now, wordsAt + 1).
        here.text = text.into();
        here.words_at = Some(now.max(here.words_at.unwrap() + 1));
        here.changed_at = now;
        let mut asked = weigh(Some(rows.clone()), Some(here.clone()), Some(state.clone()));
        asked.now = now;
        let (out, after, words_at) = written(compare(asked).unwrap());
        assert_eq!(kinds(&out), ["memory.write"], "{text}");
        if let Some(at) = words_at {
            here.words_at = Some(at);
        }
        let mut said = row(
            &format!("w{}", n + 2),
            T + 600_000,
            "site",
            "memory.write",
            Some(out[0].payload.clone()),
        );
        said.hlc = format!("{:015}-{:06}-site", T + 600_000, n + 1);
        rows.push(said);
        let mut asked = take(rows.clone(), Some(here.clone()), Some(after.clone()));
        asked.now = now;
        state = after;
        match take_in(asked).unwrap() {
            Taken::Nothing => {}
            Taken::Mark {
                state: marked,
                words_at,
            } => {
                state = marked;
                if let Some(at) = words_at {
                    here.words_at = Some(at);
                }
            }
            Taken::Keep {
                memory,
                state: taken,
                ..
            } => {
                here = stored(&memory, Some(&here));
                state = taken;
            }
            other => panic!("{text}: {other:?}"),
        }
        assert_eq!(here.text, text);
    }
    let mut asked = weigh(Some(rows.clone()), Some(here), Some(state));
    asked.now = now;
    assert_eq!(compare(asked).unwrap(), Compared::Nothing);
    let mut there = take(rows, None, None);
    there.here = "dev_ipad".into();
    assert_eq!(kept(take_in(there).unwrap()).0.text, "乙");
}

#[test]
fn what_is_taken_in_always_says_when_its_words_changed() {
    // New here; a write that does not say is as of its row.
    let old = vec![write("w1", T + 7, "dev_mac", "会弹琴", None)];
    let (memory, _) = kept(take_in(take(old.clone(), None, None)).unwrap());
    assert_eq!(memory.words_at, T + 7);
    let (memory, _) = kept(
        take_in(take(
            vec![write("w1", T + 7, "dev_mac", "会弹琴", Some(T))],
            None,
            None,
        ))
        .unwrap(),
    );
    assert_eq!(memory.words_at, T);
    // Kept here with other words and no moment: when it was last touched, and
    // no later touch moves it from then on.
    let mut here = local("会弹吉他", None);
    here.changed_at = T + 900;
    let (memory, _) = kept(take_in(take(old, Some(here), None)).unwrap());
    assert_eq!(
        (memory.text.as_str(), memory.words_at),
        ("会弹吉他", T + 900)
    );
}

#[test]
fn the_words_it_is_found_by_go_with_its_words() {
    let first = with(
        write("w1", T, "site", "养了一只猫", Some(T)),
        "cues",
        json!(["猫"]),
    );
    let more = with(
        write("w2", T + 9, "dev_mac", "养了一只猫", Some(T)),
        "cues",
        json!(["猫", "宠物"]),
    );
    let mut here = local("养了一只猫", Some(T));
    here.cues = vec!["猫".into()];
    let taken = take_in(take(vec![first.clone(), more], Some(here.clone()), None)).unwrap();
    let Taken::Keep {
        memory,
        words_from,
        words_changed,
        ..
    } = taken
    else {
        panic!("more words to find it by")
    };
    // The newest of the same words, though `dev_mac` sorts before `site`.
    assert_eq!(memory.cues, ["猫", "宠物"]);
    assert_eq!((words_from, words_changed), (Side::There, false));
    // A write that has none takes none away.
    let bare = write("w2", T + 9, "dev_mac", "养了一只猫", Some(T));
    let taken = take_in(take(vec![first, bare], Some(here), None)).unwrap();
    assert!(matches!(taken, Taken::Mark { .. }), "{taken:?}");
}

#[test]
fn blanks_and_a_long_kind_are_no_change() {
    let mut here = local(" 养了一只猫\n", Some(T));
    here.kind = "a_kind_with_a_very_long_name".into();
    let rows = vec![with(
        write("w1", T, "dev_mac", "养了一只猫", Some(T)),
        "kind",
        json!("a_kind_with_a_ve"),
    )];
    let Taken::Mark { state, .. } = take_in(take(rows, Some(here.clone()), None)).unwrap() else {
        panic!("the same words")
    };
    assert_eq!(
        compare(weigh(None, Some(here), Some(state))).unwrap(),
        Compared::Nothing
    );
}

// ---- In use or not ----

#[test]
fn its_own_retire_by_a_slow_clock_keeps_its_name() {
    // Put back, then retired here again by a clock behind the log's: what it
    // says is earlier than the restore's row, and its own row names nothing.
    // It is that same retire still, so the name here stays.
    let retired_at = |id: &str, clock: i64, node: &str, at: i64| {
        with(retire(id, clock, node, "superseded"), "at", json!(at))
    };
    let rows = vec![
        write("w1", T, "dev_mac", "旧的", Some(T)),
        retired_at("r1", T + 10, "dev_mac", T + 10),
        restore("s1", T + 20_000, "dev_mac"),
        retired_at("r2", T + 30_000, "site", T + 15_000),
        write("w2", T + 40_000, "dev_mac", "新的", Some(T + 40_000)),
    ];
    let mut here = local("旧的", Some(T));
    here.retired = Some(Retired {
        at: T + 15_000,
        why: "superseded".into(),
        by: Some("memory:m2".into()),
    });
    let state = said_of(&here);
    let (memory, _) = kept(take_in(take(rows, Some(here.clone()), Some(state))).unwrap());
    assert_eq!(memory.text, "新的");
    assert_eq!(memory.retired, here.retired);
}

#[test]
fn a_write_whose_words_have_not_come_changes_nothing() {
    // Retired there, then written again with words that have not come (or
    // never will): it stays retired, and the old words are not back.
    let rows = vec![
        write("w1", T, "dev_mac", "旧的", Some(T)),
        retire("r1", T + 10, "dev_mac", "deleted"),
        to_come(write("w2", T + 20, "dev_mac", "新的", Some(T + 20))),
    ];
    let mut here = local("旧的", Some(T));
    here.retired = gone(T + 10, "deleted");
    let state = said_of(&here);
    let taken = take_in(take(rows.clone(), Some(here.clone()), Some(state))).unwrap();
    assert!(matches!(taken, Taken::Mark { .. }), "{taken:?}");
    let (memory, _) = kept(take_in(take(rows, None, None)).unwrap());
    assert_eq!(memory.text, "旧的");
    assert_eq!(memory.retired, gone(T + 10, "deleted"));
    // Nor does it hold back what was changed here.
    let rows = vec![to_come(write("w2", T + 20, "dev_mac", "新的", None))];
    let (out, _, _) =
        written(compare(weigh(Some(rows), Some(local("这边的", Some(T))), None)).unwrap());
    assert_eq!(out[0].payload["text"], "这边的");
}

#[test]
fn a_write_does_not_put_back_in_use() {
    // Taken back on one end; the other, not told yet, changed the words.
    let rows = vec![
        write("w1", T, "site", "旧的", Some(T)),
        retire("r1", T + 10, "site", "deleted"),
        write("w2", T + 20, "dev_mac", "改过的", Some(T + 15)),
    ];
    let here = local("旧的", Some(T));
    let (memory, state) = kept(take_in(take(rows.clone(), Some(here), None)).unwrap());
    assert_eq!(memory.text, "改过的");
    assert_eq!(memory.retired, gone(T + 10, "deleted"));
    assert!(state.digest.starts_with("retired:"));
    // An end that keeps none gets it as retired too.
    let (memory, state) = kept(take_in(take(rows.clone(), None, None)).unwrap());
    assert_eq!(memory.text, "改过的");
    assert_eq!(memory.retired, gone(T + 10, "deleted"));
    assert!(state.digest.starts_with("retired:"));
    // Put back in use, it is.
    let mut back = rows;
    back.push(restore("s1", T + 30, "dev_mac"));
    let (memory, _) = kept(take_in(take(back, None, None)).unwrap());
    assert_eq!((memory.text.as_str(), memory.retired), ("改过的", None));
}

/// A took B's place and B took C's, all in one batch: every one of them
/// comes, each naming the one that took its place, so forgetting C finds the
/// others.
#[test]
fn one_retired_there_and_never_here_comes_retired() {
    let rows = |id: &str, by: Option<&str>| {
        let mut rows = vec![write(&format!("w_{id}"), T, "dev_mac", id, Some(T))];
        if let Some(by) = by {
            rows.push(with(
                retire(&format!("r_{id}"), T + 10, "dev_mac", "superseded"),
                "by",
                json!(format!("memory:{by}")),
            ));
        }
        rows
    };
    for (id, by) in [("A", Some("B")), ("B", Some("C")), ("C", None)] {
        let Taken::Keep {
            memory, new, state, ..
        } = take_in(take(rows(id, by), None, None)).unwrap()
        else {
            panic!("{id} does not come")
        };
        assert!(new);
        assert_eq!(
            memory.retired.and_then(|retired| retired.by),
            by.map(|by| format!("memory:{by}")),
            "{id}"
        );
        assert_eq!(state.digest.starts_with("retired:"), by.is_some(), "{id}");
    }
    // Its reason is the log's when it comes, and `faded` until then.
    let mut waiting = rows("A", Some("B"));
    waiting[1] = to_come(waiting[1].clone());
    let (memory, _) = kept(take_in(take(waiting, None, None)).unwrap());
    assert_eq!(memory.retired, gone(T + 10, "faded"));
    // Let go of here after her log was told it is retired: not back.
    let mut had = local("A", Some(T));
    had.retired = gone(T + 10, "superseded");
    let told = said_of(&had);
    let taken = take_in(take(rows("A", Some("B")), None, Some(told))).unwrap();
    assert!(!matches!(taken, Taken::Keep { .. }), "{taken:?}");
    // Nor one forgotten here.
    let mut asked = take(rows("A", Some("B")), None, None);
    asked.forgotten_here = true;
    assert_eq!(take_in(asked).unwrap(), Taken::Nothing);
}

/// No state says what this end told her log, and a row of the log says
/// whether it is in use: that stands, and the end takes it in again at once.
#[test]
fn with_no_state_a_row_that_said_stands() {
    let first = write("w1", T, "site", "甲", Some(T));
    let mut here = local("甲", Some(T));
    here.retired = gone(T + 20, "faded");
    let back = vec![
        first.clone(),
        retire("r1", T + 5, "site", "faded"),
        restore("s1", T + 9, "site"),
    ];
    let replaced = vec![
        first,
        with(
            retire("r1", T + 5, "site", "superseded"),
            "by",
            json!("memory:m2"),
        ),
    ];
    let skipped = State {
        digest: "skipped:0".into(),
        mark: None,
    };
    for (rows, state, stands) in [
        (back.clone(), None, None),
        (back, Some(skipped.clone()), None),
        (replaced.clone(), None, gone(T + 5, "superseded")),
        (replaced, Some(skipped), gone(T + 5, "superseded")),
    ] {
        let answer = compare(weigh(Some(rows.clone()), Some(here.clone()), state)).unwrap();
        assert!(again(&answer));
        let (out, after, _) = written(answer);
        assert!(out.is_empty(), "{out:?}");
        assert!(after.digest.starts_with("retired:"));
        assert_eq!(after.mark, None);
        let (memory, after) =
            kept(take_in(take(rows.clone(), Some(here.clone()), Some(after))).unwrap());
        let mut stands = stands.clone();
        if let Some(stands) = &mut stands {
            stands.by = Some("memory:m2".into());
        }
        assert_eq!(memory.retired, stands);
        let kept_here = stored(&memory, None);
        assert_eq!(
            compare(weigh(Some(rows), Some(kept_here), Some(after))).unwrap(),
            Compared::Nothing
        );
    }
}

/// The log's retire names none of what holds it now (an end wrote it
/// without one): the name here stays. Another reason, or another name, is the
/// log's.
#[test]
fn a_retire_naming_nothing_leaves_the_name_here() {
    let first = write("w1", T, "site", "甲", Some(T));
    let mut here = local("甲", Some(T));
    here.retired = Some(Retired {
        at: T + 5,
        why: "superseded".into(),
        by: Some("memory:m2".into()),
    });
    let state = said_of(&here);
    let bare = retire("r1", T + 5, "dev_mac", "superseded");
    let taken = take_in(take(
        vec![first.clone(), bare.clone()],
        Some(here.clone()),
        Some(state.clone()),
    ))
    .unwrap();
    assert!(matches!(taken, Taken::Mark { .. }), "{taken:?}");
    let named = with(bare, "by", json!("memory:m3"));
    let (memory, _) = kept(
        take_in(take(
            vec![first.clone(), named],
            Some(here.clone()),
            Some(state.clone()),
        ))
        .unwrap(),
    );
    assert_eq!(memory.retired.unwrap().by.as_deref(), Some("memory:m3"));
    // Put back since, and retired again naming nothing: that is the log's
    // whole, not the name of the retire before.
    let again_rows = vec![
        first.clone(),
        with(
            retire("r1", T + 5, "dev_mac", "superseded"),
            "by",
            json!("memory:m2"),
        ),
        restore("s1", T + 7, "dev_mac"),
        retire("r2", T + 9, "dev_mac", "superseded"),
    ];
    let (memory, _) =
        kept(take_in(take(again_rows, Some(here.clone()), Some(state.clone()))).unwrap());
    assert_eq!(memory.retired, gone(T + 9, "superseded"));
    // Put back at the very moment it was retired here: which came first is
    // not known, and no name is better than a wrong one.
    let same_moment = vec![
        first.clone(),
        with(
            retire("r1", T + 3, "dev_mac", "superseded"),
            "by",
            json!("memory:m2"),
        ),
        restore("s1", T + 5, "dev_mac"),
        retire("r2", T + 7, "dev_mac", "superseded"),
    ];
    let (memory, _) =
        kept(take_in(take(same_moment, Some(here.clone()), Some(state.clone()))).unwrap());
    assert_eq!(memory.retired, gone(T + 7, "superseded"));
    // An end whose own clock runs ahead stamps its retire later than the
    // restore's row says: by the log's order it was put back since.
    let ahead = vec![
        first.clone(),
        with(
            with(
                retire("r1", T + 10, "dev_mac", "superseded"),
                "at",
                json!(T + 60_000),
            ),
            "by",
            json!("memory:m2"),
        ),
        restore("s1", T + 20_000, "dev_mac"),
        with(
            retire("r2", T + 30_000, "dev_mac", "superseded"),
            "at",
            json!(T + 90_000),
        ),
    ];
    let mut took = here.clone();
    took.retired = Some(Retired {
        at: T + 60_000,
        why: "superseded".into(),
        by: Some("memory:m2".into()),
    });
    let ahead_state = said_of(&took);
    let (memory, _) = kept(take_in(take(ahead.clone(), Some(took), Some(ahead_state))).unwrap());
    assert_eq!(memory.retired, gone(T + 90_000, "superseded"));
    // Retired here since, not said yet: not one put back, the name stays.
    let mut mine = here.clone();
    mine.retired = Some(Retired {
        at: T + 95_000,
        why: "superseded".into(),
        by: Some("memory:m2".into()),
    });
    let mut in_use_said = mine.clone();
    in_use_said.retired = None;
    match take_in(take(ahead, Some(mine.clone()), Some(said_of(&in_use_said)))).unwrap() {
        Taken::Keep { memory, .. } => assert_eq!(memory.retired, mine.retired),
        Taken::Mark { .. } | Taken::Nothing => {}
        other => panic!("{other:?}"),
    }
    let other = retire("r1", T + 5, "dev_mac", "deleted");
    let (memory, _) = kept(take_in(take(vec![first, other], Some(here), Some(state))).unwrap());
    assert_eq!(memory.retired, gone(T + 5, "deleted"));
}

#[test]
fn a_retire_counts_before_its_body_comes() {
    let first = write("w1", T, "dev_mac", "甲", Some(T));
    let gone_there = with(
        retire("r1", T + 10, "dev_mac", "superseded"),
        "by",
        json!("memory:m2"),
    );
    let rows = vec![first.clone(), to_come(gone_there.clone())];
    let here = local("甲", Some(T));
    let (memory, state) =
        kept(take_in(take(rows, Some(here.clone()), Some(said_of(&here)))).unwrap());
    assert_eq!(memory.retired, gone(T + 10, "faded"));
    // Its reason comes with its body.
    let here = stored(&memory, None);
    let (memory, _) =
        kept(take_in(take(vec![first, gone_there], Some(here), Some(state))).unwrap());
    let retired = memory.retired.unwrap();
    assert_eq!(retired.why, "superseded");
    assert_eq!(retired.by.as_deref(), Some("memory:m2"));
}

#[test]
fn an_unsaid_retire_stands_until_it_is_said() {
    // Retired here, not said; the log's last word, later, is in use.
    let first = write("w1", T, "dev_mac", "甲", Some(T));
    let rows = vec![
        first.clone(),
        retire("r1", T + 5, "dev_mac", "faded"),
        restore("s1", T + 50, "dev_mac"),
    ];
    let mut here = local("甲", Some(T));
    let state = said_of(&here);
    here.retired = gone(T + 10, "deleted");
    let taken = take_in(take(rows.clone(), Some(here.clone()), Some(state))).unwrap();
    let Taken::Mark { state, .. } = taken else {
        panic!("it stands: {taken:?}")
    };
    assert!(state.digest.starts_with("memory:"));
    let (out, state, _) = written(compare(weigh(None, Some(here.clone()), Some(state))).unwrap());
    assert_eq!(kinds(&out), ["memory.retire"]);
    assert_eq!(out[0].payload["why"], "deleted");
    // Said, it is the log's last word; and one the other end puts back after
    // that is back here.
    let mut rows = rows;
    // (a row of its own is nothing to take in)
    rows.push(row(
        "r2",
        T + 60,
        "site",
        "memory.retire",
        Some(out[0].payload.clone()),
    ));
    assert_eq!(
        take_in(take(rows.clone(), Some(here.clone()), Some(state.clone()))).unwrap(),
        Taken::Nothing
    );
    rows.push(restore("s2", T + 70, "dev_mac"));
    let (memory, _) = kept(take_in(take(rows, Some(here), Some(state))).unwrap());
    assert_eq!(memory.retired, None);

    // The same of one put back here.
    let rows = vec![first, retire("r1", T + 5, "dev_mac", "faded")];
    let mut had = local("甲", Some(T));
    had.retired = gone(T + 5, "faded");
    let state = said_of(&had);
    let taken = take_in(take(rows, Some(local("甲", Some(T))), Some(state))).unwrap();
    let Taken::Mark { state, .. } = taken else {
        panic!("it stands: {taken:?}")
    };
    let (out, _, _) =
        written(compare(weigh(None, Some(local("甲", Some(T))), Some(state))).unwrap());
    assert_eq!(kinds(&out), ["memory.restore"]);
}

/// This end kept no state: only a row that says whether it is in use speaks
/// against a retire here.
#[test]
fn one_retired_here_with_no_state_is_said_unless_a_row_ever_did() {
    let first = write("w1", T, "dev_mac", "甲", Some(T));
    let mut here = local("甲", Some(T));
    here.retired = gone(T + 1, "faded");
    let taken = take_in(take(vec![first.clone()], Some(here.clone()), None)).unwrap();
    let Taken::Mark { state, words_at } = taken else {
        panic!("it stands: {taken:?}")
    };
    assert_eq!(words_at, None);
    assert!(state.digest.starts_with("memory:"));
    let (out, state, _) = written(compare(weigh(None, Some(here.clone()), Some(state))).unwrap());
    assert_eq!(kinds(&out), ["memory.retire"]);
    assert_eq!(out[0].payload, json!({"at": T + 1, "why": "faded"}));
    // The same when it is compared first.
    let asked = weigh(Some(vec![first.clone()]), Some(here.clone()), None);
    let (out, after, _) = written(compare(asked).unwrap());
    assert_eq!(kinds(&out), ["memory.retire"]);
    assert_eq!(after.digest, state.digest);
    // Put back there since it was ever retired: as the log says.
    let rows = vec![
        first,
        retire("r1", T + 5, "dev_mac", "faded"),
        restore("s1", T + 9, "dev_mac"),
    ];
    let (memory, _) = kept(take_in(take(rows, Some(here), None)).unwrap());
    assert_eq!(memory.retired, None);
}

#[test]
fn why_it_was_retired_is_as_the_log_says() {
    let mut here = local("甲", Some(T));
    here.retired = gone(T + 1, "faded");
    // Retired on both, for another reason.
    let rows = vec![
        write("w1", T, "dev_mac", "甲", Some(T)),
        retire("r1", T + 9, "dev_mac", "deleted"),
    ];
    let state = said_of(&here);
    let (memory, _) = kept(take_in(take(rows, Some(here), Some(state))).unwrap());
    assert_eq!(memory.retired, gone(T + 9, "deleted"));
}

// ---- Gone from here ----

#[test]
fn one_forgotten_here_does_not_come_back() {
    let mut asked = take(vec![write("w1", T, "dev_mac", "甲", Some(T))], None, None);
    asked.forgotten_here = true;
    assert_eq!(take_in(asked).unwrap(), Taken::Nothing);
}

#[test]
fn one_let_go_where_she_lives_is_said_next() {
    let rows = vec![write("w1", T, "dev_mac", "甲", Some(T))];
    let had = said_of(&local("甲", Some(T)));
    let mut asked = take(rows, None, Some(had.clone()));
    asked.follows = false;
    let Taken::Mark { state, .. } = take_in(asked.clone()).unwrap() else {
        panic!("it does not come back")
    };
    assert_eq!(state.digest, had.digest);
    asked.state = Some(state.clone());
    assert_eq!(take_in(asked).unwrap(), Taken::Nothing);
    let (out, state, _) = written(compare(weigh(None, None, Some(state))).unwrap());
    assert_eq!(
        out[0].payload,
        json!({"at": T + 3_600_000, "why": "deleted"})
    );
    assert_eq!(state.digest, had.digest.replace("memory:", "retired:"));
    assert_eq!(
        compare(weigh(None, None, Some(state))).unwrap(),
        Compared::Nothing
    );
}

#[test]
fn one_cleared_away_on_a_child_comes_back_once() {
    let rows = vec![write("w1", T, "dev_mac", "甲", Some(T))];
    // It came, and that is no bringing back.
    let (_, state) = kept(take_in(take(rows.clone(), None, None)).unwrap());
    // Cleared away here: back once with that row, and no more.
    let (_, state) = kept(take_in(take(rows.clone(), None, Some(state))).unwrap());
    let again = take_in(take(rows.clone(), None, Some(state.clone()))).unwrap();
    assert_eq!(again, Taken::Nothing);
    // With a newer one, once more; and kept a while, it is still that row.
    let mut more = rows;
    more.push(write("w2", T + 9, "dev_mac", "乙", Some(T + 9)));
    let (memory, state) = kept(take_in(take(more.clone(), None, Some(state))).unwrap());
    assert_eq!(memory.text, "乙");
    let here = stored(&memory, None);
    let kept_on = take_in(take(more.clone(), Some(here), Some(state.clone()))).unwrap();
    assert_eq!(kept_on, Taken::Nothing);
    assert_eq!(
        take_in(take(more, None, Some(state))).unwrap(),
        Taken::Nothing
    );
}

#[test]
fn one_cleared_away_comes_back_with_the_newest_words_that_are_here() {
    let rows = vec![
        write("w1", T, "dev_mac", "最早的", Some(T)),
        write("w2", T + 5, "dev_mac", "后来的", Some(T + 5)),
        to_come(write("w3", T + 9, "dev_mac", "最新的", Some(T + 9))),
    ];
    let state = said_of(&local("最早的", Some(T)));
    let (memory, state) = kept(take_in(take(rows.clone(), None, Some(state))).unwrap());
    assert_eq!(memory.text, "后来的");
    let mut rows = rows;
    rows[2] = write("w3", T + 9, "dev_mac", "最新的", Some(T + 9));
    let here = stored(&memory, None);
    let (memory, _) = kept(take_in(take(rows, Some(here), Some(state))).unwrap());
    assert_eq!(memory.text, "最新的");
}

#[test]
fn one_told_retired_comes_back_only_when_it_is_put_back() {
    let mut rows = vec![
        write("w1", T, "dev_mac", "甲", Some(T)),
        retire("r1", T + 5, "site", "deleted"),
    ];
    let mut was = local("甲", Some(T));
    was.retired = gone(T + 5, "deleted");
    let state = said_of(&was);
    let taken = take_in(take(rows.clone(), None, Some(state.clone()))).unwrap();
    assert!(matches!(taken, Taken::Mark { .. }), "{taken:?}");
    rows.push(restore("s1", T + 9, "dev_mac"));
    let (memory, _) = kept(take_in(take(rows, None, Some(state))).unwrap());
    assert_eq!(memory.text, "甲");
}

#[test]
fn every_row_forgotten_takes_it() {
    let rows = vec![forgotten(write("w1", T, "dev_mac", "甲", Some(T)))];
    let here = local("甲", Some(T));
    let state = Some(said_of(&here));
    assert_eq!(
        take_in(take(rows.clone(), Some(here), state)).unwrap(),
        Taken::Forget
    );
    // Nor are its words written back before it is taken in, changed or not.
    let changed = local("乙", Some(T + 60_000));
    let state = Some(said_of(&local("甲", Some(T))));
    assert_eq!(
        compare(weigh(None, Some(changed.clone()), state.clone())).unwrap(),
        Compared::NeedRows
    );
    assert_eq!(
        compare(weigh(Some(rows.clone()), Some(changed), state)).unwrap(),
        Compared::Nothing
    );
    assert_eq!(take_in(take(rows, None, None)).unwrap(), Taken::Nothing);
    // No row at all is not a forget.
    let state = Some(said_of(&local("甲", Some(T))));
    assert_eq!(
        take_in(take(Vec::new(), Some(local("甲", Some(T))), state)).unwrap(),
        Taken::Nothing
    );
}

#[test]
fn every_row_forgotten_and_no_state_kept() {
    let rows = vec![forgotten(write("w1", T, "dev_mac", "甲", Some(T)))];
    let here = local("甲", Some(T));
    // Forgotten elsewhere: it goes here too.
    assert_eq!(
        take_in(take(rows.clone(), Some(here.clone()), None)).unwrap(),
        Taken::Forget
    );
    // Forgotten here, and what is here was made since: it stays.
    let asked = TakeIn {
        forgotten_here: true,
        ..take(rows.clone(), Some(here.clone()), None)
    };
    assert_eq!(take_in(asked).unwrap(), Taken::Nothing);
    // Not written back while they may be the words forgotten.
    let mut unsure = here.clone();
    unsure.words_at = None;
    for kept in [here.clone(), unsure] {
        assert_eq!(
            compare(weigh(Some(rows.clone()), Some(kept), None)).unwrap(),
            Compared::Nothing
        );
    }
    // Changed after the row forgotten: other words, and said.
    let mut later = here;
    later.words_at = Some(T + 1);
    let (out, _, _) = written(compare(weigh(Some(rows), Some(later), None)).unwrap());
    assert_eq!(kinds(&out), ["memory.write"]);
}

/// Forgotten on the site, and made again under the same id (`day_<date>`):
/// it is not forgotten again, and it is said, and so is a change of it.
#[test]
fn one_forgotten_and_made_again_under_its_id_is_said() {
    let gone = forgotten(write("w1", T, "site", "那天", Some(T)));
    let again = local("又一天", Some(T + 60_000));
    let asked = TakeIn {
        forgotten_here: true,
        ..take(vec![gone.clone()], Some(again.clone()), None)
    };
    assert_eq!(take_in(asked).unwrap(), Taken::Nothing);
    let (out, state, _) =
        written(compare(weigh(Some(vec![gone.clone()]), Some(again.clone()), None)).unwrap());
    assert_eq!(out[0].payload["text"], "又一天");
    let rows = vec![
        gone,
        row(
            "w2",
            T + 61_000,
            "site",
            "memory.write",
            Some(out[0].payload.clone()),
        ),
    ];
    let asked = TakeIn {
        forgotten_here: true,
        ..take(rows.clone(), Some(again.clone()), Some(state.clone()))
    };
    assert!(matches!(
        take_in(asked).unwrap(),
        Taken::Nothing | Taken::Mark { words_at: None, .. }
    ));
    let mut changed = again;
    changed.text = "又一天，改过".into();
    changed.words_at = Some(T + 120_000);
    let asked = weigh(Some(rows), Some(changed), Some(state));
    let (out, _, _) = written(compare(asked).unwrap());
    assert_eq!(out[0].payload["text"], "又一天，改过");
}

#[test]
fn words_forgotten_go_and_are_not_said_again() {
    let left = write("w1", T, "dev_mac", "旧的", Some(T));
    let went = forgotten(write("w2", T + 9, "site", "忘掉的话", Some(T + 9)));
    let mut here = local("忘掉的话", Some(T + 9));
    here.evidence = Some("忘掉的那句".into());
    here.when = vec!["说起它时".into()];
    let state = said_of(&here);
    let taken = take_in(take(
        vec![left.clone(), went.clone()],
        Some(here.clone()),
        Some(state.clone()),
    ))
    .unwrap();
    let Taken::Keep {
        memory,
        drop_derived,
        ..
    } = taken
    else {
        panic!("those left: {taken:?}")
    };
    assert_eq!(memory.text, "旧的");
    assert!(drop_derived && memory.evidence.is_none() && memory.when.is_empty());
    // None left to take: it stays, and what is touched beside its words does
    // not write them again.
    let rows = vec![went.clone(), retire("r1", T + 10, "dev_mac", "faded")];
    let taken = take_in(take(rows.clone(), Some(here.clone()), Some(state.clone()))).unwrap();
    assert!(matches!(taken, Taken::Mark { .. }), "{taken:?}");
    here.when.push("另一回".into());
    assert_eq!(
        compare(weigh(
            Some(rows.clone()),
            Some(here.clone()),
            Some(state.clone())
        ))
        .unwrap(),
        Compared::Nothing
    );
    // Changed after that, they are other words.
    here.words_at = Some(T + 10);
    here.text = "后来的话".into();
    let (out, _, _) =
        written(compare(weigh(Some(rows), Some(here.clone()), Some(state.clone()))).unwrap());
    assert_eq!(out[0].payload["text"], "后来的话");
    // And taken in, they stand over those left; what came beside may be
    // from the ones forgotten.
    let taken = take_in(take(vec![left, went], Some(here), Some(state))).unwrap();
    let Taken::Keep {
        memory,
        words_from,
        drop_derived,
        ..
    } = taken
    else {
        panic!("{taken:?}")
    };
    assert_eq!(memory.text, "后来的话");
    assert!(words_from == Side::Here && !drop_derived);
    assert_eq!(memory.evidence, None);
}

// ---- What came beside ----

#[test]
fn evidence_the_log_has_stands_and_fills_where_it_has_none() {
    let mut here = local("甲", Some(T));
    here.evidence = Some("旧依据".into());
    let evidence = |id: &str, at: i64, text: &str| {
        with(
            write(id, at, "dev_mac", "甲", Some(T)),
            "evidence",
            json!(text),
        )
    };
    // One said before, by whoever, is no change: the newest stands.
    let rows = vec![evidence("w1", T, "旧依据"), evidence("w2", T + 5, "新依据")];
    let (memory, _) = kept(take_in(take(rows.clone(), Some(here.clone()), None)).unwrap());
    assert_eq!(memory.evidence.as_deref(), Some("新依据"));
    // And none is filled.
    here.evidence = Some(" ".into());
    here.refs = vec!["message:s1".into()];
    let (memory, state) = kept(take_in(take(rows.clone(), Some(here.clone()), None)).unwrap());
    assert_eq!(memory.evidence.as_deref(), Some("新依据"));
    assert_eq!(memory.refs, ["message:s1"], "the log has none");
    // Only what the log has not goes out, and then nothing more.
    let here_now = stored(&memory, None);
    let (out, state, _) =
        written(compare(weigh(Some(rows), Some(here_now.clone()), Some(state))).unwrap());
    assert_eq!(out[0].payload.get("evidence"), None);
    assert_eq!(out[0].payload["refs"], json!(["message:s1"]));
    assert_eq!(
        compare(weigh(None, Some(here_now), Some(state))).unwrap(),
        Compared::Nothing
    );
}

/// Evidence changed here and not said yet, and the other end wrote since:
/// taken in first or compared first, it is said, and it is what stands.
#[test]
fn evidence_changed_here_is_said_whichever_comes_first() {
    let row_of = |id: &str, at: i64, origin: &str, evidence: &str| {
        with(
            write(id, at, origin, "甲", Some(T)),
            "evidence",
            json!(evidence),
        )
    };
    let mut here = local("甲", Some(T));
    here.evidence = Some("旧依据".into());
    let state = State {
        mark: None,
        ..said_of(&here)
    };
    here.evidence = Some("这边的新依据".into());
    let rows = vec![
        row_of("w1", T, "site", "旧依据"),
        row_of("w2", T + 5, "dev_mac", "那边的依据"),
    ];
    // Taken in first.
    let taken = take_in(take(rows.clone(), Some(here.clone()), Some(state.clone()))).unwrap();
    let after = match taken {
        Taken::Mark { state, .. } => state,
        other => panic!("it stands: {other:?}"),
    };
    for state in [after, state] {
        let asked = weigh(Some(rows.clone()), Some(here.clone()), Some(state));
        let (out, state, _) = written(compare(asked).unwrap());
        assert_eq!(kinds(&out), ["memory.write"]);
        assert_eq!(out[0].payload["evidence"], "这边的新依据");
        // Said once.
        assert_eq!(
            compare(weigh(None, Some(here.clone()), Some(state))).unwrap(),
            Compared::Nothing
        );
        let mut all = rows.clone();
        all.push(row(
            "w3",
            T + 9,
            "site",
            "memory.write",
            Some(out[0].payload.clone()),
        ));
        let mut asked = take(all, None, None);
        asked.here = "dev_ipad".into();
        let (memory, _) = kept(take_in(asked).unwrap());
        assert_eq!(memory.evidence.as_deref(), Some("这边的新依据"));
    }
}

/// Put back here to what an older write says: that is no change to say, and
/// the end is to have the newest again.
#[test]
fn a_thing_put_back_to_an_older_one_gives_way() {
    let first = write("w1", T, "dev_mac", "甲", Some(T));
    let last = write("w2", T + 9, "dev_mac", "甲", Some(T));
    for (field, older, newer) in [
        ("evidence", json!("旧依据"), json!("新依据")),
        ("refs", json!(["message:s1"]), json!(["message:s2"])),
        (
            "happened",
            json!({"from": "2026-10"}),
            json!({"from": "2026-11"}),
        ),
    ] {
        let rows = vec![
            with(first.clone(), field, older.clone()),
            with(last.clone(), field, newer),
        ];
        let (was, state) = kept(take_in(take(rows.clone(), None, None)).unwrap());
        let here = stored(&was, None);
        let mut back = here.clone();
        match field {
            "evidence" => back.evidence = Some("旧依据".into()),
            "refs" => back.refs = vec!["message:s1".into()],
            _ => back.happened = serde_json::from_value(older).unwrap(),
        }
        let ask = |local: &Local, state: &State| {
            compare(weigh(
                Some(rows.clone()),
                Some(local.clone()),
                Some(state.clone()),
            ))
            .unwrap()
        };
        assert!(again(&ask(&back, &state)), "{field}");
        let (out, looked, words_at) = written(ask(&back, &state));
        assert!(out.is_empty(), "{field}: {out:?}");
        assert_eq!((&looked.digest, &looked.mark), (&state.digest, &None));
        assert_eq!(words_at, None);
        // The same until the rows are taken in, which is at once.
        assert_eq!(ask(&back, &looked), ask(&back, &state), "{field}");
        let (memory, after) =
            kept(take_in(take(rows.clone(), Some(back.clone()), Some(looked))).unwrap());
        assert_eq!(memory, was, "{field}");
        assert_eq!(after, state, "{field}");
        assert_eq!(ask(&here, &after), Compared::Nothing, "{field}");

        // With words changed besides, those go as ever, without it, and the
        // rows are looked at again too.
        back.text = "乙".into();
        back.words_at = Some(T + 20);
        assert!(again(&ask(&back, &state)), "{field}");
        let (out, after, _) = written(ask(&back, &state));
        assert_eq!(kinds(&out), ["memory.write"], "{field}");
        assert_eq!(out[0].payload.get(field), None, "{field}");
        assert_eq!(after.mark, None, "{field}");
        // So with only a retire to say.
        back = Local {
            text: "甲".into(),
            words_at: Some(T),
            retired: gone(T + 20, "faded"),
            ..back
        };
        assert!(again(&ask(&back, &state)), "{field}");
        let (out, after, _) = written(ask(&back, &state));
        assert_eq!(kinds(&out), ["memory.retire"], "{field}");
        assert_eq!(after.mark, None, "{field}");
    }
}

/// It stays on this end, whether the log has evidence or not, and is no
/// reason to write.
#[test]
fn evidence_that_may_not_leave_stays_and_writes_nothing() {
    let mut here = local("甲", Some(T));
    here.evidence = Some("读了 /Users/me/notes/plan.md".into());
    let bare = write("w1", T, "dev_mac", "甲", Some(T));
    let told = with(bare.clone(), "evidence", json!("那边的依据"));
    for rows in [vec![bare], vec![told]] {
        let taken = take_in(take(rows.clone(), Some(here.clone()), None)).unwrap();
        let Taken::Mark { state, .. } = taken else {
            panic!("{taken:?}")
        };
        for _ in 0..2 {
            let asked = weigh(Some(rows.clone()), Some(here.clone()), Some(state.clone()));
            assert_eq!(compare(asked).unwrap(), Compared::Nothing);
        }
        // Nor compared first.
        let asked = weigh(Some(rows.clone()), Some(here.clone()), None);
        let (out, state, _) = written(compare(asked).unwrap());
        assert!(out.is_empty(), "{out:?}");
        let asked = weigh(Some(rows), Some(here.clone()), Some(state));
        assert_eq!(compare(asked).unwrap(), Compared::Nothing);
    }
}

/// Too long for a write, it is said as short as one takes, once; this end
/// keeps the whole of it.
#[test]
fn evidence_too_long_is_said_shorter_and_not_never() {
    let long = "长".repeat(4_010);
    let short: String = long.chars().take(4_000).collect();
    let mut here = local("甲", Some(T));
    here.evidence = Some(long.clone());
    let bare = write("w1", T, "dev_mac", "甲", Some(T));
    let state = said_of(&local("甲", Some(T)));
    let asked = weigh(Some(vec![bare.clone()]), Some(here.clone()), Some(state));
    let (out, state, _) = written(compare(asked).unwrap());
    assert_eq!(kinds(&out), ["memory.write"]);
    assert_eq!(out[0].payload["evidence"], json!(short));
    let rows = vec![
        bare,
        row(
            "w2",
            T + 9,
            "site",
            "memory.write",
            Some(out[0].payload.clone()),
        ),
    ];
    let taken = take_in(take(rows.clone(), Some(here.clone()), Some(state))).unwrap();
    let Taken::Mark { state, .. } = taken else {
        panic!("{taken:?}")
    };
    let asked = weigh(Some(rows.clone()), Some(here.clone()), Some(state.clone()));
    assert_eq!(compare(asked).unwrap(), Compared::Nothing);
    let mut there = take(rows.clone(), None, None);
    there.here = "dev_mac".into();
    let (memory, _) = kept(take_in(there).unwrap());
    assert_eq!(memory.evidence, Some(short.clone()));
    // What was said of it is no change of this end's own: newer evidence
    // another end wrote since takes its place, and the old is not said again.
    let mut newer = rows;
    newer.push(with(
        write("w3", T + 20, "dev_mac", "甲", Some(T)),
        "evidence",
        json!("新依据"),
    ));
    let (memory, after) =
        kept(take_in(take(newer.clone(), Some(here.clone()), Some(state.clone()))).unwrap());
    assert_eq!(memory.evidence.as_deref(), Some("新依据"));
    assert_ne!(after.digest, state.digest);
    // Nor is it said back before that: what is here is what her log was
    // told.
    let asked = weigh(Some(newer), Some(here), Some(state));
    assert_eq!(compare(asked).unwrap(), Compared::Nothing);
}

/// A key whole is looked for before the evidence is held to what a write
/// takes: cut there, it would be no key to read, and still one.
#[test]
fn evidence_with_a_key_at_the_cut_does_not_go_out() {
    let key = "sk-proj-AbCdEfGhIjKlMnOpQrStUvWxYz0123456789";
    for before in [3_995, 4_005] {
        let whole = format!("{}{key}", "长".repeat(before));
        assert!(!myriad_nodes::evidence::may_leave(&whole));
        if before < 4_000 {
            assert!(myriad_nodes::evidence::may_leave(&bounded_evidence(&whole)));
        }
        let mut here = local("甲", Some(T));
        here.evidence = Some(whole);
        let (out, state, _) =
            written(compare(weigh(Some(Vec::new()), Some(here.clone()), None)).unwrap());
        assert_eq!(kinds(&out), ["memory.write"]);
        assert_eq!(out[0].payload.get("evidence"), None, "{before}");
        // Kept here as it is, and no reason to write again, whichever comes
        // first.
        let rows = vec![row(
            "w1",
            T + 9,
            "site",
            "memory.write",
            Some(out[0].payload.clone()),
        )];
        let taken = take_in(take(rows.clone(), Some(here.clone()), Some(state.clone()))).unwrap();
        assert!(matches!(taken, Taken::Mark { .. }), "{before}: {taken:?}");
        for _ in 0..2 {
            let asked = weigh(Some(rows.clone()), Some(here.clone()), Some(state.clone()));
            assert_eq!(compare(asked).unwrap(), Compared::Nothing, "{before}");
        }
    }
}

/// It may be what came with the words forgotten.
#[test]
fn evidence_nobody_said_goes_when_a_write_was_forgotten() {
    let mut here = local("甲", Some(T));
    here.evidence = Some("没人说过的".into());
    here.refs = vec!["message:s1".into()];
    here.happened = Some(Happened {
        from: "2026-10".into(),
        to: None,
        about: false,
    });
    let bare = write("w1", T, "dev_mac", "甲", Some(T));
    let gone = forgotten(write("w0", T - 5, "dev_mac", "甲", Some(T - 5)));
    let told = with(bare.clone(), "evidence", json!("那边的依据"));
    for (left, evidence) in [(bare, None), (told, Some("那边的依据"))] {
        let rows = vec![gone.clone(), left];
        let (memory, _) = kept(take_in(take(rows.clone(), Some(here.clone()), None)).unwrap());
        assert_eq!(memory.evidence.as_deref(), evidence);
        assert!(memory.refs.is_empty() && memory.happened.is_none());
        // Nor is it written before that.
        let (out, _, _) = written(compare(weigh(Some(rows), Some(here.clone()), None)).unwrap());
        assert!(out.is_empty(), "{out:?}");
    }
}

#[test]
fn a_write_back_does_not_say_old_evidence_again() {
    // This end adds when it comes to mind, not knowing of the evidence
    // written since.
    let first = with(
        write("w1", T, "dev_mac", "甲", Some(T)),
        "evidence",
        json!("旧依据"),
    );
    let mut here = local("甲", Some(T));
    here.evidence = Some("旧依据".into());
    let state = said_of(&here);
    here.when = vec!["说起甲时".into()];
    let (out, _, _) =
        written(compare(weigh(Some(vec![first.clone()]), Some(here), Some(state))).unwrap());
    assert_eq!(out[0].payload["when"], json!(["说起甲时"]));
    assert_eq!(out[0].payload.get("evidence"), None);
    // So the newer one stands on every end.
    let newer = with(
        write("w2", T + 10, "dev_mac", "甲", Some(T)),
        "evidence",
        json!("新依据"),
    );
    let back = row(
        "w3",
        T + 20,
        "site",
        "memory.write",
        Some(out[0].payload.clone()),
    );
    let mut asked = take(vec![first, newer, back], None, None);
    asked.here = "dev_ipad".into();
    let (memory, _) = kept(take_in(asked).unwrap());
    assert_eq!(memory.evidence.as_deref(), Some("新依据"));
    assert_eq!(memory.when, ["说起甲时"]);
}

#[test]
fn when_it_comes_to_mind_is_everyones() {
    let rows = vec![
        with(
            write("w1", T, "dev_mac", "甲", Some(T)),
            "when",
            json!(["早先的"]),
        ),
        with(
            write("w2", T + 1, "dev_mac", "甲", Some(T)),
            "when",
            json!(["说起猫时"]),
        ),
        with(
            write("w3", T + 2, "dev_ipad", "甲", Some(T)),
            "when",
            json!(["下雨天"]),
        ),
    ];
    let mut here = local("甲", Some(T));
    here.when = vec!["周末".into()];
    let (memory, _) = kept(take_in(take(rows, Some(here), None)).unwrap());
    let mut when = memory.when.clone();
    when.sort();
    // Each end's newest, and this end's own.
    assert_eq!(when, ["下雨天", "周末", "说起猫时"]);
}

// ---- Who it came from, and where ----

#[test]
fn a_guessed_speaker_never_goes_out() {
    // The Mac did not say whose words they are; the site took them for the
    // person's.
    let rows = vec![write("w1", T, "dev_mac", "甲", Some(T))];
    let Taken::Keep { speaker, state, .. } = take_in(take(rows.clone(), None, None)).unwrap()
    else {
        panic!("new here")
    };
    assert_eq!(speaker, None);
    let mut here = local("甲", Some(T));
    here.speaker = Some(MemorySpeaker::Partner);
    let had = weigh(Some(rows.clone()), Some(here.clone()), Some(state.clone()));
    assert_eq!(compare(had).unwrap(), Compared::Nothing);
    here.when = vec!["说起甲时".into()];
    let more = weigh(Some(rows.clone()), Some(here.clone()), Some(state));
    let (out, _, _) = written(compare(more).unwrap());
    assert_eq!(out[0].payload.get("speaker"), None);
    // An end that wrote it first says its own, later too.
    let own = vec![write("w1", T, "site", "甲", Some(T))];
    let (out, _, _) = written(compare(weigh(Some(own), Some(here), None)).unwrap());
    assert_eq!(out[0].payload["speaker"], "partner");
}

#[test]
fn a_guess_gives_way_to_a_write_that_says() {
    let rows = vec![
        write("w1", T, "dev_mac", "甲", Some(T)),
        with(
            write("w2", T + 9, "dev_mac", "甲", Some(T)),
            "speaker",
            json!("her"),
        ),
    ];
    let mut here = local("甲", Some(T));
    here.speaker = Some(MemorySpeaker::Partner);
    let taken = take_in(take(rows.clone(), Some(here.clone()), None)).unwrap();
    let Taken::Keep { speaker, state, .. } = taken else {
        panic!("{taken:?}")
    };
    assert_eq!(speaker, Some(MemorySpeaker::Her));
    // Before that was taken in, the guess is not said over it.
    let mut early = here.clone();
    early.when = vec!["说起甲时".into()];
    let (out, _, _) = written(compare(weigh(Some(rows.clone()), Some(early), None)).unwrap());
    assert_eq!(out[0].payload["speaker"], "her");
    here.speaker = Some(MemorySpeaker::Her);
    assert_eq!(
        compare(weigh(None, Some(here.clone()), Some(state.clone()))).unwrap(),
        Compared::Nothing
    );
    assert_eq!(
        take_in(take(rows, Some(here), Some(state))).unwrap(),
        Taken::Nothing
    );
    // One this end has from a write that said so stays as it has it.
    let rows = vec![
        with(
            write("w1", T, "dev_mac", "甲", Some(T)),
            "speaker",
            json!("partner"),
        ),
        with(
            write("w2", T + 9, "dev_mac", "甲", Some(T)),
            "speaker",
            json!("her"),
        ),
    ];
    let mut here = local("甲", Some(T));
    here.speaker = Some(MemorySpeaker::Partner);
    let taken = take_in(take(rows, Some(here), None)).unwrap();
    assert!(matches!(taken, Taken::Mark { .. }), "{taken:?}");
}

#[test]
fn a_word_for_where_that_this_end_does_not_keep_is_not_said_back() {
    let rows = vec![with(
        write("w1", T, "dev_mac", "甲", Some(T)),
        "source",
        json!("screen_time"),
    )];
    for (sources, want) in [
        (vec![], None),
        (vec!["screen_time".to_string()], Some("screen_time")),
    ] {
        let mut asked = take(rows.clone(), None, None);
        asked.sources = sources;
        let Taken::Keep {
            memory,
            source,
            state,
            ..
        } = take_in(asked).unwrap()
        else {
            panic!("new here")
        };
        assert_eq!(source.as_deref(), want);
        // Kept as the end keeps it, it is in step: nothing to write.
        let mut here = stored(&memory, None);
        here.source = source;
        assert_eq!(
            compare(weigh(None, Some(here), Some(state))).unwrap(),
            Compared::Nothing
        );
    }
}

#[test]
fn a_new_one_says_who_wrote_it_first_and_when_it_was_made() {
    let rows = vec![
        to_come(write("w0", T, "dev_ipad", "没到的", Some(T))),
        with(
            write("w1", T + 5, "dev_mac", "甲", Some(T)),
            "at",
            json!(T - 9),
        ),
        with(
            write("w2", T + 9, "site", "乙", Some(T + 9)),
            "speaker",
            json!("her"),
        ),
    ];
    let mut asked = take(rows, None, None);
    asked.here = "dev_new".into();
    let Taken::Keep {
        origin,
        at,
        speaker,
        new,
        ..
    } = take_in(asked).unwrap()
    else {
        panic!("new here")
    };
    assert!(new);
    assert_eq!((origin.as_deref(), at), (Some("dev_mac"), Some(T - 9)));
    assert_eq!(speaker, Some(MemorySpeaker::Her));
}

// ---- The state ----

/// Rows as an end's own scan has them, without a body.
fn scan(rows: &[LogRow]) -> SeenIn {
    SeenIn {
        here: "site".into(),
        rows: rows
            .iter()
            .map(|row| SeenRow {
                id: row.id.clone(),
                origin: row.origin.clone(),
                kind: row.kind.clone(),
                forgotten: row.forgotten,
                bodied: row.body.is_some(),
            })
            .collect(),
    }
}

#[test]
fn what_was_seen_says_whether_there_is_anything_new() {
    let mut rows = vec![
        write("w1", T, "dev_mac", "甲", Some(T)),
        to_come(write("w2", T + 1, "dev_mac", "乙", Some(T + 1))),
    ];
    let here = local("甲", Some(T));
    let Taken::Mark { state, .. } = take_in(take(rows.clone(), Some(here), None)).unwrap() else {
        panic!("the same words")
    };
    let mark = state.mark.unwrap();
    let mut parts = mark.split('|');
    assert_eq!(parts.next(), Some("3"));
    let before = seen(scan(&rows));
    assert_eq!(parts.next(), Some(before.as_str()));
    // In whatever order; not a row of its own; but a body, a row of
    // another end's, or a write forgotten, whoever wrote it.
    rows.reverse();
    assert_eq!(seen(scan(&rows)), before);
    rows.push(write("w3", T + 2, "site", "丙", Some(T + 2)));
    assert_eq!(seen(scan(&rows)), before);
    let mut gone = rows.clone();
    gone[2] = forgotten(gone[2].clone());
    assert_ne!(seen(scan(&gone)), before);
    let mut came = rows.clone();
    came[0] = write("w2", T + 1, "dev_mac", "乙", Some(T + 1));
    assert_ne!(seen(scan(&came)), before);
    rows.push(retire("r1", T + 3, "dev_mac", "faded"));
    assert_ne!(seen(scan(&rows)), before);
}

#[test]
fn a_mark_from_before_is_read_without_writing() {
    let rows = vec![
        write("w1", T, "site", "甲", None),
        with(
            write("w2", T + 5, "dev_mac", "乙", None),
            "when",
            json!(["说起乙时"]),
        ),
    ];
    let mut here = local("乙", None);
    here.when = vec!["说起乙时".into()];
    here.changed_at = T + 90_000;
    for mark in [
        None,
        Some("w2".to_string()),
        Some("ab|cd|ef".to_string()),
        Some(String::new()),
    ] {
        let had = State {
            mark,
            ..said_of(&here)
        };
        let taken = take_in(take(rows.clone(), Some(here.clone()), Some(had.clone()))).unwrap();
        let Taken::Mark { state, words_at } = taken else {
            panic!("{taken:?}")
        };
        assert_eq!(state.digest, had.digest);
        assert!(state.mark.as_deref().unwrap().starts_with("3|"));
        // Kept without when its words changed: as of the write that says
        // them, for the end to keep.
        assert_eq!(words_at, Some(T + 5));
        let mut filled = here.clone();
        filled.words_at = words_at;
        assert_eq!(
            take_in(take(
                rows.clone(),
                Some(filled.clone()),
                Some(state.clone())
            ))
            .unwrap(),
            Taken::Nothing
        );
        for kept in [&here, &filled] {
            assert_eq!(
                compare(weigh(None, Some(kept.clone()), Some(state.clone()))).unwrap(),
                Compared::Nothing
            );
        }
    }
}

/// The site's digest as it was made in `her_log/memories.rs` before it came
/// here, for each thing that counts only once a memory has it.
#[test]
fn the_digest_is_the_sites_as_it_was() {
    let mut here = local("养了一只猫", None);
    here.kind = "preference".into();
    here.cues = vec!["猫".into(), "宠物".into()];
    let bare = said_of(&here).digest;
    assert_eq!(bare, "memory:6ecf453bc8832f7a6c254f19238ff572");
    here.speaker = Some(MemorySpeaker::Partner);
    here.source = Some("chat".into());
    here.when = vec!["说起宠物时".into()];
    here.evidence = Some("她说「养了一只猫」".into());
    here.refs = vec!["message:m1".into()];
    here.happened = Some(Happened {
        from: "2026-10".into(),
        to: None,
        about: true,
    });
    here.retired = gone(T, "faded");
    let full = said_of(&here).digest;
    assert_eq!(full, "retired:ed93c2c512462b4da561c8d94498c60f");
    // When its words changed is no part of it.
    here.words_at = Some(T);
    assert_eq!(said_of(&here).digest, full);
}

/// As on the site now: only its own rows, no other end's, no mark and no
/// `wordsAt` anywhere. The first look leaves the digest as it was, byte for
/// byte, and writes nothing to the log, whatever the digest was made of.
#[test]
fn one_only_the_site_wrote_keeps_its_digest_when_first_read() {
    let mut here = local("养了一只猫", None);
    here.changed_at = T + 80_000;
    here.speaker = Some(MemorySpeaker::Partner);
    here.source = Some("chat".into());
    let body = json!({"speaker": "partner", "source": "chat"});
    let mut first = write("w1", T, "site", "养了一只猫", None);
    for field in ["speaker", "source"] {
        first = with(first, field, body[field].clone());
    }
    for digest in [said_of(&here).digest, "memory:made-another-way".into()] {
        let had = State {
            digest: digest.clone(),
            mark: None,
        };
        let taken = take_in(take(vec![first.clone()], Some(here.clone()), Some(had))).unwrap();
        let Taken::Mark { state, .. } = taken else {
            panic!("{taken:?}")
        };
        assert_eq!(state.digest, digest);
    }
}

#[test]
fn a_legacy_digest_only_changes_its_form() {
    let here = local("甲", None);
    let state = State {
        digest: "memory:0ldf0rm".into(),
        mark: Some("3|s|b".into()),
    };
    let mut asked = weigh(None, Some(here.clone()), Some(state.clone()));
    asked.legacy_digest = Some("memory:0ldf0rm".into());
    let (out, now, words_at) = written(compare(asked).unwrap());
    assert!(out.is_empty() && words_at.is_none());
    assert_eq!(now.digest, said_of(&here).digest);
    assert_eq!(now.mark, state.mark);
    // Retired since: only that is said.
    let mut went = here.clone();
    went.retired = gone(T, "faded");
    let mut asked = weigh(None, Some(went), Some(state.clone()));
    asked.legacy_digest = Some("retired:0ldf0rm".into());
    assert_eq!(
        kinds(&written(compare(asked).unwrap()).0),
        ["memory.retire"]
    );
    // Changed since: written.
    let mut asked = weigh(None, Some(here), Some(state));
    asked.legacy_digest = Some("memory:an0ther".into());
    assert_eq!(compare(asked).unwrap(), Compared::NeedRows);
}

// ---- What is written ----

#[test]
fn only_whether_it_is_in_use_needs_no_rows() {
    let mut here = local("甲", Some(T));
    let state = said_of(&here);
    here.retired = gone(T + 9, "superseded");
    here.retired.as_mut().unwrap().by = Some("memory:m2".into());
    let (out, state, _) = written(compare(weigh(None, Some(here.clone()), Some(state))).unwrap());
    assert_eq!(kinds(&out), ["memory.retire"]);
    assert_eq!(
        out[0].payload,
        json!({"at": T + 9, "why": "superseded", "by": "memory:m2"})
    );
    here.retired = None;
    let (out, _, _) = written(compare(weigh(None, Some(here), Some(state))).unwrap());
    assert_eq!(kinds(&out), ["memory.restore"]);
}

/// Said retired already, only its words are said when they change: a retire
/// said again would stand over another end's restore.
#[test]
fn one_retired_and_written_again_is_not_retired_again() {
    let mut had = local("甲", Some(T));
    had.retired = gone(T + 5, "faded");
    let state = said_of(&had);
    let mut here = had;
    here.text = "乙".into();
    here.words_at = Some(T + 20);
    let first = write("w1", T, "site", "甲", Some(T));
    let mut rows = vec![first.clone(), retire("r1", T + 5, "site", "faded")];
    for put_back in [false, true] {
        if put_back {
            // On the Mac, and not taken in here yet.
            rows.push(restore("s1", T + 30, "dev_mac"));
        }
        let asked = weigh(Some(rows.clone()), Some(here.clone()), Some(state.clone()));
        let (out, after, _) = written(compare(asked).unwrap());
        assert_eq!(kinds(&out), ["memory.write"]);
        assert!(after.digest.starts_with("retired:"));
        let mut all = rows.clone();
        all.push(row(
            "w2",
            T + 40,
            "site",
            "memory.write",
            Some(out[0].payload.clone()),
        ));
        let taken = take_in(take(all.clone(), Some(here.clone()), Some(after))).unwrap();
        let mut there = take(all, Some(local("甲", Some(T))), None);
        there.here = "dev_mac".into();
        let there = kept(take_in(there).unwrap()).0;
        assert_eq!(there.text, "乙");
        assert_eq!(there.retired.is_some(), !put_back);
        if put_back {
            assert_eq!(kept(taken).0.retired, None);
        } else {
            assert!(matches!(taken, Taken::Mark { .. }), "{taken:?}");
        }
    }
    // Her log has no such row after all: it is said.
    let asked = weigh(Some(vec![first]), Some(here), Some(state));
    let (out, _, _) = written(compare(asked).unwrap());
    assert_eq!(kinds(&out), ["memory.write", "memory.retire"]);
}

/// What an older end would read of a write alone (in use again) never comes
/// to it: every write from here says when its words changed, and one that
/// does goes only to a core that reads these rows as [`Log::read`] does.
#[test]
fn every_write_says_when_its_words_changed_and_goes_to_no_older_core() {
    let me = "partner_0199d5c0800011111111111111111111";
    let audience = format!("personal:{me}");
    let mut retired = local("甲", Some(T));
    retired.retired = gone(T + 5, "faded");
    let state = said_of(&retired);
    retired.text = "乙".into();
    let mut more = local("甲", Some(T));
    more.when = vec!["说起甲时".into()];
    let first = vec![
        write("w1", T, "site", "甲", None),
        retire("r1", T + 5, "site", "faded"),
    ];
    let mut never_kept = local("甲", None);
    never_kept.changed_at = T + 7;
    for (n, (rows, local, state)) in [
        (Vec::new(), never_kept, None),
        (first.clone(), retired, Some(state)),
        (first, more, None),
    ]
    .into_iter()
    .enumerate()
    {
        let (out, _, _) = written(compare(weigh(Some(rows), Some(local), state)).unwrap());
        assert_eq!(kinds(&out), ["memory.write"], "{n}");
        let body = &out[0].payload;
        assert!(body["wordsAt"].is_i64(), "{n}: {body}");
        for (abi, too_old) in [(7, true), (8, false)] {
            let sent = myriad_nodes::wire::send(
                serde_json::from_value(json!({
                    "audience": audience,
                    "rows": [{
                        "version": 1, "id": "w9", "origin": "site", "author": "her", "epoch": 1,
                        "dseq": 1, "hlc": hlc(T + 9, "site"), "audience": audience,
                        "subject": me, "object": "memory:m1", "kind": "memory.write",
                        "payload": {"ref": "body:w9"}, "replicate": "shared",
                    }],
                    "bodies": {"w9": body},
                    "holder": {"core": "pc", "owner": me},
                    "here": me,
                    "peerAbi": abi,
                    "ledger": [],
                }))
                .unwrap(),
            )
            .unwrap();
            assert_eq!(sent.too_old, too_old, "{n}, to {abi}");
            assert_eq!(sent.batches.is_empty(), too_old, "{n}, to {abi}");
        }
    }
}

/// Its reason and the one that holds it now are put in order, not a reason
/// to say nothing.
#[test]
fn a_retire_is_said_however_it_was_kept() {
    let state = said_of(&local("甲", Some(T)));
    for (why, by, said) in [
        ("", None, json!({"at": T + 9, "why": "faded"})),
        ("  ", Some("m2"), json!({"at": T + 9, "why": "faded"})),
        (
            "a_reason_that_is_longer_than_kept",
            Some("memory:m2"),
            json!({"at": T + 9, "why": "a_reason_that_is", "by": "memory:m2"}),
        ),
    ] {
        let mut here = local("甲", Some(T));
        here.retired = Some(Retired {
            at: T + 9,
            why: why.into(),
            by: by.map(str::to_string),
        });
        let asked = weigh(None, Some(here.clone()), Some(state.clone()));
        let (out, after, _) = written(compare(asked).unwrap());
        assert_eq!(kinds(&out), ["memory.retire"]);
        assert_eq!(out[0].payload, said);
        // And what changes after that still goes.
        here.text = "乙".into();
        here.words_at = Some(T + 20);
        here.retired = None;
        let rows = vec![
            write("w1", T, "site", "甲", Some(T)),
            retire("r1", T + 9, "site", "faded"),
        ];
        let (out, _, _) = written(compare(weigh(Some(rows), Some(here), Some(after))).unwrap());
        assert_eq!(kinds(&out), ["memory.write", "memory.restore"]);
    }
}

#[test]
fn a_memory_is_written_whole_and_says_when_its_words_changed() {
    let mut here = local(" 甲 ", None);
    here.changed_at = T + 5;
    here.retired = gone(T + 9, "faded");
    let mut asked = weigh(Some(Vec::new()), Some(here), None);
    asked.replaces = vec!["memory:m0".into()];
    let (out, state, words_at) = written(compare(asked).unwrap());
    assert_eq!(kinds(&out), ["memory.write", "memory.retire"]);
    assert_eq!(
        out[0].payload,
        json!({"at": T, "text": "甲", "kind": "fact", "replaces": ["memory:m0"], "wordsAt": T + 5})
    );
    assert_eq!(words_at, Some(T + 5));
    assert!(state.digest.starts_with("retired:"));
}

#[test]
fn what_her_log_has_already_is_not_written_again() {
    // Changed here to what the Mac wrote too: one row says it.
    let rows = vec![
        write("w1", T, "site", "甲", Some(T)),
        write("w2", T + 9, "dev_mac", "乙", Some(T + 9)),
    ];
    let state = said_of(&local("甲", Some(T)));
    let (out, state, _) = written(
        compare(weigh(
            Some(rows),
            Some(local("乙", Some(T + 5))),
            Some(state),
        ))
        .unwrap(),
    );
    assert!(out.is_empty());
    assert_eq!(state.digest, said_of(&local("乙", None)).digest);
}

#[test]
fn what_they_asked_her_not_to_keep_and_what_says_nothing_are_not_written() {
    let mut asked = local("别记这个", Some(T));
    let state = said_of(&asked);
    asked.words_stay = true;
    asked.retired = gone(T, "faded");
    assert_eq!(
        compare(weigh(Some(Vec::new()), Some(asked), Some(state))).unwrap(),
        Compared::Nothing
    );
    let blank = local("  ", Some(T));
    let Compared::Skip { state } =
        compare(weigh(Some(Vec::new()), Some(blank.clone()), None)).unwrap()
    else {
        panic!("a blank text is not written")
    };
    assert!(state.digest.starts_with("skipped:"));
    assert_eq!(
        compare(weigh(None, Some(blank), Some(state))).unwrap(),
        Compared::Nothing
    );
}

/// Words her log would not take, of one it has already: gone from here, put
/// away or put back, that is said all the same.
#[test]
fn what_becomes_of_one_whose_new_words_were_not_taken_is_still_said() {
    let rows = vec![write("w1", T, "site", "甲", Some(T))];
    let had = said_of(&local("甲", Some(T)));
    let old = in_log(&had.digest).unwrap().1.to_string();
    let mut bad = local("乙", Some(T + 9));
    bad.cues = vec!["  ".into()];

    let skip = |state: Option<State>| {
        let answer = compare(weigh(Some(rows.clone()), Some(bad.clone()), state)).unwrap();
        let Compared::Skip { state } = answer else {
            panic!("an empty cue is not written: {answer:?}")
        };
        state
    };
    // With a state from before or none, what the log has is kept beside.
    let state = skip(Some(had.clone()));
    assert_eq!(skip(None), state);
    assert!(state.digest.starts_with("skipped:"));
    assert_eq!(in_log(&state.digest), Some((false, old.as_str())));
    // Not looked at again as it is.
    assert_eq!(
        compare(weigh(None, Some(bad.clone()), Some(state.clone()))).unwrap(),
        Compared::Nothing
    );

    // Gone from here.
    let (out, after, _) = written(compare(weigh(None, None, Some(state.clone()))).unwrap());
    assert_eq!(kinds(&out), ["memory.retire"]);
    assert_eq!(out[0].payload["why"], "deleted");
    assert_eq!(after.digest, in_use(true, &old));
    // Taken in before that was said, it is not brought back where she lives.
    let mut gone_here = take(rows.clone(), None, Some(state.clone()));
    gone_here.follows = false;
    assert!(!matches!(take_in(gone_here).unwrap(), Taken::Keep { .. }));

    // Put away: said once, without its words.
    let mut away = bad.clone();
    away.retired = gone(T + 20, "faded");
    let (out, after, words_at) =
        written(compare(weigh(Some(rows.clone()), Some(away.clone()), Some(state))).unwrap());
    assert_eq!(kinds(&out), ["memory.retire"]);
    assert_eq!(words_at, None);
    assert_eq!(in_log(&after.digest), Some((true, old.as_str())));
    assert_eq!(
        compare(weigh(None, Some(away.clone()), Some(after.clone()))).unwrap(),
        Compared::Nothing
    );

    // Put back, and then in words the log takes.
    let mut told = rows.clone();
    told.push(retire("r1", T + 20, "site", "faded"));
    let (out, after, _) =
        written(compare(weigh(Some(told.clone()), Some(bad.clone()), Some(after))).unwrap());
    assert_eq!(kinds(&out), ["memory.restore"]);
    assert_eq!(in_log(&after.digest), Some((false, old.as_str())));
    told.push(restore("s1", T + 30, "site"));
    let good = local("丙", Some(T + 40));
    let (out, after, _) =
        written(compare(weigh(Some(told), Some(good.clone()), Some(after))).unwrap());
    assert_eq!(kinds(&out), ["memory.write"]);
    assert_eq!(after.digest, said_of(&good).digest);
}

/// A state from before that says only what was not taken reads as it did.
#[test]
fn a_skipped_state_from_before_says_nothing_of_the_log() {
    assert_eq!(in_log("skipped:abc"), None);
    assert_eq!(not_taken("skipped:abc"), Some("abc"));
    assert_eq!(not_taken("skipped:abc|retired:def"), Some("abc"));
    assert_eq!(in_log("skipped:abc|retired:def"), Some((true, "def")));
    assert_eq!(not_taken("memory:abc"), None);
}

#[test]
fn a_row_with_no_clock_is_refused_without_a_word_of_it() {
    let mut bad = write("w1", T, "dev_mac", "甲", Some(T));
    bad.hlc = "昨天-secret".into();
    let error = take_in(take(vec![bad], None, None)).unwrap_err();
    assert!(!error.to_string().contains("secret"));
}

#[test]
fn a_row_given_twice_or_in_another_order_is_the_same() {
    let rows = vec![
        write("w1", T, "dev_mac", "甲", Some(T)),
        write("w2", T + 5, "site", "乙", Some(T + 5)),
        retire("r1", T + 9, "dev_mac", "faded"),
    ];
    let answer = take_in(take(rows.clone(), Some(local("甲", Some(T))), None)).unwrap();
    let mut mixed: Vec<LogRow> = rows.iter().rev().cloned().collect();
    mixed.push(to_come(rows[0].clone()));
    mixed.push(rows[1].clone());
    assert_eq!(
        take_in(take(mixed, Some(local("甲", Some(T))), None)).unwrap(),
        answer
    );
}
