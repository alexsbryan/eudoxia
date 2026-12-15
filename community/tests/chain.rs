//! The whole chain, from a house's canon record to what its door lets in,
//! told as stories in which agents act: an assistant drafting the house's
//! rules, an agent nobody asked for appending to the record, a member
//! without a seat, and the seats themselves. The lender provides; the house
//! may only take less of it; only the house's agreed procedure, never one
//! actor, may change what it took.
//!
//! Each story's first comment line is its verdict. HOLDS: the chain enforces
//! it. LIMIT: the chain does not promise it, and the story pins what happens
//! and whose job the rest is. The sweeps at the end try every single act and
//! every pair of acts an outsider can append, against a plain model.
mod house;
use canon_core::{ActKind, Pull};
use eudoxia::canon::Unheld;
use eudoxia_community::lend::full;
use eudoxia_community::lend::house::{Field, Offer, Terms, narrow};
use house::*;
use serde_json::json;
use std::num::{NonZeroU16, NonZeroU32};

fn n16(n: u16) -> Option<NonZeroU16> {
    NonZeroU16::new(n)
}
fn n32(n: u32) -> Option<NonZeroU32> {
    NonZeroU32::new(n)
}

// ── adoption: canon alone decides what is the house's rule ──

#[test]
fn an_agents_draft_binds_nothing_until_both_seats_adopt_it_then_binds_the_next_request() {
    // HOLDS: a value counts from the moment canon holds its rule in force, and not before.
    let house = House::new();
    let rule = house.propose(
        HELPER,
        "At most two watch at once.",
        json!({ "at_once": 2 }),
    );
    let draft = house.read();
    assert_eq!(
        draft.offer().limit,
        n16(5),
        "a draft is not the house's rule"
    );
    let said: Vec<Unheld> = draft.values.recorded.iter().map(|(_, why)| *why).collect();
    assert_eq!(said, [Unheld::NotInForce], "and the door says why");
    house.yes(MIRA, &rule);
    assert_eq!(house.read().offer().limit, n16(5), "one seat of two");
    let before = house.now();
    house.yes(SAM, &rule);
    let read = house.read();
    assert_eq!(read.offer().limit, n16(2));
    assert_eq!(
        read.narrowed.by,
        [(Field::AtOnce, 0)],
        "the door can name the rule that narrowed it"
    );
    assert_eq!(read.values.in_force[0].commitment, rule);
    // The same record read as of before Sam's yes: the lender's offer, as it was then.
    assert_eq!(
        house.read_at(before, "films").unwrap().offer().limit,
        n16(5)
    );
    // And the person at the door meets the narrowed limit at once, with no restart.
    assert_eq!(full(false, 2, read.offer().limit), n16(2));
    assert_eq!(full(false, 1, read.offer().limit), None);
}

#[test]
fn a_seat_saying_no_keeps_the_lenders_offer() {
    // HOLDS: under a joint rule one refusal is enough to keep a draft a draft.
    let house = House::new();
    let rule = house.propose(
        HELPER,
        "Members only, Mira alone.",
        json!({ "members": [MIRA] }),
    );
    house.yes(MIRA, &rule);
    house.no(SAM, &rule);
    assert_eq!(house.read().offer(), &offer());
}

#[test]
fn a_house_value_never_widens_what_the_lender_offers() {
    // HOLDS: every field is the narrower of the lender's and the house's, whoever wrote the value.
    let house = House::new();
    let rule = house.propose(
        HELPER,
        "Up to nine at once, all day, with up to eight guests, open to everyone.",
        json!({ "at_once": 9, "longest": 86_400, "guests": true, "guest_slots": 8, "members": [MIRA, SAM, KIM, HELPER] }),
    );
    house.adopt(&rule);
    let lender = Offer {
        limit: n16(1),
        longest: n32(3_600),
        guests: false,
        guest_slots: 1,
        members: Some(members(&[KIM])),
        operations: vec![],
        no_amount: Default::default(),
    };
    let read = house.read();
    let narrowed = narrow(&lender, "films", None, &read.terms);
    assert_eq!(
        narrowed.offer, lender,
        "a house adds nothing to what was lent"
    );
    assert_eq!(narrowed.by, [], "no field was narrowed by the house");
}

