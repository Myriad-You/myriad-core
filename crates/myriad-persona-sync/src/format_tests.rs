//! Format version 4: what it added, what 2 and 3 still read as, and the
//! round trip of what this side writes.
//!
//! `fixtures/v3/` holds the envelope and the export file exactly as this
//! side wrote them in version 3 (commit 6bb7a48dc), never blessed.

use serde_json::{Value, json};

use crate::{
    Envelope, FORMAT_VERSION, Kind, SyncError,
    archive::{self, ArchiveHeader, HeaderFields, Manifest, Part},
    canonical::canonical_bytes,
    entity,
    tests::{SAMPLE_PASSPHRASE, entity_fixture, fixtures, golden},
};

fn v3_raw() -> Vec<u8> {
    let raw = std::fs::read(fixtures().join("v3/envelope.json")).unwrap();
    raw.strip_suffix(b"\n").unwrap_or(&raw).to_vec()
}

fn v3() -> Envelope {
    serde_json::from_slice(&v3_raw()).unwrap()
}

fn golden_envelope() -> Envelope {
    serde_json::from_slice(&std::fs::read(fixtures().join("envelope.json")).unwrap()).unwrap()
}

fn bytes(envelope: &Envelope) -> Vec<u8> {
    canonical_bytes(&serde_json::to_value(envelope).unwrap())
}

/// Written, read back, written again: the same bytes.
fn round_trip(envelope: &Envelope) {
    let written = bytes(envelope);
    let read: Envelope = serde_json::from_slice(&written).unwrap();
    let again = entity::canonicalize_envelope(read).unwrap();
    assert_eq!(bytes(&again), written);
}

/// The memory of an envelope (`mem_3b1f9a2c`, the one with a vector),
/// edited.
fn edit_memory(envelope: &mut Envelope, edit: impl Fn(&mut Value)) {
    let memory = envelope
        .entities
        .iter_mut()
        .find(|entity| entity.kind == Kind::Memory)
        .unwrap();
    edit(&mut memory.body);
    memory.digest.clear();
}

/// What a version 3 side wrote still reads, as it was, and written again by
/// this side it is a version 4 envelope like any other: the same entities,
/// the same bytes of each, only the version said.
#[test]
fn a_version_3_envelope_and_export_file_still_read_and_write_again_as_4() {
    let envelope = v3();
    assert_eq!(envelope.format_version, 3);
    let read = entity::canonicalize_envelope(envelope).unwrap();
    assert_eq!(bytes(&read), v3_raw());
    let mut again = read.clone();
    again.format_version = FORMAT_VERSION;
    let again = entity::canonicalize_envelope(again).unwrap();
    assert_eq!(again.format_version, 4);
    assert_eq!(again.entities, read.entities);
    assert_eq!(again.embeddings, read.embeddings);
    round_trip(&again);

    let file = std::fs::read(fixtures().join("v3/her.her-archive")).unwrap();
    let opened = archive::open(SAMPLE_PASSPHRASE, &file, false).unwrap();
    assert_eq!(opened.header.format_version, 3);
    assert_eq!(opened.envelopes[0].format_version, 3);
}

/// The golden envelope holds every kind (what is on her mind too) in
/// version 4, and comes back to its own bytes; so does a memory with all
/// three of 4's fields.
#[test]
fn what_this_side_writes_reads_back_to_the_same_bytes() {
    let golden_one = golden_envelope();
    assert_eq!(golden_one.format_version, FORMAT_VERSION);
    assert!(
        golden_one
            .entities
            .iter()
            .any(|entity| entity.kind == Kind::OnMind)
    );
    round_trip(&golden_one);

    let mut envelope = golden_one;
    edit_memory(&mut envelope, |body| {
        body["when"] = json!(["有人说起下雨天时"]);
        body["happened"] = json!({"from": "2026-10", "about": true});
        body["refs"] = json!(["message:m-2", "message:m-1", "message:m-2"]);
    });
    let envelope = entity::canonicalize_envelope(envelope).unwrap();
    let memory = envelope
        .entities
        .iter()
        .find(|entity| entity.kind == Kind::Memory)
        .unwrap();
    // Refs in their one form: sorted, each once.
    assert_eq!(memory.body["refs"], json!(["message:m-1", "message:m-2"]));
    golden("v4/memory.json", &memory.canonical_bytes());
    round_trip(&envelope);
}

