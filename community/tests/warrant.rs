//! A yes names its warrant, and the warrant holds in every reading. The lend requires Makerspace (g1); three of its
//! approvals, J, K and L, each cover Kim setting 240 °C, alike in all but their act. A record read more than one way
//! (an uncertain last entry ratifies one removal or another) lets Kim in only on an approval every reading holds, and
//! cites it; the door and a page's check give that one answer, since one function decides both.
use eudoxia as k;
use eudoxia_community::group::{
    Amount, Asked, Command, Decision, Declared, Held, Key, Offer, Reason, Standing, ThingId, Use,
    Value, Who, check_lend_facts,
    door::{self, Answer, Comes, Gives, Lend, Sent, Stated, Using},
    facts::{Alternative, Facts},
};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

const SET: &str = "set_temperature";
const APPROVALS: [&str; 3] = ["J", "K", "L"];

fn principal(who: &str) -> k::Principal {
    let seed: [u8; 32] = Sha256::digest(who.as_bytes()).into();
    let key = ed25519_dalek::SigningKey::from_bytes(&seed).verifying_key();
    k::Principal::new(key.to_bytes()).unwrap()
}

fn printer() -> ThingId {
    ThingId("printer".into())
}

/// Sam's printer, set up to 260 °C, lent requiring Makerspace (g1).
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
        requires: ["g1".to_string()].into(),
        narrows: BTreeSet::new(),
        gives: [("g1".to_string(), Gives::default())].into(),
    }
}

fn sent() -> Sent {
    Sent {
        person: "kim-key".into(),
        principal: principal("kim"),
        comes: Comes::Member,
        verb: SET.into(),
        amount: Some(Stated {
            name: "temperature".into(),
            unit: "celsius".into(),
            value: 240,
        }),
        using: Using {
            everyone: Some(1),
            ours: [("g1".to_string(), 1)].into(),
        },
        jobs: vec![],
    }
}

fn asked() -> Use {
    Use {
        who: Who::Member("kim-key".into()),
        thing: printer(),
        jobs: vec![],
        op: Some(Asked {
            op: SET.into(),
            amount: Some(Amount {
                value: 240,
                unit: "celsius".into(),
            }),
            key: Some("temperature".into()),
        }),
    }
}

/// Approval `act`: Kim may set the printer to 240 °C.
fn approval(act: &str) -> Held {
    Held {
        act: act.into(),
        value: Some(Value::Command(Command {
            key: Some(Key {
                max: 240,
                min: 240,
                name: "temperature".into(),
                unit: "celsius".into(),
            }),
            lender: "sam-key".into(),
            names: vec![],
            people: ["kim-key".to_string()].into(),
            resource: printer().0,
            v: 1,
            verb: SET.into(),
        })),
        thing: None,
        standing: Standing::In,
        accepted: None,
    }
}

/// The record read as each of `readings`, each holding the approvals it names.
fn facts(readings: &[BTreeSet<&str>]) -> Facts {
    let alternatives = (readings.iter())
        .map(|r| Alternative {
            settings: r.iter().map(|a| approval(a)).collect(),
        })
        .collect();
    Facts {
        evidence: "the record's digest".into(),
        at: 2000,
        alternatives,
        ..Facts::default()
    }
}

/// One answer, as the door and a page each give it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Said {
    Permit(Vec<String>),
    Refused,
    Unknown(Reason),
}

fn door(f: &Facts) -> (k::Decision, Said) {
    let d = door::door_facts(
        &lend(),
        &BTreeMap::from([("g1".into(), f.clone())]),
        &sent(),
        f.at,
    )
    .unwrap();
    let kernel = k::inspect(&d.basis, &d.effect, &k::Evidence::default()).decision;
    let said = match &d.walk.groups["g1"] {
        Answer::Yes { by, .. } => Said::Permit(by.clone()),
        Answer::No { .. } => Said::Refused,
        Answer::Unknown { reason } => Said::Unknown(*reason),
    };
    (kernel, said)
}

fn page(f: &Facts) -> Said {
    match check_lend_facts(f, &lend(), "g1", &asked()) {
        Decision::Permit { by, .. } => Said::Permit(by),
        Decision::Refused { .. } => Said::Refused,
        Decision::Unknown { reason } => Said::Unknown(reason),
    }
}

/// What every reading of `readings` warrants: each approval all of them hold, cited; kept out where none holds one;
/// unknown where some do and no one approval is in all.
fn warranted(readings: &[BTreeSet<&str>]) -> Said {
    let common = (readings.iter().skip(1)).fold(readings[0].clone(), |c, r| &c & r);
    match (common.is_empty(), readings.iter().all(BTreeSet::is_empty)) {
        (false, _) => Said::Permit(common.iter().map(|a| a.to_string()).collect()),
        (true, true) => Said::Refused,
        (true, false) => Said::Unknown(Reason::Unsure),
    }
}

fn kernel(said: &Said) -> k::Decision {
    match said {
        Said::Permit(_) => k::Decision::Permitted,
        Said::Refused => k::Decision::Refused,
        Said::Unknown(_) => k::Decision::Undetermined,
    }
}

fn set(acts: &[&'static str]) -> BTreeSet<&'static str> {
    acts.iter().copied().collect()
}

/// Read as J alone or as K alone: neither approval is in both readings, so there's no warrant to cite and no yes.
#[test]
fn two_readings_on_different_approvals_warrant_nothing() {
    let f = facts(&[set(&["J"]), set(&["K"])]);
    let unsure = Said::Unknown(Reason::Unsure);
    assert_eq!(page(&f), unsure);
    assert_eq!(door(&f), (k::Decision::Undetermined, unsure));
}

/// Read as J and K, or as K alone: K is in both, so Kim is let in on K, and K is what the yes cites.
#[test]
fn an_approval_every_reading_holds_warrants_the_yes_and_is_cited() {
    let f = facts(&[set(&["J", "K"]), set(&["K"])]);
    let on_k = Said::Permit(vec!["K".into()]);
    assert_eq!(page(&f), on_k);
    assert_eq!(door(&f), (k::Decision::Permitted, on_k));
}

/// Every nonempty family of readings over J, K and L (255): the page and the door give one answer, and it lets Kim in
/// exactly where some approval is in every reading, citing each such approval.
#[test]
fn every_family_of_readings_answers_alike_and_only_on_a_common_approval() {
    let subsets: Vec<BTreeSet<&str>> = (0..8u8)
        .map(|m| {
            (0..3)
                .filter(|i| m & (1 << i) != 0)
                .map(|i| APPROVALS[i])
                .collect()
        })
        .collect();
    let mut wrong = Vec::new();
    for family in 1..256u16 {
        let readings: Vec<BTreeSet<&str>> = (0..8)
            .filter(|i| family & (1 << i) != 0)
            .map(|i| subsets[i].clone())
            .collect();
        let f = facts(&readings);
        let want = warranted(&readings);
        let (at_door, said) = door(&f);
        let on_page = page(&f);
        if on_page != said || said != want || at_door != kernel(&want) {
            wrong.push(format!(
                "{readings:?}: want {want:?}; door {said:?} ({at_door:?}); page {on_page:?}"
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of 255 families:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    // Each pair overlaps the next, and no approval is in all three: no yes.
    let pairwise = facts(&[set(&["J", "K"]), set(&["K", "L"]), set(&["J", "L"])]);
    assert_eq!(page(&pairwise), Said::Unknown(Reason::Unsure));
    assert_eq!(door(&pairwise).1, Said::Unknown(Reason::Unsure));
}