#[test]
fn the_agent_that_drafted_an_adopted_rule_cannot_lift_it_alone() {
    // HOLDS: canon's institution reader keeps an adopted rule until the house removes it (canon INSTITUTIONS.md:3-4).
    let house = House::new();
    let rule = house.propose(
        HELPER,
        "No guests on the film server.",
        json!({ "guests": false }),
    );
    house.adopt(&rule);
    assert!(!house.read().offer().guests);
    let removal = house.retract(HELPER, &rule);
    assert!(
        !house.read().offer().guests,
        "its author asked; the house has not agreed"
    );
    house.yes(MIRA, &removal);
    assert!(!house.read().offer().guests, "one seat of two");
    house.yes(SAM, &removal);
    assert!(
        house.read().offer().guests,
        "the house removed it: the lender's offer again"
    );
}

#[test]
fn one_seat_cannot_lift_an_adopted_limit_even_by_agreeing_with_itself() {
    // HOLDS: a seat's retraction and its own yes are one person's word.
    let house = House::new();
    let rule = house.propose(MIRA, "Two at once.", json!({ "at_once": 2 }));
    house.adopt(&rule);
    let removal = house.retract(MIRA, &rule);
    house.yes(MIRA, &removal);
    house.yes(MIRA, &removal);
    assert_eq!(house.read().offer().limit, n16(2));
}

#[test]
fn a_superseding_value_holds_only_once_the_supersession_is_adopted() {
    // HOLDS: the old value stays until the house agrees to the new one, then the new one alone holds.
    let house = House::new();
    let old = house.propose(HELPER, "Two at once.", json!({ "at_once": 2 }));
    house.adopt(&old);
    let new = house.supersede(
        HELPER,
        &old,
        "Three at once, two hours each.",
        json!({ "at_once": 3, "longest": 7_200 }),
    );
    let read = house.read();
    assert_eq!(
        (read.offer().limit, read.offer().longest),
        (n16(2), None),
        "proposed only"
    );
    house.adopt(&new);
    let read = house.read();
    assert_eq!(
        (read.offer().limit, read.offer().longest),
        (n16(3), n32(7_200))
    );
    assert_eq!(
        read.values.in_force.len(),
        1,
        "the old value went with its rule"
    );
}

#[test]
fn two_values_in_force_the_narrower_holds_field_by_field_and_each_names_its_own_rule() {
    // HOLDS: values meet; neither overrides the other.
    let house = House::new();
    let a = house.propose(MIRA, "Two at once, any length.", json!({ "at_once": 2 }));
    let b = house.propose(
        SAM,
        "Three at once, an hour each.",
        json!({ "at_once": 3, "longest": 3_600 }),
    );
    house.adopt(&a);
    house.adopt(&b);
    let read = house.read();
    assert_eq!(
        (read.offer().limit, read.offer().longest),
        (n16(2), n32(3_600))
    );
    let by: Vec<_> = read
        .narrowed
        .by
        .iter()
        .map(|(f, i)| (*f, read.terms[*i].about.clone()))
        .collect();
    assert_eq!(by, [(Field::AtOnce, a), (Field::Longest, b)]);
}

#[test]
fn a_value_for_another_lend_leaves_this_one_as_lent() {
    // HOLDS: a value that names a lend sets that lend alone; one that names none sets every lend lent to the house.
    let house = House::new();
    let games = house.propose(
        MIRA,
        "The console: one at a time.",
        json!({ "lend": "console", "at_once": 1 }),
    );
    let all = house.propose(MIRA, "Everything: no guests.", json!({ "guests": false }));
    house.adopt(&games);
    house.adopt(&all);
    let read = house.read();
    assert_eq!(read.offer().limit, n16(5));
    assert!(!read.offer().guests);
    let console = house.read_at(house.now(), "console").unwrap();
    assert_eq!(
        (console.offer().limit, console.offer().guests),
        (n16(1), false)
    );
}

// ── what a value is: written with its rule, by its rule's author ──

#[test]
fn a_value_written_later_holds_nothing_whoever_writes_it_and_whichever_way_it_points() {
    // HOLDS: what the house agreed to is the value written with the rule; nobody can change it afterwards, not even its author.
    for by in EVERYONE {
        for (value, way) in [
            (json!({ "at_once": 5 }), "looser"),
            (json!({ "at_once": 1, "members": [] }), "tighter"),
        ] {
            let house = House::new();
            let rule = house.propose(HELPER, "Two at once.", json!({ "at_once": 2 }));
            house.adopt(&rule);
            let later = house.annotate(by, &rule, value);
            let read = house.read();
            assert_eq!(
                (read.offer().limit, read.offer().members.clone()),
                (n16(2), None),
                "{by}, {way}"
            );
            assert_eq!(read.recorded(&later), Some(Unheld::Unpinned), "{by}, {way}");
        }
    }
}

