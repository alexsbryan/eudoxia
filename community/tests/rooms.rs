//! A room inside the house is given and taken back by the house's own procedure, as canon-institution reads a grant or
//! a withdrawal: one member holding the house never does either alone, and a room taken back is decided by the room
//! covering it.
mod house;
use canon_core::Act;
use eudoxia_community::group::{
    self, Change, Limit, Nos, Refusal, RoomChange, Slice, State, Stops, ThingId, Turned, Value, Why,
};
use house::{House, key, proposal, state_of};
use serde_json::json;

const ROOM: &str = "house.disputes";

fn no_guests() -> Value {
    Value::Limit(Limit {
        thing: Some(ThingId("ana-key/printer".into())),
        no_guests: true,
        ..Limit::default()
    })
}

/// Ana, Bo, Kim and Mo; the room decides by one holder's yes, as the house agreed at 1500.
fn house() -> House {
    let mut h = House::new(&["ana", "bo", "kim", "mo"]);
    h.adopt(ROOM, json!({"rule":"standing"}), 1500, "ana");
    h
}

/// Ana gives Mo the room alone: the house never agreed, so Mo doesn't hold it and Bo, holding the house, still puts a
/// setting there. With most of the house's yes Mo holds it, and Bo's is words.
#[test]
fn a_room_is_given_by_the_houses_procedure_never_by_one_member() {
    let mut h = house();
    h.grant(ROOM, "mo", 2000, "ana");
    let bos = h.propose(Some(ROOM), no_guests(), 3000, "bo");
    let s = h.state(3100);
    assert_eq!(
        state_of(&s, &bos),
        State::Agreed,
        "{:?}",
        proposal(&s, &bos)
    );

    let mut h = house();
    let grant = h.grant(ROOM, "mo", 2000, "ana");
    h.yeses(&grant, 2001, &["bo", "kim"]);
    let bos = h.propose(Some(ROOM), no_guests(), 3000, "bo");
    let s = h.state(3100);
    assert_eq!(state_of(&s, &bos), State::NotInEffect(Why::NotHolder));
    let mos = h.propose(Some(ROOM), no_guests(), 3200, "mo");
    let s = h.state(3300);
    assert_eq!(state_of(&s, &mos), State::Agreed);
    assert_eq!(proposal(&s, &mos).electorate, vec![key("mo")]);
}

/// Ana takes the room back from Mo alone: the house never agreed, and Mo still holds it. The house's own procedure
/// decides it, never the room's: under the room's one-yes rule Ana alone would have.
#[test]
fn a_room_is_taken_back_by_the_houses_procedure_never_by_one_member() {
    let mut h = house();
    let grant = h.grant(ROOM, "mo", 2000, "ana");
    h.yeses(&grant, 2001, &["bo", "kim"]);
    h.withdraw(ROOM, "mo", 4000, "ana");
    let bos = h.propose(Some(ROOM), no_guests(), 5000, "bo");
    let s = h.state(5100);
    assert_eq!(state_of(&s, &bos), State::NotInEffect(Why::NotHolder));
}

/// Once the house takes the room back, the room's own one-yes rule no longer lets any one member act there: what is
/// put in it waits on the house's procedure, as a room with no grant of its own is the covering room's.
#[test]
fn a_room_taken_back_is_decided_by_the_room_covering_it() {
    let mut h = house();
    let grant = h.grant(ROOM, "mo", 2000, "ana");
    h.yeses(&grant, 2001, &["bo", "kim"]);
    let back = h.withdraw(ROOM, "mo", 4000, "ana");
    h.yeses(&back, 4001, &["bo", "kim"]);
    let bos = h.propose(Some(ROOM), no_guests(), 5000, "bo");
    let s = h.state(5100);
    assert_eq!(
        state_of(&s, &bos),
        State::Proposed,
        "{:?}",
        proposal(&s, &bos)
    );
    let need = proposal(&s, &bos).needs.as_ref().map(|n| n.yeses);
    assert_eq!(need, Some(2), "most of the four: Bo and two more");
    h.yeses(&bos, 5001, &["kim", "ana"]);
    assert_eq!(state_of(&h.state(5100), &bos), State::Agreed);
    // Before the taking back, the room's rule stood: Mo's alone carried.
    let mos = h.propose(Some(ROOM), no_guests(), 3000, "mo");
    assert_eq!(state_of(&h.state(5100), &mos), State::Agreed);
}

