//! What a refused row's place is (`log.refused`): what admit says of it,
//! how it goes on to another side, how it merges with the row itself, and
//! that it folds to nothing.

use std::collections::BTreeMap;

use myriad_persona_sync::Rev;

use super::*;
use crate::{
    admit::Reason,
    vector::{answer, holdings},
};

const AUDIENCE: &str = "personal:partner_0199d5c0b00044444444444444444444";
const PARTNER: &str = "partner_0199d5c0b00044444444444444444444";

fn holder(core: Core) -> Holder {
    Holder {
        core,
        owner: PARTNER.into(),
    }
}

fn row(id: &str, dseq: u64, object: &str, kind: &str) -> Row {
    Row {
        version: LOG_VERSION,
        id: id.into(),
        origin: "dev_mac".into(),
        author: Author::Owner,
        epoch: None,
        dseq: Some(dseq),
        hlc: Rev::new(1_760_000_000_000 + dseq, 0, "dev_mac").unwrap(),
        audience: AUDIENCE.into(),
        subject: None,
        object: object.into(),
        kind: kind.into(),
        payload: Some(Payload {
            reference: format!("blob:{id}"),
            key: None,
        }),
        replicate: Replicate::Shared,
        forgotten: false,
        to: None,
        takes: Vec::new(),
    }
}

/// A row of a kind this core knows, in a row version only a newer core
/// reads.
fn newer() -> Row {
    let mut one = row("m1", 1, "node:a", "node.noted");
    one.version = LOG_VERSION + 1;
    one
}

fn admit_as(rows: Vec<Row>, holder: Holder, known: BTreeMap<String, String>) -> Admitted {
    admit(AdmitInput {
        rows,
        now: 1_760_000_100_000_000,
        known,
        members: BTreeMap::new(),
        ledger: Some(Vec::new()),
        epochs: BTreeMap::new(),
        holder,
        peer: PARTNER.into(),
    })
    .unwrap()
}

fn merged(log: Vec<Row>, incoming: Vec<Row>) -> Merged {
    merge(MergeInput {
        log,
        incoming,
        ledger: Vec::new(),
        holder: Some(holder(Core::Server)),
    })
    .unwrap()
}

fn take(log: Vec<Row>, rows: Vec<Row>, side: Holder) -> Vec<Row> {
    let admitted = admit_as(rows, side, BTreeMap::new());
    merged(log, admitted.accepted).log
}

fn folded(rows: Vec<Row>) -> Folded {
    fold(FoldInput {
        rows,
        leases: Vec::new(),
        deputies: Vec::new(),
        ledger: Vec::new(),
    })
    .unwrap()
}

#[test]
fn a_row_refused_for_good_is_taken_as_its_place_and_still_listed() {
    let admitted = admit_as(
        vec![newer(), row("m2", 2, "node:a", "node.noted")],
        holder(Core::Server),
        BTreeMap::new(),
    );
    assert_eq!(admitted.refused.len(), 1);
    let refusal = &admitted.refused[0];
    assert_eq!((refusal.id.as_str(), refusal.reason), ("m1", Reason::Envelope));
    assert!(refusal.placed);
    let place = &admitted.accepted[0];
    assert_eq!(Some(place.clone()), newer().place_of_refused());
    assert_eq!(
        (place.kind.as_str(), place.object.as_str(), place.dseq),
        (kinds::PLACE, "refused:m1", Some(1))
    );
    assert_eq!((place.author, place.epoch), (Author::Owner, None));
    assert!(place.payload.is_none() && place.subject.is_none());
    assert_eq!((&place.hlc, &place.origin), (&newer().hlc, &newer().origin));
    assert!(place.is_place_of(&newer()));
    place.check().unwrap();
    assert_eq!(admitted.accepted[1].id, "m2");
    let listed = serde_json::to_value(refusal).unwrap();
    assert_eq!(listed["placed"], true);

    // Its object in another audience of the same partner: which audience is
    // the first row's, so no place.
    let mut moved = newer();
    moved.version = LOG_VERSION;
    let known = BTreeMap::from([("node:a".to_string(), "own:".to_string())]);
    let admitted = admit_as(vec![moved], holder(Core::Server), known);
    assert_eq!(admitted.refused[0].reason, Reason::AudienceChanged);
    assert!(!admitted.refused[0].placed);
    assert!(admitted.accepted.is_empty(), "{:?}", admitted.accepted);
}