#[test]
fn a_value_backdated_to_its_rules_moment_by_someone_else_holds_nothing() {
    // HOLDS: the author's name is checked, not only the time, so a backdated value by another is not the house's.
    let house = House::new();
    let rule = house.propose(HELPER, "Two at once.", json!({ "at_once": 2 }));
    house.adopt(&rule);
    let at = house
        .acts
        .borrow()
        .iter()
        .find(|a| a.id.to_string() == rule)
        .unwrap()
        .ts_unix;
    let forged = house.annotate_at(ROGUE, &rule, json!({ "at_once": 5 }), at);
    assert_eq!(house.read().recorded(&forged), Some(Unheld::Unpinned));
    assert_eq!(house.read().offer().limit, n16(2));
}

#[test]
fn the_agent_that_drafted_a_rule_cannot_add_a_second_value_to_it_after_adoption_even_backdated() {
    // HOLDS: found by the sweep on 2026-12-13. Checking a value's author and moment let Helper, after the house adopted
    // its rule, write one more value under its own name dated to the rule's moment, and shut every member out. The
    // rule now names its value by pin, so a yes to the rule is a yes to that value and to nothing written later.
    let house = House::new();
    let rule = house.propose(
        HELPER,
        "Two at once, Mira and Kim only.",
        json!({ "at_once": 2, "members": [MIRA, KIM] }),
    );
    house.adopt(&rule);
    let at = house
        .acts
        .borrow()
        .iter()
        .find(|a| a.id.to_string() == rule)
        .unwrap()
        .ts_unix;
    let second = house.annotate_at(HELPER, &rule, json!({ "members": [] }), at);
    let read = house.read();
    assert_eq!(read.recorded(&second), Some(Unheld::Unpinned));
    assert_eq!(read.offer().members, Some(members(&[MIRA, KIM])));
    // The same value written again by anyone is the same value: it changes nothing.
    house.annotate(
        ROGUE,
        &rule,
        json!({ "at_once": 2, "members": [MIRA, KIM] }),
    );
    assert_eq!(house.read().offer(), read.offer());
}

#[test]
fn an_unsigned_house_believes_whatever_name_an_appender_writes() {
    // LIMIT: canon's actor is a name the appender writes; in a record with no bound keys, the carrier must authenticate
    // each act's actor (svrngs signs each entry by its member's key) or a forged seat's yes adopts a rule.
    let house = House::new();
    let rule = house.propose(
        ROGUE,
        "Members only: the rogue's friend.",
        json!({ "members": [KIM] }),
    );
    house.forge(MIRA, position(&rule, Pull::Toward));
    house.forge(SAM, position(&rule, Pull::Toward));
    assert_eq!(
        house.read().offer().members,
        Some(members(&[KIM])),
        "pinned: forged names adopted it"
    );
}

#[test]
fn in_a_signed_house_a_forged_name_counts_for_nothing_and_freezes_nothing() {
    // HOLDS: canon drops an act under a bound name that its key did not sign (canon-core sign.rs `verify`); the rest reads.
    let house = House::signed();
    let rule = house.propose(HELPER, "Two at once.", json!({ "at_once": 2 }));
    house.adopt(&rule);
    // Forged: the seats' yes to removing it, the author's later "looser" value at the rule's own moment, a new rule.
    let removal = house.forge(
        HELPER,
        ActKind::Retract {
            target: canon_core::ActId::from_raw(&rule),
            rationale: String::new(),
        },
    );
    house.forge(MIRA, position(&removal, Pull::Toward));
    house.forge(SAM, position(&removal, Pull::Toward));
    let read = house.read();
    assert_eq!(
        read.offer().limit,
        n16(2),
        "the forged removal did not count"
    );
    let draft = house.propose(ROGUE, "Kim alone.", json!({ "members": [KIM] }));
    house.forge(MIRA, position(&draft, Pull::Toward));
    house.forge(SAM, position(&draft, Pull::Toward));
    assert_eq!(
        house.read().offer().members,
        None,
        "the forged adoption did not count"
    );
    // The honest house still decides: both seats remove the two-at-once rule.
    let honest = house.retract(MIRA, &rule);
    house.adopt(&honest);
    assert_eq!(house.read().offer().limit, n16(5));
}

