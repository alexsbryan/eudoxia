// SPDX-License-Identifier: AGPL-3.0-or-later
//! The door's one answer to a command sent to a lend: the lender's offer and each group on the lend's path are each an
//! independent required owner in one kernel [`k::Basis`], so the kernel's every-owner agreement is their intersection.
//! A group the lend requires starts from none and lets in what its approvals in force cover; a group that opted in to
//! narrowing starts from all. Either is then narrowed by its limits in force on the thing. Which groups are on the
//! path is the lend's own declaration, never the record's, and a group's undetermined answer is missing, never a yes.
//!
//! How many are using the thing is a fact the embedding counts and states with each command ([`Using`]); this judges
//! it against every `at_once` on the path. A count it leaves unsaid is unknown wherever a limit needs it, never none.
//!
//! Which of a group's limits its layer binds is the embedding's to say, per group, with each command ([`Binds`]):
//! this holds no view of whose say a limit is. A setting in force that its layer doesn't bind is said ([`Unbound`]),
//! never enforced, and a group whose binding is unsaid is unknown, never all or none. Jobs, seats and together the door
//! never enforces, so each in force on the thing is said, whatever the layer binds; so is a setting put outside the
//! house, which binds nothing here.
use super::{Command, Declared, GroupState, Limit, Offer, Reason, Standing, Step, ThingId, Value};
use alloc::{collections::BTreeMap, collections::BTreeSet, format, string::String, vec, vec::Vec};
use eudoxia as k;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// A lend as its lender declared it: whose, which resource, what it offers, and the groups on its path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lend {
    /// The lender's first key.
    pub lender: String,
    /// The resource, also the thing a group's limits name.
    pub resource: String,
    pub offer: Offer,
    /// Each group whose approval a command needs: none until it approves.
    pub requires: BTreeSet<String>,
    /// Each group that opted in to narrowing it: all it offers, less what its limits take away.
    pub narrows: BTreeSet<String>,
}

/// One exact command a person sends: who, by first key and by the key the door authenticated, whether as a member or
/// a guest, its verb, the amount its key states, if any, and how many are using the thing with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sent {
    pub person: String,
    pub principal: k::Principal,
    pub comes: Comes,
    pub verb: String,
    pub amount: Option<Stated>,
    pub using: Using,
    /// What each group's layer binds on this command, by group id.
    pub binds: BTreeMap<String, Binds>,
}

/// Each part a group's limit can set, as the door tells them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    AtOnce,
    NoGuests,
    Members,
    Most,
    /// A sanction on the sender: a lower most, or a pause.
    Sanction,
}

/// Which of a group's limits in force its layer binds: every part of these kinds, and every part of these limits, by
/// their acts. A limit that can't be read has no kind it can be told by, so it binds wherever any kind does.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binds {
    pub kinds: BTreeSet<Kind>,
    pub acts: BTreeSet<String>,
}

impl Binds {
    fn binds(&self, act: &str, kind: Option<Kind>) -> bool {
        self.acts.contains(act) || kind.map_or(!self.kinds.is_empty(), |k| self.kinds.contains(&k))
    }
    /// The parts of `l` (its act `act`) this binds; the rest left unset.
    fn of(&self, act: &str, l: &Limit) -> Limit {
        let b = |k| self.binds(act, Some(k));
        Limit {
            thing: l.thing.clone(),
            at_once: l.at_once.filter(|_| b(Kind::AtOnce)),
            no_guests: l.no_guests && b(Kind::NoGuests),
            members: l.members.clone().filter(|_| b(Kind::Members)),
            most: if b(Kind::Most) {
                l.most.clone()
            } else {
                BTreeMap::new()
            },
            until: l.until,
        }
    }
}

/// Each part of a setting the door tells apart: a limit's parts by [`Kind`], a limit that can't be read, and the
/// settings it never enforces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    AtOnce,
    NoGuests,
    Members,
    Most,
    Unreadable,
    Job,
    Seat,
    Together,
    /// A setting put in a scope nobody in the house holds: words here, whatever canon makes of them.
    OutsideHouse,
    /// A sanction's lower most or pause.
    Sanction,
    /// A sanction agreed with no ladder in force: said, never enforced.
    NoLadder,
}

impl From<Kind> for Part {
    fn from(k: Kind) -> Self {
        match k {
            Kind::AtOnce => Part::AtOnce,
            Kind::NoGuests => Part::NoGuests,
            Kind::Members => Part::Members,
            Kind::Most => Part::Most,
            Kind::Sanction => Part::Sanction,
        }
    }
}

