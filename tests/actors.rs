//! Classified context witnesses, over the kernel's test vocabulary.
mod profiles;
use eudoxia::*;
use profiles::{
    request::{basis_for, hand_built, run},
    vocabulary::{self, Class, Op, Test},
    *,
};
use std::cell::Cell;

type Asking = Request<Test>;
fn group() -> AuthorityId {
    AuthorityId::from_bytes([1; 32])
}
fn subject() -> Subject {
    Subject::Person {
        group: group(),
        person: person(2),
    }
}
fn session(n: u8) -> Actor {
    Actor::Session {
        issuer: person(1),
        id: AuthorityId::from_bytes([n; 32]),
    }
}
fn app() -> vocabulary::App {
    vocabulary::app(1, Class::Writer)
}
fn part() -> vocabulary::Identity {
    vocabulary::part(1, &app())
}
fn request_(
    actor: Actor,
    subject: Subject,
    authority: AuthorityUse<vocabulary::App>,
    operation: Op,
    resource: vocabulary::Identity,
) -> Result<Asking, Invalid> {
    Request::new(
        id("classified-request"),
        actor,
        subject,
        authority,
        operation,
        resource,
    )
}
fn write(actor: Actor) -> Asking {
    request_(
        actor,
        subject(),
        AuthorityUse::Application(app()),
        Op::Write,
        part(),
    )
    .unwrap()
}
fn ingress(actor: Actor) -> Ingress<Test> {
    Ingress::new(
        actor,
        subject(),
        AuthorityUse::Application(app()),
        Op::Write,
        part(),
    )
}

#[test]
fn an_anonymous_request_cannot_borrow_the_hosts_person_or_write_authority() {
    let good = write(session(1));
    let b = basis_for(&good, false);
    let count = Cell::new(0);
    assert!(
        run(
            request_(
                Actor::Anonymous,
                subject(),
                AuthorityUse::Application(app()),
                Op::Write,
                part()
            ),
            &ingress(session(1)),
            &b,
            &count
        )
        .is_err()
    );
    assert_eq!(count.get(), 0);
    run(Ok(good), &ingress(session(1)), &b, &count).unwrap();
    assert_eq!(count.get(), 1);
}

#[test]
fn two_same_person_sessions_are_not_the_same_authenticated_ingress() {
    let r = write(session(1));
    let b = basis_for(&r, false);
    let count = Cell::new(0);
    // The other session's own basis permits it, so only ingress can refuse.
    let other = write(session(2));
    let permits_other = basis_for(&other, false);
    assert!(run(Ok(other), &ingress(session(1)), &permits_other, &count).is_err());
    assert_eq!(count.get(), 0);
    run(Ok(r), &ingress(session(1)), &b, &count).unwrap();
    assert_eq!(count.get(), 1);
}

/// An issuer's personal key scope precedes group-standing resolution.
/// Its holder is an authenticated protocol session, with literal spelling
/// retained in that session's identity, not an invented key or social group.
#[test]
fn key_scope_has_no_invented_group_and_binds_the_exact_session() {
    let mut wire = serde_json::to_value(write(session(1))).unwrap();
    wire["subject"] = serde_json::json!({ "kind": "principal", "principal": person(2) });
    wire["authority"] = serde_json::json!({ "kind": "personal" });
    wire["operation"] = serde_json::json!("native-use");
    wire["resource"] = serde_json::json!("native-part");
    let request: Asking = serde_json::from_value(wire).unwrap();
    assert_eq!(request.subject().group(), None);
    assert_eq!(request.person(), Some(person(2)));
    let mut p = policy("native-issuer");
    p.scope.person = request.person();
    p.scope.application = None;
    p.scope.operations = [request.operation().clone()].into();
    p.scope.coverage = Coverage::Exact(request.resource().clone());
    let mut wire = serde_json::to_value(p).unwrap();
    wire["actor"] = serde_json::to_value(session(1)).unwrap();
    let p: Policy = serde_json::from_value(wire).unwrap();
    let b = snapshot(30, vec![p], vec![]);
    let ingress = |actor| {
        Ingress::profile(
            actor,
            request.subject(),
            AuthorityUse::Personal,
            request.operation().clone(),
            request.resource().clone(),
        )
    };
    let count = Cell::new(0);
    run(Ok(request.clone()), &ingress(session(1)), &b, &count).unwrap();
    assert_eq!(count.get(), 1);
    let mut other = serde_json::to_value(&request).unwrap();
    other["actor"] = serde_json::to_value(session(2)).unwrap();
    assert!(
        run(
            serde_json::from_value(other).map_err(|_| Invalid::Context),
            &ingress(session(2)),
            &b,
            &count
        )
        .is_err()
    );
    assert_eq!(
        count.get(),
        1,
        "a genuine second session is not the selected holder"
    );

    let mut classified = serde_json::to_value(write(session(1))).unwrap();
    classified["subject"] = serde_json::json!({ "kind": "principal", "principal": person(2) });
    assert!(
        serde_json::from_value::<Asking>(classified).is_err(),
        "key scope cannot erase a classified operation's required group"
    );
}

