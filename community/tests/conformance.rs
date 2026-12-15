//! The conformance vectors every surface of a house's lend rules reproduces (HOUSE_ACCESS_WORK #9): the door, the
//! House rules page through `decide` built to JavaScript, and an app. Each case is built here from the acts the page
//! writes (svrngs apps/canon/house.js), its story's outcome asserted on its own terms, then compared with
//! `tests/conformance/*.json`, inputs and answers as JSON. `CONFORMANCE_BLESS=1` rewrites the files; the
//! assertions here still have to hold, so a blessed file never carries an answer the stories refuse.
use canon_core::{Act, ActKind};
use eudoxia::canon::pin;
use eudoxia_community::lend::house::{
    ACCEPTS, Active, Adoption, Amount, Answer, Appointed, Doubt, Field, Given, LEND_TERMS, Motion,
    Needs, Procedure, Proposal, Reason, Refusal, Role, State, TakesEffect, TakesUp, Turned,
    Verdict, Who, Why, decide_json, forgotten, record_json,
};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

const DAY: i64 = 86_400;
const MOST: &str = "Most of you agree";

fn kind(v: Value) -> ActKind {
    serde_json::from_value(v).expect("an act the page writes")
}
fn act(v: Value, at: i64, by: &str) -> Act {
    Act::new(kind(v), at, format!("human:{by}-key"))
}

/// A house of ana, bo and cy, as svrngs states who belongs (apps/canon/house.js `membership`).
fn members(people: &[&str]) -> Vec<Act> {
    let house = "house:g1";
    let grant = |who: String, at| {
        Act::new(
            kind(json!({"op":"grant","holder":who,"scope":"house"})),
            at,
            house,
        )
    };
    let mut acts = vec![grant(house.into(), 0)];
    acts.extend(people.iter().map(|p| grant(format!("human:{p}-key"), 1)));
    acts
}

/// What the page writes, by the names house.js gives them.
fn decide(rule: Value) -> Value {
    json!({"op":"ratification","text":format!("{MOST}."),"rule":rule})
}
fn opt_in(rule: Value) -> Value {
    let text = format!(
        "Our house sets limits on what’s shared with it, and the computers sharing it keep to them. {MOST}."
    );
    json!({"op":"ratification","text":text,"rule":rule,"scope":"house","governs":"all"})
}
fn agree(about: &str) -> Value {
    json!({"op":"position","about":about,"pull":"toward","because":""})
}
fn object(about: &str) -> Value {
    json!({"op":"position","about":about,"pull":"against","because":"Not on film night"})
}
fn body(v: Value) -> Map<String, Value> {
    v.as_object().expect("a value").clone()
}
fn lend_rule(b: &Map<String, Value>, old: Option<&str>) -> Value {
    let p = pin(LEND_TERMS, b);
    match old {
        Some(old) => json!({"op":"supersede","text":"A lend rule","old":[old],"rationale":p}),
        None => json!({"op":"assert","text":"A lend rule","source":p}),
    }
}
fn placed(id: &str, b: &Map<String, Value>) -> [Value; 2] {
    let mut value = b.clone();
    value.insert("op".into(), LEND_TERMS.into());
    value.insert("about".into(), id.into());
    [
        json!({"op":"scoped","commitment":id,"scope":"house"}),
        Value::Object(value),
    ]
}

struct House {
    acts: Vec<Act>,
    complete: bool,
    /// Entries the carrier couldn't tell, each as the act it is under every reading.
    unsure: Vec<Vec<Act>>,
}
impl House {
    /// A house deciding by most of it, its room for lend rules decided by `room`, opted in by ana and bo.
    fn new(room: Value) -> Self {
        let mut h = Self {
            acts: vec![],
            complete: true,
            unsure: vec![],
        };
        h.put(decide(json!({"rule":"majority"})), 1000, "ana");
        let id = h.put(opt_in(room), 1100, "ana");
        h.put(agree(&id), 1200, "bo");
        h
    }
    fn majority() -> Self {
        Self::new(json!({"rule":"majority"}))
    }
    fn consent() -> Self {
        Self::new(json!({"rule":"consent","days":1}))
    }
    fn put(&mut self, v: Value, at: i64, by: &str) -> String {
        let a = act(v, at, by);
        let id = a.id.to_string();
        self.acts.push(a);
        id
    }
    /// `b` proposed by ana at `at`, its room and value written at `placed_at`; replacing `old`, if any.
    fn propose(&mut self, b: Value, at: i64, placed_at: i64, old: Option<&str>) -> String {
        let b = body(b);
        let id = self.put(lend_rule(&b, old), at, "ana");
        for v in placed(&id, &b) {
            self.put(v, placed_at, "ana");
        }
        id
    }
    fn input(&self, at: i64, who: Value, count: Option<u32>) -> Value {
        let offer = json!({"limit":5,"longest":null,"guests":true,"guest_slots":4,"members":null});
        let mut question = json!({"lend":"films","offer":offer,"who":who});
        if let Some(c) = count {
            question["count"] = c.into();
        }
        let mut slice = json!({"members":members(&["ana","bo","cy"]),"acts":self.acts,"complete":self.complete});
        if !self.unsure.is_empty() {
            slice["unsure"] = json!(self.unsure);
        }
        json!({"slice":slice,"room":"house","at":at,"question":question})
    }
}

fn ana() -> Value {
    json!({"member":"ana-key"})
}
fn ask(input: &Value) -> Answer {
    serde_json::from_str(&decide_json(&input.to_string())).expect("an answer")
}
fn limit(a: &Answer) -> Option<u16> {
    a.offer.as_ref().and_then(|o| o.limit).map(|l| l.get())
}
fn state(a: &Answer, rule: &str) -> State {
    proposal(a, rule).state
}
fn proposal<'a>(a: &'a Answer, rule: &str) -> &'a Proposal {
    a.proposals
        .iter()
        .find(|p| p.rule == rule)
        .expect("its rule")
}
fn keys(people: &[&str]) -> Vec<String> {
    people.iter().map(|p| format!("{p}-key")).collect()
}
fn needs(yeses: u32, from: &[&str]) -> Option<Needs> {
    Some(Needs {
        yeses,
        from: keys(from),
    })
}
fn refused(why: Turned, by: &[&str], at: i64) -> Option<Refusal> {
    Some(Refusal {
        why,
        by: keys(by),
        at,
    })
}
fn retract(target: &str) -> Value {
    json!({"op":"retract","target":target})
}
fn against(about: &str) -> Value {
    json!({"op":"position","about":about,"pull":"against","because":""})
}

type Cases = Vec<(String, Value, Answer)>;

/// The reviewer's 13 page inputs (svrngs apps/canon/lends.test.mjs): a rule on films placed after it was written,
/// under a majority room and a one-day consent room, each read before, at and after it could take effect.
fn pages() -> Cases {
    let mut out = Vec::new();
    for (placed_at, voted, now) in [
        (1301, 1400, 1399),
        (1301, 1400, 1400),
        (1500, 1400, 1600),
        (1400, 1400, 1600),
    ] {
        let mut h = House::majority();
        let id = h.propose(json!({"lend":"films","at_once":2}), 1300, placed_at, None);
        h.put(agree(&id), voted, "bo");
        let input = h.input(now, ana(), None);
        let a = ask(&input);
        let (want, cap) = match (placed_at, now) {
            (1301, 1399) => (State::Proposed, 5),
            (1301, _) => (State::Agreed, 2),
            // Placed only after someone spoke to it: never put to the room.
            _ => (State::NotInEffect(Why::OutsideRoom), 5),
        };
        assert_eq!(
            (state(&a, &id), limit(&a)),
            (want, Some(cap)),
            "majority {placed_at}/{voted}/{now}"
        );
        assert_eq!(a.verdict, Verdict::Permitted);
        if want == State::Proposed {
            let p = &a.proposals[0];
            assert_eq!(
                (p.filed, &p.unanswered[..]),
                (Some(placed_at), &["bo-key".into(), "cy-key".into()][..])
            );
        }
        out.push((format!("majority {placed_at}/{voted}/{now}"), input, a));
    }
    for placed_at in [1300, 1301, 87_701] {
        for now in [placed_at, placed_at + DAY - 1, placed_at + DAY] {
            let mut h = House::consent();
            let id = h.propose(json!({"lend":"films","at_once":2}), 1300, placed_at, None);
            let input = h.input(now, ana(), None);
            let a = ask(&input);
            let due = placed_at + DAY;
            let p = &a.proposals[0];
            assert_eq!(
                (p.filed, p.electorate.len()),
                (Some(placed_at), 3),
                "consent {placed_at}/{now}"
            );
            if now < due {
                assert_eq!(
                    (state(&a, &id), p.deadline, a.deadline),
                    (State::Proposed, Some(due), Some(due))
                );
                assert_eq!(
                    (limit(&a), a.recheck),
                    (Some(5), eudoxia::Recheck::Before(due))
                );
            } else {
                assert_eq!(
                    (state(&a, &id), p.since, limit(&a)),
                    (State::Agreed, Some(due), Some(2))
                );
            }
            out.push((format!("consent {placed_at}/{now}"), input, a));
        }
    }
    assert_eq!(out.len(), 13);
    out
}