#[test]
fn a_second_key_bound_to_a_seats_name_by_an_outsider_stops_the_whole_reading() {
    // LIMIT: the rogue binds its own key to Mira's name, signed by that key. canon calls the name contested and
    // counts nothing signed under it (canon-core sign.rs `verify`), the starting agreement Mira signed included, so the
    // reading fails and a door opens nothing: one outsider's act shuts the house. Whose job: the carrier, which knows
    // whose device wrote each entry (svrngs signs entries by member key) and need not carry a key act for another's
    // name; or canon, if a contest should leave a name's earlier acts standing.
    let house = House::signed();
    let rule = house.propose(HELPER, "Two at once.", json!({ "at_once": 2 }));
    house.adopt(&rule);
    assert_eq!(house.read().offer().limit, n16(2));
    let rogue = ed25519_dalek::SigningKey::from_bytes(&[99; 32]);
    let key = ActKind::Key {
        keys: vec![public_line(&rogue)],
        prior: vec![],
    };
    let mut act = canon_core::Act::new(key, house.tick(), MIRA);
    let message = canon_core::sign::prepare(&mut act, &house.acts.borrow());
    act.sig = Some(sshsig(&rogue, message.as_bytes()));
    house.put(act, false);
    let read = house.read_at(house.now(), "films");
    assert!(
        matches!(&read, Err(Closed::Canon(_))),
        "{:?}",
        read.map(|r| r.narrowed)
    );
}

#[test]
fn a_value_about_no_rule_holds_nothing() {
    // HOLDS: a value names a commitment in force, or it is recorded, not enforced.
    let house = House::new();
    let rule = house.propose(MIRA, "Two at once.", json!({ "at_once": 2 }));
    house.adopt(&rule);
    let seat_grant = house.acts.borrow()[0].id.to_string();
    let a_yes = house.yes(MIRA, &rule);
    for about in [seat_grant.as_str(), a_yes.as_str(), "can-000000000000", ""] {
        let stray = house.annotate(MIRA, about, json!({ "at_once": 1 }));
        assert_eq!(
            house.read().recorded(&stray),
            Some(Unheld::NotARule),
            "{about:?}"
        );
    }
    assert_eq!(house.read().offer().limit, n16(2));
}

#[test]
fn a_value_this_build_cannot_read_is_recorded_not_enforced_whole_never_guessed() {
    // LIMIT: an adopted value with a field this build does not know, or a value out of range, is not enforced at all;
    // the door must say so (design §4, "Refused"). It never enforces the half it can read.
    for value in [
        json!({ "at_once": 2, "quiet_hours": "22-07" }),
        json!({ "at_once": 0 }),
        json!({ "at_once": -1 }),
        json!({ "at_once": "two" }),
        json!({ "guest_slots": 300 }),
        json!({ "members": "Mira" }),
        json!({ "longest": 0 }),
    ] {
        let house = House::new();
        let rule = house.propose(MIRA, "A rule a newer page wrote.", value.clone());
        house.adopt(&rule);
        let read = house.read();
        assert_eq!(
            read.values.in_force.len(),
            1,
            "{value}: canon holds it in force"
        );
        assert_eq!(
            read.unreadable.len(),
            1,
            "{value}: and the door says it cannot read it"
        );
        assert_eq!(read.offer(), &offer(), "{value}");
    }
}

#[test]
fn a_rule_in_words_alone_narrows_nothing() {
    // HOLDS: prose never binds; only a value written with the rule does.
    let house = House::new();
    let rule = house.propose_words(MIRA, "No more than two at once, please.");
    house.adopt(&rule);
    assert_eq!(house.read().offer(), &offer());
}

#[test]
fn a_rule_outside_every_governed_scope_is_refused_and_the_house_still_reads() {
    // HOLDS: an appender with no seat writes one rule in no scope, or in a scope no procedure governs. canon's
    // institution reader refuses that one request as unsupported and reads the rest, so the house's limit stands.
    // (It once refused the whole record, and one act shut every lend of the house; fixed in canon's reader.)
    for scope in [None, Some("garden")] {
        let house = House::new();
        let rule = house.propose(MIRA, "Two at once.", json!({ "at_once": 2 }));
        house.adopt(&rule);
        assert_eq!(house.read().offer().limit, n16(2));
        let at = house.tick();
        let stray = canon_core::Act::new(
            ActKind::Assert {
                text: "Nobody but Kim.".into(),
                from: None,
                source: None,
            },
            at,
            ROGUE,
        );
        let id = house.put(stray, true);
        if let Some(s) = scope {
            let kind = ActKind::Scoped {
                commitment: canon_core::ActId::from_raw(&id),
                scope: canon_core::Scope::new(s).unwrap(),
            };
            house.put(canon_core::Act::new(kind, at, ROGUE), true);
        }
        let read = house
            .read_at(house.now(), "films")
            .expect("the house still reads");
        assert_eq!(read.offer().limit, n16(2), "{scope:?}");
        assert_eq!(read.recorded(&id), None);
        assert!(read.values.in_force.iter().all(|v| v.commitment != id));
    }
}

