use serde_json::{Value, json};

use super::*;

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

fn site() -> Sync {
    Sync::Local("site".into())
}

/// A plan is due on a day still to come: it stands since the day she was
/// told, not since then. A day already past, or a month she was told in,
/// is when it happened.
#[test]
fn since_is_not_a_day_still_to_come() {
    let told = Some("2026-11-13");
    for (happened, since) in [
        // A plan for tomorrow, the month after, the year after.
        (Some("2026-11-14"), Some("2026-11-13")),
        (Some("2026-12"), Some("2026-11-13")),
        (Some("2027"), Some("2026-11-13")),
        // In the past, on the day, in the month or the year she was told.
        (Some("2026-10-03"), Some("2026-10-03")),
        (Some("2026-11-13"), Some("2026-11-13")),
        (Some("2026-11"), Some("2026-11")),
        (Some("2026"), Some("2026")),
        // None, or none that reads.
        (None, Some("2026-11-13")),
        (Some("下个月"), Some("2026-11-13")),
    ] {
        assert_eq!(since_of(happened, told), since, "{happened:?}");
    }
    // Not told when: a day still to come cannot be told apart, so it is kept.
    assert_eq!(since_of(Some("2026-11-14"), None), Some("2026-11-14"));
    assert_eq!(since_of(None, None), None);
}

#[test]
fn a_fact_on_a_node_of_its_own_still_reaches_the_node_it_changes() {
    // 「新工作」 is the fact's own node; what it brought to mind is on 「工作」.
    let nodes = nodes_it_may_change(
        &names(&["新工作"]),
        &[names(&["工作", "加班"]), names(&[]), names(&["工作"])],
    );
    assert_eq!(nodes, names(&["新工作", "工作", "加班"]));
    assert!(nodes_it_may_change(&[], &[]).is_empty());
}

#[test]
fn what_a_fact_starts_stands_where_it_was_asked_when_it_may() {
    let own = names(&["公司食堂"]);
    let may = names(&["公司食堂", "饮食口味"]);
    assert_eq!(where_it_starts("饮食口味", &may, &own), Some("饮食口味"));
    assert_eq!(where_it_starts("习惯", &may, &own), Some("公司食堂"));
    assert_eq!(where_it_starts("习惯", &may, &[]), None);
}

#[test]
fn whose_life_an_item_is_reads_back_from_its_id() {
    let them = item_id("them", "n1", "m1", 0);
    assert!(them.starts_with("them-") && them.len() == 15);
    assert_eq!(whose_of(&them), Some(("them".into(), "them".into())));
    let key = whose_key("苏禾").unwrap();
    let hers = item_id(&key, "n1", "m1", 1);
    assert_eq!(whose_of(&hers), Some((key, "苏禾".into())));
    let long = item_id(&whose_key("一二三四五六七八九十").unwrap(), "n", "m", 0);
    assert!(long.len() <= 64);
    assert_eq!(whose_of(&long).unwrap().1, "一二三四五六七八");
    assert_eq!(whose_key("Them"), Some("them".into()));
    // Them, said with whom: still theirs; a name that begins so is a name.
    assert_eq!(whose_key("them，与朋友"), Some("them".into()));
    assert_eq!(whose_key("them and Mei"), Some("them".into()));
    assert_eq!(whose_key("them（和妈妈）"), Some("them".into()));
    assert_ne!(whose_key("Themis"), Some("them".into()));
    assert_ne!(whose_key("them们"), Some("them".into()));
    assert_ne!(whose_key("them's mom"), Some("them".into()));
    assert_ne!(whose_key("them’s 妈妈"), Some("them".into()));
    // Written full width, the same.
    assert_eq!(whose_key("ｔｈｅｍ"), Some("them".into()));
    assert_eq!(whose_key("ＴＨＥＭ，与朋友"), Some("them".into()));
    assert_eq!(whose_key("ｔｈｅｍ（和妈妈）"), Some("them".into()));
    assert_ne!(whose_key("ｔｈｅｍｉｓ"), Some("them".into()));
    assert_ne!(whose_key("ｔｈｅｍ＇ｓ mom"), Some("them".into()));
    assert_eq!(whose_key("  "), None);
    // A rule's item is not one of hers.
    assert_eq!(whose_of("now"), None);
    assert_eq!(whose_of("p-zz"), None);
    assert!(is_day("2026") && is_day("2026-10-18") && !is_day("2026-1") && !is_day("上周"));
}

/// A folded node holding `items` (item, text, ended) of 「现在」.
fn folded(items: &[(&str, &str, bool)]) -> Value {
    let mut standing = serde_json::Map::new();
    for (item, text, ended) in items {
        let mut value = json!({"text": text});
        if *ended {
            value["ended"] = json!(true);
        }
        standing.insert(
            item.to_string(),
            json!({"value": value, "base": [format!("u-{item}")]}),
        );
    }
    json!({"standing": standing, "entries": []})
}

fn node(id: &str, name: &str, folded: Value) -> NodeIn {
    NodeIn {
        id: id.into(),
        name: Some(name.into()),
        kind: Some("topic".into()),
        folded,
    }
}

fn fact(memory: &str, text: &str, on: &[&str]) -> FactIn {
    FactIn {
        memory: memory.into(),
        text: text.into(),
        happened: None,
        learned: Some("2026-11-12".into()),
        replaced: false,
        on: names(on),
    }
}

fn read(step: &StepInput, answer: Value) -> StepRead {
    step_read(StepReadInput {
        output: answer.to_string(),
        sync: site(),
        fact: step.fact.clone(),
        known: step.known.clone(),
        nodes: step.nodes.clone(),
        people: step.people.clone(),
    })
    .unwrap()
}

