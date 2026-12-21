//! One memory between the site and a Mac through the C entry point, as the
//! two hosts call it: each keeps what the calls answer and nothing else, so
//! what one writes comes to the other and back without another row.

use serde_json::{Value, json};

use super::{ffi, ok};
use crate::STATUS_BAD_INPUT;

pub(super) const TESTED: &[&str] = &[
    "memory.ends_compare",
    "memory.ends_seen",
    "memory.ends_take_in",
];

const T: i64 = 1_797_000_000_000;

/// What a host keeps of a `keep`, as it gives it the next time.
fn stored(kept: &Value, touched: i64) -> Value {
    let mut local = kept["memory"].clone();
    local["changedAt"] = json!(touched);
    local["speaker"] = kept["speaker"].clone();
    local["source"] = kept["source"].clone();
    local
}

fn rows_of(written: &Value, origin: &str, at: i64) -> Vec<Value> {
    written["rows"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(n, row)| {
            json!({
                "id": format!("{origin}-{at}-{n}"),
                "hlc": format!("{at:015}-{n:06}-{origin}"),
                "origin": origin,
                "dseq": n + 1,
                "kind": row["kind"],
                "body": row["payload"],
            })
        })
        .collect()
}

#[test]
fn a_memory_goes_from_the_site_to_a_mac_and_back() {
    // Written on the site.
    let site = json!({
        "text": "养了一只猫", "kind": "fact", "cues": ["猫"], "when": ["说起宠物时"],
        "evidence": "她说「养了一只猫」", "speaker": "partner", "source": "chat",
        "wordsAt": T, "changedAt": T + 5,
    });
    let asked = json!({"here": "site", "local": site, "createdAt": T, "now": T + 1000});
    assert_eq!(
        ok("memory.ends_compare", asked.clone()),
        json!({"do": "needRows"})
    );
    let mut asked = asked;
    asked["rows"] = json!([]);
    let written = ok("memory.ends_compare", asked);
    assert_eq!(written["do"], "write");
    assert_eq!(written["rows"][0]["payload"]["wordsAt"], json!(T));
    let mut rows = rows_of(&written, "site", T + 1000);

    // Taken in on the Mac, which has no word `chat` of its own.
    let kept = ok(
        "memory.ends_take_in",
        json!({"here": "dev_mac", "rows": rows, "follows": true, "sources": [], "now": T + 2000}),
    );
    assert_eq!(kept["do"], "keep");
    assert_eq!(kept["new"], json!(true));
    assert_eq!(kept["origin"], "site");
    let mac = stored(&kept, T + 2000);
    let quiet = json!({"here": "dev_mac", "local": mac, "state": kept["state"], "createdAt": T,
        "now": T + 3000});
    assert_eq!(ok("memory.ends_compare", quiet), json!({"do": "nothing"}));

    // Changed there, then said by the Mac.
    let mut mac = mac;
    mac["text"] = json!("养了两只猫");
    mac["wordsAt"] = json!(T + 4000);
    let written_there = ok(
        "memory.ends_compare",
        json!({"here": "dev_mac", "local": mac, "state": kept["state"], "rows": rows,
            "createdAt": T, "now": T + 5000}),
    );
    let payload = &written_there["rows"][0]["payload"];
    assert_eq!(payload["text"], "养了两只猫");
    // What her log has beside its words already is not said again.
    assert_eq!(payload.get("evidence"), None);
    rows.extend(rows_of(&written_there, "dev_mac", T + 5000));

    // Back on the site, retired there meanwhile and not said.
    let mut site = site;
    site["retired"] = json!({"at": T + 4500, "why": "faded"});
    let took = ok(
        "memory.ends_take_in",
        json!({"here": "site", "rows": rows, "local": site, "state": written["state"],
            "follows": false, "sources": ["chat"], "now": T + 6000}),
    );
    assert_eq!(took["wordsFrom"], "there");
    assert_eq!(took["wordsChanged"], json!(true));
    assert_eq!(took["memory"]["text"], "养了两只猫");
    assert_eq!(took["memory"]["evidence"], "她说「养了一只猫」");
    assert_eq!(took["memory"]["retired"]["why"], "faded");
    assert_eq!(took["speaker"], Value::Null, "the site's own stays");
    let scan: Vec<Value> = rows
        .iter()
        .map(|row| {
            json!({"id": row["id"], "origin": row["origin"], "kind": row["kind"], "bodied": true})
        })
        .collect();
    let seen = ok("memory.ends_seen", json!({"here": "site", "rows": scan}))["seen"].clone();
    assert_eq!(
        took["state"]["mark"].as_str().unwrap().split('|').nth(1),
        seen.as_str()
    );
    // Its retire is what is left to say.
    let mut site = stored(&took, T + 6000);
    site["speaker"] = json!("partner");
    site["source"] = json!("chat");
    let last = ok(
        "memory.ends_compare",
        json!({"here": "site", "local": site, "state": took["state"], "createdAt": T,
            "now": T + 7000}),
    );
    assert_eq!(
        last["rows"],
        json!([{"kind": "memory.retire", "payload": {"at": T + 4500, "why": "faded"}}])
    );
}

#[test]
fn what_does_not_fit_is_refused_without_a_word_of_it() {
    let rows = json!([{"id": "w1", "hlc": "秘密的钟", "origin": "dev_mac", "kind": "memory.write",
        "body": {"text": "秘密的话"}}]);
    let base = json!({"here": "site", "rows": rows, "follows": true, "sources": [], "now": T});
    let mut wrong = base.clone();
    wrong["now"] = json!("秘密的时刻");
    for (call, input) in [
        ("memory.ends_take_in", base),
        ("memory.ends_take_in", wrong),
        (
            "memory.ends_compare",
            json!({"here": "site", "local": "秘密", "createdAt": T, "now": T}),
        ),
        ("memory.ends_seen", json!({"here": "site", "rows": "秘密"})),
    ] {
        let (status, out) = ffi(call, &input);
        assert_eq!(status, STATUS_BAD_INPUT, "{call}");
        assert!(!out.to_string().contains("秘密"), "{call}: {out}");
    }
}
