//! A dispute, decided in a room the house gives, and its appeal, as canon's nested rooms read it: of the room a change
//! is placed in and the room of what it ends, the higher decides, so a room never ends the house's rule on its own say
//! and the house ends the room's by its own procedure, over the room's no.
mod house;
use eudoxia::Principal;
use eudoxia_community::group::{
    Amount, Declared, GroupState, Limit, Offer, Setting, State, ThingId, Value, Why,
    door::{self, Answer, Binds, Comes, Kind, Lend, Part, Refused, Sent, Stated, Using},
};
use house::{DAY, House, key, proposal, state_of};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

const ROOM: &str = "house.disputes";
const VERB: &str = "print";
/// When Mo rules, and the ruling's own end, fourteen days on.
const RULED: i64 = 3100;
const ENDS: i64 = RULED + 14 * DAY;

fn printer() -> ThingId {
    ThingId("ben-key/printer".into())
}

fn most(celsius: i64, until: Option<i64>) -> Value {
    let most = BTreeMap::from([(
        VERB.to_string(),
        Amount {
            value: celsius,
            unit: "celsius".into(),
        },
    )]);
    Value::Limit(Limit {
        thing: Some(printer()),
        most,
        until,
        ..Limit::default()
    })
}

/// Ana, Ben, Kim and Mo. The house agrees at 1500 that the disputes room decides by one holder's yes, and at 2000
/// gives it to Mo by most of its yes. Ben says Ana's 260 °C prints ruin the bed; Mo rules a most of 240 °C on the
/// printer for fourteen days, put and placed in the room.
fn ruled() -> (House, String) {
    let mut h = House::new(&["ana", "ben", "kim", "mo"]);
    h.adopt(ROOM, json!({"rule":"standing"}), 1500, "ana");
    let grant = h.grant(ROOM, "mo", 2000, "ana");
    h.yeses(&grant, 2001, &["ben", "kim"]);
    let ruling = h.propose(Some(ROOM), most(240, Some(ENDS)), RULED, "mo");
    h.place(&ruling, ROOM, RULED, "mo");
    (h, ruling)
}

fn lend() -> Lend {
    let ops = BTreeMap::from([(
        VERB.to_string(),
        Declared::Amount {
            unit: "celsius".into(),
            most: Some(300),
        },
    )]);
    Lend {
        lender: key("ben"),
        resource: printer().0,
        offer: Offer {
            thing: printer(),
            at_once: None,
            guests: true,
            ops,
        },
        requires: BTreeSet::new(),
        narrows: ["g1".to_string()].into(),
    }
}

/// Ana's print at `celsius`, the group's layer binding its mosts.
fn anas(s: &GroupState, celsius: i64) -> Answer {
    let seed = ed25519_dalek::SigningKey::from_bytes(&[9u8; 32]).verifying_key();
    let sent = Sent {
        person: key("ana"),
        principal: Principal::new(seed.to_bytes()).unwrap(),
        comes: Comes::Member,
        verb: VERB.into(),
        amount: Some(Stated {
            name: "temperature".into(),
            unit: "celsius".into(),
            value: celsius,
        }),
        using: Using::default(),
        binds: [(
            "g1".to_string(),
            Binds {
                kinds: [Kind::Most].into(),
                acts: BTreeSet::new(),
            },
        )]
        .into(),
    };
    door::answer(s, &lend(), &sent, "g1", false)
}

fn refused_by(a: &Answer) -> Vec<(String, Part)> {
    match a {
        Answer::No { why } => (why.iter())
            .filter_map(|r| match r {
                Refused::Setting { act, part } => Some((act.clone(), *part)),
                Refused::Unapproved => None,
            })
            .collect(),
        _ => vec![],
    }
}

/// Ana's appeal at 4000, a removal of the ruling she places in `room` (none: unplaced), Mo's no at 4001, and Ben's
/// and Kim's yes at 4002.
fn appeal(h: &mut House, ruling: &str, room: Option<&str>) -> String {
    let appeal = h.retract(ruling, 4000, "ana");
    if let Some(room) = room {
        h.place(&appeal, room, 4000, "ana");
    }
    h.answer(&appeal, false, 4001, "mo");
    h.yeses(&appeal, 4002, &["ben", "kim"]);
    appeal
}

