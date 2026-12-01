//! A guard over typed requests in any vocabulary: one exact ingress, a
//! basis from rules, and a count of effects committed.
use super::*;
use std::{cell::Cell, collections::BTreeSet};

pub struct Read;
pub struct Door<'a, V: Vocabulary> {
    pub basis: &'a Basis,
    pub ingress: &'a Ingress<V>,
    pub calls: &'a Cell<usize>,
}
impl<V: Vocabulary> ResourceGuard<Request<V>> for Door<'_, V> {
    type Action = Read;
    type Witness = Fingerprint;
    type Output = DecisionRecord<Request<V>>;
    type Error = &'static str;
    fn ingress(&self) -> Ingress<V> {
        self.ingress.clone()
    }
    fn current(&mut self) -> Result<Basis, Self::Error> {
        Ok(self.basis.clone())
    }
    fn prepare(
        &mut self,
        e: &Effect<Read, Request<V>>,
        o: &BTreeSet<Obligation>,
    ) -> Result<Fingerprint, Self::Error> {
        if !o.is_empty() {
            return Err("unknown obligation");
        }
        Ok(e.fingerprint())
    }
    fn commit(&mut self, a: Authorized<'_, Self, Request<V>>) -> Result<Self::Output, Self::Error> {
        let (e, w, r) = a.into_parts();
        assert_eq!(e.fingerprint(), w);
        self.calls.set(self.calls.get() + 1);
        Ok(r)
    }
}
/// The exact-scope standing policy each required owner gets, as a hand-built
/// basis would say it. Sealed: the kernel refuses it (`Basis::interpreted`).
pub fn hand_built<V: Vocabulary>(r: &Request<V>) -> Result<Basis, Invalid> {
    let ps = r
        .required_owners()
        .unwrap()
        .into_iter()
        .map(|o| {
            let mut p = policy(o.as_str());
            p.scope.application = r.application().cloned();
            p.scope.person = r.person();
            p.scope.coverage = Coverage::Exact(r.resource().clone());
            p.scope.operations = [r.operation().clone()].into();
            p
        })
        .collect();
    let facts = vec![];
    Basis::interpreted(
        id("reference-profile-v1"),
        30,
        ps,
        facts,
        vec![],
        Recheck::OnSourceChange,
    )
}
/// Every required owner permits by rule; with `omit`, the person owner's permit
/// reads a fact the request lacks, so that owner stays undetermined.
pub fn basis_for<V: Vocabulary>(r: &Request<V>, omit: bool) -> Basis {
    let fact = |name: &str| Term::Fact(id(name));
    let person = r
        .required_owners()
        .unwrap()
        .into_iter()
        .find(|o| o.as_str().starts_with("person:"));
    let condition = match omit {
        false => Condition::All(vec![]),
        true => Condition::Any(vec![
            Condition::Not(Box::new(Condition::Same(Term::Owner, fact("person-owner")))),
            Condition::Holds(fact("person-agrees")),
        ]),
    };
    let rules = Rules::new(vec![Rule {
        id: id("test/permit"),
        verdict: Verdict::Permit,
        operations: [r.operation().clone()].into(),
        condition,
    }])
    .unwrap();
    let asked = Asked {
        at: 30,
        operation: r.operation().clone(),
        resource: r.resource().clone(),
        facts: person
            .map(|o| (id("person-owner"), Value::Text(o.as_str().into())))
            .into_iter()
            .collect(),
    };
    let effect = Effect::<Read, Request<V>>::from_bytes(r.clone(), vec![]);
    let (basis, _) = rules
        .basis(id("reference-profile-v1"), &effect, BTreeSet::new(), &asked)
        .unwrap();
    basis
}
pub fn run<V: Vocabulary>(
    r: Result<Request<V>, Invalid>,
    i: &Ingress<V>,
    b: &Basis,
    calls: &Cell<usize>,
) -> Result<DecisionRecord<Request<V>>, String> {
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
