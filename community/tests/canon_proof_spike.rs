//! Spike: a group's layer, read from its canon log by `group::fold`, composed in the kernel as an independent
//! required owner beside a lend's lender, for one exact command, through `Basis::interpreted` and its seal as they
//! stand. Each owner states the set its own source yields; the kernel's every-owner agreement is the intersection.
//! The lender's lend rules (`lend.rs`) keep their own owners and Basis, so this composes beside them, not in them.
//!
//! Run: `cargo test --manifest-path community/Cargo.toml --locked --all-features --test canon_proof_spike`;
//! the cost instrument: `... --release ... -- --ignored --nocapture`.
use canon_core::{Act, ActKind};
use ed25519_dalek::SigningKey;
use eudoxia as k;
use eudoxia_community::group::{
    self, Caution, Declared, Entry, GroupLayer, GroupState, Held, Job, Learned, Limit, Offer,
    Record, RecordGap, Seat, Setting, Span, Standing, Starts, Takes, ThingId, Value,
};
use serde_json::{Value as Json, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

const THING: &str = "ada-key/oven-1";
const OP: &str = "set";
const UNIT: &str = "degrees";
const GROUP: &str = "group:g1";

fn id(s: &str) -> k::Id {
    k::Id::new(s).unwrap()
}
fn op() -> k::Operation {
    k::Operation::new(OP).unwrap()
}
fn resource() -> k::Resource {
    k::Resource::new(THING).unwrap()
}
/// The ceiling's key: its name fixes the unit, and the kernel never scales.
fn amount() -> k::Id {
    id("set/degrees")
}
fn principal(seed: u8) -> k::Principal {
    k::Principal::new(
        SigningKey::from_bytes(&[seed; 32])
            .verifying_key()
            .to_bytes(),
    )
    .unwrap()
}
/// The first key a person signs the group's record with, and the key the door authenticated: one table, the record's.
fn identity(first_key: &str) -> k::Principal {
    match first_key {
        "ana-key" => principal(1),
        "bo-key" => principal(2),
        "kim-key" => principal(3),
        other => panic!("no key for {other}"),
    }
}

// ---- A group's record, as community/tests/group.rs writes one ----

fn act(v: Json, at: i64, by: &str) -> Act {
    Act::new(
        serde_json::from_value::<ActKind>(v).unwrap(),
        at,
        format!("human:{by}-key"),
    )
}

/// A group of `people`, deciding by most of them from t=1000.
#[derive(Clone)]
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
    /// `v` put by the first person and carried by everyone else's yes a second later.
    fn carry(&mut self, v: Json, at: i64) -> String {
        let id = self.put(v, at, self.people[0]);
        for p in self.people.clone().into_iter().skip(1) {
            self.put(
                json!({"op":"position","about":id,"pull":"toward","because":""}),
                at + 1,
                p,
            );
        }
        id
    }
    fn carried(&mut self, value: Value, at: i64) -> String {
        let text = Setting { scope: None, value }.text();
        self.carry(json!({"op":"assert","text":text}), at)
    }
    fn withdrawn(&mut self, target: &str, at: i64) {
        self.carry(json!({"op":"retract","target":target}), at);
    }
    /// The record as a carrier hands it over, each act an entry of its writer's, in order.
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

fn job() -> Value {
    Value::Job(Job {
        thing: Some(ThingId(THING.into())),
        name: "cook".into(),
        may: [OP.to_string()].into(),
        starts: Starts::OnDecision,
        takes: Takes::Held,
    })
}
fn seat(job: &str, who: &str) -> Value {
    Value::Seat(Seat {
        job: job.into(),
        member: format!("{who}-key"),
    })
}
fn most(value: i64) -> Value {
    let most = BTreeMap::from([(
        OP.to_string(),
        group::Amount {
            value,
            unit: UNIT.into(),
        },
    )]);
    Value::Limit(Limit {
        thing: Some(ThingId(THING.into())),
        most,
        ..Limit::default()
    })
}

/// The lender's offer, as the bytes the lend's own file holds.
fn offer(most: i64) -> Vec<u8> {
    let ops = BTreeMap::from([(
        OP.to_string(),
        Declared::Amount {
            unit: UNIT.into(),
            most: Some(most),
        },
    )]);
    serde_json::to_vec(&Offer {
        thing: ThingId(THING.into()),
        at_once: None,
        guests: false,
        ops,
    })
    .unwrap()
}

// ---- Each authority's set, as a kernel policy ----

fn source(namespace: &str, algorithm: &str, digest: &[u8]) -> k::SourceRef {
    k::SourceRef {
        namespace: id(namespace),
        algorithm: id(algorithm),
        digest: digest.to_vec(),
    }
}
fn scope(person: Option<k::Principal>) -> k::Scope {
    k::Scope {
        person,
        application: None,
        coverage: k::Coverage::Exact(resource()),
        operations: [op()].into(),
        interval: k::Interval::new(0, 1 << 40).unwrap(),
        redelegations: 0,
        bounds: k::Bounds::new(),
    }
}
fn fact(source: &k::SourceRef, state: k::FactState) -> k::Fact {
    k::Fact {
        source: source.clone(),
        state,
    }
}

/// The lender's set: anyone the lend reaches may `set` it, up to the offer's most.
fn lender(offer_bytes: &[u8]) -> (k::Policy, Vec<k::Fact>) {
    let offer: Offer = serde_json::from_slice(offer_bytes).unwrap();
    let source = source("lender", "sha256-offer", &Sha256::digest(offer_bytes));
    let mut scope = scope(None);
    let state = match offer.ops.get(OP) {
        Some(Declared::Amount { unit, most }) if unit == UNIT => {
            if let Some(m) = most {
                scope.bounds.insert(amount(), *m);
            }
            k::FactState::Established
        }
        _ => k::FactState::Refused(k::Reason::NoGrant),
    };
    let fact = fact(&source, state);
    (
        k::Policy::standing(k::Owner::new("lender").unwrap(), source, scope, None),
        vec![fact],
    )
}

/// Each act of the record by id, as its full canonical pin.
fn pins(record: &Record) -> BTreeMap<String, String> {
    (record.entries.iter())
        .filter_map(|e| {
            let p = e.payload.as_ref()?;
            let kind = serde_json::from_value::<ActKind>(p["act"].clone()).ok()?;
            let a = Act::new(kind, e.ts_unix, format!("human:{}", e.person_key.as_ref()?));
            Some((a.id.to_string(), canon_core::sign::digest(&a)))
        })
        .collect()
}

/// The group's set for one asker (the lend requires the group, so its default is none): what an agreed job keeping
/// `set` grants the asker seated in it, narrowed by every limit in force. Undetermined is Missing, never a yes.
fn group_layer(
    state: &GroupState,
    pins: &BTreeMap<String, String>,
    asker: &str,
) -> (k::Policy, Vec<k::Fact>) {
    let thing = ThingId(THING.into());
    let src = source(GROUP, "group-evidence", state.evidence.as_bytes());
    let mut scope = scope(Some(identity(asker)));
    let policy = |scope, requires| {
        let mut p = k::Policy::standing(k::Owner::new(GROUP).unwrap(), src.clone(), scope, None);
        p.requires = requires;
        p
    };
    let shut = state.views.len() != 1
        || (state.unknown.iter()).any(|u| u.thing.as_ref().is_none_or(|t| *t == thing));
    if shut {
        let p = policy(scope, Default::default());
        return (p, vec![fact(&src, k::FactState::Missing)]);
    }
    let sets = |of: Option<&ThingId>| of.is_none_or(|t| *t == thing);
    let held: Vec<(&Held, &Value)> = (state.views[0].settings.iter())
        .filter(|h| h.standing == Standing::In)
        .filter_map(|h| Some((h, h.value.as_ref()?)))
        .collect();
    let refused = |p| {
        (
            p,
            vec![fact(&src, k::FactState::Refused(k::Reason::NoGrant))],
        )
    };
    let unreadable = (state.views[0].settings.iter())
        .any(|h| h.standing == Standing::In && h.value.is_none() && sets(h.thing.as_ref()));
    if unreadable {
        return refused(policy(scope, Default::default()));
    }
    let jobs: Vec<&Held> = (held.iter())
        .filter(|(_, v)| matches!(v, Value::Job(j) if sets(j.thing.as_ref()) && j.may.contains(OP)))
        .map(|(h, _)| *h)
        .collect();
    let seated = held.iter().find_map(|(h, v)| match v {
        Value::Seat(s) if s.member == asker => {
            jobs.iter().find(|j| j.act == s.job).map(|j| (*j, *h))
        }
        _ => None,
    });
    let limits: Vec<(&Held, &Limit)> = (held.iter())
        .filter_map(|(h, v)| match v {
            Value::Limit(l) if sets(l.thing.as_ref()) => Some((*h, l)),
            _ => None,
        })
        .collect();
    let mut other = Vec::new();
    let met = GroupLayer::meet(limits.iter().map(|(_, l)| *l), &mut other);
    let Some((job, seat)) = seated else {
        return refused(policy(scope, Default::default()));
    };
    if met.members.as_ref().is_some_and(|m| !m.contains(asker)) || !other.is_empty() {
        return refused(policy(scope, Default::default()));
    }
    match met.most.get(OP) {
        Some(m) if m.unit == UNIT => {
            scope.bounds.insert(amount(), m.value);
        }
        Some(_) => return refused(policy(scope, Default::default())),
        None => {}
    }
    let mut facts = vec![fact(&src, k::FactState::Established)];
    let mut requires = std::collections::BTreeSet::new();
    for act in [job, seat]
        .into_iter()
        .chain(limits.iter().map(|(h, _)| *h))
    {
        let pin = source(
            GROUP,
            "canon-canonical-sha256-hex",
            pins[&act.act].as_bytes(),
        );
        if requires.insert(pin.clone()) {
            facts.push(fact(&pin, k::FactState::Established));
        }
    }
    (policy(scope, requires), facts)
}

/// The door's Basis for one request: the lender's set and the group's, both required.
fn basis(offer_bytes: &[u8], record: &Record, at: i64, asker: &str) -> k::Basis {
    let (state, _) = group::fold(record, at, &Learned::default(), Caution::Light);
    let (l, mut facts) = lender(offer_bytes);
    let (g, more) = group_layer(&state, &pins(record), asker);
    facts.extend(more);
    let recheck = state
        .recheck
        .map_or(k::Recheck::OnSourceChange, k::Recheck::Before);
    k::Basis::interpreted(
        id("canon-proof-spike-v1"),
        at,
        vec![l, g],
        facts,
        vec![],
        recheck,
    )
    .unwrap()
}

/// `asker` asks to set the oven to `n` degrees: the guard measured `n` and binds it in the ingress.
fn effect(asker: &str, n: i64) -> k::Effect<(), k::Request> {
    let who = identity(asker);
    k::Ingress::<k::Unclassified>::profile(
        k::Actor::Key { key: who },
        k::Subject::Principal { principal: who },
        k::AuthorityUse::Personal,
        op(),
        resource(),
    )
    .measured([(amount(), n)].into())
    .effect(id("command"), n.to_be_bytes().to_vec())
    .unwrap()
}

fn decided(b: &k::Basis, asker: &str, n: i64) -> k::DecisionRecord<k::Request> {
    k::inspect(b, &effect(asker, n), &k::Evidence::default())
}
fn decision(b: &k::Basis, asker: &str, n: i64) -> k::Decision {
    decided(b, asker, n).decision
}

/// Ana, Bo and Kim; the group agreed a cook's job keeping `set`, and seated Kim in it.
fn seated() -> (Group, String) {
    let mut g = Group::new(&["ana", "bo", "kim"]);
    let cook = g.carried(job(), 1100);
    let kims = g.carried(seat(&cook, "kim"), 1200);
    (g, kims)
}

#[test]
fn permitted_where_the_owner_offers_and_the_group_agreed_a_covering_term() {
    let (g, _) = seated();
    let b = basis(&offer(200), &g.record(), 2000, "kim-key");
    let r = decided(&b, "kim-key", 180);
    assert_eq!(r.decision, k::Decision::Permitted, "{r:#?}");
    // Both owners stood, and the group's approval names the pins of its job and seat acts.
    assert_eq!(r.owners.len(), 2);
    let trace = format!("{:?}", r.derivation);
    for (_, pin) in pins(&g.record()).iter().filter(|(a, _)| {
        g.acts
            .iter()
            .take(5)
            .any(|x| x.id.to_string() == **a && matches!(x.kind, ActKind::Assert { .. }))
    }) {
        let bytes = format!("{:?}", pin.as_bytes());
        assert!(
            trace.contains(&bytes[1..bytes.len() - 1]),
            "pin {pin} not in the trace"
        );
    }
    // Bo holds no seat: nothing the group agreed covers him.
    let b = basis(&offer(200), &g.record(), 2000, "bo-key");
    assert_eq!(decision(&b, "bo-key", 180), k::Decision::Refused);
}

#[test]
fn refused_once_the_group_withdraws_the_term() {
    let (mut g, kims) = seated();
    g.withdrawn(&kims, 2100);
    let record = g.record();
    assert_eq!(
        decision(
            &basis(&offer(200), &record, 2050, "kim-key"),
            "kim-key",
            180
        ),
        k::Decision::Permitted
    );
    let after = basis(&offer(200), &record, 2200, "kim-key");
    let r = decided(&after, "kim-key", 180);
    assert_eq!(r.decision, k::Decision::Refused, "{r:#?}");
    let group = r.owners.iter().find(|o| o.owner.as_str() == GROUP).unwrap();
    assert_eq!(
        group.decision,
        k::OwnerDecision::Refused(k::Reason::NoGrant)
    );
}

#[test]
fn refused_while_the_groups_state_is_undetermined() {
    let (g, _) = seated();
    let mut holed = g.record();
    holed.gaps.push(RecordGap::SequenceHole {
        actor: "bo-key".into(),
        from: 1,
        to: 1,
    });
    let b = basis(&offer(200), &holed, 2000, "kim-key");
    let r = decided(&b, "kim-key", 180);
    assert_ne!(r.decision, k::Decision::Permitted, "{r:#?}");
    assert_eq!(r.decision, k::Decision::Undetermined);
    let group = r.owners.iter().find(|o| o.owner.as_str() == GROUP).unwrap();
    assert!(
        matches!(group.decision, k::OwnerDecision::Undetermined(_)),
        "{group:?}"
    );
}

/// Swept: for the offer's most 200 and every group most (none, under, equal, over), an amount is let in exactly where
/// it is under both. Plant: the group's policy standing in for the lender's (a group widens an offer).
#[test]
fn a_group_term_never_widens_the_owners_offer() {
    for group_most in [None, Some(50), Some(200), Some(250)] {
        let (mut g, _) = seated();
        if let Some(m) = group_most {
            g.carried(most(m), 1300);
        }
        let b = basis(&offer(200), &g.record(), 2000, "kim-key");
        for n in (0..=300).step_by(5) {
            let under = n <= group_most.unwrap_or(i64::MAX).min(200);
            let d = decision(&b, "kim-key", n);
            assert_eq!(
                d == k::Decision::Permitted,
                under,
                "group most {group_most:?}, asked {n}: {d:?}"
            );
        }
    }
}

/// The seal is on classified operations, not on owner names: the lend's command passes `Basis::interpreted` with a
/// `group:` owner, and the same policy naming a native operation is refused, as before.
#[test]
fn the_seal_stands_and_is_not_on_this_path() {
    let (g, _) = seated();
    let record = g.record();
    let (state, _) = group::fold(&record, 2000, &Learned::default(), Caution::Light);
    let (mut p, facts) = group_layer(&state, &pins(&record), "kim-key");
    assert!(p.scope.operations.iter().all(|o| !o.is_classified()));
    let made = |p: k::Policy| {
        k::Basis::interpreted(
            id("canon-proof-spike-v1"),
            2000,
            vec![p],
            facts.clone(),
            vec![],
            k::Recheck::OnSourceChange,
        )
    };
    assert!(made(p.clone()).is_ok());
    p.scope.operations = [k::Operation::classified::<
        eudoxia_community::vocabulary::Native,
    >(eudoxia_community::vocabulary::Operation::AppendRecord)]
    .into();
    assert_eq!(made(p).unwrap_err(), k::Invalid::Policy);
}

// ---- Replay: what another computer needs beside the DecisionRecord ----

/// What the door keeps beside the kernel's record: the offer's bytes and the group's record up to the head it read.
#[derive(serde::Serialize, serde::Deserialize)]
struct Kept {
    decision: k::DecisionRecord<k::Request>,
    offer: Vec<u8>,
    record: Record,
    asker: String,
}

#[test]
fn another_computer_recomputes_the_verdict_from_records_alone() {
    let (mut g, kims) = seated();
    let at = 2000;
    let b = basis(&offer(200), &g.record(), at, "kim-key");
    let made = decided(&b, "kim-key", 180);
    assert_eq!(made.decision, k::Decision::Permitted);
    let kept = Kept {
        decision: made,
        offer: offer(200),
        record: g.record(),
        asker: "kim-key".into(),
    };
    let wire = serde_json::to_string(&kept).unwrap();
    // Elsewhere: only the bytes.
    let kept: Kept = serde_json::from_str(&wire).unwrap();
    let again = basis(&kept.offer, &kept.record, kept.decision.at, &kept.asker);
    assert_eq!(
        kept.decision
            .replay(&again, &k::Evidence::default())
            .unwrap()
            .decision,
        k::Decision::Permitted
    );
    // Another offer (the lender's file changed), or the record read past the head the door read, is another context.
    let other = basis(&offer(250), &kept.record, kept.decision.at, &kept.asker);
    assert_eq!(
        kept.decision
            .replay(&other, &k::Evidence::default())
            .unwrap_err(),
        k::ReplayError::ContextChanged
    );
    g.withdrawn(&kims, 2100);
    let later = basis(&kept.offer, &g.record(), kept.decision.at, &kept.asker);
    assert_eq!(
        kept.decision
            .replay(&later, &k::Evidence::default())
            .unwrap_err(),
        k::ReplayError::ContextChanged
    );
    // The refusal's record carries no pins and no offer: only the Basis fingerprint names them.
    let refused = decided(
        &basis(&offer(200), &g.record(), 2200, "kim-key"),
        "kim-key",
        180,
    );
    assert_eq!(refused.decision, k::Decision::Refused);
    assert!(refused.derivation.is_none());
}

/// The encoding obligation: two spellings of one choice are two acts a yes could be to, so only the one
/// `Setting::text` writes is the value; the other is words (group_spelling.rs sweeps it).
#[test]
fn a_second_spelling_of_one_setting_is_words() {
    let canonical = Setting {
        scope: None,
        value: most(150),
    }
    .text();
    let spaced = canonical.replacen("{", "{ ", 1);
    assert_ne!(canonical, spaced);
    assert!(matches!(Setting::read(&canonical), Some(Ok(_))));
    assert_eq!(Setting::read(&spaced), None);
    let a = act(json!({"op":"assert","text":canonical}), 1, "ana");
    let b = act(json!({"op":"assert","text":spaced}), 1, "ana");
    assert_ne!(a.id, b.id);
}

// ---- Cost ----

/// `n` agreed settings (each a proposal and two yeses), the last of them Kim's seat in the cook's job.
fn with_rules(n: usize) -> Group {
    let mut g = Group::new(&["ana", "bo", "kim"]);
    let cook = g.carried(job(), 1100);
    for i in 0..n.saturating_sub(2) {
        let t = 1200 + 10 * i as i64;
        let other = Value::Limit(Limit {
            thing: Some(ThingId(format!("ada-key/other-{i}"))),
            no_guests: true,
            ..Limit::default()
        });
        g.carried(other, t);
    }
    g.carried(seat(&cook, "kim"), 1200 + 10 * n as i64);
    g
}

fn median_us(runs: usize, mut f: impl FnMut()) -> f64 {
    let mut each: Vec<f64> = (0..runs)
        .map(|_| {
            let t = std::time::Instant::now();
            f();
            t.elapsed().as_secs_f64() * 1e6
        })
        .collect();
    each.sort_by(f64::total_cmp);
    each[runs / 2]
}

#[test]
#[ignore = "an instrument: run in release with --ignored --nocapture"]
fn cost_of_reading_and_composing() {
    use std::hint::black_box;
    for n in [20usize, 200, 2000] {
        let g = with_rules(n);
        let record = g.record();
        let at = 1_000_000;
        let runs = if n >= 2000 { 3 } else { 21 };
        // Cold: the group's record folded whole, then the request's Basis and judgment.
        let fold = median_us(runs, || {
            black_box(group::fold(
                &record,
                at,
                &Learned::default(),
                Caution::Light,
            ));
        });
        let (state, learned, folded) =
            group::fold_kept(&record, at, &Learned::default(), Caution::Light);
        let pinned = pins(&record);
        let pin_us = median_us(runs, || {
            black_box(pins(&record));
        });
        // Reused: an unchanged record read on from the kept fold, then the request's Basis and judgment.
        let mut kept = folded.clone();
        let advance = median_us(runs, || {
            black_box(group::advance(
                &mut kept,
                &record,
                (record.entries.len(), at + 1),
                &learned,
            ));
        });
        assert!(
            group::advance(
                &mut folded.clone(),
                &record,
                (record.entries.len(), at + 1),
                &learned
            )
            .is_some()
        );
        let compose = median_us(201, || {
            let (l, mut facts) = lender(&offer(200));
            let (gl, more) = group_layer(&state, &pinned, "kim-key");
            facts.extend(more);
            let b = k::Basis::interpreted(
                id("canon-proof-spike-v1"),
                at,
                vec![l, gl],
                facts,
                vec![],
                k::Recheck::OnSourceChange,
            )
            .unwrap();
            assert_eq!(decision(&b, "kim-key", 180), k::Decision::Permitted);
        });
        // The kernel's own canon bridge over the same acts: canon's institution reader, then the Basis.
        let arrangements = canon_institution::Arrangements {
            boundary: 999,
            effects: vec![],
            pending: vec![],
        };
        let bindings = vec![eudoxia::canon::Binding {
            owner: k::Owner::new(GROUP).unwrap(),
            scope: canon_core::Scope::new("house").unwrap(),
            authority: scope(None),
            carriers: Default::default(),
            obligations: Default::default(),
        }];
        let established = || {
            eudoxia::canon::establish(
                &g.acts,
                &arrangements,
                at,
                id("canon-proof-spike-v1"),
                bindings.clone(),
                &[],
                vec![],
            )
        };
        assert!(established().is_ok(), "{:?}", established().err());
        let establish = median_us(runs, || {
            let _ = black_box(established());
        });
        let log = canon_core::Log::from_acts(g.acts.clone());
        let interpret = median_us(runs, || {
            let _ = black_box(canon_institution::interpret(&log, &arrangements, at));
        });
        let adopted = median_us(runs, || {
            let _ = black_box(canon_institution::adopted(
                &g.acts,
                &[],
                &canon_core::Scope::new("house").unwrap(),
                at,
            ));
        });
        println!(
            "{{\"rules\": {n}, \"acts\": {}, \"fold_cold_us\": {fold:.0}, \"pins_us\": {pin_us:.0}, \"advance_unchanged_us\": {advance:.1}, \"basis_and_judge_us\": {compose:.1}, \"canon_establish_us\": {establish:.0}, \"canon_interpret_us\": {interpret:.0}, \"canon_adopted_us\": {adopted:.0}}}",
            g.acts.len()
        );
    }
}