/// Mo's ruling stands, and the door refuses Ana's 260 °C print citing it; Ana's appeal, placed in the house's own
/// room, is decided by the house's procedure over Mo's no, and the ruling ends; the house takes the room back from Mo,
/// and what is put there after waits on most of the house.
#[test]
fn ana_appeals_mos_ruling_and_the_house_takes_the_room_back() {
    let (mut h, ruling) = ruled();
    let s = h.state(3200);
    assert_eq!(
        state_of(&s, &ruling),
        State::Agreed,
        "{:?}",
        proposal(&s, &ruling)
    );
    assert_eq!(
        refused_by(&anas(&s, 260)),
        vec![(ruling.clone(), Part::Most)]
    );
    assert!(matches!(
        anas(&s, 230),
        Answer::Yes {
            most: Some(240),
            ..
        }
    ));

    let appeal = appeal(&mut h, &ruling, Some("house"));
    let s = h.state(4100);
    assert_eq!(
        state_of(&s, &appeal),
        State::Agreed,
        "{:?}",
        proposal(&s, &appeal)
    );
    assert_eq!(state_of(&s, &ruling), State::NotInEffect(Why::Withdrawn));
    assert!(matches!(anas(&s, 260), Answer::Yes { .. }));

    let back = h.withdraw(ROOM, "mo", 5000, "ana");
    h.yeses(&back, 5001, &["ben", "kim"]);
    let again = h.propose(Some(ROOM), most(240, Some(6000 + 14 * DAY)), 6000, "mo");
    let s = h.state(6100);
    assert_eq!(
        state_of(&s, &again),
        State::Proposed,
        "{:?}",
        proposal(&s, &again)
    );
    let people: Vec<String> = ["ana", "ben", "kim", "mo"].iter().map(|p| key(p)).collect();
    assert_eq!(proposal(&s, &again).electorate, people);
}

/// The same appeal left unplaced, or placed in Mo's own room, is that room's to decide, as before: Ana doesn't hold
/// it, so her removal is words and the ruling stands.
#[test]
fn an_appeal_left_in_mos_room_is_his_to_decide() {
    for room in [None, Some(ROOM)] {
        let (mut h, ruling) = ruled();
        let appeal = appeal(&mut h, &ruling, room);
        let s = h.state(4100);
        assert_eq!(
            state_of(&s, &appeal),
            State::NotInEffect(Why::NotHolder),
            "{room:?}"
        );
        assert_eq!(state_of(&s, &ruling), State::Agreed, "{room:?}");
    }
}

/// The ruling ends on its own `until`: read again then, with nothing more written, Ana's 260 °C print is let in.
#[test]
fn a_ruling_lapses_at_its_end_by_the_recheck_alone() {
    let (h, ruling) = ruled();
    let s = h.state(3200);
    assert_eq!(s.recheck, Some(ENDS));
    let s = h.state(ENDS);
    assert_eq!(state_of(&s, &ruling), State::NotInEffect(Why::Lapsed));
    assert!(matches!(anas(&s, 260), Answer::Yes { .. }));
}

/// Mo, in his room, replaces the house's own most of 250 °C with 300 °C: his yes alone never ends the house's rule,
/// which waits on most of the house; with it, the house moves its rule down into the room.
#[test]
fn a_room_never_ends_the_houses_rule_on_its_own_say() {
    let (mut h, _) = ruled();
    let houses = h.propose(None, most(250, None), 2500, "ana");
    h.yeses(&houses, 2501, &["ben", "kim"]);
    let text = Setting {
        scope: Some(ROOM.into()),
        value: most(300, None),
    }
    .text();
    let v = json!({"op":"supersede","old":[houses],"text":text,"rationale":"Too cold for PETG."});
    let moved = h.put(v, 3300, "mo");
    h.place(&moved, ROOM, 3300, "mo");
    let s = h.state(3400);
    assert_eq!(state_of(&s, &houses), State::Agreed);
    assert_eq!(
        state_of(&s, &moved),
        State::Proposed,
        "{:?}",
        proposal(&s, &moved)
    );
    h.yeses(&moved, 3401, &["ana", "ben"]);
    let s = h.state(3500);
    assert_eq!(state_of(&s, &houses), State::NotInEffect(Why::Superseded));
    assert_eq!(state_of(&s, &moved), State::Agreed);
}

/// A removal of the house's rule placed in Mo's room, below the rule it ends, is refused as canon refuses it: set
/// aside with its placement, so even the house's yes to it ends nothing.
#[test]
fn a_removal_placed_below_what_it_ends_is_set_aside() {
    let (mut h, _) = ruled();
    let houses = h.propose(None, most(250, None), 2500, "ana");
    h.yeses(&houses, 2501, &["ben", "kim"]);
    let gone = h.retract(&houses, 3300, "mo");
    h.place(&gone, ROOM, 3300, "mo");
    h.yeses(&gone, 3301, &["ana", "ben", "kim"]);
    let s = h.state(3400);
    assert_eq!(state_of(&s, &houses), State::Agreed);
    assert!(
        !s.proposals.iter().any(|p| p.act == gone),
        "set aside, never put"
    );
}
