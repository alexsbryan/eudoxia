// SPDX-License-Identifier: AGPL-3.0-or-later
//! The one answer to a use: [`check`], judged in [`Reason`]'s order, and the layers it counts under ([`layers`]).
use super::{
    Active, Amount, Decision, Declared, GroupLayer, GroupState, Held, Job, Layers, Lets, Limit,
    Offer, Reason, Seated, Standing, ThingId, Use, Value, View, Who,
};
use alloc::{string::String, vec::Vec};

/// Whether a value for `of` (none: every thing) sets `thing`.
fn sets(of: Option<&ThingId>, thing: &ThingId) -> bool {
    of.is_none_or(|t| t == thing)
}

impl View {
    fn held(&self) -> impl Iterator<Item = (&Held, &Value)> {
        (self.settings.iter()).filter_map(|h| Some((h, h.value.as_ref()?)))
    }
    fn limits<'a>(&'a self, thing: &'a ThingId) -> impl Iterator<Item = (&'a Held, &'a Limit)> {
        self.held().filter_map(move |(h, v)| match v {
            Value::Limit(l) if h.standing == Standing::In && sets(l.thing.as_ref(), thing) => {
                Some((h, l))
            }
            _ => None,
        })
    }
    fn jobs<'a>(&'a self, thing: &'a ThingId) -> impl Iterator<Item = (&'a Held, &'a Job)> {
        self.held().filter_map(move |(h, v)| match v {
            Value::Job(j) if sets(j.thing.as_ref(), thing) => Some((h, j)),
            _ => None,
        })
    }
    /// Each seat to job revision `job`, as `standing`.
    fn seats<'a>(
        &'a self,
        job: &'a str,
        standing: Standing,
    ) -> impl Iterator<Item = (&'a Held, &'a str)> {
        self.held().filter_map(move |(h, v)| match v {
            Value::Seat(s) if s.job == job && h.standing == standing => {
                Some((h, s.member.as_str()))
            }
            _ => None,
        })
    }
}

/// The owner's layer and the group's for `offer`'s thing: every limit in force for it, met.
pub fn layers(state: &GroupState, offer: &Offer) -> Layers {
    let mut other = Vec::new();
    let limits: Vec<_> = state
        .views
        .iter()
        .flat_map(|v| v.limits(&offer.thing))
        .collect();
    let group = GroupLayer::meet(limits.iter().map(|(_, l)| *l), &mut other);
    let mut basis: Vec<String> = limits.iter().map(|(h, _)| h.act.clone()).collect();
    basis.sort();
    basis.dedup();
    Layers {
        owner: offer.clone(),
        group,
        basis,
    }
}

