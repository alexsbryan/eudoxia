//! Mild first: a sanction is a setting the group decided, held to the ladder it adopted, counted by canon's own ladder
//! on the member and the rule's every wording, of what was in force when the breach happened, since their last repair
//! then: the next rung answers a new breach, never a second decision on the same one. The door and the page agree.
mod house;
use eudoxia::Principal;
use eudoxia_community::group::{
    self, Active, Amount, Asked, Decision, Declared, GroupState, Job, Ladder, Offer, Reason,
    Repair, Rung, Sanction, Severity, Standing, Starts, State, Step, Takes, ThingId, Use, Value,
    Who, Why,
    door::{self, Answer, Comes, Gives, Kind, Lend, Part, Refused, Sent, Stated, Using},
};
use house::{DAY, House, key, proposal, state_of};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

const PEOPLE: [&str; 4] = ["ana", "bo", "dana", "kim"];
const VERB: &str = "print";

fn printer() -> ThingId {
    ThingId("ana-key/printer".into())
}

/// The house's rule, carried by Kim and Ana's yeses and Bo's at 1100.
fn rule(h: &mut House) -> String {
    let id = h.put(
        json!({"op":"assert","text":"Leave the printer cool and clean."}),
        1100,
        "kim",
    );
    h.yeses(&id, 1101, &["ana", "bo"]);
    id
}

/// The ladder the house adopts at 1200: a word, then up to a week paused, then up to thirty days.
fn ladder(h: &mut House) -> String {
    let rungs = vec![
        Rung {
            step: Severity::Word,
            days: None,
        },
        Rung {
            step: Severity::Pause,
            days: Some(7),
        },
        Rung {
            step: Severity::Pause,
            days: Some(30),
        },
    ];
    let id = h.propose(None, Value::Ladder(Ladder { rungs }), 1200, "kim");
    h.yeses(&id, 1201, &["ana", "bo"]);
    id
}

/// `step` on `who` for breaking the rule `cites` at `breach`.
fn sanction(cites: &str, who: &str, breach: i64, step: Step) -> Value {
    Value::Sanction(Sanction {
        person: key(who),
        cites: cites.into(),
        breach,
        thing: printer(),
        step,
    })
}

/// `value` put by Kim at `at` and carried by Ana's and Bo's yeses a second later.
fn agree(h: &mut House, value: Value, at: i64) -> String {
    let id = h.propose(None, value, at, "kim");
    h.yeses(&id, at + 1, &["ana", "bo"]);
    id
}

fn lend() -> Lend {
    giving(&[])
}

/// The lend, giving the group every question of `kinds` beyond its door and its turns.
fn giving(kinds: &[Kind]) -> Lend {
    let ops = BTreeMap::from([(
        VERB.to_string(),
        Declared::Amount {
            unit: "celsius".into(),
            most: Some(300),
        },
    )]);
    Lend {
        lender: key("ana"),
        resource: printer().0,
        offer: Offer {
            thing: printer(),
            at_once: None,
            guests: true,
            ops,
        },
        requires: BTreeSet::new(),
        narrows: ["g1".to_string()].into(),
        gives: [(
            "g1".to_string(),
            Gives {
                kinds: kinds.iter().copied().collect(),
                acts: BTreeSet::new(),
            },
        )]
        .into(),
    }
}

fn principal() -> Principal {
    let seed = [7u8; 32];
    let key = ed25519_dalek::SigningKey::from_bytes(&seed).verifying_key();
    Principal::new(key.to_bytes()).unwrap()
}

/// `who`'s print at `celsius`.
fn sent(who: &str, celsius: i64) -> Sent {
    Sent {
        person: key(who),
        principal: principal(),
        comes: Comes::Member,
        verb: VERB.into(),
        amount: Some(Stated {
            name: "temperature".into(),
            unit: "celsius".into(),
            value: celsius,
        }),
        using: Using::default(),
        jobs: vec![],
    }
}

