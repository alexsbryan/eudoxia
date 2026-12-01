//! Authority identity v1 contract (docs/IDENTITIES.md), proved over the
//! kernel's test vocabulary: the mechanism holds for a vocabulary that is not
//! the community profile's.
mod profiles;
use eudoxia::*;
use profiles::{
    request::{Read, basis_for, run},
    resource::Door,
    vocabulary::{self, App, Class, Op, Test},
    *,
};
use std::cell::Cell;

fn subject(group: u8) -> Subject {
    Subject::Person {
        group: AuthorityId::from_bytes([group; 32]),
        person: person(2),
    }
}
fn actor() -> Actor {
    Actor::Key { key: person(4) }
}
fn ask(
    group: u8,
    app: &App,
    operation: Op,
    target: vocabulary::Identity,
) -> Result<Request<Test>, Invalid> {
    Request::new(
        id("classified-request"),
        actor(),
        subject(group),
        AuthorityUse::Application(app.clone()),
        operation,
        target,
    )
}
fn ingress(group: u8, app: &App, operation: Op, target: vocabulary::Identity) -> Ingress<Test> {
    Ingress::new(
        actor(),
        subject(group),
        AuthorityUse::Application(app.clone()),
        operation,
        target,
    )
}
fn target(group: u8, app: &App, operation: Op) -> vocabulary::Identity {
    vocabulary::target(group, app, operation, person(6))
}

#[test]
fn class_and_realm_are_part_of_authority_identity_not_display_name() {
    let a = vocabulary::app(1, Class::Writer);
    assert_eq!(a, vocabulary::app(1, Class::Writer));
    assert_ne!(a, vocabulary::app(1, Class::Reader));
    assert_ne!(a, vocabulary::app(2, Class::Writer));
    let erased = |a: &App| Application::classified(a);
    assert_ne!(erased(&a), erased(&vocabulary::app(1, Class::Reader)));
}

/// The class check runs before any owner's approval counts: a refused pair is
/// no request at all, whatever its owners would say.
#[test]
fn every_allowed_class_operation_reaches_the_real_owner_but_the_other_pair_does_not() {
    for class in [Class::Writer, Class::Reader] {
        for operation in [Op::Write, Op::Read] {
            let app = vocabulary::app(1, class);
            let allowed = <Test as Vocabulary>::allows(class, operation);
            let asked = ask(1, &app, operation, target(1, &app, operation));
            assert_eq!(asked.is_ok(), allowed, "{class:?} {operation:?}");
            let calls = Cell::new(0);
            if let Ok(r) = asked {
                let i = ingress(1, &app, operation, target(1, &app, operation));
                run(Ok(r.clone()), &i, &basis_for(&r, false), &calls).unwrap();
            }
            assert_eq!(calls.get(), usize::from(allowed));
        }
    }
}

#[test]
fn wrong_family_other_apps_part_and_other_group_fail_even_with_explicit_standing() {
    let app = vocabulary::app(1, Class::Writer);
    for wrong in [
        target(1, &app, Op::Read),
        target(1, &vocabulary::app(1, Class::Reader), Op::Write),
        target(2, &app, Op::Write),
    ] {
        assert_eq!(
            ask(1, &app, Op::Write, wrong.clone()).unwrap_err(),
            Invalid::Context
        );
        // Typed ingress builds no effect for it either.
        let i = ingress(1, &app, Op::Write, wrong);
        assert!(i.effect::<Read>(id("effect"), vec![]).is_err());
    }
    ask(1, &app, Op::Write, target(1, &app, Op::Write)).unwrap();
}

#[test]
fn a_guarded_operation_cannot_be_relabelled_as_a_permitted_read() {
    let reader = vocabulary::app(1, Class::Reader);
    // The guard binds the write the reader actually asked; its claim of a
    // permitted read is not that action.
    let claimed = ask(1, &reader, Op::Read, target(1, &reader, Op::Read)).unwrap();
    let actual = ingress(1, &reader, Op::Write, target(1, &reader, Op::Write));
    let calls = Cell::new(0);
    let basis = basis_for(&claimed, false);
    assert!(run(Ok(claimed), &actual, &basis, &calls).is_err());
    assert_eq!(calls.get(), 0);
}

