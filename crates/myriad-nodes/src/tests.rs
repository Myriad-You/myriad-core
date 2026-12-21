//! The shared conformance files in `crates/conformance/v2/nodes/` run here
//! through the crate, and through the C entry point in `myriad-core-ffi`;
//! another platform runs the same files through its own runtime. Below
//! them, the properties the files only sample: a fold that does not care
//! about order or repeats, forgetting in any order, and two sides revising
//! the same field.
//!
//! `MYRIAD_CONFORMANCE_BLESS=1 cargo test -p myriad-nodes` rewrites every
//! case's `output` after a deliberate change of the rules.

use std::path::PathBuf;

use myriad_persona_log::Row;
use myriad_persona_sync::canonical::canonical_bytes;
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};

use super::*;

fn conformance() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../conformance/v2/nodes")
}

fn blessing() -> bool {
    std::env::var_os("MYRIAD_CONFORMANCE_BLESS").is_some()
}

fn input<T: DeserializeOwned>(value: Value) -> Result<T, NodeError> {
    serde_json::from_value(value).map_err(|error| NodeError::new(error.to_string()))
}

fn json_of<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).expect("serializes")
}

/// One call as the shared core answers it, without the C ABI.
fn run(call: &str, raw: Value) -> Result<Value, NodeError> {
    Ok(match call {
        "nodes.body" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct In {
                kind: String,
                body: Value,
            }
            let In { kind, body } = input(raw)?;
            let body = Body::read(&kind, &body)?;
            json!({
                "body": body.to_value(),
                "canonical": String::from_utf8(body.canonical_bytes()).expect("UTF-8"),
                "digest": body.digest(),
            })
        }
        "nodes.id" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct In {
                audience: String,
                key: String,
            }
            let In { audience, key } = input(raw)?;
            json!({ "id": node_id(&audience, &key)? })
        }
        "nodes.repo_key" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct In {
                remote: String,
            }
            let In { remote } = input(raw)?;
            json!({ "key": repo_key(&remote)? })
        }
        "nodes.sources" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct In {}
            let In {} = input(raw)?;
            json!({ "thirdParty": crate::tags::THIRD_PARTY_SOURCES })
        }
        "nodes.limits" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct In {}
            let In {} = input(raw)?;
            json_of(&limits::limits())
        }
        "nodes.fold" => json_of(&fold(input(raw)?)?),
        "nodes.place_input" => json_of(&prepare(input(raw)?)?),
        "nodes.place_read" => json_of(&read(input(raw)?)?),
        "nodes.queue" => json_of(&queue::queue(input(raw)?)?),
        "nodes.upkeep_input" => json_of(&upkeep::prepare(input(raw)?)?),
        "nodes.upkeep_read" => json_of(&upkeep::read(input(raw)?)?),
        "nodes.wire_send" => json_of(&wire::send(input(raw)?)?),
        "nodes.wire_take" => json_of(&wire::take(input(raw)?)?),
        "nodes.hang" => json_of(&crate::hang::hang(input(raw)?)?),
        "nodes.sore_item" => json_of(&crate::hang::sore_item_call(input(raw)?)?),
        "nodes.sore_closed" => json_of(&crate::hang::sore_closed_call(&input(raw)?)),
        "nodes.row_intent" => json_of(&crate::hang::row_intent_call(&input(raw)?)),
        "nodes.row_intent_status" => json_of(&crate::hang::row_intent_status_call(&input(raw)?)),
        "nodes.home_send" => json_of(&home::send(input(raw)?)?),
        "nodes.home_take" => json_of(&home::take(input(raw)?)?),
        "nodes.home_owed" => json_of(&home::home_owed(input(raw)?)?),
        "nodes.retract" => json_of(&fold::retract_lists(input(raw)?)?),
        "nodes.sort_input" => json_of(&entries::sort_prepare(input(raw)?)?),
        "nodes.sort_read" => json_of(&entries::sort_read(input(raw)?)?),
        "nodes.under_read" => json_of(&entries::under_read(input(raw)?)?),
        "nodes.fact_rows" => json_of(&entries::fact_rows(input(raw)?)?),
        "nodes.session_rows" => json_of(&sessions::session_rows(input(raw)?)?),
        "nodes.look_route" => json_of(&crate::session_look::route_call(input(raw)?)?),
        "nodes.look_due" => crate::session_look::due_call(input(raw)?),
        "nodes.look_input" => json_of(&crate::session_look::look_input(input(raw)?)?),
        "nodes.look_read" => json_of(&crate::session_look::look_read(input(raw)?)?),
        "nodes.card_id" => json_of(&crate::cards::card_id_call(input(raw)?)?),
        "nodes.card_check" => json_of(&crate::cards::check_call(input(raw)?)?),
        "nodes.cards_fold" => json_of(&crate::cards::fold(input(raw)?)?),
        "nodes.look_card" => json!({ "card": crate::look_cards::decision(input(raw)?)? }),
        "nodes.look_status" => json!({ "card": crate::look_cards::status(input(raw)?)? }),
        "nodes.look_settled" => json!({ "card": crate::look_cards::settled(input(raw)?)? }),
        "nodes.look_progress" => json_of(&crate::look_progress::progress(input(raw)?)?),
        "nodes.carried_id" => json_of(&upkeep::carried(input(raw)?)?),
        "nodes.resting_on" => json_of(&crate::resting_on::resting_on(input(raw)?)?),
        "nodes.row_id" => json_of(&entries::row_id(input(raw)?)?),
        "nodes.pick" => json_of(&recall::pick(input(raw)?)?),
        "nodes.standing_read" => json_of(&entries::standing_read(input(raw)?)),
        "nodes.stands_step_batch_input" => json_of(&crate::stands::step_batch_prepare(input(raw)?)?),
        "nodes.stands_step_batch_read" => json_of(&crate::stands::step_batch_read(input(raw)?)?),
        "nodes.stands_step_input" => json_of(&crate::stands::step_prepare(input(raw)?)?),
        "nodes.stands_step_read" => json_of(&crate::stands::step_read(input(raw)?)?),
        "nodes.stands_build_due" => json_of(&crate::stands::build_due(&input(raw)?)),
        "nodes.stands_build_input" => json_of(&crate::stands::build_prepare(input(raw)?)?),
        "nodes.stands_build_read" => json_of(&crate::stands::build_read(input(raw)?)?),
        "nodes.range_dates" => json_of(&listing::range_dates(input(raw)?)?),
        "nodes.list" => json_of(&listing::list(input(raw)?)?),
        "nodes.trust_tier" => json_of(&trust::tiers(input(raw)?)),
        "nodes.usable_in_private" => json_of(&trust::usable(input(raw)?)?),
        "nodes.view_may_change" => json_of(&trust::view_answer(input(raw)?)),
        "nodes.intent_admit" => json_of(&intents::admit(input(raw)?)?),
        "nodes.intent_check" => json_of(&intents::check(input(raw)?)),
        "nodes.intents_due" => json_of(&intents::due(input(raw)?)?),
        "nodes.intent_judge_input" => json_of(&intents::prepare(input(raw)?)?),
        "nodes.intent_judge_read" => json_of(&intents::read(input(raw)?)?),
        other => return Err(NodeError::new(format!("no call {other}"))),
    })
}

