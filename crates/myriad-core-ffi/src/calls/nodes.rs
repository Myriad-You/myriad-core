//! Her nodes (`myriad_nodes`): a node's id and key, a row's body and its
//! one byte form, the fold, the limits both hosts cut to, the pure half of
//! placing a talk and of her upkeep, the upkeep queue, where a fact she
//! keeps goes and the rows that put it there, picking nodes for recall,
//! the three trust tiers, and her intents (the gate, when they are due,
//! the recheck before one runs, the judgment's request and reading). The
//! rules are the crate's; these calls only carry them across. Inputs hold
//! her words, so a refusal names a field, never a value.

use myriad_nodes::{
    Body, NodeError, entries, fold as fold_rows, hang as hanging, home, intents, limits as node_limits, listing,
    place, queue as due, recall, resting_on as resting, stands, trust, upkeep, wire,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::quiet_input;
use crate::Failure;

fn refused(error: NodeError) -> Failure {
    Failure::BadInput(error.to_string())
}

fn answer(value: &impl Serialize) -> Result<Value, Failure> {
    serde_json::to_value(value).map_err(|_| Failure::BadInput("answer does not serialize".into()))
}

/// `{kind, body}` → `{body, canonical, digest}`: one row's body, checked.
pub(super) fn body(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        kind: String,
        body: Value,
    }
    let In { kind, body } = quiet_input(raw)?;
    let body = Body::read(&kind, &body).map_err(refused)?;
    let canonical = String::from_utf8(body.canonical_bytes())
        .map_err(|_| Failure::BadInput("canonical bytes are UTF-8".into()))?;
    Ok(json!({ "body": body.to_value(), "canonical": canonical, "digest": body.digest() }))
}

/// `{audience, key}` → `{id}`.
pub(super) fn node_id(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        audience: String,
        key: String,
    }
    let In { audience, key } = quiet_input(raw)?;
    Ok(json!({ "id": myriad_nodes::node_id(&audience, &key).map_err(refused)? }))
}

/// `{remote}` → `{key}`.
pub(super) fn repo_key(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {
        remote: String,
    }
    let In { remote } = quiet_input(raw)?;
    Ok(json!({ "key": myriad_nodes::repo_key(&remote).map_err(refused)? }))
}

/// `{}` → every limit.
pub(super) fn limits(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {}
    let In {} = quiet_input(raw)?;
    answer(&node_limits::limits())
}

/// `{rows, bodies?, ledger}` → the nodes folded; the ledger is required.
/// `reached` is what this side's forgets reach through merges and splits,
/// for local cleanup only: a host writes only the forget the partner made,
/// never a row for these.
pub(super) fn fold(raw: &[u8]) -> Result<Value, Failure> {
    answer(&fold_rows(quiet_input(raw)?).map_err(refused)?)
}

/// `{audience, node, rows, bodies?, ledger, forget?}` → `{takes}`: the
/// rows of other nodes this side's fold places in the node the partner
/// takes back from sync, one sorted list per `retract` row to write (at
/// least one). A retract reaches its node's own rows and what it lists,
/// never through a merge or a split. With `forget`, the lists for a
/// `forget` row a home writes: only the rows it keeps that its fold shows
/// in the node, which a forget takes only when it lists them.
pub(super) fn retract(raw: &[u8]) -> Result<Value, Failure> {
    answer(&fold_rows::retract_lists(quiet_input(raw)?).map_err(refused)?)
}

/// `{kind: intent | open | standing, node, item}` → `{id}`: the id `item`
/// on the node of id `node` goes on under (`m…`) when that node goes into
/// another, as her upkeep writes it. Carried on again, it is made from that
/// id on the node it is on then.
pub(super) fn carried_id(raw: &[u8]) -> Result<Value, Failure> {
    answer(&upkeep::carried(quiet_input(raw)?).map_err(refused)?)
}