#[test]
fn a_change_is_written_where_the_item_stands_and_only_of_whose_life_it_is() {
    let job = item_id("them", "work", "m0", 0);
    let mom = item_id(&whose_key("妈妈").unwrap(), "mom", "m0", 0);
    let step = StepInput {
        fact: fact("m1", "我换工作了", &["own"]),
        known: vec![
            KnownIn {
                text: "在会展公司做策划".into(),
                on: names(&["work"]),
            },
            KnownIn {
                text: "妈妈每周日打电话".into(),
                on: names(&["mom", "food"]),
            },
        ],
        nodes: vec![
            node("own", "新工作", folded(&[])),
            node("work", "工作", folded(&[(&job, "在会展公司做策划", false)])),
            node("mom", "妈妈", folded(&[(&mom, "妈妈每周日打电话", false)])),
            node("food", "饮食口味", folded(&[])),
            node("far", "不相干", folded(&[])),
        ],
        people: Vec::new(),
    };
    let asked = step_prepare(step.clone()).unwrap();
    assert!(!asked.skip);
    let shown: Value = serde_json::from_str(&asked.input).unwrap();
    assert_eq!(shown["list"].as_array().unwrap().len(), 2);
    assert_eq!(shown["list"][1]["whose"], "妈妈");
    assert_eq!(
        shown["topics"],
        json!(["新工作", "工作", "妈妈", "饮食口味"])
    );
    // Their own fact: their item changes on its node; 妈妈's is left.
    let got = read(
        &step,
        json!({"whose": "them", "set": [{"item": 1, "text": "换到游戏公司做策划"}],
            "end": [2], "add": [{"topic": "饮食口味", "text": "午饭在食堂"},
                                {"topic": "习惯", "text": "下班走路回家"}]}),
    );
    assert_eq!(
        got.left,
        vec![Left {
            item: mom.clone(),
            item_whose: whose_key("妈妈").unwrap(),
            fact_whose: "them".into(),
        }]
    );
    assert_eq!(got.rows.len(), 3);
    assert_eq!(got.rows[0].node, "work");
    assert_eq!(got.rows[0].body["item"], json!(job));
    assert_eq!(got.rows[0].body["base"], json!([format!("u-{job}")]));
    assert_eq!(got.rows[1].node, "food");
    assert_eq!(got.rows[2].node, "own");
    assert!(
        got.rows[1].body["item"]
            .as_str()
            .unwrap()
            .starts_with("them-")
    );
    // Hers, kept as the end tags it, checked by the core's rules, since the
    // day she was told when nothing says when it happened.
    for row in &got.rows {
        assert_eq!(row.kind, KIND);
        assert_eq!(row.body["sync"], json!({"local": "site"}));
        assert_eq!(row.body["saidBy"], json!(["her"]));
        assert_eq!(row.body["since"], json!("2026-11-12"));
        assert_eq!(row.body["because"], json!(["memory:m1"]));
        Body::read(&row.kind, &row.body).unwrap();
    }
    // Someone else's fact never ends their own item.
    let got = read(
        &step,
        json!({"whose": "男朋友", "set": [{"item": 1, "text": "去肯尼亚驻场"}], "end": [1], "add": []}),
    );
    assert!(got.rows.is_empty());
    assert_eq!(got.left.len(), 2);
    // An end stands on the fact's own words.
    let got = read(
        &step,
        json!({"whose": "妈妈", "set": [], "end": [2], "add": []}),
    );
    assert_eq!(got.rows[0].body["text"], json!("我换工作了"));
    assert_eq!(got.rows[0].body["ended"], json!(true));
    // No whose: nothing; no answer at all: unreadable.
    assert_eq!(
        read(&step, json!({"set": [{"item": 1, "text": "x"}]})),
        StepRead::default()
    );
    let got = step_read(StepReadInput {
        output: "not json".into(),
        sync: site(),
        fact: step.fact.clone(),
        known: step.known.clone(),
        nodes: step.nodes.clone(),
        people: step.people.clone(),
    })
    .unwrap();
    assert!(got.unreadable && got.rows.is_empty());
}

#[test]
fn what_a_fact_was_put_to_and_left_standing_is_said_back() {
    let run = item_id("them", "own", "m0", 0);
    let read_ = item_id("them", "own", "m0", 1);
    let late = item_id("them", "own", "m0", 2);
    let mom = item_id(&whose_key("妈妈").unwrap(), "own", "m0", 3);
    let job = item_id("them", "work", "m0", 0);
    let step = StepInput {
        fact: fact("m1", "跑步时被绳子绊了一下", &["own"]),
        known: vec![KnownIn {
            text: "在会展公司做策划".into(),
            on: names(&["work"]),
        }],
        nodes: vec![
            node(
                "own",
                "日常",
                folded(&[
                    (&run, "每天晚上跑步", false),
                    (&read_, "睡前读书", false),
                    (&late, "熬夜", false),
                    (&mom, "妈妈每周日打电话", false),
                ]),
            ),
            node("work", "工作", folded(&[(&job, "在会展公司做策划", false)])),
        ],
        people: Vec::new(),
    };
    let still = |got: &StepRead| -> Vec<String> {
        let mut items: Vec<String> = got
            .still_so
            .iter()
            .map(|still| still.item.clone())
            .collect();
        items.sort();
        items
    };
    let sorted = |mut items: Vec<String>| {
        items.sort();
        items
    };
    // Each item's number as the list shows it.
    let asked: Value = serde_json::from_str(&step_prepare(step.clone()).unwrap().input).unwrap();
    let n = |text: &str| {
        asked["list"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["text"] == text)
            .unwrap()["n"]
            .clone()
    };
    // Their own life: what it changes or ends, or names to and cannot, is
    // not; 妈妈's is not theirs; one only brought to mind is not on its node.
    let got = read(
        &step,
        json!({"whose": "them", "set": [{"item": n("每天晚上跑步"), "text": "每天晚上跑步，最近膝盖疼"},
                                        {"item": n("睡前读书"), "text": " "}],
            "end": [], "add": []}),
    );
    assert_eq!(still(&got), vec![late.clone()]);
    assert_eq!(got.still_so[0].node, "own");
    let wire = serde_json::to_value(&got).unwrap();
    assert_eq!(wire["stillSo"], json!([{"node": "own", "item": late}]));
    // A detail of an item: every one of theirs on its node still holds.
    let got = read(
        &step,
        json!({"whose": "them", "set": [], "end": [], "add": []}),
    );
    assert_eq!(
        still(&got),
        sorted(vec![run.clone(), read_.clone(), late.clone()])
    );
    // 妈妈's fact puts only her items to it.
    let got = read(
        &step,
        json!({"whose": "妈妈", "set": [], "end": [], "add": []}),
    );
    assert_eq!(still(&got), vec![mom]);
    // No whose, or nothing read: none, and none on the wire.
    let got = read(&step, json!({"set": [], "end": [], "add": []}));
    assert!(got.still_so.is_empty());
    assert!(serde_json::to_value(&got).unwrap().get("stillSo").is_none());
    // Ended: not said to still hold; the others are.
    let got = read(
        &step,
        json!({"whose": "them", "set": [], "end": [n("熬夜")], "add": []}),
    );
    assert_eq!(still(&got), sorted(vec![run.clone(), read_.clone()]));
    // One named so it cannot be told which: none.
    for answer in [
        json!({"whose": "them", "set": [{"item": "1", "text": "x"}], "end": [], "add": []}),
        json!({"whose": "them", "set": [], "end": [1.5], "add": []}),
        json!({"whose": "them", "set": [], "end": [99], "add": []}),
    ] {
        assert!(read(&step, answer.clone()).still_so.is_empty(), "{answer}");
    }
    // A fact that took the place of something she knew, with nothing
    // changed by the answer: the core starts it, and what the answer left
    // is not said to still hold.
    let mut replacing = step.clone();
    replacing.fact.replaced = true;
    let got = read(
        &replacing,
        json!({"whose": "them", "set": [], "end": [], "add": []}),
    );
    assert_eq!(got.rows.len(), 1);
    assert!(got.still_so.is_empty());
    // Only started something on its node: none either.
    let got = read(
        &replacing,
        json!({"whose": "them", "set": [], "end": [], "add": [{"topic": "日常", "text": "改成游泳了"}]}),
    );
    assert_eq!(got.rows.len(), 1);
    assert!(got.still_so.is_empty());
    // Changed on its node by the answer: what it left still holds.
    let got = read(
        &replacing,
        json!({"whose": "them", "set": [{"item": n("每天晚上跑步"), "text": "不跑了"}], "end": [], "add": []}),
    );
    assert_eq!(still(&got), sorted(vec![read_.clone(), late.clone()]));
}