fn refused() -> Value {
    json!({ "error": "bad_input" })
}

fn same(one: &Value, other: &Value) -> bool {
    canonical_bytes(one) == canonical_bytes(other)
}

fn case_files() -> Vec<PathBuf> {
    let dir = conformance();
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    files.sort();
    files
}

#[test]
fn every_conformance_case_answers_as_recorded() {
    let files = case_files();
    assert_eq!(files.len(), 60, "{files:?}");
    for path in files {
        let mut file: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(file["version"], 1, "{}", path.display());
        let call = file["call"].as_str().unwrap().to_string();
        let mut changed = false;
        for case in file["cases"].as_array_mut().unwrap() {
            let name = case["name"].as_str().unwrap().to_string();
            let got = run(&call, case["input"].clone()).unwrap_or_else(|_| refused());
            if blessing() {
                changed |= case.get("output") != Some(&got);
                case["output"] = got;
                continue;
            }
            assert!(
                same(&case["output"], &got),
                "{} › {name}\nexpected {}\n     got {}",
                path.display(),
                case["output"],
                got
            );
        }
        if changed {
            let mut text = serde_json::to_string_pretty(&file).unwrap();
            text.push('\n');
            std::fs::write(&path, text).unwrap();
        }
    }
}

/// `partner.*` (`crates/conformance/v1/partner/`): the partner's one id,
/// minted, linked to, filed and moved to, as the shared core answers it.
fn run_partner(call: &str, raw: Value) -> Result<Value, NodeError> {
    use base64::Engine as _;
    use myriad_persona_log::partner::{self, Here};
    let refused = |error: myriad_persona_log::LogError| NodeError::new(error.to_string());
    Ok(match call {
        "partner.mint" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct In {
                at: i64,
                random: String,
            }
            let In { at, random } = input(raw)?;
            let random = base64::engine::general_purpose::STANDARD
                .decode(random)
                .map_err(|_| NodeError::new("random is base64"))?;
            json!({ "id": partner::mint(at, &random).map_err(refused)? })
        }
        "partner.link" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct In {
                here: Here,
                theirs: String,
            }
            let In { here, theirs } = input(raw)?;
            json_of(&partner::link(&here, &theirs).map_err(refused)?)
        }
        "partner.file" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct In {
                here: Here,
                #[serde(default)]
                header: Option<String>,
            }
            let In { here, header } = input(raw)?;
            json_of(&partner::file(&here, header.as_deref()).map_err(refused)?)
        }
        "partner.migrate" => json_of(&crate::migrate::migrate(input(raw)?)?),
        "partner.page" => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct In {
                #[serde(default)]
                header: Option<String>,
                audience: String,
            }
            let In { header, audience } = input(raw)?;
            partner::page(header.as_deref(), &audience).map_err(refused)?;
            json!({})
        }
        other => return Err(NodeError::new(format!("no call {other}"))),
    })
}

