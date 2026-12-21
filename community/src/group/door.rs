// SPDX-License-Identifier: AGPL-3.0-or-later
//! The door's one answer to a command sent to a lend: the lender's offer and each group on the lend's path are each an
//! independent required owner in one kernel [`k::Basis`], so the kernel's every-owner agreement is their intersection.
//! Each owner's answer is the one walk's ([`walk`]): a group the lend requires starts from none and lets in what an
//! approval or a seat in a job keeping the verb covers; a group the lend reaches starts from all. Either is then
//! narrowed by what it decides. Which groups are on the path, and which questions each decides beyond its door and its
//! turns ([`Gives`]), is the lend's own declaration, never the record's, and a group's undetermined answer is missing,
//! never a yes.
//!
//! How many are using the thing is a fact the embedding counts and states with each command ([`Using`]); this judges
//! it against every `at_once` on the path. A count it leaves unsaid is unknown wherever a limit needs it, never none.
pub use super::walk::{
    Answer, Because, Bound, Decides, Gives, Holder, Kind, Missing, Offered, Part, Question,
    Refused, Unbound, Unenforced, Walk, answer_facts, decides, walk_facts,
};
#[cfg(feature = "canon")]
pub use super::walk::{answer, walk};
use super::{Active, Declared, Offer, facts::Facts};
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
    /// What the lend gives each group to decide beyond its door and its turns, by group id: none, nothing more.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub gives: BTreeMap<String, Gives>,
}

/// One exact command a person sends: who, by first key and by the key the door authenticated, whether as a member or
/// a guest, its verb, the amount its key states, if any, how many are using the thing with it, and the jobs it is made
/// under.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sent {
    pub person: String,
    pub principal: k::Principal,
    pub comes: Comes,
    pub verb: String,
    pub amount: Option<Stated>,
    pub using: Using,
    /// The whole active set, judged whole before any job grants.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub jobs: Vec<Active>,
}

/// How the door let the sender in: as a member of the group the lend reaches, or as a guest, by their visit's key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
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

/// What the door builds from a lend, the groups' states and a command: the Basis, the effect it judges, and the walk
/// it was built from (each answer on the path, what is missing and who holds it, and what is said, never enforced).
pub struct Door {
    pub basis: k::Basis,
    pub effect: k::Effect<(), k::Request>,
    pub walk: Walk,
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
/// by `states` (a group with no facts here is missing, never a yes).
pub fn door_facts(
    lend: &Lend,
    states: &BTreeMap<String, Facts>,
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
    let walk = walk_facts(lend, states, sent);
    // The lender's set: anyone its lend reaches may send the verb it offers, in its declared unit, up to its most; the
    // walk says whether it reaches this command, and the kernel holds its most and its count as ceilings.
    let offer = serde_json::to_vec(&lend.offer).expect("an offer serializes");
    let src = source("lender", "sha256-offer", &Sha256::digest(&offer))?;
    let reaches = |w: &Refused| {
        !matches!(
            w,
            Refused::Offer {
                part: Offered::Guests | Offered::Action
            }
        )
    };
    let (offered, most) = match (&walk.owner, lend.offer.ops.get(&sent.verb)) {
        (Answer::No { why }, _) if !why.iter().all(reaches) => {
            (k::FactState::Refused(k::Reason::NoGrant), None)
        }
        (_, Some(Declared::Amount { most, .. })) => (k::FactState::Established, *most),
        _ => (k::FactState::Established, None),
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
    let mut done = BTreeSet::new();
    for group in lend.requires.iter().chain(&lend.narrows) {
        if !done.insert(group) {
            continue;
        }
        let name = format!("group:{group}");
        // No record held is a source of its own: the kernel takes no empty digest.
        let evidence = states
            .get(group)
            .map_or(&b"no record held"[..], |s| s.evidence.as_bytes());
        let src = source(&name, "group-evidence", evidence)?;
        let (state, most) = match walk.groups.get(group) {
            Some(Answer::Yes { most, .. }) => (k::FactState::Established, *most),
            Some(Answer::No { .. }) => (k::FactState::Refused(k::Reason::NoGrant), None),
            Some(Answer::Unknown { .. }) | None => (k::FactState::Missing, None),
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
        walk,
    })
}

/// [`door_facts`] on the facts each group's state holds.
#[cfg(feature = "canon")]
pub fn door(
    lend: &Lend,
    states: &BTreeMap<String, super::GroupState>,
    sent: &Sent,
    at: i64,
) -> Result<Door, Unbuilt> {
    let facts = (states.iter())
        .map(|(g, s)| (g.clone(), Facts::of(s)))
        .collect();
    door_facts(lend, &facts, sent, at)
}