/// With no procedure of the room's own, the house's majority decides its grant and its taking back: Ana's grant to Mo
/// alone gives him nothing, and with most of the house it does; Ana alone then takes nothing back.
#[test]
fn a_room_with_no_procedure_of_its_own_is_given_and_taken_back_by_the_houses() {
    let mut h = House::new(&["ana", "bo", "kim", "mo"]);
    let grant = h.grant(ROOM, "mo", 2000, "ana");
    let bos = h.propose(Some(ROOM), no_guests(), 3000, "bo");
    let s = h.state(3100);
    assert_ne!(
        state_of(&s, &bos),
        State::NotInEffect(Why::NotHolder),
        "Mo holds nothing yet"
    );
    h.yeses(&grant, 3200, &["bo", "kim"]);
    let bos = h.propose(Some(ROOM), no_guests(), 3300, "bo");
    let s = h.state(3400);
    assert_eq!(
        state_of(&s, &bos),
        State::NotInEffect(Why::NotHolder),
        "most of the house gave it"
    );
    h.withdraw(ROOM, "mo", 4000, "ana");
    let bos = h.propose(Some(ROOM), no_guests(), 5000, "bo");
    let s = h.state(5100);
    assert_eq!(
        state_of(&s, &bos),
        State::NotInEffect(Why::NotHolder),
        "Ana alone took nothing back"
    );
}

/// Who holds each room is the state's to say: each grant and withdrawal canon admitted, whose, and from when, in each
/// reading, so a page names a room's holders from the group's own answer. Ana's grant alone is none of them.
#[test]
fn each_room_given_and_taken_back_is_said_with_when() {
    let mut h = house();
    let alone = h.grant(ROOM, "kim", 1800, "ana");
    let grant = h.grant(ROOM, "mo", 2000, "ana");
    h.yeses(&grant, 2001, &["bo", "kim"]);
    let back = h.withdraw(ROOM, "mo", 4000, "ana");
    h.yeses(&back, 4001, &["bo", "kim"]);
    let s = h.state(5000);
    let change = |act: &str, change, from| RoomChange {
        act: act.into(),
        room: ROOM.into(),
        holder: key("mo"),
        change,
        from,
        until: None,
        refused: None,
        stops: None,
    };
    let said = vec![
        change(&grant, Change::Given, 2001),
        change(&back, Change::TakenBack, 4001),
    ];
    // Ana's grant to Kim alone is still asked, never given.
    let decided = |s: &group::GroupState| -> Vec<RoomChange> {
        let (asked, decided): (Vec<RoomChange>, _) =
            (s.views[0].rooms.iter().cloned()).partition(|r| r.change == Change::Asked);
        assert_eq!(asked.iter().map(|r| &r.act).collect::<Vec<_>>(), [&alone]);
        decided
    };
    assert_eq!(s.views.len(), 1);
    assert_eq!(decided(&s), said);
    // Before the house took it back, only the grant.
    assert_eq!(decided(&h.state(3000)), said[..1]);
}

/// A room given for a term says when the term ends: Kim holds it until 9000, as the house agreed.
#[test]
fn a_room_given_for_a_term_says_when_it_ends() {
    let mut h = house();
    let v =
        json!({"op":"grant","holder":format!("human:{}", key("kim")),"scope":ROOM,"horizon":9000});
    let grant = h.put(v, 2000, "ana");
    h.yeses(&grant, 2001, &["bo", "mo"]);
    let given = RoomChange {
        act: grant,
        room: ROOM.into(),
        holder: key("kim"),
        change: Change::Given,
        from: 2001,
        until: Some(9000),
        refused: None,
        stops: None,
    };
    assert_eq!(h.state(3000).views[0].rooms, vec![given]);
}

/// Mo holds the room, then leaves the house: from his leaving the state says he no longer holds it, by the carrier's
/// act and when. canon ends his rooms with his place in the house; let back in, he holds the house again, not the
/// room, until the house gives it again.
#[test]
fn a_holder_who_leaves_the_house_is_said_to_hold_the_room_no_more() {
    let mut h = house();
    let grant = h.grant(ROOM, "mo", 2000, "ana");
    h.yeses(&grant, 2001, &["bo", "kim"]);
    let away = h.propose(Some(ROOM), no_guests(), 3500, "mo");
    let back = h.propose(Some(ROOM), no_guests(), 4500, "mo");
    let carrier = |op: &str, at| {
        let v = json!({"op":op,"holder":format!("human:{}", key("mo")),"scope":"house"});
        Act::new(serde_json::from_value(v).unwrap(), at, "house:g1")
    };
    let (out, again) = (carrier("withdraw", 3000), carrier("grant", 4000));
    let mut members = h.members();
    members.extend([out.clone(), again]);
    let slice = Slice {
        members,
        acts: h.acts.clone(),
        complete: true,
        unsure: vec![],
    };
    let s = group::fold_slice(&slice, 5000);
    let change = |act: String, change, from| RoomChange {
        act,
        room: ROOM.into(),
        holder: key("mo"),
        change,
        from,
        until: None,
        refused: None,
        stops: None,
    };
    let said = vec![
        change(grant, Change::Given, 2001),
        change(out.id.to_string(), Change::Left, 3000),
    ];
    assert_eq!(s.views[0].rooms, said);
    // What he puts there, away or back, no longer carries on his word alone.
    for put in [&away, &back] {
        assert_ne!(state_of(&s, put), State::Agreed, "{:?}", proposal(&s, put));
    }
    // Before he left, it carried.
    let before = h.propose(Some(ROOM), no_guests(), 2500, "mo");
    let s = group::fold_slice(
        &Slice {
            acts: h.acts.clone(),
            ..slice
        },
        5000,
    );
    assert_eq!(state_of(&s, &before), State::Agreed);
}