#[test]
fn every_partner_case_answers_as_recorded() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../conformance/v1/partner");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .collect();
    files.sort();
    assert_eq!(files.len(), 5, "{files:?}");
    for path in files {
        let mut file: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let call = file["call"].as_str().unwrap().to_string();
        let mut changed = false;
        for case in file["cases"].as_array_mut().unwrap() {
            let name = case["name"].as_str().unwrap().to_string();
            let got = run_partner(&call, case["input"].clone()).unwrap_or_else(|_| refused());
            if blessing() {
                changed |= case.get("output") != Some(&got);
                case["output"] = got;
                continue;
            }
            assert!(
                same(&case["output"], &got),
                "{} › {name}\nexpected {}\n     got {}",
                path.display(),
                case["output"],
                got
            );
        }
        if changed {
            let mut text = serde_json::to_string_pretty(&file).unwrap();
            text.push('\n');
            std::fs::write(&path, text).unwrap();
        }
    }
}

/// The files only say `bad_input`; each refused case is refused for the
/// reason its name gives, and no message holds a value from its input.
#[test]
fn every_refused_case_is_refused_for_its_own_reason() {
    let reasons = [
        // nodes.body
        ("a field the body does not know", "unknown field"),
        ("a newer body version", "body version"),
        ("a kind that is not a node's", "not a node kind"),
        ("a kind this batch does not read", "the core reads"),
        ("a repo key as a task", "kind does not fit the key"),
        (
            "a repo key without its object",
            "a repo key has a repo object",
        ),
        (
            "a repo object on a minted key",
            "a repo key has a repo object",
        ),
        ("a person key as a topic", "kind does not fit the key"),
        ("a key that is a local path", "normalized remote"),
        ("a kind change to a person", "never becomes a person"),
        ("a sentence without evidence", "because is empty"),
        ("a relation without evidence", "because is empty"),
        ("saidBy out of order", "saidBy is not sorted"),
        ("saidBy empty", "saidBy is empty"),
        (
            "a text with a space at its end",
            "starts or ends with a space",
        ),
        ("a name too long", "longer than 80"),
        ("evidence that is not typed", "not <type>:<id>"),
        ("evidence out of order", "because is not sorted"),
        ("a quote-only entry with refs", "quote-only"),
        ("an entry without refs", "quote-only"),
        ("a span that ends before it starts", "ends before it starts"),
        ("a trigger zone that is no zone", "trigger zone"),
        ("progress without a person", "person is given for progress"),
        ("a person on a name", "person is given for progress"),
        ("an item id with a colon", "item is 1 to 64"),
        ("taking back nothing", "base is empty"),
        (
            "a relation to a key that is not one",
            "key is <space>:<value>",
        ),
        ("a status that is not one", "does not fit its kind"),
        // nodes.fold
        ("a body for no row", "for no row"),
        ("two different rows with one id", "share an id"),
        ("a row without its epoch", "lease epoch"),
        // nodes.id
        ("a repo key not normalized", "normalized remote"),
        ("an audience that is not one", "audience is not"),
        ("a minted token with a space", "minted token"),
        ("a person with a comma", "no comma"),
        ("a key in no space", "key is <space>:<value>"),
        // nodes.repo_key
        ("a local path", "local path"),
        ("a home path", "local path"),
        ("a file remote", "local path"),
        ("a windows path", "local path"),
        ("a remote without a path", "no path"),
        ("a remote that climbs", "climbs"),
        ("an unknown scheme", "scheme"),
        ("a host that starts with a dot is refused", "host name"),
        // nodes.place_input, nodes.place_read
        ("no items", "no items"),
        ("item ids that repeat", "item ids repeat"),
        ("no items to place", "no items"),
        ("labels that repeat", "labels repeat"),
        // batch 2: nodes.body
        ("a done-when without evidence", "because is empty"),
        ("a part split off onto a person", "minted key"),
        ("a part split off with no spans", "spans is empty"),
        ("an unknown way to go into another", "does not fit its kind"),
        (
            "an upkeep mark naming a clock by another device",
            "its own device",
        ),
        // nodes.queue, nodes.upkeep_input, nodes.upkeep_read
        ("max outside 1 to 200", "max is 1 to"),
        ("a node not in the rows", "not in the rows"),
        ("a node gone into another", "gone into another"),
        ("an inbox id that is not <type>:<id>", "<type>:<id>"),
        ("a run token that is empty", "run must be"),
        // batch 3: candidates and filing the inbox with no node
        ("a candidate in another audience", "of this audience"),
        ("candidate ids that repeat", "candidate ids repeat"),
        ("with no node and nothing in the inbox", "with no node"),
        (
            "an inbox item said elsewhere that is not the partner's own words",
            "the partner's own words from a group",
        ),
        // nodes.wire_send, nodes.wire_take
        (
            "a row of another audience than the batch's",
            "not of the audience",
        ),
        ("a holder whose owner is two ids", "one id"),
        ("a payload listed twice", "in the batch twice"),
        (
            "asking again for more than 64 rows",
            "asks again for more than 64",
        ),
        ("refused: a page of no batches", "a page is 1 to 16 batches"),
        (
            "refused: a page of more than 16 batches",
            "a page is 1 to 16 batches",
        ),
        (
            "a withheld body of no row in the batch",
            "of no row in the batch",
        ),
        ("a body both carried and said to be withheld", "carried too"),
        // a person or a group is never in hers, a group only in its own
        ("a person in her own audience", "lives in its own audience"),
        ("a group in her own audience", "lives in its own audience"),
        ("a group in another group", "lives in its own audience"),
        (
            "a group in the partner's private talk",
            "lives in its own audience",
        ),
        // a retract (撤回同步) needs this side's ledger
        (
            "refused: a retract taken without the ledger",
            "give this side's ledger",
        ),
        (
            "refused: a shared run on a retracted node",
            "kept with local rows only",
        ),
        // nodes.home_owed
        ("refused: an empty origin", "origin must be 1 to"),
        // nodes.wire_send, nodes.wire_take: one id per exchange
        (
            "refused: a side under local-owner never sends to one under a partner id",
            "the same id",
        ),
        (
            "refused: a side never sends to one under another partner id",
            "the same id",
        ),
        (
            "refused: a batch from a side under another partner id",
            "the same id",
        ),
        (
            "refused: a side under a partner id never sends to one under local-owner",
            "the same id",
        ),
        (
            "refused: a batch from a side under local-owner, on a side under a partner id",
            "the same id",
        ),
        (
            "refused: a home page from a file under another partner id",
            "the same id",
        ),
        (
            "refused: a home page from a file without a partner, on a side under a partner id",
            "the same id",
        ),
        // nodes.home_send, nodes.home_take
        (
            "refused: a server never writes a home page",
            "only a computer of the partner's",
        ),
        ("refused: a row of another audience", "not of the audience"),
        (
            "refused: a server never takes a home page",
            "only a computer of the partner's",
        ),
        (
            "refused: a row of a node no mark keeps",
            "of no node kept here",
        ),
        // nodes.retract
        ("refused: a node not in the rows", "not in the rows given"),
        (
            "refused: a home page of another partner id's talk",
            "an audience this side may not hold",
        ),
        (
            "refused: a home page row about the partner under local-owner",
            "one this side may not hold",
        ),
        // nodes.wire_send to an older side
        ("refused: a peer of no ABI", "ABI is 1 or more"),
        // a topic's own other names, and entries that name their memory
        ("other names out of order", "aliases are not sorted"),
        ("too many other names", "aliases hold more than 16"),
        ("an other name too long", "longer than 80"),
        (
            "an entry with its memory and an original, marked quote-only",
            "quote-only",
        ),
        // nodes.sort_input, nodes.sort_read, nodes.under_read
        ("no facts to sort", "no facts"),
        ("fact ids that repeat", "fact ids repeat"),
        ("no facts to read", "no facts"),
        ("known ids that repeat", "known ids repeat"),
        // nodes.fact_rows, nodes.row_id
        ("refused: start and key both", "give start or key"),
        (
            "refused: a repository started without its object",
            "with its object",
        ),
        (
            "refused: someone else's words from a group",
            "only the partner's own words",
        ),
        (
            "refused: a person's node in her own audience",
            "lives in its own audience",
        ),
        ("refused: a fact with no text", "text is empty"),
        (
            "refused: an original that is not <type>:<id>",
            "<type>:<id>",
        ),
        (
            "refused: a row id of a kind the core does not read",
            "the core reads",
        ),
        // nodes.carried_id
        ("refused: a kind that is not carried on", "unknown variant"),
        ("refused: a node by its object", "not its object"),
        ("refused: an item that is no item id", "item is 1 to"),
        // nodes.resting_on
        ("refused: a ground of no id", "messages must be 1 to"),
        (
            "refused: a gone row with a control character",
            "gone holds a control character",
        ),
        ("refused: the spans under another name", "unknown field"),
        ("refused: no ledger", "missing field"),
        // nodes.session_rows
        (
            "refused: a remote not as repoKey writes it",
            "not as repoKey writes it",
        ),
        ("refused: a device that is not a token", "device must be"),
        // nodes.pick
        ("refused: node ids that repeat", "node ids repeat"),
        // nodes.body: intents
        (
            "an intent whose origin is not who said it",
            "origin is not who said it",
        ),
        (
            "her intent that works",
            "only the partner's instruction works",
        ),
        (
            "a trigger that is a time and a node",
            "a trigger is at and zone, or node and change",
        ),
        (
            "a trigger on a key that is not one",
            "key is <space>:<value>",
        ),
        // nodes.trust_tier, nodes.usable_in_private, nodes.view_may_change
        ("a provenance field the core does not know", "unknown field"),
        ("a sayer that is not one", "unknown variant"),
        (
            "a private audience of two is not one person's",
            "private is a personal: audience of one",
        ),
        (
            "a group is not a private audience",
            "private is a personal: audience of one",
        ),
        (
            "a known list that is not one the core knows",
            "unknown field",
        ),
        // nodes.intent_admit, nodes.intent_check, nodes.intents_due
        ("an origin that is not one", "unknown variant"),
        (
            "a trigger that is both",
            "a trigger is at and zone, or node and change",
        ),
        ("a standing missing who it is for", "missing field `owner`"),
        ("without a ledger", "missing field `ledger`"),
        // nodes.intent_judge_input, nodes.intent_judge_read
        ("a zone that is not one", "zone is not one the core knows"),
        (
            "what sits on a node is no field of this call",
            "unknown field `spans`",
        ),
        ("notes that repeat", "note ids repeat"),
        ("a waiting id that repeats", "waiting ids repeat"),
        // nodes.body: when an entry happened and where it stands
        (
            "an entry happened on a day that is not one",
            "happened from is a day, a month or a year",
        ),
        (
            "an entry happened ending before it starts",
            "happened to comes after from",
        ),
        (
            "an entry happened to the same as from",
            "happened to is left out when it is from",
        ),
        (
            "an entry happened in words",
            "happened from is a day, a month or a year",
        ),
        (
            "an entry happened with a field it does not know",
            "unknown field",
        ),
        (
            "an entry open without a state",
            "open is only beside a state",
        ),
        ("an entry state too long", "state is a word or two"),
        ("an entry state with two spaces", "state is a word or two"),
        ("an entry state empty", "state is a word or two"),
        (
            "a standing since no day",
            "since is a moment, a day, a month or a year",
        ),
        ("a node given twice is refused", "node ids repeat"),
        (
            "a field the call does not name is refused (node)",
            "unknown field",
        ),
        (
            "a field the call does not name is refused (nodes)",
            "unknown field",
        ),
        (
            "batch input refuses a node given twice",
            "node ids repeat",
        ),
        (
            "batch read refuses an unknown field (node)",
            "unknown field",
        ),
        ("a standing without evidence", "because is empty"),
        ("a standing with a field it does not know", "unknown field"),
        (
            "a standing in a state no end says",
            "body does not fit its kind",
        ),
        // nodes.stands_build_due
        ("the shape before nodes is refused", "unknown field"),
        // nodes.sort_input, nodes.standing_read, nodes.range_dates, nodes.list
        ("a said day that is not a day", "said and today are a day"),
        ("no item", "missing field `item`"),
        ("refused: no units", "a range counts 1 to 120 units"),
        (
            "refused: dates the wrong way round",
            "a range's to comes after its from",
        ),
        (
            "refused: a zone that is no zone",
            "zone is not one the core knows",
        ),
        ("refused: a limit of none", "limit is at least 1"),
        ("refused: to before from", "to comes before from"),
        ("refused: nodes that repeat in a list", "node ids repeat"),
        // nodes.card_id, nodes.card_check
        (
            "a subject that is not a node is refused",
            "a card's subject is node:<id>",
        ),
        (
            "a kind that is not a word is refused",
            "a card's scene and kind are words",
        ),
        (
            "a card about a node under another id is refused",
            "goes by that node's card id",
        ),
        (
            "a view resting on a fact it does not have is refused",
            "rests on a fact it does not have",
        ),
        (
            "a state no standing says is refused",
            "no word a standing says",
        ),
        ("an action twice is refused", "comes twice"),
        ("too many facts is refused", "too many facts"),
        ("a title too long is refused", "title is empty or too long"),
        (
            "a key in a fact is refused",
            "withheld on the wire (Secret)",
        ),
        (
            "a key in its view is refused",
            "withheld on the wire (Secret)",
        ),
        ("a field the card does not name is refused", "unknown field"),
        ("a field a fact does not name is refused", "not of its shape"),
        ("too many effects is refused", "too many effects"),
        ("an effect too long is refused", "effect is empty or too long"),
        (
            "an effect resting on a fact it does not have is refused",
            "effect rests on a fact it does not have",
        ),
        (
            "an effect resting on fact 0 is refused",
            "effect rests on a fact it does not have",
        ),
        ("a count out of none is refused", "count is not some times"),
        (
            "a count out of more than 20 is refused",
            "count is not some times",
        ),
        (
            "a count of more hits than times is refused",
            "count is not some times",
        ),
        ("an icon that is not a word is refused", "icon is not a word"),
        ("open with effects is refused", "open has no effects"),
        (
            "open that cannot be taken back is refused",
            "open has no effects and no undo",
        ),
        (
            "what happens with no answer on a card that asks nothing is refused",
            "asks nothing has nothing happen",
        ),
        (
            "what happens with no answer too long is refused",
            "no answer is empty or too long",
        ),
        ("a key in an effect is refused", "withheld on the wire (Secret)"),
        (
            "a key in what happens with no answer is refused",
            "withheld on the wire (Secret)",
        ),
        (
            "a field an effect does not name is refused",
            "not of its shape",
        ),
        // nodes.look_route, nodes.look_input, nodes.look_read
        (
            "a body the contract refuses",
            "tool does not match sessions.toolPattern",
        ),
        (
            "a body that does not parse is refused",
            "now.session: a body the contract refuses",
        ),
        ("nothing to look at", "no change to look at"),
        ("waits not one per change", "waits is not one per change"),
        (
            "decides not one per change",
            "decides is not one per change",
        ),
        // nodes.look_card
        (
            "a change that needs nothing of them has no card",
            "a change that needs nothing has no card",
        ),
        (
            "a change the material does not have is refused",
            "change is not one of the material",
        ),
        // nodes.look_progress
        (
            "no session of the repository was told",
            "no session of the repository was told",
        ),
        ("her line is empty", "her line on the repository is empty"),
        // nodes.sources
        ("takes nothing", "unknown field"),
        // nodes.hang
        (
            "refused: an audience the core does not read",
            "audience is not personal:",
        ),
        ("refused: a group of no id", "audience is not personal:"),
        (
            "refused: a zone the core does not know",
            "zone is not one the core knows",
        ),
        (
            "refused: a zone the core does not know, though the row goes nowhere",
            "trigger zone is an IANA name",
        ),
        ("refused: a group no node can be of", "a person or group id"),
        ("refused: a person no node can be of", "a person or group id"),
        ("refused: a row of no id", "row id must be"),
        ("refused: a row of no source", "row source must be"),
        ("refused: a field nodes.hang does not read", "unknown field"),
        (
            "refused: a field of the row nodes.hang does not read",
            "unknown field",
        ),
        ("refused: no zone", "missing field"),
        // nodes.sore_item, nodes.sore_closed
        ("refused: a memory of no id", "memory must be"),
        ("refused: no items given", "missing field"),
        ("refused: a field nodes.sore_item does not read", "unknown field"),
        ("refused: nothing said of what it rests on", "missing field"),
        (
            "refused: a field nodes.sore_closed does not read",
            "unknown field",
        ),
        // nodes.row_intent, nodes.row_intent_status
        (
            "refused: a source that is no intent of hers",
            "unknown variant",
        ),
        (
            "refused: a field nodes.row_intent does not read",
            "unknown field",
        ),
        (
            "refused: a row of a source no intent of hers is from",
            "unknown variant",
        ),
        ("refused: no source", "unknown variant"),
        (
            "refused: a field nodes.row_intent_status does not read",
            "unknown field",
        ),
    ];
    let mut seen = 0;
    for path in case_files() {
        let file: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let call = file["call"].as_str().unwrap();
        for case in file["cases"].as_array().unwrap() {
            if case["output"] != refused() {
                continue;
            }
            let name = case["name"].as_str().unwrap();
            let (_, reason) = reasons
                .iter()
                .find(|(named, _)| *named == name)
                .unwrap_or_else(|| panic!("no reason listed for {name:?}"));
            let error = run(call, case["input"].clone()).unwrap_err().to_string();
            assert!(error.contains(reason), "{name}: {error}");
            for word in [
                "sample-repo",
                "Users",
                "demo",
                "一段",
                "长长",
                "abc123",
                "happy",
            ] {
                assert!(!error.contains(word), "{name} quotes its input: {error}");
            }
            seen += 1;
        }
    }
    assert_eq!(seen, reasons.len());
}