/// A build may have just given the fact's own memory an item on its node
/// (the same id its step would start): started again, it is no change of
/// what stood there, and nothing is said to still hold.
#[test]
fn a_replacing_fact_starting_what_a_build_gave_it_says_nothing_still_holds() {
    let built = item_id("them", "own", "m1", 0);
    let other = item_id("them", "own", "m0", 0);
    let mut step = StepInput {
        fact: fact("m1", "改成游泳了", &["own"]),
        known: Vec::new(),
        nodes: vec![node(
            "own",
            "日常",
            folded(&[(&built, "改成游泳了", false), (&other, "睡前读书", false)]),
        )],
        people: Vec::new(),
    };
    step.fact.replaced = true;
    let got = read(
        &step,
        json!({"whose": "them", "set": [], "end": [], "add": [{"topic": "日常", "text": "改成游泳了"}]}),
    );
    assert!(got.rows.iter().any(|row| row.body["item"] == json!(built)));
    assert!(got.still_so.is_empty(), "{:?}", got.still_so);
}

#[test]
fn no_text_says_up_to_which_day_it_held() {
    for system in [STEP_SYSTEM, BUILD_SYSTEM] {
        assert!(system.contains("截至某日, as of, so far"), "{system}");
    }
}

#[test]
fn a_change_the_rules_refuse_is_set_aside_and_the_rest_are_written() {
    let run = item_id("them", "run", "m0", 0);
    let step = StepInput {
        // A control character in the fact's words: an end in them is no row.
        fact: fact("m1", "膝盖伤了\u{7}不跑了", &["run"]),
        known: Vec::new(),
        nodes: vec![node("run", "跑步", folded(&[(&run, "每周三夜跑", false)]))],
        people: Vec::new(),
    };
    let got = read(
        &step,
        json!({"whose": "them", "set": [], "end": [1],
            "add": [{"topic": "跑步", "text": "三个月内只散步"}]}),
    );
    assert_eq!(got.rows.len(), 1);
    assert_eq!(got.rows[0].body["text"], json!("三个月内只散步"));
    assert_eq!(got.set_aside, 1);
    // A name too long for an item's id starts nothing.
    let long = "👩‍👩‍👧‍👦👩‍👩‍👧‍👦👩‍👩‍👧‍👦";
    let got = read(
        &step,
        json!({"whose": long, "set": [], "end": [], "add": [{"topic": "跑步", "text": "x"}]}),
    );
    assert!(got.rows.is_empty());
    assert_eq!(got.set_aside, 1);
}

#[test]
fn since_is_when_it_happened_else_the_day_she_was_told() {
    let step = StepInput {
        fact: FactIn {
            happened: Some("2026-10".into()),
            ..fact("m1", "十月开始坐地铁", &["commute"])
        },
        known: Vec::new(),
        nodes: vec![node("commute", "通勤", folded(&[]))],
        people: Vec::new(),
    };
    let got = read(
        &step,
        json!({"whose": "them", "set": [], "end": [], "add": [{"topic": "通勤", "text": "坐地铁上班"}]}),
    );
    assert_eq!(got.rows[0].body["since"], json!("2026-10"));
    let planned = StepInput {
        fact: FactIn {
            happened: Some("2026-11-14".into()),
            ..fact("m1", "定了 11-14 前做完", &["commute"])
        },
        ..step.clone()
    };
    assert_eq!(
        read(
            &planned,
            json!({"whose": "them", "set": [], "end": [], "add": [{"topic": "通勤", "text": "在赶，11-14 前做完"}]})
        )
        .rows[0]
            .body["since"],
        json!("2026-11-12"),
        "a plan stands since the day she was told"
    );
    let none = StepInput {
        fact: FactIn {
            learned: None,
            ..step.fact.clone()
        },
        ..step.clone()
    };
    let none = StepInput {
        fact: FactIn {
            happened: None,
            ..none.fact
        },
        ..none
    };
    assert!(
        read(
            &none,
            json!({"whose": "them", "set": [], "end": [], "add": [{"topic": "通勤", "text": "坐地铁上班"}]})
        )
        .rows[0]
            .body
            .get("since")
            .is_none()
    );
}

#[test]
fn what_replaced_something_stands_on_its_own_node_when_nothing_else_does() {
    let step = StepInput {
        fact: FactIn {
            replaced: true,
            ..fact("m1", "膝盖伤了，不跑了", &["own"])
        },
        known: Vec::new(),
        nodes: vec![node("own", "跑步", folded(&[]))],
        people: Vec::new(),
    };
    let empty = json!({"whose": "them", "set": [], "end": [], "add": []});
    let got = read(&step, empty.clone());
    assert_eq!(got.rows.len(), 1);
    assert_eq!(got.rows[0].node, "own");
    assert_eq!(got.rows[0].body["text"], json!("膝盖伤了，不跑了"));
    let not_replaced = StepInput {
        fact: fact("m1", "f", &["own"]),
        ..step
    };
    assert!(read(&not_replaced, empty).rows.is_empty());
}

#[test]
fn a_fact_on_no_node_with_nothing_brought_to_mind_asks_nothing() {
    let step = StepInput {
        fact: fact("m1", "今天下雨", &[]),
        known: vec![KnownIn {
            text: "x".into(),
            on: Vec::new(),
        }],
        nodes: Vec::new(),
        people: Vec::new(),
    };
    assert!(step_prepare(step).unwrap().skip);
}

#[test]
fn a_rule_s_now_is_not_shown_and_an_ended_item_is_not_either() {
    let them = item_id("them", "n", "m", 0);
    let shown = shown_on(
        "n",
        &folded(&[
            ("now", "working", false),
            (&them, "夜跑", false),
            (&item_id("them", "n", "m", 1), "旧的", true),
        ]),
    );
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].item, them);
}

