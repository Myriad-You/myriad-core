//! A payload with a field this core does not name, as a later core's
//! optional field reaches an older one (`memory.write`; every shaped kind
//! goes the same way through [`crate::wire`]'s `PAYLOAD_FIELDS`).
//!
//! What holds, and what a host adding a field has to plan for:
//!
//! - **Reading the shape** (`myriad_persona_log::payloads::check`) takes
//!   it: the shape is read without the field, which is dropped.
//! - **Sending** ([`crate::wire::send`]) keeps the body back as a bad body:
//!   the row goes alone. A side that holds such a body cannot pass it on.
//! - **Taking** ([`crate::wire::take`]) admits the row and drops the body
//!   (`bad_body`), and asks for it again, once per link session, though it
//!   comes the same every time.
//! - **Folding** her log (`myriad_persona_log::fold`) reads no payload: the
//!   memory stands as written, on a side that holds no word of it.
//!
//! So a field added to a shaped payload reaches no core that does not name
//! it, and the memory it is on reaches it empty: such a row needs the ABI
//! that names the field (`needs_abi`), as a line's `passed` does. A
//! memory's `evidence`, `refs`, `happened` and `wordsAt` are such fields
//! (ABI 8): the tests at the end hold them to it.

use myriad_persona_log::{
    FoldInput,
    payloads::{self, MemoryWrite},
};

use super::*;

/// A memory the server wrote of the partner.
fn memory(id: &str, dseq: u64) -> Row {
    let mut row = row(id, "site", dseq, T + dseq, MINE, KEY, "memory.write");
    row.object = format!("memory:{id}");
    row.subject = Some(ME.into());
    row
}

/// Its payload as this core names it.
fn named_here(dseq: u64) -> Value {
    json!({
        "at": T + dseq, "text": "周末常去河边骑车", "kind": "fact",
        "speaker": "partner", "source": "chat", "when": ["有人问周末去哪玩时"],
    })
}

/// The same with a field a later core added.
fn with_a_later_field(dseq: u64) -> Value {
    let mut body = named_here(dseq);
    body["confirmedAt"] = json!(T + dseq + 1);
    body
}

#[test]
fn reading_the_shape_takes_a_later_field_and_drops_it() {
    let later = with_a_later_field(1);
    assert!(matches!(payloads::check("memory.write", &later), Ok(true)));
    let read: MemoryWrite = serde_json::from_value(later).unwrap();
    assert_eq!(serde_json::to_value(read).unwrap(), named_here(1));
}

#[test]
fn a_body_with_a_later_field_is_kept_back_when_sending() {
    let mut site = Side::new(Core::Server);
    site.write(memory("w1", 1), Some(named_here(1)));
    site.write(memory("w2", 2), Some(with_a_later_field(2)));
    assert_eq!(
        crate::wire::carry(&memory("w2", 2), &with_a_later_field(2)),
        Err(Why::BadBody)
    );
    let sent = site.send_to(&Side::new(Core::Pc), MINE);
    assert!(!sent.too_old && !sent.not_held);
    let rows: Vec<&str> = sent
        .batches
        .iter()
        .flat_map(|batch| &batch.rows)
        .map(|row| row.id.as_str())
        .collect();
    assert_eq!(rows, ["w1", "w2"], "both rows go");
    let payloads: Vec<&str> = sent
        .batches
        .iter()
        .flat_map(|batch| &batch.payloads)
        .map(|one| one.reference.as_str())
        .collect();
    assert_eq!(payloads, ["doc:w1"], "only the body this core names goes");
    let withheld: Vec<&Withheld> = sent
        .batches
        .iter()
        .flat_map(|batch| &batch.withheld)
        .collect();
    assert_eq!(
        withheld,
        [&Withheld {
            id: "w2".into(),
            why: Why::BadBody
        }]
    );
    // Not for good: the other side may ask again.
    assert!(!Why::BadBody.lasting());
}

