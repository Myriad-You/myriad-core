use serde_json::{Value, json};

use super::*;

fn fixture(name: &str) -> Vec<EntityVersion> {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("fixtures/merge/{name}.json"));
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

/// The plan as JSON, checked against its golden file (written anew with
/// `MYRIAD_BLESS=1`).
fn golden(name: &str, plan: &MergePlan) -> Value {
    let value = serde_json::to_value(plan).unwrap();
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("fixtures/merge/{name}.json"));
    if std::env::var_os("MYRIAD_BLESS").is_some() {
        let mut text = serde_json::to_string_pretty(&value).unwrap();
        text.push('\n');
        std::fs::write(&path, text).unwrap();
    }
    let want: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(value, want, "{name} differs from its golden file");
    value
}

fn input(other: Vec<EntityVersion>, subject: Option<Side>) -> MergeInput {
    MergeInput {
        host: fixture("host"),
        other,
        subject,
        same_lineage: false,
        rev: "001760001000000-000000-site".parse().unwrap(),
        other_end: "local".into(),
        other_end_on_host: Some("app:dev_mac1".into()),
        host_end: "site".into(),
        other_device: Some(Device {
            id: "dev_mac1".into(),
            name: Some("书房的 Mac".into()),
        }),
    }
}

fn named(mut other: Vec<EntityVersion>, name: &str) -> Vec<EntityVersion> {
    for entity in &mut other {
        if entity.kind == Kind::Persona {
            entity.body["fields"]["name"]["value"] = json!(name);
            entity.digest.clear();
        }
    }
    other
}

fn entity<'a>(plan: &'a MergePlan, kind: Kind, id: &str) -> &'a EntityVersion {
    plan.entities
        .iter()
        .find(|entity| entity.kind == kind && entity.id == id)
        .unwrap_or_else(|| panic!("{kind} {id} is not in the plan"))
}

fn has(plan: &MergePlan, kind: Kind, id: &str) -> bool {
    plan.entities
        .iter()
        .any(|entity| entity.kind == kind && entity.id == id)
}

fn field<'a>(plan: &'a MergePlan, name: &str) -> &'a Value {
    &entity(plan, Kind::Persona, "her").body["fields"][name]["value"]
}

fn histories(plan: &MergePlan) -> Vec<(String, Value, String)> {
    plan.entities
        .iter()
        .filter(|entity| entity.kind == Kind::FieldHistory)
        .filter_map(|entity| entity.body_as::<FieldHistoryBody>().ok())
        .map(|past| (past.field, past.value, past.reason))
        .collect()
}