/// What the door decides, in the order it judges: the lender's own use, the record, the person, the count.
fn door() -> Cases {
    let mut out: Cases = Vec::new();
    let mut case = |name: &str, input: Value, check: &dyn Fn(&Answer)| {
        let a = ask(&input);
        check(&a);
        out.push((name.into(), input, a));
    };
    let mut h = House::majority();
    let id = h.propose(
        json!({"members":["bo-key","cy-key"],"guests":false,"at_once":2}),
        1300,
        1300,
        None,
    );
    h.put(agree(&id), 1400, "bo");
    let held = |a: &Answer, f: Field| a.basis.iter().any(|b| b.field == f && b.rule == id);
    case(
        "a member the house doesn't name",
        h.input(1500, ana(), None),
        &|a| {
            assert_eq!(
                (a.verdict, &a.given),
                (Verdict::Refused(Reason::Members), &None)
            );
            assert!(held(a, Field::Members) && held(a, Field::AtOnce) && held(a, Field::Guests));
        },
    );
    case(
        "a member it names",
        h.input(1500, json!({"member":"bo-key"}), None),
        &|a| {
            assert_eq!((a.verdict, limit(a)), (Verdict::Permitted, Some(2)));
            // Permitted only on bo's standing, which the surface verifies: decide never confirms it.
            let bo = Given::Standing {
                member: "bo-key".into(),
                active: vec![],
            };
            assert_eq!(a.given, Some(bo));
        },
    );
    case(
        "a guest where the house shuts guests out",
        h.input(1500, json!("guest"), None),
        &|a| {
            assert_eq!(a.verdict, Verdict::Refused(Reason::Guests));
        },
    );
    case(
        "the last place taken",
        h.input(1500, json!({"member":"bo-key"}), Some(2)),
        &|a| {
            assert_eq!(a.verdict, Verdict::Refused(Reason::Full));
        },
    );
    case(
        "a place left",
        h.input(1500, json!({"member":"bo-key"}), Some(1)),
        &|a| {
            assert_eq!(a.verdict, Verdict::Permitted);
        },
    );
    case(
        "the lender's own use",
        h.input(1500, json!("lender"), Some(9)),
        &|a| {
            assert_eq!((a.verdict, &a.given), (Verdict::Inapplicable, &None));
        },
    );
    let mut holed = House::majority();
    holed.complete = false;
    case(
        "a hole in a chain of a house that writes rules",
        holed.input(1500, ana(), None),
        &|a| {
            assert_eq!(
                (a.verdict, &a.offer, a.adoption),
                (
                    Verdict::Unknown(Reason::Incomplete),
                    &None,
                    Adoption::CantTell {
                        reason: Doubt::Incomplete
                    }
                )
            );
        },
    );
    let mut missing = House::majority();
    let b = body(json!({"at_once":2}));
    let id = missing.put(lend_rule(&b, None), 1300, "ana");
    missing.put(placed(&id, &b)[0].clone(), 1300, "ana");
    missing.put(agree(&id), 1400, "bo");
    case(
        "a rule in force whose value hasn't arrived",
        missing.input(1500, ana(), None),
        &|a| {
            assert_eq!(a.verdict, Verdict::Unknown(Reason::Missing));
            // Agreed, and it keeps films shut: never said as not in effect.
            assert_eq!(state(a, &id), State::AgreedUnfollowable(Why::Unfinished));
        },
    );
    for (name, lend, want) in [
        (
            "a rule for this lend this build can't read",
            "films",
            Verdict::Refused(Reason::Unreadable),
        ),
        (
            "a rule for another lend this build can't read",
            "music",
            Verdict::Permitted,
        ),
    ] {
        let mut h = House::majority();
        let id = h.propose(json!({"lend":lend,"at_once":"2"}), 1300, 1300, None);
        h.put(agree(&id), 1400, "bo");
        case(name, h.input(1500, ana(), None), &|a| {
            assert_eq!(a.verdict, want);
            // Agreed, it shuts the lend it names, so it is never said as not in effect.
            assert_eq!(state(a, &id), State::AgreedUnfollowable(Why::Unsupported));
            let named = if lend == "films" {
                vec![id.clone()]
            } else {
                vec![]
            };
            assert_eq!(a.unreadable, named, "the rule a refusal stands on, named");
        });
    }
    let mut not_yet = House::majority();
    not_yet.acts.truncate(2);
    let id = not_yet.propose(json!({"at_once":2}), 1300, 1300, None);
    case(
        "a house that hasn't agreed to set limits",
        not_yet.input(1500, ana(), None),
        &|a| {
            assert_eq!(
                (a.verdict, limit(a), a.adoption),
                (Verdict::Permitted, Some(5), Adoption::NotAdopted)
            );
            assert_eq!(state(a, &id), State::NotInEffect(Why::NotOptedIn));
            assert_eq!(a.procedure, None);
        },
    );
    let mut early = House::majority();
    let b = body(json!({"at_once":2}));
    let id = early.put(lend_rule(&b, None), 1050, "ana");
    for v in placed(&id, &b) {
        early.put(v, 1300, "ana");
    }
    early.put(agree(&id), 1400, "bo");
    case(
        "a rule written before the house agreed to set limits",
        early.input(1500, ana(), None),
        &|a| {
            assert_eq!(
                (state(a, &id), limit(a), a.adoption),
                (
                    State::NotInEffect(Why::TooEarly),
                    Some(5),
                    Adoption::Adopted { at: 1200 }
                )
            );
        },
    );
    let mut changed = House::majority();
    let old = changed.propose(json!({"at_once":2}), 1300, 1300, None);
    changed.put(agree(&old), 1400, "bo");
    let new = changed.propose(json!({"at_once":3}), 1500, 1500, Some(&old));
    changed.put(agree(&new), 1600, "bo");
    case(
        "a change replaces the rule it changes",
        changed.input(1700, ana(), None),
        &|a| {
            assert_eq!(state(a, &old), State::NotInEffect(Why::Superseded));
            assert_eq!(proposal(a, &old).replaced_by.as_deref(), Some(new.as_str()));
            assert_eq!((state(a, &new), limit(a)), (State::Agreed, Some(3)));
            assert_eq!(a.procedure, Some(Procedure::Majority));
        },
    );
    let mut turned = House::consent();
    let id = turned.propose(json!({"at_once":2}), 1300, 1300, None);
    turned.put(object(&id), 1400, "cy");
    case(
        "an objection under a consent room",
        turned.input(1300 + DAY, ana(), None),
        &|a| {
            assert_eq!(
                (state(a, &id), limit(a)),
                (State::NotInEffect(Why::Refused), Some(5))
            );
            assert_eq!(
                proposal(a, &id).refused,
                refused(Turned::Objection, &["cy"], 1400)
            );
            assert_eq!(a.procedure, Some(Procedure::Consent { days: 1 }));
        },
    );
    let mut wrong = House::majority();
    let b = body(json!({"at_once":2}));
    let id = wrong.put(lend_rule(&b, None), 1300, "ana");
    let [room, _] = placed(&id, &b);
    wrong.put(room, 1300, "ana");
    wrong.put(
        placed(&id, &body(json!({"at_once":9})))[1].clone(),
        1300,
        "ana",
    );
    case(
        "a value that isn't the one its rule names",
        wrong.input(1350, ana(), None),
        &|a| {
            assert_eq!(state(a, &id), State::NotInEffect(Why::Mismatch));
        },
    );
    out
}

/// The Airlock acceptance cases a house decision answers (airlock-checks.md): one judgment with its fingerprints;
/// the same request and evidence answering otherwise once a wait ends; a withdrawal; and a malformed question
/// refused before any rule is read.
fn airlock() -> Cases {
    let mut out: Cases = Vec::new();
    let mut h = House::consent();
    let id = h.propose(json!({"guests":false}), 1300, 1300, None);
    let before = h.input(1300 + DAY - 1, json!("guest"), None);
    let after = h.input(1300 + DAY, json!("guest"), None);
    let (b, a) = (ask(&before), ask(&after));
    assert_eq!(
        (b.verdict, b.deadline, &b.given),
        (Verdict::Permitted, Some(1300 + DAY), &Some(Given::Visit))
    );
    assert_eq!(a.verdict, Verdict::Refused(Reason::Guests));
    assert_eq!(
        (&b.request, &b.evidence),
        (&a.request, &a.evidence),
        "unchanged fingerprints, a different answer"
    );
    assert_eq!(state(&a, &id), State::Agreed);
    out.push(("a guest before the house's wait ends".into(), before, b));
    out.push(("the same guest once it ends".into(), after, a));
    let mut h = House::majority();
    let two = h.propose(json!({"members":["ana-key","bo-key"]}), 1300, 1300, None);
    h.put(agree(&two), 1400, "bo");
    let kept = h.input(1500, json!({"member":"bo-key"}), None);
    let one = h.propose(json!({"members":["ana-key"]}), 1600, 1600, Some(&two));
    h.put(agree(&one), 1700, "ana");
    h.put(agree(&one), 1700, "cy");
    let withdrawn = h.input(1800, json!({"member":"bo-key"}), None);
    let (k, w) = (ask(&kept), ask(&withdrawn));
    assert_eq!(
        (k.verdict, w.verdict),
        (Verdict::Permitted, Verdict::Refused(Reason::Members))
    );
    assert_ne!(k.evidence, w.evidence);
    out.push(("bo named by the house".into(), kept, k));
    out.push(("bo after the house names only ana".into(), withdrawn, w));
    let good = House::majority().input(1500, ana(), Some(1));
    // An operation within the lend: its shape is read, and until a house rule governs one it can't be judged.
    let mut operation = good.clone();
    let set =
        json!({"name":"set_hotend_temp","amount":{"value":300,"unit":"celsius"},"adjust":"down"});
    operation["question"]["operation"] = set;
    let a = ask(&operation);
    assert_eq!(a.verdict, Verdict::Unknown(Reason::Unsupported));
    out.push((
        "an operation no house rule governs yet".into(),
        operation.clone(),
        a,
    ));
    operation["question"]["operation"]["amount"]["value"] = json!(260.5);
    let a = ask(&operation);
    assert_eq!(a.verdict, Verdict::Refused(Reason::Malformed));
    out.push((
        "an operation's amount that is not whole".into(),
        operation,
        a,
    ));
    let malformed = [
        (
            "a count that is NaN, as JSON writes it",
            "/question/count",
            json!(null),
        ),
        (
            "a count that is not a number",
            "/question/count",
            json!("1"),
        ),
        ("a count that is not whole", "/question/count", json!(1.5)),
        ("a count below zero", "/question/count", json!(-1)),
        (
            "a question with no one asking",
            "/question/who",
            Value::Null,
        ),
        (
            "a question with a field it doesn't read",
            "/question/celsius",
            json!(300),
        ),
        ("no clock", "/at", Value::Null),
    ];
    for (name, at, v) in malformed {
        let mut input = good.clone();
        let (parent, field) = at.rsplit_once('/').unwrap();
        let o = input
            .pointer_mut(parent)
            .and_then(Value::as_object_mut)
            .unwrap();
        if v.is_null() && field != "count" {
            o.remove(field);
        } else {
            o.insert(field.into(), v);
        }
        let a = ask(&input);
        assert_eq!(
            (a.verdict, &a.offer, a.evidence.as_ref()),
            (Verdict::Refused(Reason::Malformed), &None, None),
            "{name}"
        );
        out.push((name.into(), input, a));
    }
    out
}