#[test]
fn a_body_with_a_later_field_is_dropped_when_taken_and_its_row_stays() {
    use base64::Engine as _;
    // The server here stands for a later core: what it sends is made as
    // this core sends it, then the body is the later one's own canonical
    // bytes.
    let mut site = Side::new(Core::Server);
    site.write(memory("w1", 1), Some(named_here(1)));
    let mut mac = Side::new(Core::Pc);
    let mut batch = site.send_to(&mac, MINE).batches.remove(0);
    assert_eq!(batch.payloads.len(), 1);
    let engine = base64::engine::general_purpose::STANDARD;
    batch.payloads[0].data = engine.encode(canonical_bytes(&with_a_later_field(1)));
    let taken = mac.take(batch);
    assert!(taken.admitted.accepted.iter().any(|row| row.id == "w1"));
    assert_eq!(
        taken.withheld,
        [Withheld {
            id: "w1".into(),
            why: Why::BadBody
        }]
    );
    assert!(taken.bodies.is_empty());
    assert_eq!(taken.ask, ["w1"], "asked for again, as a body spoilt");
    // The row counts: nothing of the server's is missing by the vector...
    assert_eq!(holdings(&mac.of(MINE)).unwrap().vector["site"], 1);
    // ...and her log folds the memory as written, with no word of it here.
    let folded = myriad_persona_log::fold(
        serde_json::from_value::<FoldInput>(json!({ "rows": mac.of(MINE) })).unwrap(),
    )
    .unwrap();
    assert!(
        folded
            .objects
            .iter()
            .any(|object| object.object == "memory:w1")
    );
    assert!(!mac.bodies.contains_key("w1"));
    // What it holds without its body it cannot pass on either.
    let onward = mac.send_to(&Side::named(Core::Pc, "dev_air"), MINE);
    assert!(onward.batches.iter().all(|batch| batch.payloads.is_empty()));
}

/// A memory that says why it is kept, what it rests on and when it
/// happened needs ABI 8: a side of 7 gets nothing of the batch while it
/// would go (its core would keep the body back, as above), a side of 8 gets
/// it whole and takes its body as written. A memory without them goes to
/// either, byte for byte as before.
#[test]
fn a_memory_with_what_abi_8_added_goes_whole_to_8_and_waits_for_7() {
    let mut site = Side::new(Core::Server);
    site.write(memory("w1", 1), Some(named_here(1)));
    let mut seven = Side::new(Core::Pc);
    seven.abi = 7;
    let mut eight = Side::new(Core::Pc);
    eight.abi = 8;
    // Without them: to 7 as to 8.
    let plain = site.send_to(&seven, MINE);
    assert!(!plain.too_old);
    assert_eq!(plain.batches, site.send_to(&eight, MINE).batches);
    assert_eq!(
        seven.take(plain.batches[0].clone()).bodies["w1"],
        named_here(1)
    );

    let mut more = named_here(2);
    more["evidence"] = json!(
        "{\"about\":\"骑车\",\"grewFrom\":[{\"id\":\"own_0c2573a2514b3b8ec39ddb60f133e266\",\"what\":\"河边\"}]}"
    );
    more["refs"] = json!(["message:m-7", "message:m-9"]);
    more["happened"] = json!({"from": "2026-10", "about": true});
    assert!(matches!(payloads::check("memory.write", &more), Ok(true)));
    site.write(memory("w2", 2), Some(more.clone()));

    let waits = site.send_to(&seven, MINE);
    assert!(waits.too_old, "the whole batch waits for 7");
    assert!(waits.batches.is_empty());

    let sent = site.send_to(&eight, MINE);
    assert!(!sent.too_old);
    let payloads: Vec<&str> = sent
        .batches
        .iter()
        .flat_map(|batch| &batch.payloads)
        .map(|one| one.reference.as_str())
        .collect();
    assert_eq!(payloads, ["doc:w1", "doc:w2"]);
    assert!(sent.batches.iter().all(|batch| batch.withheld.is_empty()));
    let taken = eight.take(sent.batches[0].clone());
    assert_eq!(taken.bodies["w2"], more);
    assert!(taken.withheld.is_empty());
}