// What the files only sample.

const AUDIENCE: &str = "personal:7";
const KEY: &str = "minted:sample-task";

fn node() -> String {
    format!("node:{}", node_id(AUDIENCE, KEY).unwrap())
}

/// A shared row of `origin` about the sample node: hers, or the partner's
/// forget.
fn row(id: &str, origin: &str, dseq: u64, wall_ms: u64, kind: &str) -> Row {
    let mut value = json!({
        "version": 1,
        "id": id,
        "origin": origin,
        "author": "owner",
        "dseq": dseq,
        "hlc": format!("{wall_ms:015}-000000-{origin}"),
        "audience": AUDIENCE,
        "object": node(),
        "kind": kind,
        "replicate": "shared",
    });
    if kind != "forget" {
        value["author"] = json!("her");
        value["epoch"] = json!(1);
        value["payload"] = json!({ "ref": format!("body:{id}") });
    }
    serde_json::from_value(value).unwrap()
}

fn name(value: &str, base: &[&str]) -> Value {
    json!({
        "version": 1, "sync": "shared", "saidBy": ["her"],
        "base": base, "field": "name", "value": value,
    })
}

fn sample() -> Vec<(Row, Option<Value>)> {
    vec![
        (
            row("a1", "dev_mac", 1, 1_760_000_000_000, "node.created"),
            Some(json!({
                "version": 1, "sync": "shared", "saidBy": ["her"],
                "kind": "task", "key": KEY, "name": "发版",
            })),
        ),
        (
            row("a2", "dev_mac", 2, 1_760_000_001_000, "node.revised"),
            Some(name("这周发版", &["a1"])),
        ),
        (
            row("b1", "site", 1, 1_760_000_002_000, "node.revised"),
            Some(name("发 1.2 版", &["a1"])),
        ),
        (
            row("a3", "dev_mac", 3, 1_760_000_003_000, "node.span"),
            Some(json!({
                "version": 1, "sync": "shared", "saidBy": ["her", "partner"],
                "audience": AUDIENCE, "text": "伙伴说周五发。",
            })),
        ),
        (
            row("b2", "site", 2, 1_760_000_004_000, "node.kind_changed"),
            Some(json!({
                "version": 1, "sync": "shared", "saidBy": ["her"], "base": ["a1"],
                "kind": "topic", "reason": "没有做完的标准", "because": ["span:a3"],
            })),
        ),
    ]
}

