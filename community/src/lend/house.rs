// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a house's rules set for a lend: values its record holds in force
//! (`eudoxia::canon::values`, kind [`LEND_TERMS`]) that narrow its lender's
//! offer, never widen it. The lender provides; the group may only take less
//! of what was provided (Ostrom's split of provision from appropriation).
//! The carrier parses each value with [`Terms`]' own shape: a field this
//! build does not know refuses the whole value, never a guess at it.
use alloc::{collections::BTreeSet, string::String, vec::Vec};
use core::num::{NonZeroU16, NonZeroU32};
use serde::{Deserialize, Serialize};

/// The annotation kind a house writes a lend's value as, beside its commitment.
pub const LEND_TERMS: &str = "svrngs.lend-terms/1";

/// One value a house wrote: every field a narrowing, each absent field the lender's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Terms {
    /// The commitment it was written with.
    pub about: String,
    /// The lend it sets, by name; none sets every lend lent to the house.
    #[serde(default)]
    pub lend: Option<String>,
    /// At most this many at once.
    #[serde(default)]
    pub at_once: Option<NonZeroU16>,
    /// The longest a single use runs, in seconds.
    #[serde(default)]
    pub longest: Option<NonZeroU32>,
    /// Whether a guest may open it.
    #[serde(default)]
    pub guests: Option<bool>,
    /// Guests at once on the lender's computer.
    #[serde(default)]
    pub guest_slots: Option<u8>,
    /// Only these members may open it, by their stable id in the group.
    #[serde(default)]
    pub members: Option<BTreeSet<String>>,
}

/// What a lender offers a group, and what the door enforces once narrowed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub limit: Option<NonZeroU16>,
    /// None: a use runs as long as it is open.
    pub longest: Option<NonZeroU32>,
    pub guests: bool,
    pub guest_slots: u8,
    /// None: every member the lend reaches.
    pub members: Option<BTreeSet<String>>,
}

/// A setting a house's value can narrow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Field {
    AtOnce,
    Longest,
    Guests,
    GuestSlots,
    Members,
}

/// The offer as enforced, and for each field a house narrowed, the value that holds it (an index into the values given).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Narrowed {
    pub offer: Offer,
    pub by: Vec<(Field, usize)>,
}

/// The lender's `offer` for lend `name`, narrowed by every house value that names it or no lend.
pub fn narrow(offer: &Offer, name: &str, values: &[Terms]) -> Narrowed {
    let mut out = Narrowed {
        offer: offer.clone(),
        by: Vec::new(),
    };
    let mut set = |field, index, narrower: bool| {
        if narrower {
            out.by.retain(|(f, _)| *f != field);
            out.by.push((field, index));
        }
        narrower
    };
    for (i, t) in values
        .iter()
        .enumerate()
        .filter(|(_, t)| t.lend.as_deref().is_none_or(|l| l == name))
    {
        let o = &mut out.offer;
        if let Some(n) = t
            .at_once
            .filter(|n| set(Field::AtOnce, i, o.limit.is_none_or(|l| *n < l)))
        {
            o.limit = Some(n);
        }
        if let Some(n) = t
            .longest
            .filter(|n| set(Field::Longest, i, o.longest.is_none_or(|l| *n < l)))
        {
            o.longest = Some(n);
        }
        if t.guests == Some(false) && set(Field::Guests, i, o.guests) {
            o.guests = false;
        }
        if let Some(n) = t
            .guest_slots
            .filter(|n| set(Field::GuestSlots, i, *n < o.guest_slots))
        {
            o.guest_slots = n;
        }
        if let Some(m) = &t.members {
            let kept: BTreeSet<String> = match &o.members {
                Some(had) => had.intersection(m).cloned().collect(),
                None => m.clone(),
            };
            if set(Field::Members, i, o.members.as_ref() != Some(&kept)) {
                o.members = Some(kept);
            }
        }
    }
    out.by.sort();
    out
}

impl Offer {
    /// Whether `member` may open the lend as narrowed.
    pub fn opens(&self, member: &str) -> bool {
        self.members.as_ref().is_none_or(|m| m.contains(member))
    }
}