#[test]
fn legacy_tree_labels_cannot_cover_classified_resource_identities() {
    let app = vocabulary::app(1, Class::Writer);
    let resource = Resource::identified(&target(1, &app, Op::Write));
    // A display-label collision is not a classified resource grant. The
    // previous path-prefix implementation discarded the distinction.
    let label = Resource::new(resource.as_str()).unwrap();
    assert!(!Coverage::Tree(label.clone()).contains(&resource));
    assert!(!Coverage::Tree(resource.clone()).contains(&label));
    assert!(Coverage::Tree(resource.clone()).contains(&resource));
}

fn owner_policy(owner: &str, app: &App) -> Policy {
    let mut p = policy(owner);
    p.scope.application = Some(Application::classified(app));
    p.actor = Some(person(4).into());
    p.scope.coverage = Coverage::Set(
        [Op::Write, Op::Read]
            .map(|o| Resource::identified(&target(1, app, o)))
            .into(),
    );
    p.scope.operations = [Op::Write, Op::Read]
        .map(Operation::classified::<Test>)
        .into();
    p
}

/// A key-only exercise has no vocabulary to decide a class by. Partly
/// classified, it names what it lacks; wholly classified, it needs its
/// vocabulary's typed request. No standing policy fills either need.
#[test]
fn a_key_only_exercise_never_decides_a_class() {
    let app = vocabulary::app(1, Class::Writer);
    let classified = {
        let mut e = request(4, "unused");
        e.application = Application::classified(&app);
        e.operation = Operation::classified::<Test>(Op::Write);
        e.resource = Resource::identified(&target(1, &app, Op::Write));
        e
    };
    for need in [
        ContextNeed::ApplicationIdentity,
        ContextNeed::ResourceIdentity,
        ContextNeed::OperationMeaning,
        ContextNeed::ExecutionContext,
    ] {
        let mut e = classified.clone();
        match need {
            ContextNeed::ApplicationIdentity => {
                e.application = Application::new(e.application.as_str()).unwrap()
            }
            ContextNeed::ResourceIdentity => {
                e.resource = Resource::new(e.resource.as_str()).unwrap()
            }
            ContextNeed::OperationMeaning => {
                e.operation = Operation::new(e.operation.as_str()).unwrap()
            }
            ContextNeed::ExecutionContext => (),
        }
        let d = Door {
            operation: e.operation.clone(),
            ..Door::new(
                snapshot(
                    30,
                    vec![owner_policy("person", &app), owner_policy("resource", &app)],
                    vec![],
                ),
                4,
                "unused",
            )
        };
        let f = Effect::<profiles::resource::Read>::from_bytes(e, b"original".to_vec());
        let r = inspect(&d.basis.lock().unwrap(), &f, &Evidence::default());
        assert_eq!(r.decision, Decision::Undetermined);
        assert!(r.owners.iter().all(
            |o| matches!(&o.decision,OwnerDecision::Undetermined(n) if n.context==[need].into())
        ));
        assert!(d.run(f, &Evidence::default()).is_err());
        assert_eq!(d.effects(), 0);
    }
}

/// No owner the kernel requires of a classified request takes a policy from
/// anywhere but the rules, standing or delegated: so no delegation chain can
/// compose a class's refused operation from approvals.
#[test]
fn a_required_owner_takes_no_hand_built_classified_policy_standing_or_delegated() {
    let app = vocabulary::app(1, Class::Writer);
    let r = ask(1, &app, Op::Write, target(1, &app, Op::Write)).unwrap();
    for owner in r.required_owners().unwrap() {
        for approval in [
            ApprovalRule::Standing,
            ApprovalRule::Delegated([person(3)].into()),
        ] {
            let mut p = owner_policy(owner.as_str(), &app);
            p.approval = approval;
            let made = Basis::interpreted(
                id("reference-profile-v1"),
                30,
                vec![p],
                vec![],
                vec![],
                Recheck::OnSourceChange,
            );
            assert_eq!(made.unwrap_err(), Invalid::Policy);
        }
    }
}

