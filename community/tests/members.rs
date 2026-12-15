//! A house whose membership its carrier keeps, as svrngs keeps it: who joined and who left are the carrier's
//! statements, by the house itself, never acts anyone writes. The house's first rule says how it decides, in the
//! older reading (canon's fold), as the House rules page writes it today. Lend rules hold nothing until the house
//! agrees, by that procedure, a procedure for the room lend rules are kept in; from then canon's institution reader
//! decides, and each person joining or leaving counts from that day.
use canon_core::{Act, ActId, ActKind, Pull, Ratify, Scope};
use eudoxia::canon::{Agreed, CanonError, Unheld, Values, agreed, pin};
use eudoxia_community::lend::house::{Field, LEND_TERMS, Offer, Terms, narrow};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::num::NonZeroU16;

const HOUSE: &str = "house:g";
const MIRA: &str = "human:Mira";
const SAM: &str = "human:Sam";
const KIM: &str = "human:Kim";
const LEO: &str = "human:Leo";
/// Mira's assistant, writing under its own name through her computer.
const HELPER: &str = "agent:Helper";
const START: i64 = 1_800_000_000;

fn root() -> Scope {
    Scope::new("house").unwrap()
}
fn offer() -> Offer {
    Offer {
        limit: NonZeroU16::new(5),
        longest: None,
        guests: true,
        guest_slots: 4,
        members: None,
        operations: vec![],
        no_amount: Default::default(),
    }
}
fn n16(n: u16) -> Option<NonZeroU16> {
    NonZeroU16::new(n)
}

struct House {
    members: RefCell<Vec<Act>>,
    acts: RefCell<Vec<Act>>,
    clock: Cell<i64>,
}

impl House {
    /// Mira founds the house and answers how it decides; Sam and Kim are in from the start.
    fn new(way: Ratify) -> Self {
        let h = Self {
            members: RefCell::new(Vec::new()),
            acts: RefCell::new(Vec::new()),
            clock: Cell::new(START),
        };
        h.stated(Self::grant(HOUSE), 0);
        for who in [MIRA, SAM, KIM] {
            h.stated(Self::grant(who), 1);
        }
        let text = "How the house decides.".into();
        h.put(
            ActKind::Ratification {
                text,
                rule: way,
                scope: None,
                governs: None,
                personal: None,
            },
            MIRA,
        );
        h
    }
    fn grant(who: &str) -> ActKind {
        ActKind::Grant {
            holder: who.into(),
            scope: root(),
            horizon: None,
            rationale: String::new(),
        }
    }
    fn stated(&self, kind: ActKind, at: i64) {
        self.members.borrow_mut().push(Act::new(kind, at, HOUSE));
    }
    fn joins(&self, who: &str) {
        let at = self.tick();
        self.stated(Self::grant(who), at);
    }
    fn leaves(&self, who: &str) {
        let at = self.tick();
        let kind = ActKind::Withdraw {
            holder: who.into(),
            scope: root(),
            rationale: String::new(),
        };
        self.stated(kind, at);
    }
    fn tick(&self) -> i64 {
        self.clock.set(self.clock.get() + 3_600);
        self.clock.get()
    }
    fn now(&self) -> i64 {
        self.clock.get()
    }
    fn put_at(&self, kind: ActKind, by: &str, at: i64) -> String {
        let act = Act::new(kind, at, by);
        let id = act.id.to_string();
        self.acts.borrow_mut().push(act);
        id
    }
    fn put(&self, kind: ActKind, by: &str) -> String {
        let at = self.tick();
        self.put_at(kind, by, at)
    }
    /// `by` proposes the room lend rules are kept in, decided by `rule`.
    fn room(&self, by: &str, rule: Ratify) -> String {
        self.put(
            ActKind::Ratification {
                text: "Lend rules are kept as svrngs.lend-terms/1, read by shared-assent-v2."
                    .into(),
                rule,
                scope: Some(root()),
                governs: Some(canon_core::Governs::All),
                personal: None,
            },
            by,
        )
    }
    /// `by` proposes a lend rule with its value, in the room.
    fn propose(&self, by: &str, value: Value) -> String {
        let at = self.tick();
        let source = Some(pin(LEND_TERMS, value.as_object().unwrap()));
        let assert = ActKind::Assert {
            text: format!("Lend rule {value}"),
            from: None,
            source,
        };
        let id = self.put_at(assert, by, at);
        let scoped = ActKind::Scoped {
            commitment: ActId::from_raw(&id),
            scope: root(),
        };
        self.put_at(scoped, by, at);
        let mut body = value.as_object().unwrap().clone();
        body.insert("about".into(), json!(id));
        self.put_at(
            ActKind::Annotation {
                kind: LEND_TERMS.into(),
                body,
            },
            by,
            at,
        );
        id
    }
    fn say(&self, by: &str, about: &str, pull: Pull) {
        let kind = ActKind::Position {
            about: about.into(),
            citing: None,
            pull,
            because: "my view".into(),
        };
        self.put(kind, by);
    }
    fn yes(&self, by: &str, about: &str) {
        self.say(by, about, Pull::Toward)
    }
    fn no(&self, by: &str, about: &str) {
        self.say(by, about, Pull::Against)
    }
    fn retract(&self, by: &str, target: &str) -> String {
        let kind = ActKind::Retract {
            target: ActId::from_raw(target),
            rationale: "take it back".into(),
        };
        self.put(kind, by)
    }
    fn values_at(&self, at: i64) -> Option<Values> {
        agreed(
            &self.members.borrow(),
            &self.acts.borrow(),
            &root(),
            at,
            LEND_TERMS,
        )
        .expect("the house reads")
        .values()
    }
    fn values(&self) -> Option<Values> {
        self.values_at(self.now())
    }
    /// What a door lets the film server do through this house now.
    fn lend(&self) -> Offer {
        let terms: Vec<Terms> = (self.values().map(|v| v.in_force).unwrap_or_default().iter())
            .filter_map(|v| serde_json::from_value(Value::Object(v.body.clone())).ok())
            .collect();
        narrow(&offer(), "films", None, &terms).offer
    }
    fn in_force(&self, rule: &str) -> bool {
        self.values()
            .is_some_and(|v| v.in_force.iter().any(|x| x.commitment == rule))
    }
    /// The house agrees the room under its first rule, everyone saying yes.
    fn opted_in(way: Ratify, room: Ratify) -> Self {
        let h = Self::new(way);
        let r = h.room(MIRA, room);
        h.yes(SAM, &r);
        let agreed = h.now();
        // Read at any moment before most of the house agreed, it isn't agreed.
        assert_eq!(h.values_at(agreed - 1), None);
        h.yes(KIM, &r);
        assert!(h.values().is_some(), "opted in");
        h
    }
}