/// Evidence with a local path in its middle (a tool's output put in) or a
/// random-looking key keeps its row's body home, as a text's would; the
/// host checks it first (`evidence::may_leave`) and writes the memory
/// without it.
#[test]
fn evidence_with_a_path_or_a_key_in_it_keeps_the_body_home() {
    let mut eight = Side::new(Core::Pc);
    eight.abi = 8;
    for (n, evidence) in [
        r#"{"tool":"read","output":"读了 /Users/me/notes/plan.md"}"#,
        r#"{"done":["拿到了 3f9a2b7c4d1e8f6a0b5c9d2e7f4a1b8c3d6e9f0a11223344"]}"#,
    ]
    .into_iter()
    .enumerate()
    {
        let mut site = Side::new(Core::Server);
        let mut body = named_here(3);
        body["evidence"] = json!(evidence);
        assert!(!crate::evidence::may_leave(evidence));
        site.write(memory("w3", 3), Some(body));
        let sent = site.send_to(&eight, MINE);
        let withheld: Vec<&str> = sent
            .batches
            .iter()
            .flat_map(|batch| &batch.withheld)
            .map(|one| one.id.as_str())
            .collect();
        assert_eq!(withheld, ["w3"], "{n}");
        // Without it, the memory goes.
        let mut site = Side::new(Core::Server);
        site.write(memory("w3", 3), Some(named_here(3)));
        assert!(
            site.send_to(&eight, MINE)
                .batches
                .iter()
                .all(|batch| batch.withheld.is_empty())
        );
    }
}

/// The host's check before it writes is the wire's: evidence that does not
/// pass it, left out, lets the memory go; evidence that passes is never
/// what keeps it back.
#[test]
fn what_the_host_checks_first_is_what_the_wire_checks() {
    for evidence in [
        r#"{"password":"hunter22"}"#,
        r#"{"session_token":"abcdef123"}"#,
        r#"{"output":"已保存到/Users/hitomi/a.md"}"#,
        "读了/Users/me/plan.md",
        r#"{"q":"放在 /Users/me/x","q":"好"}"#,
        r#"{"output":{"grewFrom":[{"id":"0123456789abcdef0123456789abcdef"}]}}"#,
        "他说周末想去海边。",
        "~好的",
        r#"{"about":"海边","grewFrom":[{"id":"own_0c2573a2514b3b8ec39ddb60f133e266","what":"去海边"}]}"#,
        "看 https://example.com/a/b 那篇，和/或 12/15",
    ] {
        let mut eight = Side::new(Core::Pc);
        eight.abi = 8;
        let mut body = named_here(4);
        let leaves = crate::evidence::may_leave(evidence);
        if leaves {
            body["evidence"] = json!(evidence);
        }
        let mut site = Side::new(Core::Server);
        site.write(memory("w4", 4), Some(body.clone()));
        let sent = site.send_to(&eight, MINE);
        assert!(
            sent.batches.iter().all(|batch| batch.withheld.is_empty()),
            "{evidence}: {leaves}"
        );
        assert_eq!(
            eight.take(sent.batches[0].clone()).bodies["w4"],
            body,
            "{evidence}"
        );
        // And what does not pass, sent anyway, is kept back.
        if !leaves {
            let mut with = named_here(4);
            with["evidence"] = json!(evidence);
            let mut site = Side::new(Core::Server);
            site.write(memory("w4", 4), Some(with));
            let sent = site.send_to(&eight, MINE);
            assert!(
                sent.batches.iter().any(|batch| !batch.withheld.is_empty()),
                "{evidence}"
            );
        }
    }
}

/// A memory that says when its words changed is a body this core names: it
/// goes and is taken whole.
#[test]
fn a_core_takes_its_own_words_at() {
    let mut body = named_here(1);
    body["wordsAt"] = json!(T);
    assert!(crate::wire::carry(&memory("w1", 1), &body).is_ok());
    let mut site = Side::new(Core::Server);
    site.write(memory("w1", 1), Some(body.clone()));
    let mut mac = Side::new(Core::Pc);
    mac.abi = 8;
    let sent = site.send_to(&mac, MINE);
    assert!(!sent.too_old);
    assert!(sent.batches.iter().all(|batch| batch.withheld.is_empty()));
    let taken = mac.take(sent.batches[0].clone());
    assert!(taken.withheld.is_empty());
    assert_eq!(taken.bodies["w1"], body);
}

/// `wordsAt` alone asks for ABI 8: a side of 7 would keep the body back, so
/// the batch waits for it.
#[test]
fn words_at_asks_for_abi_8() {
    let mut body = named_here(1);
    body["wordsAt"] = json!(T);
    let mut site = Side::new(Core::Server);
    site.write(memory("w1", 1), Some(body));
    let mut seven = Side::new(Core::Pc);
    seven.abi = 7;
    let waits = site.send_to(&seven, MINE);
    assert!(waits.too_old);
    assert!(waits.batches.is_empty());
    let mut eight = Side::new(Core::Pc);
    eight.abi = 8;
    assert!(!site.send_to(&eight, MINE).too_old);
}