fn at_door(s: &GroupState, who: &str, celsius: i64, kinds: &[Kind]) -> Answer {
    door::answer(s, &giving(kinds), &sent(who, celsius), "g1")
}

/// What a page asks of the same print: under the printing job every member holds, agreed at 1300.
fn on_page(s: &GroupState, who: &str, celsius: i64) -> Decision {
    let use_ = Use {
        who: Who::Member(key(who)),
        thing: printer(),
        jobs: vec![Active {
            job: "printing".into(),
            seat: None,
            accepted: None,
        }],
        op: Some(Asked {
            key: None,
            op: VERB.into(),
            amount: Some(Amount {
                value: celsius,
                unit: "celsius".into(),
            }),
        }),
    };
    group::check(s, &lend().offer, &use_)
}

/// Printing, a job taken up by holding it, and a seat in it for every member.
fn printing(h: &mut House) {
    let job = Value::Job(Job {
        thing: Some(printer()),
        name: "printing".into(),
        may: [VERB.to_string()].into(),
        starts: Starts::OnDecision,
        takes: Takes::Held,
    });
    let job = agree(h, job, 1300);
    for (i, p) in PEOPLE.iter().enumerate() {
        let seat = Value::Seat(group::Seat {
            job: job.clone(),
            member: key(p),
        });
        agree(h, seat, 1310 + 10 * i as i64);
    }
}

fn refused_by(a: &Answer) -> Vec<(String, Part)> {
    match a {
        Answer::No { why } => why
            .iter()
            .filter_map(|r| match r {
                Refused::Setting { act, part } => Some((act.clone(), *part)),
                _ => None,
            })
            .collect(),
        _ => vec![],
    }
}

fn denied(d: &Decision) -> Option<Reason> {
    match d {
        Decision::Refused { reason, .. } => Some(*reason),
        _ => None,
    }
}

const PAUSE: Kind = Kind::Sanction;

/// Dana leaves the printer hot and the house agrees a word. On day 3, after the word, she leaves it hot again: thirty
/// days paused is agreed but never comes into force, her ladder allowing a second breach a week; a week is; the door
/// refuses Dana's print citing it, and the rules page says the same; on day 12 she is let in by the recheck alone; her
/// repair is agreed, and a sanction for her next breach starts at a word again.
#[test]
fn dana_leaves_the_printer_hot() {
    let mut h = House::new(&PEOPLE);
    let rule = rule(&mut h);
    ladder(&mut h);
    printing(&mut h);
    let word = agree(&mut h, sanction(&rule, "dana", DAY - 600, Step::Word), DAY);
    let month = Step::Pause { until: 34 * DAY };
    let month = agree(&mut h, sanction(&rule, "dana", 3 * DAY, month), 4 * DAY);
    let week = Step::Pause { until: 12 * DAY };
    let week = agree(&mut h, sanction(&rule, "dana", 3 * DAY, week), 5 * DAY);

    let s = h.state(6 * DAY);
    assert_eq!(state_of(&s, &word), State::Agreed);
    assert_eq!(state_of(&s, &month), State::NotInEffect(Why::Harsher));
    let second = Rung {
        step: Severity::Pause,
        days: Some(7),
    };
    let allows = proposal(&s, &month)
        .allows
        .clone()
        .map(|a| (a.counted, a.rung));
    assert_eq!(
        allows,
        Some((vec![word.clone()], second.clone())),
        "a breach after the word allows a week"
    );
    assert_eq!(state_of(&s, &week), State::Agreed);
    assert_eq!(s.recheck, Some(12 * DAY), "read again when the week ends");

    assert_eq!(
        refused_by(&at_door(&s, "dana", 200, &[PAUSE])),
        vec![(week.clone(), Part::Sanction)]
    );
    assert_eq!(denied(&on_page(&s, "dana", 200)), Some(Reason::Sanctioned));
    assert!(matches!(
        at_door(&s, "bo", 200, &[PAUSE]),
        Answer::Yes { .. }
    ));
    assert_eq!(denied(&on_page(&s, "bo", 200)), None);

    // The same record read on day 12: the week is over, nothing more written.
    let s = h.state(12 * DAY);
    assert_eq!(state_of(&s, &week), State::NotInEffect(Why::Lapsed));
    assert!(matches!(
        at_door(&s, "dana", 200, &[PAUSE]),
        Answer::Yes { .. }
    ));
    assert_eq!(denied(&on_page(&s, "dana", 200)), None);

    let repair = Value::Repair(Repair {
        person: key("dana"),
        cites: rule.clone(),
    });
    let repair = h.propose(None, repair, 14 * DAY, "dana");
    h.yeses(&repair, 14 * DAY + 1, &["ana", "bo"]);
    let again = Step::Pause { until: 21 * DAY };
    let again = agree(&mut h, sanction(&rule, "dana", 19 * DAY, again), 20 * DAY);
    let s = h.state(20 * DAY + 10);
    assert_eq!(state_of(&s, &repair), State::Agreed);
    assert_eq!(state_of(&s, &again), State::NotInEffect(Why::Harsher));
    let first = Rung {
        step: Severity::Word,
        days: None,
    };
    let allows = proposal(&s, &again)
        .allows
        .clone()
        .map(|a| (a.counted.len(), a.rung));
    assert_eq!(allows, Some((0, first)), "after the repair, a word again");
}

