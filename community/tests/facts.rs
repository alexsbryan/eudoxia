//! The door and a page's check on plain facts alone: what each reading holds, where each setting was put and from when,
//! and what the group handed its rooms, as an institution's reader hands them over. No history is read here.
use eudoxia as k;
use eudoxia_community::group::{
    Amount, Asked, Decision, Declared, Held, Limit, Offer, Reason, Standing, ThingId, Use, Value,
    Who, check_lend_facts,
    door::{
        self, Answer, Because, Comes, Gives, Kind, Lend, Part, Sent, Stated, Unenforced, Using,
    },
    facts::{Alternative, Decided, Facts, Handing},
};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

const SET: &str = "set_temperature";

fn principal(who: &str) -> k::Principal {
    let seed: [u8; 32] = Sha256::digest(who.as_bytes()).into();
    let key = ed25519_dalek::SigningKey::from_bytes(&seed).verifying_key();
    k::Principal::new(key.to_bytes()).unwrap()
}

fn printer() -> ThingId {
    ThingId("printer".into())
}

/// Sam's printer, set up to 260 °C, lent to Makerspace (g1) to narrow.
fn lend() -> Lend {
    let ops = BTreeMap::from([(
        SET.to_string(),
        Declared::Amount {
            unit: "celsius".into(),
            most: Some(260),
        },
    )]);
    Lend {
        lender: "sam-key".into(),
        resource: printer().0,
        offer: Offer {
            thing: printer(),
            at_once: None,
            guests: true,
            ops,
        },
        requires: BTreeSet::new(),
        narrows: ["g1".to_string()].into(),
        gives: [("g1".to_string(), Gives::default())].into(),
    }
}

fn sent(celsius: i64, comes: Comes) -> Sent {
    Sent {
        person: "kim-key".into(),
        principal: principal("kim"),
        comes,
        verb: SET.into(),
        amount: Some(Stated {
            name: "temperature".into(),
            unit: "celsius".into(),
            value: celsius,
        }),
        using: Using {
            everyone: Some(1),
            ours: [("g1".to_string(), 1)].into(),
        },
        jobs: vec![],
    }
}

fn asked(celsius: i64) -> Use {
    Use {
        who: Who::Member("kim-key".into()),
        thing: printer(),
        jobs: vec![],
        op: Some(Asked {
            op: SET.into(),
            amount: Some(Amount {
                value: celsius,
                unit: "celsius".into(),
            }),
            key: Some("temperature".into()),
        }),
    }
}

/// A limit in force on the printer: at most `most` °C, or no guests.
fn limit(act: &str, most: Option<i64>, no_guests: bool) -> Held {
    let most = most.map(|value| {
        let amount = Amount {
            value,
            unit: "celsius".into(),
        };
        (SET.to_string(), amount)
    });
    Held {
        act: act.into(),
        value: Some(Value::Limit(Limit {
            thing: Some(printer()),
            most: most.into_iter().collect(),
            no_guests,
            ..Limit::default()
        })),
        thing: Some(printer()),
        standing: Standing::In,
        accepted: None,
    }
}

fn put(room: Option<&str>, since: i64) -> Decided {
    Decided {
        room: room.map(Into::into),
        since: Some(since),
        yes: BTreeSet::new(),
    }
}

fn facts(alternatives: Vec<Vec<Held>>) -> Facts {
    Facts {
        evidence: "the record's digest".into(),
        at: 2000,
        alternatives: (alternatives.into_iter())
            .map(|settings| Alternative { settings })
            .collect(),
        ..Facts::default()
    }
}

/// The kernel's verdict on the door's question at the facts' moment, and what the walk said of the group.
fn door(f: &Facts, s: &Sent) -> (k::Decision, Answer) {
    let d = door::door_facts(
        &lend(),
        &BTreeMap::from([("g1".into(), f.clone())]),
        s,
        f.at,
    )
    .unwrap();
    let decision = k::inspect(&d.basis, &d.effect, &k::Evidence::default()).decision;
    (decision, d.walk.groups["g1"].clone())
}