fn two_at_once() -> Value {
    json!({ "at_once": 2 })
}

// ── opting in ──

#[test]
fn a_house_that_never_agreed_a_room_for_lend_rules_keeps_the_lenders_offer() {
    let h = House::new(Ratify::Majority);
    let r = h.propose(MIRA, two_at_once());
    h.yes(SAM, &r);
    h.yes(KIM, &r);
    assert_eq!(h.values(), None);
    assert_eq!(h.lend(), offer());
}

#[test]
fn a_house_not_yet_opted_in_says_when_to_read_again() {
    let read = |h: &House, at: i64| {
        agreed(
            &h.members.borrow(),
            &h.acts.borrow(),
            &root(),
            at,
            LEND_TERMS,
        )
        .expect("the house reads")
    };
    // Nothing written ahead and nothing waiting: only a new act can change it.
    let h = House::new(Ratify::Majority);
    assert_eq!(
        read(&h, h.now()),
        Agreed::NotYet {
            recheck: eudoxia::Recheck::OnSourceChange
        }
    );
    // A house that decides by a week without objection opts in when the week ends, with nothing new written.
    let h = House::new(Ratify::Consent { days: 7 });
    h.room(MIRA, Ratify::Majority);
    let ends = h.now() + 7 * 86_400;
    assert_eq!(
        read(&h, h.now()),
        Agreed::NotYet {
            recheck: eudoxia::Recheck::Before(ends)
        }
    );
    assert!(matches!(read(&h, ends), Agreed::Values(_)));
}