/// What 4 added is refused in an envelope that says 3 or 2.
#[test]
fn what_4_added_is_refused_in_an_earlier_version() {
    let mut cues = v3();
    edit_memory(&mut cues, |body| body["when"] = json!(["下雨时"]));
    let error = entity::canonicalize_envelope(cues).unwrap_err().to_string();
    assert!(error.contains("format version 3 has no when"), "{error}");
    for field in ["happened", "refs", "wordsAt"] {
        let mut more = v3();
        edit_memory(&mut more, |body| {
            body[field] = match field {
                "happened" => json!({"from": "2026"}),
                "wordsAt" => json!(1_760_000_000_000_000_i64),
                _ => json!(["message:m-1"]),
            }
        });
        assert!(entity::canonicalize_envelope(more).is_err(), "{field}");
    }
    let mut mind = v3();
    mind.entities
        .push(crate::canonicalize(entity_fixture(Kind::OnMind)).unwrap());
    let error = entity::canonicalize_envelope(mind.clone())
        .unwrap_err()
        .to_string();
    assert!(error.contains("format version 3 has no on_mind"), "{error}");
    mind.format_version = 2;
    assert!(entity::canonicalize_envelope(mind.clone()).is_err());
    mind.format_version = 4;
    assert!(entity::canonicalize_envelope(mind).is_ok());
}

/// Version 5 is refused by its number in an envelope and in a file's
/// header; a file says the version of its pages, and a page later than its
/// header is refused when sealing and when opening.
#[test]
fn a_file_says_the_version_of_its_pages() {
    let mut envelope = v3();
    envelope.format_version = 5;
    let error = entity::canonicalize_envelope(envelope)
        .unwrap_err()
        .to_string();
    assert!(error.contains("format version 5"), "{error}");

    let golden_one = golden_envelope();
    let page = canonical_bytes(&serde_json::to_value(&golden_one).unwrap());
    let manifest = Manifest::of_envelopes(std::slice::from_ref(&golden_one)).unwrap();
    let header = ArchiveHeader::new(
        &[0x11; archive::SALT_BYTES],
        &[0x22; archive::NONCE_PREFIX_BYTES],
        HeaderFields {
            lineage: golden_one.lineage.clone(),
            epoch: Some(3),
            origin: "site".into(),
            created_at: 1_760_000_000_123_456,
            digest: manifest.digest.clone(),
            logs: false,
            partner: None,
            home: false,
        },
    )
    .unwrap();
    assert_eq!(header.format_version, FORMAT_VERSION);
    let mut five = header.clone();
    five.format_version = 5;
    let error = five.check().unwrap_err().to_string();
    assert!(error.contains("format version 5"), "{error}");
    let parts = || -> Vec<(Part, Vec<u8>)> {
        vec![
            (
                Part::Envelope {
                    bytes: page.len() as u64,
                },
                page.clone(),
            ),
            (
                Part::End {
                    manifest: manifest.clone(),
                },
                Vec::new(),
            ),
        ]
    };
    let seal = |header: ArchiveHeader| -> Result<Vec<u8>, SyncError> {
        let key = archive::derive_key(SAMPLE_PASSPHRASE, &header.kdf).unwrap();
        let parts = parts();
        let parts: Vec<(Part, &[u8])> = parts
            .iter()
            .map(|(part, payload)| (part.clone(), payload.as_slice()))
            .collect();
        archive::seal(key, header, &parts)
    };
    // A version 4 page under a header that says 3: refused when sealing...
    let mut three = header.clone();
    three.format_version = 3;
    let error = seal(three.clone()).unwrap_err().to_string();
    assert!(error.contains("later than the file's 3"), "{error}");
    // ...and when opening.
    assert!(archive::check_parts(three, parts(), false).is_err());
    // Under the header this side writes it seals; a side that reads only
    // up to 3 refuses the file at its header, before any page.
    let file = seal(header).unwrap();
    let (read, _) = archive::read_header(&file).unwrap();
    assert_eq!(read.format_version, 4);
    // The golden file, written by this side, opens to version 4 pages.
    let file = std::fs::read(fixtures().join("archive/her.her-archive")).unwrap();
    let opened = archive::open(SAMPLE_PASSPHRASE, &file, false).unwrap();
    assert_eq!(opened.header.format_version, FORMAT_VERSION);
    assert!(
        opened
            .envelopes
            .iter()
            .all(|envelope| envelope.format_version == FORMAT_VERSION)
    );
}