fn fold_of(log: &[(Row, Option<Value>)]) -> Folded {
    fold(FoldInput {
        rows: log.iter().map(|(row, _)| row.clone()).collect(),
        bodies: log
            .iter()
            .filter_map(|(row, body)| body.clone().map(|body| (row.id.clone(), body)))
            .collect(),
        ledger: Vec::new(),
    })
    .unwrap()
}

#[test]
fn order_and_repeats_do_not_change_the_fold() {
    let log = sample();
    let expected = json_of(&fold_of(&log));
    // Every rotation, each with every row given twice, the second time
    // backwards.
    for turn in 0..log.len() {
        let mut turned = log.clone();
        turned.rotate_left(turn);
        let mut twice = turned.clone();
        twice.extend(turned.iter().rev().cloned());
        assert_eq!(json_of(&fold_of(&twice)), expected, "turn {turn}");
    }
    let folded = fold_of(&log);
    let node = &folded.nodes[0];
    let name = node.name.as_ref().unwrap();
    assert!(name.both_changed);
    assert_eq!(name.current.value, "这周发版");
    assert_eq!(name.rivals[0].value, "发 1.2 版");
    assert_eq!(node.kind.as_ref().unwrap().current.value.kind, Kind::Topic);
    assert_eq!(node.history[0].from, Some(Kind::Task));
    assert_eq!(node.id, node_id(AUDIENCE, KEY).unwrap());
}