/// Names differ and the owner chose the Mac's her: her persona is the
/// Mac's exactly, the site's values are history (`subject`), the site's
/// default set is kept as an ordinary one, both ends wear what the Mac
/// wore, her affect starts from the Mac's anchor and everything both lived
/// is there.
#[test]
fn names_differ_the_subject_is_her() {
    let plan = plan(input(fixture("other"), Some(Side::Other))).unwrap();
    golden("names_differ", &plan);
    assert!(!plan.same_name);
    assert_eq!(field(&plan, "name"), "Luna");
    assert_eq!(field(&plan, "personality"), "活泼，爱笑。");
    // What the subject left unset stays unset (H3d-4).
    assert_eq!(field(&plan, "zone"), &Value::Null);
    assert_eq!(field(&plan, "displayName"), &Value::Null);
    let past = histories(&plan);
    for (name, value) in [
        ("name", json!("Merope")),
        ("personality", json!("安静，好奇。")),
        ("zone", json!("Asia/Tokyo")),
        ("displayName", json!("Merope")),
    ] {
        assert!(
            past.contains(&(name.into(), value.clone(), "subject".into())),
            "{name} {value} is not in her history: {past:?}"
        );
    }
    // The subject's default is the default; the site's is kept under a new id.
    let default: OutfitBody = entity(&plan, Kind::Outfit, "default").body_as().unwrap();
    assert_eq!(default.clothing_style, "lounge");
    let moved = &plan.renamed[0];
    assert_eq!((moved.side, moved.from.as_str()), (Side::Host, "default"));
    let kept: OutfitBody = entity(&plan, Kind::Outfit, &moved.to).body_as().unwrap();
    assert_eq!(kept.name.as_deref(), Some("Merope的默认服装"));
    assert!(
        plan.removes.is_empty(),
        "the default is the Mac's now, not gone"
    );
    // Which set each end wears (H3d-6).
    let wearing: WearingBody = entity(&plan, Kind::Wearing, "her").body_as().unwrap();
    assert_eq!(wearing.ends["site"].outfit.as_deref(), Some("default"));
    assert_eq!(
        wearing.ends["app:dev_mac1"].outfit.as_deref(),
        Some("default")
    );
    // Her affect from the subject's anchor; the site's change after it is replayed.
    let anchor: AffectAnchorBody = entity(&plan, Kind::AffectAnchor, "owner")
        .body_as()
        .unwrap();
    assert_eq!(anchor.affect.mood, 60.0);
    assert!(plan.late.is_empty());
    assert!(
        plan.dropped
            .iter()
            .any(|gone| gone.kind == Kind::AffectAnchor && gone.side == Side::Host)
    );
    assert!(has(&plan, Kind::AffectEvent, "e_s1") && has(&plan, Kind::AffectEvent, "e_m2"));
    // Both lived: memories, conversations, lines, her proposal for that Mac.
    for (kind, id) in [
        (Kind::Memory, "m_site"),
        (Kind::Memory, "m_mac"),
        (Kind::Conversation, "ses_a"),
        (Kind::Conversation, "ses_m"),
        (Kind::ProactiveLine, "nat_1"),
        (Kind::SpeechSaid, "said_s1"),
        (Kind::SpeechSaid, "said_m1"),
        (Kind::VitalsDay, "2026-10-08@site"),
        (Kind::VitalsDay, "2026-10-07@local"),
    ] {
        assert!(has(&plan, kind, id), "{kind} {id}");
    }
    // The same line in both ledgers is kept once.
    assert!(!has(&plan, Kind::SpeechSaid, "said_m2"));
    assert!(
        plan.dropped.iter().any(|gone| gone.kind == Kind::SpeechSaid
            && gone.id == "said_m2"
            && gone.why == "twin")
    );
    // The site's day stays; the Mac's same day does not come (H3d-9).
    assert!(!has(&plan, Kind::VitalsDay, "2026-10-08@local"));
    let proposal = &entity(&plan, Kind::Intention, "int_mac").body["proposal"];
    assert_eq!(proposal["place"], "mac");
    assert_eq!(proposal["device_id"], "dev_mac1");
    // Do not disturb as the site keeps it; the later times (H3d-8).
    let state: OwnerStateBody = entity(&plan, Kind::OwnerState, "owner").body_as().unwrap();
    assert!(state.do_not_disturb);
    assert_eq!(state.dnd_start_minute, Some(1380));
    assert_eq!(state.activity.as_deref(), Some("在看书"));
    assert_eq!(
        state.last_user_message_at,
        Some(1_760_000_000_000_000 + 2 * 3_600_000_000)
    );
    let pace: PaceBody = entity(&plan, Kind::Pace, "pace").body_as().unwrap();
    assert_eq!(pace.lazed["2026-10-08"], 10.0);
    assert_eq!(pace.lazed["2026-10-07"], 5.0);
    assert!(plan.standing.is_some());
}

