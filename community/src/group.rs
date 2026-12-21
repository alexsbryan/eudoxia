// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a group agreed about the things lent to it, and the one answer every surface gives from it. The decided
//! [`Facts`] a group holds come from its institution ([`filings`]); [`walk_facts`] answers a request for every
//! authority a lend needs, with what permitted it or what is missing and who holds it; [`check_facts`] answers one
//! [`Use`] by the same walk, and [`layers_facts`] says the owner's and the group's layer for a thing. The door, the
//! Group rules page and an app call the same functions, natively or through the wasm build ([`facts_json`]).
//!
//! The engine holds no policy and counts no vote. Whether an act stands is the institution's, and arrives as a fact; a
//! job is what its value says, and the friction a group wants it writes as data ([`settings`]).
use alloc::{
    string::{String, ToString},
    vec::Vec,
};
use serde::{Deserialize, Serialize};

mod check;
pub mod door;
pub mod facts;
pub mod filings;
pub mod settings;
pub mod walk;
pub use check::{check_facts, check_lend_facts, layers_facts};
pub use facts::Facts;
pub use settings::*;
pub use walk::{Walk, walk_facts};

/// One setting proposal in a reading: its act, its value (none: unreadable, `thing` what can be read of it), and
/// where it stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    pub act: String,
    pub value: Option<Value>,
    pub thing: Option<ThingId>,
    pub standing: Standing,
    /// For a seat, its member's acceptance of it, by act id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    /// Agreed and in force.
    In,
    /// Agreed once, then withdrawn or replaced, or a seat whose member left (their return doesn't restore it).
    Ended,
    /// Never agreed (yet).
    Out,
    /// Put in a scope nobody in the house holds: canon may agree it (under the house's rule), it binds nothing here.
    Outside,
    /// Agreed, said, never enforced: a sanction while no ladder was in force (adopting one is the fix), or a seat on
    /// someone outside the house when it was put (who from outside comes in is the group's door question).
    Said,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unknown {
    pub thing: Option<ThingId>,
    pub reason: Reason,
    /// It shuts the group's command approvals alone, never a thing's settings.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    pub commands: bool,
}

/// One answer to a proposal: a yes, or a no with its reason, by first key, and whose computer wrote it for them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    pub act: String,
    pub by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
    pub agrees: bool,
    pub because: String,
    pub at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    Refused,
    Superseded,
    Withdrawn,
    /// Filed when its scope had no procedure in force: it never counts.
    NoProcedure,
    /// Its writer's same proposal, with the same predecessor, was still open: one submission, counted once.
    AlreadyProposed,
    /// Put in a scope nobody in the house holds when it was put: canon may hold it, it binds nothing here.
    OutsideHouse,
    /// Put by someone not holding its scope when they put it: words, as canon reads a change of procedure by them.
    NotHolder,
    /// A sanction harder or longer than the ladder in force allowed when it was agreed: it never comes into force.
    Harsher,
    /// A sanction agreed while no ladder was in force: said, never enforced.
    NoLadder,
    /// On someone not a member when it was put: a sanction (a guest's visit key, say) is words; a seat is said, never
    /// enforced, since who from outside comes in is the group's door question.
    NotMember,
    /// A sanction for a breach dated after it was put: nothing is sanctioned before it happens, so words.
    BreachLater,
    /// Past its own `until`.
    Lapsed,
}

/// The kind a member accepts a seat with, an entry of their own: `{"appointment": its id}`. Only theirs, made once the
/// group agreed that exact seat, counts; a vote, silence, or an acceptance of another never does.
pub const ACCEPTS: &str = "svrngs.accepts/1";

/// Who asks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Who {
    /// A member, by first key, as their surface verified.
    Member(String),
    Guest,
    /// The thing's owner: the group never narrows the owner's own use.
    Owner,
}

/// One request to use a thing: who, the jobs it is made under, and the operation asked, if any.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Use {
    pub who: Who,
    pub thing: ThingId,
    /// The whole active set, judged whole before any grant.
    #[serde(default)]
    pub jobs: Vec<Active>,
    #[serde(default)]
    pub op: Option<Asked>,
}