#[test]
fn forgetting_absorbs_before_or_after_the_rows() {
    let mut log = sample();
    log.push((row("f1", "dev_mac", 4, 1_760_000_000_500, "forget"), None));
    let after = fold_of(&log);
    log.rotate_right(1);
    let before = fold_of(&log);
    assert_eq!(json_of(&after), json_of(&before));
    assert!(after.nodes[0].forgotten);
    assert_eq!(after.stubbed, ["a1", "a2", "a3", "b1", "b2"]);
}

#[test]
fn a_revision_that_saw_every_current_version_settles_it() {
    let mut log = sample();
    log.push((
        row("a4", "dev_mac", 4, 1_760_000_005_000, "node.revised"),
        Some(name("周五发 1.2 版", &["a2", "b1"])),
    ));
    let folded = fold_of(&log);
    let name = folded.nodes[0].name.as_ref().unwrap();
    assert!(!name.both_changed);
    assert_eq!(name.current.value, "周五发 1.2 版");
    assert_eq!(
        name.history
            .iter()
            .map(|version| version.row.as_str())
            .collect::<Vec<_>>(),
        ["a1", "a2", "b1"]
    );
}

#[test]
fn the_limits_cut_by_scalars() {
    assert_eq!(limits::cut("一二三", 3), "一二三");
    assert_eq!(limits::cut("一二三四", 3), "一二…");
    // A combining accent is a scalar of its own.
    assert_eq!(limits::cut("e\u{301}e\u{301}", 3), "e\u{301}…");
}