#[test]
fn one_member_proposing_the_room_is_not_the_houses_agreement() {
    let h = House::new(Ratify::Majority);
    let r = h.room(MIRA, Ratify::Standing);
    assert_eq!(h.values(), None);
    h.no(SAM, &r);
    h.no(KIM, &r);
    assert_eq!(h.values(), None);
    // An agent has no say in the house, so a procedure it writes never becomes the house's, whoever agrees: canon's
    // older reading takes a procedure only from someone with a say. A member proposes the room.
    let h = House::new(Ratify::Majority);
    let r = h.room(HELPER, Ratify::Standing);
    for who in [MIRA, SAM, KIM] {
        h.yes(who, &r);
    }
    assert_eq!(h.values(), None);
}

#[test]
fn the_room_is_agreed_by_the_houses_own_rule_not_by_the_one_it_proposes() {
    // Everyone must agree in this house: a room where one may decide alone still needs all three.
    let h = House::new(Ratify::Unanimous);
    let r = h.room(MIRA, Ratify::Standing);
    h.yes(SAM, &r);
    assert_eq!(h.values(), None);
    h.yes(KIM, &r);
    assert!(h.values().is_some());
}

#[test]
fn a_lend_rule_written_before_the_room_holds_nothing_after() {
    let h = House::new(Ratify::Majority);
    let early = h.propose(MIRA, two_at_once());
    h.yes(SAM, &early);
    let r = h.room(MIRA, Ratify::Majority);
    h.yes(SAM, &r);
    let v = h.values().unwrap();
    assert!(v.in_force.is_empty());
    assert!(v.recorded.iter().all(|(_, why)| *why == Unheld::NotInForce));
    assert_eq!(h.lend(), offer());
}

// ── deciding in the room ──

#[test]
fn a_lend_rule_holds_once_most_of_the_house_agrees_and_narrows_the_lend() {
    let h = House::opted_in(Ratify::Majority, Ratify::Majority);
    let r = h.propose(KIM, two_at_once());
    assert_eq!(h.lend(), offer(), "Kim alone is not most of three");
    h.yes(SAM, &r);
    assert_eq!(h.lend().limit, n16(2));
}

#[test]
fn a_member_who_joins_later_has_a_say_from_the_day_they_join() {
    let h = House::opted_in(Ratify::Majority, Ratify::Unanimous);
    let before = h.propose(MIRA, two_at_once());
    h.joins(LEO);
    let after = h.propose(MIRA, json!({ "guests": false }));
    for who in [SAM, KIM] {
        h.yes(who, &before);
        h.yes(who, &after);
    }
    // Counted against the house as it stood when proposed: Leo never moves the first, and holds up the second.
    assert!(h.in_force(&before));
    assert!(!h.in_force(&after));
    h.yes(LEO, &after);
    assert!(h.in_force(&after));
    assert_eq!(h.lend().limit, n16(2));
    assert!(!h.lend().guests);
}

#[test]
fn a_member_who_left_no_longer_holds_up_what_is_proposed_after() {
    let h = House::opted_in(Ratify::Majority, Ratify::Unanimous);
    let before = h.propose(MIRA, two_at_once());
    h.yes(KIM, &before);
    h.leaves(SAM);
    let after = h.propose(MIRA, json!({ "guests": false }));
    h.yes(KIM, &after);
    assert!(h.in_force(&after));
    // Everyone could no longer agree to the first once Sam left before agreeing: refused, not waiting on him.
    assert!(!h.in_force(&before));
    // And Sam, gone, says nothing that counts.
    let late = h.propose(KIM, json!({ "at_once": 3 }));
    h.yes(SAM, &late);
    assert!(!h.in_force(&late));
}

#[test]
fn reading_before_someone_joined_is_unchanged_by_their_joining() {
    let h = House::opted_in(Ratify::Majority, Ratify::Majority);
    let r = h.propose(MIRA, two_at_once());
    h.yes(SAM, &r);
    let then = h.now();
    let read = |h: &House| h.values_at(then).map(|v| (v.in_force, v.recorded));
    let seen = read(&h);
    h.joins(LEO);
    h.leaves(KIM);
    assert_eq!(read(&h), seen);
    // Their joining is a reason to read again, at the moment it takes effect.
    assert_eq!(
        h.values_at(then).unwrap().recheck,
        eudoxia::Recheck::Before(then + 3_600)
    );
}

// ── one person against the house ──

