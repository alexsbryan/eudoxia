//! Each group setting has exactly one spelling: distinct choices give distinct bytes, reading inverts writing, and any
//! other bytes that would name a value are words, shown and never enforced. Exhaustive over small domains.
//!
//! Run: `cargo test --manifest-path community/Cargo.toml --locked --all-features --test group_spelling`.
use eudoxia_community::group::{
    Amount, Job, Limit, SETTING, Seat, Setting, Starts, Takes, ThingId, Together, Value,
};
use serde_json::Value as Json;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::num::NonZeroU16;

fn set(xs: &[&str]) -> BTreeSet<String> {
    xs.iter().map(|x| x.to_string()).collect()
}

/// Every subset of `xs`.
fn subsets(xs: &[&str]) -> Vec<BTreeSet<String>> {
    (0..1u32 << xs.len())
        .map(|m| {
            (xs.iter().enumerate())
                .filter(|(i, _)| m & (1 << i) != 0)
                .map(|(_, x)| x.to_string())
                .collect()
        })
        .collect()
}

fn things() -> Vec<Option<ThingId>> {
    vec![None, Some(ThingId("t".into())), Some(ThingId("".into()))]
}

/// A small, complete domain of every value kind: each field over its edge cases.
fn values() -> Vec<Value> {
    let mut out = Vec::new();
    let mosts: Vec<BTreeMap<String, Amount>> = {
        let a = |v, u: &str| Amount {
            value: v,
            unit: u.into(),
        };
        let one = |op: &str, x: Amount| BTreeMap::from([(op.to_string(), x)]);
        vec![
            BTreeMap::new(),
            one("set", a(0, "c")),
            one("set", a(-1, "c")),
            one("set", a(1, "c")),
            one("set", a(1, "f")),
            one("go", a(1, "c")),
            BTreeMap::from([("go".into(), a(1, "c")), ("set".into(), a(1, "c"))]),
        ]
    };
    for thing in things() {
        for at_once in [None, NonZeroU16::new(1), NonZeroU16::new(2)] {
            for no_guests in [false, true] {
                let members = [
                    None,
                    Some(set(&[])),
                    Some(set(&["a"])),
                    Some(set(&["a", "b"])),
                ];
                for members in members {
                    for most in &mosts {
                        out.push(Value::Limit(Limit {
                            thing: thing.clone(),
                            at_once,
                            no_guests,
                            members: members.clone(),
                            most: most.clone(),
                        }));
                    }
                }
            }
        }
        for name in ["j", "k"] {
            for may in subsets(&["x", "y"]) {
                for starts in [Starts::OnDecision, Starts::OnAcceptance] {
                    for takes in [Takes::Held, Takes::Named] {
                        out.push(Value::Job(Job {
                            thing: thing.clone(),
                            name: name.into(),
                            may: may.clone(),
                            starts,
                            takes,
                        }));
                    }
                }
            }
        }
        for op in ["x", "y"] {
            for jobs in subsets(&["j", "k"]) {
                out.push(Value::Together(Together {
                    thing: thing.clone(),
                    op: op.into(),
                    jobs,
                }));
            }
        }
    }
    for job in ["j", "k", "", "\u{e000}", "\u{1f600}"] {
        for member in ["a", "b", "\"", "\\"] {
            out.push(Value::Seat(Seat {
                job: job.into(),
                member: member.into(),
            }));
        }
    }
    out
}

fn settings() -> Vec<Setting> {
    let scopes = [None, Some("house".to_string()), Some(String::new())];
    (scopes.iter())
        .flat_map(|scope| {
            values().into_iter().map(|value| Setting {
                scope: scope.clone(),
                value,
            })
        })
        .collect()
}

#[test]
fn distinct_choices_give_distinct_bytes_and_reading_inverts_writing() {
    let all = settings();
    let mut seen: HashMap<String, &Setting> = HashMap::new();
    for s in &all {
        let text = s.text();
        assert!(text.starts_with(SETTING));
        if let Some(was) = seen.insert(text.clone(), s) {
            panic!("two choices, one text {text}: {was:?} and {s:?}");
        }
        assert_eq!(Setting::read(&text), Some(Ok(s.clone())), "{text}");
    }
    assert_eq!(all.len(), 1932, "the domain is the one meant");
}