/// The rule reworded after the word (a replacement, so a new id) keeps its ladder: the next sanction, citing the new
/// wording, counts the word on the old one.
#[test]
fn a_reworded_rule_keeps_its_ladder() {
    let mut h = House::new(&PEOPLE);
    let old = rule(&mut h);
    ladder(&mut h);
    let word = agree(&mut h, sanction(&old, "dana", DAY - 600, Step::Word), DAY);
    let v = json!({"op":"supersede","old":[old],"text":"Leave the printer cool, clean and empty.","rationale":""});
    let new = h.put(v, 2 * DAY, "kim");
    h.yeses(&new, 2 * DAY + 1, &["ana", "bo"]);
    let month = Step::Pause { until: 40 * DAY };
    let month = agree(&mut h, sanction(&new, "dana", 3 * DAY, month), 4 * DAY);
    let s = h.state(5 * DAY);
    assert_eq!(state_of(&s, &month), State::NotInEffect(Why::Harsher));
    let counted = proposal(&s, &month).allows.clone().map(|a| a.counted);
    assert_eq!(counted, Some(vec![word]));
}

/// A sanction is only ever on a member: on a guest's visit key it is words, said and never decided.
#[test]
fn a_sanction_on_a_guest_key_is_words() {
    let mut h = House::new(&PEOPLE);
    let rule = rule(&mut h);
    ladder(&mut h);
    let guest = agree(
        &mut h,
        sanction(&rule, "visit-7f3a", DAY - 600, Step::Word),
        DAY,
    );
    let s = h.state(2 * DAY);
    assert_eq!(state_of(&s, &guest), State::NotInEffect(Why::NotMember));
}

/// With no ladder in force a sanction the house agreed is said, never enforced: the door lets Dana in and says why the
/// pause doesn't bind, and the page agrees.
#[test]
fn with_no_ladder_a_sanction_is_said_never_enforced() {
    let mut h = House::new(&PEOPLE);
    let rule = rule(&mut h);
    printing(&mut h);
    let pause = Step::Pause { until: 9 * DAY };
    let pause = agree(&mut h, sanction(&rule, "dana", DAY - 600, pause), DAY);
    let s = h.state(2 * DAY);
    assert_eq!(state_of(&s, &pause), State::NotInEffect(Why::NoLadder));
    let held = s.views[0].settings.iter().find(|x| x.act == pause).unwrap();
    assert_eq!(held.standing, Standing::Said);
    assert!(matches!(
        at_door(&s, "dana", 200, &[PAUSE]),
        Answer::Yes { .. }
    ));
    assert_eq!(denied(&on_page(&s, "dana", 200)), None);
}

