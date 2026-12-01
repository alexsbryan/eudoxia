//! This profile's vocabulary at the kernel's boundary: its identities stay
//! byte for byte what they were, its class table is decided pair by pair, and
//! its request forms reach the real owners and no others.
use eudoxia::*;
use eudoxia_community::vocabulary::{
    App, Class, Identity, Native, Operation as Op, Realm, app_endpoint, lend, native_broker,
    record_part,
};
use std::{cell::Cell, collections::BTreeSet};

fn id(s: &str) -> Id {
    Id::new(s).unwrap()
}
fn person(n: u8) -> Principal {
    let key = ed25519_dalek::SigningKey::from_bytes(&[n; 32]);
    Principal::new(key.verifying_key().to_bytes()).unwrap()
}

struct Read;
struct Door<'a> {
    basis: &'a Basis,
    ingress: &'a Ingress<Native>,
    calls: &'a Cell<usize>,
}
impl ResourceGuard<Request<Native>> for Door<'_> {
    type Action = Read;
    type Witness = Fingerprint;
    type Output = DecisionRecord<Request<Native>>;
    type Error = &'static str;
    fn ingress(&self) -> Ingress<Native> {
        self.ingress.clone()
    }
    fn current(&mut self) -> Result<Basis, Self::Error> {
        Ok(self.basis.clone())
    }
    fn prepare(
        &mut self,
        e: &Effect<Read, Request<Native>>,
        o: &BTreeSet<Obligation>,
    ) -> Result<Fingerprint, Self::Error> {
        if !o.is_empty() {
            return Err("unknown obligation");
        }
        Ok(e.fingerprint())
    }
    fn commit(
        &mut self,
        a: Authorized<'_, Self, Request<Native>>,
    ) -> Result<Self::Output, Self::Error> {
        let (e, w, r) = a.into_parts();
        assert_eq!(e.fingerprint(), w);
        self.calls.set(self.calls.get() + 1);
        Ok(r)
    }
}
/// Every required owner permits by rule.
fn basis_for(r: &Request<Native>) -> Basis {
    let rules = Rules::new(vec![Rule {
        id: id("test/permit"),
        verdict: Verdict::Permit,
        operations: [r.operation().clone()].into(),
        condition: Condition::All(vec![]),
    }])
    .unwrap();
    let asked = Asked {
        at: 30,
        operation: r.operation().clone(),
        resource: r.resource().clone(),
        facts: Default::default(),
    };
    let effect = Effect::<Read, Request<Native>>::from_bytes(r.clone(), vec![]);
    let (basis, _) = rules
        .basis(id("reference-profile-v1"), &effect, BTreeSet::new(), &asked)
        .unwrap();
    basis
}
fn run(
    r: Result<Request<Native>, Invalid>,
    i: &Ingress<Native>,
    b: &Basis,
    calls: &Cell<usize>,
) -> Result<DecisionRecord<Request<Native>>, String> {
    let r = r.map_err(|e| e.to_string())?;
    with_resource(
        Door {
            basis: b,
            ingress: i,
            calls,
        },
        |live| {
            let p = live
                .derive(
                    Effect::from_bytes(r, vec![0, 255, 42]),
                    &Evidence::default(),
                )
                .map_err(|e| e.to_string())?;
            let p = live.prepare(p).map_err(|e| e.to_string())?;
            live.execute(p).map_err(|e| e.to_string())
        },
    )
    .unwrap()
}
fn request_(
    actor: Actor,
    subject: Subject,
    authority: AuthorityUse<App>,
    operation: Op,
    resource: Identity,
) -> Result<Request<Native>, Invalid> {
    Request::new(
        id("native-request"),
        actor,
        subject,
        authority,
        operation,
        resource,
    )
}
fn application(group: u8, class: Class) -> App {
    App::new(Realm::Group([group; 32]), id("notes"), class)
}
fn group() -> AuthorityId {
    AuthorityId::from_bytes([1; 32])
}
fn session(n: u8) -> Actor {
    Actor::Session {
        issuer: person(1),
        id: AuthorityId::from_bytes([n; 32]),
    }
}