/// Other spellings of `json` that a lenient reader would take for the same value: each object's keys reordered,
/// spaces, explicit defaults, escapes and number forms. Some may not parse at all; none is `json` itself.
fn respellings(json: &str) -> Vec<String> {
    let v: Json = serde_json::from_str(json).unwrap();
    let mut out = vec![
        // serde_json's own map sorts keys, so this is the keys in byte order everywhere.
        v.to_string(),
        serde_json::to_string_pretty(&v).unwrap(),
        json.replacen('{', "{ ", 1),
        json.replacen(':', ": ", 1),
        format!("{json} "),
        format!(" {json}"),
        json.replacen("\"a\"", "\"\\u0061\"", 1),
        json.replacen("\"t\"", "\"\\u0074\"", 1),
        json.replacen(":1,", ":1.0,", 1),
        json.replacen(":0,", ":-0,", 1),
        json.replacen(":1}", ":1e0}", 1),
        json.replacen("\"/\"", "\"\\/\"", 1),
    ];
    // Each field a reader defaults, written out.
    let defaults = [
        ("\"scope\":null,", "{"),
        ("\"thing\":null,", "\"limit\":{"),
        ("\"thing\":null,", "\"job\":{"),
        ("\"thing\":null,", "\"together\":{"),
        ("\"at_once\":null,", "\"limit\":{"),
        ("\"no_guests\":false,", "\"limit\":{"),
        ("\"members\":null,", "\"limit\":{"),
        ("\"most\":{},", "\"limit\":{"),
    ];
    for (field, after) in defaults {
        let Some(i) = json.find(after) else { continue };
        let at = i + after.len();
        let mut s = json.to_string();
        s.insert_str(at, field);
        out.push(s.replace(",}", "}"));
    }
    // A job's starts and takes, left to their defaults.
    for field in ["\"starts\":\"on_decision\"", "\"takes\":\"named\""] {
        out.push(json.replacen(&format!(",{field}"), "", 1));
    }
    // The same key twice.
    out.push(json.replacen("{\"value\":", "{\"value\":null,\"value\":", 1));
    out.retain(|s| s != json);
    out
}

#[test]
fn any_other_spelling_of_a_value_reads_as_words() {
    let (mut words, mut unread) = (0, 0);
    for s in settings() {
        let text = s.text();
        let json = text.strip_prefix(SETTING).unwrap();
        for other in respellings(json) {
            let lenient = serde_json::from_str::<Setting>(&other).ok();
            let other = format!("{SETTING}{other}");
            match Setting::read(&other) {
                None => {
                    words += 1;
                    assert!(
                        lenient.is_some(),
                        "only a value spelled otherwise is words: {other}"
                    );
                }
                Some(Err(_)) => {
                    unread += 1;
                    assert!(
                        lenient.is_none(),
                        "a value spelled otherwise is never unread: {other}"
                    );
                }
                Some(Ok(read)) => panic!("{other} read as {read:?}, not as words"),
            }
        }
    }
    assert!(
        words > 10_000 && unread > 0,
        "both kinds seen: {words} words, {unread} unread"
    );
}

#[test]
fn a_space_anywhere_never_reads_as_the_same_value() {
    let one = Setting {
        scope: None,
        value: Value::Limit(Limit {
            thing: Some(ThingId("films".into())),
            at_once: NonZeroU16::new(2),
            ..Limit::default()
        }),
    }
    .text();
    assert_eq!(
        one,
        r#"eudoxia.group-setting/1 {"value":{"limit":{"thing":"films","at_once":2}}}"#
    );
    let value = Setting::read(&one).unwrap().unwrap();
    // A space inside a string is another value; anywhere else, the same value spelled otherwise, so words.
    for i in SETTING.len()..=one.len() {
        let mut spaced = one.clone();
        spaced.insert(i, ' ');
        let read = Setting::read(&spaced);
        assert_ne!(read, Some(Ok(value.clone())), "{spaced}");
    }
}
