// SPDX-License-Identifier: AGPL-3.0-or-later
//! A page's answer to a use: [`check_facts`] projects the one walk ([`super::walk`]) in [`Reason`]'s order, so a page
//! and the door never answer a use otherwise, and [`layers_facts`] says what it counts under. A check naming no lend
//! reads every setting in force as binding, as every check did before lends were stated; [`check_lend_facts`] reads the
//! lend's terms.
use super::walk::{self, Answer, Ctx, Given, Quantity, Request};
use super::{
    Decision, GroupLayer, Layers, Offer, Reason, Use, Who,
    door::{Comes, Lend},
    facts::Facts,
};
use alloc::{string::String, vec::Vec};

/// The owner's layer and the group's for `offer`'s thing: every limit in force for it, met.
pub fn layers_facts(facts: &Facts, offer: &Offer) -> Layers {
    layers_given(facts, offer, &Given::Whole)
}

/// The owner's layer and the group's, of what binds: each limit's parts `given` binds, met, and each limit binding a
/// part, by act id.
fn layers_given(facts: &Facts, offer: &Offer, given: &Given) -> Layers {
    let mut other = Vec::new();
    let limits: Vec<_> = (facts.alternatives.iter())
        .flat_map(|v| v.limits(&offer.thing))
        .map(|(h, l)| (h.act.clone(), given.of(&h.act, l)))
        .filter(|(_, l)| {
            matches!(given, Given::Whole)
                || l.at_once.is_some()
                || l.no_guests
                || l.members.is_some()
                || !l.most.is_empty()
        })
        .collect();
    let group = GroupLayer::meet(limits.iter().map(|(_, l)| l), &mut other);
    let mut basis: Vec<String> = limits.into_iter().map(|(act, _)| act).collect();
    basis.sort();
    basis.dedup();
    Layers {
        owner: offer.clone(),
        group,
        basis,
    }
}

/// The answer to `use_` of `offer`'s thing, by the group whose record `facts` are, naming no lend: every setting it
/// has in force binds.
pub fn check_facts(facts: &Facts, offer: &Offer, use_: &Use) -> Decision {
    judged(facts, offer, None, use_)
}

/// The answer to `use_` of `lend`'s thing, by `group` (whose record `facts` are), under the lend's terms: the group's
/// door and turns, what the lend gives it, and what the owner said yes to, as the door reads them.
pub fn check_lend_facts(facts: &Facts, lend: &Lend, group: &str, use_: &Use) -> Decision {
    judged(facts, &lend.offer, Some((lend, group)), use_)
}

fn judged(facts: &Facts, offer: &Offer, lend: Option<(&Lend, &str)>, use_: &Use) -> Decision {
    let comes = match use_.who {
        Who::Guest => Comes::Guest,
        _ => Comes::Member,
    };
    let given = match lend {
        None => Given::Whole,
        Some((l, g)) => Given::of_lend(facts, l, g, comes),
    };
    let required = lend.is_some_and(|(l, g)| l.requires.contains(g));
    let permit = |witness, by| Decision::Permit {
        layers: layers_given(facts, offer, &given),
        witness,
        by,
    };
    if use_.who == Who::Owner {
        return permit(Vec::new(), Vec::new());
    }
    if let Some(reason) = walk::shut(facts, &use_.thing, &given, required) {
        return Decision::Unknown { reason };
    }
    if use_.thing != offer.thing {
        return refused(Reason::Malformed);
    }
    let asked = use_.op.as_ref();
    let r = Request {
        person: match &use_.who {
            Who::Member(k) => Some(k),
            _ => None,
        },
        comes,
        owner: false,
        jobs: &use_.jobs,
        op: asked.map(|a| a.op.as_str()),
        amount: asked.and_then(|a| {
            (a.amount.as_ref()).map(|m| Quantity {
                key: a.key.as_deref(),
                unit: &m.unit,
                value: m.value,
            })
        }),
    };
    let c = Ctx {
        thing: &use_.thing,
        offer,
        lend: lend.map(|(l, _)| l),
        group: lend.map_or("", |(_, g)| g),
        given: &given,
        required,
        using: None,
    };
    let judged: Vec<walk::Judged> = (facts.alternatives.iter())
        .map(|v| walk::judge(v, &c, &r))
        .collect();
    let each: Vec<Decision> = (judged.iter())
        .map(|j| {
            let (owner, ..) = walk::offered(offer, &r, None, j.least);
            walk::project(&owner, j, offer)
        })
        .collect();
    // Whether the group lets it in, and on what, is the door's answer, by the one function that gives it.
    let group = walk::agreed(&judged.iter().map(walk::answered).collect::<Vec<_>>());
    let unsure = Decision::Unknown {
        reason: Reason::Unsure,
    };
    match each.first() {
        None => Decision::Unknown {
            reason: Reason::Limit,
        },
        Some(_) if each.iter().all(|d| matches!(d, Decision::Permit { .. })) => match group {
            Answer::Yes { by, seats, .. } => permit(seats, by),
            Answer::Unknown { reason } => Decision::Unknown { reason },
            // A reading the door keeps out has a finding, so the page doesn't let it in there either.
            Answer::No { .. } => unsure,
        },
        // Kept out, or unknown, the same way in every reading: as the page says it, in Reason's order.
        Some(d) if each.iter().all(|e| e == d) => d.clone(),
        Some(_) => unsure,
    }
}

fn refused(reason: Reason) -> Decision {
    Decision::Refused {
        reason,
        instead: None,
    }
}