/// A part of a setting a group has in force on the thing, in some reading of its record, that its layer doesn't bind
/// on this command: passed, said, never enforced here.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Unbound {
    pub group: String,
    pub act: String,
    pub part: Part,
}

/// Each part of a setting `state` has in force on `lend`'s thing that `binds` leaves unbound: a limit's parts it
/// doesn't bind, and every job, seat (by its job's thing) and together, which the door never enforces. An approval is
/// read wherever the group is required, and lets in nothing more where it only narrows, so it is never passed. A
/// setting put outside the house binds nothing here, so each on the thing is said as that.
fn unbound(state: &GroupState, lend: &Lend, group: &str, binds: &Binds) -> BTreeSet<Unbound> {
    let thing = ThingId(lend.resource.clone());
    let sets = |t: Option<&ThingId>| t.is_none_or(|t| *t == thing);
    let mut out = BTreeSet::new();
    for v in &state.views {
        // A seat sets its job's thing; a job this reading doesn't hold names none, so every thing.
        let job = |id: &str| {
            (v.settings.iter())
                .find(|h| h.act == id)
                .and_then(|h| h.thing.as_ref())
        };
        let held = (v.settings.iter()).filter(|h| {
            matches!(
                h.standing,
                Standing::In | Standing::Outside | Standing::Said
            )
        });
        for h in held {
            let at = match &h.value {
                Some(Value::Seat(s)) => job(&s.job),
                _ => h.thing.as_ref(),
            };
            if !sets(at) {
                continue;
            }
            let parts: Vec<(Part, bool)> = match &h.value {
                _ if h.standing == Standing::Outside => vec![(Part::OutsideHouse, false)],
                _ if h.standing == Standing::Said => vec![(Part::NoLadder, false)],
                None => vec![(Part::Unreadable, binds.binds(&h.act, None))],
                Some(Value::Limit(l)) => [
                    (l.at_once.is_some(), Kind::AtOnce),
                    (l.no_guests, Kind::NoGuests),
                    (l.members.is_some(), Kind::Members),
                    (!l.most.is_empty(), Kind::Most),
                ]
                .into_iter()
                .filter(|(set, _)| *set)
                .map(|(_, k)| (k.into(), binds.binds(&h.act, Some(k))))
                .collect(),
                Some(Value::Job(_)) => vec![(Part::Job, false)],
                Some(Value::Seat(_)) => vec![(Part::Seat, false)],
                Some(Value::Together(_)) => vec![(Part::Together, false)],
                Some(Value::Sanction(s)) if s.step != Step::Word => {
                    vec![(Part::Sanction, binds.binds(&h.act, Some(Kind::Sanction)))]
                }
                Some(
                    Value::Command(_) | Value::Sanction(_) | Value::Repair(_) | Value::Ladder(_),
                ) => {
                    vec![]
                }
            };
            for (part, _) in parts.into_iter().filter(|(_, bound)| !bound) {
                out.insert(Unbound {
                    group: group.into(),
                    act: h.act.clone(),
                    part,
                });
            }
        }
    }
    out
}

/// How the door let the sender in: as a member of the group the lend reaches, or as a guest, by their visit's key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Comes {
    Member,
    Guest,
}

/// How many people would be using the thing with this command, as the embedding counts its own open uses: everyone it
/// is lent to, for the lender's `at_once`, and each group's own people, by group id, for that group's.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Using {
    pub everyone: Option<u32>,
    pub ours: BTreeMap<String, u32>,
}

/// The kernel's key for the lender's count: no command's key is it, since theirs is always `name/unit`.
const OCCUPANCY: &str = "occupancy";

/// An amount a command's key states: its name, unit and value, never converted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stated {
    pub name: String,
    pub unit: String,
    pub value: i64,
}

/// A group's answer to one command: let in (up to `most`, if it narrows the amount), not and why, or why it can't be
/// known.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum Answer {
    /// Let in, on these approvals (none for a group that only narrows), up to `most` of the amount.
    Yes {
        by: Vec<String>,
        most: Option<i64>,
    },
    /// Kept out, by each of these, in any reading: never empty.
    No {
        why: BTreeSet<Refused>,
    },
    Unknown {
        reason: Reason,
    },
}

/// What keeps a command out of a group: no approval in force covers it where the lend requires one, or a part of a
/// setting in force, by its act, that the layer binds.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "refused", rename_all = "snake_case")]
pub enum Refused {
    Unapproved,
    Setting { act: String, part: Part },
}