/// The same name: one her. A single field takes the later edit and keeps
/// the other (`lww`), a list keeps both sides' items, a field one side
/// leaves unset takes the other's value, the site's default set stays the
/// default (H3d-5), the later anchor is where replay starts and the Mac's
/// change from before it is applied right after it, marked late.
#[test]
fn the_same_name_is_one_her() {
    let plan = plan(input(named(fixture("other"), "Merope"), None)).unwrap();
    golden("names_same", &plan);
    assert!(plan.same_name);
    assert_eq!(plan.subject, None);
    assert_eq!(field(&plan, "personality"), "活泼，爱笑。");
    assert_eq!(field(&plan, "likes"), &json!(["雨天", "旧书"]));
    assert_eq!(field(&plan, "zone"), "Asia/Tokyo");
    assert_eq!(field(&plan, "displayName"), "Merope");
    let past = histories(&plan);
    assert!(past.contains(&("personality".into(), json!("安静，好奇。"), "lww".into())));
    assert!(
        !past
            .iter()
            .any(|(name, _, _)| name == "likes" || name == "zone")
    );
    let default: OutfitBody = entity(&plan, Kind::Outfit, "default").body_as().unwrap();
    assert_eq!(default.clothing_style, "everyday");
    let moved = &plan.renamed[0];
    assert_eq!((moved.side, moved.from.as_str()), (Side::Other, "default"));
    let theirs: OutfitBody = entity(&plan, Kind::Outfit, &moved.to).body_as().unwrap();
    assert_eq!(theirs.name.as_deref(), Some("另一边的默认服装"));
    let wearing: WearingBody = entity(&plan, Kind::Wearing, "her").body_as().unwrap();
    assert_eq!(wearing.ends["site"].outfit.as_deref(), Some("coat"));
    assert_eq!(
        wearing.ends["app:dev_mac1"].outfit.as_deref(),
        Some(moved.to.as_str())
    );
    // The site's anchor is later; the Mac's older change comes right after it.
    let anchor: AffectAnchorBody = entity(&plan, Kind::AffectAnchor, "owner")
        .body_as()
        .unwrap();
    assert_eq!(anchor.at, 1_760_000_000_000_000);
    assert_eq!(plan.late, vec!["e_m1".to_string()]);
    let stamped: AffectEventBody = entity(&plan, Kind::AffectEvent, "e_m1").body_as().unwrap();
    assert!(stamped.late);
    assert_eq!(stamped.at, anchor.at + 1);
    assert!(
        plan.writes
            .iter()
            .any(|write| write.kind == Kind::AffectEvent && write.id == "e_m1")
    );
}

/// A `default` on both sides: whichever stays the default, the other is
/// kept, never lost, and a set drawn from it follows it to its new id.
#[test]
fn a_default_on_both_sides_is_kept_as_another_set() {
    let mut other = fixture("other");
    let mut full = other
        .iter()
        .find(|entity| entity.kind == Kind::Outfit && entity.id == "mac-hat")
        .unwrap()
        .clone();
    full.id = "mac-full".into();
    full.body["profile"] = json!("fullBody");
    full.body["referenceOutfitId"] = json!("default");
    full.digest.clear();
    other.push(full);
    for subject in [Some(Side::Host), Some(Side::Other)] {
        let plan = plan(input(other.clone(), subject)).unwrap();
        let outfits = plan
            .entities
            .iter()
            .filter(|entity| entity.kind == Kind::Outfit)
            .count();
        assert_eq!(
            outfits, 5,
            "{subject:?}: two defaults, coat, hat and the full set"
        );
        let reference = &entity(&plan, Kind::Outfit, "mac-full").body["referenceOutfitId"];
        let expected = if subject == Some(Side::Other) {
            json!("default")
        } else {
            json!(plan.renamed[0].to)
        };
        assert_eq!(reference, &expected, "{subject:?}");
    }
}

/// Changes older than the anchor are applied right after it in the order
/// they happened (not by id), marked late; replay counts them.
#[test]
fn late_changes_keep_their_order_after_the_anchor() {
    let mut other = named(fixture("other"), "Merope");
    let mut earlier = other
        .iter()
        .find(|entity| entity.id == "e_m1")
        .unwrap()
        .clone();
    earlier.id = "zzz".into();
    earlier.body["at"] = json!(1_760_000_000_000_000_i64 - 5 * 3_600_000_000);
    earlier.digest.clear();
    other.push(earlier);
    let plan = plan(input(other.clone(), None)).unwrap();
    let at = |id: &str| -> i64 {
        entity(&plan, Kind::AffectEvent, id)
            .body_as::<AffectEventBody>()
            .unwrap()
            .at
    };
    assert_eq!(plan.late, vec!["e_m1".to_string(), "zzz".to_string()]);
    assert!(
        at("zzz") < at("e_m1"),
        "the earlier change first, whatever its id"
    );
    assert_eq!(at("zzz"), 1_760_000_000_000_000 + 1);
    // Without the late ones she stands elsewhere: they were applied.
    let without: Vec<EntityVersion> = other
        .into_iter()
        .filter(|entity| entity.id != "e_m1" && entity.id != "zzz")
        .collect();
    let alone = super::plan(input(without, None)).unwrap();
    assert_ne!(alone.standing, plan.standing);
}