#[test]
fn independent_identity_and_full_origin_vectors_are_unchanged() {
    let a = application(1, Class::Record);
    assert_eq!(
        a.identity().hex(),
        "130e65aef001d4529f0e1257f3cc94c12d03ed3edbb47fcdae196deea084b64c"
    );
    assert_eq!(
        a.origin_label(),
        "acmhgllxqahkffhyocjl7hteuyewqh3j63o2h7tnodfw65ieewzga"
    );
    assert_eq!(
        application(1, Class::Connector).identity().hex(),
        "e5a605adf54f9d4f0d2ad33683cd0fabc485cd8134626c1e8fc3f26988adbe4c"
    );
    assert_eq!(
        application(2, Class::Record).identity().hex(),
        "2c8343939bfcc438ff2243c6dcf6aab0eb456a256b9e2188934f5d491e7352cd"
    );
    assert_eq!(
        record_part([1; 32], &a).identity().hex(),
        "5c141d85e069a30ddd3046fc1241efeef069632c67ec76eb2afb29bfb5ac27c3"
    );
    assert_eq!(
        app_endpoint(&a).identity().hex(),
        "7098e1c647edb1397b8fdef91c53260a05054298d4f1ff7bdbeffe50a5e8bf6a"
    );
    let computer = Principal::new([
        0xd7, 0x5a, 0x98, 0x01, 0x82, 0xb1, 0x0a, 0xb7, 0xd5, 0x4b, 0xfe, 0xd3, 0xc9, 0x64, 0x07,
        0x3a, 0x0e, 0xe1, 0x72, 0xf3, 0xda, 0xa6, 0x23, 0x25, 0xaf, 0x02, 0x1a, 0x68, 0xf7, 0x07,
        0x51, 0x1a,
    ])
    .unwrap();
    let app = App::new(Realm::Computer(computer), id("café"), Class::Record);
    assert_eq!(
        app.identity().hex(),
        "7e2713b61b46933559f132fa247d7fe7d8408ccf53383a2afce7ddd5c5173087"
    );
    assert_eq!(
        lend(computer, id("café")).identity().hex(),
        "f30d3b1df033aab9d8ce5b08033e5c1402756fd60e4c9389267461a904e38954"
    );
    assert_eq!(
        native_broker(Realm::Computer(computer), id("open-status"))
            .identity()
            .hex(),
        "79b4134a8b92368d205cd97ef826dee31b22ba92283a83fc9a2ed2865ce413e3"
    );
    // The wire names keep their spelling.
    assert_eq!(
        Operation::classified::<Native>(Op::AppendRecord).as_str(),
        "native/append-record"
    );
    assert_eq!(
        serde_json::to_value(Operation::classified::<Native>(Op::AppendRecord)).unwrap(),
        serde_json::json!({"native": "append-record"})
    );
}

/// The table, pair by pair: a reader never writes the group's record; a
/// writer never reads or sends what others lend.
#[test]
fn every_class_and_operation_pair_is_decided_as_listed() {
    use Op::*;
    let all = [
        ReadRecord,
        AppendRecord,
        CorrectRecord,
        ReadExternal,
        SendExternal,
        UseOwnEndpoint,
        ReadBrokerStatus,
        ReadPublicOutput,
        UseLend,
    ];
    for class in [Class::Record, Class::Connector] {
        for operation in all {
            let refused = matches!(
                (class, operation),
                (Class::Record, ReadExternal | SendExternal)
                    | (Class::Connector, AppendRecord | CorrectRecord)
            );
            assert_eq!(
                <Native as Vocabulary>::allows(class, operation),
                !refused,
                "{class:?} {operation:?}"
            );
        }
    }
}

fn target(group: u8, app: &App, operation: Op) -> Identity {
    match operation {
        Op::ReadRecord | Op::AppendRecord | Op::CorrectRecord => record_part([group; 32], app),
        Op::ReadExternal | Op::SendExternal => lend(person(6), id("library")),
        Op::UseOwnEndpoint => app_endpoint(app),
        Op::ReadBrokerStatus => native_broker(Realm::Group([group; 32]), id("open-status")),
        Op::ReadPublicOutput | Op::UseLend => unreachable!("no app use"),
    }
}