/// Whether approval `c` covers `sent` on `lend`, as svrngs's door judged it: the lend's lender, resource and verb, the
/// key's name and unit with its amount in range (or neither keyed), the person among those named.
fn covers(c: &Command, lend: &Lend, sent: &Sent) -> bool {
    let key = match (&c.key, &sent.amount) {
        (None, None) => true,
        (Some(k), Some(s)) => {
            k.name == s.name && k.unit == s.unit && (k.min..=k.max).contains(&s.value)
        }
        _ => false,
    };
    c.v == 1
        && c.lender == lend.lender
        && c.resource == lend.resource
        && c.verb == sent.verb
        && key
        && c.people.contains(&sent.person)
}

/// One reading's answer: the approvals in force covering `sent` (when `required`), then each part of each limit in
/// force on the thing that `binds` binds, each judged alone, so every one that refuses is said; a refusal comes before
/// a count unsaid. A bound in-force setting for the thing that can't be read refuses, as [`super::check`] does.
fn one(
    v: &super::View,
    lend: &Lend,
    sent: &Sent,
    (group, binds): (&str, &Binds),
    required: bool,
) -> Answer {
    let thing = ThingId(lend.resource.clone());
    let sets = |t: Option<&ThingId>| t.is_none_or(|t| *t == thing);
    let held = (v.settings.iter()).filter(|h| h.standing == Standing::In);
    let mut why = BTreeSet::new();
    let refused = |act: &str, part| Refused::Setting {
        act: act.into(),
        part,
    };
    for h in held.clone() {
        if h.value.is_none() && sets(h.thing.as_ref()) && binds.binds(&h.act, None) {
            why.insert(refused(&h.act, Part::Unreadable));
        }
    }
    let mut by: Vec<String> = (held.clone())
        .filter_map(|h| match &h.value {
            Some(Value::Command(c)) if covers(c, lend, sent) => Some(h.act.clone()),
            _ => None,
        })
        .collect();
    if required && by.is_empty() {
        why.insert(Refused::Unapproved);
    }
    // A sanction in force on the sender for the thing: a pause keeps them out, a lower most as a limit's most does.
    let sanctions = held.clone().filter_map(|h| match &h.value {
        Some(Value::Sanction(s)) if s.thing == thing && s.person == sent.person => {
            Some((&h.act, &s.step))
        }
        _ => None,
    });
    let mut most = None::<i64>;
    for (act, step) in sanctions.filter(|(act, _)| binds.binds(act, Some(Kind::Sanction))) {
        match step {
            Step::Word => {}
            Step::Pause { .. } => {
                why.insert(refused(act, Part::Sanction));
            }
            Step::Lower { most: m, .. } => match (m.get(&sent.verb), &sent.amount) {
                (None, _) => {}
                (Some(m), Some(s)) if m.unit == s.unit && s.value <= m.value => {
                    most = Some(most.map_or(m.value, |had| had.min(m.value)));
                }
                (Some(_), _) => {
                    why.insert(refused(act, Part::Sanction));
                }
            },
        }
    }
    let limits = held.filter_map(|h| match &h.value {
        Some(Value::Limit(l)) if sets(l.thing.as_ref()) => Some((&h.act, binds.of(&h.act, l))),
        _ => None,
    });
    let mut uncounted = false;
    for (act, l) in limits {
        if l.members
            .as_ref()
            .is_some_and(|m| !m.contains(&sent.person))
        {
            why.insert(refused(act, Part::Members));
        }
        if l.no_guests && sent.comes == Comes::Guest {
            why.insert(refused(act, Part::NoGuests));
        }
        // A most the command states no amount in, another unit's, or less than it asks, refuses; the kernel holds the
        // least of the rest as its ceiling, so both read alike.
        match (l.most.get(&sent.verb), &sent.amount) {
            (None, _) => {}
            (Some(m), Some(s)) if m.unit == s.unit && s.value <= m.value => {
                most = Some(most.map_or(m.value, |had| had.min(m.value)));
            }
            (Some(_), _) => {
                why.insert(refused(act, Part::Most));
            }
        }
        // The group's own people at once, with this use: a count the embedding left unsaid is unknown, never none.
        if let Some(n) = l.at_once {
            match sent.using.ours.get(group) {
                None => uncounted = true,
                Some(&c) if c > u32::from(n.get()) => {
                    why.insert(refused(act, Part::AtOnce));
                }
                Some(_) => {}
            }
        }
    }
    if !why.is_empty() {
        return Answer::No { why };
    }
    if uncounted {
        return Answer::Unknown {
            reason: Reason::Uncounted,
        };
    }
    by.sort();
    Answer::Yes { by, most }
}

