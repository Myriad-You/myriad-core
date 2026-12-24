//! Scrolling back and the cosine through the C entry point and straight
//! from the crates: the same strings, the same bits.

use base64::Engine as _;
use myriad_agent_rules::memory::rank;
use myriad_merope::remembering::{self, Who};
use serde_json::{Value, json};

use super::{STATUS_OK, bits, ffi, ok};

pub(super) const TESTED: &[&str] = &[
    "memory.cosine",
    "remembering.about_her",
    "remembering.excerpt",
    "remembering.looked_back_section",
    "remembering.overlap",
    "remembering.pieces",
    "remembering.reaches_back",
];

const TEXTS: &[&str] = &[
    "",
    "上次恐龙绘本\n蛇颈龙是蓝色的",
    "How are you before last time?",
    "é résumé мир Ελληνικά 東京かな123",
    "alpha\n\n beta gamma\r\ndelta\n target fern\nmore\nextra\nlast",
    "hello\n[[wear:舞台装]]\n[确认:不可回看]\n[[music:play]]\n[[sticker:2]]",
    "Here are some jobs:\n1. Tutor\n2. Writer\n3. Pet sitter\n4. Consultant\n5. Bookkeeper\n6. Receptionist\n7. Transcriptionist\n8. Tester\n9. Coach\n10. Seller",
    "你最近在听什么歌，还记得上周说的那首吗",
    "İSTANBUL ΟΔΟΣ ﬁn STRASSE",
];

const QUERIES: &[&str] = &[
    "",
    "恐龙绘本 蛇颈龙",
    "last time",
    "résumé 東京",
    "target fern",
    "7th job in the list transcriptionist",
];

#[test]
fn pieces_and_overlap_are_the_crates_own() {
    for text in TEXTS {
        let mut want: Vec<String> = remembering::pieces(text).into_iter().collect();
        want.sort();
        assert_eq!(
            ok("remembering.pieces", json!({ "text": text })),
            json!({ "pieces": want })
        );
        assert_eq!(
            ok("remembering.reaches_back", json!({ "message": text })),
            json!({ "reachesBack": remembering::reaches_back(text) })
        );
        assert_eq!(
            ok("remembering.about_her", json!({ "message": text })),
            json!({ "aboutHer": remembering::about_her(text) })
        );
    }
    for query in QUERIES {
        let want: Vec<usize> = TEXTS
            .iter()
            .map(|text| remembering::overlap(query, text))
            .collect();
        assert_eq!(
            ok(
                "remembering.overlap",
                json!({ "query": query, "texts": TEXTS })
            ),
            json!({ "overlap": want })
        );
    }
    assert_eq!(
        ok("remembering.overlap", json!({ "query": "x", "texts": [] })),
        json!({ "overlap": [] })
    );
    // Both hold, and neither, on words the lists name.
    assert_eq!(
        ok(
            "remembering.reaches_back",
            json!({ "message": "上次那个汤底是什么" })
        )["reachesBack"],
        true
    );
    assert_eq!(
        ok(
            "remembering.about_her",
            json!({ "message": "你最近怎么样" })
        )["aboutHer"],
        true
    );
    assert_eq!(
        ok("remembering.reaches_back", json!({ "message": "你好呀" }))["reachesBack"],
        false
    );
}

#[test]
fn the_excerpt_is_the_crates_own() {
    for text in TEXTS {
        for query in QUERIES {
            for max_chars in [0, 1, 8, 12, 40, 200, 600] {
                assert_eq!(
                    ok(
                        "remembering.excerpt",
                        json!({ "message": text, "query": query, "maxChars": max_chars })
                    ),
                    json!({ "text": remembering::excerpt(text, query, max_chars) }),
                    "{text:?} {query:?} {max_chars}"
                );
            }
        }
    }
    let (status, _) = ffi(
        "remembering.excerpt",
        &json!({ "message": "a", "query": "a", "maxChars": -1 }),
    );
    assert_ne!(status, STATUS_OK);
}