#[test]
fn independent_identity_and_full_origin_vectors_are_not_json_hashes() {
    let a = vocabulary::app(1, Class::Writer);
    assert_eq!(
        a.identity().hex(),
        "8af923a8ca8c3c18148d6ef425c20801dc4e77343fedcf53ade4ade16bd0c119"
    );
    assert_eq!(
        a.origin_label(),
        "arl4shkgkrq6bqfenn32clqqiahoe45zuh7w46u5n4sw6c26qyemq"
    );
    assert_eq!(
        vocabulary::app(1, Class::Reader).identity().hex(),
        "96497e6887beeae4a47b61f5accc41e5a73ea489274cf0873806dfaf30eed074"
    );
    assert_eq!(
        vocabulary::part(1, &a).identity().hex(),
        "a024620227daa7ddf20909c3764023fe0a1a85ebf390d2b9b314672bbe2183e8"
    );
    let device = App::new(
        vocabulary::Realm::Device([9; 32]),
        id("notes"),
        Class::Writer,
    );
    assert_eq!(
        device.identity().hex(),
        "61c69bda3b9018f93757565d1c4bf3f3889823aa6da23b521c113ef816d12d04"
    );
    let computer = Principal::new([
        0xd7, 0x5a, 0x98, 0x01, 0x82, 0xb1, 0x0a, 0xb7, 0xd5, 0x4b, 0xfe, 0xd3, 0xc9, 0x64, 0x07,
        0x3a, 0x0e, 0xe1, 0x72, 0xf3, 0xda, 0xa6, 0x23, 0x25, 0xaf, 0x02, 0x1a, 0x68, 0xf7, 0x07,
        0x51, 0x1a,
    ])
    .unwrap();
    assert_eq!(
        vocabulary::shared(computer).identity().hex(),
        "75754596c06001c3887e3fe00ed92e967d15455822e774c34b38f9ac42f66f49"
    );
    assert_ne!(
        AuthorityId::from_bytes([0; 32]).origin_label(),
        AuthorityId::from_bytes([255; 32]).origin_label()
    );
}

/// An app of a realm no group is (a device) still writes a group's part only
/// with that group's agreement, and only as one of its people.
#[test]
fn a_device_realm_app_still_needs_each_targets_actual_owner() {
    let app = App::new(
        vocabulary::Realm::Device([9; 32]),
        id("notes"),
        Class::Writer,
    );
    let r = ask(1, &app, Op::Write, vocabulary::part(1, &app)).unwrap();
    let group = AuthorityId::from_bytes([1; 32]).hex();
    assert!(
        r.required_owners()
            .unwrap()
            .iter()
            .any(|o| o.as_str() == format!("group:{group}"))
    );
    let calls = Cell::new(0);
    let i = ingress(1, &app, Op::Write, vocabulary::part(1, &app));
    run(Ok(r.clone()), &i, &basis_for(&r, false), &calls).unwrap();
    assert_eq!(calls.get(), 1);
    assert!(ask(1, &app, Op::Write, vocabulary::part(2, &app)).is_err());
}

