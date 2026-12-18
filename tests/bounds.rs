//! Named ceilings in a scope. A ceiling passes down a chain and can only be
//! lowered; approval judges the amounts a resource states for its effect
//! against the chain's last scope. Each law below has a compiled fault plant in
//! scripts/check_extensions.py that must make it fail.
mod profiles;
use eudoxia::*;
use profiles::native::{self, Body};
use profiles::{id, person, reference};
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

const HOTEND: &str = "hotend.celsius";
const BED: &str = "bed.celsius";
const STAGE: &str = "stage.x.um";
const FAN: &str = "fan.percent";
/// The printer's owner key, who issues the first grant.
const OWNER: u8 = 1;
/// The person every job is for.
const PERSON: u8 = 2;
/// The person's agent, holding the last grant of a chain.
const AGENT: u8 = 3;

/// Amounts or ceilings by name, as a test writes them.
type Named<'a> = &'a [(&'a str, i64)];
/// Owners by name, with each owner's ceilings.
type Owners<'a> = &'a [(&'a str, Named<'a>)];

fn map(pairs: Named) -> Bounds {
    pairs.iter().map(|(k, v)| (id(k), *v)).collect()
}
fn exceeds(key: &str, limit: i64) -> Reason {
    Reason::Exceeds {
        key: id(key),
        limit,
    }
}
fn printer() -> Resource {
    Resource::new("printer/1").unwrap()
}
fn print() -> Operation {
    Operation::new("print").unwrap()
}
fn scope(person: Option<Principal>, onward: u8, bounds: Named) -> Scope {
    Scope {
        person,
        application: None,
        coverage: Coverage::Exact(printer()),
        operations: [print()].into(),
        interval: Interval::new(0, 80).unwrap(),
        redelegations: onward,
        bounds: map(bounds),
    }
}
fn policy(owner: &str, scope: Scope, approval: ApprovalRule) -> Policy {
    Policy {
        owner: Owner::new(owner).unwrap(),
        source: reference(owner.as_bytes()),
        scope,
        approval,
        actor: None,
        effect: None,
        requires: Default::default(),
        admitters: Default::default(),
        carriers: [id("reference-native-v1")].into(),
        obligations: Default::default(),
    }
}
/// A key acting for the person on the printer, its print job measured at `amounts`.
fn job(actor: u8, amounts: Named) -> Effect<(), Request> {
    ingress(actor)
        .measured(map(amounts))
        .effect(id("print-job"), b"G28\nM104".to_vec())
        .unwrap()
}
fn ingress(actor: u8) -> Ingress {
    Ingress::profile(
        Actor::Key { key: person(actor) },
        Subject::Principal {
            principal: person(PERSON),
        },
        AuthorityUse::Personal,
        print(),
        printer(),
    )
}
/// The owner grants the person `first` within its root `root`; the person grants
/// the agent `agent`; the agent's job states `amounts`.
fn agent_asks(root: Named, first: Named, agent: Named, amounts: Named) -> DecisionRecord<Request> {
    let p = policy(
        "printer",
        scope(None, 2, root),
        ApprovalRule::Delegated([person(OWNER)].into()),
    );
    let step = |by: u8, holder: u8, scope: Scope| {
        native::sign(
            Body::Delegation {
                owner: p.owner.clone(),
                holder: person(holder),
                scope,
                sources: [p.source.clone()].into(),
            },
            by,
        )
    };
    let chain = OwnerProof::Native(vec![
        step(OWNER, PERSON, scope(Some(person(PERSON)), 1, first)),
        step(PERSON, AGENT, scope(Some(person(PERSON)), 0, agent)),
    ]);
    let evidence = Evidence::new([(p.owner.clone(), chain)]).unwrap();
    inspect(
        &profiles::snapshot(30, vec![p], vec![]),
        &job(AGENT, amounts),
        &evidence,
    )
}
/// The person's own job under standing owner policies, one per (owner, ceilings).
fn standing(owners: Owners, amounts: Named) -> DecisionRecord<Request> {
    inspect(
        &standing_basis(owners),
        &job(PERSON, amounts),
        &Evidence::default(),
    )
}
fn standing_basis(owners: Owners) -> Basis {
    let policies = owners
        .iter()
        .map(|(owner, bounds)| {
            policy(
                owner,
                scope(Some(person(PERSON)), 0, bounds),
                ApprovalRule::Standing,
            )
        })
        .collect();
    profiles::snapshot(30, policies, vec![])
}
fn permitted<C>(r: &DecisionRecord<C>) -> bool {
    r.decision == Decision::Permitted
        && r.owners
            .iter()
            .all(|o| matches!(o.decision, OwnerDecision::Permitted { .. }))
}
/// The one owner's refusal, when that refusal is the record's decision.
fn refused<C>(r: &DecisionRecord<C>) -> Option<&Reason> {
    match &r.owners[..] {
        [
            OwnerJudgment {
                decision: OwnerDecision::Refused(reason),
                ..
            },
        ] if r.decision == Decision::Refused => Some(reason),
        _ => None,
    }
}
/// The amounts the one owner needs, when the record is undetermined.
fn needs<C>(r: &DecisionRecord<C>) -> Option<&BTreeSet<Id>> {
    match &r.owners[..] {
        [
            OwnerJudgment {
                decision: OwnerDecision::Undetermined(need),
                ..
            },
        ] if r.decision == Decision::Undetermined => Some(&need.amounts),
        _ => None,
    }
}
fn keys(names: &[&str]) -> BTreeSet<Id> {
    names.iter().map(|k| id(k)).collect()
}

#[test]
fn a_child_ceiling_above_its_parents_is_a_wider_grant() {
    let root = &[(HOTEND, 300)];
    let first = &[(HOTEND, 260)];
    assert!(permitted(&agent_asks(root, first, first, &[(HOTEND, 260)])));
    let over = agent_asks(root, first, &[(HOTEND, 261)], &[(HOTEND, 1)]);
    assert_eq!(refused(&over), Some(&Reason::WiderGrant));
    let over_root = agent_asks(root, &[(HOTEND, 301)], first, &[(HOTEND, 1)]);
    assert_eq!(refused(&over_root), Some(&Reason::WiderGrant));
    // Negative ceilings order as integers do: -3 is under -2, -1 is not.
    let stage = &[(STAGE, 0)];
    let first = &[(STAGE, -2)];
    assert!(permitted(&agent_asks(
        stage,
        first,
        &[(STAGE, -3)],
        &[(STAGE, -3)]
    )));
    let over = agent_asks(stage, first, &[(STAGE, -1)], &[(STAGE, -5)]);
    assert_eq!(refused(&over), Some(&Reason::WiderGrant));
}

#[test]
fn a_child_that_drops_its_parents_ceiling_is_a_wider_grant() {
    let root = &[(HOTEND, 300)];
    let first = &[(HOTEND, 260)];
    assert!(permitted(&agent_asks(root, first, first, &[(HOTEND, 100)])));
    let dropped = agent_asks(root, first, &[], &[(HOTEND, 100)]);
    assert_eq!(refused(&dropped), Some(&Reason::WiderGrant));
    // Nothing is inherited by leaving the root's ceiling out of the first step.
    let dropped = agent_asks(root, &[], &[], &[(HOTEND, 100)]);
    assert_eq!(refused(&dropped), Some(&Reason::WiderGrant));
}

#[test]
fn a_child_may_add_a_ceiling_its_parent_lacks() {
    let root = &[(HOTEND, 300)];
    let first = &[(HOTEND, 260), (BED, 90)];
    let agent = &[(HOTEND, 200), (BED, 80)];
    assert!(permitted(&agent_asks(
        root,
        first,
        agent,
        &[(HOTEND, 200), (BED, 80)]
    )));
    // The added ceiling binds like any other.
    let over = agent_asks(root, first, agent, &[(HOTEND, 200), (BED, 81)]);
    assert_eq!(refused(&over), Some(&exceeds(BED, 80)));
}

#[test]
fn an_amount_above_the_final_ceiling_is_refused_with_its_limit_and_the_ceiling_is_inclusive() {
    let (root, first, agent) = (&[(HOTEND, 300)], &[(HOTEND, 260)], &[(HOTEND, 200)]);
    assert!(permitted(&agent_asks(root, first, agent, &[(HOTEND, 200)])));
    assert!(permitted(&agent_asks(
        root,
        first,
        agent,
        &[(HOTEND, i64::MIN)]
    )));
    for over in [201, i64::MAX] {
        let r = agent_asks(root, first, agent, &[(HOTEND, over)]);
        assert_eq!(refused(&r), Some(&exceeds(HOTEND, 200)));
    }
}

#[test]
fn the_ceiling_judged_and_reported_is_the_chains_last_not_its_roots() {
    let (root, first, agent) = (&[(HOTEND, 300)], &[(HOTEND, 260)], &[(HOTEND, 200)]);
    assert!(permitted(&agent_asks(root, first, agent, &[(HOTEND, 200)])));
    for asked in [250, 270] {
        let r = agent_asks(root, first, agent, &[(HOTEND, asked)]);
        assert_eq!(refused(&r), Some(&exceeds(HOTEND, 200)));
    }
}

#[test]
fn an_unstated_bounded_amount_never_permits_and_is_named_as_needed() {
    let (root, first) = (&[(HOTEND, 300)], &[(HOTEND, 260), (BED, 90)]);
    assert!(permitted(&agent_asks(
        root,
        first,
        first,
        &[(HOTEND, 200), (BED, 60)]
    )));
    let r = agent_asks(root, first, first, &[]);
    assert_eq!(needs(&r), Some(&keys(&[BED, HOTEND])));
    let r = agent_asks(root, first, first, &[(BED, 60), (FAN, 10)]);
    assert_eq!(needs(&r), Some(&keys(&[HOTEND])));
    // An amount known to be over refuses, though another is unstated.
    let r = agent_asks(root, first, first, &[(HOTEND, 999)]);
    assert_eq!(refused(&r), Some(&exceeds(HOTEND, 260)));
    // A request built without measuring, and a key-only Exercise, state none.
    let unmeasured = ingress(PERSON)
        .effect::<()>(id("print-job"), vec![])
        .unwrap();
    let basis = standing_basis(&[("printer", &[(HOTEND, 260)])]);
    let r = inspect(&basis, &unmeasured, &Evidence::default());
    assert_eq!(needs(&r), Some(&keys(&[HOTEND])));
    let exercise = Exercise {
        request: id("print-job"),
        actor: person(PERSON),
        person: person(PERSON),
        application: Application::new("slicer").unwrap(),
        operation: print(),
        resource: printer(),
    };
    let r = judge(&basis, &exercise, &Evidence::default());
    assert_eq!(needs(&r), Some(&keys(&[HOTEND])));
}

#[test]
fn an_amount_no_ceiling_names_is_ignored() {
    let (root, first) = (&[(HOTEND, 300)], &[(HOTEND, 260)]);
    let amounts = &[(HOTEND, 260), (FAN, i64::MAX)];
    assert!(permitted(&agent_asks(root, first, first, amounts)));
    assert!(permitted(&agent_asks(&[], &[], &[], &[(FAN, i64::MAX)])));
    assert!(permitted(&standing(
        &[("printer", &[])],
        &[(FAN, i64::MIN)]
    )));
}

#[test]
fn a_standing_owners_ceiling_binds_with_no_chain() {
    let owner: Owners = &[("printer", &[(HOTEND, 260)])];
    assert!(permitted(&standing(owner, &[(HOTEND, 260)])));
    let r = standing(owner, &[(HOTEND, 261)]);
    assert_eq!(refused(&r), Some(&exceeds(HOTEND, 260)));
    assert_eq!(needs(&standing(owner, &[])), Some(&keys(&[HOTEND])));
}

/// A printer that runs each unit of a job under its current ceilings.
#[derive(Clone)]
struct Printer {
    basis: Rc<RefCell<Basis>>,
    clock: Rc<Cell<i64>>,
    /// What the printer measured the job it holds to command.
    measured: Bounds,
    /// The amounts each committed unit commanded.
    ran: Rc<RefCell<Vec<Bounds>>>,
}
struct Unit {
    lease: Lease<Printer, Request>,
}
impl ResourceGuard<Request> for Printer {
    type Action = ();
    type Witness = Fingerprint;
    type Output = Unit;
    type Error = &'static str;
    fn ingress(&self) -> Ingress {
        ingress(PERSON).measured(self.measured.clone())
    }
    fn current(&mut self) -> Result<Basis, Self::Error> {
        (self.basis.borrow())
            .observed_at(self.clock.get())
            .map_err(|_| "authority needs reinterpretation")
    }
    fn prepare(
        &mut self,
        e: &Effect<(), Request>,
        o: &BTreeSet<Obligation>,
    ) -> Result<Fingerprint, Self::Error> {
        if !o.is_empty() {
            return Err("unknown obligation");
        }
        Ok(e.fingerprint())
    }
    fn commit(&mut self, a: Authorized<'_, Self, Request>) -> Result<Unit, Self::Error> {
        let (e, w, _, lease) = a.into_lease(LeaseContract::new(id("print-job"), 2).unwrap());
        assert_eq!(e.fingerprint(), w);
        self.ran.borrow_mut().push(e.exercise().amounts().clone());
        Ok(Unit { lease })
    }
}

#[test]
fn a_continuing_lease_keeps_its_amount_and_a_lowered_ceiling_refuses_the_next_unit() {
    let owner = |limit| standing_basis(&[("printer", &[(HOTEND, limit)])]);
    let printer = Printer {
        basis: Rc::new(RefCell::new(owner(260))),
        clock: Rc::new(Cell::new(30)),
        measured: map(&[(HOTEND, 250)]),
        ran: Rc::default(),
    };
    let first = with_resource(printer.clone(), |live| {
        let proof = live.derive(job(PERSON, &[(HOTEND, 250)]), &Evidence::default());
        let ready = live.prepare(proof.unwrap()).unwrap();
        live.execute(ready).unwrap()
    })
    .unwrap();
    printer.clock.set(31);
    let next = first.lease.execute_unit(printer.clone()).unwrap();
    let asked = map(&[(HOTEND, 250)]);
    assert_eq!(*printer.ran.borrow(), [asked.clone(), asked]);

    *printer.basis.borrow_mut() = owner(240);
    printer.clock.set(32);
    let Err(LeaseError::Derivation(DeriveError::Judgment(record))) =
        next.lease.execute_unit(printer.clone())
    else {
        panic!("a unit above the lowered ceiling ran");
    };
    assert_eq!(refused(&record), Some(&exceeds(HOTEND, 240)));
    assert_eq!(printer.ran.borrow().len(), 2);
}

/// A client's request descriptor, decoded from the wire, stating `amounts`.
fn descriptor(amounts: Named) -> Request {
    let mut wire = serde_json::json!({
        "version": 2,
        "request": "print-job",
        "actor": Actor::Key { key: person(PERSON) },
        "subject": Subject::Principal { principal: person(PERSON) },
        "authority": {"kind": "personal"},
        "operation": "print",
        "resource": "printer/1",
    });
    if !amounts.is_empty() {
        wire["amounts"] = serde_json::to_value(map(amounts)).unwrap();
    }
    serde_json::from_value(wire).unwrap()
}
/// A printer under a 260 ceiling that measured its job at `measured`.
fn measuring(measured: Named) -> Printer {
    Printer {
        basis: Rc::new(RefCell::new(standing_basis(&[(
            "printer",
            &[(HOTEND, 260)],
        )]))),
        clock: Rc::new(Cell::new(30)),
        measured: map(measured),
        ran: Rc::default(),
    }
}
fn derives(printer: &Printer, effect: Effect<(), Request>) -> Result<(), DeriveError<Request>> {
    with_resource(printer.clone(), |live| {
        live.derive(effect, &Evidence::default()).map(|_| ())
    })
    .unwrap()
}

#[test]
fn a_wire_descriptor_stating_amounts_the_guard_did_not_measure_never_derives() {
    let body = || b"G28\nM104".to_vec();
    let printer = measuring(&[(HOTEND, 200)]);
    let measured = printer.ingress().effect(id("print-job"), body()).unwrap();
    assert!(derives(&printer, measured).is_ok());
    let same = Effect::from_bytes(descriptor(&[(HOTEND, 200)]), body());
    assert!(derives(&printer, same).is_ok());
    // Stated against an unmeasured ingress, against other amounts, or left out.
    for (guard, stated) in [
        (&[][..], &[(HOTEND, 200)][..]),
        (&[(HOTEND, 250)], &[(HOTEND, 200)]),
        (&[(HOTEND, 250)], &[]),
    ] {
        let claimed = Effect::from_bytes(descriptor(stated), body());
        let refused = derives(&measuring(guard), claimed);
        assert!(matches!(refused, Err(DeriveError::ContextMismatch)));
    }
    // An unmeasured ingress meeting a ceiling stays undetermined.
    let unstated = Effect::from_bytes(descriptor(&[]), body());
    let Err(DeriveError::Judgment(record)) = derives(&measuring(&[]), unstated) else {
        panic!("a ceiling permitted an unmeasured job");
    };
    assert_eq!(needs(&record), Some(&keys(&[HOTEND])));
}

#[test]
fn the_effect_fingerprint_and_its_record_carry_the_amount() {
    let (at_250, at_260) = (job(PERSON, &[(HOTEND, 250)]), job(PERSON, &[(HOTEND, 260)]));
    assert_ne!(at_250.fingerprint(), at_260.fingerprint());
    // A grant of one exact effect does not stretch to another amount.
    let mut exact = policy(
        "printer",
        scope(Some(person(PERSON)), 0, &[(HOTEND, 300)]),
        ApprovalRule::Standing,
    );
    exact.effect = Some(at_250.fingerprint());
    let basis = profiles::snapshot(30, vec![exact], vec![]);
    let none = Evidence::default();
    let record = inspect(&basis, &at_250, &none);
    assert!(permitted(&record));
    let r = inspect(&basis, &at_260, &none);
    assert_eq!(refused(&r), Some(&Reason::WrongEffect));
    // The record's wire form keeps the amount and replays to the same judgment.
    let wire: DecisionRecord<Request> =
        serde_json::from_str(&serde_json::to_string(&record).unwrap()).unwrap();
    assert_eq!(wire.exercise.amounts(), &map(&[(HOTEND, 250)]));
    assert_eq!(wire.replay(&basis, &none), Ok(record));
}

#[test]
fn with_two_owners_the_lower_ceiling_decides_and_each_reports_its_own() {
    let owners: Owners = &[("house", &[(HOTEND, 300)]), ("printer", &[(HOTEND, 200)])];
    assert!(permitted(&standing(owners, &[(HOTEND, 200)])));
    let r = standing(owners, &[(HOTEND, 250)]);
    assert_eq!(r.decision, Decision::Refused);
    assert!(matches!(
        r.owners[0].decision,
        OwnerDecision::Permitted { .. }
    ));
    assert_eq!(
        r.owners[1].decision,
        OwnerDecision::Refused(exceeds(HOTEND, 200))
    );
    let r = standing(owners, &[(HOTEND, 350)]);
    let limits: BTreeMap<_, _> = (r.owners.iter())
        .map(|o| (o.owner.as_str(), o.decision.clone()))
        .collect();
    assert_eq!(
        limits,
        [
            ("house", OwnerDecision::Refused(exceeds(HOTEND, 300))),
            ("printer", OwnerDecision::Refused(exceeds(HOTEND, 200)))
        ]
        .into()
    );
}