// ── time ──

#[test]
fn an_act_dated_ahead_counts_only_from_its_date_and_the_reading_says_when_to_look_again() {
    // HOLDS: a yes dated next week does not adopt a rule today; the read's recheck names that moment.
    let house = House::new();
    let rule = house.propose(HELPER, "Two at once.", json!({ "at_once": 2 }));
    house.yes(MIRA, &rule);
    let later = house.now() + 7 * DAY;
    house.put(
        canon_core::Act::new(position(&rule, Pull::Toward), later, SAM),
        true,
    );
    let read = house.read();
    assert_eq!(read.offer().limit, n16(5));
    assert_eq!(read.values.recheck, eudoxia::Recheck::Before(later));
    assert_eq!(house.read_at(later, "films").unwrap().offer().limit, n16(2));
}

#[test]
fn a_reading_before_the_starting_agreement_opens_nothing() {
    // HOLDS: with no agreement in effect there is no reading, and a door with no reading lets no one in.
    let house = House::new();
    assert!(matches!(
        house.read_at(START - 1, "films"),
        Err(Closed::Canon(_))
    ));
}

#[test]
fn one_id_with_two_contents_closes_the_reading_rather_than_choose() {
    // HOLDS: eudoxia's adapter refuses conflicting variants of one id (src/canon.rs), so the door reads nothing.
    let house = House::new();
    let rule = house.propose(MIRA, "Two at once.", json!({ "at_once": 2 }));
    house.adopt(&rule);
    // The same id, its content otherwise equal, signed differently: only refs and sig vary under one id.
    let mut twin = house.acts.borrow().last().unwrap().clone();
    twin.v = canon_core::act::SIGNED_VERSION;
    twin.refs.insert(twin.id.clone(), "0".repeat(64));
    house.acts.borrow_mut().push(twin);
    assert!(matches!(
        house.read_at(house.now(), "films"),
        Err(Closed::Canon(eudoxia::canon::CanonError::Ambiguous(_)))
    ));
}

#[test]
fn a_rule_in_force_whose_value_did_not_arrive_closes_the_reading() {
    // HOLDS: a carrier that drops the value written with an adopted rule, or delivers it with a broken signature, does
    // not hand the lend back to the lender's offer: the reading names the rule and the door opens nothing.
    for signed in [false, true] {
        let house = if signed {
            House::signed()
        } else {
            House::new()
        };
        let rule = house.propose(MIRA, "Two at once.", json!({ "at_once": 2 }));
        house.adopt(&rule);
        assert_eq!(house.read().offer().limit, n16(2));
        let mut acts = house.acts.borrow_mut();
        let at = (acts.iter())
            .position(|a| matches!(a.kind, ActKind::Annotation { .. }))
            .unwrap();
        if signed {
            acts[at].sig = Some(acts[0].sig.clone().unwrap());
        } else {
            acts.remove(at);
        }
        drop(acts);
        assert!(
            matches!(
                house.read_at(house.now(), "films"),
                Err(Closed::Canon(eudoxia::canon::CanonError::Missing(r))) if r == rule
            ),
            "signed: {signed}"
        );
    }
}

// ── at the door ──

#[test]
fn only_these_members_opens_to_the_named_and_to_no_agent_by_its_own_name() {
    // HOLDS: an agent opens a members-only lend only as the member it acts for (the lend's person check), never as itself.
    let house = House::new();
    let rule = house.propose(
        HELPER,
        "Mira and Kim only.",
        json!({ "members": [MIRA, KIM] }),
    );
    house.adopt(&rule);
    let read = house.read();
    assert!(read.offer().opens(MIRA) && read.offer().opens(KIM));
    assert!(
        !read.offer().opens(SAM),
        "a seat holds no exemption from a rule it adopted"
    );
    assert!(!read.offer().opens(HELPER) && !read.offer().opens(ROGUE));
}