#[test]
fn a_node_a_fact_is_put_on_is_built_until_one_of_hers_stood_on_it() {
    let rule = || StandingRowIn {
        author: "rule".into(),
        item: None,
    };
    let hers = |item: Option<&str>| StandingRowIn {
        author: "her".into(),
        item: item.map(str::to_string),
    };
    let on = |node: &str, standing: Vec<StandingRowIn>| DueNodeIn {
        node: node.into(),
        standing,
    };
    let due = |nodes| build_due(&BuildDueInput { nodes });
    let none = BuildDue {
        due: false,
        nodes: vec![],
    };
    let only = |nodes: &[&str]| BuildDue {
        due: true,
        nodes: nodes.iter().map(|node| node.to_string()).collect(),
    };
    // No fact put on a node: nothing to build.
    assert_eq!(due(vec![]), none);
    // A rule's rows, and her line on a repository, are not hers built.
    assert_eq!(
        due(vec![on(
            "run",
            vec![rule(), hers(Some(crate::look_progress::ITEM))]
        )]),
        only(&["run"])
    );
    // By node: another node built does not stand for this one, and each
    // is named once, in the order given.
    assert_eq!(
        due(vec![
            on("run", vec![]),
            on("knee", vec![hers(Some("them-0123456789"))]),
            on("run", vec![]),
            on("cafe", vec![rule()]),
        ]),
        only(&["run", "cafe"])
    );
    // A node given twice is built when either says so.
    assert_eq!(
        due(vec![
            on("run", vec![]),
            on("run", vec![hers(Some("them-0123456789"))]),
        ]),
        none
    );
    // Once one of hers stood on it, ended or not (the host gives ended
    // rows too), or with no item given, it is not built again.
    assert_eq!(
        due(vec![
            on("knee", vec![hers(Some("them-0123456789"))]),
            on("cafe", vec![hers(None)]),
        ]),
        none
    );
}

fn entry(text: &str, memories: &[&str], happened: Option<&str>) -> Value {
    let mut entry = json!({
        "text": text,
        "refs": memories.iter().map(|id| format!("memory:{id}")).collect::<Vec<_>>(),
        "at": 1794273967436000_i64,
    });
    if let Some(from) = happened {
        entry["happened"] = json!({"from": from});
    }
    entry
}