#[test]
fn every_allowed_class_operation_reaches_the_real_owner_but_the_other_pair_does_not() {
    let subject = Subject::Person {
        group: group(),
        person: person(2),
    };
    let actor = Actor::Key { key: person(4) };
    for class in [Class::Record, Class::Connector] {
        for operation in [
            Op::ReadRecord,
            Op::AppendRecord,
            Op::CorrectRecord,
            Op::ReadExternal,
            Op::SendExternal,
            Op::UseOwnEndpoint,
            Op::ReadBrokerStatus,
        ] {
            let app = application(1, class);
            let allowed = !matches!(
                (class, operation),
                (Class::Record, Op::ReadExternal | Op::SendExternal)
                    | (Class::Connector, Op::AppendRecord | Op::CorrectRecord)
            );
            let authority = AuthorityUse::Application(app.clone());
            let asked = request_(
                actor,
                subject,
                authority.clone(),
                operation,
                target(1, &app, operation),
            );
            assert_eq!(asked.is_ok(), allowed, "{class:?} {operation:?}");
            let calls = Cell::new(0);
            if let Ok(r) = asked {
                let i = Ingress::new(
                    actor,
                    subject,
                    authority,
                    operation,
                    target(1, &app, operation),
                );
                run(Ok(r.clone()), &i, &basis_for(&r), &calls).unwrap();
            }
            assert_eq!(calls.get(), usize::from(allowed));
        }
    }
}

#[test]
fn an_explicit_public_output_works_without_any_fabricated_person_or_key() {
    let resource = lend(person(6), id("on-air"));
    for actor in [
        Actor::Anonymous,
        session(1),
        Actor::Key { key: person(4) },
        Actor::Bearer {
            issuer: person(6),
            id: AuthorityId::from_bytes([3; 32]),
        },
    ] {
        let r = request_(
            actor,
            Subject::None,
            AuthorityUse::Public,
            Op::ReadPublicOutput,
            resource.clone(),
        )
        .unwrap();
        let b = basis_for(&r);
        assert_eq!(b.policies().len(), 1);
        let i = Ingress::new(
            actor,
            Subject::None,
            AuthorityUse::Public,
            Op::ReadPublicOutput,
            resource.clone(),
        );
        let count = Cell::new(0);
        let record = run(Ok(r), &i, &b, &count).unwrap();
        assert_eq!(count.get(), 1);
        assert_eq!(record.exercise.subject(), Subject::None);
        let wire = serde_json::to_vec(&record).unwrap();
        let restored: DecisionRecord<Request<Native>> = serde_json::from_slice(&wire).unwrap();
        assert_eq!(restored.replay(&b, &Evidence::default()).unwrap(), record);
    }
}

#[test]
fn public_target_substitution_is_stopped_by_ingress_even_under_the_same_lender() {
    let a = lend(person(6), id("on-air"));
    let b = lend(person(6), id("other-output"));
    let r = request_(
        Actor::Anonymous,
        Subject::None,
        AuthorityUse::Public,
        Op::ReadPublicOutput,
        b,
    )
    .unwrap();
    let basis = basis_for(&r);
    let count = Cell::new(0);
    let i = Ingress::new(
        Actor::Anonymous,
        Subject::None,
        AuthorityUse::Public,
        Op::ReadPublicOutput,
        a,
    );
    assert!(run(Ok(r), &i, &basis, &count).is_err());
    assert_eq!(count.get(), 0);
}

#[test]
fn visits_are_their_own_subject_and_never_reach_another_host_or_group_record() {
    let s = Subject::Visit {
        group: group(),
        visit: AuthorityId::from_bytes([7; 32]),
        host: person(6),
        guest: person(8),
    };
    let authority = AuthorityUse::Personal;
    let actor = Actor::Key { key: person(8) };
    let resource = lend(person(6), id("film"));
    let r = request_(actor, s, authority.clone(), Op::UseLend, resource.clone()).unwrap();
    let b = basis_for(&r);
    let c = Cell::new(0);
    run(
        Ok(r),
        &Ingress::new(actor, s, authority.clone(), Op::UseLend, resource),
        &b,
        &c,
    )
    .unwrap();
    assert_eq!(c.get(), 1);
    assert!(
        request_(
            actor,
            s,
            authority.clone(),
            Op::UseLend,
            lend(person(9), id("film"))
        )
        .is_err()
    );
    let part = record_part([1; 32], &application(1, Class::Record));
    assert!(request_(actor, s, authority, Op::AppendRecord, part).is_err());
}