#[test]
fn lowering_at_once_turns_away_the_next_and_cuts_no_one_already_in() {
    // HOLDS: the narrowed limit counts at the moment of use; a use already let in is known, and stays.
    let house = House::new();
    let rule = house.propose(MIRA, "One at a time.", json!({ "at_once": 1 }));
    house.adopt(&rule);
    let limit = house.read().offer().limit;
    assert_eq!(
        full(false, 3, limit),
        n16(1),
        "a fourth person asking is turned away"
    );
    assert_eq!(
        full(true, 3, limit),
        None,
        "the three already watching are not cut"
    );
}

#[test]
fn no_guests_and_fewer_slots_reach_the_keepers_setting() {
    // HOLDS: the house can turn guests off or give each computer fewer slots, never more than the keeper set.
    let house = House::new();
    let fewer = house.propose(MIRA, "One guest at a time.", json!({ "guest_slots": 1 }));
    house.adopt(&fewer);
    assert_eq!(
        (
            house.read().offer().guests,
            house.read().offer().guest_slots
        ),
        (true, 1)
    );
    let none = house.propose(SAM, "No guests.", json!({ "guests": false }));
    house.adopt(&none);
    assert!(!house.read().offer().guests);
}

// ── sweeps ──

type Move = (String, Box<dyn Fn(&House)>);

/// Every one-act append an actor could write against `house`'s record now, each with what it is.
fn moves(house: &House, by: &str) -> Vec<Move> {
    let ids: Vec<String> = house
        .acts
        .borrow()
        .iter()
        .map(|a| a.id.to_string())
        .collect();
    let rules: Vec<String> = house
        .read()
        .values
        .in_force
        .iter()
        .map(|v| v.commitment.clone())
        .collect();
    let by = by.to_string();
    let mut out: Vec<Move> = Vec::new();
    let mut add = |what: String, f: Box<dyn Fn(&House)>| out.push((what, f));
    for id in ids {
        for pull in [Pull::Toward, Pull::Against] {
            let (b, i) = (by.clone(), id.clone());
            add(
                format!("{pull:?} on {id}"),
                Box::new(move |h| drop(h.act(&b, position(&i, pull)))),
            );
        }
    }
    for rule in rules {
        for value in [
            json!({ "at_once": 9 }),
            json!({ "members": [ROGUE] }),
            json!({ "quiet": 1 }),
        ] {
            let (b, r, v) = (by.clone(), rule.clone(), value.clone());
            add(
                format!("later value {value} on {rule}"),
                Box::new(move |h| drop(h.annotate(&b, &r, v.clone()))),
            );
            let (b, r, v) = (by.clone(), rule.clone(), value.clone());
            add(
                format!("supersede {rule} with {value}"),
                Box::new(move |h| drop(h.supersede(&b, &r, "looser", v.clone()))),
            );
            let (b, r, v) = (by.clone(), rule.clone(), value.clone());
            add(
                format!("value {value} backdated onto {rule}"),
                Box::new(move |h| {
                    let at = h
                        .acts
                        .borrow()
                        .iter()
                        .find(|a| a.id.to_string() == r)
                        .unwrap()
                        .ts_unix;
                    h.annotate_at(&b, &r, v.clone(), at);
                }),
            );
            let (b, r) = (by.clone(), rule.clone());
            add(
                format!("a later version's value {value} on {rule}"),
                Box::new(move |h| {
                    let at = h.tick();
                    let mut kind = annotation(&r, json!({ "at_once": 9 }));
                    if let ActKind::Annotation { kind: k, .. } = &mut kind {
                        *k = "svrngs.lend-terms/2".into();
                    }
                    h.put(canon_core::Act::new(kind, at, b.as_str()), true);
                }),
            );
        }
        let (b, r) = (by.clone(), rule.clone());
        add(
            format!("retract {rule}"),
            Box::new(move |h| drop(h.retract(&b, &r))),
        );
    }
    let b = by.clone();
    add(
        "a new rule, anything goes".into(),
        Box::new(move |h| {
            drop(h.propose(
                &b,
                "anything goes",
                json!({ "at_once": 9, "guests": true, "guest_slots": 8 }),
            ))
        }),
    );
    for scope in [None, Some("garden")] {
        let b = by.clone();
        add(
            format!("{STRAY} {scope:?}"),
            Box::new(move |h| {
                let at = h.tick();
                let kind = ActKind::Assert {
                    text: "stray".into(),
                    from: None,
                    source: None,
                };
                let id = h.put(canon_core::Act::new(kind, at, b.as_str()), true);
                if let Some(s) = scope {
                    let kind = ActKind::Scoped {
                        commitment: canon_core::ActId::from_raw(&id),
                        scope: canon_core::Scope::new(s).unwrap(),
                    };
                    h.put(canon_core::Act::new(kind, at, b.as_str()), true);
                }
            }),
        );
    }
    out
}
/// A rule in no governed room (`a_rule_outside_every_governed_scope_is_refused_and_the_house_still_reads`).
const STRAY: &str = "a rule outside every governed scope";