#[test]
fn what_stands_on_a_node_rests_on_the_memories_it_names_since_their_latest_day() {
    let on_node = json!({"standing": {}, "entries": [
        entry("每周三晚上夜跑", &["m1"], Some("2026-08-21")),
        entry("在跑团认识了阿Ken", &["m2", "m3"], None),
        entry("膝盖有点疼", &["m4"], Some("2026-10-19")),
        entry("已经忘了的", &["gone"], None),
        entry("  ", &["m5"], None),
    ]});
    let input = BuildInput {
        node: NodeIn {
            id: "run".into(),
            name: Some("跑步".into()),
            kind: Some("topic".into()),
            folded: on_node,
        },
        held: names(&["m1", "m2", "m3", "m4", "m5"]),
        learned: [("m2", "2026-07-02"), ("m3", "2026-07-05")]
            .into_iter()
            .map(|(id, day)| (id.to_string(), day.to_string()))
            .collect(),
    };
    let asked = build_prepare(input.clone()).unwrap();
    assert!(!asked.skip);
    let shown: Value = serde_json::from_str(&asked.input).unwrap();
    assert_eq!(shown["topic"], "跑步");
    // Each with when it happened, else when she learned it; not when it was
    // put on the node; what she no longer holds and empty words are left.
    let days: Vec<&str> = shown["memories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|memory| memory["day"].as_str().unwrap())
        .collect();
    assert_eq!(days, ["2026-08-21", "2026-07-02", "2026-10-19"]);
    let got = build_read(BuildReadInput {
        output: json!({"items": [
            {"whose": "them", "text": "每周三、周五晚上夜跑五公里", "because": [1, 3]},
            {"whose": "阿Ken", "text": "在跑团带新人", "because": [2]},
            {"whose": "them", "text": "  ", "because": [1]},
            {"whose": "", "text": "没人的", "because": [1]},
            {"whose": "them", "text": "没有依据", "because": [9]},
        ]})
        .to_string(),
        sync: site(),
        node: input.node.clone(),
        held: input.held.clone(),
        learned: input.learned.clone(),
    })
    .unwrap();
    assert_eq!(got.rows.len(), 2);
    assert_eq!(
        serde_json::to_value(&got.dropped).unwrap(),
        json!({"no_text": 1, "no_whose": 1, "rests_on_nothing": 1})
    );
    assert_eq!(
        got.rows[0].body["because"],
        json!(["memory:m1", "memory:m4"])
    );
    assert_eq!(got.rows[0].body["since"], json!("2026-10-19"));
    assert_eq!(got.rows[1].body["since"], json!("2026-07-02"));
    assert_eq!(
        whose_of(got.rows[1].body["item"].as_str().unwrap())
            .unwrap()
            .1,
        "阿Ken"
    );
    for row in &got.rows {
        assert_eq!(row.node, "run");
        assert_eq!(row.body["base"], json!([]));
        Body::read(&row.kind, &row.body).unwrap();
    }
    // A node with something of hers on it, or not a topic or a person, or
    // with nothing she holds: nothing to ask.
    let hers = BuildInput {
        node: NodeIn {
            folded: folded(&[(&item_id("them", "run", "m1", 0), "夜跑", false)]),
            ..input.node.clone()
        },
        ..input.clone()
    };
    assert!(build_prepare(hers).unwrap().skip);
    let repo = BuildInput {
        node: NodeIn {
            kind: Some("repo".into()),
            ..input.node.clone()
        },
        ..input.clone()
    };
    assert!(build_prepare(repo).unwrap().skip);
    let nothing = BuildInput {
        held: Vec::new(),
        ..input
    };
    assert!(build_prepare(nothing).unwrap().skip);
}

/// What she knew of a plan is shown on the day she learned it, not on the
/// day it is due; one with no day she learned keeps the day it gives.
#[test]
fn a_plan_she_knew_is_shown_on_the_day_she_learned_it() {
    let on_node = json!({"standing": {}, "entries": [
        entry("定了下个月搬家", &["m1"], Some("2026-12")),
        entry("十月搬过一次", &["m2"], Some("2026-10-03")),
        entry("说好明年去东京", &["m3"], Some("2027")),
    ]});
    let input = BuildInput {
        node: NodeIn {
            id: "home".into(),
            name: Some("住处".into()),
            kind: Some("topic".into()),
            folded: on_node,
        },
        held: names(&["m1", "m2", "m3"]),
        learned: [("m1", "2026-11-13"), ("m2", "2026-11-13")]
            .into_iter()
            .map(|(id, day)| (id.to_string(), day.to_string()))
            .collect(),
    };
    let shown: Value = serde_json::from_str(&build_prepare(input).unwrap().input).unwrap();
    let days: Vec<&str> = shown["memories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|memory| memory["day"].as_str().unwrap())
        .collect();
    assert_eq!(days, ["2026-11-13", "2026-10-03", "2027"]);
}

#[test]
fn due_only_when_all_it_rests_on_was_still_to_come() {
    let on = |from: &str, to: Option<&str>, learned: &str| RestsOn {
        from: Some(from.into()),
        to: to.map(str::to_string),
        learned: Some(learned.into()),
    };
    // A deadline she was told of the day before.
    assert_eq!(
        due_of(&[on("2026-11-14", None, "2026-11-13")]).as_deref(),
        Some("2026-11-14")
    );
    // Its last day, when it goes on past its first.
    assert_eq!(
        due_of(&[on("2026-12-01", Some("2026-12-05"), "2026-11-13")]).as_deref(),
        Some("2026-12-05")
    );
    // The latest of two plans.
    assert_eq!(
        due_of(&[
            on("2026-12", None, "2026-11-13"),
            on("2026-11-20", None, "2026-11-10")
        ])
        .as_deref(),
        Some("2026-12")
    );
    // Of a day and the month it is in, the month: it ends later.
    assert_eq!(
        due_of(&[
            on("2026-12", None, "2026-11-13"),
            on("2026-12-05", None, "2026-11-13")
        ])
        .as_deref(),
        Some("2026-12")
    );
    assert_eq!(
        due_of(&[
            on("2027-03-01", None, "2026-11-13"),
            on("2027", None, "2026-11-13")
        ])
        .as_deref(),
        Some("2027")
    );
    // Begun before she learned it, going on past it: due on its last day.
    assert_eq!(
        due_of(&[on("2026-11-01", Some("2026-11-20"), "2026-11-10")]).as_deref(),
        Some("2026-11-20")
    );
    // A month or year the day she learned it falls in: it may have been so
    // for long; not due.
    assert_eq!(due_of(&[on("2026-12", None, "2026-12-01")]), None);
    assert_eq!(due_of(&[on("2026", None, "2026-05-01")]), None);
    // Over by the day she learned it, or on that very day: not due.
    assert_eq!(due_of(&[on("2026-09-01", None, "2026-09-03")]), None);
    assert_eq!(due_of(&[on("2026-11-13", None, "2026-11-13")]), None);
    // A plan and something already so: not due, it holds until changed.
    assert_eq!(
        due_of(&[
            on("2026-11-14", None, "2026-11-13"),
            on("2026-09-01", None, "2026-09-03")
        ]),
        None
    );
    // Days not known: not due. Nothing it rests on: not due.
    assert_eq!(
        due_of(&[RestsOn {
            from: Some("2026-11-14".into()),
            ..RestsOn::default()
        }]),
        None
    );
    assert_eq!(due_of(&[on("下周", None, "2026-11-13")]), None);
    assert_eq!(due_of(&[]), None);
    // Gone by: the day after; a month, once it has ended.
    assert!(!due_passed("2026-11-14", "2026-11-14"));
    assert!(due_passed("2026-11-14", "2026-11-15"));
    assert!(!due_passed("2026-12", "2026-12-31"));
    assert!(due_passed("2026-12", "2027-01-01"));
    assert!(!due_passed("2026-11-14", "2026-11-13"));
    assert!(!due_passed("someday", "2026-11-15"));
}

#[test]
fn stretch_batch_handles_nowhere_via_known_strict_refs_whose_guard_and_set_then_end() {
    let mom_key = whose_key("mom").unwrap();
    let mom_item = item_id(&mom_key, "run", "memory:old", 0);
    let my_item = item_id("them", "run", "memory:old2", 0);
    let sync = site();
    let nodes = vec![
        NodeIn {
            id: "run".into(),
            name: Some("running".into()),
            kind: Some("topic".into()),
            folded: json!({
                "standing": {
                    mom_item.clone(): {
                        "base": ["b1"],
                        "value": {"text": "mom runs 5km", "ended": false}
                    },
                    my_item.clone(): {
                        "base": ["b2"],
                        "value": {"text": "runs twice a week", "ended": false}
                    }
                }
            }),
        },
        NodeIn {
            id: "cats".into(),
            name: Some("cats".into()),
            kind: Some("topic".into()),
            folded: json!({"standing": {}}),
        },
    ];
    // Placement::Nowhere with no `known` reaching any node still skips.
    let nowhere_isolated = step_batch_prepare(BatchStepInput {
        facts: vec![FactIn {
            memory: "m0".into(),
            text: "random note".into(),
            happened: None,
            learned: None,
            replaced: false,
            on: vec![],
        }],
        known: vec![],
        nodes: nodes.clone(),
        people: Vec::new(),
    })
    .unwrap();
    assert!(nowhere_isolated.skip);

    // Placement::Nowhere (`on: []`) CAN still change nodes reached via `known`.
    let nowhere_via_known = step_batch_prepare(BatchStepInput {
        facts: vec![FactIn {
            memory: "m-end".into(),
            text: "stopped running completely".into(),
            happened: None,
            learned: Some("2026-11-26".into()),
            replaced: false,
            on: vec![],
        }],
        known: vec![KnownIn {
            text: "runs twice a week".into(),
            on: vec!["run".into()],
        }],
        nodes: nodes.clone(),
        people: Vec::new(),
    })
    .unwrap();
    assert!(!nowhere_via_known.skip);
    let asked_nowhere: Value = serde_json::from_str(&nowhere_via_known.input).unwrap();
    assert_eq!(asked_nowhere["facts"].as_array().unwrap().len(), 1);

    let facts = vec![
        FactIn {
            memory: "m1".into(),
            text: "now runs four times a week".into(),
            happened: Some("2026-11-20".into()),
            learned: Some("2026-11-26".into()),
            replaced: false,
            on: vec!["run".into()],
        },
        FactIn {
            memory: "m-nowhere".into(),
            text: "actually quit running after knee pain".into(),
            happened: None,
            learned: Some("2026-11-26".into()),
            replaced: false,
            on: vec![],
        },
        FactIn {
            memory: "m2".into(),
            text: "adopted a kitten named Miso".into(),
            happened: None,
            learned: Some("2026-11-26".into()),
            replaced: false,
            on: vec!["cats".into()],
        },
        FactIn {
            memory: "m-replaced-unknown".into(),
            text: "moved somewhere else".into(),
            happened: None,
            learned: Some("2026-11-26".into()),
            replaced: true,
            on: vec!["cats".into()],
        },
    ];
    let prep = step_batch_prepare(BatchStepInput {
        facts: facts.clone(),
        known: vec![],
        nodes: nodes.clone(),
        people: Vec::new(),
    })
    .unwrap();
    assert!(!prep.skip);
    let asked: Value = serde_json::from_str(&prep.input).unwrap();
    assert_eq!(asked["facts"].as_array().unwrap().len(), 4);

    // 1) Touching mom_item as "them" triggers Left guard.
    // 2) Same-batch `set` (fact 1) followed by `end` (fact 2, Nowhere) on my_item
    //    must supersede the `set` and emit the `end` row (`ended: true`).
    // 3) Out-of-range fact=99 is set aside.
    // 4) Fact 4 (`replaced: true`, no action -> unknown whose) must NOT emit a `them-` fallback.
    let output = json!({
        "set": [
            {"fact": 1, "whose": "them", "item": 1, "text": "trying to touch mom item"},
            {"fact": 1, "whose": "them", "item": 2, "text": "runs four times a week"},
            {"fact": 99, "whose": "them", "item": 2, "text": "invalid fact ref"}
        ],
        "end": [
            {"fact": 2, "whose": "them", "item": 2}
        ],
        "add": [
            {"fact": 3, "whose": "them", "topic": "cats", "text": "cares for kitten Miso"}
        ]
    })
    .to_string();
    let res = step_batch_read(BatchStepReadInput {
        output,
        sync,
        facts,
        known: vec![],
        nodes,
        people: Vec::new(),
    })
    .unwrap();
    assert_eq!(res.set_aside, 1);
    assert_eq!(res.left.len(), 1);
    assert_eq!(res.left[0].item, mom_item);
    assert_eq!(res.rows.len(), 2);
    assert_eq!(res.rows[0].node, "run");
    assert_eq!(res.rows[0].body["ended"], json!(true));
    assert_eq!(res.rows[0].body["because"], json!(["memory:m-nowhere"]));
    assert_eq!(res.rows[1].node, "cats");
    assert_eq!(res.rows[1].body["because"], json!(["memory:m2"]));
}

#[test]
fn stretch_batch_respects_fact_order_and_top_level_whose_for_replaced_fallback_and_still_so() {
    let my_run = item_id("them", "run", "memory:old-run", 0);
    let my_shoe = item_id("them", "run", "memory:old-shoe", 0);
    let nodes = vec![NodeIn {
        id: "run".into(),
        name: Some("running".into()),
        kind: Some("topic".into()),
        folded: json!({
            "standing": {
                my_run.clone(): {"base": ["b1"], "value": {"text": "runs twice a week", "ended": false}},
                my_shoe.clone(): {"base": ["b2"], "value": {"text": "wears Pegasus 40", "ended": false}}
            }
        }),
    }];
    let facts = vec![
        FactIn {
            memory: "m1-end".into(),
            text: "stopped running for a bit".into(),
            happened: None,
            learned: Some("2026-11-26".into()),
            replaced: false,
            on: vec!["run".into()],
        },
        FactIn {
            memory: "m2-resume".into(),
            text: "resumed running 3 times a week".into(),
            happened: None,
            learned: Some("2026-11-27".into()),
            replaced: false,
            on: vec!["run".into()],
        },
        FactIn {
            memory: "m3-replaced".into(),
            text: "now trains for a half marathon".into(),
            happened: None,
            learned: Some("2026-11-27".into()),
            replaced: true,
            on: vec!["run".into()],
        },
    ];
    // Fact 1 ends item 1, Fact 2 later sets item 1 -> Fact 2's `set` MUST win (ended=false).
    // Fact 3 is `replaced: true` with zero actions; top-level `whose` enables fallback row on `run`,
    // while Fact 1/2 leave `my_shoe` untouched -> `still_so` includes `my_shoe`.
    let output = json!({
        "whose": [
            {"fact": 1, "whose": "them"},
            {"fact": 2, "whose": "them"},
            {"fact": 3, "whose": "them"}
        ],
        "set": [{"fact": 2, "whose": "them", "item": 1, "text": "runs 3 times a week"}],
        "end": [{"fact": 1, "whose": "them", "item": 1}],
        "add": []
    })
    .to_string();
    let res = step_batch_read(BatchStepReadInput {
        output,
        sync: site(),
        facts,
        known: vec![],
        nodes,
        people: Vec::new(),
    })
    .unwrap();
    assert_eq!(res.set_aside, 0);
    assert_eq!(res.rows.len(), 2);
    assert_eq!(res.rows[0].body["item"], json!(my_run));
    assert!(res.rows[0].body.get("ended").is_none());
    assert_eq!(res.rows[0].body["text"], json!("runs 3 times a week"));
    assert_eq!(res.rows[0].body["because"], json!(["memory:m2-resume"]));
    assert_eq!(res.rows[1].node, "run");
    assert_eq!(res.rows[1].body["text"], json!("now trains for a half marathon"));
    assert_eq!(res.rows[1].body["because"], json!(["memory:m3-replaced"]));
    assert!(res.still_so.iter().any(|s| s.memory == "m2-resume" && s.item == my_shoe));
    assert!(!res.still_so.iter().any(|s| s.memory == "m1-end" && s.item == my_run));
}

#[test]
fn stretch_batch_review_edge_cases_do_not_resurrect_bypass_left_or_leak_still_so() {
    let my_run = item_id("them", "run", "memory:old-run", 0);
    let my_shoe = item_id("them", "run", "memory:old-shoe", 0);
    let mom_run = item_id(&whose_key("妈妈").unwrap(), "run", "memory:mom-run", 0);
    let nodes = vec![NodeIn {
        id: "run".into(),
        name: Some("running".into()),
        kind: Some("topic".into()),
        folded: json!({
            "standing": {
                mom_run.clone(): {"base": ["bm"], "value": {"text": "mom jogs slowly", "ended": false}},
                my_run.clone(): {"base": ["b1"], "value": {"text": "runs twice a week", "ended": false}},
                my_shoe.clone(): {"base": ["b2"], "value": {"text": "wears Pegasus 40", "ended": false}}
            }
        }),
    }];
    // Note `BTreeMap` inside `standing` orders items lexicographically:
    // find 1-based `shown` indices cleanly.
    let shown = shown_on("run", &nodes[0].folded);
    let idx = |id: &str| shown.iter().position(|s| s.item == id).unwrap() + 1;
    let i_run = idx(&my_run);
    let i_shoe = idx(&my_shoe);
    let i_mom = idx(&mom_run);

    let facts = vec![
        // Fact 1 (replaced) sets my_run, then Fact 2 ends my_run -> Fact 1 MUST NOT trigger replaced fallback.
        // Fact 1 also tries to set mom's item by copying "妈妈" on the action while top-level whose is "them" -> Left!
        FactIn {
            memory: "m1-rep".into(),
            text: "runs 4 times a week".into(),
            happened: None,
            learned: Some("2026-11-26".into()),
            replaced: true,
            on: vec!["run".into()],
        },
        FactIn {
            memory: "m2-end".into(),
            text: "stopped running for winter".into(),
            happened: None,
            learned: Some("2026-11-27".into()),
            replaced: false,
            on: vec!["run".into()],
        },
        // Fact 3 sets my_shoe with blank text -> my_shoe MUST be excluded from Fact 3's still_so,
        // and Fact 3 MUST NOT mark already-ended my_run as still_so.
        FactIn {
            memory: "m3-blank".into(),
            text: "new running playlist".into(),
            happened: None,
            learned: Some("2026-11-27".into()),
            replaced: false,
            on: vec!["run".into()],
        },
    ];
    let output = json!({
        "whose": [
            {"fact": 1, "whose": "them"},
            {"fact": 2, "whose": "them"},
            {"fact": 3, "whose": "them"}
        ],
        "set": [
            {"fact": 1, "whose": "them", "item": i_run, "text": "runs 4 times"},
            {"fact": 1, "whose": "妈妈", "item": i_mom, "text": "spoofed"},
            {"fact": 3, "whose": "them", "item": i_shoe, "text": "   "}
        ],
        "end": [{"fact": 2, "whose": "them", "item": i_run}],
        "add": []
    })
    .to_string();
    let res = step_batch_read(BatchStepReadInput {
        output,
        sync: site(),
        facts,
        known: vec![],
        nodes,
        people: Vec::new(),
    })
    .unwrap();
    assert_eq!(res.left.len(), 1, "top-level whose anchored Left guard");
    assert_eq!(res.left[0].item, mom_run);
    assert_eq!(res.rows.len(), 1, "no duplicate replaced fallback row from m1-rep");
    assert_eq!(res.rows[0].body["because"], json!(["memory:m2-end"]));
    assert_eq!(res.rows[0].body["ended"], json!(true));
    assert!(!res.still_so.iter().any(|s| s.memory == "m3-blank"));
}

/// A name is read as the same but for ASCII case and full or half width,
/// and nothing more loosely.
#[test]
fn a_name_is_the_same_but_for_case_and_width() {
    assert_eq!(folded_name("Mom"), folded_name("ｍｏｍ"));
    assert_eq!(folded_name("MOM"), folded_name("mom"));
    assert_eq!(folded_name("Ａｎｎ　Ｌｅｅ"), folded_name("ann lee"));
    assert_eq!(folded_name("小林１"), folded_name("小林1"));
    assert_ne!(folded_name("妈妈"), folded_name("老妈"));
    assert_ne!(folded_name("Mom"), folded_name("Mum"));
    assert_ne!(folded_name("Mom"), folded_name("Moms"));
    // Only what an item's id keeps counts.
    assert_eq!(folded_name("一二三四五六七八九"), folded_name("一二三四五六七八十"));
}

/// Two keys are one person by case and width, or by one person's names;
/// a name two people go by is neither's, and "them" is no one else.
#[test]
fn two_keys_are_one_person_only_by_case_width_or_one_persons_names() {
    let key = |name: &str| whose_key(name).unwrap();
    let person = |name: &str, aliases: &[&str]| PersonIn {
        name: name.into(),
        aliases: names(aliases),
    };
    let none = Whom::new(&[]);
    assert!(none.same(&key("Mom"), &key("ｍｏｍ")));
    assert!(!none.same(&key("妈妈"), &key("老妈")));
    assert!(!none.same(&key("them"), &key("Them's mom")));
    let people = [person("妈妈", &["老妈", "Mom"]), person("小林", &["林林"])];
    let whom = Whom::new(&people);
    assert!(whom.same(&key("妈妈"), &key("老妈")));
    assert!(whom.same(&key("妈妈"), &key("MOM")));
    assert!(!whom.same(&key("妈妈"), &key("林林")));
    assert!(!whom.same(&key("them"), &key("妈妈")));
    // 老妈 is both of theirs: neither's, nor case-folded into either.
    let both = [person("妈妈", &["老妈"]), person("婆婆", &["老妈"])];
    let whom = Whom::new(&both);
    assert!(!whom.same(&key("妈妈"), &key("老妈")));
    assert!(!whom.same(&key("婆婆"), &key("老妈")));
    assert!(whom.same(&key("老妈"), &key("老妈")));
    let cased = [person("Mom", &[]), person("mom", &[])];
    assert!(!Whom::new(&cased).same(&key("Mom"), &key("mom")));
    // Read as the key already there, else as the name their node goes by.
    let mama = item_id(&key("妈妈"), "mom", "m0", 0);
    let shown = [Shown {
        node: "mom".into(),
        item: mama,
        text: "妈妈在社区合唱团唱歌".into(),
        base: Vec::new(),
    }];
    let whom = Whom::new(&people);
    assert_eq!(whom.key_of("老妈", &shown, &people), Some(key("妈妈")));
    assert_eq!(whom.key_of("Mom", &[], &people), Some(key("妈妈")));
    assert_eq!(whom.key_of("林林", &shown, &people), Some(key("小林")));
    assert_eq!(whom.key_of("阿姨", &shown, &people), Some(key("阿姨")));
    assert_eq!(whom.key_of("them", &shown, &people), Some("them".into()));
    assert_eq!(Whom::new(&both).key_of("老妈", &shown, &both), Some(key("老妈")));
}

/// `node` written at `at`: each item's `at` and the node's `status`.
fn written(mut folded: Value, at: i64, status: Option<&str>) -> Value {
    if let Some(standing) = folded["standing"].as_object_mut() {
        for held in standing.values_mut() {
            held["at"] = json!(at);
        }
    }
    if let Some(status) = status {
        folded["status"] = json!({"value": status});
    }
    folded
}

#[test]
fn what_stands_on_a_topic_the_fact_is_not_on_can_be_ended_but_not_added_to() {
    // 阿Ken moved away: the fact is kept on 「阿Ken」; Fridays at the bar
    // stand on 「喝酒聚会」, which neither it nor what it brought to mind is on.
    let works = item_id(&whose_key("阿Ken").unwrap(), "ken", "m0", 0);
    let bar = item_id("them", "bar", "m0", 0);
    let books = item_id("them", "books", "m0", 0);
    let step = StepInput {
        fact: fact("m1", "阿Ken调去北京总行了，下周一就走", &["ken"]),
        known: Vec::new(),
        nodes: vec![
            node(
                "ken",
                "阿Ken",
                written(folded(&[(&works, "阿Ken在上海分行", false)]), 1, None),
            ),
            node(
                "bar",
                "喝酒聚会",
                written(
                    folded(&[(&bar, "每周五跑完步和阿Ken去鹿角喝一杯", false)]),
                    5,
                    None,
                ),
            ),
            node(
                "books",
                "看书",
                written(folded(&[(&books, "周日去春山看书", false)]), 9, None),
            ),
        ],
        people: Vec::new(),
    };
    let asked = step_prepare(step.clone()).unwrap();
    let shown: Value = serde_json::from_str(&asked.input).unwrap();
    // What the fact reaches first, though written before; then the rest,
    // newest first, under their own topics and marked as from elsewhere;
    // still only its own topics to add to.
    let list = shown["list"].as_array().unwrap();
    assert_eq!(list.len(), 3);
    assert_eq!(list[0]["text"], "阿Ken在上海分行");
    assert!(list[0].get("elsewhere").is_none());
    assert_eq!(list[1]["text"], "周日去春山看书");
    assert_eq!(list[2]["topic"], "喝酒聚会");
    assert_eq!(list[1]["elsewhere"], true);
    assert_eq!(list[2]["elsewhere"], true);
    assert_eq!(shown["topics"], json!(["阿Ken"]));
    assert!(asked.system.contains(ELSEWHERE_RULE));
    assert!(asked.system.ends_with(DATA_LINE));
    let got = read(
        &step,
        json!({"whose": "them", "set": [], "end": [3], "add": [{"topic": "喝酒聚会", "text": "不去了"}]}),
    );
    // The end is written on the bar's node; what is added goes on the
    // fact's own node, never on one it does not reach.
    assert_eq!(got.rows.len(), 2);
    assert_eq!(got.rows[0].node, "bar");
    assert_eq!(got.rows[0].body["item"], json!(bar));
    assert_eq!(got.rows[0].body["ended"], true);
    assert_eq!(got.rows[0].body["because"], json!(["memory:m1"]));
    assert_eq!(got.rows[1].node, "ken");
    // Nothing on another node is said to still hold.
    assert!(got.still_so.iter().all(|one| one.node == "ken"));
    // Another person's life there is still left as it is.
    let mom = item_id(&whose_key("妈妈").unwrap(), "bar", "m0", 0);
    let mut theirs = step.clone();
    theirs.nodes[1] = node(
        "bar",
        "喝酒聚会",
        written(folded(&[(&mom, "妈妈每周五打麻将", false)]), 5, None),
    );
    let got = read(
        &theirs,
        json!({"whose": "them", "set": [], "end": [3], "add": []}),
    );
    assert!(got.rows.is_empty());
    assert_eq!(got.left.len(), 1);
    // Given only what the fact reaches, the prompt and the list are as
    // they were, to the byte.
    let mut near = step.clone();
    near.nodes.truncate(1);
    let asked = step_prepare(near).unwrap();
    assert_eq!(asked.system, STEP_SYSTEM);
    assert!(!asked.input.contains("elsewhere"));
}

#[test]
fn what_stands_elsewhere_is_taken_as_the_list_shown_every_time() {
    let one = |node: &str| item_id("them", node, "m0", 0);
    let step = |nodes: Vec<NodeIn>, on: &[&str]| StepInput {
        fact: fact("m1", "我搬家了", on),
        known: Vec::new(),
        nodes,
        people: Vec::new(),
    };
    let list = |step: StepInput| -> Vec<Value> {
        let asked = step_prepare(step).unwrap();
        let shown: Value = serde_json::from_str(&asked.input).unwrap();
        shown["list"].as_array().unwrap().clone()
    };
    // Active and ongoing nodes first, then the rest, newest first within
    // each; not a node gone, nor an ended item, nor a rule's.
    let mut gone = written(folded(&[(&one("gone"), "住在老房子", false)]), 9, None);
    gone["absorbedInto"] = json!({"into": "home"});
    let mut forgotten = written(folded(&[(&one("forgot"), "忘掉的", false)]), 9, None);
    forgotten["forgotten"] = json!(true);
    let shown = list(step(
        vec![
            node("home", "家", folded(&[])),
            node(
                "rest",
                "歇着",
                written(
                    folded(&[(&one("rest"), "歇着的事", false)]),
                    8,
                    Some("resting"),
                ),
            ),
            node(
                "old",
                "旧",
                written(folded(&[(&one("old"), "早先的事", false)]), 1, None),
            ),
            node(
                "new",
                "新",
                written(
                    folded(&[(&one("new"), "最近的事", false)]),
                    7,
                    Some("ongoing"),
                ),
            ),
            node(
                "ended",
                "完",
                written(folded(&[(&one("ended"), "结束了", true)]), 9, None),
            ),
            node(
                "rule",
                "会话",
                written(folded(&[("now", "在等测试", false)]), 9, None),
            ),
            node("gone", "旧家", gone),
            node("forgot", "忘", forgotten),
        ],
        &["home"],
    ));
    let texts: Vec<&str> = shown
        .iter()
        .map(|one| one["text"].as_str().unwrap())
        .collect();
    assert_eq!(texts, ["最近的事", "早先的事", "歇着的事"]);
    // At most as many items as are shown every time: one on its own node,
    // then 24 (each 「话题：一件持续在做的事情」, 12 chars, 288 in all) of
    // the other 39.
    let many: Vec<NodeIn> = (0..40)
        .map(|n| {
            let id = format!("n{n}");
            node(
                &id,
                "话题",
                folded(&[(&one(&id), "一件持续在做的事情", false)]),
            )
        })
        .collect();
    assert_eq!(list(step(many, &["n0"])).len(), 1 + 24);
    // And chars: one that does not fit in the room left is left out and
    // the next tried. 乙 takes 562 of the 600 (乙：and 560); 丙, newer than
    // 甲, would take 52 more, so it is left out; 甲 takes 5.
    let long = "很".repeat(560);
    let middle = "中".repeat(50);
    let shown = list(step(
        vec![
            node("home", "家", folded(&[])),
            node(
                "a",
                "甲",
                written(folded(&[(&one("a"), "先写的", false)]), 1, None),
            ),
            node(
                "b",
                "乙",
                written(folded(&[(&one("b"), &long, false)]), 3, None),
            ),
            node(
                "c",
                "丙",
                written(folded(&[(&one("c"), &middle, false)]), 2, None),
            ),
        ],
        &["home"],
    ));
    let texts: Vec<&str> = shown
        .iter()
        .map(|one| one["text"].as_str().unwrap())
        .collect();
    assert_eq!(texts, [long.as_str(), "先写的"]);
    // A fact on no node, with nothing brought to mind, still asks nothing.
    let none = step_prepare(step(
        vec![node(
            "a",
            "甲",
            written(folded(&[(&one("a"), "先写的", false)]), 1, None),
        )],
        &[],
    ))
    .unwrap();
    assert!(none.skip);
}

#[test]
fn a_stretch_can_end_what_stands_elsewhere_but_not_add_to_it() {
    let bar = item_id("them", "bar", "m0", 0);
    let facts = vec![fact("m1", "阿Ken调去北京总行了", &["ken"])];
    let nodes = vec![
        node("ken", "阿Ken", folded(&[])),
        node(
            "bar",
            "喝酒聚会",
            written(
                folded(&[(&bar, "每周五和阿Ken去鹿角喝一杯", false)]),
                5,
                None,
            ),
        ),
    ];
    let prep = step_batch_prepare(BatchStepInput {
        facts: facts.clone(),
        known: Vec::new(),
        nodes: nodes.clone(),
        people: Vec::new(),
    })
    .unwrap();
    let asked: Value = serde_json::from_str(&prep.input).unwrap();
    assert_eq!(asked["list"][0]["topic"], "喝酒聚会");
    assert_eq!(asked["topics"], json!(["阿Ken"]));
    assert_eq!(asked["list"][0]["elsewhere"], true);
    assert!(prep.system.contains(BATCH_ELSEWHERE_RULE));
    assert!(prep.system.ends_with(DATA_LINE));
    // Given only what the facts reach, the prompt is as it was.
    let near = step_batch_prepare(BatchStepInput {
        facts: facts.clone(),
        known: Vec::new(),
        nodes: nodes[..1].to_vec(),
        people: Vec::new(),
    })
    .unwrap();
    assert_eq!(near.system, BATCH_STEP_SYSTEM);
    let res = step_batch_read(BatchStepReadInput {
        output: json!({
            "whose": [{"fact": 1, "whose": "them"}],
            "set": [],
            "end": [{"fact": 1, "whose": "them", "item": 1}],
            "add": [{"fact": 1, "whose": "them", "topic": "喝酒聚会", "text": "不去了"}]
        })
        .to_string(),
        sync: site(),
        facts,
        known: Vec::new(),
        nodes,
        people: Vec::new(),
    })
    .unwrap();
    assert_eq!(res.rows.len(), 2);
    assert_eq!(res.rows[0].node, "bar");
    assert_eq!(res.rows[0].body["ended"], true);
    assert_eq!(res.rows[0].body["because"], json!(["memory:m1"]));
    assert_eq!(res.rows[1].node, "ken");
    assert!(res.still_so.is_empty());
}