/// `{rows, bodies?, ledger, gone?, messages?, memories?, loose?}` →
/// `{intents}`: the `node.intent` rows that go with what is being
/// forgotten, each by a forget of its own. `gone` is the spans and entries
/// by row id (or a Mac's slot); the rest by id. A version rests on one it
/// names, or whose words it carries on. An intent a version of which stands
/// so goes whole; else only its older versions that do, with any that would
/// stand again. The partner's goes by a message or a memory only.
pub(super) fn resting_on(raw: &[u8]) -> Result<Value, Failure> {
    answer(&resting::resting_on(quiet_input(raw)?).map_err(refused)?)
}

/// `{row: {id, source, speaker, content, evidence?}, audience, person?,
/// before?: {id, source, reason?}, zone}` → `{home}`: where a memory row
/// goes on her nodes by its source, or null: `{key, named: person | group |
/// her, text}` and what it is there, `as`: `entry` (`saidBy`), `span`
/// (`saidBy`, `day?`, `from?`, `to?`), `view` (`view`) or `open`
/// (`follows?`, `closed`). `person` is the id of the one it is about as
/// their node in that audience is keyed, `before` the row it took the place
/// of, `evidence` as it is kept (read when it is JSON). The text comes back
/// whole: a host scans it for secrets and cuts it.
pub(super) fn hang(raw: &[u8]) -> Result<Value, Failure> {
    answer(&hanging::hang(quiet_input(raw)?).map_err(refused)?)
}

/// `{items: [{id, because?}], follows?, memory}` → `{item}`: the item on
/// the node the sore spot of the row `memory` is kept on, `follows` being
/// `nodes.hang`'s. `because` is what every version of an item rests on.
pub(super) fn sore_item(raw: &[u8]) -> Result<Value, Failure> {
    answer(&hanging::sore_item_call(quiet_input(raw)?).map_err(refused)?)
}

/// `{item, because}` → `{memories}`: the memories an item closed on her
/// node lets go of, sorted; none unless it is a sore spot's own.
pub(super) fn sore_closed(raw: &[u8]) -> Result<Value, Failure> {
    answer(&hanging::sore_closed_call(&quiet_input(raw)?))
}

/// `{source: thread | want, content, evidence?}` → `{text, due?}`: what the
/// row says as her intent, cut as every intent is, and when it is due;
/// `text` is null when it says nothing.
pub(super) fn row_intent(raw: &[u8]) -> Result<Value, Failure> {
    answer(&hanging::row_intent_call(&quiet_input(raw)?))
}

/// `{source: thread | want, reason?}` → `{status}`: how the intent of a row
/// ended when the row is retired as `reason`.
pub(super) fn row_intent_status(raw: &[u8]) -> Result<Value, Failure> {
    answer(&hanging::row_intent_status_call(&quiet_input(raw)?))
}

/// `{audience, rows, bodies?, ledger, holder, elsewhere?}` → a home page
/// (`{audience, rows, payloads, withheld?}`): every row of a node this side
/// keeps, whole, for the export file's home part. A body goes as it would
/// on the wire, but one kept on its device goes too; one that may not go
/// goes as its row alone (`withheld`), and is stored with its body missing
/// where the page is taken. Only a computer of the partner's.
pub(super) fn home_send(raw: &[u8]) -> Result<Value, Failure> {
    answer(&home::send(quiet_input(raw)?).map_err(refused)?)
}

/// `{ledger, origin}` → `{retract}`: the nodes this side is a home of and
/// has written no retract of; it writes one for each, with no list.
pub(super) fn home_owed(raw: &[u8]) -> Result<Value, Failure> {
    answer(&home::home_owed(quiet_input(raw)?).map_err(refused)?)
}

/// `{page, holder, peer, ledger, held?, origin?}` → `{rows, bodies?,
/// filled?, withheld?, ledger, retract?}`: a home page taken onto this
/// computer (`peer` the file header's id, `local-owner` without one),
/// which becomes the home (`retract`: [`home::owed`]);
/// the rows are stored as its own, before the file's log pages, and each
/// stub of `held` the page holds whole is `filled`. Each body is checked as
/// one from the wire; one that fails is `withheld`. Only a computer of the
/// partner's.
pub(super) fn home_take(raw: &[u8]) -> Result<Value, Failure> {
    answer(&home::take(quiet_input(raw)?).map_err(refused)?)
}