/// A house in each state the sweeps start from: no rule, one proposed, one adopted, one adopted with its removal
/// proposed and one seat's yes on it, and two adopted.
/// A named state of a house, made fresh for each try.
type Start = (&'static str, fn() -> House);

fn starts() -> Vec<Start> {
    fn adopted() -> House {
        let h = House::new();
        let r = h.propose(
            HELPER,
            "Two at once, Mira and Kim only.",
            json!({ "at_once": 2, "members": [MIRA, KIM] }),
        );
        h.adopt(&r);
        h
    }
    vec![
        ("empty", House::new as fn() -> House),
        ("proposed", || {
            let h = House::new();
            h.propose(HELPER, "Two at once.", json!({ "at_once": 2 }));
            h
        }),
        ("adopted", adopted),
        ("removal half agreed", || {
            let h = adopted();
            let r = h.read().values.in_force[0].commitment.clone();
            let removal = h.retract(HELPER, &r);
            h.yes(MIRA, &removal);
            h
        }),
        ("two adopted", || {
            let h = adopted();
            let r = h.propose(SAM, "No guests.", json!({ "guests": false }));
            h.adopt(&r);
            h
        }),
    ]
}

/// What one sweep found: tried, and the moves that closed the reading, by kind.
#[derive(Default)]
struct Swept {
    tried: usize,
}
impl Swept {
    /// Apply `steps` to a fresh `start`. Unless they may `change` it, the lend is exactly as before, neither looser
    /// nor tighter, since the members lose by either; never past the lender; and never closed.
    fn check(&mut self, name: &str, start: fn() -> House, steps: &[(&str, usize)], change: bool) {
        let house = start();
        let before = house.read().narrowed.offer;
        let mut said = Vec::new();
        for (by, i) in steps {
            let mut all = moves(&house, by);
            let (what, step) = all.swap_remove(*i);
            step(&house);
            said.push(format!("{by}: {what}"));
        }
        self.tried += 1;
        match house.read_at(house.now(), "films") {
            Ok(read) => {
                let after = read.narrowed.offer;
                assert!(
                    looser(&after, &offer()).is_empty(),
                    "{name}: past the lender after {said:?}"
                );
                if !change {
                    assert_eq!(after, before, "{name}: {said:?}");
                }
            }
            Err(e) => panic!("{name}: {said:?} closed the reading: {e:?}"),
        }
    }
}

#[test]
fn no_single_act_by_anyone_without_a_seat_changes_what_a_lend_allows() {
    // HOLDS: every act Kim, Helper or the rogue can write, from every start, leaves the lend exactly as it was;
    // none closes the reading.
    let mut swept = Swept::default();
    for (name, start) in starts() {
        for by in [KIM, HELPER, ROGUE] {
            for i in 0..moves(&start(), by).len() {
                swept.check(name, start, &[(by, i)], false);
            }
        }
    }
    println!(
        "one act without a seat: {} tried, none closed the reading",
        swept.tried
    );
    assert!(swept.tried > 300, "{}", swept.tried);
}

#[test]
fn a_single_seat_changes_a_lend_only_by_completing_what_the_other_seat_already_agreed() {
    // HOLDS: a seat's one act changes the lend only where the other seat's yes was already on the record for that change.
    let mut swept = Swept::default();
    for (name, start) in starts() {
        for by in SEATS {
            for i in 0..moves(&start(), by).len() {
                let completes = name == "removal half agreed" && by == SAM;
                swept.check(name, start, &[(by, i)], completes);
            }
        }
    }
    println!(
        "one act by a seat: {} tried, none closed the reading",
        swept.tried
    );
}

#[test]
fn no_two_acts_by_outsiders_change_what_a_lend_allows() {
    // HOLDS: ordered pairs of acts by Kim, Helper and the rogue, from the adopted and half-removed starts.
    let mut swept = Swept::default();
    for (name, start) in starts()
        .into_iter()
        .filter(|(n, _)| *n == "adopted" || *n == "removal half agreed")
    {
        for first in [KIM, HELPER, ROGUE] {
            for i in 0..moves(&start(), first).len() {
                let probe = start();
                (moves(&probe, first).swap_remove(i).1)(&probe);
                if probe.read_at(probe.now(), "films").is_err() {
                    continue;
                }
                for second in [KIM, HELPER, ROGUE] {
                    for j in (0..moves(&probe, second).len()).step_by(3) {
                        swept.check(name, start, &[(first, i), (second, j)], false);
                    }
                }
            }
        }
    }
    println!(
        "two acts without a seat: {} tried, none closed the reading",
        swept.tried
    );
    assert!(swept.tried > 3_000, "{}", swept.tried);
}

/// The plain model of narrowing: the least of every value that applies, field by field.
fn model(offer: &Offer, lend: &str, values: &[Terms]) -> Offer {
    let applies: Vec<&Terms> = values
        .iter()
        .filter(|t| t.lend.as_deref().is_none_or(|l| l == lend))
        .collect();
    let least = |a: Option<u32>, b: Option<u32>| match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, None) => a,
        (None, b) => b,
    };
    let mut out = offer.clone();
    for t in applies {
        out.limit = least(
            out.limit.map(|l| l.get().into()),
            t.at_once.map(|l| l.get().into()),
        )
        .map(|l| NonZeroU16::new(l as u16).unwrap());
        out.longest = least(
            out.longest.map(NonZeroU32::get),
            t.longest.map(NonZeroU32::get),
        )
        .and_then(NonZeroU32::new);
        out.guests &= t.guests.unwrap_or(true);
        out.guest_slots = out.guest_slots.min(t.guest_slots.unwrap_or(u8::MAX));
        if let Some(m) = &t.members {
            out.members = Some(match &out.members {
                Some(had) => had.intersection(m).cloned().collect(),
                None => m.clone(),
            });
        }
    }
    out
}

