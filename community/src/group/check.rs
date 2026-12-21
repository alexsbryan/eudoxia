// SPDX-License-Identifier: AGPL-3.0-or-later
//! A page's answer to a use: [`check`] projects the one walk ([`super::walk`]) in [`Reason`]'s order, so a page and
//! the door never answer a use otherwise, and [`layers`] says what it counts under. A check naming no lend reads every
//! setting in force as binding, as every check did before lends were stated; [`check_lend`] reads the lend's terms.
use super::walk::{self, Ctx, Given, Quantity, Request};
use super::{
    COMMANDS, Command, Decision, GroupLayer, GroupState, Layers, Offer, Reason, State, Use, Value,
    Who, Why,
    door::{Comes, Lend},
};
use alloc::{string::String, vec::Vec};
use serde::{Deserialize, Serialize};

/// The owner's layer and the group's for `offer`'s thing: every limit in force for it, met.
pub fn layers(state: &GroupState, offer: &Offer) -> Layers {
    layers_given(state, offer, &Given::Whole)
}

/// The owner's layer and the group's, of what binds: each limit's parts `given` binds, met, and each limit binding a
/// part, by act id.
fn layers_given(state: &GroupState, offer: &Offer, given: &Given) -> Layers {
    let mut other = Vec::new();
    let limits: Vec<_> = (state.views.iter())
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

/// The answer to `use_` of `offer`'s thing, by the group whose record `state` is, naming no lend: every setting it has
/// in force binds.
pub fn check(state: &GroupState, offer: &Offer, use_: &Use) -> Decision {
    judged(state, offer, None, use_)
}

/// The answer to `use_` of `lend`'s thing, by `group` (whose record `state` is), under the lend's terms: the group's
/// door and turns, what the lend gives it, and what the owner said yes to, as the door reads them.
pub fn check_lend(state: &GroupState, lend: &Lend, group: &str, use_: &Use) -> Decision {
    judged(state, &lend.offer, Some((lend, group)), use_)
}

fn judged(state: &GroupState, offer: &Offer, lend: Option<(&Lend, &str)>, use_: &Use) -> Decision {
    let comes = match use_.who {
        Who::Guest => Comes::Guest,
        _ => Comes::Member,
    };
    let given = match lend {
        None => Given::Whole,
        Some((l, g)) => Given::of_lend(state, l, g, comes),
    };
    let required = lend.is_some_and(|(l, g)| l.requires.contains(g));
    let permit = |witness| Decision::Permit {
        layers: layers_given(state, offer, &given),
        witness,
    };
    if use_.who == Who::Owner {
        return permit(Vec::new());
    }
    if let Some(reason) = walk::shut(state, &use_.thing, &given, required) {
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
    let each: Vec<Decision> = (state.views.iter())
        .map(|v| {
            let j = walk::judge(v, &c, &r);
            let (owner, ..) = walk::offered(offer, &r, None, j.least);
            walk::project(&owner, &j, offer)
        })
        .collect();
    match each.first() {
        None => Decision::Unknown {
            reason: Reason::Limit,
        },
        Some(d) if each.iter().all(|e| e == d) => match d {
            Decision::Permit { witness, .. } => permit(witness.clone()),
            d => d.clone(),
        },
        Some(_) => Decision::Unknown {
            reason: Reason::Unsure,
        },
    }
}

fn refused(reason: Reason) -> Decision {
    Decision::Refused {
        reason,
        instead: None,
    }
}

/// One command approval in the group's room, as the record holds it now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placed {
    pub act: String,
    pub command: Command,
    pub status: Status,
}

/// Where an approval in the room stands: one closed set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Approved,
    Waiting,
    /// Agreed once and withdrawn or replaced since, or turned down.
    Ended,
    /// The record's readings hold it differently.
    Unsure,
}

/// Each command approval placed in the group's room, by its lender: none if the room has no procedure of its own;
/// why not, where something the approvals may rest on can't be known.
pub fn room(state: &GroupState) -> Result<Option<Vec<Placed>>, Reason> {
    let shut = (state.unknown.iter())
        .filter(|u| u.commands || u.thing.is_none())
        .map(|u| u.reason)
        .min();
    if let Some(reason) = shut {
        return Err(reason);
    }
    let room = Some(COMMANDS);
    if !(state.procedures.iter()).any(|(s, _)| s.as_deref() == room) {
        return Ok(None);
    }
    let placed = state.proposals.iter().filter_map(|p| {
        let Value::Command(command) = &p.setting.as_ref()?.value else {
            return None;
        };
        let status = match p.state {
            State::Agreed => Status::Approved,
            State::Proposed => Status::Waiting,
            State::Unsure => Status::Unsure,
            State::NotInEffect(Why::Withdrawn | Why::Superseded | Why::Refused | Why::Lapsed) => {
                Status::Ended
            }
            // Never put before the room, or the same submission again: no approval of the room's.
            State::NotInEffect(
                Why::NoProcedure
                | Why::AlreadyProposed
                | Why::OutsideHouse
                | Why::NotHolder
                | Why::Harsher
                | Why::NoLadder
                | Why::NotMember
                | Why::BreachLater,
            )
            | State::Unfollowable => {
                return None;
            }
        };
        let (act, command) = (p.act.clone(), command.clone());
        Some(Placed {
            act,
            command,
            status,
        })
    });
    Ok(Some(placed.collect()))
}