/// `{audience, rows, bodies?, theirs?, ask?, holder, here, ledger, peerAbi,
/// elsewhere?}` → `{batches, notHeld?, tooOld?, heldBack?}`: what to send
/// another host core of one audience; a forgotten or retracted node goes as
/// stubs only. `here` is the id this side goes by: a host core under another id
/// is refused. `peerAbi` is the other side's ABI (8 when its hello listed
/// `log8`, 7 when `log7`, 6 when `log6`, 5 when `log5`, 4 when `log4`, 3 when
/// `log3`, 2 when `log2`, else 1): rows it cannot read are not sent to it
/// (`tooOld`).
/// `heldBack` lists rows that went as stubs or were left out, a host's fault.
pub(super) fn wire_send(raw: &[u8]) -> Result<Value, Failure> {
    answer(&wire::send(quiet_input(raw)?).map_err(refused)?)
}

/// `{batch, holder, peer, now, known?, members?, ledger?, epochs?, held?,
/// elsewhere?, people?}` (`peer` the id the sender goes by: one under
/// another id is refused) → what `log.admit` answers, with `bodies?`,
/// `withheld?`, `ask?` and `elsewhere?`. The ledger is required when the
/// batch holds a retract; names come from the rows' envelopes.
pub(super) fn wire_take(raw: &[u8]) -> Result<Value, Failure> {
    answer(&wire::take(quiet_input(raw)?).map_err(refused)?)
}

pub(super) fn place_input(raw: &[u8]) -> Result<Value, Failure> {
    answer(&place::prepare(quiet_input(raw)?).map_err(refused)?)
}

pub(super) fn place_read(raw: &[u8]) -> Result<Value, Failure> {
    answer(&place::read(quiet_input(raw)?).map_err(refused)?)
}

/// `{rows, bodies?, max}` → `{due, more?}`: which nodes her upkeep takes
/// next, and why.
pub(super) fn queue(raw: &[u8]) -> Result<Value, Failure> {
    answer(&due::queue(quiet_input(raw)?).map_err(refused)?)
}

pub(super) fn upkeep_input(raw: &[u8]) -> Result<Value, Failure> {
    answer(&upkeep::prepare(quiet_input(raw)?).map_err(refused)?)
}

pub(super) fn upkeep_read(raw: &[u8]) -> Result<Value, Failure> {
    answer(&upkeep::read(quiet_input(raw)?).map_err(refused)?)
}

/// `{topics?: [{id, name, aliases?, holds?}], facts: [{id, text}]}` →
/// `{system, schema, input, offered, taken}`: sorting facts under topics.
pub(super) fn sort_input(raw: &[u8]) -> Result<Value, Failure> {
    answer(&entries::sort_prepare(quiet_input(raw)?).map_err(refused)?)
}

/// `{output, offered?, facts, known?}` → `{facts: [{fact, to, …}]}`.
pub(super) fn sort_read(raw: &[u8]) -> Result<Value, Failure> {
    answer(&entries::sort_read(quiet_input(raw)?).map_err(refused)?)
}

/// `{value?, offered?, known?}` → `{to, …}`: where one fact of the
/// settling answer goes.
pub(super) fn under_read(raw: &[u8]) -> Result<Value, Failure> {
    answer(&entries::under_read(quiet_input(raw)?).map_err(refused)?)
}

/// `{audience, sync?, start?|key?, facts?}` → `{node, key, rows: [{id,
/// kind, body}]}`.
pub(super) fn fact_rows(raw: &[u8]) -> Result<Value, Failure> {
    answer(&entries::fact_rows(quiet_input(raw)?).map_err(refused)?)
}