fn check(file: &str, cases: Cases) {
    let path = format!(
        "{}/tests/conformance/{file}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let written: Vec<Value> = (cases.iter())
        .map(|(name, input, answer)| json!({"name":name,"input":input,"answer":answer}))
        .collect();
    if std::env::var_os("CONFORMANCE_BLESS").is_some() {
        let text = serde_json::to_string_pretty(&written).unwrap() + "\n";
        std::fs::write(&path, text).unwrap();
    }
    let kept: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(kept.len(), written.len(), "{file}: one vector per case");
    for (k, w) in kept.iter().zip(&written) {
        let name = &k["name"];
        assert_eq!(
            k["input"], w["input"],
            "{file} {name}: the input is the one this story builds"
        );
        let answer: Value = serde_json::from_str(&decide_json(&k["input"].to_string())).unwrap();
        assert_eq!(
            answer, k["answer"],
            "{file} {name}: decide answers as the vector says"
        );
    }
}

#[test]
fn the_reviewers_page_inputs_answer_as_the_vectors_say() {
    check("pages", pages());
}

/// An older page's entry that could name either of two acts (the review's rule for forks): every reading judged, a
/// question answered where they all agree, unsure only where they don't; never dropped, never picked by order.
fn unsure() -> Cases {
    let mut out: Cases = Vec::new();
    let mut case = |name: &str, input: Value, check: &dyn Fn(&Answer)| {
        let a = ask(&input);
        check(&a);
        out.push((name.into(), input, a));
    };
    let mut h = House::majority();
    let films2 = h.propose(json!({"lend":"films","at_once":2}), 1300, 1300, None);
    let also2 = h.propose(json!({"lend":"films","at_once":2}), 1305, 1305, None);
    let films3 = h.propose(json!({"lend":"films","at_once":3}), 1310, 1310, None);
    let music = h.propose(json!({"lend":"music","at_once":2}), 1320, 1320, None);
    let games = h.propose(json!({"lend":"games","at_once":3}), 1330, 1330, None);
    let yes = |id: &str| act(agree(id), 1400, "bo");
    let torn = |h: &House, of: [&str; 2]| House {
        acts: h.acts.clone(),
        complete: true,
        unsure: vec![of.map(yes).to_vec()],
    };
    let other = torn(&h, [&music, &games]);
    case(
        "a yes to one of two rules for other lends leaves this one as it was",
        other.input(1500, ana(), None),
        &|a| {
            assert_eq!((a.verdict, limit(a)), (Verdict::Permitted, Some(5)));
            assert_eq!(
                (state(a, &music), state(a, &games), state(a, &films2)),
                (State::Unsure, State::Unsure, State::Proposed)
            );
        },
    );
    case(
        "a yes to one of two rules that set films alike",
        torn(&h, [&films2, &also2]).input(1500, ana(), None),
        &|a| {
            assert_eq!((a.verdict, limit(a)), (Verdict::Permitted, Some(2)));
        },
    );
    let common = torn(&h, [&films2, &films3]);
    let answer = ask(&common.input(1500, ana(), None));
    case(
        "a yes to one of two rules that set films differently",
        common.input(1500, ana(), None),
        &|a| {
            assert_eq!(
                (a.verdict, &a.offer),
                (Verdict::Unknown(Reason::Unsure), &None)
            );
        },
    );
    case(
        "the same, the readings given the other way round",
        torn(&h, [&films3, &films2]).input(1500, ana(), None),
        &|a| {
            assert_eq!(a.verdict, answer.verdict);
            assert_eq!(a.proposals, answer.proposals);
        },
    );
    let mut music_asked = common.input(1500, ana(), None);
    music_asked["question"]["lend"] = json!("music");
    case("the same yes, asked of music", music_asked, &|a| {
        assert_eq!((a.verdict, limit(a)), (Verdict::Permitted, Some(5)))
    });
    let mut settled = House {
        acts: h.acts.clone(),
        complete: true,
        unsure: vec![],
    };
    settled.acts.push(yes(&films3));
    case(
        "once it is told, it is answered",
        settled.input(1500, ana(), None),
        &|a| {
            assert_eq!((a.verdict, limit(a)), (Verdict::Permitted, Some(3)));
        },
    );
    let mut asked = House::majority();
    asked.acts.truncate(2);
    let room = asked.acts[1].id.to_string();
    let tune = asked.propose(json!({"lend":"music","at_once":2}), 1300, 1300, None);
    let later = asked.propose(json!({"lend":"films","at_once":2}), 1500, 1500, None);
    asked.put(agree(&later), 1600, "bo");
    let adoption = torn(&asked, [&room, &tune]);
    case(
        "a yes that could be the house agreeing to set limits",
        adoption.input(1700, ana(), None),
        &|a| {
            assert_eq!(a.verdict, Verdict::Unknown(Reason::Unsure));
            let unsure = Adoption::CantTell {
                reason: Doubt::Unsure,
            };
            assert_eq!((a.adoption, state(a, &later)), (unsure, State::Unsure));
            assert_eq!(motion(&a.opt_in, &room).state, State::Unsure);
        },
    );
    // A yes that is either to the opt-in, adopting it at 1200, or to a rule for music, leaving cy's yes to adopt it
    // at 1300: adopted under both, when not known. A films rule filed at 1250 counts only under the first.
    let mut when = House::majority();
    when.acts.truncate(2);
    let room = when.acts[1].id.to_string();
    let tune = when.propose(json!({"lend":"music","at_once":2}), 1150, 1150, None);
    when.put(agree(&room), 1300, "cy");
    let either = act(agree(&room), 1200, "bo");
    let other = act(agree(&tune), 1200, "bo");
    let timing = |h: &House| House {
        acts: h.acts.clone(),
        complete: true,
        unsure: vec![vec![either.clone(), other.clone()]],
    };
    let uncertain = Adoption::AdoptedTimingUncertain {
        earliest: 1200,
        latest: 1300,
    };
    case(
        "adopted under every reading, at different times; films asked alike",
        timing(&when).input(1500, ana(), None),
        &|a| {
            assert_eq!(
                (a.verdict, limit(a), a.adoption),
                (Verdict::Permitted, Some(5), uncertain)
            );
        },
    );
    let films = when.propose(json!({"lend":"films","at_once":2}), 1250, 1250, None);
    when.put(agree(&films), 1400, "bo");
    case(
        "adopted under every reading, at different times; a films rule filed between counts under one",
        timing(&when).input(1500, ana(), None),
        &|a| {
            assert_eq!(
                (a.verdict, &a.offer, a.adoption),
                (Verdict::Unknown(Reason::Unsure), &None, uncertain)
            );
            assert_eq!(state(a, &films), State::Unsure);
        },
    );
    // Seven entries of two readings each are 128 readings, past the 64 judged: none is, and that is said.
    let mut many = torn(&h, [&music, &games]);
    many.unsure = (1..=7)
        .map(|s| {
            [&music, &games]
                .map(|id| act(agree(id), 1400 + s, "bo"))
                .to_vec()
        })
        .collect();
    case(
        "more readings than are judged",
        many.input(1500, ana(), None),
        &|a| {
            let limit = Adoption::CantTell {
                reason: Doubt::Limit,
            };
            assert_eq!(
                (a.verdict, &a.offer, a.adoption),
                (Verdict::Unknown(Reason::Limit), &None, limit)
            );
        },
    );
    let mut quiet = House::consent();
    let a2 = quiet.propose(json!({"lend":"films","at_once":2}), 1300, 1300, None);
    let tune = quiet.propose(json!({"lend":"music","at_once":2}), 1310, 1310, None);
    quiet.unsure = vec![vec![
        act(object(&a2), 1400, "cy"),
        act(object(&tune), 1400, "cy"),
    ]];
    case(
        "an objection to one of two rules is never dropped",
        quiet.input(1300 + DAY + 20, ana(), None),
        &|a| {
            assert_eq!(a.verdict, Verdict::Unknown(Reason::Unsure));
        },
    );
    out
}

#[test]
fn the_unsure_cases_answer_as_the_vectors_say() {
    check("unsure", unsure());
}

fn motion<'a>(motions: &'a [Motion], act: &str) -> &'a Motion {
    motions.iter().find(|m| m.act == act).expect("its motion")
}

/// What a surface says of the house's own arrangements (HOUSE_ACCESS_WORK "What decide() doesn't give yet"): its
/// agreement to set limits, taking a rule away, how it decides, who turned a rule down, and how many more yeses
/// carry one, from whom.
fn arrangements() -> Cases {
    let mut out: Cases = Vec::new();
    let mut case = |name: &str, input: Value, check: &dyn Fn(&Answer)| {
        let a = ask(&input);
        check(&a);
        out.push((name.into(), input, a));
    };
    // A house deciding by `root`, ana putting it to agree to set limits, lend rules then decided by most of it.
    let unopted = |root: Value| {
        let mut h = House::majority();
        h.acts.clear();
        h.put(decide(root), 1000, "ana");
        let id = h.put(opt_in(json!({"rule":"majority"})), 1100, "ana");
        (h, id)
    };
    let (h, id) = unopted(json!({"rule":"majority"}));
    case(
        "an agreement to set limits nobody has answered yet",
        h.input(1150, ana(), None),
        &|a| {
            assert_eq!((a.adoption, &a.procedure), (Adoption::NotAdopted, &None));
            let m = motion(&a.opt_in, &id);
            assert_eq!(
                (m.state, &m.electorate, &m.unanswered, m.deadline),
                (
                    State::Proposed,
                    &keys(&["ana", "bo", "cy"]),
                    &keys(&["bo", "cy"]),
                    None
                )
            );
            assert_eq!(
                (&m.sets, &m.needs),
                (&Some(Procedure::Majority), &needs(1, &["bo", "cy"]))
            );
        },
    );
    let (h, id) = unopted(json!({"rule":"consent","days":2}));
    case(
        "an agreement to set limits waiting out a house's quiet days",
        h.input(1150, ana(), None),
        &|a| {
            let m = motion(&a.opt_in, &id);
            assert_eq!(
                (m.state, m.deadline, &m.needs, &m.unanswered),
                (
                    State::Proposed,
                    Some(1100 + 2 * DAY),
                    &None,
                    &keys(&["bo", "cy"])
                )
            );
        },
    );
    let (mut h, id) = unopted(json!({"rule":"majority"}));
    h.put(against(&id), 1200, "bo");
    h.put(against(&id), 1210, "cy");
    case(
        "an agreement to set limits most of the house said no to",
        h.input(1300, ana(), None),
        &|a| {
            let m = motion(&a.opt_in, &id);
            assert_eq!(
                (m.state, &m.refused),
                (
                    State::NotInEffect(Why::Refused),
                    &refused(Turned::CantCarry, &["bo", "cy"], 1210)
                )
            );
            assert_eq!(a.adoption, Adoption::NotAdopted);
        },
    );
    case(
        "an agreement to set limits, once it holds",
        House::majority().input(1300, ana(), None),
        &|a| {
            let m = &a.opt_in[..];
            assert_eq!(m.len(), 1, "only the one that started it");
            assert_eq!(
                (m[0].state, m[0].since, &m[0].unanswered),
                (State::Agreed, Some(1200), &vec![])
            );
        },
    );
    // A rule agreed, then ana putting it to the house to take it away.
    let mut h = House::majority();
    let rule = h.propose(json!({"at_once":2}), 1300, 1300, None);
    h.put(agree(&rule), 1400, "bo");
    let removal = h.put(retract(&rule), 1500, "ana");
    case(
        "taking a rule away, nobody answered yet",
        h.input(1600, ana(), None),
        &|a| {
            let m = motion(&a.removals, &removal);
            assert_eq!(
                (m.state, m.rule.as_deref(), m.filed),
                (State::Proposed, Some(rule.as_str()), Some(1500))
            );
            assert_eq!(
                (&m.electorate, &m.unanswered, &m.needs),
                (
                    &keys(&["ana", "bo", "cy"]),
                    &keys(&["bo", "cy"]),
                    &needs(1, &["bo", "cy"])
                )
            );
            assert_eq!((state(a, &rule), limit(a)), (State::Agreed, Some(2)));
        },
    );
    h.put(agree(&removal), 1600, "cy");
    case(
        "taking a rule away, agreed",
        h.input(1700, ana(), None),
        &|a| {
            let m = motion(&a.removals, &removal);
            assert_eq!((m.state, m.since), (State::Agreed, Some(1600)));
            assert_eq!(
                (state(a, &rule), limit(a)),
                (State::NotInEffect(Why::Withdrawn), Some(5))
            );
        },
    );
    let mut h = House::consent();
    let rule = h.propose(json!({"at_once":2}), 1300, 1300, None);
    let removal = h.put(retract(&rule), 1300 + DAY + 10, "ana");
    case(
        "taking a rule away under a consent room",
        h.input(1300 + DAY + 20, ana(), None),
        &|a| {
            let m = motion(&a.removals, &removal);
            assert_eq!(
                (m.state, m.deadline, &m.needs),
                (State::Proposed, Some(1300 + 2 * DAY + 10), &None)
            );
        },
    );
    let mut h = House::majority();
    let rule = h.propose(json!({"at_once":2}), 1300, 1300, None);
    case(
        "a rule nobody has answered: one more yes, from either",
        h.input(1350, ana(), None),
        &|a| {
            assert_eq!(proposal(a, &rule).needs, needs(1, &["bo", "cy"]));
        },
    );
    h.put(against(&rule), 1400, "bo");
    case(
        "a rule one person said no to: one more yes, from the other",
        h.input(1450, ana(), None),
        &|a| {
            let p = proposal(a, &rule);
            assert_eq!(
                (p.state, &p.unanswered, &p.needs),
                (State::Proposed, &keys(&["cy"]), &needs(1, &["cy"]))
            );
        },
    );
    h.put(against(&rule), 1500, "cy");
    case(
        "a rule most of the house said no to",
        h.input(1600, ana(), None),
        &|a| {
            let p = proposal(a, &rule);
            assert_eq!(
                (p.state, &p.refused, &p.needs),
                (
                    State::NotInEffect(Why::Refused),
                    &refused(Turned::CantCarry, &["bo", "cy"], 1500),
                    &None
                )
            );
        },
    );
    // Lend rules decided jointly by bo and cy: both yeses, from them alone.
    let mut h = House::new(json!({"rule":"joint","holders":["human:bo-key","human:cy-key"]}));
    let rule = h.propose(json!({"at_once":2}), 1300, 1300, None);
    case(
        "a rule two named people decide: two more yeses, from them",
        h.input(1400, ana(), None),
        &|a| {
            let joint = Procedure::Joint {
                people: keys(&["bo", "cy"]),
            };
            assert_eq!(a.procedure, Some(joint));
            assert_eq!(proposal(a, &rule).needs, needs(2, &["bo", "cy"]));
        },
    );
    h.put(agree(&rule), 1400, "bo");
    case(
        "the same, once one of them said yes",
        h.input(1500, ana(), None),
        &|a| {
            assert_eq!(proposal(a, &rule).needs, needs(1, &["cy"]));
        },
    );
    out
}

