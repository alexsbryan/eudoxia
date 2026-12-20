#![cfg(feature = "canon")]
//! A seat a group gave, ended by the group: canon's reader puts a withdrawal of someone else's seat to the room
//! without the standing it would end, and the basis follows.
mod common;
use canon_core::{Act, ActKind, Effect, Governs, Log, Pull, Ratify, Scope};
use canon_institution::Arrangements;
use common::canonical::{self as canon, Binding, Identity};
use common::*;
use eudoxia::*;

const ADA: &str = "human:stable-ada";
const BO: &str = "human:stable-bo";
const CLAIMANT: &str = "human:stable-claimant";

fn scope() -> Scope {
    Scope::new("house").unwrap()
}
fn seat(holder: &str, at: i64, actor: &str) -> Act {
    Act::new(
        ActKind::Grant {
            holder: holder.into(),
            scope: scope(),
            horizon: None,
            rationale: "explicit seat".into(),
        },
        at,
        actor,
    )
}
fn bindings() -> Vec<Binding> {
    policies()
        .into_iter()
        .map(|p| Binding {
            owner: p.owner,
            scope: Scope::new("house.library").unwrap(),
            terms: p.terms,
            obligations: p.obligations,
        })
        .collect()
}
fn identities() -> Vec<Identity> {
    [(ADA, 1), (BO, 5), (CLAIMANT, 6)]
        .map(|(actor, seed)| Identity {
            actor: actor.into(),
            key: principal(seed),
        })
        .into()
}
fn vote(about: &Act, actor: &str, at: i64) -> Act {
    Act::new(
        ActKind::Position {
            about: about.id.to_string(),
            citing: None,
            pull: Pull::Toward,
            because: "approve this exact withdrawal".into(),
        },
        at,
        actor,
    )
}

/// A seat the group gave, taken back by the group's own procedure: Ada and Bo, most of the house, end the claimant's
/// library seat over the claimant's no. Its holder's standing never decides it; Ada's word alone is half and waits.
#[test]
fn the_houses_majority_takes_back_a_seat_it_gave_over_its_holders_no() {
    let library = Scope::new("house.library").unwrap();
    let mut acts = vec![
        seat(ADA, 10, "human:founder"),
        seat(BO, 11, "human:founder"),
        Act::new(
            ActKind::Grant {
                holder: CLAIMANT.into(),
                scope: library.clone(),
                horizon: None,
                rationale: "the library's keeper".into(),
            },
            12,
            "human:founder",
        ),
        Act::new(
            ActKind::Ratification {
                text: "Most of the house decides".into(),
                rule: Ratify::Majority,
                scope: Some(scope()),
                governs: Some(Governs::All),
                personal: None,
            },
            13,
            ADA,
        ),
    ];
    let arrangements = Arrangements {
        boundary: 13,
        effects: (acts.iter())
            .map(|a| Effect {
                source: a.id.clone(),
                effective_at: a.ts_unix,
            })
            .collect(),
        pending: vec![],
    };
    let back = Act::new(
        ActKind::Withdraw {
            holder: CLAIMANT.into(),
            scope: library,
            rationale: "the house takes the library back".into(),
        },
        20,
        ADA,
    );
    let no = Act::new(
        ActKind::Position {
            about: back.id.to_string(),
            citing: None,
            pull: Pull::Against,
            because: "keep my seat".into(),
        },
        21,
        CLAIMANT,
    );
    acts.extend([back.clone(), no, vote(&back, BO, 23)]);
    let proof = Evidence::new(
        ["person", "lender"].map(|name| (owner(name), OwnerEvidence::Chain(chain(name, 6)))),
    )
    .unwrap();
    for (at, held) in [(22, true), (23, false), (30, false)] {
        let basis = canon::establish(
            &Log::from_acts(acts.clone()),
            &arrangements,
            at,
            id("canon-house-v1"),
            bindings(),
            &identities(),
        )
        .unwrap();
        let signs = (basis.owners().iter()).all(|o| o.issuers.contains(&principal(6)));
        assert_eq!(signs, held, "at {at}");
        let decision = [Decision::Refused, Decision::Permitted][usize::from(held)];
        assert_eq!(
            judge(&basis, &exercise(), &proof).decision,
            decision,
            "at {at}"
        );
    }
}
