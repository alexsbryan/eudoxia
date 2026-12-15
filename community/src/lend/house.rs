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

#[cfg(feature = "canon")]
mod caution;
#[cfg(feature = "canon")]
mod decide;
#[cfg(feature = "canon")]
mod record;
#[cfg(feature = "canon")]
pub use caution::*;
#[cfg(feature = "canon")]
pub use decide::*;
#[cfg(feature = "canon")]
pub use record::*;

/// The annotation kind a house writes a lend's value as, beside its commitment.
pub const LEND_TERMS: &str = "svrngs.lend-terms/1";

/// One value a house wrote: every field a narrowing, each absent field the lender's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Terms {
    /// The commitment it was written with.
    pub about: String,
    /// The lend it sets, by name; none sets every lend lent to the house. Where it names a [`Thing`], only the name
    /// that thing was shown by when the value was written: never matched.
    #[serde(default)]
    pub lend: Option<String>,
    /// The shared thing it sets, by identity: that thing alone, under any name. Without one, `lend` sets by name every
    /// thing lent under it, as a value written by name always has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thing: Option<Thing>,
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
    /// Operations within the lend only a holder of this role may ask, and how someone comes to hold it: the
    /// procedure every appointment to it is made under, by this value's commitment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub office: Option<Office>,
    /// The most one asking of an operation within the lend may ask: a ceiling under the lender's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ceiling: Option<Ceiling>,
    /// A member appointed to a role, under the office (its commitment) in force when it was put.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appoint: Option<Appoint>,
    /// Roles one asker takes up all at once to ask an operation within the lend: a requirement beside whichever role
    /// keeps it, never a grant. Without one, any one role taken up that keeps the operation is enough.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub together: Option<Together>,
}

/// A shared thing by its stable identity: its owner's first key and the id its owner gave it when first lending it.
/// The same through a rename or a move to another of its owner's computers; a thing put in its place under the same
/// name has another id. Its name is only how it is shown.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thing {
    pub owner: String,
    pub id: String,
}

/// An operation within a lend asked only under every one of these roles, each taken up by the one asking: one person
/// holding them all is still one person.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Together {
    pub operation: String,
    pub roles: BTreeSet<String>,
}

/// A role a house keeps operations within a lend for: no holder means nobody may ask them, never everybody. Offices
/// written to grant alone ([`Grant::Alone`]) are alternatives: any one role taken up is enough. Those written
/// without, as every office was before, are one joint grant: all of them ([`Together`] says it of any roles).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Office {
    pub role: String,
    /// The operations, by the names their app declares, only a holder may ask.
    pub operations: BTreeSet<String>,
    pub takes_effect: TakesEffect,
    /// How a holder takes the role up to ask one of its operations: the house's one choice of friction. Absent,
    /// [`TakesUp::WithEachChange`].
    #[serde(default, skip_serializing_if = "TakesUp::is_default")]
    pub takes_up: TakesUp,
    /// Whether its role alone grants its operations, or together with every other office of the same kind keeping
    /// them. Absent, [`Grant::Joint`]: what an office written before alternatives always meant.
    #[serde(default, skip_serializing_if = "Grant::is_joint")]
    pub grant: Grant,
}

/// How an office's role grants the operations it keeps, beside other offices keeping the same ones.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Grant {
    /// Every joint office keeping an operation is required, each role taken up by the one asking: one grant of them
    /// all, as an office with no `grant` was always read, so an existing house's rights never change unasked.
    #[default]
    Joint,
    /// Any one role taken up that keeps the operation is enough (Core RBAC's CheckAccess), and an alternative to the
    /// joint offices' grant: what the House rules page writes now.
    Alone,
}

impl Grant {
    /// Whether it is [`Grant::Joint`], the meaning of an office written without one.
    pub fn is_joint(&self) -> bool {
        *self == Self::Joint
    }
}

/// How someone holding a role takes it up to ask an operation kept for it: friction is a house's opt-in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TakesUp {
    /// The change itself names the role it is made under ("as curator"): no separate step, and the appointment it
    /// stands on is the one the person holds the role by when it is asked, never one a session remembers.
    #[default]
    WithEachChange,
    /// Holding the role is enough: someone holding exactly one effective appointment to it takes it up without
    /// naming it. Naming it still works.
    Holding,
}

impl TakesUp {
    fn is_default(&self) -> bool {
        *self == Self::WithEachChange
    }
}

/// When an appointment to an office takes effect: the house's one choice of lifecycle (HOUSE_ACCESS_RIGOR, two
/// curator lifecycles).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TakesEffect {
    /// Once the house agrees it.
    OnDecision,
    /// Once, after the house agrees it, the person appointed accepts that exact appointment.
    OnAcceptance,
}