#[test]
fn the_arrangements_answer_as_the_vectors_say() {
    check("arrangements", arrangements());
}

#[test]
fn the_doors_cases_answer_as_the_vectors_say() {
    check("door", door());
}

#[test]
fn airlocks_cases_answer_as_the_vectors_say() {
    check("airlock", airlock());
}

/// The curator run (HOUSE_ACCESS_WORK "Who can change the catalogue?"), as the door asks it at each step: house A,
/// whose appointments take effect on its decision, and house B, on the appointee's acceptance of that exact
/// appointment; Ada's offer of up to three days of `feature` on films; B's ceiling of two, raised to four; B's
/// withdrawal and fresh appointment, an earlier acceptance replayed; and revisions that must never combine.
fn curator() -> Cases {
    let mut out: Cases = Vec::new();
    let mut case = |name: &str, input: Value, check: &dyn Fn(&Answer)| {
        let a = ask(&input);
        check(&a);
        out.push((name.into(), input, a));
    };
    let refused = |r: Reason| move |a: &Answer| assert_eq!(a.verdict, Verdict::Refused(r), "{a:?}");
    let permitted = |active: Value| {
        let active: Active = serde_json::from_value(active).unwrap();
        move |a: &Answer| {
            let given = Given::Standing {
                member: "kim-key".into(),
                active: vec![active.clone()],
            };
            assert_eq!((a.verdict, &a.given), (Verdict::Permitted, &Some(given)));
        }
    };
    let instead = |r: Reason, days: i64| {
        move |a: &Answer| {
            let most = Amount {
                value: days,
                unit: "days".into(),
            };
            assert_eq!((a.verdict, &a.instead), (Verdict::Refused(r), &Some(most)));
        }
    };
    let seats = |a: &Answer| -> (Vec<String>, Vec<String>) {
        let role: &Role = &a.roles[0];
        let who = |s: &[Appointed]| s.iter().map(|s| s.member.clone()).collect();
        (who(&role.holders), who(&role.awaiting))
    };

    // House B: appointments take effect once their appointee accepts them.
    let mut b = curators();
    let office_b = carried(&mut b, office(&["feature"], "on_acceptance"), 1300, None);
    let two = carried(&mut b, ceiling(2), 1400, None);
    case(
        "B: an edit kept for curators before anyone is appointed: nobody may",
        operate(&b, 1450, "bo", 1, &[]),
        &|a| {
            refused(Reason::NobodyHolds)(a);
            let role = &a.roles[0];
            assert_eq!(
                (role.takes_effect, role.office.as_str()),
                (TakesEffect::OnAcceptance, office_b.as_str())
            );
            assert_eq!(seats(a), (vec![], vec![]));
        },
    );
    let kim_b = carried(&mut b, appoint("kim", &office_b), 1500, None);
    // Her own yes to it is a vote, never her acceptance.
    b.put(agree(&kim_b), 1515, "kim");
    case(
        "B: chosen, her vote cast, the role taken up, not yet accepted",
        operate(&b, 1600, "kim", 1, &[took(&kim_b)]),
        &|a| {
            refused(Reason::AwaitingAcceptance)(a);
            assert_eq!(seats(a), (vec![], keys(&["kim"])));
            assert_eq!(a.given, None);
        },
    );
    let yes_b = b.put(accepts(&kim_b), 1700, "kim");
    case(
        "B: accepted, not taken up in this session",
        operate(&b, 1800, "kim", 1, &[]),
        &|a| {
            refused(Reason::NotActivated)(a);
            assert_eq!(seats(a), (keys(&["kim"]), vec![]));
        },
    );
    case(
        "B: taken up before she accepted, the same session once she has",
        operate(&b, 1800, "kim", 1, &[took(&kim_b)]),
        &|a| {
            refused(Reason::StaleActivation)(a);
            let held = &a.roles[0].holders[0];
            assert_eq!(held.accepted.as_deref(), Some(yes_b.as_str()));
        },
    );
    case(
        "B: accepted and taken up: one day",
        operate(&b, 1800, "kim", 1, &[took_after(&kim_b, &yes_b)]),
        &permitted(took_after(&kim_b, &yes_b)),
    );
    case(
        "B: two days, the house's ceiling",
        operate(&b, 1800, "kim", 2, &[took_after(&kim_b, &yes_b)]),
        &permitted(took_after(&kim_b, &yes_b)),
    );
    case(
        "B: three days, over the house's two",
        operate(&b, 1800, "kim", 3, &[took_after(&kim_b, &yes_b)]),
        &instead(Reason::OverHouse, 2),
    );
    carried(&mut b, ceiling(4), 1900, Some(&two));
    case(
        "B: raised to four, three days",
        operate(&b, 2000, "kim", 3, &[took_after(&kim_b, &yes_b)]),
        &|a| {
            permitted(took_after(&kim_b, &yes_b))(a);
            assert_eq!(a.roles[0].ceilings[0].most.value, 4);
        },
    );
    case(
        "B: four days, over Ada's three",
        operate(&b, 2000, "kim", 4, &[took_after(&kim_b, &yes_b)]),
        &instead(Reason::OverLender, 3),
    );
    let removal = b.put(retract(&kim_b), 2100, "ana");
    b.put(agree(&removal), 2110, "bo");
    b.put(agree(&removal), 2120, "cy");
    case(
        "B: withdrawn: the paused edit, resumed in the open session",
        operate(&b, 2200, "kim", 1, &[took_after(&kim_b, &yes_b)]),
        &|a| {
            refused(Reason::Withdrawn)(a);
            assert_eq!(state(a, &kim_b), State::NotInEffect(Why::Withdrawn));
        },
    );
    case(
        "B: no curator: another member",
        operate(&b, 2200, "bo", 1, &[]),
        &refused(Reason::NobodyHolds),
    );
    case(
        "B: withdrawn, Kim still watches",
        watch(&b, 2200, "kim"),
        &|a| assert_eq!(a.verdict, Verdict::Permitted),
    );
    let again = carried(&mut b, appoint("kim", &office_b), 2300, None);
    // Her earlier acceptance, sent again.
    b.put(accepts(&kim_b), 2350, "kim");
    case(
        "B: chosen afresh, her earlier acceptance replayed",
        operate(&b, 2400, "kim", 1, &[took(&again)]),
        &|a| {
            refused(Reason::AwaitingAcceptance)(a);
            assert_eq!(seats(a), (vec![], keys(&["kim"])));
        },
    );
    let yes_again = b.put(accepts(&again), 2500, "kim");
    case(
        "B: accepted afresh, the role taken up under the withdrawn appointment",
        operate(&b, 2600, "kim", 1, &[took_after(&kim_b, &yes_b)]),
        &refused(Reason::StaleActivation),
    );
    case(
        "B: accepted afresh and taken up afresh: one day",
        operate(&b, 2600, "kim", 1, &[took_after(&again, &yes_again)]),
        &permitted(took_after(&again, &yes_again)),
    );

    // Withdrawn while B waits on her: a late acceptance revives nothing.
    let mut late = curators();
    let office_late = carried(&mut late, office(&["feature"], "on_acceptance"), 1300, None);
    let chosen = carried(&mut late, appoint("kim", &office_late), 1500, None);
    let removal = late.put(retract(&chosen), 1600, "ana");
    late.put(agree(&removal), 1610, "bo");
    late.put(agree(&removal), 1620, "cy");
    late.put(accepts(&chosen), 1700, "kim");
    case(
        "B: withdrawn while awaiting her, then accepted late",
        operate(&late, 1800, "kim", 1, &[took(&chosen)]),
        &refused(Reason::Withdrawn),
    );

    // House A: appointments take effect once the house agrees them.
    let mut a = curators();
    let office_a = carried(&mut a, office(&["feature"], "on_decision"), 1300, None);
    let kim_a = carried(&mut a, appoint("kim", &office_a), 1500, None);
    case(
        "A: appointed, not taken up in this session",
        operate(&a, 1600, "kim", 1, &[]),
        &|x| {
            refused(Reason::NotActivated)(x);
            assert_eq!(seats(x), (keys(&["kim"]), vec![]));
            assert_eq!(x.roles[0].takes_effect, TakesEffect::OnDecision);
        },
    );
    case(
        "A: taken up: one day",
        operate(&a, 1600, "kim", 1, &[took(&kim_a)]),
        &permitted(took(&kim_a)),
    );
    case(
        "A: a separate two-day edit, Ada's ceiling the only one",
        operate(&a, 2200, "kim", 2, &[took(&kim_a)]),
        &permitted(took(&kim_a)),
    );
    case(
        "A: four days, over Ada's three",
        operate(&a, 2200, "kim", 4, &[took(&kim_a)]),
        &instead(Reason::OverLender, 3),
    );
    case(
        "A: another member, naming Kim's appointment",
        operate(&a, 1600, "bo", 1, &[took(&kim_a)]),
        &refused(Reason::NotAppointed),
    );
    let mut guest = operate(&a, 1600, "kim", 1, &[took(&kim_a)]);
    guest["question"]["who"] = json!("guest");
    case("A: a guest", guest, &refused(Reason::NotAppointed));
    let mut lender = operate(&a, 1600, "kim", 9, &[]);
    lender["question"]["who"] = json!("lender");
    case("A: Ada's own use", lender, &|x| {
        assert_eq!(x.verdict, Verdict::Inapplicable)
    });
    let mut hours = operate(&a, 1600, "kim", 1, &[took(&kim_a)]);
    hours["question"]["operation"]["amount"]["unit"] = json!("hours");
    case(
        "A: an amount in another unit than Ada's",
        hours,
        &refused(Reason::Malformed),
    );
    let mut none = operate(&a, 1600, "kim", 1, &[took(&kim_a)]);
    none["question"]["operation"]
        .as_object_mut()
        .unwrap()
        .remove("amount");
    case("A: no amount", none, &refused(Reason::Malformed));

    // Mixed revisions (HOUSE_ACCESS_WORK proof case 1): revision A has Kim as curator and curators can't feature;
    // revision B has curators feature. No join of A's appointment, acceptance or role taken up with B permits.
    let revision_a = |takes: &str| {
        let mut h = curators();
        let office = carried(&mut h, office(&[], takes), 1300, None);
        let kim = carried(&mut h, appoint("kim", &office), 1400, None);
        if takes == "on_acceptance" {
            h.put(accepts(&kim), 1450, "kim");
        }
        (h, office, kim)
    };
    let (h, _, kim) = revision_a("on_decision");
    case(
        "mixed: under A, curators can't feature",
        operate(&h, 1500, "kim", 1, &[took(&kim)]),
        &|x| assert_eq!(x.verdict, Verdict::Unknown(Reason::Unsupported)),
    );
    let (mut h, old, kim) = revision_a("on_decision");
    replace(
        &mut h,
        office(&["feature"], "on_decision"),
        1600,
        &[&old, &kim],
    );
    case(
        "mixed: A replaced by B at once, the role taken up under A",
        operate(&h, 1700, "kim", 1, &[took(&kim)]),
        &|x| {
            refused(Reason::Withdrawn)(x);
            assert_eq!(seats(x), (vec![], vec![]));
        },
    );
    let (mut h, old, kim) = revision_a("on_decision");
    let office_new = replace(&mut h, office(&["feature"], "on_decision"), 1600, &[&old]);
    case(
        "mixed: the office replaced alone, the appointment under A left in force",
        operate(&h, 1700, "kim", 1, &[took(&kim)]),
        &|x| {
            refused(Reason::MixedRevisions)(x);
            assert_eq!(seats(x), (vec![], vec![]));
        },
    );
    case(
        "mixed: the same, another member",
        operate(&h, 1700, "bo", 1, &[]),
        &refused(Reason::NobodyHolds),
    );
    let fresh = carried(&mut h, appoint("kim", &office_new), 1800, None);
    case(
        "mixed: appointed under B, the role taken up under A",
        operate(&h, 1900, "kim", 1, &[took(&kim)]),
        &refused(Reason::StaleActivation),
    );
    case(
        "mixed: appointed under B, taken up under B",
        operate(&h, 1900, "kim", 1, &[took(&fresh)]),
        &permitted(took(&fresh)),
    );
    let (mut h, old, _) = revision_a("on_acceptance");
    let office_new = replace(&mut h, office(&["feature"], "on_acceptance"), 1600, &[&old]);
    let fresh = carried(&mut h, appoint("kim", &office_new), 1700, None);
    case(
        "mixed: appointed under B, accepted only under A",
        operate(&h, 1800, "kim", 1, &[took(&fresh)]),
        &|x| {
            refused(Reason::AwaitingAcceptance)(x);
            assert_eq!(seats(x), (vec![], keys(&["kim"])));
        },
    );
    out
}