/// `state`'s answer to `sent` on `lend`: what every reading of its record answers, unknown where they differ, where
/// something it rests on can't be known, or where what its layer binds was not said.
pub fn answer(state: &GroupState, lend: &Lend, sent: &Sent, group: &str, required: bool) -> Answer {
    let Some(binds) = sent.binds.get(group) else {
        return Answer::Unknown {
            reason: Reason::Unbound,
        };
    };
    let thing = ThingId(lend.resource.clone());
    let shut = (state.unknown.iter())
        .filter(|u| (required && u.commands) || u.thing.as_ref().is_none_or(|t| *t == thing))
        .map(|u| u.reason)
        .min();
    if let Some(reason) = shut {
        return Answer::Unknown { reason };
    }
    let each: Vec<Answer> = (state.views.iter())
        .map(|v| one(v, lend, sent, (group, binds), required))
        .collect();
    let Some(first) = each.first() else {
        return Answer::Unknown {
            reason: Reason::Limit,
        };
    };
    // Readings that all let this command in, all keep it out, or all can't count it answer alike, whichever terms each
    // rests on; one keeping it out where another can't count it is unsure.
    let kind = |a: &Answer| core::mem::discriminant(a);
    if each.iter().any(|a| kind(a) != kind(first)) {
        return Answer::Unknown {
            reason: Reason::Unsure,
        };
    }
    match first {
        Answer::Yes { .. } => {
            let most = (each.iter())
                .filter_map(|a| match a {
                    Answer::Yes { most, .. } => *most,
                    _ => None,
                })
                .min();
            let mut by: Vec<String> = (each.iter())
                .flat_map(|a| match a {
                    Answer::Yes { by, .. } => by.clone(),
                    _ => Vec::new(),
                })
                .collect();
            by.sort();
            by.dedup();
            Answer::Yes { by, most }
        }
        // Kept out in every reading: by whatever kept it out in any.
        Answer::No { .. } => {
            let why = (each.iter())
                .flat_map(|a| match a {
                    Answer::No { why } => why.clone(),
                    _ => BTreeSet::new(),
                })
                .collect();
            Answer::No { why }
        }
        a => a.clone(),
    }
}

/// What the door builds from a lend, the groups' states and a command: the Basis, the effect it judges, each group's
/// answer on the path, by id, and each limit part in force that a group's layer doesn't bind.
pub struct Door {
    pub basis: k::Basis,
    pub effect: k::Effect<(), k::Request>,
    pub answers: BTreeMap<String, Answer>,
    pub unbound: BTreeSet<Unbound>,
}

/// Why the door can't build its question: a name the kernel can't hold, or a Basis it refuses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unbuilt {
    Name(String),
    Kernel(k::Invalid),
}

fn id(s: &str) -> Result<k::Id, Unbuilt> {
    k::Id::new(s).map_err(|_| Unbuilt::Name(s.into()))
}

fn source(namespace: &str, algorithm: &str, digest: &[u8]) -> Result<k::SourceRef, Unbuilt> {
    Ok(k::SourceRef {
        namespace: id(namespace)?,
        algorithm: id(algorithm)?,
        digest: digest.to_vec(),
    })
}