/// `{audience, device, session, repoKnown?, repoSync?, task?, sync?}` →
/// `{repo, repoKey, task, taskKey, rows: [{node, id, kind, body}]}`: what
/// one change of a coding-agent session (`now.session`) puts on her nodes,
/// by rules. Each row's envelope replicate follows its own body's sync.
pub(super) fn session_rows(raw: &[u8]) -> Result<Value, Failure> {
    answer(&myriad_nodes::sessions::session_rows(quiet_input(raw)?).map_err(refused)?)
}

/// `{frame, linkedAt, at}` → `{route: look|kept, late, waitsOnOwner}`: what
/// becomes of one `now.session` as it came (`sessions.look`).
pub(super) fn look_route(raw: &[u8]) -> Result<Value, Failure> {
    answer(&myriad_nodes::session_look::route_call(quiet_input(raw)?).map_err(refused)?)
}

/// `{firstAt, lastAt}` → `{at}`: when what came together is looked at.
pub(super) fn look_due(raw: &[u8]) -> Result<Value, Failure> {
    Ok(myriad_nodes::session_look::due_call(quiet_input(raw)?))
}

/// `{changes: [{told: {device, session}, memories?, before?}], others?,
/// said?, at, soul?}` → `{material, waits, decides, failed, system, prompt,
/// again, schema}`:
/// her one look at what came together, to ask of the model.
pub(super) fn look_input(raw: &[u8]) -> Result<Value, Failure> {
    answer(&myriad_nodes::session_look::look_input(quiet_input(raw)?).map_err(refused)?)
}

/// `{material, waits, decides?, failed?, raw}` → `{status:
/// good|bad_grounds|unreadable|hollow,
/// judgments: [{verdict, about, suggestion, because, missing, ownerMustSay,
/// hasCard, card, evidence} | null], line: {change, text, because} | null}`:
/// her answer read and held to itself.
pub(super) fn look_read(raw: &[u8]) -> Result<Value, Failure> {
    answer(&myriad_nodes::session_look::look_read(quiet_input(raw)?).map_err(refused)?)
}

/// `{scene, kind, subject}` → `{id}`: the card of that scene and kind
/// about the node `subject`, the same on every side.
pub(super) fn card_id(raw: &[u8]) -> Result<Value, Failure> {
    answer(&myriad_nodes::cards::card_id_call(quiet_input(raw)?).map_err(refused)?)
}

/// `{card}` → `{card}`: a card read and checked before a side writes it
/// (its words, ids, bounds, grounds, and what the wire would withhold).
pub(super) fn card_check(raw: &[u8]) -> Result<Value, Failure> {
    answer(&myriad_nodes::cards::check_call(quiet_input(raw)?).map_err(refused)?)
}

/// `{task, told, judgment, material, change, at, language}` → `{card}`: the card her
/// judgment of one change of her look puts before the owner (`decide` or
/// `nod`); a change that needs nothing of them is `bad_input`. What the
/// program says on it is in `language` (the owner's).
pub(super) fn look_card(raw: &[u8]) -> Result<Value, Failure> {
    let card = myriad_nodes::look_cards::decision(quiet_input(raw)?).map_err(refused)?;
    Ok(json!({ "card": card }))
}

/// `{task, told, at, language}` → `{card}`: the card of where a session came to when
/// it finished or failed; `card` is null otherwise.
pub(super) fn look_status(raw: &[u8]) -> Result<Value, Failure> {
    let card = myriad_nodes::look_cards::status(quiet_input(raw)?).map_err(refused)?;
    Ok(json!({ "card": card }))
}

/// `{audience, key, name, text, base?, sync, told?, since, at, language}` →
/// `{node, row, card}`: her line on a repository (`nodes.look_read`'s
/// `repos`) as a `node.standing` row of hers on its node, and the
/// repository's `progress` card, the day's counts its facts.
pub(super) fn look_progress(raw: &[u8]) -> Result<Value, Failure> {
    answer(&myriad_nodes::look_progress::progress(quiet_input(raw)?).map_err(refused)?)
}