/// Two copies of one birth: an entity under one id is one thing, the later
/// edit wins, and a conversation's lines come together once.
#[test]
fn one_birth_apart_comes_together_by_id() {
    let host = fixture("host");
    let mut other = named(fixture("other"), "Merope");
    let mut coat = host
        .iter()
        .find(|entity| entity.kind == Kind::Outfit && entity.id == "coat")
        .unwrap()
        .clone();
    coat.body["name"] = json!("新大衣");
    coat.rev = "001760000600000-000000-dev_mac1".parse().unwrap();
    coat.digest.clear();
    other.push(coat);
    let mut chat = host
        .iter()
        .find(|entity| entity.kind == Kind::Conversation)
        .unwrap()
        .clone();
    // Numbered anew on the other side, and one more line.
    let mut lines = chat.body["lines"].as_array().unwrap().clone();
    for (index, line) in lines.iter_mut().enumerate() {
        line["id"] = json!(format!("n{index}"));
    }
    lines.push(
        json!({"id": "n9", "role": "user", "content": "回来了", "at": 1_760_000_900_000_000_i64}),
    );
    chat.body["lines"] = Value::Array(lines);
    chat.rev = "001760000900000-000000-dev_mac1".parse().unwrap();
    chat.digest.clear();
    other.push(chat);
    let mut merging = input(other, None);
    merging.same_lineage = true;
    let plan = plan(merging).unwrap();
    let coat: OutfitBody = entity(&plan, Kind::Outfit, "coat").body_as().unwrap();
    assert_eq!(coat.name.as_deref(), Some("新大衣"));
    assert!(!plan.renamed.iter().any(|moved| moved.from == "coat"));
    let chat: ConversationBody = entity(&plan, Kind::Conversation, "ses_a")
        .body_as()
        .unwrap();
    assert_eq!(chat.lines.len(), 3);
    assert_eq!(chat.lines[2].content, "回来了");
}

#[test]
fn names_that_differ_need_a_subject() {
    assert!(plan(input(fixture("other"), None)).is_err());
}

fn mind(id: &str, since: i64, rev: &str) -> EntityVersion {
    let mut body = json!({"what": format!("{id} 的那件事"), "from": "talk", "since": since,
        "thoughtAt": since, "steps": 0});
    if id == "owner" {
        body["about"] = json!("owner");
    }
    canonicalize(
        serde_json::from_value(
            json!({"kind": "on_mind", "id": id, "rev": rev, "origin": "site",
            "state": "live", "digest": "", "body": body}),
        )
        .unwrap(),
    )
    .unwrap()
}

fn live_minds(plan: &MergePlan) -> Vec<&str> {
    plan.entities
        .iter()
        .filter(|entity| entity.kind == Kind::OnMind && entity.state == State::Live)
        .map(|entity| entity.id.as_str())
        .collect()
}

/// What is on her mind comes out of a merge one at most: of the live ones
/// (the subject's, when she is the subject's her), the one that came to her
/// later; the host's other one is written deleted.
#[test]
fn what_is_on_her_mind_comes_out_of_a_merge_one_at_most() {
    let rev = "001760000000500-000000-site";
    let mut one = input(named(fixture("other"), "Merope"), None);
    one.host.push(mind("own", 1, rev));
    one.other
        .push(mind("owner", 2, "001760000000600-000000-dev_mac1"));
    let plan = plan(one).unwrap();
    assert_eq!(live_minds(&plan), ["owner"]);
    assert_eq!(entity(&plan, Kind::OnMind, "own").state, State::Deleted);
    assert!(
        plan.writes
            .iter()
            .any(|write| write.kind == Kind::OnMind && write.id == "own" && write.replaces)
    );

    // Both live on the host alone (the other's deletion has not come): the
    // later stays, and the other goes.
    let mut both = input(named(fixture("other"), "Merope"), None);
    both.host.push(mind("own", 3, rev));
    both.host.push(mind("owner", 2, rev));
    let plan = super::plan(both).unwrap();
    assert_eq!(live_minds(&plan), ["own"]);
    assert_eq!(entity(&plan, Kind::OnMind, "owner").state, State::Deleted);

    // Her names differ and she is the Mac's: its one, older or not.
    let mut theirs = input(fixture("other"), Some(Side::Other));
    theirs.host.push(mind("owner", 5, rev));
    theirs
        .other
        .push(mind("own", 1, "001760000000600-000000-dev_mac1"));
    let plan = super::plan(theirs).unwrap();
    assert_eq!(live_minds(&plan), ["own"]);
    assert_eq!(entity(&plan, Kind::OnMind, "owner").state, State::Deleted);

    // Nothing on her mind on either side: nothing written.
    let plan = super::plan(input(named(fixture("other"), "Merope"), None)).unwrap();
    assert!(!has(&plan, Kind::OnMind, "own") && !has(&plan, Kind::OnMind, "owner"));
}