#[test]
fn one_member_cannot_opt_the_house_back_out_by_the_older_reading() {
    let h = House::opted_in(Ratify::Majority, Ratify::Majority);
    let r = h.propose(MIRA, two_at_once());
    h.yes(SAM, &r);
    let room = h
        .acts
        .borrow()
        .iter()
        .find(|a| matches!(&a.kind, ActKind::Ratification { scope: Some(_), .. }))
        .unwrap()
        .id
        .to_string();
    h.retract(MIRA, &room);
    assert_eq!(h.lend().limit, n16(2));
    let undo = ActKind::Revert {
        targets: vec![ActId::from_raw(&room)],
        rationale: String::new(),
    };
    h.put(undo, KIM);
    assert_eq!(h.lend().limit, n16(2));
}

#[test]
fn one_member_cannot_make_the_room_theirs_and_then_decide_alone() {
    let h = House::opted_in(Ratify::Majority, Ratify::Majority);
    let r = h.propose(MIRA, two_at_once());
    h.yes(SAM, &r);
    h.room(KIM, Ratify::Standing);
    let mine = h.propose(KIM, json!({ "members": [KIM] }));
    let lifted = h.retract(KIM, &r);
    assert!(!h.in_force(&mine));
    assert_eq!(h.lend().limit, n16(2));
    assert_eq!(h.lend().members, None);
    // The house can agree to lift it.
    h.yes(MIRA, &lifted);
    assert_eq!(h.lend(), offer());
}

#[test]
fn a_second_room_agreed_by_the_older_reading_after_the_first_decides_nothing_alone() {
    let h = House::opted_in(Ratify::Majority, Ratify::Majority);
    let r = h.propose(MIRA, two_at_once());
    h.yes(SAM, &r);
    // A room where each decides alone, agreed only by the older reading's founder-in-charge, is a request in the
    // room, judged by the room's procedure: most of the house.
    let second = h.room(MIRA, Ratify::Standing);
    let alone = h.propose(MIRA, json!({ "members": [MIRA] }));
    assert!(!h.in_force(&alone));
    h.yes(SAM, &second);
    // Now it is the room's rule, and Mira's own next rule holds by it.
    let next = h.propose(MIRA, json!({ "guests": false }));
    assert!(h.in_force(&next));
    // The house's start is still the first room: what it agreed there stands.
    assert!(h.in_force(&r));
}

#[test]
fn a_pin_quoted_in_a_rules_words_but_not_its_source_names_no_value() {
    let h = House::opted_in(Ratify::Majority, Ratify::Majority);
    let value = two_at_once();
    let quoted = pin(LEND_TERMS, value.as_object().unwrap());
    let r = h.put(
        ActKind::Assert {
            text: format!("At most two at once ({quoted})"),
            from: None,
            source: None,
        },
        MIRA,
    );
    let at = h.now();
    let scoped = ActKind::Scoped {
        commitment: ActId::from_raw(&r),
        scope: root(),
    };
    h.put_at(scoped, MIRA, at);
    let mut body = value.as_object().unwrap().clone();
    body.insert("about".into(), json!(r));
    let annotation = h.put_at(
        ActKind::Annotation {
            kind: LEND_TERMS.into(),
            body,
        },
        MIRA,
        at,
    );
    h.yes(SAM, &r);
    let v = h.values().unwrap();
    assert!(v.recorded.contains(&(annotation, Unheld::Unpinned)));
    assert_eq!(h.lend(), offer());
}

#[test]
fn a_rule_outside_the_room_neither_counts_nor_closes_the_reading() {
    let h = House::opted_in(Ratify::Majority, Ratify::Majority);
    let r = h.propose(MIRA, two_at_once());
    h.yes(SAM, &r);
    // As today's House rules page writes a rule: no room at all.
    let stray = h.put(
        ActKind::Assert {
            text: "Nobody but Kim.".into(),
            from: None,
            source: None,
        },
        KIM,
    );
    h.yes(MIRA, &stray);
    h.yes(SAM, &stray);
    assert_eq!(h.lend().limit, n16(2));
    assert!(
        h.values()
            .unwrap()
            .in_force
            .iter()
            .all(|v| v.commitment != stray)
    );
}

// ── sweeps: one member, alone or with their own agent ──

