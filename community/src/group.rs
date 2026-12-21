// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a group agreed about the things lent to it, and the one answer every surface gives from it. [`fold`] reads a
//! group's record once into a [`GroupState`] (and what to remember next, [`Learned`]); [`walk`] answers a request for
//! every authority a lend needs, with what permitted it or what is missing and who holds it; [`check`] answers one
//! [`Use`] by the same walk, and [`layers`] says the owner's and the group's layer for a thing. The door, the Group
//! rules page and an app call the same functions, natively or through the wasm build, over the JSON wrappers here.
//!
//! The engine holds no policy. A setting is decided by the procedure the group adopted for the setting's own scope
//! (canon's), a job is what its value says, and the friction a group wants it writes as data ([`settings`]).
#[cfg(feature = "canon")]
use alloc::string::ToString;
use alloc::{boxed::Box, string::String, vec::Vec};
use serde::{Deserialize, Serialize};

mod check;
pub mod door;
pub mod facts;
pub mod filings;
#[cfg(feature = "canon")]
mod fold;
#[cfg(feature = "canon")]
mod record;
#[cfg(feature = "canon")]
pub mod replay;
pub mod settings;
pub mod walk;
#[cfg(feature = "canon")]
pub use check::{Placed, Status, check, check_lend, layers, room};
pub use check::{check_facts, check_lend_facts, layers_facts};
pub use facts::Facts;
#[cfg(feature = "canon")]
pub use fold::{Caution, Folded, Learned, advance, fold, fold_kept, fold_slice, handed};
#[cfg(feature = "canon")]
pub use record::*;
pub use settings::*;
#[cfg(feature = "canon")]
pub use walk::walk;
pub use walk::{Walk, walk_facts};

/// A group's record read at one moment: everything [`check`] and a page need, and nothing about any one request.
#[cfg(feature = "canon")]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupState {
    /// The evidence it was read from, as one digest: equal digests, equal states (at the same moment).
    pub evidence: String,
    pub at: i64,
    /// The next moment the same evidence can read otherwise: an act dated ahead, a wait ending, a value's own end, the
    /// second after a term of a place or a room.
    pub recheck: Option<i64>,
    /// Each scope's procedure in force now (none: the group's main one).
    pub procedures: Vec<(Option<String>, Procedure)>,
    pub proposals: Vec<Proposal>,
    /// The settings as each reading of the record holds them: one, unless an older entry could name either of two
    /// acts; none when there are more readings than are judged.
    pub views: Vec<View>,
    /// What can't be known, and what it shuts: a thing, or (none) every thing.
    pub unknown: Vec<Unknown>,
    pub whose: Whose,
    /// Each House rules entry and correction as the fold took it, in the record's order: counted, set aside before
    /// canon and why, taken as words that bind nothing and why, or as the record reader read it. None from a slice.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub entries: Vec<EntryRead>,
}

/// Every setting a reading holds, in or out of force, and who it says holds each room inside the house.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct View {
    pub settings: Vec<Held>,
    /// Each grant and withdrawal of a room inside the house that canon admitted, in the order they took effect.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rooms: Vec<RoomChange>,
}

/// A grant or withdrawal of a room inside the house that canon admitted: its act, the room, whom (a person by key),
/// and from when.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct RoomChange {
    pub act: String,
    pub room: String,
    pub holder: String,
    pub change: Change,
    pub from: i64,
    /// Where a grant says so, when its term ends: the holder holds the room until then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<i64>,
    /// For a grant turned down, who turned it down and why, as a proposal's refusal says it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<Refusal>,
    /// For one still waiting, who could still stop it under its procedure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stops: Option<Stops>,
}

/// Who could stop something waiting under its procedure, both ways: the nos canon would refuse it on now, and the nos
/// after which it can no longer pass whatever the rest say. A procedure may refuse only on more nos than it takes to
/// leave something unable to pass, so the two can differ. Each none where no nos alone would.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stops {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<Nos>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cannot_pass: Option<Nos>,
}

/// How many more nos, each with a reason, and whose no can be one of them: those who decide it, by first key.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nos {
    pub nos: u32,
    pub from: Vec<String>,
}

/// Whether a room is given, taken back, no longer held because its holder left the house, or a grant turned down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    Given,
    TakenBack,
    /// Its holder left the house: canon ends their rooms with their place in it.
    Left,
    /// The grant was turned down: it never held.
    TurnedDown,
    /// Put to the room that decides it, still waiting: not yet given or taken back.
    Asked,
}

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

/// One proposal as the record holds it now: a setting, a removal of one, a rule in prose, or a change of how the group
/// decides ([`Adopts`]). Each is decided by canon, waits on whom it names, and carries every answer canon counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Proposal {
    pub act: String,
    pub by: Option<String>,
    /// Whose computer wrote it, by first key, where it was written there for `by`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub via: Option<String>,
    /// Its words as written (a setting's carry its value); none for a removal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// For a change of how the group decides: what it would adopt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adopts: Option<Adopts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setting: Option<Setting>,
    /// The setting a removal takes away.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removes: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub replaces: Vec<String>,
    pub state: State,
    pub filed: i64,
    pub since: Option<i64>,
    pub deadline: Option<i64>,
    pub electorate: Vec<String>,
    pub unanswered: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs: Option<Needs>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<Refusal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaced_by: Option<String>,
    /// Each answer canon counts, in the order written: one taken back, or dated before it, is none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub answers: Vec<Answer>,
    /// For a sanction once agreed under a ladder: the rung that ladder allowed it, so a page says what would carry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allows: Option<Allowed>,
}