#[test]
fn definitions_recompute_identity_reject_cache_version_and_unknown_fields() {
    let original = vocabulary::app(1, Class::Writer);
    let wire = serde_json::to_value(&original).unwrap();
    let decoded: App = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(decoded, original);
    let mut changed = wire.clone();
    changed["class"] = serde_json::json!("reader");
    let changed: App = serde_json::from_value(changed).unwrap();
    assert_ne!(changed, original);
    assert_ne!(changed.origin_label(), original.origin_label());
    for (field, value) in [
        ("identity", serde_json::json!(vec![0; 32])),
        ("unknown", serde_json::json!(true)),
        ("version", serde_json::json!(2)),
        ("name", serde_json::json!(" notes")),
    ] {
        let mut wrong = wire.clone();
        wrong[field] = value;
        assert!(serde_json::from_value::<App>(wrong).is_err());
    }
    let resource = vocabulary::part(1, &original);
    let wire = serde_json::to_value(&resource).unwrap();
    assert_eq!(
        serde_json::from_value::<vocabulary::Identity>(wire.clone()).unwrap(),
        resource
    );
    for field in ["identity", "unknown"] {
        let mut wrong = wire.clone();
        wrong[field] = serde_json::json!("forged");
        assert!(serde_json::from_value::<vocabulary::Identity>(wrong).is_err());
    }
    let mut wrong = wire;
    wrong["definition"]["unknown"] = serde_json::json!(true);
    assert!(serde_json::from_value::<vocabulary::Identity>(wrong).is_err());
    // Erased forms round-trip, and refuse what they do not hold.
    let erased = Application::classified(&original);
    let wire = serde_json::to_value(&erased).unwrap();
    assert_eq!(
        serde_json::from_value::<Application>(wire.clone()).unwrap(),
        erased
    );
    let mut wrong = wire;
    wrong["unknown"] = serde_json::json!(true);
    assert!(serde_json::from_value::<Application>(wrong).is_err());
    let write = Operation::classified::<Test>(Op::Write);
    assert_eq!(write.as_str(), "test/write");
    assert_eq!(
        serde_json::to_value(&write).unwrap(),
        serde_json::json!({"test": "write"})
    );
    assert!(serde_json::from_str::<Operation>(r#"{"test":"write","unknown":"x"}"#).is_err());
    assert!(serde_json::from_str::<Operation>(r#"{"test":"write","unknown":true}"#).is_err());
    // A typed request reads only its vocabulary's operations.
    let r = ask(1, &original, Op::Write, vocabulary::part(1, &original)).unwrap();
    let wire = serde_json::to_value(&r).unwrap();
    assert_eq!(
        serde_json::from_value::<Request<Test>>(wire.clone()).unwrap(),
        r
    );
    for operation in [
        serde_json::json!({"test": "unknown-operation"}),
        serde_json::json!({"native": "write"}),
    ] {
        let mut wrong = wire.clone();
        wrong["operation"] = operation;
        assert!(serde_json::from_value::<Request<Test>>(wrong).is_err());
    }
}

#[test]
fn legacy_strings_remain_distinct_and_old_records_cannot_replay_as_new() {
    let app = vocabulary::app(1, Class::Writer);
    let r = ask(1, &app, Op::Write, vocabulary::part(1, &app)).unwrap();
    let basis = basis_for(&r, false);
    let evidence = Evidence::default();
    let report = inspect(
        &basis,
        &Effect::<Read, Request<Test>>::from_bytes(r, vec![]),
        &evidence,
    );
    assert_eq!(report.version, 7);
    let copy: DecisionRecord<Request<Test>> =
        serde_json::from_slice(&serde_json::to_vec(&report).unwrap()).unwrap();
    assert_eq!(copy.replay(&basis, &evidence).unwrap(), report);
    let mut old = report;
    old.version = 6;
    assert_eq!(
        old.replay(&basis, &evidence),
        Err(ReplayError::JudgmentChanged)
    );
    for value in [
        "notes",
        "app:8af923a8ca8c3c18148d6ef425c20801dc4e77343fedcf53ade4ade16bd0c119",
    ] {
        let legacy: Application = serde_json::from_value(serde_json::json!(value)).unwrap();
        assert!(!legacy.is_classified());
        assert_ne!(legacy, Application::classified(&app));
        assert_eq!(
            serde_json::to_value(legacy).unwrap(),
            serde_json::json!(value)
        );
    }
}