/// A job a request is made under: by name, or pinned to the exact seat (and acceptance) it was taken up by.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Active {
    pub job: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seat: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Asked {
    pub op: String,
    #[serde(default)]
    pub amount: Option<Amount>,
    /// The name of the amount's key, as an approval of the command states it: none, no keyed approval covers it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}

/// Why a use is refused, or can't be answered: one closed set, in the order judged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Malformed,
    /// The record could not be read as canon's.
    Unread,
    /// A part of the record known missing may hide an answer.
    Incomplete,
    /// The record's readings answer differently.
    Unsure,
    /// More readings than are judged.
    Limit,
    /// A setting in force for this thing can't be read; for commands, an entry of the group's rules can't be.
    Unreadable,
    Guests,
    Members,
    /// A sanction in force on this member for this thing.
    Sanctioned,
    /// The door's count: as many as a layer lets in already are.
    Full,
    /// A count a limit needs was not said: never read as none.
    Uncounted,
    NotActivated,
    StaleActivation,
    MixedRevisions,
    AwaitingAcceptance,
    Withdrawn,
    NobodyHolds,
    NotAppointed,
    OverGroup,
    OverOwner,
    Unsupported,
    /// Where a lend requires the group: no approval of the exact command, and no seat in a job keeping it.
    Unapproved,
}

/// A seat a permission stood on: its job revision, the seat, and the acceptance that started it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Seated {
    pub job: String,
    pub seat: String,
    pub accepted: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case")]
pub enum Decision {
    /// Let in under these layers (the door counts each), on every seat the request was made under, and where the lend
    /// requires the group, on these approvals, by act: each held in every reading of the record.
    Permit {
        layers: Layers,
        witness: Vec<Seated>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        by: Vec<String>,
    },
    Refused {
        reason: Reason,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        instead: Option<Amount>,
    },
    Unknown {
        reason: Reason,
    },
}

/// The JSON a surface sends: `{"layers": {facts, offer}}`, `{"check": {facts, offer, use}}`,
/// `{"check_lend": {facts, lend, group, use}}` or `{"walk": {lend, facts, sent}}` (`facts` by group there); `{"ok": …}`
/// back, or `{"error": …}` for anything not exactly one of them. The facts come from the group's institution.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum Call {
    Layers {
        facts: Facts,
        offer: Offer,
    },
    Check {
        facts: Facts,
        offer: Offer,
        #[serde(rename = "use")]
        use_: Use,
    },
    CheckLend {
        facts: Facts,
        lend: door::Lend,
        group: String,
        #[serde(rename = "use")]
        use_: Use,
    },
    Walk {
        lend: door::Lend,
        facts: alloc::collections::BTreeMap<String, Facts>,
        sent: door::Sent,
    },
}

/// [`layers_facts`], [`check_facts`], [`check_lend_facts`] or [`walk_facts`] over JSON.
pub fn facts_json(input: &str) -> String {
    let said = |e: serde_json::Error| {
        let e = e.to_string();
        String::from(e.split(" at line ").next().unwrap_or_default())
    };
    let out = serde_json::from_str::<Call>(input)
        .map_err(said)
        .map(|c| match c {
            Call::Layers { facts, offer } => serde_json::json!(layers_facts(&facts, &offer)),
            Call::Check { facts, offer, use_ } => {
                serde_json::json!(check_facts(&facts, &offer, &use_))
            }
            Call::CheckLend {
                facts,
                lend,
                group,
                use_,
            } => serde_json::json!(check_lend_facts(&facts, &lend, &group, &use_)),
            Call::Walk { lend, facts, sent } => serde_json::json!(walk_facts(&lend, &facts, &sent)),
        });
    match out {
        Ok(v) => serde_json::json!({ "ok": v }),
        Err(e) => serde_json::json!({ "error": e }),
    }
    .to_string()
}