/// A repair resets the count, never a sanction in force: the pause stands until its own end.
#[test]
fn a_repair_never_ends_a_sanction_in_force() {
    let mut h = House::new(&PEOPLE);
    let rule = rule(&mut h);
    ladder(&mut h);
    agree(&mut h, sanction(&rule, "dana", DAY - 600, Step::Word), DAY);
    let pause = Step::Pause { until: 9 * DAY };
    let pause = agree(&mut h, sanction(&rule, "dana", 2 * DAY, pause), 3 * DAY);
    let repair = Value::Repair(Repair {
        person: key("dana"),
        cites: rule,
    });
    agree(&mut h, repair, 4 * DAY);
    let s = h.state(5 * DAY);
    assert_eq!(state_of(&s, &pause), State::Agreed);
    assert_eq!(
        refused_by(&at_door(&s, "dana", 200, &[PAUSE])),
        vec![(pause, Part::Sanction)]
    );
}

/// A lower most refuses only over it, at the door and on the page alike; on a lend that gives no sanction, by an owner
/// who never said yes to this one, the door lets Dana in and says the sanction it didn't bind.
#[test]
fn a_lower_most_refuses_over_it_and_binds_only_where_the_layer_says() {
    let mut h = House::new(&PEOPLE);
    let rule = rule(&mut h);
    ladder(&mut h);
    printing(&mut h);
    agree(&mut h, sanction(&rule, "dana", DAY - 600, Step::Word), DAY);
    let most = BTreeMap::from([(
        VERB.to_string(),
        Amount {
            value: 220,
            unit: "celsius".into(),
        },
    )]);
    let lower = Step::Lower {
        most,
        until: 8 * DAY,
    };
    let lower = agree(
        &mut h,
        sanction(&rule, "dana", 2 * DAY - 600, lower),
        2 * DAY,
    );
    let s = h.state(3 * DAY);
    assert_eq!(state_of(&s, &lower), State::Agreed);
    assert!(matches!(
        at_door(&s, "dana", 210, &[PAUSE]),
        Answer::Yes {
            most: Some(220),
            ..
        }
    ));
    assert_eq!(denied(&on_page(&s, "dana", 210)), None);
    assert_eq!(
        refused_by(&at_door(&s, "dana", 240, &[PAUSE])),
        vec![(lower.clone(), Part::Sanction)]
    );
    assert_eq!(denied(&on_page(&s, "dana", 240)), Some(Reason::Sanctioned));
    // Ana said yes to the lower most, so on her lend it binds; on Lee's, who never did, it is said.
    let lees = Lend {
        lender: key("lee"),
        ..giving(&[])
    };
    let on_lees = door::answer(&s, &lees, &sent("dana", 240), "g1");
    assert!(matches!(on_lees, Answer::Yes { .. }), "{on_lees:?}");
    let states = BTreeMap::from([("g1".to_string(), s)]);
    let built = door::door(&lees, &states, &sent("dana", 240), 3 * DAY).unwrap();
    let said: Vec<_> = built
        .walk
        .said
        .iter()
        .map(|u| (u.act.clone(), u.part))
        .collect();
    assert!(said.contains(&(lower, Part::Sanction)), "{said:?}");
}

const HOUR: i64 = 3_600;

/// A word, then a week paused agreed an hour later for `second`: on the record read at the end of that day.
fn word_then_week(h: &mut House, rule: &str, second: i64) -> (String, String, GroupState) {
    let word = agree(h, sanction(rule, "dana", DAY, Step::Word), DAY + HOUR);
    let week = Step::Pause { until: 7 * DAY };
    let week = agree(h, sanction(rule, "dana", second, week), DAY + 2 * HOUR);
    let s = h.state(DAY + 3 * HOUR);
    (word, week, s)
}