/// The most an operation may ask.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ceiling {
    pub operation: String,
    pub most: Amount,
}

/// An amount at an exact integer scale, never a float: `celsius` 260, not 260.0.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Amount {
    pub value: i64,
    pub unit: String,
}

/// A member, by first key, appointed to `role` under the office whose commitment is `under`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Appoint {
    pub role: String,
    pub member: String,
    pub under: String,
}

/// What a lender offers a group, and what the door enforces once narrowed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Offer {
    pub limit: Option<NonZeroU16>,
    /// None: a use runs as long as it is open.
    pub longest: Option<NonZeroU32>,
    pub guests: bool,
    pub guest_slots: u8,
    /// None: every member the lend reaches.
    pub members: Option<BTreeSet<String>>,
    /// The most the lender lets one ask of each operation within the lend it caps.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub operations: Vec<Ceiling>,
    /// The operations within the lend its app declares with no amount: each asked with none, never one, and no
    /// ceiling caps it. Any other is asked with an amount.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub no_amount: BTreeSet<String>,
}

/// A setting a house's value can narrow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Field {
    AtOnce,
    Longest,
    Guests,
    GuestSlots,
    Members,
}

/// The offer as enforced, and for each field a house narrowed, every value that holds it (an index into the values
/// given), sorted: each value whose own setting the field now meets, so the citation is the same in any order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Narrowed {
    pub offer: Offer,
    pub by: Vec<(Field, usize)>,
}

impl Terms {
    /// Whether this value sets the lend `name`, whose identity is `thing` where its surface knows it: by identity where
    /// the value names a thing, by name where it names only a lend, every lend where it names neither. None where it
    /// names a thing and the lend's identity isn't known: which thing it is can't be told.
    pub fn sets(&self, name: &str, thing: Option<&Thing>) -> Option<bool> {
        match (&self.thing, thing) {
            (Some(t), Some(q)) => Some(t == q),
            (Some(_), None) => None,
            (None, _) => Some(self.lend.as_deref().is_none_or(|l| l == name)),
        }
    }
}

/// The lender's `offer` for lend `name`, of identity `thing` where known, narrowed by every house value that sets it
/// ([`Terms::sets`]), and by one that can't be told not to: a narrowing never widens.
pub fn narrow(offer: &Offer, name: &str, thing: Option<&Thing>, values: &[Terms]) -> Narrowed {
    let applies: Vec<_> = (values.iter().enumerate())
        .filter(|(_, t)| t.sets(name, thing) != Some(false))
        .collect();
    let mut o = offer.clone();
    for (_, t) in &applies {
        if let Some(n) = t.at_once.filter(|n| o.limit.is_none_or(|l| *n < l)) {
            o.limit = Some(n);
        }
        if let Some(n) = t.longest.filter(|n| o.longest.is_none_or(|l| *n < l)) {
            o.longest = Some(n);
        }
        if t.guests == Some(false) {
            o.guests = false;
        }
        if let Some(n) = t.guest_slots.filter(|n| *n < o.guest_slots) {
            o.guest_slots = n;
        }
        if let Some(m) = &t.members {
            o.members = Some(match &o.members {
                Some(had) => had.intersection(m).cloned().collect(),
                None => m.clone(),
            });
        }
    }
    // A value holds a field when it alone narrows the lender's and the field is now at its setting: for members,
    // when it shuts out someone the lender let in, since everyone it shuts out stays out.
    let mut by = Vec::new();
    for (i, t) in applies {
        let held = [
            (
                Field::AtOnce,
                t.at_once
                    .is_some_and(|n| offer.limit.is_none_or(|l| n < l) && o.limit == Some(n)),
            ),
            (
                Field::Longest,
                t.longest
                    .is_some_and(|n| offer.longest.is_none_or(|l| n < l) && o.longest == Some(n)),
            ),
            (Field::Guests, t.guests == Some(false) && offer.guests),
            (
                Field::GuestSlots,
                t.guest_slots
                    .is_some_and(|n| n < offer.guest_slots && o.guest_slots == n),
            ),
            (
                Field::Members,
                (t.members.as_ref())
                    .is_some_and(|m| offer.members.as_ref().is_none_or(|had| !had.is_subset(m))),
            ),
        ];
        by.extend(held.into_iter().filter(|(_, h)| *h).map(|(f, _)| (f, i)));
    }
    by.sort();
    Narrowed { offer: o, by }
}

impl Offer {
    /// Whether `member` may open the lend as narrowed.
    pub fn opens(&self, member: &str) -> bool {
        self.members.as_ref().is_none_or(|m| m.contains(member))
    }
}