/// `{card, told, at, language}` → `{card}`: a card's next version once its session
/// went on without the owner's answer on it: nothing left to answer.
pub(super) fn look_settled(raw: &[u8]) -> Result<Value, Failure> {
    let card = myriad_nodes::look_cards::settled(quiet_input(raw)?).map_err(refused)?;
    Ok(json!({ "card": card }))
}

/// `{rows, bodies}` → `{cards: [{card, version, answered?, waiting}]}`:
/// every card as it stands now, latest first.
pub(super) fn cards_fold(raw: &[u8]) -> Result<Value, Failure> {
    answer(&myriad_nodes::cards::fold(quiet_input(raw)?).map_err(refused)?)
}

/// `{kind, node, source, revision?}` → `{id}`.
pub(super) fn row_id(raw: &[u8]) -> Result<Value, Failure> {
    answer(&entries::row_id(quiet_input(raw)?).map_err(refused)?)
}

/// `{ranked, nodes, aboutThem?, her?, query?, today?, thorough?, resident?,
/// aboutThemStanding?, budget?}` → `{picked?, aboutThem?, loose?, together?}`.
pub(super) fn pick(raw: &[u8]) -> Result<Value, Failure> {
    answer(&recall::pick(quiet_input(raw)?).map_err(refused)?)
}

/// `{item}` → `{happened?, state?, open?}`: when one fact of the settling
/// answer happened and where it stands; what does not read is left out.
pub(super) fn standing_read(raw: &[u8]) -> Result<Value, Failure> {
    answer(&entries::standing_read(quiet_input(raw)?))
}

/// `{fact, known?, nodes?}` → `{skip?, system, schema, input}`: what to ask
/// of one fact she just kept about how their life stands now (「现在」).
pub(super) fn stands_step_input(raw: &[u8]) -> Result<Value, Failure> {
    answer(&stands::step_prepare(quiet_input(raw)?).map_err(refused)?)
}

/// `{output, sync, fact, known?, nodes?}` → `{rows, left, setAside,
/// unreadable?}`: the rows of hers the answer comes to, and each item left
/// as another person's (ids and keys only).
pub(super) fn stands_step_read(raw: &[u8]) -> Result<Value, Failure> {
    answer(&stands::step_read(quiet_input(raw)?).map_err(refused)?)
}

/// `{facts, known?, nodes?}` → `{skip?, system, schema, input}`: stretch-batched
/// standing step over placed facts in one call.
pub(super) fn stands_step_batch_input(raw: &[u8]) -> Result<Value, Failure> {
    answer(&stands::step_batch_prepare(quiet_input(raw)?).map_err(refused)?)
}

/// `{output, sync, facts, known?, nodes?}` → `{rows, left, setAside,
/// unreadable?, stillSo?}`: reads a stretch-batched standing answer keeping
/// strict per-fact `because` refs.
pub(super) fn stands_step_batch_read(raw: &[u8]) -> Result<Value, Failure> {
    answer(&stands::step_batch_read(quiet_input(raw)?).map_err(refused)?)
}

/// `{nodes: [{node, standing?: [{author, item?}]}]}` → `{due, nodes}`:
/// which of the nodes a stretch's facts are put on to build 「现在」 on
/// from what she knew, before those facts are read.
pub(super) fn stands_build_due(raw: &[u8]) -> Result<Value, Failure> {
    let input: stands::BuildDueInput = quiet_input(raw)?;
    answer(&stands::build_due(&input))
}

/// `{node, held?, learned?}` → `{skip?, system, schema, input}`.
pub(super) fn stands_build_input(raw: &[u8]) -> Result<Value, Failure> {
    answer(&stands::build_prepare(quiet_input(raw)?).map_err(refused)?)
}