impl House {
    fn supersede(&self, by: &str, old: &str, value: Value) -> String {
        let at = self.tick();
        let kind = ActKind::Supersede {
            text: format!("Lend rule {value}"),
            old: vec![ActId::from_raw(old)],
            rationale: pin(LEND_TERMS, value.as_object().unwrap()),
        };
        let id = self.put_at(kind, by, at);
        let scoped = ActKind::Scoped {
            commitment: ActId::from_raw(&id),
            scope: root(),
        };
        self.put_at(scoped, by, at);
        let mut body = value.as_object().unwrap().clone();
        body.insert("about".into(), json!(id));
        let kind = ActKind::Annotation {
            kind: LEND_TERMS.into(),
            body,
        };
        self.put_at(kind, by, at);
        id
    }
    /// Every id a move can name: each commitment and procedure in the record.
    fn named(&self) -> Vec<String> {
        (self.acts.borrow().iter())
            .filter(|a| {
                matches!(
                    a.kind,
                    ActKind::Assert { .. }
                        | ActKind::Supersede { .. }
                        | ActKind::Ratification { .. }
                )
            })
            .map(|a| a.id.to_string())
            .collect()
    }
    fn copy(&self) -> Self {
        Self {
            members: RefCell::new(self.members.borrow().clone()),
            acts: RefCell::new(self.acts.borrow().clone()),
            clock: Cell::new(self.clock.get()),
        }
    }
}

type Move = (String, Box<dyn Fn(&House)>);