/// A grant the house turns down is said, with who turned it and canon's words why: Ana offers Bo the room, and Bo, Kim
/// and Mo say no, so most of the house can no longer agree.
#[test]
fn a_room_the_house_turns_down_is_said_with_why() {
    let mut h = house();
    let grant = h.grant(ROOM, "bo", 2000, "ana");
    for who in ["bo", "kim", "mo"] {
        h.answer(&grant, false, 2001, who);
    }
    let turned = RoomChange {
        act: grant,
        room: ROOM.into(),
        holder: key("bo"),
        change: Change::TurnedDown,
        from: 2001,
        until: None,
        refused: Some(Refusal {
            why: Turned::CantCarry,
            by: vec![key("bo"), key("kim"), key("mo")],
            at: 2001,
        }),
        stops: None,
    };
    assert_eq!(h.state(3000).views[0].rooms, vec![turned]);
    // While it waits, it is asked, not turned down.
    let mut h = house();
    h.grant(ROOM, "bo", 2000, "ana");
    let rooms = h.state(3000).views[0].rooms.clone();
    assert_eq!(
        rooms
            .iter()
            .map(|r| (r.change, r.refused.is_some()))
            .collect::<Vec<_>>(),
        [(Change::Asked, false)]
    );
}

/// A refusal names the nos that stood when it was refused, never one said after: the decision stands as it was made.
/// Bo, Kim (her yes taken back) and Mo say no and most of five can no longer agree; Sam's no later changes nothing it says, for
/// a setting put to the house and for a room's grant alike.
#[test]
fn a_refusal_names_only_the_nos_that_stood_when_it_was_made() {
    let mut h = House::new(&["ana", "bo", "kim", "mo", "sam"]);
    h.adopt(ROOM, json!({"rule":"standing"}), 1500, "ana");
    let put = h.propose(None, no_guests(), 2000, "ana");
    let grant = h.grant(ROOM, "bo", 2000, "ana");
    for id in [&put, &grant] {
        // Kim's yes first, then her no: her last word stood.
        h.answer(id, true, 2000, "kim");
        for who in ["bo", "kim", "mo"] {
            h.answer(id, false, 2001, who);
        }
        h.answer(id, false, 2500, "sam");
    }
    let s = h.state(3000);
    let stood = Refusal {
        why: Turned::CantCarry,
        by: vec![key("bo"), key("kim"), key("mo")],
        at: 2001,
    };
    assert_eq!(proposal(&s, &put).refused, Some(stood.clone()));
    let turned = s.views[0].rooms.iter().find(|r| r.act == grant).unwrap();
    assert_eq!(turned.refused, Some(stood));
}

/// A room's grant or take-back still waiting says who could still stop it under the house's procedure: how many more
/// nos would, and whose no can be one. Most of four agree, so two nos of anyone's stop Ana's grant to Mo; once Bo says
/// no, one more of the rest does. Taking it back waits the same way.
#[test]
fn a_room_still_waiting_says_who_could_stop_it() {
    let mut h = house();
    let grant = h.grant(ROOM, "mo", 2000, "ana");
    let waiting = |h: &House, at, act: &str| {
        let s = h.state(at);
        let r = s.views[0].rooms.iter().find(|r| r.act == act).cloned();
        r.unwrap()
    };
    let everyone = || ["ana", "bo", "kim", "mo"].map(key).to_vec();
    let asked = waiting(&h, 2000, &grant);
    assert_eq!((asked.change, asked.from), (Change::Asked, 2000));
    // Under most of four, a no that leaves it unable to pass is one canon refuses on: the two say the same.
    let stops = |nos, from: Vec<String>| {
        let n = Some(Nos { nos, from });
        Some(Stops {
            refused: n.clone(),
            cannot_pass: n,
        })
    };
    assert_eq!(asked.stops, stops(2, everyone()));
    h.answer(&grant, false, 2001, "bo");
    let one = ["ana", "kim", "mo"].map(key).to_vec();
    assert_eq!(waiting(&h, 2001, &grant).stops, stops(1, one));
    // Given, it is no longer open: nothing to stop.
    h.yeses(&grant, 2002, &["kim", "mo"]);
    assert_eq!(waiting(&h, 2002, &grant).stops, None);
    let back = h.withdraw(ROOM, "mo", 4000, "ana");
    let asked = waiting(&h, 4000, &back);
    assert_eq!(
        (asked.change, asked.stops),
        (Change::Asked, stops(2, everyone()))
    );
}