/// A house of ana, bo, cy and kim deciding by most of it, three of four, opted in.
fn curators() -> House {
    let mut h = House::majority();
    let opt_in = h.acts[1].id.to_string();
    h.put(agree(&opt_in), 1210, "cy");
    h
}
/// `b` put by ana at `at`, replacing `old` if any, carried by bo's and cy's yeses.
fn carried(h: &mut House, b: Value, at: i64, old: Option<&str>) -> String {
    let id = h.propose(b, at, at, old);
    h.put(agree(&id), at + 10, "bo");
    h.put(agree(&id), at + 20, "cy");
    id
}
/// `b` put by ana at `at` in place of every one of `old` at once, carried as [`carried`].
fn replace(h: &mut House, b: Value, at: i64, old: &[&str]) -> String {
    let b = body(b);
    let p = pin(LEND_TERMS, &b);
    let id = h.put(
        json!({"op":"supersede","text":"A lend rule","old":old,"rationale":p}),
        at,
        "ana",
    );
    for v in placed(&id, &b) {
        h.put(v, at, "ana");
    }
    h.put(agree(&id), at + 10, "bo");
    h.put(agree(&id), at + 20, "cy");
    id
}
fn office(operations: &[&str], takes_effect: &str) -> Value {
    json!({"lend":"films","office":{"role":"curator","operations":operations,"takes_effect":takes_effect}})
}
fn taken_up(operations: &[&str], takes_effect: &str, takes_up: &str) -> Value {
    let mut v = office(operations, takes_effect);
    v["office"]["takes_up"] = json!(takes_up);
    v
}
fn ceiling(days: i64) -> Value {
    json!({"lend":"films","ceiling":{"operation":"feature","most":{"value":days,"unit":"days"}}})
}
fn appoint(member: &str, under: &str) -> Value {
    json!({"appoint":{"role":"curator","member":format!("{member}-key"),"under":under}})
}
fn accepts(appointment: &str) -> Value {
    json!({"op":ACCEPTS,"appointment":appointment})
}
/// `who` of the four asking at `at` to use films, Ada offering at most three days of `feature`.
fn watch(h: &House, at: i64, who: &str) -> Value {
    let mut input = h.input(at, json!({ "member": format!("{who}-key") }), None);
    input["slice"]["members"] = json!(members(&["ana", "bo", "cy", "kim"]));
    let most = json!([{"operation":"feature","most":{"value":3,"unit":"days"}}]);
    input["question"]["offer"]["operations"] = most;
    input
}
/// The same, asking to feature the film for `days`, with the role taken up under each of `active` this session.
/// The curator role taken up under `appointment`.
fn took(appointment: &str) -> Value {
    json!({"role":"curator","appointment":appointment})
}
/// The curator role named by the change itself ("as curator"), no appointment.
fn as_curator() -> Value {
    json!({"role":"curator"})
}
/// The same, once its appointee's acceptance `accepted` made it effective.
fn took_after(appointment: &str, accepted: &str) -> Value {
    json!({"role":"curator","appointment":appointment,"accepted":accepted})
}
fn operate(h: &House, at: i64, who: &str, days: i64, active: &[Value]) -> Value {
    let mut input = watch(h, at, who);
    input["question"]["operation"] =
        json!({"name":"feature","amount":{"value":days,"unit":"days"},"adjust":"never"});
    if !active.is_empty() {
        input["question"]["active"] = json!(active);
    }
    input
}

#[test]
fn the_curator_run_answers_as_the_vectors_say() {
    check("curator", curator());
}