/// The answer to `use_` of `offer`'s thing, by the group whose record `state` is.
pub fn check(state: &GroupState, offer: &Offer, use_: &Use) -> Decision {
    let permit = |witness| Decision::Permit {
        layers: layers(state, offer),
        witness,
    };
    if use_.who == Who::Owner {
        return permit(Vec::new());
    }
    let shut = (state.unknown.iter())
        .filter(|u| sets(u.thing.as_ref(), &use_.thing))
        .map(|u| u.reason)
        .min();
    if let Some(reason) = shut {
        return Decision::Unknown { reason };
    }
    if use_.thing != offer.thing {
        return refused(Reason::Malformed);
    }
    let each: Vec<Decision> = state.views.iter().map(|v| decide(v, offer, use_)).collect();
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

/// `use_` judged on one reading.
fn decide(v: &View, offer: &Offer, use_: &Use) -> Decision {
    let thing = &use_.thing;
    let unreadable =
        |h: &Held| h.value.is_none() && h.standing == Standing::In && sets(h.thing.as_ref(), thing);
    if v.settings.iter().any(unreadable) {
        return refused(Reason::Unreadable);
    }
    let mut other = Vec::new();
    let group = GroupLayer::meet(v.limits(thing).map(|(_, l)| l), &mut other);
    match &use_.who {
        Who::Guest if !offer.guests || group.no_guests => return refused(Reason::Guests),
        Who::Member(k) if group.members.as_ref().is_some_and(|m| !m.contains(k)) => {
            return refused(Reason::Members);
        }
        _ => {}
    }
    let Some(asked) = &use_.op else {
        return Decision::Permit {
            layers: layers_of(offer, group),
            witness: Vec::new(),
        };
    };
    let op = asked.op.as_str();
    // The owner's layer, innermost: a guest, or a member not named, where the owner lets only those named.
    let lets = offer.lets.get(op);
    if let Some(Lets::Only(only)) = lets
        && !matches!(&use_.who, Who::Member(k) if only.contains(k))
    {
        return refused(Reason::OwnerOnly);
    }
    let keeping: Vec<(&Held, &Job)> = v
        .jobs(thing)
        .filter(|(h, j)| h.standing == Standing::In && j.may.contains(op))
        .collect();
    if keeping.is_empty() && lets.is_none() {
        return Decision::Unknown {
            reason: Reason::Unsupported,
        };
    }
    // Exactly as the app declares it: an amount in its unit, or none for one declared without.
    let unit = match (offer.ops.get(op), &asked.amount) {
        (Some(Declared::Amount { unit, .. }), Some(a)) if a.unit == *unit => Some(unit),
        (Some(Declared::NoAmount), None) => None,
        _ => return refused(Reason::Malformed),
    };
    let most = group.most.get(op);
    if other.iter().any(|o| o == op) || most.is_some_and(|m| unit != Some(&m.unit)) {
        return refused(Reason::Unreadable);
    }
    if use_
        .jobs
        .iter()
        .any(|a| a.seat.is_none() && a.accepted.is_some())
    {
        return refused(Reason::Malformed);
    }
    // The owner lets them and no job keeps it, nor is any named: the owner's grant alone, its amounts still bound.
    let witness = if keeping.is_empty() && use_.jobs.is_empty() {
        Vec::new()
    } else {
        match held(v, use_, op, &keeping) {
            Ok(w) => w,
            Err(reason) => return refused(reason),
        }
    };
    let owner = match offer.ops.get(op) {
        Some(Declared::Amount { most, .. }) => *most,
        _ => None,
    };
    let group_most = most.map(|m| m.value);
    if let (Some(a), Some(m)) = (&asked.amount, owner.into_iter().chain(group_most).min())
        && a.value > m
    {
        let why = match (group_most, owner) {
            (Some(g), Some(o)) if g < o => Reason::OverGroup,
            (Some(_), None) => Reason::OverGroup,
            _ => Reason::OverOwner,
        };
        let instead = Some(Amount {
            value: m,
            unit: a.unit.clone(),
        });
        return Decision::Refused {
            reason: why,
            instead,
        };
    }
    Decision::Permit {
        layers: layers_of(offer, group),
        witness,
    }
}

/// The seats `use_` stands on to ask `op`, kept by the jobs `keeping`: its active set judged whole, then any one job
/// keeping it (with every job a `together` names beside it); or the nearest reason it can't.
fn held(v: &View, use_: &Use, op: &str, keeping: &[(&Held, &Job)]) -> Result<Vec<Seated>, Reason> {
    let thing = &use_.thing;
    let Who::Member(k) = &use_.who else {
        return Err(Reason::NotAppointed);
    };
    let jobs: Vec<(&Held, &Job)> = v
        .jobs(thing)
        .filter(|(h, _)| h.standing == Standing::In)
        .collect();
    // The active set, whole, before any grant: each job named is one this member holds now.
    let mut witness = Vec::new();
    for a in &use_.jobs {
        let each: Vec<Result<Vec<Seated>, Reason>> = (jobs.iter())
            .filter(|(_, j)| j.name == a.job)
            .map(|j| standing(v, *j, k, Some(a)))
            .collect();
        match each.iter().find_map(|r| r.as_ref().ok()) {
            Some(s) => witness.extend(s.iter().cloned()),
            None => {
                let why: Vec<Reason> = each.iter().filter_map(|r| r.clone().err()).collect();
                return Err(if why.is_empty() {
                    Reason::NotAppointed
                } else {
                    nearest(&why)
                });
            }
        }
    }
    // Any one job keeping it grants it, taken up; a job named in a `together` only with every job it names.
    let named = |j: &Job| use_.jobs.iter().find(|a| a.job == j.name);
    let took = |j: (&Held, &Job)| standing(v, j, k, named(j.1));
    let mut why = Vec::new();
    let mut granted = false;
    for &(h, j) in keeping {
        let alone = took((h, j));
        let together = v.held().filter_map(|(t, x)| match x {
            Value::Together(x)
                if t.standing == Standing::In && x.op == op && sets(x.thing.as_ref(), thing) =>
            {
                Some(x)
            }
            _ => None,
        });
        let with: Vec<&String> = together
            .filter(|x| x.jobs.contains(&j.name))
            .flat_map(|x| &x.jobs)
            .collect();
        let mut all = alloc::vec![alone];
        for name in with.into_iter().filter(|n| **n != j.name) {
            let each: Vec<_> = jobs
                .iter()
                .filter(|(_, x)| x.name == *name)
                .map(|x| took(*x))
                .collect();
            all.push(match each.iter().find(|r| r.is_ok()) {
                Some(ok) => ok.clone(),
                None => Err(nearest(
                    &each
                        .iter()
                        .filter_map(|r| r.clone().err())
                        .collect::<Vec<_>>(),
                )),
            });
        }
        match all.iter().find_map(|r| r.clone().err()) {
            Some(r) => why.push(r),
            None => {
                granted = true;
                witness.extend(all.into_iter().flatten().flatten());
            }
        }
    }
    if !granted && !keeping.is_empty() {
        return Err(nearest(&why));
    }
    witness.sort();
    witness.dedup();
    Ok(witness)
}

fn layers_of(offer: &Offer, group: GroupLayer) -> Layers {
    Layers {
        owner: offer.clone(),
        group,
        basis: Vec::new(),
    }
}

/// The nearest to letting them in, in [`Reason`]'s order; nobody holding only where nobody holds any.
fn nearest(why: &[Reason]) -> Reason {
    let held = why.iter().filter(|r| **r != Reason::NobodyHolds).min();
    held.copied().unwrap_or(Reason::NobodyHolds)
}

/// Whether member `k` holds job revision `(h, j)`, taken up as `named` (or not named): the seat it stands on, or why
/// not.
fn standing(
    v: &View,
    (h, j): (&Held, &Job),
    k: &str,
    named: Option<&Active>,
) -> Result<Vec<Seated>, Reason> {
    let seated = |s: &Held| Seated {
        job: h.act.clone(),
        seat: s.act.clone(),
        accepted: s.accepted.clone(),
    };
    let starts = |s: &Held| j.starts == super::Starts::OnDecision || s.accepted.is_some();
    let mine: Vec<&Held> = v
        .seats(&h.act, Standing::In)
        .filter(|(_, m)| *m == k)
        .map(|(s, _)| s)
        .collect();
    let held: Vec<&Held> = mine.iter().copied().filter(|s| starts(s)).collect();
    // Held is enough where the job says so and one seat holds it: a stale pin then still stands on that seat.
    let implied = j.takes == super::Takes::Held && held.len() == 1;
    if !held.is_empty() {
        return match named {
            Some(a) if a.seat.is_some() => (held.iter())
                .find(|s| a.seat.as_ref() == Some(&s.act) && a.accepted == s.accepted)
                .map(|s| alloc::vec![seated(s)])
                .or_else(|| implied.then(|| alloc::vec![seated(held[0])]))
                .ok_or(Reason::StaleActivation),
            Some(_) => Ok(held.iter().map(|s| seated(s)).collect()),
            None if implied => Ok(alloc::vec![seated(held[0])]),
            None => Err(Reason::NotActivated),
        };
    }
    if !mine.is_empty() {
        return Err(Reason::AwaitingAcceptance);
    }
    // A seat of theirs, to a revision of this job no longer in force, or once agreed and since taken away.
    let revision = |job: &str| {
        v.held().any(|(x, val)| {
            x.act == job && matches!(val, Value::Job(o) if o.name == j.name && o.thing == j.thing)
        })
    };
    let theirs = |standing| {
        v.held().any(|(s, val)| matches!(val, Value::Seat(x) if s.standing == standing && x.member == k && x.job != h.act && revision(&x.job)))
    };
    let stale = |job: &str| {
        v.held()
            .any(|(x, _)| x.act == job && x.standing != Standing::In)
    };
    let mixed = v.held().any(|(s, val)| matches!(val, Value::Seat(x) if s.standing == Standing::In && x.member == k && revision(&x.job) && stale(&x.job)));
    if mixed {
        return Err(Reason::MixedRevisions);
    }
    let ended = v.held().any(|(s, val)| matches!(val, Value::Seat(x) if s.standing == Standing::Ended && x.member == k && (x.job == h.act || revision(&x.job))));
    if ended || theirs(Standing::Ended) {
        return Err(Reason::Withdrawn);
    }
    if !v.seats(&h.act, Standing::In).any(|(s, _)| starts(s)) {
        return Err(Reason::NobodyHolds);
    }
    Err(Reason::NotAppointed)
}