/// The door's Basis and effect for `sent` on `lend` at `at`: the lender's offer, then each group on the lend's path,
/// by `states` (a group with no state here is missing, never a yes).
pub fn door(
    lend: &Lend,
    states: &BTreeMap<String, GroupState>,
    sent: &Sent,
    at: i64,
) -> Result<Door, Unbuilt> {
    let op = k::Operation::new(&sent.verb).map_err(|_| Unbuilt::Name(sent.verb.clone()))?;
    let resource =
        k::Resource::new(&lend.resource).map_err(|_| Unbuilt::Name(lend.resource.clone()))?;
    // The ceiling's key: its name and unit fix what it counts, and the kernel never scales.
    let amount = (sent.amount.as_ref())
        .map(|s| id(&format!("{}/{}", s.name, s.unit)))
        .transpose()?;
    let scope = |person, most: Option<i64>| {
        let mut bounds = k::Bounds::new();
        if let (Some(key), Some(m)) = (&amount, most) {
            bounds.insert(key.clone(), m);
        }
        k::Scope {
            person,
            application: None,
            coverage: k::Coverage::Exact(resource.clone()),
            operations: [op.clone()].into(),
            interval: k::Interval::new(0, i64::MAX).expect("an interval"),
            redelegations: 0,
            bounds,
        }
    };
    let fact = |source: &k::SourceRef, state| k::Fact {
        source: source.clone(),
        state,
    };
    // The lender's set: anyone its lend reaches may send the verb it offers, in its declared unit, up to its most.
    let offer = serde_json::to_vec(&lend.offer).expect("an offer serializes");
    let src = source("lender", "sha256-offer", &Sha256::digest(&offer))?;
    let (offered, most) = match (lend.offer.ops.get(&sent.verb), &sent.amount) {
        (_, _) if sent.comes == Comes::Guest && !lend.offer.guests => {
            (k::FactState::Refused(k::Reason::NoGrant), None)
        }
        (Some(Declared::Amount { unit, most }), Some(s)) if *unit == s.unit => {
            (k::FactState::Established, *most)
        }
        (Some(Declared::NoAmount), None) => (k::FactState::Established, None),
        _ => (k::FactState::Refused(k::Reason::NoGrant), None),
    };
    let lender = k::Owner::new("lender").map_err(|_| Unbuilt::Name("lender".into()))?;
    let occupancy = id(OCCUPANCY)?;
    let mut offering = scope(None, most);
    // The lender's people at once, a kernel ceiling on the count stated: unstated, the kernel finds it missing.
    if let Some(n) = lend.offer.at_once {
        offering
            .bounds
            .insert(occupancy.clone(), i64::from(n.get()));
    }
    let mut policies = vec![k::Policy::standing(lender, src.clone(), offering, None)];
    let mut facts = vec![fact(&src, offered)];
    let mut answers = BTreeMap::new();
    let mut passed = BTreeSet::new();
    for group in lend.requires.iter().chain(&lend.narrows) {
        if answers.contains_key(group) {
            continue;
        }
        let required = lend.requires.contains(group);
        if let (Some(state), Some(binds)) = (states.get(group), sent.binds.get(group)) {
            passed.extend(unbound(state, lend, group, binds));
        }
        let answer = match states.get(group) {
            Some(state) => answer(state, lend, sent, group, required),
            None => Answer::Unknown {
                reason: Reason::Incomplete,
            },
        };
        let name = format!("group:{group}");
        // No record held is a source of its own: the kernel takes no empty digest.
        let evidence = states
            .get(group)
            .map_or(&b"no record held"[..], |s| s.evidence.as_bytes());
        let src = source(&name, "group-evidence", evidence)?;
        let (state, most) = match &answer {
            Answer::Yes { most, .. } => (k::FactState::Established, *most),
            Answer::No { .. } => (k::FactState::Refused(k::Reason::NoGrant), None),
            Answer::Unknown { .. } => (k::FactState::Missing, None),
        };
        let owner = k::Owner::new(&name).map_err(|_| Unbuilt::Name(name.clone()))?;
        let person = Some(sent.principal);
        policies.push(k::Policy::standing(
            owner,
            src.clone(),
            scope(person, most),
            None,
        ));
        facts.push(fact(&src, state));
        answers.insert(group.clone(), answer);
    }
    let recheck = (states.values().filter_map(|s| s.recheck).min())
        .map_or(k::Recheck::OnSourceChange, k::Recheck::Before);
    let profile = id("eudoxia-group-door-v1")?;
    let basis = k::Basis::interpreted(profile, at, policies, facts, vec![], recheck)
        .map_err(Unbuilt::Kernel)?;
    let mut measured: BTreeMap<k::Id, i64> = (amount.into_iter())
        .zip(sent.amount.iter().map(|s| s.value))
        .collect();
    if let Some(n) = sent.using.everyone {
        measured.insert(occupancy, i64::from(n));
    }
    let effect = k::Ingress::<k::Unclassified>::profile(
        k::Actor::Key {
            key: sent.principal,
        },
        k::Subject::Principal {
            principal: sent.principal,
        },
        k::AuthorityUse::Personal,
        op,
        resource,
    )
    .measured(measured)
    .effect(id("command")?, Vec::new())
    .map_err(Unbuilt::Kernel)?;
    Ok(Door {
        basis,
        effect,
        answers,
        unbound: passed,
    })
}