/// Taking a role up (operator direction, 15 December): by default the change itself names the role it is made under
/// ("as curator") and decide stands it on the appointment held now; a house may opt out, holding being enough. The
/// curator run's five steps under the default for A and B, the same request unnamed, and a house that opted out.
fn taking_up() -> Cases {
    let mut out: Cases = Vec::new();
    let mut case = |name: &str, input: Value, check: &dyn Fn(&Answer)| {
        let a = ask(&input);
        check(&a);
        out.push((name.into(), input, a));
    };
    let refused = |r: Reason| move |a: &Answer| assert_eq!(a.verdict, Verdict::Refused(r), "{a:?}");
    // Permitted, standing on exactly the appointment (and acceptance) Kim holds the role by when asked.
    let on = |appointment: &str, accepted: Option<&str>| {
        let active = Active {
            role: "curator".into(),
            appointment: Some(appointment.into()),
            accepted: accepted.map(String::from),
        };
        move |a: &Answer| {
            let given = Given::Standing {
                member: "kim-key".into(),
                active: vec![active.clone()],
            };
            assert_eq!(
                (a.verdict, &a.given),
                (Verdict::Permitted, &Some(given)),
                "{a:?}"
            );
        }
    };
    let instead = |r: Reason, days: i64| {
        move |a: &Answer| {
            assert_eq!(a.verdict, Verdict::Refused(r));
            assert_eq!(a.instead.as_ref().map(|m| m.value), Some(days));
        }
    };
    let named = [as_curator()];

    // 1. Appoint. A and B each keep the edit for curators, neither naming how it is taken up.
    let mut a = curators();
    let office_a = carried(&mut a, office(&["feature"], "on_decision"), 1300, None);
    let mut b = curators();
    let office_b = carried(&mut b, office(&["feature"], "on_acceptance"), 1300, None);
    let two = carried(&mut b, ceiling(2), 1400, None);
    case(
        "1 A: kept for curators, nobody appointed, the edit as curator",
        operate(&a, 1350, "kim", 1, &named),
        &|x| {
            refused(Reason::NobodyHolds)(x);
            assert_eq!(x.roles[0].takes_up, TakesUp::WithEachChange);
        },
    );
    let kim_a = carried(&mut a, appoint("kim", &office_a), 1500, None);
    let kim_b = carried(&mut b, appoint("kim", &office_b), 1500, None);
    case(
        "1 A: appointed, the edit not made as curator",
        operate(&a, 1600, "kim", 1, &[]),
        &refused(Reason::NotActivated),
    );
    // 2. Show the difference.
    case(
        "2 A: the edit as curator: one day",
        operate(&a, 1600, "kim", 1, &named),
        &on(&kim_a, None),
    );
    case(
        "2 B: appointed, not yet accepted, the edit as curator",
        operate(&b, 1600, "kim", 1, &named),
        &refused(Reason::AwaitingAcceptance),
    );
    case(
        "2 B: appointed, not yet accepted, the edit not made as curator",
        operate(&b, 1600, "kim", 1, &[]),
        &refused(Reason::AwaitingAcceptance),
    );
    let yes_b = b.put(accepts(&kim_b), 1700, "kim");
    case(
        "2 B: accepted, the edit not made as curator",
        operate(&b, 1800, "kim", 1, &[]),
        &refused(Reason::NotActivated),
    );
    case(
        "2 B: accepted, the edit as curator: one day",
        operate(&b, 1800, "kim", 1, &named),
        &on(&kim_b, Some(&yes_b)),
    );
    // 3. Limit.
    case(
        "3 B: two days as curator, the house's ceiling",
        operate(&b, 1800, "kim", 2, &named),
        &on(&kim_b, Some(&yes_b)),
    );
    case(
        "3 B: three days as curator, over the house's two",
        operate(&b, 1800, "kim", 3, &named),
        &instead(Reason::OverHouse, 2),
    );
    carried(&mut b, ceiling(4), 1900, Some(&two));
    case(
        "3 B: raised to four, three days as curator",
        operate(&b, 2000, "kim", 3, &named),
        &on(&kim_b, Some(&yes_b)),
    );
    case(
        "3 B: four days as curator, over Ada's three",
        operate(&b, 2000, "kim", 4, &named),
        &instead(Reason::OverLender, 3),
    );
    // 4. Withdraw.
    let removal = b.put(retract(&kim_b), 2100, "ana");
    b.put(agree(&removal), 2110, "bo");
    b.put(agree(&removal), 2120, "cy");
    case(
        "4 B: withdrawn, the paused edit as curator resumed",
        operate(&b, 2200, "kim", 1, &named),
        &refused(Reason::Withdrawn),
    );
    case(
        "4 B: no curator, another member's edit as curator",
        operate(&b, 2200, "bo", 1, &named),
        &refused(Reason::NobodyHolds),
    );
    case(
        "4 B: withdrawn, Kim still watches",
        watch(&b, 2200, "kim"),
        &|x| assert_eq!(x.verdict, Verdict::Permitted),
    );
    case(
        "4 A: a separate two-day edit as curator",
        operate(&a, 2200, "kim", 2, &named),
        &on(&kim_a, None),
    );
    // 5. Resolve.
    let again = carried(&mut b, appoint("kim", &office_b), 2300, None);
    b.put(accepts(&kim_b), 2350, "kim");
    case(
        "5 B: chosen afresh, her earlier acceptance replayed, the edit as curator",
        operate(&b, 2400, "kim", 1, &named),
        &refused(Reason::AwaitingAcceptance),
    );
    let yes_again = b.put(accepts(&again), 2500, "kim");
    case(
        "5 B: accepted afresh, the edit as curator stands on the fresh appointment",
        operate(&b, 2600, "kim", 1, &named),
        &on(&again, Some(&yes_again)),
    );
    case(
        "5 B: accepted afresh, a session's take-up under the withdrawn appointment",
        operate(&b, 2600, "kim", 1, &[took_after(&kim_b, &yes_b)]),
        &refused(Reason::StaleActivation),
    );
    case(
        "5 B: accepted afresh, the role taken up in the session under the fresh appointment",
        operate(&b, 2600, "kim", 1, &[took_after(&again, &yes_again)]),
        &on(&again, Some(&yes_again)),
    );
    let mut unbound = operate(&b, 2600, "kim", 1, &[]);
    unbound["question"]["active"] = json!([{"role":"curator","accepted":yes_again}]);
    case(
        "an acceptance named without its appointment",
        unbound,
        &refused(Reason::Malformed),
    );

    // The default named: the same as left out.
    let mut said = curators();
    let office_said = carried(
        &mut said,
        taken_up(&["feature"], "on_decision", "with_each_change"),
        1300,
        None,
    );
    let kim_said = carried(&mut said, appoint("kim", &office_said), 1500, None);
    case(
        "with each change, said: the edit not made as curator",
        operate(&said, 1600, "kim", 1, &[]),
        &refused(Reason::NotActivated),
    );
    case(
        "with each change, said: the edit as curator",
        operate(&said, 1600, "kim", 1, &named),
        &on(&kim_said, None),
    );

    // A house that opted out: holding the role is enough.
    let mut h = curators();
    let office_h = carried(
        &mut h,
        taken_up(&["feature"], "on_acceptance", "holding"),
        1300,
        None,
    );
    let kim_h = carried(&mut h, appoint("kim", &office_h), 1500, None);
    case(
        "holding: appointed, not yet accepted, the edit unnamed",
        operate(&h, 1600, "kim", 1, &[]),
        &|x| {
            refused(Reason::AwaitingAcceptance)(x);
            assert_eq!(x.roles[0].takes_up, TakesUp::Holding);
        },
    );
    let yes_h = h.put(accepts(&kim_h), 1700, "kim");
    case(
        "holding: accepted, the edit unnamed: one day",
        operate(&h, 1800, "kim", 1, &[]),
        &on(&kim_h, Some(&yes_h)),
    );
    case(
        "holding: accepted, the edit as curator: one day",
        operate(&h, 1800, "kim", 1, &named),
        &on(&kim_h, Some(&yes_h)),
    );
    case(
        "holding: accepted, a session's take-up from before she accepted",
        operate(&h, 1800, "kim", 1, &[took(&kim_h)]),
        &on(&kim_h, Some(&yes_h)),
    );
    case(
        "holding: another member, unnamed",
        operate(&h, 1800, "bo", 1, &[]),
        &refused(Reason::NotAppointed),
    );
    case(
        "holding: over Ada's three, unnamed",
        operate(&h, 1800, "kim", 4, &[]),
        &instead(Reason::OverLender, 3),
    );
    let twice = carried(&mut h, appoint("kim", &office_h), 1900, None);
    let yes_twice = h.put(accepts(&twice), 1950, "kim");
    case(
        "holding: held by two appointments, the edit unnamed",
        operate(&h, 2000, "kim", 1, &[]),
        &|x| {
            refused(Reason::NotActivated)(x);
            assert_eq!(x.roles[0].holders.len(), 2);
        },
    );
    case(
        "holding: held by two appointments, the edit as curator",
        operate(&h, 2000, "kim", 1, &named),
        &|x| {
            let first = &x.roles[0].holders[0];
            let (id, yes) = if first.appointment == kim_h {
                (&kim_h, &yes_h)
            } else {
                (&twice, &yes_twice)
            };
            on(id, Some(yes))(x);
        },
    );
    let removal = h.put(retract(&kim_h), 2100, "ana");
    h.put(agree(&removal), 2110, "bo");
    h.put(agree(&removal), 2120, "cy");
    case(
        "holding: one of the two withdrawn, the edit unnamed",
        operate(&h, 2200, "kim", 1, &[]),
        &on(&twice, Some(&yes_twice)),
    );
    let removal = h.put(retract(&twice), 2300, "ana");
    h.put(agree(&removal), 2310, "bo");
    h.put(agree(&removal), 2320, "cy");
    case(
        "holding: both withdrawn, the edit unnamed",
        operate(&h, 2400, "kim", 1, &[]),
        &refused(Reason::Withdrawn),
    );

    // A way of taking a role up this build doesn't know: the office can't be followed, never read as the default.
    let mut odd = curators();
    let office_odd = carried(
        &mut odd,
        taken_up(&["feature"], "on_decision", "once_per_session"),
        1300,
        None,
    );
    carried(&mut odd, appoint("kim", &office_odd), 1500, None);
    case(
        "a way of taking it up this build can't read",
        operate(&odd, 1600, "kim", 1, &named),
        &|x| {
            refused(Reason::Unreadable)(x);
            assert_eq!(x.unreadable, vec![office_odd.clone()]);
        },
    );
    out
}

#[test]
fn taking_a_role_up_answers_as_the_vectors_say() {
    check("taking_up", taking_up());
}

#[test]
fn an_answer_reads_back_as_itself() {
    for (_, _, a) in pages()
        .into_iter()
        .chain(door())
        .chain(airlock())
        .chain(unsure())
        .chain(arrangements())
        .chain(curator())
        .chain(taking_up())
        .chain(access_model())
    {
        let text = serde_json::to_string(&a).unwrap();
        assert_eq!(serde_json::from_str::<Answer>(&text).unwrap(), a);
        assert!(a.request.len() == 64 && a.request.bytes().all(|b| b.is_ascii_hexdigit()));
    }
}

/// A house's raw record, read and decided as svrngs's door did (`tests/conformance/entries.json`): each case is a
/// record svrngs's own tests handed its door (crates/svrngs-node/src/door/house*_tests.rs, tests/door/house.rs and
/// curator.rs @052c72d04), with the answer `record_json` gives, of which each part named in `door` is what the door
/// itself made of it, and `forgotten` what it answered once what it remembered was lost. `CONFORMANCE_BLESS=1` writes
/// each answer, never a part the door said: those must already be the same.
#[test]
fn a_houses_record_reads_and_decides_as_svrngs_did() {
    let path = format!(
        "{}/tests/conformance/entries.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let mut cases: Vec<Value> =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let bless = std::env::var_os("CONFORMANCE_BLESS").is_some();
    let mut said = BTreeMap::<String, usize>::new();
    for case in &mut cases {
        let name = case["name"].clone();
        let got: Value = serde_json::from_str(&record_json(&case["input"].to_string())).unwrap();
        for part in case["door"].as_array().unwrap() {
            let part = part.as_str().unwrap();
            assert_eq!(
                got["ok"][part], case["answer"]["ok"][part],
                "{name}: {part} is the door's"
            );
            *said
                .entry(format!("{} {part}", case["input"]["call"]))
                .or_default() += 1;
        }
        if bless {
            case["answer"] = got.clone();
        }
        assert_eq!(
            got, case["answer"],
            "{name}: record_json answers as the vector says"
        );
        // What the door said once what it remembered was lost: Unread for a house it knew, else its answer.
        if let Some(lost) = case.get("forgotten") {
            let mut answer: Answer = serde_json::from_value(got["ok"]["answer"].clone()).unwrap();
            let caution = serde_json::from_value(case["input"]["caution"].clone()).unwrap();
            let next = serde_json::from_value(got["ok"]["remembered"].clone()).unwrap();
            forgotten(&mut answer, caution, &next);
            assert_eq!(
                serde_json::to_value(&answer).unwrap(),
                *lost,
                "{name}: the door's answer, its memory lost"
            );
            *said.entry("forgotten".into()).or_default() += 1;
        }
        // What the door verified of who asks, and each role as it sent it: a permission stands on it, or is malformed.
        for stood in case
            .get("stood")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let mut answer: Answer = serde_json::from_value(got["ok"]["answer"].clone()).unwrap();
            answer.given = serde_json::from_value(stood["given"].clone()).unwrap();
            let who: Who = serde_json::from_value(stood["who"].clone()).unwrap();
            let sent: Vec<Active> = serde_json::from_value(stood["sent"].clone()).unwrap();
            let holds = answer.stand_on(&who, &sent);
            assert_eq!(holds, stood["holds"], "{name}: {stood}");
            if !holds {
                assert_eq!(
                    (answer.verdict, answer.offer),
                    (Verdict::Unknown(Reason::Malformed), None),
                    "{name}"
                );
            }
            *said.entry("stood".into()).or_default() += 1;
        }
    }
    if bless {
        let lines: Vec<String> = cases.iter().map(Value::to_string).collect();
        std::fs::write(&path, format!("[\n{}\n]\n", lines.join(",\n"))).unwrap();
    }
    for part in [
        "\"read\" slice",
        "\"read\" whose",
        "\"decide\" answer",
        "\"decide\" caught",
        "\"decide\" remembered",
        "forgotten",
        "stood",
    ] {
        assert!(
            said.get(part).is_some_and(|n| *n > 0),
            "the door's {part} is checked: {said:?}"
        );
    }
}