/// The merge's own moment in [`input`], in milliseconds.
const NOW: i64 = 1_760_001_000_000;

/// A memory `m` of the owner's, last touched at `at` by `origin`; `edit`
/// changes its body.
fn remembered(
    id: &str,
    text: &str,
    at: i64,
    origin: &str,
    edit: impl FnOnce(&mut Value),
) -> EntityVersion {
    let mut body = json!({
        "kind": "fact", "content": text, "evidence": null, "speaker": "user", "source": "chat",
        "audience": {"venue": "private", "members": ["owner"]}, "concepts": [],
        "importance": 0.5, "validFrom": 1, "createdAt": 1,
    });
    edit(&mut body);
    let state = if body["invalidAt"].is_i64() {
        State::Retired
    } else {
        State::Live
    };
    canonicalize(EntityVersion {
        kind: Kind::Memory,
        id: id.into(),
        rev: format!("{at:015}-000000-{origin}").parse().unwrap(),
        origin: origin.into(),
        state,
        body,
        digest: String::new(),
    })
    .unwrap()
}

fn retired_at(body: &mut Value, at: i64, why: &str, by: Option<&str>) {
    body["invalidAt"] = json!(at * 1000);
    body["invalidReason"] = json!(why);
    body["supersededBy"] = json!(by);
}

/// The plan of one her on both sides that has these memories too.
fn with_memories(host: Vec<EntityVersion>, other: Vec<EntityVersion>) -> MergePlan {
    let mut both = input(named(fixture("other"), "Merope"), None);
    both.host.extend(host);
    both.other.extend(other);
    plan(both).unwrap()
}

fn memory_of(plan: &MergePlan, id: &str) -> crate::entity::MemoryBody {
    entity(plan, Kind::Memory, id).body_as().unwrap()
}

fn wrote<'a>(plan: &'a MergePlan, id: &str) -> Option<&'a Write> {
    plan.writes
        .iter()
        .find(|write| write.kind == Kind::Memory && write.id == id)
}

fn left(plan: &MergePlan, id: &str) -> Option<String> {
    plan.dropped
        .iter()
        .find(|gone| gone.kind == Kind::Memory && gone.id == id)
        .map(|gone| gone.why.clone())
}

/// A memory touched later on the device says nothing newer: the host's own
/// words stand, changed or not since.
#[test]
fn a_refresh_without_new_words_does_not_win() {
    let host = remembered("m", "养了两只猫", NOW - 5_000, "site", |body| {
        body["wordsAt"] = json!((NOW - 5_000) * 1000);
    });
    let other = remembered("m", "养了一只猫", NOW - 1_000, "dev_mac1", |body| {
        body["wordsAt"] = json!((NOW - 9_000) * 1000);
    });
    let plan = with_memories(vec![host.clone()], vec![other]);
    assert_eq!(entity(&plan, Kind::Memory, "m"), &host);
    assert!(wrote(&plan, "m").is_none());
    // The same words, touched later: not one byte of the host's changes.
    let host = remembered("m", "养了一只猫", NOW - 5_000, "site", |_| {});
    let other = remembered("m", "养了一只猫", NOW - 1_000, "dev_mac1", |body| {
        body["importance"] = json!(0.9);
        body["speaker"] = json!("import");
    });
    let plan = with_memories(vec![host.clone()], vec![other]);
    assert_eq!(entity(&plan, Kind::Memory, "m"), &host);
    // Changed there later: its words come, and only its words.
    let other = remembered("m", "养了三只猫", NOW - 1_000, "dev_mac1", |body| {
        body["wordsAt"] = json!((NOW - 1_000) * 1000 + 7);
        body["importance"] = json!(0.9);
        body["source"] = json!("import");
        body["createdAt"] = json!(99);
        body["concepts"] = json!([{"name": "猫", "aliases": []}]);
    });
    let plan = with_memories(vec![host], vec![other]);
    let body = memory_of(&plan, "m");
    assert_eq!(body.content, "养了三只猫");
    assert_eq!(body.concepts[0].name, "猫");
    assert_eq!(body.words_at, Some((NOW - 1_000) * 1000 + 7));
    assert_eq!((body.importance, body.created_at), (0.5, 1));
    assert_eq!(
        (body.speaker.as_str(), body.source.as_str()),
        ("user", "chat")
    );
}

