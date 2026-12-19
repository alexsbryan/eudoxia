// SPDX-License-Identifier: AGPL-3.0-or-later
//! A door decision kept so that another computer recomputes it: the kernel's [`k::DecisionRecord`] beside what it
//! can't carry (the lend as declared, its offer's bytes with it, the command as sent with its counts, for each group
//! the digest of the exact record bytes the door folded, with the reader's memory and caution it folded them under, and
//! each group's answer, so why a group refused replays too).
//! [`replay`] needs only a [`Kept`] and the record bytes it pins, so a refusal and an undetermined answer replay as a
//! permit does, and a record appended to since gives no verdict at all, never another one.
use super::{
    Caution, GroupState, Learned, Record,
    door::{self, Answer, Lend, Sent, Unbound, Unbuilt},
    fold,
};
use alloc::{
    collections::{BTreeMap, BTreeSet},
    string::String,
    vec::Vec,
};
use eudoxia as k;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// What the door read of one group's record: the SHA-256 of the exact bytes it folded (the head it read), and the
/// memory and caution it folded them under.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Read {
    pub sha256: String,
    pub learned: Learned,
    pub caution: Caution,
}

/// One door decision as kept: its inputs and the kernel's record of it. Evidence of a past judgment, never a permit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Kept {
    pub lend: Lend,
    pub sent: Sent,
    pub at: i64,
    /// Each group whose record the door held, by id; a group on the lend's path not here was missing, as it is again.
    pub read: BTreeMap<String, Read>,
    /// Each group's answer on the lend's path, by id: what let it in, or what kept it out.
    pub answers: BTreeMap<String, Answer>,
    pub decision: k::DecisionRecord<k::Request>,
}

/// A door decision as made: kept, with each setting part in force a group's layer doesn't bind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decided {
    pub kept: Kept,
    pub unbound: BTreeSet<Unbound>,
}

/// Why a kept decision gives no verdict: bytes it pins not given or not the ones pinned, unreadable, a question the door
/// can't build, the kernel finding another context or judgment than the one kept, or a group answering otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unreplayed {
    NotGiven(String),
    NotPinned(String),
    Unreadable(String),
    Unbuilt(Unbuilt),
    Kernel(k::ReplayError),
    Answered(String),
}

/// The hex SHA-256 of `bytes`: how a [`Read`] pins a record.
pub fn pin(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| alloc::format!("{b:02x}"))
        .collect()
}

/// Each group's state from `bytes` as `read` pins them, folded at `at`.
fn states(
    read: &BTreeMap<String, Read>,
    bytes: &BTreeMap<String, Vec<u8>>,
    at: i64,
) -> Result<BTreeMap<String, GroupState>, Unreplayed> {
    let mut out = BTreeMap::new();
    for (group, r) in read {
        let given = bytes
            .get(group)
            .ok_or_else(|| Unreplayed::NotGiven(group.clone()))?;
        // The head read: other bytes, a later append's included, are another record, never replayed as this one.
        if pin(given) != r.sha256 {
            return Err(Unreplayed::NotPinned(group.clone()));
        }
        let record: Record =
            serde_json::from_slice(given).map_err(|_| Unreplayed::Unreadable(group.clone()))?;
        out.insert(group.clone(), fold(&record, at, &r.learned, r.caution).0);
    }
    Ok(out)
}

/// The door's decision for `sent` on `lend` at `at`, each group's record by its exact bytes, folded under its reader's
/// memory and caution, kept whole: the one path, [`door::door`] judged by the kernel.
pub fn decide(
    lend: &Lend,
    records: &BTreeMap<String, (Vec<u8>, Learned, Caution)>,
    sent: &Sent,
    at: i64,
) -> Result<Decided, Unreplayed> {
    let read: BTreeMap<String, Read> = (records.iter())
        .map(|(g, (bytes, learned, caution))| {
            let r = Read {
                sha256: pin(bytes),
                learned: learned.clone(),
                caution: *caution,
            };
            (g.clone(), r)
        })
        .collect();
    let bytes = (records.iter())
        .map(|(g, (b, ..))| (g.clone(), b.clone()))
        .collect();
    let d = door::door(lend, &states(&read, &bytes, at)?, sent, at).map_err(Unreplayed::Unbuilt)?;
    let decision = k::inspect(&d.basis, &d.effect, &k::Evidence::default());
    let kept = Kept {
        lend: lend.clone(),
        sent: sent.clone(),
        at,
        read,
        answers: d.answers,
        decision,
    };
    Ok(Decided {
        kept,
        unbound: d.unbound,
    })
}

/// `kept`'s verdict recomputed from it and the record bytes it pins, by group: the kernel's own replay of the same
/// Basis and effect, which must give the judgment kept, whatever it was.
pub fn replay(kept: &Kept, bytes: &BTreeMap<String, Vec<u8>>) -> Result<k::Decision, Unreplayed> {
    let states = states(&kept.read, bytes, kept.at)?;
    let d = door::door(&kept.lend, &states, &kept.sent, kept.at).map_err(Unreplayed::Unbuilt)?;
    // The command kept is the one judged: an exercise recorded for another command is another context.
    if d.effect.fingerprint() != kept.decision.exercise_fingerprint {
        return Err(Unreplayed::Kernel(k::ReplayError::ContextChanged));
    }
    let replayed = (kept.decision)
        .replay(&d.basis, &k::Evidence::default())
        .map_err(Unreplayed::Kernel)?;
    // The kernel holds a group's yes or no, not why: a reason kept is checked here, so none replays that wasn't given.
    let otherwise = (d.answers.keys().chain(kept.answers.keys()))
        .find(|g| d.answers.get(*g) != kept.answers.get(*g));
    if let Some(group) = otherwise {
        return Err(Unreplayed::Answered(group.clone()));
    }
    Ok(replayed.decision)
}