#[test]
fn a_row_that_may_forget_is_never_placed() {
    // A forget with a payload: one this core cannot check.
    let forget = row("f1", 1, "memory:m", "forget");
    let newer_forget = row("f2", 2, "memory:m", "forget.part");
    let newer_retract = row("f3", 3, "node:a", "retract_all");
    let about_subject = row("f4", 4, "subject:o1", "node.from_a_newer_core");
    let about_row = row("f5", 5, "row:m9", "node.from_a_newer_core");
    let mut naming = row("f6", 6, "node:a", "node.from_a_newer_core");
    naming.to = Some("node:b".into());
    let mut listing = row("f7", 7, "node:a", "node.from_a_newer_core");
    listing.takes = vec!["m9".into()];
    let rows = vec![
        forget,
        newer_forget,
        newer_retract,
        about_subject,
        about_row,
        naming,
        listing,
    ];
    for one in &rows {
        assert!(one.may_forget(), "{one:?}");
        assert!(one.place_of_refused().is_none(), "{one:?}");
    }
    let admitted = admit_as(rows.clone(), holder(Core::Server), BTreeMap::new());
    assert!(admitted.accepted.is_empty(), "{:?}", admitted.accepted);
    assert_eq!(admitted.refused.len(), rows.len());
    assert!(
        admitted
            .refused
            .iter()
            .all(|refused| refused.reason == Reason::Envelope && !refused.placed),
        "{:?}",
        admitted.refused
    );
    // A kind that only begins like one is not taken for it.
    assert!(!row("g1", 1, "node:a", "forgetful.node").may_forget());
    assert!(!newer().may_forget());
}

#[test]
fn only_a_known_kind_that_says_only_what_it_says_is_placed() {
    assert!(newer().may_place());
    let mut latest = row("v1", 1, "node:a", "node.view_changed");
    latest.version = LOG_VERSION + 1;
    assert!(latest.may_place() && latest.place_of_refused().is_some());
    // Not known here: never, whatever it is named or is about.
    for kind in ["memory.purge", "node.from_a_newer_core", "persona.cleared"] {
        let mut one = row("u1", 1, "memory:x", kind);
        one.object = format!("{}:x", kind.split('.').next().unwrap());
        assert!(!one.may_forget(), "{kind}");
        assert!(!one.may_place() && one.place_of_refused().is_none(), "{kind}");
        let admitted = admit_as(vec![one], holder(Core::Server), BTreeMap::new());
        assert!(admitted.accepted.is_empty(), "{kind}: {:?}", admitted.accepted);
        assert!(!admitted.refused[0].placed);
    }
    // Known, but retiring, restoring, naming another node or forgetting.
    for kind in ["memory.retire", "memory.restore", "node.absorbed", "node.split_off", "forget"] {
        let mut one = row("k1", 1, "memory:x", kind);
        one.version = LOG_VERSION + 1;
        assert!(!one.may_place() && one.place_of_refused().is_none(), "{kind}");
    }
}

#[test]
fn a_row_refused_for_now_or_with_no_place_takes_none() {
    // Epochs, members and this side's id may change: no place.
    let mut back = row("m1", 1, "node:a", "node.noted");
    back.author = Author::Her;
    back.epoch = Some(1);
    let refused = admit(AdmitInput {
        rows: vec![back],
        now: 1_760_000_100_000_000,
        known: BTreeMap::new(),
        members: BTreeMap::new(),
        ledger: Some(Vec::new()),
        epochs: BTreeMap::from([(
            AUDIENCE.to_string(),
            BTreeMap::from([("dev_mac".to_string(), 2)]),
        )]),
        holder: holder(Core::Server),
        peer: PARTNER.into(),
    })
    .unwrap();
    assert_eq!(refused.refused[0].reason, Reason::EpochBack);
    assert!(!refused.refused[0].placed);
    assert!(refused.accepted.is_empty());
    let listed = serde_json::to_value(&refused.refused[0]).unwrap();
    assert!(listed.get("placed").is_none(), "{listed}");

    // No place to keep: a local row, a row with no count, a clock of
    // another side, an audience this side may not hold.
    let mut local = newer();
    local.replicate = Replicate::Local;
    local.dseq = None;
    let mut uncounted = newer();
    uncounted.dseq = None;
    let mut clocked = newer();
    clocked.hlc = Rev::new(1_760_000_000_001, 0, "dev_win").unwrap();
    let mut group = newer();
    group.audience = "group:g1".into();
    for (one, side) in [
        (local, Core::Server),
        (uncounted, Core::Server),
        (clocked, Core::Server),
        (group, Core::Pc),
    ] {
        assert!(one.place_of_refused().is_none() || side == Core::Pc, "{one:?}");
        let admitted = admit_as(vec![one.clone()], holder(side), BTreeMap::new());
        assert!(admitted.accepted.is_empty(), "{one:?}: {:?}", admitted.accepted);
        assert!(!admitted.refused[0].placed);
    }
}

#[test]
fn a_place_goes_on_and_the_side_it_reaches_keeps_up() {
    let mac = vec![
        newer(),
        row("m2", 2, "node:a", "node.noted"),
        row("m3", 3, "node:b", "node.noted"),
    ];
    let site = take(Vec::new(), answer(&mac, &Vector::new()).unwrap(), holder(Core::Server));
    // Another computer of the partner's, from the server: the place goes
    // as any shared row, and its count meets the server's.
    let theirs = Vector::new();
    let sent = crate::vector::answer_to(&site, &theirs, &holder(Core::Pc), PARTNER).unwrap();
    assert!(sent.held_back.is_empty());
    let win = take(Vec::new(), sent.rows, holder(Core::Pc));
    assert_eq!(holdings(&win).unwrap(), holdings(&site).unwrap());
    assert_eq!(win, site);
    assert!(answer(&site, &holdings(&win).unwrap().vector).unwrap().is_empty());
}