/// A house deciding by `rule` from the start, among `people`.
fn ruled(people: &[&'static str], rule: serde_json::Value) -> House {
    let mut h = House::new(people);
    h.acts.clear();
    h.put(
        json!({"op":"ratification","text":"How we decide.","rule":rule}),
        1000,
        people[0],
    );
    h
}

/// Who could stop a room's grant is said under every procedure, both ways it can be stopped: the nos canon would
/// refuse it on now, and the nos after which it can no longer pass whatever the rest say. One reasoned no stops it
/// where everyone must agree, where Bo must, and where a holder's objection does in a day's wait; where three of three
/// must say yes and two nos refuse it, one no already leaves it unable to pass, though canon refuses it only on two.
/// Where a second vote is still to come, whether it can pass isn't said.
#[test]
fn who_could_stop_a_room_is_said_under_every_procedure() {
    let four = ["ana", "bo", "kim", "mo"];
    let nos = |n, who: &[&str]| {
        Some(Nos {
            nos: n,
            from: who.iter().map(|w| key(w)).collect(),
        })
    };
    let cases = [
        (
            &four[..],
            json!({"rule":"unanimous"}),
            nos(1, &four),
            nos(1, &four),
        ),
        (
            &four[..],
            json!({"rule":"joint","holders":[format!("human:{}", key("bo"))]}),
            nos(1, &["bo"]),
            nos(1, &["bo"]),
        ),
        (
            &four[..],
            json!({"rule":"consent","days":1}),
            nos(1, &four),
            nos(1, &four),
        ),
        (
            &four[..3],
            json!({"rule":"threshold","approve":3,"block":2}),
            nos(2, &four[..3]),
            nos(1, &four[..3]),
        ),
        // Carried twice, a day apart: whether it can still pass waits on a second vote nobody can answer yet, so only
        // what canon would refuse on now is said.
        (
            &four[..],
            json!({"rule":"twice","each":{"rule":"majority"},"between":{"between":"days","days":1}}),
            nos(2, &four),
            None,
        ),
    ];
    for (people, rule, refused, cannot_pass) in cases {
        let mut h = ruled(people, rule.clone());
        let grant = h.grant(ROOM, "kim", 2000, "ana");
        let s = h.state(2000);
        let r = s.views[0].rooms.iter().find(|r| r.act == grant).unwrap();
        let said = Some(Stops {
            refused,
            cannot_pass,
        });
        assert_eq!((r.change, &r.stops), (Change::Asked, &said), "{rule}");
    }
}

/// Joining by the charter's terms: a member's grant of a place in the house, written in the group's record, is a join
/// put to the house's own procedure, said in the rooms as asked, given or turned down. It is the house's decision to
/// admit, never membership itself: who belongs is still the carrier's alone, so Zed, given, holds nothing here yet.
#[test]
fn a_join_is_decided_by_the_houses_procedure_and_never_makes_a_member() {
    let mut h = house();
    let zed = h.grant("house", "zed", 2000, "ana");
    let yan = h.grant("house", "yan", 2000, "bo");
    let join = |s: &group::GroupState, act: &str| {
        let r = s.views[0].rooms.iter().find(|r| r.act == act).cloned();
        r.unwrap()
    };
    let s = h.state(2000);
    let asked = join(&s, &zed);
    assert_eq!(
        (
            asked.room.as_str(),
            asked.holder.as_str(),
            asked.change,
            asked.from
        ),
        ("house", key("zed").as_str(), Change::Asked, 2000)
    );
    assert!(asked.stops.is_some(), "{asked:?}");
    // Most of the house agrees to Zed; Kim, Mo and Ana turn Yan down.
    h.yeses(&zed, 2001, &["bo", "kim"]);
    for who in ["kim", "mo", "ana"] {
        h.answer(&yan, false, 2001, who);
    }
    let s = h.state(3000);
    let given = join(&s, &zed);
    assert_eq!(
        (given.change, given.from, given.stops),
        (Change::Given, 2001, None)
    );
    let turned = join(&s, &yan);
    assert_eq!(turned.change, Change::TurnedDown);
    assert_eq!(
        turned.refused.as_ref().map(|r| r.by.clone()),
        Some(["ana", "kim", "mo"].map(key).to_vec())
    );
    // Given, Zed is still no member: the house decides by its members, and his yes counts for nothing.
    let put = h.propose(None, no_guests(), 3000, "ana");
    let s = h.state(3000);
    assert!(!proposal(&s, &put).electorate.contains(&key("zed")));
}
