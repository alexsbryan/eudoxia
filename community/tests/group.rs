//! The lean engine's own stories (lean plan §1.1, the prospective cases): each the law it names, on the engine alone.
use canon_core::{Act, ActKind};
use eudoxia_community::group::{
    self, ACCEPTS, Active, Amount, Asked, Caution, Decision, Declared, Entry, GroupState, Job,
    Learned, Limit, Offer, Reason, Record, Seat, Setting, Slice, Span, Starts, State, Takes,
    ThingId, Use, Value, Who, Why,
};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;

fn act(v: Json, at: i64, by: &str) -> Act {
    Act::new(
        serde_json::from_value::<ActKind>(v).unwrap(),
        at,
        format!("human:{by}-key"),
    )
}

/// A group of `people`, deciding by most of them from t=1000, as a carrier states its members.
struct Group {
    people: Vec<&'static str>,
    acts: Vec<Act>,
}

impl Group {
    fn new(people: &[&'static str]) -> Self {
        let mut g = Group {
            people: people.to_vec(),
            acts: vec![],
        };
        g.put(
            json!({"op":"ratification","text":"Most of you agree.","rule":{"rule":"majority"}}),
            1000,
            people[0],
        );
        g
    }
    fn put(&mut self, v: Json, at: i64, by: &str) -> String {
        let a = act(v, at, by);
        let id = a.id.to_string();
        self.acts.push(a);
        id
    }
    fn propose(&mut self, value: Value, at: i64, by: &str) -> String {
        let text = Setting { scope: None, value }.text();
        self.put(json!({"op":"assert","text":text}), at, by)
    }
    fn yes(&mut self, id: &str, at: i64, by: &str) {
        self.put(
            json!({"op":"position","about":id,"pull":"toward","because":""}),
            at,
            by,
        );
    }
    /// `value` proposed by the first person and carried by everyone else's yes a second later.
    fn carried(&mut self, value: Value, at: i64) -> String {
        let id = self.propose(value, at, self.people[0]);
        for p in self.people.clone().into_iter().skip(1) {
            self.yes(&id, at + 1, p);
        }
        id
    }
    fn members(&self) -> Vec<Act> {
        let g = "house:g1";
        let grant = |who: String| {
            Act::new(
                serde_json::from_value(json!({"op":"grant","holder":who,"scope":"house"})).unwrap(),
                1,
                g,
            )
        };
        let mut m = vec![Act::new(
            serde_json::from_value(json!({"op":"grant","holder":g,"scope":"house"})).unwrap(),
            0,
            g,
        )];
        m.extend(self.people.iter().map(|p| grant(format!("human:{p}-key"))));
        m
    }
    fn state(&self, at: i64) -> GroupState {
        group::fold_slice(
            &Slice {
                members: self.members(),
                acts: self.acts.clone(),
                complete: true,
                unsure: vec![],
            },
            at,
        )
    }
    /// The same record as a carrier hands it over, each act an entry of its writer's, in order.
    fn record(&self) -> Record {
        let mut seq: BTreeMap<String, u64> = BTreeMap::new();
        let entries = (self.acts.iter().enumerate())
            .map(|(i, a)| {
                let k = a.actor.strip_prefix("human:").unwrap().to_string();
                let n = seq.entry(k.clone()).or_default();
                *n += 1;
                let mut kind = serde_json::to_value(&a.kind).unwrap();
                kind.as_object_mut().unwrap().remove("actor");
                Entry {
                    id: format!("{i:064x}"),
                    actor: k.clone(),
                    person: k.clone(),
                    person_key: Some(k),
                    seq: *n,
                    ts_unix: a.ts_unix,
                    corrects: None,
                    voided: false,
                    payload: Some(json!({"app":"group-rules","kind":"act","act":kind,"refs":2})),
                    on_behalf_of: None,
                }
            })
            .collect();
        let spans = (self.people.iter())
            .map(|p| Span {
                person: p.to_string(),
                joined: None,
                left: None,
                person_key: format!("{p}-key"),
            })
            .collect();
        Record {
            group: "g1".into(),
            app: "group-rules".into(),
            entries,
            spans,
            gaps: vec![],
        }
    }
}

fn films() -> ThingId {
    ThingId("ada-key/films-1".into())
}

fn offer(thing: ThingId, unit: &str) -> Offer {
    let most = if unit == "days" { 3 } else { 72 };
    let ops = BTreeMap::from([(
        "feature".to_string(),
        Declared::Amount {
            unit: unit.into(),
            most: Some(most),
        },
    )]);
    Offer {
        thing,
        at_once: None,
        guests: true,
        ops,
    }
}

fn member(k: &str) -> Who {
    Who::Member(format!("{k}-key"))
}

fn feature(who: Who, jobs: &[&str], days: i64) -> Use {
    Use {
        who,
        thing: films(),
        jobs: jobs
            .iter()
            .map(|j| Active {
                job: j.to_string(),
                seat: None,
                accepted: None,
            })
            .collect(),
        op: Some(Asked {
            key: None,
            op: "feature".into(),
            amount: Some(Amount {
                value: days,
                unit: "days".into(),
            }),
        }),
    }
}

fn job(name: &str, takes: Takes) -> Value {
    Value::Job(Job {
        thing: Some(films()),
        name: name.into(),
        may: ["feature".to_string()].into(),
        starts: Starts::OnDecision,
        takes,
    })
}

fn seat(job: &str, who: &str) -> Value {
    Value::Seat(Seat {
        job: job.into(),
        member: format!("{who}-key"),
    })
}

fn reason(d: &Decision) -> Option<Reason> {
    match d {
        Decision::Permit { .. } => None,
        Decision::Refused { reason, .. } | Decision::Unknown { reason } => Some(*reason),
    }
}

#[test]
fn the_active_set_is_judged_whole_before_any_grant() {
    let mut g = Group::new(&["ana", "bo", "kim"]);
    let curator = g.carried(job("curator", Takes::Named), 1100);
    let editor = g.carried(job("editor", Takes::Named), 1200);
    g.carried(seat(&curator, "kim"), 1300);
    g.carried(seat(&editor, "ana"), 1400);
    let s = g.state(2000);
    let o = offer(films(), "days");
    assert_eq!(
        reason(&group::check(
            &s,
            &o,
            &feature(member("kim"), &["curator"], 1)
        )),
        None
    );
    // Curator grants, but editor is Ana's: the set names a job Kim isn't assigned.
    let d = group::check(&s, &o, &feature(member("kim"), &["curator", "editor"], 1));
    assert_eq!(reason(&d), Some(Reason::NotAppointed));
}

#[test]
fn a_unit_other_than_the_one_agreed_is_unreadable_never_converted() {
    let mut g = Group::new(&["ana", "bo", "kim"]);
    let curator = g.carried(job("curator", Takes::Held), 1100);
    g.carried(seat(&curator, "kim"), 1200);
    let most = BTreeMap::from([(
        "feature".to_string(),
        Amount {
            value: 2,
            unit: "days".into(),
        },
    )]);
    g.carried(
        Value::Limit(Limit {
            thing: Some(films()),
            most,
            ..Limit::default()
        }),
        1300,
    );
    let s = g.state(2000);
    let asked = |unit: &str, n| Use {
        op: Some(Asked {
            key: None,
            op: "feature".into(),
            amount: Some(Amount {
                value: n,
                unit: unit.into(),
            }),
        }),
        ..feature(member("kim"), &[], n)
    };
    // In days, the group's two holds.
    assert!(matches!(
        group::check(&s, &offer(films(), "days"), &asked("days", 3)),
        Decision::Refused {
            reason: Reason::OverGroup,
            ..
        }
    ));
    // The app now declares hours: 48 hours is never read as two days, nor 2 as two hours.
    for n in [2, 48] {
        let d = group::check(&s, &offer(films(), "hours"), &asked("hours", n));
        assert_eq!(
            d,
            Decision::Refused {
                reason: Reason::Unreadable,
                instead: None
            },
            "{n} hours"
        );
    }
    // Until the group decides again, in hours.
    let most = BTreeMap::from([(
        "feature".to_string(),
        Amount {
            value: 30,
            unit: "hours".into(),
        },
    )]);
    let old = g
        .acts
        .iter()
        .rev()
        .find(|a| matches!(a.kind, ActKind::Assert { .. }))
        .unwrap()
        .id
        .to_string();
    let text = Setting {
        scope: None,
        value: Value::Limit(Limit {
            thing: Some(films()),
            most,
            ..Limit::default()
        }),
    }
    .text();
    let id = g.put(
        json!({"op":"supersede","text":text,"old":[old],"rationale":""}),
        2100,
        "ana",
    );
    g.yes(&id, 2101, "bo");
    let s = g.state(3000);
    assert_eq!(
        reason(&group::check(
            &s,
            &offer(films(), "hours"),
            &asked("hours", 30)
        )),
        None
    );
    assert!(matches!(
        group::check(&s, &offer(films(), "hours"), &asked("hours", 31)),
        Decision::Refused {
            reason: Reason::OverGroup,
            ..
        }
    ));
}

#[test]
fn one_submission_counts_once_and_an_identical_one_after_it_is_resolved_counts_afresh() {
    let mut g = Group::new(&["ana", "bo", "cy", "dee"]);
    let two = Value::Limit(Limit {
        thing: Some(films()),
        at_once: core::num::NonZeroU16::new(2),
        ..Limit::default()
    });
    let first = g.propose(two.clone(), 1100, "ana");
    // The reply was lost; the page wrote it again a second later: a new id, the same submission.
    let again = g.propose(two.clone(), 1101, "ana");
    assert_ne!(first, again);
    g.yes(&again, 1102, "bo");
    g.yes(&first, 1103, "bo");
    g.yes(&first, 1104, "cy");
    let s = g.state(1200);
    let state = |id: &str| s.proposals.iter().find(|p| p.act == id).unwrap().state;
    assert_eq!(state(&again), State::NotInEffect(Why::AlreadyProposed));
    assert_eq!(state(&first), State::Agreed);
    // Exactly one setting in force, and the yes to the copy counted for nothing.
    let held = |s: &GroupState| {
        s.views[0]
            .settings
            .iter()
            .filter(|h| h.standing == group::Standing::In)
            .count()
    };
    assert_eq!(held(&s), 1);
    // Once an earlier one is resolved (here, turned down), the same terms filed again are a new submission.
    let three = Value::Limit(Limit {
        thing: Some(films()),
        at_once: core::num::NonZeroU16::new(3),
        ..Limit::default()
    });
    let turned = g.propose(three.clone(), 1300, "ana");
    for p in ["bo", "cy", "dee"] {
        g.put(
            json!({"op":"position","about":turned,"pull":"against","because":""}),
            1301,
            p,
        );
    }
    let later = g.propose(three, 1400, "ana");
    for p in ["bo", "cy"] {
        g.yes(&later, 1401, p);
    }
    let s = g.state(1500);
    let state = |id: &str| s.proposals.iter().find(|p| p.act == id).unwrap().state;
    assert_eq!(state(&turned), State::NotInEffect(Why::Refused));
    assert_eq!(state(&later), State::Agreed);
    assert_eq!(held(&s), 2);
}

#[test]
fn a_thing_lent_in_anothers_place_under_its_name_never_takes_its_grants() {
    let mut g = Group::new(&["ana", "bo", "kim"]);
    let curator = g.carried(job("curator", Takes::Held), 1100);
    g.carried(seat(&curator, "kim"), 1200);
    let s = g.state(2000);
    let mut u = feature(member("kim"), &[], 1);
    assert_eq!(reason(&group::check(&s, &offer(films(), "days"), &u)), None);
    // Deleted and shared again as "films": a fresh id. Its name is the same; nothing the group agreed is.
    let fresh = ThingId("ada-key/films-2".into());
    u.thing = fresh.clone();
    assert_eq!(
        reason(&group::check(&s, &offer(fresh, "days"), &u)),
        Some(Reason::Unsupported)
    );
}

#[test]
fn two_holders_one_seated_again_while_a_use_is_in_flight() {
    let mut g = Group::new(&["ana", "bo", "kim", "dee"]);
    let curator = g.carried(job("curator", Takes::Held), 1100);
    let kims = g.carried(seat(&curator, "kim"), 1200);
    g.carried(seat(&curator, "dee"), 1300);
    let o = offer(films(), "days");
    let witness = |s: &GroupState, who| match group::check(s, &o, &feature(member(who), &[], 1)) {
        Decision::Permit { witness, .. } => witness,
        d => panic!("{who}: {d:?}"),
    };
    let before = g.state(2000);
    let (kim, dee) = (witness(&before, "kim"), witness(&before, "dee"));
    // While Kim's change waits at the door, her seat is taken away and she is seated again.
    let removal = g.put(json!({"op":"retract","target":kims}), 2100, "ana");
    for p in ["bo", "dee"] {
        g.yes(&removal, 2101, p);
    }
    g.carried(seat(&curator, "kim"), 2200);
    let after = g.state(3000);
    // Kim holds the job again, by another seat: the witness her change was admitted on is gone, so the door sends
    // nothing; Dee's is exactly what it was.
    assert_ne!(witness(&after, "kim"), kim);
    assert_eq!(witness(&after, "dee"), dee);
    // In between, Kim held nothing.
    assert_eq!(
        reason(&group::check(
            &g.state(2150),
            &o,
            &feature(member("kim"), &[], 1)
        )),
        Some(Reason::Withdrawn)
    );
}

/// Close-tabs (house-review round 2): a procedure in force at t=1000; Ada files one typed ballot under it and Dee
/// agrees. The third viewer is refused from the moment Dee's yes is recorded: nothing else is written, by anyone.
#[test]
fn close_tabs_an_ordinary_ballot_holds_from_the_last_yes_with_every_browser_closed() {
    let mut g = Group::new(&["ada", "dee", "eve"]);
    let two = Value::Limit(Limit {
        thing: Some(films()),
        at_once: core::num::NonZeroU16::new(2),
        ..Limit::default()
    });
    let ballot = g.propose(two, 1100, "ada");
    let s = g.state(1150);
    let p = s.proposals.iter().find(|p| p.act == ballot).unwrap();
    // One more yes, from either: the page says what is pending.
    assert_eq!(
        (p.state, p.needs.as_ref().map(|n| n.yeses)),
        (State::Proposed, Some(1))
    );
    g.yes(&ballot, 1200, "dee");
    let watch = Use {
        who: member("eve"),
        thing: films(),
        jobs: vec![],
        op: None,
    };
    let o = Offer {
        thing: films(),
        at_once: None,
        guests: true,
        ops: BTreeMap::new(),
    };
    let at_once = |at| match group::check(&g.state(at), &o, &watch) {
        Decision::Permit { layers, .. } => layers.group.at_once.map(|n| n.get()),
        d => panic!("{d:?}"),
    };
    // Before Dee's yes the group counts nobody; at its second, two at once: two already in, the third is refused.
    assert_eq!(at_once(1199), None);
    assert_eq!(at_once(1200), Some(2));
    assert_eq!(at_once(9_999_999), Some(2));
}

#[test]
fn acceptance_starts_a_seat_only_where_the_job_says_so() {
    let mut g = Group::new(&["ana", "bo", "kim"]);
    let curator = Value::Job(Job {
        thing: Some(films()),
        name: "curator".into(),
        may: ["feature".into()].into(),
        starts: Starts::OnAcceptance,
        takes: Takes::Held,
    });
    let job = g.carried(curator, 1100);
    let kims = g.propose(seat(&job, "kim"), 1200, "ana");
    // Kim accepts before the group agrees the seat: an acceptance of what was not yet hers counts for nothing.
    g.put(json!({"op": ACCEPTS, "appointment": kims}), 1210, "kim");
    g.yes(&kims, 1250, "bo");
    let o = offer(films(), "days");
    let u = feature(member("kim"), &[], 1);
    assert_eq!(
        reason(&group::check(&g.state(1300), &o, &u)),
        Some(Reason::AwaitingAcceptance)
    );
    g.put(json!({"op": ACCEPTS, "appointment": kims}), 1400, "kim");
    assert_eq!(reason(&group::check(&g.state(1500), &o, &u)), None);
}

/// Continuity beyond the tip: what was learned travels in and out of the pure fold, so a record that comes back with
/// the same newest entries after a hole folds to the same state, and one rolled back reads as a gap across a restart.
#[test]
fn complete_hole_complete_and_a_rollback_remembered_across_a_restart() {
    let mut g = Group::new(&["ana", "bo", "kim"]);
    g.carried(
        Value::Limit(Limit {
            thing: Some(films()),
            at_once: core::num::NonZeroU16::new(2),
            ..Limit::default()
        }),
        1100,
    );
    let whole = g.record();
    let (first, learned) = group::fold(&whole, 2000, &Learned::default(), Caution::Light);
    // A hole in Bo's chain is reported; the newest entries (the tips) are exactly as they were.
    let mut holed = whole.clone();
    holed.gaps.push(group::RecordGap::SequenceHole {
        actor: "bo-key".into(),
        from: 1,
        to: 1,
    });
    let tips = |r: &Record| {
        r.entries
            .iter()
            .map(|e| (e.actor.clone(), e.seq, e.id.clone()))
            .max()
    };
    assert_eq!(tips(&holed), tips(&whole));
    let (paused, learned) = group::fold(&holed, 2000, &learned, Caution::Light);
    assert_ne!(
        paused.evidence, first.evidence,
        "a cache keyed by the tip would serve the whole state"
    );
    assert!(
        paused
            .unknown
            .iter()
            .any(|u| u.reason == Reason::Incomplete)
    );
    let (again, learned) = group::fold(&whole, 2000, &learned, Caution::Light);
    assert_eq!(again, first, "whole again, the same state");
    // Restart: what was learned is written and read back whole; the record now comes back without Kim's newest.
    let learned: Learned = serde_json::from_str(&serde_json::to_string(&learned).unwrap()).unwrap();
    let mut rolled = whole.clone();
    rolled.entries.pop();
    let (s, _) = group::fold(&rolled, 2000, &learned, Caution::Light);
    assert!(
        s.unknown.iter().any(|u| u.reason == Reason::Incomplete),
        "a rollback never reads whole"
    );
    // Without what was learned, the same shorter record would read whole: the pure Learned is what carries it.
    let (s, _) = group::fold(&rolled, 2000, &Learned::default(), Caution::Light);
    assert!(s.unknown.is_empty());
}

#[test]
fn a_proposal_filed_before_its_scope_has_a_procedure_never_counts() {
    let mut g = Group {
        people: vec!["ana", "bo"],
        acts: vec![],
    };
    let early = g.propose(
        Value::Limit(Limit {
            thing: Some(films()),
            at_once: core::num::NonZeroU16::new(1),
            ..Limit::default()
        }),
        900,
        "ana",
    );
    g.yes(&early, 901, "bo");
    g.put(
        json!({"op":"ratification","text":"Most of you agree.","rule":{"rule":"majority"}}),
        1000,
        "ana",
    );
    let s = g.state(2000);
    let p = s.proposals.iter().find(|p| p.act == early).unwrap();
    assert_eq!(p.state, State::NotInEffect(Why::NoProcedure));
    // A setting placed in a scope with no procedure of its own waits for one, never borrowing the main one.
    let text = Setting {
        scope: Some("house.limits".into()),
        value: Value::Limit(Limit {
            at_once: core::num::NonZeroU16::new(1),
            ..Limit::default()
        }),
    }
    .text();
    let scoped = g.put(json!({"op":"assert","text":text}), 2100, "ana");
    g.yes(&scoped, 2101, "bo");
    let s = g.state(3000);
    assert_eq!(
        s.proposals.iter().find(|p| p.act == scoped).unwrap().state,
        State::NotInEffect(Why::NoProcedure)
    );
}

/// A procedure, once adopted, is changed only by adopting another: no one undoes it alone, its author included, by a
/// revert or a supersession, as canon's institution reader holds a room's (canon-institution `adopted`).
#[test]
fn a_procedure_is_never_undone_by_one_persons_revert_or_supersession() {
    let unanimous = json!({"op":"ratification","text":"Everyone agrees.","rule":{"rule":"unanimous"},"scope":"house.limits","governs":"all"});
    let limit = Setting {
        scope: Some("house.limits".into()),
        value: Value::Limit(Limit {
            at_once: core::num::NonZeroU16::new(1),
            ..Limit::default()
        }),
    }
    .text();
    for (by, how) in [("kim", "revert"), ("ana", "revert"), ("kim", "supersede")] {
        let mut g = Group::new(&["ana", "bo", "kim"]);
        let room = g.put(unanimous.clone(), 1010, "ana");
        g.yes(&room, 1011, "bo");
        let undo = match how {
            "revert" => json!({"op":"revert","targets":[room],"rationale":"out"}),
            _ => json!({"op":"supersede","old":[room],"text":"Anyone decides."}),
        };
        g.put(undo, 1020, by);
        let p = g.put(json!({"op":"assert","text":limit}), 1030, "ana");
        g.yes(&p, 1031, "bo");
        // A rule in prose put there too, which canon reads by its own procedure for the scope.
        let prose = g.put(
            json!({"op":"assert","text":"Quiet after ten."}),
            1033,
            "ana",
        );
        let scoped = json!({"op":"scoped","commitment":prose,"scope":"house.limits"});
        g.put(scoped, 1034, "ana");
        g.yes(&prose, 1035, "bo");
        let s = g.state(2000);
        let said = s.proposals.iter().find(|x| x.act == prose).unwrap().state;
        assert_eq!(
            said,
            State::Proposed,
            "{by} {how}: the prose rule still waits on Kim"
        );
        let scope = Some("house.limits".to_string());
        assert!(
            s.procedures.contains(&(scope, group::Procedure::Unanimous)),
            "{by} {how}: {:?}",
            s.procedures
        );
        let state = s.proposals.iter().find(|x| x.act == p).unwrap().state;
        assert_eq!(state, State::Proposed, "{by} {how}: still waits on Kim");
        g.yes(&p, 1032, "kim");
        let state = g
            .state(2000)
            .proposals
            .iter()
            .find(|x| x.act == p)
            .unwrap()
            .state;
        assert_eq!(state, State::Agreed, "{by} {how}: everyone agreed");
    }
}

/// A change of procedure is decided once, at the first moment it carries, as a setting is: a yes taken back after
/// that never reopens it, and a yes dated before the second it was put never counts.
#[test]
fn a_change_of_procedure_is_decided_once_from_when_it_was_put() {
    let unanimous = json!({"op":"ratification","text":"Everyone agrees.","rule":{"rule":"unanimous"},"scope":"house.limits"});
    let scope = Some("house.limits".to_string());
    let adopted = |s: &GroupState| {
        s.procedures
            .contains(&(scope.clone(), group::Procedure::Unanimous))
    };
    let mut g = Group::new(&["ana", "bo", "kim"]);
    let room = g.put(unanimous.clone(), 1010, "ana");
    let yes = g.put(
        json!({"op":"position","about":room,"pull":"toward","because":""}),
        1011,
        "bo",
    );
    g.put(
        json!({"op":"revert","targets":[yes],"rationale":"Taken back."}),
        1020,
        "bo",
    );
    let s = g.state(2000);
    assert!(
        adopted(&s),
        "taken back after it carried: {:?}",
        s.procedures
    );
    // canon counts no word dated before what it answers, and counts one dated its second: the fold takes its count.
    for (said, counts) in [(1005, false), (1010, true)] {
        let mut g = Group::new(&["ana", "bo", "kim"]);
        let room = g.put(unanimous.clone(), 1010, "ana");
        g.yes(&room, said, "bo");
        let s = g.state(2000);
        assert_eq!(
            adopted(&s),
            counts,
            "a yes dated {said}, by when it was put: {:?}",
            s.procedures
        );
    }
}

/// A command approval is put to the room by its placing: a wait counts from then, never from the earlier moment its
/// words were written.
#[test]
fn a_command_waits_from_when_it_is_put_to_the_room() {
    const DAY: i64 = 86_400;
    let mut g = Group::new(&["ana", "bo", "kim"]);
    let room = json!({"op":"ratification","text":"Unless someone objects.","rule":{"rule":"consent","days":2},"scope":"house.commands"});
    let room = g.put(room, 1010, "ana");
    g.yes(&room, 1011, "bo");
    let command = group::Command {
        key: None,
        lender: "ana-key".into(),
        names: vec![],
        people: ["bo-key".into()].into(),
        resource: "printer".into(),
        v: 1,
        verb: "print".into(),
    };
    let text = Setting {
        scope: Some(group::COMMANDS.into()),
        value: Value::Command(command),
    }
    .text();
    let p = g.put(json!({"op":"assert","text":text}), 2000, "ana");
    let placed = 2000 + 2 * DAY - 100;
    g.put(
        json!({"op":"scoped","commitment":p,"scope":"house.commands"}),
        placed,
        "ana",
    );
    let state = |t| {
        g.state(t)
            .proposals
            .into_iter()
            .find(|x| x.act == p)
            .unwrap()
    };
    let early = state(2000 + 2 * DAY + 10);
    assert_eq!(
        early.state,
        State::Proposed,
        "two days from its writing: {early:?}"
    );
    assert_eq!(early.deadline, Some(placed + 2 * DAY));
    assert_eq!(state(placed + 2 * DAY + 1).state, State::Agreed);
}

/// Only someone who belongs when they put something to the group puts it: by someone not yet in it, it is never
/// decided, though silence would carry it, and it is said so, never dropped.
#[test]
fn only_who_belongs_puts_a_proposal() {
    const DAY: i64 = 86_400;
    let mut g = Group::new(&["ana", "bo", "kim"]);
    let room = json!({"op":"ratification","text":"Unless someone objects.","rule":{"rule":"consent","days":1},"scope":"house.limits"});
    let room = g.put(room, 1010, "ana");
    g.yes(&room, 1011, "bo");
    let limit = Setting {
        scope: Some("house.limits".into()),
        value: Value::Limit(Limit {
            no_guests: true,
            ..Limit::default()
        }),
    }
    .text();
    let p = g.put(json!({"op":"assert","text":limit}), 3000, "zed");
    let mut members = g.members();
    let grant = json!({"op":"grant","holder":"human:zed-key","scope":"house"});
    members.push(Act::new(
        serde_json::from_value(grant).unwrap(),
        9 * DAY,
        "house:g1",
    ));
    let s = group::fold_slice(
        &Slice {
            members,
            acts: g.acts.clone(),
            complete: true,
            unsure: vec![],
        },
        3000 + 2 * DAY,
    );
    let held = s.views[0].settings.iter().find(|h| h.act == p);
    assert_eq!(
        held.map(|h| h.standing),
        Some(group::Standing::Out),
        "{held:?}"
    );
    let put = s.proposals.iter().find(|x| x.act == p).map(|x| x.state);
    assert_eq!(put, Some(State::NotInEffect(Why::NotHolder)));
}

/// A proposal its author withdraws while it waits never carries: its quiet days passing later change nothing, so a
/// fold before them, which awaits no moment, reads as every fold after.
#[test]
fn a_proposal_withdrawn_while_it_waits_never_carries() {
    const DAY: i64 = 86_400;
    let mut g = Group::new(&["ana", "bo", "kim"]);
    let room = json!({"op":"ratification","text":"Unless someone objects.","rule":{"rule":"consent","days":1},"scope":"house.limits"});
    let room = g.put(room, 1010, "ana");
    g.yes(&room, 1011, "bo");
    let limit = Setting {
        scope: Some("house.limits".into()),
        value: Value::Limit(Limit {
            no_guests: true,
            ..Limit::default()
        }),
    }
    .text();
    let p = g.put(json!({"op":"assert","text":limit}), 3000, "ana");
    g.put(json!({"op":"retract","target":p}), 3100, "ana");
    let read = |t| {
        let s = g.state(t);
        let held = (s.views[0].settings.iter()).find(|h| h.act == p);
        let standing = held.map(|h| h.standing);
        let p = (s.proposals.iter()).find(|x| x.act == p).unwrap();
        (p.state, p.since, standing, s.recheck)
    };
    let before = read(3200);
    assert_eq!(
        before,
        (
            State::NotInEffect(Why::Withdrawn),
            None,
            Some(group::Standing::Out),
            None
        )
    );
    assert_eq!(read(3000 + DAY + 10), before);
}

#[test]
fn the_json_wrapper_refuses_anything_not_exactly_a_call() {
    let out: Json = serde_json::from_str(&group::group_json(r#"{"check":{"state":{}}}"#)).unwrap();
    assert!(out.get("error").is_some());
    let out: Json = serde_json::from_str(&group::group_json(
        r#"{"fold":{"record":{"group":"g","app":"a","entries":[],"spans":[]},"at":5,"extra":1}}"#,
    ))
    .unwrap();
    assert!(out.get("error").is_some());
}

/// Light caution, as the door's tests pin it: a group that never wrote rules stays open through a hole; once a writer
/// of its rules is known (learned before, even if none of their entries is here now) the hole holds. Strict: always.
#[test]
fn a_hole_holds_once_the_group_has_written_rules_or_always_under_strict() {
    let g = Group::new(&["ana", "bo"]);
    let mut r = g.record();
    r.entries.clear();
    r.gaps.push(group::RecordGap::SequenceHole {
        actor: "bo-key".into(),
        from: 1,
        to: 2,
    });
    let incomplete = |s: &GroupState| s.unknown.iter().any(|u| u.reason == Reason::Incomplete);
    let (s, _) = group::fold(&r, 2000, &Learned::default(), Caution::Light);
    assert!(!incomplete(&s), "never wrote rules: open");
    let wrote = Learned {
        writers: ["bo-key".to_string()].into(),
        ..Learned::default()
    };
    let (s, _) = group::fold(&r, 2000, &wrote, Caution::Light);
    assert!(incomplete(&s), "a known writer's hole");
    let (s, _) = group::fold(&r, 2000, &Learned::default(), Caution::Strict);
    assert!(incomplete(&s), "strict");
}

/// Narrowing comes from the types: two member lists in force meet as the people both name, never either.
#[test]
fn member_lists_in_force_meet_as_the_people_every_one_names() {
    let mut g = Group::new(&["ana", "bo", "kim"]);
    let only = |names: &[&str]| {
        Value::Limit(Limit {
            thing: Some(films()),
            members: Some(names.iter().map(|n| format!("{n}-key")).collect()),
            ..Limit::default()
        })
    };
    g.carried(only(&["ana", "bo"]), 1100);
    g.carried(only(&["bo", "kim"]), 1200);
    let s = g.state(2000);
    let o = offer(films(), "days");
    let watch = |who| Use {
        who: member(who),
        thing: films(),
        jobs: vec![],
        op: None,
    };
    assert_eq!(reason(&group::check(&s, &o, &watch("bo"))), None);
    // The group's layer a page draws says the same: Bo alone.
    let members = group::layers(&s, &o).group.members;
    assert_eq!(members, Some(["bo-key".to_string()].into()));
    for who in ["ana", "kim"] {
        assert_eq!(
            reason(&group::check(&s, &o, &watch(who))),
            Some(Reason::Members),
            "{who}"
        );
    }
}

/// A job written without `takes` is named with each request: holding it alone never lets an ordinary action through.
#[test]
fn a_job_written_without_takes_is_named_with_each_request() {
    let mut g = Group::new(&["ana", "bo", "kim"]);
    let value: Value = serde_json::from_value(
        json!({"job": {"thing": films(), "name": "curator", "may": ["feature"]}}),
    )
    .unwrap();
    let curator = g.carried(value, 1100);
    g.carried(seat(&curator, "kim"), 1200);
    let s = g.state(2000);
    let o = offer(films(), "days");
    let unnamed = feature(member("kim"), &[], 1);
    assert_eq!(
        reason(&group::check(&s, &o, &unnamed)),
        Some(Reason::NotActivated)
    );
    assert_eq!(
        reason(&group::check(
            &s,
            &o,
            &feature(member("kim"), &["curator"], 1)
        )),
        None
    );
}

/// The vote review (house-review, revote.mjs): who is still waited on, and whose yes could carry a proposal, are read
/// from the answers canon counts. Four members, most of them deciding: Mira proposes at 1100.
struct Vote {
    g: Group,
    id: String,
}

impl Vote {
    fn new() -> Self {
        let mut g = Group::new(&["mira", "kim", "sam", "leo"]);
        let two = Value::Limit(Limit {
            thing: Some(films()),
            at_once: core::num::NonZeroU16::new(2),
            ..Limit::default()
        });
        let id = g.propose(two, 1100, "mira");
        Vote { g, id }
    }
    fn yes(&mut self, at: i64, by: &str) -> String {
        let id = self.id.clone();
        self.g.put(
            json!({"op":"position","about":id,"pull":"toward","because":""}),
            at,
            by,
        )
    }
    fn no(&mut self, at: i64, by: &str) -> String {
        let id = self.id.clone();
        self.g.put(
            json!({"op":"position","about":id,"pull":"against","because":""}),
            at,
            by,
        )
    }
    fn undo(&mut self, act: &str, at: i64, by: &str) {
        self.g.put(json!({"op":"revert","targets":[act]}), at, by);
    }
    /// Its state, when agreed, who is waited on, and whose yes could carry it, at `at`.
    fn read(&self, at: i64) -> (State, Option<i64>, Vec<String>, Vec<String>) {
        let s = self.g.state(at);
        let p = s
            .proposals
            .iter()
            .find(|p| p.act == self.id)
            .unwrap()
            .clone();
        let from = p.needs.map(|n| n.from).unwrap_or_default();
        (p.state, p.since, p.unanswered, from)
    }
    fn limit(&self, at: i64) -> Option<u16> {
        let o = Offer {
            thing: films(),
            at_once: None,
            guests: true,
            ops: BTreeMap::new(),
        };
        group::layers(&self.g.state(at), &o)
            .group
            .at_once
            .map(|n| n.get())
    }
}

fn keys(people: &[&str]) -> Vec<String> {
    people.iter().map(|p| format!("{p}-key")).collect()
}

#[test]
fn a_yes_taken_back_leaves_its_writer_waited_on_and_either_fresh_yes_carries_it() {
    for third in ["kim", "leo"] {
        let mut v = Vote::new();
        let kims = v.yes(1200, "kim");
        v.undo(&kims, 1250, "kim");
        v.yes(1300, "sam");
        // Mira and Sam: two of four, still waiting; Kim's yes was taken back, so Kim is asked again, as is Leo.
        let (state, since, unanswered, from) = v.read(1400);
        assert_eq!((state, since), (State::Proposed, None));
        assert_eq!(unanswered, keys(&["kim", "leo"]));
        assert_eq!(from, keys(&["kim", "leo"]));
        assert_eq!(v.limit(1400), None);
        // Either one's fresh yes alone carries it, from that later instant.
        v.yes(1500, third);
        assert_eq!(v.read(1600).0, State::Agreed, "{third}");
        assert_eq!(v.read(1600).1, Some(1500), "{third}");
        assert_eq!((v.limit(1499), v.limit(1500)), (None, Some(2)), "{third}");
    }
}

/// Which words answer a proposal is canon's: none dated before it, so its writer is still waited on, and every one
/// dated from its second on.
#[test]
fn a_yes_dated_before_its_proposal_is_no_answer_and_one_in_its_second_is() {
    let mut v = Vote::new();
    v.yes(1099, "kim");
    v.yes(1300, "sam");
    let (state, _, unanswered, from) = v.read(1400);
    assert_eq!(state, State::Proposed);
    assert_eq!(unanswered, keys(&["kim", "leo"]));
    assert_eq!(from, keys(&["kim", "leo"]));
    let s = v.g.state(1400);
    let p = s.proposals.iter().find(|p| p.act == v.id).unwrap();
    assert_eq!(
        p.answers.len(),
        1,
        "only Sam's yes is shown: {:?}",
        p.answers
    );
    v.yes(1500, "kim");
    assert_eq!(v.read(1600).1, Some(1500));
    // Dated the second Mira put it, Kim's yes answers it: she is no longer waited on, and three of four carry it.
    let mut v = Vote::new();
    v.yes(1100, "kim");
    let (state, _, unanswered, _) = v.read(1200);
    assert_eq!(state, State::Proposed);
    assert_eq!(unanswered, keys(&["leo", "sam"]));
    v.yes(1300, "sam");
    assert_eq!(v.read(1400).0, State::Agreed);
    assert_eq!(v.read(1400).1, Some(1300));
}

#[test]
fn a_correction_to_no_counts_the_no_and_never_the_yes() {
    let mut v = Vote::new();
    let kims = v.yes(1200, "kim");
    v.undo(&kims, 1250, "kim");
    v.no(1250, "kim");
    v.yes(1300, "sam");
    // Kim has answered, no: only Leo is waited on, and Leo's yes makes three of four, as Kim's turning to yes would.
    let (state, _, unanswered, from) = v.read(1400);
    assert_eq!(state, State::Proposed);
    assert_eq!(unanswered, keys(&["leo"]));
    assert_eq!(from, keys(&["kim", "leo"]));
    v.yes(1500, "leo");
    assert_eq!(v.read(1600).1, Some(1500));
}

/// A no can still turn to yes while it waits, as canon counts each person by their latest word: whose yes could carry
/// it names whoever said no, the proposer after their own no too, though only those yet to answer are waited on.
#[test]
fn whose_yes_could_carry_it_names_who_said_no_and_their_turn_carries_it() {
    // Kim says no, Sam yes: Mira and Sam are two of four, and Kim's yes is a third as much as Leo's.
    let mut kim = Vote::new();
    kim.no(1200, "kim");
    kim.yes(1300, "sam");
    let (state, _, unanswered, from) = kim.read(1400);
    assert_eq!(state, State::Proposed);
    assert_eq!(unanswered, keys(&["leo"]));
    assert_eq!(from, keys(&["kim", "leo"]));
    kim.yes(1500, "kim");
    assert_eq!(kim.read(1600).1, Some(1500));

    // Mira says no to her own proposal, Kim and Sam yes: Mira's yes again is a third as much as Leo's.
    let mut mira = Vote::new();
    mira.no(1200, "mira");
    mira.yes(1300, "kim");
    mira.yes(1300, "sam");
    let (state, _, unanswered, from) = mira.read(1400);
    assert_eq!(state, State::Proposed);
    assert_eq!(unanswered, keys(&["leo"]));
    assert_eq!(from, keys(&["leo", "mira"]));
    mira.yes(1500, "mira");
    assert_eq!(mira.read(1600).1, Some(1500));
}

/// Mira's proposal under a rule that asks twice, most of them each time, `between` apart: Kim and Sam carry it once.
fn twice(people: &[&'static str], between: Json) -> Vote {
    let mut g = Group {
        people: people.to_vec(),
        acts: vec![],
    };
    let rule = json!({"rule":"twice","each":{"rule":"majority"},"between":between});
    g.put(
        json!({"op":"ratification","text":"Most of you, twice.","rule":rule}),
        1000,
        "mira",
    );
    let two = Value::Limit(Limit {
        thing: Some(films()),
        at_once: core::num::NonZeroU16::new(2),
        ..Limit::default()
    });
    let id = g.propose(two, 1100, "mira");
    let mut v = Vote { g, id };
    v.yes(1200, "kim");
    v.yes(1300, "sam");
    v
}

/// The one proposal of `s`: its state, who it waits on, how many more yeses carry it and whose, its electorate and
/// when its wait ends.
type Waits = (
    State,
    Vec<String>,
    Option<(u32, Vec<String>)>,
    Vec<String>,
    Option<i64>,
);
fn waits(s: &GroupState, id: &str) -> Waits {
    let p = s.proposals.iter().find(|p| p.act == id).unwrap();
    let needs = p.needs.clone().map(|n| (n.yeses, n.from));
    (
        p.state,
        p.unanswered.clone(),
        needs,
        p.electorate.clone(),
        p.deadline,
    )
}

/// Canon's second vote counts only yeses after the first one plus its gap, the proposer's own act none of them: who
/// it waits on and whose yes could carry it are read from that vote alone, and between the votes it waits on nobody.
#[test]
fn a_second_vote_waits_on_those_yet_to_answer_it_not_on_who_answered_the_first() {
    let mut v = twice(
        &["mira", "kim", "sam", "leo"],
        json!({"between":"days","days":1}),
    );
    // Mira, Kim and Sam carry it once at 1300; the second vote opens a day on, and counts answers after then.
    let opens = 1300 + 86_400;
    let all = keys(&["kim", "leo", "mira", "sam"]);
    // Between the votes nobody's answer counts, so it waits on nobody, and its wait ends when the second opens.
    let gap = waits(&v.g.state(50_000), &v.id);
    assert_eq!(
        gap,
        (State::Proposed, vec![], None, all.clone(), Some(opens))
    );
    // Leo's yes in the gap and Kim's at the very second it opens count for nothing; Sam's after it is one of three.
    v.yes(50_000, "leo");
    v.yes(opens, "kim");
    v.yes(opens + 300, "sam");
    v.yes(opens + 500, "mira");
    let one = waits(&v.g.state(opens + 400), &v.id);
    let rest = keys(&["kim", "leo", "mira"]);
    assert_eq!(
        one,
        (
            State::Proposed,
            rest.clone(),
            Some((2, rest)),
            all.clone(),
            None
        )
    );
    // Mira's yes is her second-vote answer: her proposal is no yes here. Kim at the opening second still waits.
    let two = waits(&v.g.state(opens + 600), &v.id);
    let rest = keys(&["kim", "leo"]);
    assert_eq!(
        two,
        (State::Proposed, rest.clone(), Some((1, rest)), all, None)
    );
    v.yes(opens + 700, "kim");
    let s = v.g.state(opens + 800);
    let p = s.proposals.iter().find(|p| p.act == v.id).unwrap();
    assert_eq!((p.state, p.since), (State::Agreed, Some(opens + 700)));
}

/// Under a rule that asks again once someone new holds the house, the second vote is the house as it stands then:
/// Dee, let in after the first, is asked, and a yes before Dee joined counts for nothing.
#[test]
fn a_second_vote_after_turnover_asks_the_house_it_opened_to() {
    let mut v = twice(&["mira", "kim", "sam"], json!({"between":"turnover"}));
    v.yes(45_000, "sam");
    let slice = |dee: bool, v: &Vote| {
        let mut members = v.g.members();
        let grant = json!({"op":"grant","holder":"human:dee-key","scope":"house"});
        members.extend(
            dee.then(|| Act::new(serde_json::from_value(grant).unwrap(), 50_000, "house:g1")),
        );
        Slice {
            members,
            acts: v.g.acts.clone(),
            complete: true,
            unsure: vec![],
        }
    };
    // Carried once by Mira and Kim at 1200; until someone new holds the house, it waits on nobody.
    let gap = waits(&group::fold_slice(&slice(false, &v), 48_000), &v.id);
    let three = keys(&["kim", "mira", "sam"]);
    assert_eq!(gap, (State::Proposed, vec![], None, three.clone(), None));
    // Dee holds it from 50,000: the second vote is the four who hold it then, three of them carry it, and Sam's yes
    // in the gap is none of them.
    v.yes(51_000, "dee");
    let open = waits(&group::fold_slice(&slice(true, &v), 52_000), &v.id);
    let four = keys(&["dee", "kim", "mira", "sam"]);
    assert_eq!(
        open,
        (State::Proposed, three.clone(), Some((2, three)), four, None)
    );
}

/// House-review's ruling on the four pre-adoption corrections (entries `a_yes_taken_back_before_adoption`): a yes
/// corrected before the decisive instant is removed, Mira and Sam are two of four and it waits, and a later third
/// yes agrees it then; once agreed, taking a yes back reverses nothing.
#[test]
fn a_yes_corrected_before_agreement_is_removed_and_after_it_reverses_nothing() {
    let mut before = Vote::new();
    let kims = before.yes(1200, "kim");
    before.undo(&kims, 1250, "kim");
    before.yes(1300, "sam");
    assert_eq!(before.read(1400).0, State::Proposed);
    before.yes(1500, "leo");
    assert_eq!(
        (before.read(1600).0, before.read(1600).1),
        (State::Agreed, Some(1500))
    );

    let mut after = Vote::new();
    let kims = after.yes(1200, "kim");
    after.yes(1300, "sam");
    after.undo(&kims, 1350, "kim");
    let (state, since, ..) = after.read(1400);
    assert_eq!((state, since), (State::Agreed, Some(1300)));
    assert_eq!(after.limit(9_999), Some(2));
}

/// A carrier's correction of an entry (`corrects`, with or without a new answer) reads exactly as the writer's own
/// revert of that act, and a replacement no as that revert and the no.
#[test]
fn a_corrected_entry_reads_as_the_revert_it_is() {
    for replacement in [false, true] {
        let mut explicit = Vote::new();
        let kims = explicit.yes(1200, "kim");
        explicit.undo(&kims, 1250, "kim");
        if replacement {
            explicit.no(1250, "kim");
        }
        explicit.yes(1300, "sam");
        // The same record as a carrier keeps it: Kim's yes corrected by an entry naming it.
        let mut plain = Vote::new();
        plain.yes(1200, "kim");
        let mut record = plain.g.record();
        let yes = record.entries.last().unwrap().clone();
        let mut fix = Entry {
            id: format!("{:064x}", 900),
            seq: yes.seq + 1,
            ts_unix: 1250,
            corrects: Some(yes.id.clone()),
            payload: None,
            ..yes.clone()
        };
        if replacement {
            let no = json!({"op":"position","about":plain.id,"pull":"against","because":""});
            fix.payload = Some(json!({"app":"group-rules","kind":"act","act":no,"refs":2}));
        }
        record.entries.push(fix);
        plain.yes(1300, "sam");
        let sams = plain.g.record().entries.last().unwrap().clone();
        record.entries.push(Entry {
            id: format!("{:064x}", 901),
            ..sams
        });
        let read = |s: &GroupState| {
            let p = s
                .proposals
                .iter()
                .find(|p| p.removes.is_none() && p.setting.is_some())
                .unwrap();
            (p.state, p.since, p.unanswered.clone(), p.needs.clone())
        };
        let (corrected, _) = group::fold(&record, 1400, &Learned::default(), Caution::Light);
        let (reverted, _) = group::fold(
            &explicit.g.record(),
            1400,
            &Learned::default(),
            Caution::Light,
        );
        assert_eq!(
            read(&corrected),
            read(&reverted),
            "replacement {replacement}"
        );
    }
}

/// Folding stays near-linear in the record: a busy record of 4,000 entries (every setting agreed by two yeses, four
/// members) folds in well under the 300 ms a door can spend per request. Release only:
/// `cargo test --release --features canon --test group -- --ignored`.
#[test]
#[ignore]
fn a_busy_record_of_four_thousand_entries_folds_in_under_300_ms() {
    let mut g = Group::new(&["ana", "bo", "cy", "dee"]);
    let people = ["ana", "bo", "cy", "dee"];
    let (mut i, mut t) = (0, 1_000);
    while g.acts.len() < 4_000 {
        let value = Value::Limit(Limit {
            thing: Some(films()),
            at_once: core::num::NonZeroU16::new(1 + (i % 5) as u16),
            ..Limit::default()
        });
        t += 3;
        let id = g.propose(value, t, people[i % 4]);
        g.yes(&id, t + 1, people[(i + 1) % 4]);
        g.yes(&id, t + 2, people[(i + 2) % 4]);
        i += 1;
    }
    let record = g.record();
    let start = std::time::Instant::now();
    let (s, _) = group::fold(&record, t + 10, &Learned::default(), Caution::Light);
    let took = start.elapsed();
    let agreed = s
        .proposals
        .iter()
        .filter(|p| p.state == State::Agreed)
        .count();
    println!(
        "fold: {} entries in {took:?}, {agreed} agreed",
        record.entries.len()
    );
    assert!(agreed > 1_000);
    assert!(took < std::time::Duration::from_millis(300), "{took:?}");
}

/// The evidence digest covers what each entry says, not only its id: an entry altered under the same id (a carrier's
/// bug, or a copy tampered with) reads as other evidence, so a state cached by it is never reused for it.
#[test]
fn evidence_covers_each_entry_s_content_not_only_its_id() {
    let mut g = Group::new(&["ana", "bo"]);
    g.propose(
        Value::Limit(Limit {
            thing: Some(films()),
            at_once: core::num::NonZeroU16::new(2),
            ..Limit::default()
        }),
        1100,
        "ana",
    );
    let record = g.record();
    let fold = |r: &Record| group::fold(r, 1400, &Learned::default(), Caution::Light).0;
    assert_eq!(fold(&record).evidence, fold(&record.clone()).evidence);
    let mut tampered = record.clone();
    let last = tampered.entries.last_mut().unwrap();
    let text = Setting {
        scope: None,
        value: Value::Limit(Limit {
            thing: Some(films()),
            at_once: core::num::NonZeroU16::new(9),
            ..Limit::default()
        }),
    }
    .text();
    last.payload =
        Some(json!({"app":"group-rules","kind":"act","act":{"op":"assert","text":text},"refs":2}));
    assert_eq!(
        tampered.entries.last().unwrap().id,
        record.entries.last().unwrap().id
    );
    assert_ne!(fold(&tampered).evidence, fold(&record).evidence);
}
/// Everything the Group rules page shows is in the state, so it makes no other call: each change of how the group
/// decides and each rule in prose as a proposal beside the settings, each with whom it waits on and whose yes carries
/// it, and each answer canon counts with its words and writer, and whose computer wrote it for them.
#[test]
fn the_state_holds_every_proposal_and_answer_the_page_shows() {
    let mut g = Group::new(&["ana", "bo", "cy", "dee"]);
    let prose = g.put(
        json!({"op":"assert","text":"Quiet after ten."}),
        1100,
        "ana",
    );
    g.yes(&prose, 1200, "bo");
    g.put(
        json!({"op":"position","about":prose,"pull":"against","because":"Too early."}),
        1210,
        "cy",
    );
    let change = g.put(
        json!({"op":"ratification","text":"Anyone proposes.","rule":{"rule":"consent","days":2}}),
        1300,
        "bo",
    );
    g.yes(&change, 1310, "ana");
    let quiet = g.put(json!({"op":"assert","text":"Shoes off."}), 1320, "ana");
    let mut record = g.record();
    // Cy's objection, and Ana's rule, each written on Dee's computer for them: tied to no key of their own.
    for at in [3, record.entries.len() - 1] {
        let through = &mut record.entries[at];
        through.actor = "dee-key".into();
        through.person = "dee".into();
        through.person_key = Some("dee-key".into());
        through.on_behalf_of = Some(if at == 3 { "cy" } else { "ana" }.into());
    }
    let (state, _) = group::fold(&record, 1400, &Learned::default(), Caution::Light);
    let state = serde_json::to_value(&state).unwrap();
    let find = |id: &str| {
        (state["proposals"].as_array().unwrap().iter())
            .find(|p| p["act"] == id)
            .cloned()
            .unwrap_or_else(|| panic!("{id} in {state:#}"))
    };
    let p = find(&prose);
    assert_eq!(p["text"], "Quiet after ten.");
    // Judged with Cy's objection counted and set aside, it waits on Cy in one reading and not the other; Bo's yes,
    // tied to his key, every reading holds.
    assert_eq!(p["state"], json!({"state": "unsure"}));
    assert_eq!(p["electorate"], json!([]));
    let said =
        (p["answers"].as_array()).map(|a| a.iter().map(|a| a["by"].clone()).collect::<Vec<_>>());
    assert_eq!(said, Some(vec![json!("bo-key")]));
    let shoes = find(&quiet);
    assert_eq!(
        (&shoes["by"], &shoes["via"], &shoes["state"]),
        (
            &json!("ana-key"),
            &json!("dee-key"),
            &json!({"state": "unsure"})
        )
    );
    let mut alone = g.record();
    alone.entries.pop();
    let (alone, _) = group::fold(&alone, 1400, &Learned::default(), Caution::Light);
    let p = (alone.proposals.iter()).find(|p| p.act == prose).unwrap();
    assert_eq!(p.state, State::Proposed, "written by Cy, it is decided");
    assert_eq!(p.unanswered, keys(&["dee"]));
    assert_eq!(p.answers[1].because, "Too early.");
    let c = find(&change);
    assert_eq!(c["text"], "Anyone proposes.");
    assert_eq!(
        c["adopts"],
        json!({"scope": null, "procedure": {"rule": "consent", "days": 2}})
    );
    assert_eq!(c["state"], json!({"state": "proposed"}));
    assert_eq!(c["by"], "bo-key");
    assert_eq!(c["unanswered"], json!(keys(&["cy", "dee"])));
    assert_eq!(c["answers"][0]["by"], "ana-key");
    let founding = find(g.acts[0].id.as_str());
    assert_eq!(founding["adopts"]["procedure"], json!({"rule": "majority"}));
    assert_eq!(founding["state"], json!({"state": "agreed"}));
}

/// An answer the record's readings tell apart (an entry that could be either of two acts) leaves the proposal as every
/// reading holds it: still waiting where all say so, with only the answers every reading holds.
#[test]
fn an_answer_the_readings_tell_apart_leaves_a_proposal_as_all_of_them_hold_it() {
    let mut g = Group::new(&["ana", "bo", "cy", "dee"]);
    let id = g.propose(
        Value::Limit(Limit {
            thing: Some(films()),
            at_once: core::num::NonZeroU16::new(2),
            ..Limit::default()
        }),
        1100,
        "ana",
    );
    let yes = |at| {
        act(
            json!({"op":"position","about":id,"pull":"toward","because":""}),
            at,
            "bo",
        )
    };
    let mut slice = Slice {
        members: g.members(),
        acts: g.acts.clone(),
        complete: true,
        unsure: vec![vec![yes(1200), yes(1201)]],
    };
    let state = group::fold_slice(&slice, 1400);
    let p = state.proposals.iter().find(|p| p.act == id).unwrap();
    assert_eq!(
        (p.state, p.unanswered.clone()),
        (State::Proposed, keys(&["cy", "dee"]))
    );
    assert!(p.answers.is_empty(), "{:?}", p.answers);
    // Told whole, the answer is said.
    slice.unsure.clear();
    slice.acts.push(yes(1200));
    let state = group::fold_slice(&slice, 1400);
    let p = state.proposals.iter().find(|p| p.act == id).unwrap();
    assert_eq!(p.answers.len(), 1);
}

fn vectors(file: &str) -> Json {
    let path = format!("{}/tests/conformance/{file}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// group.json: every case the old judgment and the lean engine answered alike on frozen inputs (its `provenance` says
/// how many, and why the rest differ or could not be carried over), each record folded and its use checked, through
/// the JSON every surface calls, as written.
#[test]
fn every_group_vector_answers_as_frozen() {
    let file = vectors("group.json");
    let parity = &file["provenance"]["parity"];
    assert_eq!(
        parity,
        &json!({"alike": 427, "by_design": 8, "not_mappable": 163, "proposal_fields_alike": 861, "proposal_fields_by_design": 21})
    );
    let cases = file["vectors"].as_array().unwrap();
    assert_eq!(cases.len(), 418);
    let call = |v: Json| -> Json {
        let out: Json = serde_json::from_str(&group::group_json(&v.to_string())).unwrap();
        out["ok"].clone()
    };
    for v in cases {
        let state = call(json!({"fold": v["input"]["fold"]}))["state"].clone();
        let checked = call(
            json!({"check": {"state": state, "offer": v["input"]["offer"], "use": v["input"]["use"]}}),
        );
        assert_eq!(checked, v["answer"], "{}", v["name"]);
    }
}

/// record.json: a group's raw record read as svrngs's door read it (each case a record svrngs's own tests handed its
/// door, crates/svrngs-node/src/door/house*_tests.rs @052c72d04): what fold reads, whose record it waits on, and each
/// entry as read. Each part named in `door` is what the door itself made of it.
#[test]
fn a_groups_record_reads_as_svrngs_read_it() {
    let cases = vectors("record.json");
    let cases = cases.as_array().unwrap();
    assert_eq!(cases.len(), 142);
    for case in cases {
        let record: Record = serde_json::from_value(case["input"]["record"].clone()).unwrap();
        let room = canon_core::Scope::new(case["input"]["room"].as_str().unwrap()).unwrap();
        let read = serde_json::to_value(group::read_entries(&record, &room)).unwrap();
        for part in case["door"].as_array().unwrap() {
            let part = part.as_str().unwrap();
            assert_eq!(
                read[part], case["answer"][part],
                "{}: {part} is the door's",
                case["name"]
            );
        }
        assert_eq!(read, case["answer"], "{}", case["name"]);
    }
}

/// What a vector folds: its record, when, on what was learned, under what caution.
fn fold_input(v: &Json) -> (Record, i64, Learned, Caution) {
    let fold = &v["input"]["fold"];
    let at = fold["at"].as_i64().unwrap();
    let record = serde_json::from_value(fold["record"].clone()).unwrap();
    let learned = serde_json::from_value(fold["learned"].clone()).unwrap();
    (
        record,
        at,
        learned,
        serde_json::from_value(fold["caution"].clone()).unwrap(),
    )
}

/// One more entry for `record` by `actor`, its next place in their chain, saying `payload` or correcting `corrects`.
fn appended(
    record: &Record,
    actor: &str,
    (payload, corrects): (Option<Json>, Option<String>),
) -> Entry {
    let seq = (record.entries.iter())
        .filter(|e| e.actor == actor)
        .map(|e| e.seq + 1)
        .max()
        .unwrap_or(1);
    let n = record.entries.len();
    Entry {
        id: format!("{:064x}", 0xadd0_0000_u64 + n as u64),
        actor: actor.into(),
        person: actor.into(),
        person_key: Some(actor.into()),
        seq,
        ts_unix: record.entries.last().map_or(1000, |e| e.ts_unix),
        corrects,
        voided: false,
        payload,
        on_behalf_of: None,
    }
}

/// advance: every vector's record, entries appended one at a time (a chat line by a writer, by someone new, by one a
/// gap names, a correction, a rule's line, a lost newest entry come back) and read again later, answers exactly as
/// the whole record folded anew wherever advance answers; it declines the rest. Planted: each condition it reads on.
#[test]
fn a_record_read_on_from_its_fold_answers_as_the_whole_folded_anew() {
    let file = vectors("group.json");
    let (mut carried, mut declined) = (0, 0);
    for v in file["vectors"].as_array().unwrap() {
        let (mut record, at, learned, caution) = fold_input(v);
        let (_, mut now, mut folded) = group::fold_kept(&record, at, &learned, caution);
        let chat = || Some(json!({"kind": "chat/said", "app": "chat", "text": "hi"}));
        let first = record
            .entries
            .first()
            .map(|e| (e.actor.clone(), e.id.clone()));
        let named = (record.gaps.first()).map(|g| {
            serde_json::to_value(g).unwrap()["actor"]
                .as_str()
                .unwrap()
                .to_string()
        });
        let lost = learned
            .heads
            .iter()
            .find(|(_, (_, id))| record.entries.iter().all(|e| &e.id != id));
        let mut steps: Vec<(Entry, i64, bool)> = Vec::new();
        let mut push = |_: &Record, e: Entry, at: i64| steps.push((e, at, false));
        let writer = first
            .as_ref()
            .map_or("ana-key".to_string(), |(a, _)| a.clone());
        push(&record, appended(&record, &writer, (chat(), None)), at);
        push(
            &record,
            appended(&record, "newcomer-key", (chat(), None)),
            at + 1,
        );
        if let Some(actor) = &named {
            push(&record, appended(&record, actor, (chat(), None)), at + 1);
        }
        if let Some((_, id)) = &first {
            push(
                &record,
                appended(&record, &writer, (None, Some(id.clone()))),
                at + 1,
            );
        }
        // The first entry is mostly a procedure, which no correction undoes; a writer's own proposal or answer it does.
        let undoable = (record.entries.iter().rev()).find(|e| {
            let op = e.payload.as_ref().and_then(|p| p["act"]["op"].as_str());
            e.actor == writer && op.is_some_and(|op| op != "ratification")
        });
        if let Some(e) = undoable {
            push(
                &record,
                appended(&record, &writer, (None, Some(e.id.clone()))),
                at + 1,
            );
        }
        let rule = json!({"kind": "act", "app": record.app, "refs": 2, "act": {"op": "assert", "text": "x"}});
        push(
            &record,
            appended(&record, &writer, (Some(rule), None)),
            at + 1,
        );
        if let Some((actor, (seq, id))) = lost {
            let mut back = appended(&record, actor, (chat(), None));
            (back.seq, back.id) = (*seq, id.clone());
            push(&record, back, at + 1);
        }
        let late = folded_recheck(&record, at, &learned, caution).unwrap_or(at + 2);
        push(
            &record,
            appended(&record, "newcomer-key", (chat(), None)),
            late,
        );
        // Lines of one second sorted in among those before: each placed before the last.
        for by in ["newcomer-key", "other-key"] {
            steps.push((appended(&record, by, (chat(), None)), late, true));
        }
        for (n, (mut e, when, before)) in steps.into_iter().enumerate() {
            if record.entries.iter().any(|x| x.id == e.id) {
                e.id = format!("{:064x}", 0xbeef_0000_u64 + n as u64);
            }
            let from = record.entries.len() - usize::from(before && !record.entries.is_empty());
            record.entries.insert(from, e);
            let whole = group::fold(&record, when, &now, caution);
            // Asked to go on from past an entry it never read: never.
            let past = (from + 1, when);
            let mut kept = folded.clone();
            if from < record.entries.len() && !before {
                assert_eq!(
                    group::advance(&mut kept, &record, past, &now),
                    None,
                    "{}: step {n}",
                    v["name"]
                );
            }
            match group::advance(&mut folded, &record, (from, when), &now) {
                Some(got) => {
                    assert_eq!(got, whole, "{}: step {n} read on", v["name"]);
                    carried += 1;
                }
                None => {
                    folded = group::fold_kept(&record, when, &now, caution).2;
                    declined += 1;
                }
            }
            now = whole.1;
        }
    }
    assert!(
        carried > 400 && declined > 400,
        "carried {carried}, declined {declined}"
    );
}

/// When `record` read at `at` on `learned` can next read otherwise, if ever.
fn folded_recheck(record: &Record, at: i64, learned: &Learned, caution: Caution) -> Option<i64> {
    group::fold(record, at, learned, caution).0.recheck
}

/// The evidence digest is the record with the gaps read and what was learned, as one JSON: where no newest entry
/// learned is gone, the record's own gaps are those read. Planted: an entry hashed by its id alone.
#[test]
fn the_evidence_is_the_record_and_what_was_learned_as_one_json() {
    let file = vectors("group.json");
    let mut n = 0;
    for v in file["vectors"].as_array().unwrap() {
        let (record, at, learned, caution) = fold_input(v);
        let ids: Vec<&String> = record.entries.iter().map(|e| &e.id).collect();
        if !learned.heads.values().all(|(_, id)| ids.contains(&id)) {
            continue;
        }
        let (state, next) = group::fold(&record, at, &learned, caution);
        let seen = serde_json::to_vec(&(&record, &next)).unwrap();
        assert_eq!(
            state.evidence,
            canon_core::id::digest_hex(&seen),
            "{}",
            v["name"]
        );
        n += 1;
    }
    assert!(n > 300, "{n}");
}

/// Kim's yes and no at one place (group.json's fork that decides a rule): a later copy holding either branch alone and
/// no fork stays as undecided as the fork, a thing the rule doesn't name stays open, and an answer that decides the rule
/// either way still decides it. Planted: forks not remembered.
#[test]
fn a_fork_seen_is_never_resolved_by_a_copy_that_drops_one_branch() {
    let file = vectors("group.json");
    let name = "entries.json: gaps::a_fork_that_decides_a_rule_holds_only_that_rule_in_either_order: decided 1";
    let v = (file["vectors"].as_array().unwrap().iter())
        .find(|v| v["name"] == name)
        .unwrap();
    let (record, at, _, _) = fold_input(v);
    let offer: Offer = serde_json::from_value(v["input"]["offer"].clone()).unwrap();
    let asked: Use = serde_json::from_value(v["input"]["use"].clone()).unwrap();
    let other = Offer {
        thing: ThingId("books".into()),
        ..offer.clone()
    };
    let other_use = Use {
        thing: ThingId("books".into()),
        ..asked.clone()
    };
    let light = Caution::Light;
    let said = |r: &Record, learned: &Learned, (o, u): (&Offer, &Use)| {
        let (state, next) = group::fold(r, at, learned, light);
        (
            serde_json::to_value(group::check(&state, o, u)).unwrap(),
            next,
        )
    };
    let films = (&offer, &asked);
    let (whole, seen) = said(&record, &Learned::default(), films);
    assert_eq!(
        (&whole["decision"], &whole["reason"]),
        (&json!("unknown"), &json!("unsure"))
    );
    assert!(!seen.forks.is_empty(), "the fork learned");
    let yes = |r: &Record| {
        let mut r = r.clone();
        let rule =
            json!({"about": "can-e69300331dc4", "because": "", "op": "position", "pull": "toward"});
        let payload = json!({"act": rule, "app": "canon", "kind": "House-rules/act", "refs": 2});
        let mut e = appended(&r, "Sam-key", (Some(payload), None));
        (e.person, e.person_key, e.ts_unix) = ("Sam-key".into(), Some("Sam-key".into()), at);
        r.entries.push(e);
        r
    };
    let (decided, _) = said(&yes(&record), &seen, films);
    for lost in ["06", "07"] {
        let mut half = record.clone();
        half.gaps.clear();
        half.entries.retain(|e| !e.id.ends_with(lost));
        let (partial, _) = said(&half, &seen, films);
        assert_eq!(partial["decision"], "unknown", "without {lost}: {partial}");
        let (books, _) = said(&half, &seen, (&other, &other_use));
        let (books_whole, _) = said(&record, &seen, (&other, &other_use));
        assert_eq!(
            books, books_whole,
            "without {lost}: a thing the rule doesn't name"
        );
        let (resolved, _) = said(&yes(&half), &seen, films);
        assert_eq!(
            resolved, decided,
            "without {lost}: Sam's yes decides it either way"
        );
        // A chat line after, read on from the copy's fold: as the whole folded anew, or not read on.
        let chat = || Some(json!({"kind": "chat/said", "app": "chat", "text": "hi"}));
        let mut base = half.clone();
        base.entries
            .push(appended(&base, "newcomer-key", (chat(), None)));
        let (_, now, mut folded) = group::fold_kept(&base, at, &seen, light);
        let mut more = base.clone();
        let mut line = appended(&more, "newcomer-key", (chat(), None));
        line.id = format!("{:064x}", 0xfeed_u64);
        more.entries.push(line);
        let anew = group::fold(&more, at, &now, light);
        let from = (base.entries.len(), at);
        if let Some(got) = group::advance(&mut folded, &more, from, &now) {
            assert_eq!(got, anew, "without {lost}: read on");
        }
    }
    assert_eq!(decided["decision"], "permit", "{decided}");
}

/// A fold kept at `at` and gone on from at `later`, beside a fresh fold then: the two must read alike.
fn kept_then_fresh(record: &Record, at: i64, later: i64) -> (GroupState, GroupState, bool) {
    let (_, next, mut kept) = group::fold_kept(record, at, &Learned::default(), Caution::Light);
    let fresh = group::fold(record, later, &next, Caution::Light).0;
    let resumed = group::advance(&mut kept, record, (record.entries.len(), later), &next);
    let reused = resumed.is_some();
    let got = resumed.map_or_else(
        || group::fold(record, later, &next, Caution::Light).0,
        |r| r.0,
    );
    (got, fresh, reused)
}

/// The studio, given to Mo through 3,500, lapses the second after with nothing more written, and its unanimity with it:
/// a fold kept at 3,500 is read again at 3,501, never gone on from to the withdrawal at 3,600.
#[test]
fn a_room_given_for_a_term_is_read_again_the_second_it_ends() {
    let mut g = Group::new(&["ana", "bo", "kim", "mo"]);
    let room = "house.studio";
    let p = g.put(
        json!({"op":"ratification","scope":room,"text":"All of us.","rule":{"rule":"unanimous"}}),
        1500,
        "ana",
    );
    for who in ["bo", "kim", "mo"] {
        g.yes(&p, 1501, who);
    }
    let a = g.put(
        json!({"op":"grant","holder":"human:mo-key","scope":room,"horizon":3500}),
        2000,
        "ana",
    );
    for who in ["bo", "kim"] {
        g.yes(&a, 2001, who);
    }
    g.put(
        json!({"op":"withdraw","holder":"human:mo-key","scope":room}),
        3600,
        "ana",
    );
    let record = g.record();
    let before = group::fold(&record, 3500, &Learned::default(), Caution::Light).0;
    assert_eq!(before.recheck, Some(3501));
    let (got, fresh, reused) = kept_then_fresh(&record, 3500, 3501);
    assert!(!reused, "gone on from across the room's end");
    assert_ne!(
        before.procedures, fresh.procedures,
        "the studio's procedure lapses"
    );
    assert_eq!(got, fresh);
}

/// Kim's place in the house ends at 2,999: her seat ends the second after with nothing more written, so the fold
/// before it is read again then.
#[test]
fn a_seat_is_read_again_the_second_its_members_place_ends() {
    let mut g = Group::new(&["ana", "bo", "kim"]);
    g.carried(job("curator", Takes::Named), 1100);
    let s = g.carried(seat("curator", "kim"), 1200);
    let mut members = g.members();
    for m in &mut members {
        if m.kind
            == serde_json::from_value(
                json!({"op":"grant","holder":"human:kim-key","scope":"house"}),
            )
            .unwrap()
        {
            *m = Act::new(
                serde_json::from_value(
                    json!({"op":"grant","holder":"human:kim-key","scope":"house","horizon":2999}),
                )
                .unwrap(),
                m.ts_unix,
                m.actor.clone(),
            );
        }
    }
    let read = |at| {
        let slice = Slice {
            members: members.clone(),
            acts: g.acts.clone(),
            complete: true,
            unsure: vec![],
        };
        group::fold_slice(&slice, at)
    };
    let standing = |st: &GroupState| {
        (st.views[0].settings.iter())
            .find(|h| h.act == s)
            .map(|h| h.standing)
    };
    let before = read(2500);
    assert_eq!(standing(&before), Some(group::Standing::In));
    assert_eq!(before.recheck, Some(3000));
    assert_eq!(standing(&read(3000)), Some(group::Standing::Ended));
}

/// The house decides by consent over a day; Mo's studio, asked at 2,000 with nobody objecting, is given when the day is
/// out, with nothing more written: the fold before is read again then.
#[test]
fn a_room_asked_under_a_wait_is_read_again_when_the_wait_ends() {
    const DAY: i64 = 86_400;
    let mut g = Group::new(&["ana", "bo", "kim", "mo"]);
    let p = g.put(
        json!({"op":"ratification","text":"Unless someone objects.","rule":{"rule":"consent","days":1}}),
        1500,
        "ana",
    );
    for who in ["bo", "kim"] {
        g.yes(&p, 1501, who);
    }
    g.put(
        json!({"op":"grant","holder":"human:mo-key","scope":"house.studio"}),
        2000,
        "ana",
    );
    let given = |st: &GroupState| {
        (st.views[0].rooms.iter())
            .any(|r| r.room == "house.studio" && r.change == group::Change::Given)
    };
    let before = g.state(2001);
    assert!(!given(&before), "{:?}", before.views[0].rooms);
    assert_eq!(before.recheck, Some(2000 + DAY));
    assert!(given(&g.state(2000 + DAY)));
    let (got, fresh, reused) = kept_then_fresh(&g.record(), 2001, 2000 + DAY);
    assert!(!reused);
    assert_eq!(got, fresh);
}

/// The house decides by consent over a day; a change to unanimity, put at 2,000 with nobody objecting, comes into force
/// when the day is out, with nothing more written: the fold before is read again then.
#[test]
fn a_change_of_procedure_under_a_wait_is_read_again_when_the_wait_ends() {
    const DAY: i64 = 86_400;
    let mut g = Group::new(&["ana", "bo", "kim"]);
    let p = g.put(
        json!({"op":"ratification","text":"Unless someone objects.","rule":{"rule":"consent","days":1}}),
        1500,
        "ana",
    );
    g.yes(&p, 1501, "bo");
    g.put(
        json!({"op":"ratification","text":"All of us.","rule":{"rule":"unanimous"}}),
        2000,
        "ana",
    );
    let before = g.state(2001);
    assert_eq!(before.recheck, Some(2000 + DAY));
    let after = g.state(2000 + DAY);
    assert_ne!(
        before.procedures, after.procedures,
        "the change comes into force"
    );
    let (got, fresh, reused) = kept_then_fresh(&g.record(), 2001, 2000 + DAY);
    assert!(!reused);
    assert_eq!(got, fresh);
}