#[test]
fn a_classified_operation_cannot_omit_the_person_owner_from_its_policy_set() {
    let r = write(session(1));
    // No caller assembles a classified request's owners by hand, omitted or not.
    assert_eq!(hand_built(&r).unwrap_err(), Invalid::Policy);
    let count = Cell::new(0);
    // An owner outside the required form may hold a classified policy, but
    // its permit cannot stand in for the required owners it omits.
    let mut stranger = policy("local-admin");
    stranger.scope.application = r.application().cloned();
    stranger.scope.person = r.person();
    stranger.scope.coverage = Coverage::Exact(r.resource().clone());
    stranger.scope.operations = [r.operation().clone()].into();
    let established = Fact {
        source: stranger.source.clone(),
        state: FactState::Established,
    };
    let stranger = Basis::interpreted(
        id("reference-profile-v1"),
        30,
        vec![stranger],
        vec![established],
        vec![],
        Recheck::OnSourceChange,
    )
    .unwrap();
    assert!(run(Ok(r.clone()), &ingress(session(1)), &stranger, &count).is_err());
    assert_eq!(count.get(), 0);
    let missing = basis_for(&r, true);
    let report = inspect(
        &missing,
        &Effect::<request::Read, Asking>::from_bytes(r.clone(), vec![]),
        &Evidence::default(),
    );
    assert_eq!(report.decision, Decision::Undetermined);
    assert_eq!(report.owners.len(), 2);
    assert!(run(Ok(r.clone()), &ingress(session(1)), &missing, &count).is_err());
    assert_eq!(count.get(), 0);
    run(
        Ok(r.clone()),
        &ingress(session(1)),
        &basis_for(&r, false),
        &count,
    )
    .unwrap();
    assert_eq!(count.get(), 1);
}

#[test]
fn personal_authority_subject_and_actual_target_are_independent_ingress_bindings() {
    let r = write(session(1));
    let b = basis_for(&r, false);
    let count = Cell::new(0);
    let personal = request_(
        session(1),
        subject(),
        AuthorityUse::Personal,
        Op::Write,
        part(),
    )
    .unwrap();
    assert!(run(Ok(personal), &ingress(session(1)), &b, &count).is_err());
    let wrong_subject = Subject::Person {
        group: group(),
        person: person(9),
    };
    let other = request_(
        session(1),
        wrong_subject,
        AuthorityUse::Application(app()),
        Op::Write,
        part(),
    )
    .unwrap();
    assert!(run(Ok(other), &ingress(session(1)), &b, &count).is_err());
    assert_eq!(count.get(), 0);
    assert!(
        request_(
            session(1),
            Subject::Person {
                group: AuthorityId::from_bytes([2; 32]),
                person: person(2)
            },
            AuthorityUse::Application(app()),
            Op::Write,
            part()
        )
        .is_err()
    );
}

/// A resource that answers for itself needs its own agreement as well as the
/// subject's: the kernel names it from the vocabulary's owner.
#[test]
fn a_resource_of_no_realm_requires_its_own_agreement() {
    let reader = vocabulary::app(1, Class::Reader);
    let r = request_(
        session(1),
        subject(),
        AuthorityUse::Application(reader.clone()),
        Op::Read,
        vocabulary::shared(person(6)),
    )
    .unwrap();
    let owners: Vec<_> = r.required_owners().unwrap().into_iter().collect();
    assert_eq!(owners.len(), 2);
    let itself = vocabulary::shared(person(6)).identity().hex();
    assert!(
        owners
            .iter()
            .any(|o| o.as_str() == format!("resource:{itself}"))
    );
    let i = Ingress::new(
        session(1),
        subject(),
        AuthorityUse::Application(reader),
        Op::Read,
        vocabulary::shared(person(6)),
    );
    let count = Cell::new(0);
    run(Ok(r.clone()), &i, &basis_for(&r, false), &count).unwrap();
    assert_eq!(count.get(), 1);
}

#[test]
fn a_target_substitution_is_stopped_by_ingress() {
    let reader = vocabulary::app(1, Class::Reader);
    let asked = |owner| {
        request_(
            session(1),
            subject(),
            AuthorityUse::Application(reader.clone()),
            Op::Read,
            vocabulary::shared(person(owner)),
        )
    };
    // The basis permits the request's own target, so only ingress can refuse.
    let r = asked(6).unwrap();
    let basis = basis_for(&r, false);
    let count = Cell::new(0);
    let i = Ingress::new(
        session(1),
        subject(),
        AuthorityUse::Application(reader.clone()),
        Op::Read,
        vocabulary::shared(person(7)),
    );
    assert!(run(Ok(r), &i, &basis, &count).is_err());
    assert_eq!(count.get(), 0);
    let ok = asked(7).unwrap();
    run(Ok(ok.clone()), &i, &basis_for(&ok, false), &count).unwrap();
    assert_eq!(count.get(), 1);
}
