//! This profile's vocabulary at the kernel's boundary: its identities stay
//! byte for byte what they were, its class table is decided pair by pair, and
//! an allowed write reaches the real owners while a refused one is no request.
use eudoxia::*;
use eudoxia_community::vocabulary::{
    App, Class, Identity, Native, Operation as Op, Realm, record_part,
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

/// The table, pair by pair: a reader never writes the group's record.
#[test]
fn every_class_and_operation_pair_is_decided_as_listed() {
    for class in [Class::Record, Class::Connector] {
        for operation in [Op::AppendRecord, Op::CorrectRecord] {
            assert_eq!(
                <Native as Vocabulary>::allows(class, operation),
                class == Class::Record,
                "{class:?} {operation:?}"
            );
        }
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
        for operation in [Op::AppendRecord, Op::CorrectRecord] {
            let app = application(1, class);
            let allowed = class == Class::Record;
            let authority = AuthorityUse::Application(app.clone());
            let part = record_part([1; 32], &app);
            let asked = request_(actor, subject, authority.clone(), operation, part.clone());
            assert_eq!(asked.is_ok(), allowed, "{class:?} {operation:?}");
            let calls = Cell::new(0);
            if let Ok(r) = asked {
                let i = Ingress::new(actor, subject, authority, operation, part);
                run(Ok(r.clone()), &i, &basis_for(&r), &calls).unwrap();
            }
            assert_eq!(calls.get(), usize::from(allowed));
        }
    }
}