/// The host's words were written to her log at t1 and never said when they
/// changed; it was touched since (tR). The device changed them at t2, t1 <
/// t2 < tR. The merge weighs by the touch, as it has nothing else, but what
/// it keeps does not say its words changed then: else the device's, when
/// they come by her log, would read as older.
#[test]
fn a_touch_is_not_kept_as_when_its_words_changed() {
    let (t1, t2, touched) = (NOW - 9_000, NOW - 5_000, NOW - 1_000);
    let host = remembered("m", "甲", touched, "site", |_| {});
    let other = remembered("m", "乙", t2, "dev_mac1", |body| {
        body["wordsAt"] = json!(t2 * 1000);
        body["evidence"] = json!("那边的依据");
    });
    let body = memory_of(&with_memories(vec![host], vec![other]), "m");
    assert_eq!((body.content.as_str(), body.words_at), ("甲", None));
    assert_eq!(body.evidence.as_deref(), Some("那边的依据"));
    // The same words: the earlier said of the two, or the one said.
    for (ours, theirs, kept) in [
        (Some(t1), Some(t2), Some(t1)),
        (None, Some(t2), Some(t2)),
        (Some(t2), None, Some(t2)),
    ] {
        let host = remembered("m", "甲", touched, "site", |body| {
            body["wordsAt"] = json!(ours.map(|at| at * 1000));
        });
        let other = remembered("m", "甲", t2, "dev_mac1", |body| {
            body["wordsAt"] = json!(theirs.map(|at| at * 1000));
            body["evidence"] = json!("那边的依据");
        });
        let body = memory_of(&with_memories(vec![host], vec![other]), "m");
        assert_eq!(
            body.words_at,
            kept.map(|at| at * 1000),
            "{ours:?} {theirs:?}"
        );
    }
}

#[test]
fn a_clock_ahead_does_not_win() {
    let host = remembered("m", "甲", NOW - 1_000, "site", |_| {});
    let ahead = NOW + 6 * 60 * 1000;
    let other = remembered("m", "乙", ahead, "dev_mac1", |body| {
        body["wordsAt"] = json!(ahead * 1000);
    });
    let plan = with_memories(vec![host.clone()], vec![other]);
    assert_eq!(entity(&plan, Kind::Memory, "m"), &host);
    assert_eq!(left(&plan, "m").as_deref(), Some("ahead"));
    // Ahead by less than that: held to the merge's moment, and so is the
    // revision it lands with.
    let ahead = NOW + 60 * 1000;
    let other = remembered("m", "乙", ahead, "dev_mac1", |body| {
        body["wordsAt"] = json!(ahead * 1000);
    });
    let alone = remembered("n", "丙", ahead, "dev_mac1", |body| {
        body["wordsAt"] = json!(ahead * 1000);
    });
    let plan = with_memories(vec![host], vec![other, alone]);
    for id in ["m", "n"] {
        assert_eq!(memory_of(&plan, id).words_at, Some(NOW * 1000), "{id}");
        let entity = entity(&plan, Kind::Memory, id);
        assert!(entity.rev.wall_ms as i64 <= NOW, "{id}");
        assert_eq!(entity.origin, "dev_mac1");
    }
    assert_eq!(memory_of(&plan, "m").content, "乙");
}