/// `{output, sync, node, held?, learned?}` → `{rows, left, setAside,
/// unreadable?}`.
pub(super) fn stands_build_read(raw: &[u8]) -> Result<Value, Failure> {
    answer(&stands::build_read(quiet_input(raw)?).map_err(refused)?)
}

/// `{range, now, zone}` → `{today, from?, to?}`: the days of the stretch
/// of time the recall judgment named.
pub(super) fn range_dates(raw: &[u8]) -> Result<Value, Failure> {
    answer(&listing::range_dates(quiet_input(raw)?).map_err(refused)?)
}

/// `{nodes, zone, from?, to?, open?, limit?}` → `{items, looked, of,
/// outside, otherState, section?}`: all of a kind, listed once each.
pub(super) fn list(raw: &[u8]) -> Result<Value, Failure> {
    answer(&listing::list(quiet_input(raw)?).map_err(refused)?)
}

/// `{}` → `{thirdParty}`: the words for where a memory came from that are
/// no one's word to her (`myriad_nodes::tags::THIRD_PARTY_SOURCES`). An end
/// taking in a memory another end wrote keeps these as they are.
pub(super) fn sources(raw: &[u8]) -> Result<Value, Failure> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct In {}
    let In {} = quiet_input(raw)?;
    Ok(json!({ "thirdParty": myriad_nodes::tags::THIRD_PARTY_SOURCES }))
}

/// `{items: [{saidBy, provenance?, aboutPartner?}]}` → `{tiers}`: each
/// piece's tier (`seen`, `heard`, `counts`; `null`: void, the person
/// denied it), from who said it and where it came from, never from its
/// words. `partner` is the one person of the private audience.
pub(super) fn trust_tier(raw: &[u8]) -> Result<Value, Failure> {
    answer(&trust::tiers(quiet_input(raw)?))
}

/// `{private, items: [{saidBy, audience, provenance?}]}` → `{usable}`:
/// whether each piece (said in `audience`) may be used in the private talk
/// of `private` (`personal:<one>`) at all.
pub(super) fn usable_in_private(raw: &[u8]) -> Result<Value, Failure> {
    answer(&trust::usable(quiet_input(raw)?).map_err(refused)?)
}

/// `{because, known?, heard?}` → `{mayChange, verdict}`: whether a view
/// resting on `because` may change (everything it rests on counts), and
/// what it may be written as (`view`, `heard_only`, `refused`).
pub(super) fn view_may_change(raw: &[u8]) -> Result<Value, Failure> {
    answer(&trust::view_answer(quiet_input(raw)?))
}

/// `{origin, action?, because, message?, trigger?, known?}` →
/// `{admitted, action?, why?}`: the one gate an intent passes.
pub(super) fn intent_admit(raw: &[u8]) -> Result<Value, Failure> {
    answer(&intents::admit(quiet_input(raw)?).map_err(refused)?)
}

/// `{origin?, action?, instruction?, now}` → `{verdict, why?}`: whether a
/// due intent runs now or her hand goes up instead.
pub(super) fn intent_check(raw: &[u8]) -> Result<Value, Failure> {
    answer(&intents::check(quiet_input(raw)?))
}

/// `{rows, bodies?, ledger, now}` → `{due, next?}`: the waiting intents due
/// at `now`, and when the next time trigger comes.
pub(super) fn intents_due(raw: &[u8]) -> Result<Value, Failure> {
    answer(&intents::due(quiet_input(raw)?).map_err(refused)?)
}

/// `{soul, said, before?, notes?, waiting?, now, zone}` → `{operation,
/// system, schema, input, notes, waiting}`: the judgment's request.
pub(super) fn intent_judge_input(raw: &[u8]) -> Result<Value, Failure> {
    answer(&intents::prepare(quiet_input(raw)?).map_err(refused)?)
}

/// `{output, notes?, waiting?, now, zone}` → `{takes, drops, unreadable?}`.
pub(super) fn intent_judge_read(raw: &[u8]) -> Result<Value, Failure> {
    answer(&intents::read(quiet_input(raw)?).map_err(refused)?)
}