/// The house's most of 200 °C keeps 220 out and lets 180 in, at the door and on the page alike; read two ways, one
/// without it, neither lets 180 in on the reading in doubt.
#[test]
fn a_limit_in_force_binds_and_a_reading_in_doubt_is_no_yes() {
    let mut f = facts(vec![vec![limit("most", Some(200), false)]]);
    f.decided.insert("most".into(), put(None, 1500));
    assert_eq!(door(&f, &sent(220, Comes::Member)).0, k::Decision::Refused);
    assert_eq!(
        door(&f, &sent(180, Comes::Member)).0,
        k::Decision::Permitted
    );
    let page = |f: &Facts, c| check_lend_facts(f, &lend(), "g1", &asked(c));
    assert!(matches!(page(&f, 220), Decision::Refused { .. }));
    assert!(matches!(page(&f, 180), Decision::Permit { .. }));
    f.alternatives.push(Alternative { settings: vec![] });
    let unsure = Answer::Unknown {
        reason: Reason::Unsure,
    };
    assert_eq!(
        door(&f, &sent(180, Comes::Member)),
        (k::Decision::Undetermined, unsure)
    );
    assert!(matches!(
        page(&f, 180),
        Decision::Unknown {
            reason: Reason::Unsure
        }
    ));
}

/// The house hands the Lab its turns from 1500: the Lab's most of 200 put at 1600 binds as the Lab's, and its
/// no-guests rule put then is the house's question, said, never enforced; so is a most the house puts itself then,
/// which the handing doesn't reach. A most the Lab put at 1450, before the handing, binds as the house's turns.
#[test]
fn a_handing_binds_only_what_it_reaches_from_when_it_holds() {
    let lab = Some("house.lab");
    let handing = Handing {
        act: "hands".into(),
        thing: printer(),
        kinds: [Kind::Most].into(),
        room: "house.lab".into(),
        from: 1500,
        until: None,
        reaches: ["most".to_string(), "closed".into(), "early".into()].into(),
    };
    let mut f = facts(vec![vec![
        limit("most", Some(200), false),
        limit("closed", None, true),
        limit("house", Some(250), false),
    ]]);
    let main = put(None, 1600);
    f.decided = [
        ("most", put(lab, 1600)),
        ("closed", put(lab, 1600)),
        ("house", main),
    ]
    .map(|(a, d)| (a.to_string(), d))
    .into();
    f.handings.push(handing.clone());
    let w = door(&f, &sent(220, Comes::Guest));
    assert_eq!(w.0, k::Decision::Refused, "{:?}", w.1);
    let d = door::walk_facts(
        &lend(),
        &BTreeMap::from([("g1".into(), f.clone())]),
        &sent(220, Comes::Guest),
    );
    let bound: Vec<_> = (d.bound.iter())
        .map(|b| (b.act.as_str(), b.because))
        .collect();
    assert_eq!(bound, vec![("most", Because::Delegated)]);
    let said: Vec<_> = (d.said.iter())
        .map(|u| (u.act.as_str(), u.part, u.why))
        .collect();
    let other = Unenforced::OtherRoom;
    assert_eq!(
        said,
        vec![
            ("closed", Part::NoGuests, other),
            ("house", Part::Most, other)
        ]
    );

    let mut early = facts(vec![vec![limit("early", Some(200), false)]]);
    early.decided.insert("early".into(), put(lab, 1450));
    early.handings.push(Handing {
        kinds: [Kind::NoGuests].into(),
        ..handing
    });
    let d = door::walk_facts(
        &lend(),
        &BTreeMap::from([("g1".into(), early.clone())]),
        &sent(220, Comes::Member),
    );
    let bound: Vec<_> = (d.bound.iter())
        .map(|b| (b.act.as_str(), b.because))
        .collect();
    assert_eq!(bound, vec![("early", Because::Turns)]);
    assert_eq!(
        door(&early, &sent(220, Comes::Member)).0,
        k::Decision::Refused
    );
}

/// Facts cross a wire whole: what an institution's reader writes is what the door reads.
#[test]
fn facts_cross_json_whole() {
    let mut f = facts(vec![vec![limit("most", Some(200), false)], vec![]]);
    f.decided
        .insert("most".into(), put(Some("house.lab"), 1600));
    f.recheck = Some(2500);
    let back: Facts = serde_json::from_str(&serde_json::to_string(&f).unwrap()).unwrap();
    assert_eq!(back, f);
}