#[test]
fn what_she_found_scrolling_back_is_the_crates_section() {
    let found = [
        (
            "2023-05-21".to_string(),
            Who::You,
            "7. Transcriptionist".to_string(),
        ),
        (
            "2026-09-25".to_string(),
            Who::They,
            "阿明：是星轨吗".to_string(),
        ),
        (
            "2026-09-26".to_string(),
            Who::TheDay,
            "聊了搬家和猫".to_string(),
        ),
    ];
    let sent: Vec<Value> = found
        .iter()
        .map(|(date, who, text)| {
            let who = match who {
                Who::You => "you",
                Who::They => "they",
                Who::TheDay => "day",
            };
            json!({ "date": date, "who": who, "text": text })
        })
        .collect();
    for upto in 0..=found.len() {
        assert_eq!(
            ok(
                "remembering.looked_back_section",
                json!({ "found": sent[..upto], "group": false })
            ),
            json!({ "text": remembering::looked_back_section(&found[..upto]) })
        );
        assert_eq!(
            ok(
                "remembering.looked_back_section",
                json!({ "found": sent[..upto], "group": true })
            ),
            json!({ "text": remembering::looked_back_in_group_section(&found[..upto]) })
        );
    }
    let (status, _) = ffi(
        "remembering.looked_back_section",
        &json!({ "found": [{ "date": "d", "who": "someone", "text": "t" }], "group": false }),
    );
    assert_ne!(status, STATUS_OK);
}

fn encoded(vector: &[f32]) -> String {
    let bytes: Vec<u8> = vector
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

#[test]
fn the_cosine_is_the_crates_own_bit_for_bit() {
    let vectors: Vec<Vec<f32>> = vec![
        vec![1.0, 0.0, 0.0],
        vec![0.1, 0.2, 0.3],
        vec![-0.7, 0.33333334, 1.0e-20],
        vec![3.4e38, -3.4e38, 1.0],
        vec![0.0, 0.0, 0.0],
        vec![1.0, 2.0],
        vec![],
        (0..1024)
            .map(|i| ((i * 37 % 101) as f32 - 50.0) / 97.0)
            .collect(),
        (0..1024)
            .map(|i| ((i * 53 % 89) as f32 - 44.0) / 61.0)
            .collect(),
    ];
    for left in &vectors {
        let got = ok(
            "memory.cosine",
            json!({
                "left": encoded(left),
                "right": vectors.iter().map(|right| encoded(right)).collect::<Vec<_>>(),
            }),
        );
        let got = got["cosine"].as_array().unwrap();
        assert_eq!(got.len(), vectors.len());
        for (got, right) in got.iter().zip(&vectors) {
            assert_eq!(bits(got), rank::cosine(left, right).to_bits());
        }
    }
    // A number that is none compares with nothing: 0, as two that cannot
    // be compared.
    let got = ok(
        "memory.cosine",
        json!({
            "left": encoded(&[1.0, 2.0]),
            "right": [encoded(&[f32::NAN, 1.0]), encoded(&[f32::INFINITY, 1.0]), encoded(&[2.0, 4.0])],
        }),
    );
    assert_eq!(bits(&got["cosine"][0]), 0.0f64.to_bits());
    assert_eq!(bits(&got["cosine"][1]), 0.0f64.to_bits());
    assert_eq!(
        bits(&got["cosine"][2]),
        rank::cosine(&[1.0, 2.0], &[2.0, 4.0]).to_bits()
    );
    assert_eq!(
        ok("memory.cosine", json!({ "left": "", "right": [] })),
        json!({ "cosine": [] })
    );
    for bad in [
        json!({ "left": "AAA=", "right": [] }),
        json!({ "left": "not base64!", "right": [] }),
        json!({ "left": encoded(&[1.0]), "right": ["AAAAAAA="] }),
    ] {
        let (status, _) = ffi("memory.cosine", &bad);
        assert_ne!(status, STATUS_OK, "{bad}");
    }
}

/// Their words go into these calls: a failure names a field at most, never
/// a value it was given (`quiet_input`, as `memory.record_check` does).
#[test]
fn a_bad_input_names_no_value_it_was_given() {
    use crate::STATUS_BAD_INPUT;
    for (call, bad) in [
        ("remembering.pieces", json!({ "text": 41_234 })),
        (
            "remembering.overlap",
            json!({ "query": "x", "texts": [41_234] }),
        ),
        (
            "remembering.excerpt",
            json!({ "message": 41_234, "query": "x", "maxChars": 10 }),
        ),
        (
            "remembering.looked_back_section",
            json!({ "found": [{ "date": 41_234 }], "group": false }),
        ),
        ("remembering.reaches_back", json!({ "message": 41_234 })),
        ("remembering.about_her", json!({ "message": 41_234 })),
        ("remembering.read", json!({ "output": 41_234 })),
        ("remembering.share", json!({ "first": 41_234 })),
        ("recall.gather", json!({ "first": { "named": [41_234] } })),
        ("memory.cosine", json!({ "one": 41_234 })),
    ] {
        let (status, out) = ffi(call, &bad);
        assert_eq!(status, STATUS_BAD_INPUT, "{call}: {out}");
        let message = out["error"]["message"].as_str().unwrap_or("");
        assert!(!message.contains("41234"), "{call}: {message}");
    }
}