/// A role is held by whom decide names, for the operations its office keeps, and the roles a standing names are what a
/// later check asks under (svrngs door/governed.rs): the curator run's answers, as curator.json keeps them.
#[test]
fn a_role_is_held_by_whom_the_answer_names() {
    let path = format!(
        "{}/tests/conformance/curator.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let cases: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let answer = |name: &str| -> Answer {
        let case = cases.iter().find(|c| c["name"] == name).expect(name);
        serde_json::from_value(case["answer"].clone()).unwrap()
    };
    let kim = answer("B: accepted and taken up: one day");
    assert!(kim.holds("kim-key", "feature", None));
    assert!(kim.holds("kim-key", "feature", Some("curator")));
    assert!(
        !kim.holds("kim-key", "feature", Some("host")),
        "another role named"
    );
    assert!(
        !kim.holds("kim-key", "list", None),
        "an operation no office keeps"
    );
    assert!(
        !kim.holds("ana-key", "feature", None),
        "a member who holds nothing"
    );
    assert!(!answer("B: withdrawn, Kim still watches").holds("kim-key", "feature", None));
    let given = kim.given.clone().unwrap();
    let Given::Standing { active, .. } = &given else {
        panic!("a standing")
    };
    assert_eq!(given.active(), Some(&active[..]));
    assert_eq!(Given::Visit.active(), None);
}

/// An office for `role` keeping `operations` within films, appointments taking effect once the house agrees them.
/// An office for `role` keeping `operations` within films, its role granting them alone, as the House rules page
/// writes one now; appointments to it take effect once the house agrees them.
fn office_of(role: &str, operations: &[&str]) -> Value {
    let mut v = office_written_before(role, operations);
    v["office"]["grant"] = json!("alone");
    v
}
/// The same office as written before alternatives, with no `grant`: one joint grant with every other such office.
fn office_written_before(role: &str, operations: &[&str]) -> Value {
    json!({"lend":"films","office":{"role":role,"operations":operations,"takes_effect":"on_decision"}})
}
fn appoint_to(role: &str, member: &str, under: &str) -> Value {
    json!({"appoint":{"role":role,"member":format!("{member}-key"),"under":under}})
}
/// `who` of ana, bo, cy, kim and dee asking at `at` to use films for `operation`, under each role of `active` named
/// by the change itself; Ada offers at most three days of `feature`.
fn under(h: &House, at: i64, who: &str, operation: Value, active: &[&str]) -> Value {
    let mut input = watch(h, at, who);
    input["slice"]["members"] = json!(members(&["ana", "bo", "cy", "kim", "dee"]));
    input["question"]["operation"] = operation;
    if !active.is_empty() {
        let named: Vec<Value> = active.iter().map(|r| json!({ "role": r })).collect();
        input["question"]["active"] = json!(named);
    }
    input
}
fn feature(days: i64) -> Value {
    json!({"name":"feature","amount":{"value":days,"unit":"days"},"adjust":"never"})
}