fn cases_of(file: &str) -> Vec<Value> {
    let path = conformance().join(file);
    let file: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    file["cases"].as_array().unwrap().clone()
}

#[test]
fn every_fold_and_queue_case_is_the_same_in_any_order() {
    for (file, call) in [("fold.json", "nodes.fold"), ("queue.json", "nodes.queue")] {
        for case in cases_of(file) {
            if case["output"] == refused() {
                continue;
            }
            let rows = case["input"]["rows"].as_array().unwrap().clone();
            for turn in 0..rows.len() {
                let mut turned = rows.clone();
                turned.rotate_left(turn);
                turned.extend(rows.iter().rev().cloned());
                let mut input = case["input"].clone();
                input["rows"] = json!(turned);
                let got = run(call, input).unwrap();
                assert!(
                    same(&got, &case["output"]),
                    "{call} › {} › turn {turn}",
                    case["name"]
                );
            }
        }
    }
}

#[test]
fn what_a_run_writes_folds_clean_and_does_not_make_its_node_due_again() {
    let mut checked = 0;
    for case in cases_of("upkeep_read.json") {
        let Some(writes) = case["output"]["writes"].as_array() else {
            continue;
        };
        let given = &case["input"]["input"];
        let mut rows = given["rows"].as_array().unwrap().clone();
        let mut bodies = given["bodies"].clone();
        let local = case["input"]["sync"].is_object();
        for (n, write) in writes.iter().enumerate() {
            let id = write["id"].as_str().unwrap().to_string();
            let mut row = json!({
                "version": 1, "id": id, "origin": "dev_mac", "author": "her", "epoch": 1,
                "hlc": format!("{:015}-000000-dev_mac", 1_770_000_000_000_u64 + n as u64),
                "audience": given["audience"], "object": format!("node:{}", write["node"].as_str().unwrap()),
                "kind": write["kind"], "payload": { "ref": format!("body:{id}") },
                "replicate": if local { "local" } else { "shared" },
            });
            if !local {
                row["dseq"] = json!(1000 + n);
            }
            for name in ["to", "takes"] {
                if let Some(value) = write.get(name) {
                    row[name] = value.clone();
                }
            }
            rows.push(row);
            bodies[&id] = write["body"].clone();
        }
        let after = json!({ "rows": rows.clone(), "bodies": bodies.clone(), "ledger": [] });
        let folded = run("nodes.fold", after).unwrap();
        let wrote: Vec<&str> = writes
            .iter()
            .map(|write| write["id"].as_str().unwrap())
            .collect();
        assert!(
            folded["skipped"].as_array().is_none_or(|skipped| skipped
                .iter()
                .all(|one| !wrote.contains(&one["id"].as_str().unwrap()))),
            "{} › {}",
            case["name"],
            folded["skipped"]
        );
        let queued = run(
            "nodes.queue",
            json!({ "rows": rows, "bodies": bodies, "max": 200 }),
        )
        .unwrap();
        // Filing the inbox with no node kept leaves no mark: the nodes it
        // filed onto are due, as they should be.
        let Some(node) = given["node"].as_str() else {
            assert!(writes.iter().all(|write| write["kind"] != "node.upkept"));
            continue;
        };
        // An answer that could not be read sees nothing the first time:
        // the node is still due, to be asked once more.
        let first_failure = case["output"]["fallback"].is_string()
            && writes
                .iter()
                .any(|write| write["kind"] == "node.upkept" && write["body"]["seen"].is_null());
        assert_eq!(
            queued["due"]
                .as_array()
                .unwrap()
                .iter()
                .any(|due| due["node"] == node),
            first_failure,
            "{} › {}",
            case["name"],
            queued
        );
        checked += 1;
    }
    assert!(checked >= 20, "{checked}");
}