/// What is on her mind crosses about nobody or the owner, and nothing on
/// her mind crosses as the entity gone; one about anyone else does not
/// cross.
#[test]
fn what_is_on_her_mind_crosses_about_nobody_or_the_owner() {
    use chrono::{TimeZone, Utc};
    use myriad_merope::on_mind::OnMind;
    let fixture = entity_fixture(Kind::OnMind);
    let under = |id: &str, edit: &dyn Fn(&mut Value)| {
        let mut entity = fixture.clone();
        entity.id = id.into();
        entity.digest.clear();
        edit(&mut entity.body);
        crate::canonicalize(entity)
    };
    let fresh = |edit: &dyn Fn(&mut Value)| under("own", edit);
    assert!(fresh(&|_| {}).is_ok());
    // Its id is its audience's: her own under `own`, the owner's under
    // `owner`, and neither under the other's.
    let about_owner = |body: &mut Value| body["about"] = json!("owner");
    assert!(under("owner", &about_owner).is_ok());
    assert!(fresh(&about_owner).is_err());
    assert!(under("owner", &|_| {}).is_err());
    assert!(under("owner", &|body| body["about"] = json!("7")).is_err());
    assert!(fresh(&|body| body["what"] = json!(" ")).is_err());
    assert!(fresh(&|body| body["thoughtAt"] = json!(1)).is_err());
    assert!(fresh(&|body| body["mood"] = json!(1)).is_err());
    for id in ["own", "owner"] {
        let mut gone = fixture.clone();
        gone.id = id.into();
        gone.state = crate::State::Deleted;
        gone.body = Value::Null;
        gone.digest.clear();
        assert!(crate::canonicalize(gone).is_ok());
    }
    assert!(under("mind", &|_| {}).is_err());

    let at = Utc.timestamp_micros(1_760_000_000_000_000).unwrap();
    let theirs = OnMind::new("他说的那家店", Some(7), "talk", at).unwrap();
    assert_eq!(entity::OnMindBody::of(&theirs, Some(9)), None);
    let crossed = entity::OnMindBody::of(&theirs, Some(7)).unwrap();
    assert_eq!(crossed.about.as_deref(), Some("owner"));
    assert_eq!(crossed.id(), "owner");
    assert_eq!(crossed.to_on_mind(Some(42)).unwrap().about, Some(42));
    let own = OnMind::new("书里那一章", None, "serial:x", at).unwrap();
    let crossed = entity::OnMindBody::of(&own, None).unwrap();
    assert_eq!(crossed.id(), "own");
    assert_eq!(crossed.to_on_mind(None).unwrap(), own);
    assert_eq!(
        serde_json::to_value(&crossed).unwrap(),
        json!({"what": "书里那一章", "from": "serial:x", "since": 1_760_000_000_000_000_i64,
            "thoughtAt": 1_760_000_000_000_000_i64, "steps": 0})
    );
}

/// A memory's later fields are checked in a snapshot as in her log, and
/// empty is the same as absent.
#[test]
fn a_memorys_later_fields_keep_their_bounds() {
    let memory = entity_fixture(Kind::Memory);
    let fresh = |edit: &dyn Fn(&mut Value)| {
        let mut entity = memory.clone();
        entity.digest.clear();
        edit(&mut entity.body);
        crate::canonicalize(entity)
    };
    assert!(fresh(&|body| body["when"] = json!(["a", "b", "c", "d"])).is_err());
    assert!(fresh(&|body| body["when"] = json!([" "])).is_err());
    assert!(fresh(&|body| body["refs"] = json!(["memory:m-1"])).is_err());
    assert!(fresh(&|body| body["refs"] = json!(["m-1"])).is_err());
    assert!(fresh(&|body| body["happened"] = json!({"from": "去年"})).is_err());
    assert!(fresh(&|body| body["happened"] = json!({"from": "2026-10", "to": "2026-09"})).is_err());
    let spelled = fresh(&|body| {
        body["when"] = json!([]);
        body["refs"] = json!([]);
        body["happened"] = Value::Null;
    })
    .unwrap();
    assert_eq!(
        spelled.canonical_bytes(),
        crate::canonicalize(memory.clone())
            .unwrap()
            .canonical_bytes()
    );
}

/// Both live (a side wrote a new one and the other's deletion has not come
/// yet): the one that came to her later, then the one thought further
/// later, then the owner's.
#[test]
fn of_two_on_her_mind_the_later_one_is_it() {
    let body = |since: i64, thought_at: i64, about: bool| entity::OnMindBody {
        what: "那件事".into(),
        so_far: String::new(),
        about: about.then(|| "owner".to_string()),
        from: "talk".into(),
        since,
        thought_at,
        steps: 0,
    };
    let now = |own: &entity::OnMindBody, owner: &entity::OnMindBody| {
        let minds = [("own", own), ("owner", owner)];
        entity::on_mind_now(minds).map(|(id, _)| id.to_string())
    };
    assert_eq!(
        now(&body(2, 2, false), &body(1, 9, true)).as_deref(),
        Some("own")
    );
    assert_eq!(
        now(&body(1, 3, false), &body(1, 2, true)).as_deref(),
        Some("own")
    );
    assert_eq!(
        now(&body(1, 2, false), &body(1, 2, true)).as_deref(),
        Some("owner")
    );
    // The order they are given in does not matter.
    let (own, owner) = (body(1, 2, false), body(1, 2, true));
    assert_eq!(
        entity::on_mind_now([("owner", &owner), ("own", &own)]).map(|(id, _)| id),
        Some("owner")
    );
    assert_eq!(entity::on_mind_now([]), None);
}