/// The access model's hard cases (svrn-docs ACCESS_MODEL.md, HOUSE_ACCESS_WORK "Hard cases for the access model"):
/// within one house, any one role taken up that keeps an operation is enough (Core RBAC's CheckAccess); a house that
/// wants several roles at once says so apart, and only all of them taken up together pass. The lender's ceiling binds
/// either way, and two roles held by one person are still one person.
fn access_model() -> Cases {
    let mut out: Cases = Vec::new();
    let mut case = |name: &str, input: Value, check: &dyn Fn(&Answer)| {
        let a = ask(&input);
        check(&a);
        out.push((name.into(), input, a));
    };
    let refused = |r: Reason| move |a: &Answer| assert_eq!(a.verdict, Verdict::Refused(r), "{a:?}");
    // Permitted, standing on exactly these roles, each by role alone resolved to the appointment held now, in the
    // order their offices are kept.
    let on = |who: &'static str, roles: &[(&'static str, String)]| {
        let mut active: Vec<Active> = (roles.iter())
            .map(|(r, a)| Active {
                role: (*r).into(),
                appointment: Some(a.clone()),
                accepted: None,
            })
            .collect();
        active.sort_by(|x, y| x.role.cmp(&y.role));
        move |a: &Answer| {
            let mut stood = a.given.clone();
            if let Some(Given::Standing { active, .. }) = &mut stood {
                active.sort_by(|x, y| x.role.cmp(&y.role));
            }
            let given = Given::Standing {
                member: format!("{who}-key"),
                active: active.clone(),
            };
            assert_eq!(
                (a.verdict, &stood),
                (Verdict::Permitted, &Some(given)),
                "{a:?}"
            );
        }
    };

    // Either of us can cover the shift: Kim holds curator and editor, each keeping the edit on its own.
    let mut either = curators();
    let curator = carried(&mut either, office_of("curator", &["feature"]), 1300, None);
    let editor = carried(&mut either, office_of("editor", &["feature"]), 1400, None);
    let kim_c = carried(
        &mut either,
        appoint_to("curator", "kim", &curator),
        1500,
        None,
    );
    let kim_e = carried(
        &mut either,
        appoint_to("editor", "kim", &editor),
        1600,
        None,
    );
    case(
        "either: Kim takes up neither role",
        under(&either, 1700, "kim", feature(1), &[]),
        &refused(Reason::NotActivated),
    );
    case(
        "either: Kim as curator alone",
        under(&either, 1700, "kim", feature(1), &["curator"]),
        &on("kim", &[("curator", kim_c.clone())]),
    );
    case(
        "either: Kim as editor alone",
        under(&either, 1700, "kim", feature(1), &["editor"]),
        &on("kim", &[("editor", kim_e.clone())]),
    );
    case(
        "either: Kim as both",
        under(&either, 1700, "kim", feature(1), &["curator", "editor"]),
        &on(
            "kim",
            &[("curator", kim_c.clone()), ("editor", kim_e.clone())],
        ),
    );
    case(
        "either: Kim as both, four days, over Ada's three",
        under(&either, 1700, "kim", feature(4), &["curator", "editor"]),
        &refused(Reason::OverLender),
    );
    // The same two offices as written before alternatives, no `grant`: their meaning is kept, both roles at once.
    let mut before = curators();
    let curator = carried(
        &mut before,
        office_written_before("curator", &["feature"]),
        1300,
        None,
    );
    let editor = carried(
        &mut before,
        office_written_before("editor", &["feature"]),
        1400,
        None,
    );
    let kim_c = carried(
        &mut before,
        appoint_to("curator", "kim", &curator),
        1500,
        None,
    );
    let kim_e = carried(
        &mut before,
        appoint_to("editor", "kim", &editor),
        1600,
        None,
    );
    case(
        "written before: Kim as curator alone",
        under(&before, 1700, "kim", feature(1), &["curator"]),
        &refused(Reason::NotActivated),
    );
    case(
        "written before: Kim as editor alone",
        under(&before, 1700, "kim", feature(1), &["editor"]),
        &refused(Reason::NotActivated),
    );
    case(
        "written before: Kim as both",
        under(&before, 1700, "kim", feature(1), &["curator", "editor"]),
        &on(
            "kim",
            &[("curator", kim_c.clone()), ("editor", kim_e.clone())],
        ),
    );
    // A house adds an office granting alone beside them: an alternative to their joint grant, which still holds.
    let host = carried(&mut before, office_of("host", &["feature"]), 1700, None);
    let dee_h = carried(&mut before, appoint_to("host", "dee", &host), 1800, None);
    case(
        "written before, a host added alone: Dee as host",
        under(&before, 1900, "dee", feature(1), &["host"]),
        &on("dee", &[("host", dee_h.clone())]),
    );
    case(
        "written before, a host added alone: Kim as curator alone",
        under(&before, 1900, "kim", feature(1), &["curator"]),
        &refused(Reason::NotActivated),
    );
    case(
        "written before, a host added alone: Kim as both",
        under(&before, 1900, "kim", feature(1), &["curator", "editor"]),
        &on(
            "kim",
            &[("curator", kim_c.clone()), ("editor", kim_e.clone())],
        ),
    );
    // Kim curator, Dee editor: adding Dee's grant leaves Kim's edit working, and each works alone.
    let mut shift = curators();
    let curator = carried(&mut shift, office_of("curator", &["feature"]), 1300, None);
    let kim_c = carried(
        &mut shift,
        appoint_to("curator", "kim", &curator),
        1400,
        None,
    );
    case(
        "shift: Kim as curator, before an editor",
        under(&shift, 1450, "kim", feature(1), &["curator"]),
        &on("kim", &[("curator", kim_c.clone())]),
    );
    let editor = carried(&mut shift, office_of("editor", &["feature"]), 1500, None);
    case(
        "shift: Ana, who holds neither, while nobody is editor",
        under(&shift, 1550, "ana", feature(1), &[]),
        &refused(Reason::NotAppointed),
    );
    let dee_e = carried(&mut shift, appoint_to("editor", "dee", &editor), 1600, None);
    case(
        "shift: Kim as curator, Dee now editor",
        under(&shift, 1700, "kim", feature(1), &["curator"]),
        &on("kim", &[("curator", kim_c.clone())]),
    );
    case(
        "shift: Dee as editor",
        under(&shift, 1700, "dee", feature(1), &["editor"]),
        &on("dee", &[("editor", dee_e.clone())]),
    );
    case(
        "shift: Dee names no role",
        under(&shift, 1700, "dee", feature(1), &[]),
        &refused(Reason::NotActivated),
    );
    // Only together: the same two offices, and the house requires both roles taken up at once for the edit.
    let mut both = curators();
    let curator = carried(&mut both, office_of("curator", &["feature"]), 1300, None);
    let editor = carried(&mut both, office_of("editor", &["feature"]), 1400, None);
    let kim_c = carried(
        &mut both,
        appoint_to("curator", "kim", &curator),
        1500,
        None,
    );
    let kim_e = carried(&mut both, appoint_to("editor", "kim", &editor), 1600, None);
    let together =
        json!({"lend":"films","together":{"operation":"feature","roles":["curator","editor"]}});
    carried(&mut both, together.clone(), 1650, None);
    case(
        "together: Kim takes up neither role",
        under(&both, 1700, "kim", feature(1), &[]),
        &refused(Reason::NotActivated),
    );
    case(
        "together: Kim as curator alone",
        under(&both, 1700, "kim", feature(1), &["curator"]),
        &refused(Reason::NotActivated),
    );
    case(
        "together: Kim as editor alone",
        under(&both, 1700, "kim", feature(1), &["editor"]),
        &refused(Reason::NotActivated),
    );
    case(
        "together: Kim as both",
        under(&both, 1700, "kim", feature(1), &["curator", "editor"]),
        &on(
            "kim",
            &[("curator", kim_c.clone()), ("editor", kim_e.clone())],
        ),
    );
    case(
        "together: Kim as both, four days, over Ada's three",
        under(&both, 1700, "kim", feature(4), &["curator", "editor"]),
        &refused(Reason::OverLender),
    );
    // Together, with the roles held by two people: Kim's curator and Dee's editor never make one asker's pair.
    let mut split = curators();
    let curator = carried(&mut split, office_of("curator", &["feature"]), 1300, None);
    let editor = carried(&mut split, office_of("editor", &["feature"]), 1400, None);
    carried(
        &mut split,
        appoint_to("curator", "kim", &curator),
        1500,
        None,
    );
    carried(&mut split, appoint_to("editor", "dee", &editor), 1600, None);
    carried(&mut split, together.clone(), 1650, None);
    case(
        "together: Kim as curator, Dee the editor",
        under(&split, 1700, "kim", feature(1), &["curator"]),
        &refused(Reason::NotAppointed),
    );

    // Listing the catalogue chooses no number: Ada's app declares `list` with no amount, `feature` with days.
    let mut listing = curators();
    let curator = carried(&mut listing, office_of("curator", &["feature"]), 1300, None);
    let editor = carried(&mut listing, office_of("editor", &["list"]), 1400, None);
    let kim_c = carried(
        &mut listing,
        appoint_to("curator", "kim", &curator),
        1500,
        None,
    );
    let kim_e = carried(
        &mut listing,
        appoint_to("editor", "kim", &editor),
        1600,
        None,
    );
    let declared = |mut input: Value| {
        input["question"]["offer"]["no_amount"] = json!(["list"]);
        input
    };
    let list = json!({"name":"list","adjust":"never"});
    case(
        "no amount: Kim lists as editor",
        declared(under(&listing, 1700, "kim", list.clone(), &["editor"])),
        &on("kim", &[("editor", kim_e.clone())]),
    );
    case(
        "no amount: Kim lists as curator alone",
        declared(under(&listing, 1700, "kim", list.clone(), &["curator"])),
        &refused(Reason::NotActivated),
    );
    case(
        "no amount: Kim lists as editor with a day",
        declared(under(
            &listing,
            1700,
            "kim",
            json!({"name":"list","amount":{"value":1,"unit":"days"},"adjust":"never"}),
            &["editor"],
        )),
        &refused(Reason::Malformed),
    );
    case(
        "no amount: Kim features as curator, no days",
        declared(under(
            &listing,
            1700,
            "kim",
            json!({"name":"feature","adjust":"never"}),
            &["curator"],
        )),
        &refused(Reason::Malformed),
    );
    case(
        "no amount: Kim features one day as curator",
        declared(under(&listing, 1700, "kim", feature(1), &["curator"])),
        &on("kim", &[("curator", kim_c.clone())]),
    );
    case(
        "no amount: Kim lists as editor, the app's declaration unsaid",
        under(&listing, 1700, "kim", list.clone(), &["editor"]),
        &refused(Reason::Malformed),
    );
    // I choose which roles I use: one session takes up both, another drops editor; only that one can't list.
    case(
        "sessions: Kim lists as curator and editor",
        declared(under(
            &listing,
            1700,
            "kim",
            list.clone(),
            &["curator", "editor"],
        )),
        &on("kim", &[("editor", kim_e.clone())]),
    );
    case(
        "sessions: Kim features as curator and editor",
        declared(under(
            &listing,
            1700,
            "kim",
            feature(1),
            &["curator", "editor"],
        )),
        &on("kim", &[("curator", kim_c.clone())]),
    );
    let most =
        json!({"lend":"films","ceiling":{"operation":"list","most":{"value":1,"unit":"days"}}});
    let capped = carried(&mut listing, most, 1800, None);
    case(
        "no amount: Kim lists as editor, a house ceiling on listing",
        declared(under(&listing, 1900, "kim", list.clone(), &["editor"])),
        &|x| {
            refused(Reason::Unreadable)(x);
            assert_eq!(x.unreadable, vec![capped.clone()]);
        },
    );

    // Every role a request is made under is one the asker holds, checked whole before any grant: Kim's curator alone
    // keeps the edit, but she can't ask it under a set naming Dee's editor too.
    let mut others = curators();
    let curator = carried(&mut others, office_of("curator", &["feature"]), 1300, None);
    let editor = carried(&mut others, office_of("editor", &["list"]), 1400, None);
    let kim_c = carried(
        &mut others,
        appoint_to("curator", "kim", &curator),
        1500,
        None,
    );
    let dee_e = carried(
        &mut others,
        appoint_to("editor", "dee", &editor),
        1600,
        None,
    );
    case(
        "whole set: Kim as curator",
        under(&others, 1700, "kim", feature(1), &["curator"]),
        &on("kim", &[("curator", kim_c.clone())]),
    );
    case(
        "whole set: Kim as curator and editor, Dee the editor",
        under(&others, 1700, "kim", feature(1), &["curator", "editor"]),
        &refused(Reason::NotAppointed),
    );
    case(
        "whole set: Kim as curator and host, a role this house has no office for",
        under(&others, 1700, "kim", feature(1), &["curator", "host"]),
        &refused(Reason::NotAppointed),
    );
    let mut theirs = under(&others, 1700, "kim", feature(1), &["curator"]);
    theirs["question"]["active"] =
        json!([{"role":"curator"},{"role":"editor","appointment":dee_e}]);
    case(
        "whole set: Kim as curator and under Dee's editor appointment",
        theirs,
        &refused(Reason::NotAppointed),
    );
    case(
        "whole set: Dee as editor and curator, Kim the curator",
        under(&others, 1700, "dee", feature(1), &["editor", "curator"]),
        &refused(Reason::NotAppointed),
    );

    // My powers stay with the catalogue I agreed to manage: Ana's films and Bo's films are two things under one name.
    let x = json!({"owner":"ana-key","id":"catalogue-1"});
    let y = json!({"owner":"bo-key","id":"catalogue-7"});
    let x_again = json!({"owner":"ana-key","id":"catalogue-2"});
    let of = |mut input: Value, name: &str, thing: Option<&Value>| {
        input["question"]["lend"] = json!(name);
        if let Some(t) = thing {
            input["question"]["thing"] = t.clone();
        }
        input
    };
    let mut kept = curators();
    let mut office = office_of("curator", &["feature"]);
    office["thing"] = x.clone();
    let curator = carried(&mut kept, office, 1300, None);
    let kim_c = carried(
        &mut kept,
        appoint_to("curator", "kim", &curator),
        1400,
        None,
    );
    let edit = |name: &str, thing: Option<&Value>| {
        of(
            under(&kept, 1500, "kim", feature(1), &["curator"]),
            name,
            thing,
        )
    };
    case(
        "identity: Kim's edit on Ana's films",
        edit("films", Some(&x)),
        &on("kim", &[("curator", kim_c.clone())]),
    );
    case(
        "identity: Kim's edit on Bo's films, the same name",
        edit("films", Some(&y)),
        &|a| assert_eq!(a.verdict, Verdict::Unknown(Reason::Unsupported)),
    );
    case(
        "identity: Kim's edit on Ana's films renamed",
        edit("cinema", Some(&x)),
        &on("kim", &[("curator", kim_c.clone())]),
    );
    case(
        "identity: Kim's edit on a new catalogue Ana put in its place, the same name",
        edit("films", Some(&x_again)),
        &|a| assert_eq!(a.verdict, Verdict::Unknown(Reason::Unsupported)),
    );
    case(
        "identity: Kim's edit, the surface saying no identity",
        edit("films", None),
        &|a| assert_eq!(a.verdict, Verdict::Unknown(Reason::Unidentified)),
    );
    let mut lender = of(under(&kept, 1500, "kim", feature(1), &[]), "films", None);
    lender["question"]["who"] = json!("lender");
    case(
        "identity: Ana's own use, the surface saying no identity",
        lender,
        &|a| assert_eq!(a.verdict, Verdict::Inapplicable),
    );
    // A narrowing by identity holds for that thing alone, under any name; one this build can't read shuts only it.
    let mut fewer = json!({"at_once":2});
    fewer["thing"] = x.clone();
    fewer["lend"] = json!("films");
    carried(&mut kept, fewer, 1600, None);
    let mut odd = json!({"lend":"films","guests":false,"spin":1});
    odd["thing"] = y.clone();
    let odd = carried(&mut kept, odd, 1700, None);
    let watching = |name: &str, thing: &Value| {
        let mut input = of(watch(&kept, 1800, "kim"), name, Some(thing));
        input["slice"]["members"] = json!(members(&["ana", "bo", "cy", "kim", "dee"]));
        input
    };
    case(
        "identity: Kim watches Ana's films, two at once",
        watching("films", &x),
        &|a| assert_eq!((a.verdict, limit(a)), (Verdict::Permitted, Some(2))),
    );
    case(
        "identity: Kim watches Ana's films renamed, two at once",
        watching("cinema", &x),
        &|a| assert_eq!((a.verdict, limit(a)), (Verdict::Permitted, Some(2))),
    );
    case(
        "identity: Kim watches Bo's films, a rule for it this build can't read",
        watching("films", &y),
        &|a| {
            assert_eq!(a.verdict, Verdict::Refused(Reason::Unreadable));
            assert_eq!(a.unreadable, vec![odd.clone()]);
        },
    );
    // A decision made by name keeps its name-wide scope: every thing lent as films, and nothing renamed away from it.
    let mut named = curators();
    let curator = carried(&mut named, office_of("curator", &["feature"]), 1300, None);
    let kim_n = carried(
        &mut named,
        appoint_to("curator", "kim", &curator),
        1400,
        None,
    );
    let by_name = |name: &str, thing: Option<&Value>| {
        of(
            under(&named, 1500, "kim", feature(1), &["curator"]),
            name,
            thing,
        )
    };
    case(
        "by name: Kim's edit on Ana's films",
        by_name("films", Some(&x)),
        &on("kim", &[("curator", kim_n.clone())]),
    );
    case(
        "by name: Kim's edit on Bo's films, the same name",
        by_name("films", Some(&y)),
        &on("kim", &[("curator", kim_n.clone())]),
    );
    case(
        "by name: Kim's edit on Ana's films renamed",
        by_name("cinema", Some(&x)),
        &|a| assert_eq!(a.verdict, Verdict::Unknown(Reason::Unsupported)),
    );
    case(
        "by name: Kim's edit, the surface saying no identity",
        by_name("films", None),
        &on("kim", &[("curator", kim_n.clone())]),
    );
    out
}

#[test]
fn the_access_model_answers_as_the_vectors_say() {
    check("access_model", access_model());
}

/// Records Eudoxia 6a69daa wrote and answered, replayed unchanged (`tests/conformance/written_before.json`, made by
/// that build's decide.js and canon): two offices with no `grant` keeping one operation still need both roles, so no
/// existing house's rights change unasked. Never blessed: each answer is the one 6a69daa gave.
#[test]
fn records_written_before_alternatives_answer_as_they_did() {
    let path = format!(
        "{}/tests/conformance/written_before.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let kept: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(kept.len(), 7);
    for k in &kept {
        let answer: Value = serde_json::from_str(&decide_json(&k["input"].to_string())).unwrap();
        assert_eq!(answer, k["answer"], "{}: as 6a69daa answered", k["name"]);
    }
    let alone = kept.iter().filter(|k| {
        let n = k["name"].as_str().unwrap();
        n.ends_with("as curator alone") || n.ends_with("as editor alone")
    });
    assert!(
        alone
            .map(|k| &k["answer"]["verdict"]["verdict"])
            .all(|v| v == "refused")
    );
}