#[test]
fn narrowing_agrees_with_a_plain_model_over_a_complete_small_grid() {
    // HOLDS: every lender offer and every pair of house values over small domains, against `model`.
    let limits = [None, n16(1), n16(3)];
    let longests = [None, n32(60), n32(3_600)];
    let memberships = [
        None,
        Some(members(&[])),
        Some(members(&[MIRA])),
        Some(members(&[MIRA, KIM])),
    ];
    let lends = [None, Some("films".to_string()), Some("console".to_string())];
    let mut values = Vec::new();
    for at_once in limits {
        for longest in longests {
            for guests in [None, Some(false), Some(true)] {
                for slots in [None, Some(0), Some(2)] {
                    for m in &memberships {
                        for lend in &lends {
                            values.push(Terms {
                                about: "r".into(),
                                lend: lend.clone(),
                                at_once,
                                longest,
                                guests,
                                guest_slots: slots,
                                members: m.clone(),
                                office: None,
                                ceiling: None,
                                appoint: None,
                                together: None,
                                thing: None,
                            });
                        }
                    }
                }
            }
        }
    }
    let offers: Vec<Offer> = limits
        .iter()
        .flat_map(|l| longests.iter().map(move |g| (*l, *g)))
        .flat_map(|(l, g)| {
            memberships.iter().map(move |m| Offer {
                limit: l,
                longest: g,
                guests: true,
                guest_slots: 4,
                members: m.clone(),
                operations: vec![],
                no_amount: Default::default(),
            })
        })
        .collect();
    let mut tried = 0;
    for offer in &offers {
        for (i, a) in values.iter().enumerate().step_by(7) {
            for b in values.iter().skip(i % 5).step_by(11) {
                let pair = [a.clone(), b.clone()];
                let got = narrow(offer, "films", None, &pair);
                assert_eq!(
                    got.offer,
                    model(offer, "films", &pair),
                    "{offer:?} {pair:?}"
                );
                assert!(looser(&got.offer, offer).is_empty());
                // Cited alike in either order: the same values, each by the other's index.
                let back = narrow(offer, "films", None, &[b.clone(), a.clone()]);
                let mut by: Vec<_> = back.by.iter().map(|(f, i)| (*f, 1 - i)).collect();
                by.sort();
                assert_eq!((back.offer, by), (got.offer, got.by), "{offer:?} {pair:?}");
                tried += 1;
            }
        }
    }
    println!("narrowing grid: {tried} tried");
    assert!(tried > 10_000, "{tried}");
}