#[test]
fn blanks_are_filled_and_what_the_host_has_stays() {
    let host = remembered("m", "甲", NOW - 1_000, "site", |body| {
        body["evidence"] = json!("网站的依据");
        body["when"] = json!(["说起甲时"]);
    });
    let other = remembered("m", "甲", NOW - 500, "dev_mac1", |body| {
        body["evidence"] = json!("那边的依据");
        body["refs"] = json!(["message:mac-1"]);
        body["happened"] = json!({"from": "2026-10"});
        body["when"] = json!(["下雨天"]);
    });
    let plan = with_memories(vec![host], vec![other]);
    let body = memory_of(&plan, "m");
    assert_eq!(body.evidence.as_deref(), Some("网站的依据"));
    assert_eq!(body.refs, ["message:mac-1"]);
    assert_eq!(body.happened.unwrap().from, "2026-10");
    assert_eq!(body.when.len(), 2);
    // Made of both: written by the merge, no vector of either fits it.
    // Neither said when its words changed: nor does it.
    assert_eq!(body.words_at, None);
    assert_eq!(wrote(&plan, "m").unwrap().from, None);
    let entity = entity(&plan, Kind::Memory, "m");
    assert_eq!(
        (entity.rev.wall_ms as i64, entity.origin.as_str()),
        (NOW, "site")
    );
    // Evidence too, where the host has none, or none but blanks.
    for blank in [json!(null), json!(" ")] {
        let host = remembered("m", "甲", NOW - 1_000, "site", |body| {
            body["evidence"] = blank;
        });
        let other = remembered("m", "甲", NOW - 500, "dev_mac1", |body| {
            body["evidence"] = json!("那边的依据");
        });
        let body = memory_of(&with_memories(vec![host], vec![other]), "m");
        assert_eq!(body.evidence.as_deref(), Some("那边的依据"));
    }
}

#[test]
fn a_reasoned_retire_after_the_words_carries() {
    let live = |at: i64| {
        remembered("m", "甲", at, "site", |body| {
            body["wordsAt"] = json!(at * 1000);
        })
    };
    let gone = |at: i64, why: &str| {
        remembered("m", "甲", at, "dev_mac1", |body| {
            body["wordsAt"] = json!((NOW - 9_000) * 1000);
            retired_at(body, at, why, None);
        })
    };
    let plan = with_memories(vec![live(NOW - 5_000)], vec![gone(NOW - 1_000, "deleted")]);
    let body = memory_of(&plan, "m");
    assert_eq!(body.invalid_reason.as_deref(), Some("deleted"));
    assert_eq!(entity(&plan, Kind::Memory, "m").state, State::Retired);
    // Retired before the words the host has: they stand, in use.
    let plan = with_memories(vec![live(NOW - 5_000)], vec![gone(NOW - 7_000, "deleted")]);
    assert_eq!(memory_of(&plan, "m").invalid_at, None);
    // The device changed the words after the host retired it: in use again.
    let host = remembered("m", "甲", NOW - 5_000, "site", |body| {
        body["wordsAt"] = json!((NOW - 9_000) * 1000);
        retired_at(body, NOW - 5_000, "deleted", None);
    });
    let other = remembered("m", "乙", NOW - 1_000, "dev_mac1", |_| {});
    let plan = with_memories(vec![host.clone()], vec![other]);
    let body = memory_of(&plan, "m");
    assert_eq!((body.content.as_str(), body.invalid_at), ("乙", None));
    // And before: its words are newer, and it stays retired.
    let other = remembered("m", "乙", NOW - 7_000, "dev_mac1", |_| {});
    let plan = with_memories(vec![host], vec![other]);
    let body = memory_of(&plan, "m");
    assert_eq!(body.content, "乙");
    assert_eq!(body.invalid_reason.as_deref(), Some("deleted"));
}

