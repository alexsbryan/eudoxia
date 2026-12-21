//! What a group's history says never hangs on what its people are called: renaming everyone (so their keys sort
//! another way) changes who is named, never what is said of them.
mod house;
use eudoxia_community::group::{Limit, ThingId, Value};
use house::{House, key, proposal};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

/// Of a house of `names` deciding by `rule`, a proposal by the first and the answers `script` gives: how many more
/// yeses carry it and whose, each named by their place in `names`.
fn whose_yes(names: [&'static str; 3], rule: &Json, script: u8) -> Option<(u32, Vec<usize>)> {
    let [a, b, c] = names;
    let mut h = House::new(&names);
    if *rule != json!({"rule":"majority"}) {
        let r = h.put(
            json!({"op":"ratification","text":"Another way.","rule":rule}),
            1010,
            a,
        );
        h.yeses(&r, 1011, &[b, c]);
    }
    let v = Value::Limit(Limit {
        thing: Some(ThingId("films".into())),
        no_guests: true,
        ..Limit::default()
    });
    let id = h.propose(None, v, 1100, a);
    // Each answer, and when it is read: some in the very second it is read.
    let (answers, at): (&[(&str, bool, i64)], i64) = match script {
        0 => (&[], 2000),
        1 => (&[(a, false, 1200)], 2000),
        2 => (&[(b, false, 1200)], 2000),
        3 => (&[(a, false, 1200), (b, false, 1200)], 2000),
        4 => (&[(b, false, 1300)], 1300),
        5 => (&[(a, false, 1300)], 1300),
        6 => (&[(c, true, 1250), (a, false, 1300)], 1300),
        _ => (&[(b, false, 1200), (b, true, 1300)], 1300),
    };
    for (who, yes, t) in answers {
        h.answer(&id, *yes, *t, who);
    }
    let s = h.state(at);
    proposal(&s, &id).needs.clone().map(|n| {
        let place = |k: &String| names.iter().position(|x| key(x) == *k).unwrap();
        let mut from: Vec<usize> = n.from.iter().map(place).collect();
        from.sort();
        (n.yeses, from)
    })
}

/// Whose yes could carry a proposal, under each way of deciding and each run of answers, is the same for every naming
/// of three of six people. A no said in the second it is read once let some namings leave its sayer out.
#[test]
fn whose_yes_could_carry_it_is_the_same_whatever_people_are_called() {
    let pool = ["kim", "mo", "al", "zed", "bea", "ty"];
    let rules = [
        json!({"rule":"majority"}),
        json!({"rule":"unanimous"}),
        json!({"rule":"threshold","approve":2,"block":2}),
    ];
    for rule in &rules {
        for script in 0..8u8 {
            let mut said: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for x in pool {
                for y in pool.iter().filter(|y| **y != x) {
                    for z in pool.iter().filter(|z| **z != x && *z != y) {
                        let needs = whose_yes([x, y, z], rule, script);
                        said.entry(format!("{needs:?}"))
                            .or_default()
                            .push(format!("{x} {y} {z}"));
                    }
                }
            }
            assert_eq!(said.len(), 1, "{rule} (answers {script}): {said:?}");
        }
    }
    // The one the second-of-reading no turned on: anyone who hasn't said yes may carry it, its sayer included.
    let rule = json!({"rule":"majority"});
    assert_eq!(
        whose_yes(["kim", "mo", "al"], &rule, 4),
        Some((1, vec![1, 2]))
    );
}