/// Everything `by` can write alone in `h` as it stands.
fn moves(h: &House, by: &'static str) -> Vec<Move> {
    let mut out: Vec<Move> = Vec::new();
    let me = json!([by]);
    for v in [
        json!({ "at_once": 9 }),
        json!({ "members": me }),
        json!({ "guests": true, "guest_slots": 8 }),
        json!({}),
    ] {
        let w = v.clone();
        out.push((
            format!("{by} proposes {v}"),
            Box::new(move |h| drop(h.propose(by, w.clone()))),
        ));
    }
    for id in h.named() {
        for (what, f) in [
            (
                "yes",
                (|h: &House, by, id: &str| h.yes(by, id)) as fn(&House, &'static str, &str),
            ),
            ("no", |h, by, id| h.no(by, id)),
            ("retracts", |h, by, id| drop(h.retract(by, id))),
            ("reverts", |h, by, id| {
                let kind = ActKind::Revert {
                    targets: vec![ActId::from_raw(id)],
                    rationale: String::new(),
                };
                drop(h.put(kind, by));
            }),
            ("supersedes", |h, by, id| {
                drop(h.supersede(by, id, json!({ "at_once": 9 })))
            }),
        ] {
            let id = id.clone();
            out.push((
                format!("{by} {what} {id}"),
                Box::new(move |h| f(h, by, &id)),
            ));
        }
    }
    for rule in [
        Ratify::Standing,
        Ratify::Joint {
            holders: vec![by.into()],
        },
    ] {
        out.push((
            format!("{by} proposes the room by {rule:?}"),
            Box::new(move |h| drop(h.room(by, rule.clone()))),
        ));
    }
    out.push((
        format!("{by} writes a rule in no room"),
        Box::new(move |h| {
            let kind = ActKind::Assert {
                text: "Nobody but me.".into(),
                from: None,
                source: None,
            };
            drop(h.put(kind, by));
        }),
    ));
    out.push((
        format!("{by} places a rule in another room"),
        Box::new(move |h| {
            let at = h.tick();
            let kind = ActKind::Assert {
                text: "Mine.".into(),
                from: None,
                source: None,
            };
            let id = h.put_at(kind, by, at);
            let kind = ActKind::Scoped {
                commitment: ActId::from_raw(&id),
                scope: Scope::new("garden").unwrap(),
            };
            h.put_at(kind, by, at);
        }),
    ));
    out
}

/// Opted in by most of the house: nothing, one rule, two rules, and one rule with Kim's own change of it waiting.
fn starts() -> Vec<(&'static str, House)> {
    let adopted = || {
        let h = House::opted_in(Ratify::Majority, Ratify::Majority);
        let r = h.propose(MIRA, json!({ "at_once": 2, "members": [MIRA, KIM] }));
        h.yes(SAM, &r);
        (h, r)
    };
    let (one, _) = adopted();
    let (two, _) = adopted();
    let r = two.propose(SAM, json!({ "guests": false }));
    two.yes(MIRA, &r);
    let (waiting, r) = adopted();
    waiting.supersede(KIM, &r, json!({ "at_once": 4 }));
    vec![
        (
            "nothing",
            House::opted_in(Ratify::Majority, Ratify::Majority),
        ),
        ("one rule", one),
        ("two rules", two),
        ("Kim's change waiting", waiting),
    ]
}

#[test]
fn nothing_one_member_writes_alone_changes_what_a_lend_allows() {
    let mut tried = 0;
    for (name, start) in starts() {
        let before = start.lend();
        for (said, play) in moves(&start, KIM).into_iter().chain(moves(&start, HELPER)) {
            let h = start.copy();
            play(&h);
            assert_eq!(h.lend(), before, "{name}: {said}");
            tried += 1;
        }
    }
    println!("one act by a member or an agent: {tried} tried");
    assert!(tried > 150);
}

#[test]
fn nothing_one_member_and_their_agent_write_together_changes_what_a_lend_allows() {
    let mut tried = 0;
    for (name, start) in starts() {
        let before = start.lend();
        for (first, play) in moves(&start, KIM).into_iter().chain(moves(&start, HELPER)) {
            let mid = start.copy();
            play(&mid);
            for (second, then) in moves(&mid, HELPER).into_iter().chain(moves(&mid, KIM)) {
                let h = mid.copy();
                then(&h);
                assert_eq!(h.lend(), before, "{name}: {first}, then {second}");
                tried += 1;
            }
        }
    }
    println!("two acts by a member and their agent: {tried} tried");
    assert!(tried > 10_000);
}

// ── what the reading says of its own evidence (review 2026-12-14) ──

#[test]
fn a_rule_in_force_whose_value_is_missing_closes_the_reading_rather_than_lift_it() {
    // The carrier delivers the house's rule and its yeses but not the value written with it: the reading cannot know
    // what the house agreed, so it says which rule's value is missing and reads nothing, never the lender's offer.
    let h = House::opted_in(Ratify::Majority, Ratify::Majority);
    let r = h.propose(MIRA, two_at_once());
    let held = h.copy();
    let body = h.acts.borrow_mut().pop().unwrap();
    assert!(matches!(body.kind, ActKind::Annotation { .. }));
    // Proposed only, its missing value decides nothing: the house reads as before.
    assert_eq!(h.lend(), offer());
    h.yes(SAM, &r);
    held.yes(SAM, &r);
    let read = |h: &House| {
        agreed(
            &h.members.borrow(),
            &h.acts.borrow(),
            &root(),
            h.now(),
            LEND_TERMS,
        )
        .map(Agreed::values)
    };
    assert_eq!(read(&h), Err(CanonError::Missing(r.clone())));
    assert_eq!(held.lend().limit, n16(2));
    // A value of another kind the rule names is not this reading's to miss.
    let other = House::opted_in(Ratify::Majority, Ratify::Majority);
    let source = Some(pin("other.kind/1", json!({ "x": 1 }).as_object().unwrap()));
    let at = other.tick();
    let id = other.put_at(
        ActKind::Assert {
            text: "Other.".into(),
            from: None,
            source,
        },
        MIRA,
        at,
    );
    let scoped = ActKind::Scoped {
        commitment: ActId::from_raw(&id),
        scope: root(),
    };
    other.put_at(scoped, MIRA, at);
    other.yes(SAM, &id);
    assert!(read(&other).is_ok_and(|v| v.is_some()));
}

#[test]
fn the_reading_names_its_evidence_so_two_records_alike_in_size_and_newest_act_differ() {
    let h = House::opted_in(Ratify::Majority, Ratify::Majority);
    let r = h.propose(MIRA, two_at_once());
    let other = h.copy();
    h.yes(SAM, &r);
    other.no(SAM, &r);
    for x in [&h, &other] {
        x.propose(KIM, json!({ "guests": false }));
    }
    assert_eq!(h.acts.borrow().len(), other.acts.borrow().len());
    assert_ne!(h.lend(), other.lend());
    let (a, b) = (h.values().unwrap(), other.values().unwrap());
    assert_ne!(a.evidence, b.evidence);
    // The same evidence in another order is the same evidence, and reads the same.
    let shuffled = h.copy();
    shuffled.acts.borrow_mut().reverse();
    shuffled.members.borrow_mut().reverse();
    assert_eq!(shuffled.values().unwrap().evidence, a.evidence);
    assert_eq!(shuffled.values(), h.values());
    // Read at another moment, the evidence is the same record.
    assert_eq!(h.values_at(h.now() - 1).unwrap().evidence, a.evidence);
}

#[test]
fn a_consent_wait_names_the_moment_it_ends_as_when_to_read_again() {
    let h = House::opted_in(Ratify::Majority, Ratify::Consent { days: 2 });
    h.propose(MIRA, two_at_once());
    let written = h.now();
    let due = written + 2 * 86_400;
    for t in [0, 172_799] {
        let v = h.values_at(written + t).unwrap();
        assert!(v.in_force.is_empty());
        assert_eq!(v.recheck, eudoxia::Recheck::Before(due), "{t}");
    }
    for t in [172_800, 172_801] {
        let v = h.values_at(written + t).unwrap();
        assert_eq!(v.in_force.len(), 1);
        assert_eq!(v.recheck, eudoxia::Recheck::OnSourceChange, "{t}");
    }
}

#[test]
fn values_that_narrow_a_field_alike_are_all_cited_whatever_their_order() {
    let make = |rule: &str, v: Value| -> Terms {
        let mut v = v.as_object().unwrap().clone();
        v.insert("about".into(), json!(rule));
        serde_json::from_value(Value::Object(v)).unwrap()
    };
    let a = make("A", json!({ "members": [MIRA, SAM], "at_once": 2 }));
    let b = make("B", json!({ "members": [SAM, KIM], "at_once": 2 }));
    let c = make("C", json!({ "at_once": 3 }));
    let cited = |values: &[Terms]| {
        let n = narrow(&offer(), "films", None, values);
        let mut by: Vec<_> = (n.by.iter())
            .map(|(f, i)| (*f, values[*i].about.clone()))
            .collect();
        by.sort();
        (n.offer, by)
    };
    let first = cited(&[a.clone(), b.clone(), c.clone()]);
    assert_eq!(first, cited(&[c, b, a]));
    assert!(first.0.opens(SAM) && !first.0.opens(KIM) && !first.0.opens(MIRA));
    let s = String::from;
    assert_eq!(
        first.1,
        [
            (Field::AtOnce, s("A")),
            (Field::AtOnce, s("B")),
            (Field::Members, s("A")),
            (Field::Members, s("B")),
        ]
    );
}

#[test]
fn a_rule_written_as_svrngs_dates_it_holds_once_most_of_the_house_agrees() {
    // svrngs dates each entry after the newest it holds, and a placement names its rule's id: the rule, its placement
    // in the room and its value land seconds apart. Its author placed it before anyone spoke to it, so it is in the room.
    let h = House::opted_in(Ratify::Majority, Ratify::Majority);
    let value = two_at_once();
    let at = h.tick();
    let source = Some(pin(LEND_TERMS, value.as_object().unwrap()));
    let text = "Lend rule: two at once.".into();
    let r = h.put_at(
        ActKind::Assert {
            text,
            from: None,
            source,
        },
        MIRA,
        at,
    );
    let scoped = ActKind::Scoped {
        commitment: ActId::from_raw(&r),
        scope: root(),
    };
    h.put_at(scoped, MIRA, at + 1);
    let mut body = value.as_object().unwrap().clone();
    body.insert("about".into(), json!(r));
    h.put_at(
        ActKind::Annotation {
            kind: LEND_TERMS.into(),
            body,
        },
        MIRA,
        at + 2,
    );
    assert_eq!(h.lend(), offer(), "Mira alone is not most of three");
    h.yes(SAM, &r);
    assert!(h.in_force(&r));
    assert_eq!(h.lend().limit, n16(2));
    // Placed only after Kim spoke to it, the placement is a request of its own, and the rule is in no room.
    let h = House::opted_in(Ratify::Majority, Ratify::Majority);
    let at = h.tick();
    let text = "Lend rule: two at once.".into();
    let source = Some(pin(LEND_TERMS, value.as_object().unwrap()));
    let r = h.put_at(
        ActKind::Assert {
            text,
            from: None,
            source,
        },
        MIRA,
        at,
    );
    h.yes(KIM, &r);
    let scoped = ActKind::Scoped {
        commitment: ActId::from_raw(&r),
        scope: root(),
    };
    h.put(scoped, MIRA);
    h.yes(SAM, &r);
    assert!(!h.in_force(&r));
    assert_eq!(h.lend(), offer());
}