#[test]
fn faded_does_not_carry() {
    let faded = |id: &str, text: &str, origin: &str| {
        let mut entity = remembered(id, text, NOW - 1_000, "dev_mac1", |body| {
            retired_at(body, NOW - 1_000, "faded", None);
        });
        entity.origin = origin.into();
        entity
    };
    // Onto one the host keeps: not, newer words or not.
    let host = remembered("m", "甲", NOW - 5_000, "site", |_| {});
    let plan = with_memories(vec![host.clone()], vec![faded("m", "甲", "site")]);
    assert_eq!(entity(&plan, Kind::Memory, "m"), &host);
    let plan = with_memories(vec![host], vec![faded("m", "乙", "site")]);
    let body = memory_of(&plan, "m");
    assert_eq!((body.content.as_str(), body.invalid_at), ("乙", None));
    // Only the device has it: the host's own let go since stays gone; what
    // the device wrote itself comes, faded.
    let plan = with_memories(
        Vec::new(),
        vec![
            faded("gone", "甲", "site"),
            faded("theirs", "乙", "dev_mac1"),
        ],
    );
    assert!(!has(&plan, Kind::Memory, "gone"));
    assert_eq!(left(&plan, "gone").as_deref(), Some("faded"));
    assert_eq!(entity(&plan, Kind::Memory, "theirs").state, State::Retired);
}

/// The device's copy, taken in from her log and never changed there: it has
/// less than its original, and was touched later.
#[test]
fn a_copy_taken_in_does_not_cover_its_original() {
    let original = remembered("m", "甲", NOW - 50_000, "site", |body| {
        body["evidence"] = json!("原话");
        body["refs"] = json!(["message:7"]);
        body["concepts"] = json!([{"name": "猫", "aliases": ["喵"]}]);
        body["importance"] = json!(0.8);
        body["when"] = json!(["说起甲时"]);
    });
    let copy = remembered("m", "甲", NOW - 1_000, "dev_mac1", |body| {
        body["speaker"] = json!("import");
        body["source"] = json!("sync");
        body["concepts"] = json!([{"name": "猫", "aliases": []}, {"name": "喵", "aliases": []}]);
    });
    let plan = with_memories(vec![original.clone()], vec![copy]);
    assert_eq!(entity(&plan, Kind::Memory, "m"), &original);
    assert!(wrote(&plan, "m").is_none());
}

/// A host takes the vectors of what came from the other side by this:
/// `other`, in use.
#[test]
fn vectors_still_come_with_words_from_the_device() {
    let host = remembered("m", "甲", NOW - 5_000, "site", |body| {
        body["evidence"] = json!("原话");
    });
    let other = remembered("m", "乙", NOW - 1_000, "dev_mac1", |_| {});
    let alone = remembered("n", "丙", NOW - 1_000, "dev_mac1", |_| {});
    let plan = with_memories(vec![host], vec![other, alone]);
    for (id, replaces) in [("m", true), ("n", false)] {
        let write = wrote(&plan, id).unwrap();
        assert_eq!((write.from, write.replaces), (Some(Side::Other), replaces));
        assert_eq!(entity(&plan, Kind::Memory, id).state, State::Live);
    }
}

/// What took a memory's place there is named even when it did not come with
/// it: a name of nothing reads as taken back, not sure; none at all as taken
/// back for sure, and forgetting follows the names back.
#[test]
fn a_memory_still_names_one_that_did_not_come() {
    let taken_over = |id: &str, by: &str| {
        remembered(id, "旧的", NOW - 2_000, "dev_mac1", |body| {
            retired_at(body, NOW - 2_000, "superseded", Some(by));
        })
    };
    let mut gone = remembered("gone", "新的", NOW - 3_000, "dev_mac1", |body| {
        retired_at(body, NOW - 3_000, "faded", None);
    });
    gone.origin = "site".into();
    let came = remembered("came", "新的", NOW - 1_000, "dev_mac1", |_| {});
    let host = remembered("on_host", "旧的", NOW - 9_000, "site", |_| {});
    let plan = with_memories(
        vec![host],
        vec![
            taken_over("a", "gone"),
            taken_over("b", "came"),
            taken_over("on_host", "nowhere"),
            gone,
            came,
        ],
    );
    assert_eq!(memory_of(&plan, "a").superseded_by.as_deref(), Some("gone"));
    assert_eq!(memory_of(&plan, "b").superseded_by.as_deref(), Some("came"));
    let body = memory_of(&plan, "on_host");
    assert_eq!(body.invalid_reason.as_deref(), Some("superseded"));
    assert_eq!(body.superseded_by.as_deref(), Some("nowhere"));
}
