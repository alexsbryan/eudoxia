//! How fast the lock decides, measured at the calls a door makes. Ignored by
//! default; run in release:
//!
//!     cargo test --release --all-features --test speed -- --ignored --nocapture
//!
//! `judge` is the per-request cost: a basis already established, one
//! exercise, signed evidence from two owners (each a two-grant chain, so four
//! Ed25519 verifications). `establish` is the per-record-change cost: canon's
//! reader over a record of n acts, then the basis built from it.
mod common;
use canon_core::{Act, ActKind, Effect, Governs, Log, Ratify, Scope};
use canon_institution::Arrangements;
use common::canonical::{self as canon, Binding, Identity};
use common::*;
use eudoxia::*;
use std::time::{Duration, Instant};

fn scope() -> Scope {
    Scope::new("house").unwrap()
}

/// A house's record of `n` acts: two seats, a joint ratification rule, then
/// `n - 3` further grants, in a part of the house the bindings do not cover.
fn record(n: usize) -> (Vec<Act>, Arrangements) {
    let seat = |holder: &str, at: i64| {
        let grant = ActKind::Grant {
            holder: holder.into(),
            scope: scope(),
            horizon: None,
            rationale: "seat".into(),
        };
        Act::new(grant, at, "human:founder")
    };
    let mut acts = vec![seat("human:stable-ada", 10), seat("human:stable-bo", 11)];
    let rule = Ratify::Joint {
        holders: vec!["human:stable-ada".into(), "human:stable-bo".into()],
    };
    let text = "Both owners approve authority changes".into();
    let ratify = ActKind::Ratification {
        text,
        rule,
        scope: Some(scope()),
        governs: Some(Governs::All),
        personal: None,
    };
    acts.push(Act::new(ratify, 12, "human:stable-ada"));
    // Members of a part of the house the bindings do not cover: folded by the reader, needing no identity here.
    let garden = Scope::new("house.garden").unwrap();
    for i in 3..n {
        let rationale = "garden seat".into();
        let grant = ActKind::Grant {
            holder: format!("human:member-{i}"),
            scope: garden.clone(),
            horizon: None,
            rationale,
        };
        acts.push(Act::new(grant, 13, "human:stable-ada"));
    }
    let boundary = 13;
    let effects = acts
        .iter()
        .map(|a| Effect {
            source: a.id.clone(),
            effective_at: a.ts_unix,
        })
        .collect();
    (
        acts,
        Arrangements {
            boundary,
            effects,
            pending: vec![],
        },
    )
}

fn bindings() -> Vec<Binding> {
    let bind = |p: OwnerPolicy| Binding {
        owner: p.owner,
        scope: Scope::new("house.library").unwrap(),
        terms: p.terms,
        obligations: p.obligations,
    };
    policies().into_iter().map(bind).collect()
}

fn identities() -> Vec<Identity> {
    let who = |actor: &str, seed| Identity {
        actor: actor.into(),
        key: principal(seed),
    };
    vec![who("human:stable-ada", 1), who("human:stable-bo", 5)]
}

fn basis(n: usize) -> Basis {
    let (acts, arrangements) = record(n);
    let at = 30;
    canon::establish(
        &Log::from_acts(acts),
        &arrangements,
        at,
        id("canon-house-v1"),
        bindings(),
        &identities(),
    )
    .unwrap()
}

/// p50, p99 and the slowest of `runs` timings of `f`, after `runs / 10` warm-up calls.
fn timed(runs: usize, mut f: impl FnMut()) -> (Duration, Duration, Duration) {
    (0..runs / 10).for_each(|_| f());
    let mut took: Vec<Duration> = (0..runs)
        .map(|_| {
            let start = Instant::now();
            f();
            start.elapsed()
        })
        .collect();
    took.sort();
    (took[runs / 2], took[runs * 99 / 100], took[runs - 1])
}

#[test]
#[ignore = "a measurement, run in release with --ignored --nocapture"]
fn judge_per_request() {
    let (basis, exercise, evidence) = (basis(3), exercise(), evidence());
    assert_eq!(
        judge(&basis, &exercise, &evidence).decision,
        Decision::Permitted
    );
    let (p50, p99, max) = timed(20_000, || {
        std::hint::black_box(judge(&basis, &exercise, &evidence));
    });
    println!("judge, permitted, 2 owners x 2-grant chains: p50 {p50:?}  p99 {p99:?}  max {max:?}");
    let refused = Exercise {
        operation: operation("delete"),
        ..exercise.clone()
    };
    assert_ne!(
        judge(&basis, &refused, &evidence).decision,
        Decision::Permitted
    );
    let (p50, p99, max) = timed(20_000, || {
        std::hint::black_box(judge(&basis, &refused, &evidence));
    });
    println!("judge, refused (operation not granted):       p50 {p50:?}  p99 {p99:?}  max {max:?}");
}

#[test]
#[ignore = "a measurement, run in release with --ignored --nocapture"]
fn establish_per_record_change() {
    for n in [100, 1_000, 10_000, 100_000] {
        let (acts, arrangements) = record(n);
        let at = 30;
        let (log, ids) = (Log::from_acts(acts), identities());
        let runs = if n >= 10_000 { 5 } else { 50 };
        let (p50, _, max) = timed(runs, || {
            let built = canon::establish(
                &log,
                &arrangements,
                at,
                id("canon-house-v1"),
                bindings(),
                &ids,
            );
            std::hint::black_box(built.unwrap());
        });
        println!(
            "establish over {n:>7} acts (read by interpret, basis made, bindings included): p50 {p50:?}  max {max:?}"
        );
    }
}

#[test]
#[ignore = "a measurement, run in release with --ignored --nocapture"]
fn where_establish_spends_it() {
    for n in [1_000, 2_000, 4_000, 8_000] {
        let (acts, arrangements) = record(n);
        let (p50_log, _, _) = timed(5, || {
            std::hint::black_box(Log::from_acts(acts.clone()));
        });
        let log = Log::from_acts(acts.clone());
        let (p50_read, _, _) = timed(5, || {
            std::hint::black_box(canon_institution::interpret(&log, &arrangements, 30).unwrap());
        });
        let ids = identities();
        let (p50_all, _, _) = timed(5, || {
            let built = canon::establish(
                &log,
                &arrangements,
                30,
                id("canon-house-v1"),
                bindings(),
                &ids,
            );
            std::hint::black_box(built.unwrap());
        });
        println!(
            "split {n:>5} acts: Log::from_acts {p50_log:?} | interpret {p50_read:?} | establish {p50_all:?}"
        );
    }
}

#[test]
#[ignore = "a measurement, run in release with --ignored --nocapture"]
fn where_interpret_spends_it() {
    for n in [2_000, 4_000, 8_000] {
        let (acts, arrangements) = record(n);
        let log = Log::from_acts(acts.clone());
        let (verify, _, _) = timed(5, || {
            std::hint::black_box(canon_core::sign::verify(log.acts()));
        });
        let (project, _, _) = timed(5, || {
            std::hint::black_box(
                canon_core::Projection::from_effects(&log, &arrangements.effects, 30).unwrap(),
            );
        });
        println!(
            "inside interpret, {n:>5} acts: sign::verify {verify:?} | Projection::from_effects {project:?}"
        );
    }
}
