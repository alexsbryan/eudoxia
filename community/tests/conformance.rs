//! The conformance vectors every surface of a house's lend rules reproduces (HOUSE_ACCESS_WORK #9): the door, the
//! House rules page through `decide` built to JavaScript, and an app. Each case is built here from the acts the page
//! writes (svrngs apps/canon/house.js), its story's outcome asserted on its own terms, then compared with
//! `tests/conformance/*.json`, inputs and answers as JSON. `CONFORMANCE_BLESS=1` rewrites the files; the
//! assertions here still have to hold, so a blessed file never carries an answer the stories refuse.
use canon_core::{Act, ActKind};
use eudoxia::canon::pin;
use eudoxia_community::lend::house::{
    Adoption, Answer, Doubt, Field, Given, LEND_TERMS, Motion, Needs, Procedure, Proposal, Reason,
    Refusal, State, Turned, Verdict, Why, decide_json,
};
use serde_json::{Map, Value, json};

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

#[test]
fn an_answer_reads_back_as_itself() {
    for (_, _, a) in pages()
        .into_iter()
        .chain(door())
        .chain(airlock())
        .chain(unsure())
        .chain(arrangements())
    {
        let text = serde_json::to_string(&a).unwrap();
        assert_eq!(serde_json::from_str::<Answer>(&text).unwrap(), a);
        assert!(a.request.len() == 64 && a.request.bytes().all(|b| b.is_ascii_hexdigit()));
    }
}