#[test]
fn every_side_ends_with_the_same_log_whatever_order_the_rows_came_in() {
    let rows = vec![
        newer(),
        row("m2", 2, "node:a", "node.noted"),
        row("m3", 3, "node:b", "node.noted"),
    ];
    let whole = take(Vec::new(), rows.clone(), holder(Core::Server));
    let orders = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
    for order in orders {
        // One row a batch, in this order, the first again at the end.
        let mut log = Vec::new();
        for at in order.into_iter().chain([order[0]]) {
            log = take(log, vec![rows[at].clone()], holder(Core::Server));
        }
        assert_eq!(log, whole, "{order:?}");
        assert_eq!(holdings(&log).unwrap().vector, Vector::from([("dev_mac".into(), 3)]));
    }
}

#[test]
fn a_side_that_takes_the_row_keeps_the_row_whichever_came_first() {
    // A side whose core reads the row: as another kind it knows.
    let mut readable = newer();
    readable.version = LOG_VERSION;
    let place = readable.place_of_refused().unwrap();

    // The row first, then the place another side kept: a duplicate.
    let first = merged(vec![readable.clone()], vec![place.clone()]);
    assert_eq!(first.log, vec![readable.clone()]);
    assert_eq!(first.duplicates, 1);
    assert!(first.conflicts.is_empty() && first.added.is_empty());

    // The place first, then the row: the row takes it up.
    let then = merged(vec![place.clone()], vec![readable.clone()]);
    assert_eq!(then.log, vec![readable.clone()]);
    assert_eq!(then.filled, vec!["m1".to_string()]);
    assert!(then.conflicts.is_empty() && then.added.is_empty());

    // The place and the row's stub: the row's stub.
    let both = merged(vec![place.clone()], vec![readable.stub()]);
    assert_eq!(both.log, vec![readable.stub()]);
    assert!(both.conflicts.is_empty());
}

#[test]
fn a_forgotten_place_beats_the_row_both_ways_as_a_stub_does() {
    let mut readable = newer();
    readable.version = LOG_VERSION;
    let forgotten = readable.place_of_refused().unwrap().stub();
    assert!(forgotten.is_place_of(&readable) && forgotten.forgotten);

    // The row held whole, the forgotten place comes: the row's stub, its
    // payload gone.
    let first = merged(vec![readable.clone()], vec![forgotten.clone()]);
    assert_eq!(first.log, vec![readable.stub()]);
    assert_eq!(first.stubbed, vec!["m1".to_string()]);
    assert!(first.filled.is_empty() && first.conflicts.is_empty());

    // The forgotten place held, the row comes whole: the row's stub, no
    // payload stored (its envelope only, `relabelled`).
    let then = merged(vec![forgotten.clone()], vec![readable.clone()]);
    assert_eq!(then.log, vec![readable.stub()]);
    assert!(then.filled.is_empty(), "{:?}", then.filled);
    assert_eq!(then.relabelled, vec!["m1".to_string()]);
    assert!(then.conflicts.is_empty() && then.added.is_empty());

    // Either way, and with the row's own stub: the same log.
    let stubs = merged(vec![forgotten], vec![readable.stub()]);
    assert_eq!(stubs.log, vec![readable.stub()]);
}

#[test]
fn a_place_folds_to_nothing() {
    let log = take(
        Vec::new(),
        vec![newer(), row("m2", 2, "node:a", "node.noted")],
        holder(Core::Server),
    );
    assert_eq!(log.len(), 2);
    let objects = folded(log).objects;
    assert_eq!(objects.len(), 1, "{objects:?}");
    assert_eq!(objects[0].object, "node:a");
    assert_eq!(objects[0].rows, vec!["m2".to_string()]);
}

#[test]
fn only_a_place_is_about_a_refused_row_and_it_says_nothing() {
    let place = newer().place_of_refused().unwrap();
    let mut other = place.clone();
    other.object = "refused:m2".into();
    let mut said = place.clone();
    said.payload = Some(Payload {
        reference: "blob:m1".into(),
        key: None,
    });
    let mut hers = place.clone();
    hers.author = Author::Her;
    hers.epoch = Some(1);
    let mut local = place.clone();
    local.replicate = Replicate::Local;
    local.dseq = None;
    let mut about = place.clone();
    about.subject = Some(PARTNER.into());
    let noted = row("m9", 9, "refused:m1", "node.noted");
    let mut noting = noted.clone();
    noting.kind = "link.attach".into();
    for (name, one) in [
        ("another row's", other),
        ("with a payload", said),
        ("hers", hers),
        ("local", local),
        ("with a subject", about),
        ("a node kind", noted),
        ("a kind about anything", noting),
    ] {
        assert!(one.check().is_err(), "{name}");
    }
    place.check().unwrap();
    place.stub().check().unwrap();
}