/// One breach, two decisions: a word agreed, and an hour later, nothing new broken, a week paused for the same breach.
/// Dana had no sanction in force when it happened, so the pause is held to the first rung and never comes into force.
#[test]
fn a_second_decision_on_one_breach_is_no_harsher_than_the_first() {
    let mut h = House::new(&PEOPLE);
    let rule = rule(&mut h);
    let ladder = ladder(&mut h);
    printing(&mut h);
    let (word, week, s) = word_then_week(&mut h, &rule, DAY);
    assert_eq!(state_of(&s, &word), State::Agreed);
    assert_eq!(state_of(&s, &week), State::NotInEffect(Why::Harsher));
    let first = Rung {
        step: Severity::Word,
        days: None,
    };
    let allows = proposal(&s, &week).allows.clone();
    let why = allows.map(|a| (a.counted, a.ladder, a.rung));
    assert_eq!(why, Some((vec![], ladder, first)), "nothing in force then");
    assert!(matches!(
        at_door(&s, "dana", 200, &[PAUSE]),
        Answer::Yes { .. }
    ));
    assert_eq!(denied(&on_page(&s, "dana", 200)), None);
}

/// The same hour, but Dana leaves the printer hot again after the word came into force: a second breach, so the
/// second rung, and the week stands.
#[test]
fn a_breach_after_the_word_reaches_the_next_rung() {
    let mut h = House::new(&PEOPLE);
    let rule = rule(&mut h);
    ladder(&mut h);
    printing(&mut h);
    let (word, week, s) = word_then_week(&mut h, &rule, DAY + HOUR + 60);
    assert_eq!(state_of(&s, &week), State::Agreed);
    let counted = proposal(&s, &week).allows.clone().map(|a| a.counted);
    assert_eq!(counted, Some(vec![word]));
    assert_eq!(
        refused_by(&at_door(&s, "dana", 200, &[PAUSE])),
        vec![(week, Part::Sanction)]
    );
}

/// A sanction for a breach dated after it was put sanctions what hasn't happened: words, never decided.
#[test]
fn a_sanction_for_a_breach_after_it_is_words() {
    let mut h = House::new(&PEOPLE);
    let rule = rule(&mut h);
    ladder(&mut h);
    let ahead = agree(&mut h, sanction(&rule, "dana", 3 * DAY, Step::Word), DAY);
    let s = h.state(4 * DAY);
    assert_eq!(state_of(&s, &ahead), State::NotInEffect(Why::BreachLater));
}

/// A repair in force before the second breach starts the count again: the week is held to a word. One agreed only after
/// that breach, though it came before the week was, leaves the word counted.
#[test]
fn a_repair_before_the_breach_resets_and_one_after_it_does_not() {
    let repaired = |at: i64| {
        let mut h = House::new(&PEOPLE);
        let rule = rule(&mut h);
        ladder(&mut h);
        agree(&mut h, sanction(&rule, "dana", DAY, Step::Word), DAY + HOUR);
        let repair = Value::Repair(Repair {
            person: key("dana"),
            cites: rule.clone(),
        });
        agree(&mut h, repair, at);
        let week = Step::Pause { until: 10 * DAY };
        let week = agree(&mut h, sanction(&rule, "dana", 3 * DAY, week), 4 * DAY);
        let s = h.state(5 * DAY);
        let counted = proposal(&s, &week).allows.clone().map(|a| a.counted.len());
        (state_of(&s, &week), counted)
    };
    let before = repaired(2 * DAY);
    assert_eq!(before, (State::NotInEffect(Why::Harsher), Some(0)));
    let after = repaired(3 * DAY + HOUR);
    assert_eq!(after, (State::Agreed, Some(1)));
}