/// What a ladder allowed a sanction, and why: the sanctions it counted (the member's on the rule, in force before the
/// breach, since their last repair in force then), oldest first, the ladder it was held to, and the rung reached.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Allowed {
    pub counted: Vec<String>,
    pub ladder: String,
    pub rung: Rung,
}

/// A change of how the group decides: the procedure, for the scope it names (none: the group's main one).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Adopts {
    pub scope: Option<String>,
    pub procedure: Procedure,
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
#[serde(tag = "state", content = "why", rename_all = "snake_case")]
pub enum State {
    Proposed,
    Agreed,
    /// Agreed, but this build can't read its value: it shuts what it names.
    Unfollowable,
    NotInEffect(Why),
    /// The readings of the record give it different states.
    Unsure,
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

/// How a room decides what is put to it: canon's procedure as a closed description, people by first key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "rule", rename_all = "snake_case")]
pub enum Procedure {
    /// One person who decides the room says yes, alone.
    Standing,
    /// Every one of these people says yes; one objecting turns it down.
    Joint { people: Vec<String> },
    /// This many yeses carry it; this many against turn it down.
    Threshold { approve: u32, block: u32 },
    /// More than half of those who decide the room when it is put.
    Majority,
    /// Every one of them.
    Unanimous,
    /// At least, or more than, this share of them.
    Share {
        numerator: u32,
        denominator: u32,
        more_than: bool,
    },
    /// It holds after this many days unless one of them objects with a reason.
    Consent { days: u32 },
    /// Carried twice under `each`, with `between` in the middle.
    Twice { each: Box<Procedure>, between: Gap },
}

/// What passes between the two votes of [`Procedure::Twice`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "gap", rename_all = "snake_case")]
pub enum Gap {
    Days {
        days: u32,
    },
    /// Someone who didn't decide the room at the first vote has come to.
    Turnover,
}

/// How many more yeses carry something waiting, and whose yes can be one of them: given only where yeses alone can
/// carry it now (not a wait, nor a second vote's gap).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Needs {
    pub yeses: u32,
    pub from: Vec<String>,
}

/// Why the group turned something down: one closed set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Turned {
    /// One person's objection decided it.
    Objection,
    /// Enough of those who decide said no, or stopped deciding, that it can no longer carry.
    CantCarry,
    /// Nobody decided the room when it was put.
    NobodyDecides,
}

/// Who turned it down, by first key, when, and why: the objector, or those of its deciders who said no.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Refusal {
    pub why: Turned,
    pub by: Vec<String>,
    pub at: i64,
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
    /// Let in under these layers (the door counts each), on every seat the request was made under.
    Permit {
        layers: Layers,
        witness: Vec<Seated>,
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

/// The JSON a surface sends: `{"fold": {record, at, learned, caution}}`, `{"layers": {state, offer}}`,
/// `{"check": {state, offer, use}}`, `{"check_lend": {state, lend, group, use}}` or `{"walk": {lend, states, sent}}`;
/// `{"ok": …}` back, or `{"error": …}` for anything not exactly one of them.
#[cfg(feature = "canon")]
#[derive(Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum Call {
    Fold {
        record: Record,
        at: i64,
        #[serde(default)]
        learned: Learned,
        #[serde(default)]
        caution: Caution,
    },
    Layers {
        state: GroupState,
        offer: Offer,
    },
    Check {
        state: GroupState,
        offer: Offer,
        #[serde(rename = "use")]
        use_: Use,
    },
    CheckLend {
        state: GroupState,
        lend: door::Lend,
        group: String,
        #[serde(rename = "use")]
        use_: Use,
    },
    Walk {
        lend: door::Lend,
        states: alloc::collections::BTreeMap<String, GroupState>,
        sent: door::Sent,
    },
}

/// [`fold`], [`layers`], [`check`], [`check_lend`] or [`walk`] over JSON.
#[cfg(feature = "canon")]
pub fn group_json(input: &str) -> String {
    let said = |e: serde_json::Error| {
        let e = e.to_string();
        String::from(e.split(" at line ").next().unwrap_or_default())
    };
    let out = serde_json::from_str::<Call>(input)
        .map_err(said)
        .map(|c| match c {
            Call::Fold {
                record,
                at,
                learned,
                caution,
            } => {
                let (state, learned) = fold(&record, at, &learned, caution);
                serde_json::json!({ "state": state, "learned": learned })
            }
            Call::Layers { state, offer } => serde_json::json!(layers(&state, &offer)),
            Call::Check { state, offer, use_ } => serde_json::json!(check(&state, &offer, &use_)),
            Call::CheckLend {
                state,
                lend,
                group,
                use_,
            } => serde_json::json!(check_lend(&state, &lend, &group, &use_)),
            Call::Walk { lend, states, sent } => serde_json::json!(walk(&lend, &states, &sent)),
        });
    match out {
        Ok(v) => serde_json::json!({ "ok": v }),
        Err(e) => serde_json::json!({ "error": e }),
    }
    .to_string()
}
