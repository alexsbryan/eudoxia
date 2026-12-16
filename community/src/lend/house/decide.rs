// SPDX-License-Identifier: AGPL-3.0-or-later
//! One judgment of a house's lend rules for every surface that shows or
//! enforces them: the lender's door admitting a use, the House rules page
//! saying what its house agreed, and an app the house lets ask
//! (HOUSE_ACCESS_WORK #9). Pure: the record slice a carrier verified, the
//! room lend rules are kept in, the reader's clock and one question in; the
//! verdict, what holds each field, the request and evidence fingerprints,
//! when to ask again, and each lend rule's state out. Canon decides every
//! rule ([`agreed`], `canon_institution::adopted`); this only reads it.
//!
//! What it says is meant for a surface to render: people by first key,
//! reasons and states as closed sets, never an id or a canon word shown as
//! is. A rule's id is given only so a surface can match it to its own
//! entries.
use super::{
    Amount, Ceiling, Field, Grant, LEND_TERMS, Offer, TakesEffect, TakesUp, Terms, Thing, narrow,
};
use alloc::{
    boxed::Box,
    collections::{BTreeMap, BTreeSet},
    string::{String, ToString},
    vec::Vec,
};
use canon_core::{Act, ActId, ActKind, Between, Effect, Log, Projection, Ratify, Scope, Status};
use canon_institution::{AdmissionState, Adopted, Institution};
use eudoxia::Recheck;
use eudoxia::canon::{Agreed, CanonError, agreed, pin};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

/// What a carrier verified of one house: who belongs, as it states it, what people wrote in House rules, and
/// whether every author's chain arrived whole (a hole may hide an entry).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slice {
    pub members: Vec<Act>,
    pub acts: Vec<Act>,
    pub complete: bool,
    /// Each entry the carrier couldn't tell what it names (an older page's reference two acts share), as the act it
    /// is under each reading: one per act it could name. Every reading is judged; a question all of them answer alike
    /// is answered, any other waits as [`Reason::Unsure`]. None is dropped or picked by when it arrived.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unsure: Vec<Vec<Act>>,
}

/// Who asks to use the lend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Who {
    /// A member, by their first key: the caller's word, never confirmed here, so a permitted answer says it is
    /// conditional on it ([`Given::Standing`]).
    Member(String),
    /// A guest of a member's visit, which decide never confirms either ([`Given::Visit`]).
    Guest,
    /// The lender: a house never narrows its lender's own use (HOUSE_DECISIONS_SET_LENDS §7).
    Lender,
}

/// One question about one lend: who asks, and, for a count question, how many the house already lets use it now,
/// the one asking not among them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Question {
    /// The lend, by the name its lender gave it.
    pub lend: String,
    /// The lend's identity, where its surface knows it: what a value naming a thing by identity is matched against.
    /// The surface's word, as the lend's name is: its door says which thing it serves, carried across a rename or a
    /// move to another of its owner's computers, never confirmed here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thing: Option<Thing>,
    /// What its lender offers the house.
    pub offer: Offer,
    pub who: Who,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    pub count: Option<u32>,
    /// An operation within the lend an app declared governed, for an operation question; none for admission.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operation: Option<Operation>,
    /// Each role this request is made under, as the asker's surface names it: by role alone, the change saying
    /// "as curator" ([`super::TakesUp::WithEachChange`]), or as taken up earlier in a session, bound to the exact
    /// appointment. Decide never confirms it, so a permission standing on one says so ([`Given::Standing`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub active: Vec<Active>,
}

/// A role a request is made under. Named by `role` alone, it stands on whatever appointment the asker holds the role
/// by when asked, resolved here, so it can never be stale. Taken up in a session, it names the exact appointment
/// they hold it by and, where it takes effect on acceptance, the acceptance that made it effective, each by id as
/// [`Answer::roles`] gives them; one taken up under any other (an earlier appointment, one withdrawn, or the same one
/// before it was accepted) counts for nothing: it is [`Reason::StaleActivation`], and the person takes the role up
/// again. An acceptance without its appointment is [`Reason::Malformed`]. What a permission stands on
/// ([`Given::Standing`]) always names the appointment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Active {
    pub role: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appointment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted: Option<String>,
}

/// One governed operation as its app declares it on the lend: its name, the amount asked in the declared unit at an
/// exact integer scale, and whether the app lets a lower amount run in its place. It is judged only where an office in
/// force keeps it for a role ([`super::Office`]); any other is [`Reason::Unsupported`]. Exact either way: an amount
/// over a ceiling is refused with the most permitted as [`Answer::instead`], never lowered here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Operation {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<Amount>,
    pub adjust: Adjust,
}

/// Whether the app runs a lower amount in place of a refused one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Adjust {
    Never,
    Down,
}

/// A count, when given, is a whole number: `null` (JavaScript's `NaN` as JSON) is refused, never read as no count.
fn present<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u32>, D::Error> {
    u32::deserialize(d).map(Some)
}

/// Why a house shuts someone out, or why its answer can't be known: one closed set, in the order they are judged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    /// The question was not one this function reads: a field missing, unknown, or not a whole number.
    Malformed,
    /// The house's rules could not be read (canon refused the record, or the surface its clock or record).
    Unread,
    /// An act is missing from some author's chain in a house that writes House rules.
    Incomplete,
    /// An entry that could name either of two acts gives this question a different answer under each reading.
    Unsure,
    /// More readings of the unsure entries than are judged, so none is: what they decide is not established.
    Limit,
    /// A rule in force names a value that has not arrived, so what it sets can't be known.
    Missing,
    /// A rule in force for this lend, or every lend, says something this build can't read.
    Unreadable,
    /// A rule in force names a shared thing by its identity, and the question doesn't say which thing this is.
    Unidentified,
    /// The house doesn't open the lend to guests.
    Guests,
    /// The house names who may use the lend, and not this member.
    Members,
    /// As many as the house lets use it at once already are.
    Full,
    /// The asker holds the role but the request doesn't name it (or, where holding is enough, they hold it by more
    /// than one appointment and it names none).
    NotActivated,
    /// The asker holds the role, but this session took it up under something no longer what they hold it by: an
    /// earlier appointment, or this one before they accepted it.
    StaleActivation,
    /// The asker's appointment was made under an office the house has since replaced: never joined to the new one.
    MixedRevisions,
    /// The house appointed the asker to the role and waits for them to accept that exact appointment.
    AwaitingAcceptance,
    /// The asker had been appointed to the role, and the house withdrew or replaced that appointment.
    Withdrawn,
    /// The operation is kept for a role nobody holds: nobody may ask it, never everybody.
    NobodyHolds,
    /// The asker isn't appointed to the role the operation is kept for (a guest never is), or to a role the request
    /// is made under, whether or not it keeps the operation.
    NotAppointed,
    /// The amount asked is over the house's ceiling, which is the lower.
    OverHouse,
    /// The amount asked is over the lender's own ceiling, which the house can't raise.
    OverLender,
    /// A question this build can't judge: an operation within the lend no office in force keeps for a role.
    Unsupported,
}

/// The judgment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "verdict", content = "reason", rename_all = "snake_case")]
pub enum Verdict {
    /// Let in, as [`Answer::offer`] narrows it.
    Permitted,
    /// Shut out by the house's rules.
    Refused(Reason),
    /// What the house decided can't be established from this evidence: shut, and say what is missing.
    Unknown(Reason),
    /// The house's rules don't judge this use.
    Inapplicable,
}

/// Whether the house agreed to set limits, as every reading establishes it. Only a whole record read through says
/// [`Adoption::NotAdopted`]; an adoption known says nothing of one request, which [`Answer::verdict`] judges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "adoption", rename_all = "snake_case")]
pub enum Adoption {
    /// Every reading agrees it did, at `at`.
    Adopted { at: i64 },
    /// Every reading agrees it did, but not when: the earliest and latest any reading says, never one picked.
    AdoptedTimingUncertain { earliest: i64, latest: i64 },
    /// Whether it did can't be established from this evidence.
    CantTell { reason: Doubt },
    /// The whole record, read, says it hasn't.
    NotAdopted,
}

/// Why whether a house agreed to set limits can't be told: one closed set, each the one cause, never a union.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Doubt {
    /// An entry that could name either of two acts, or one record read two ways, says it did under one reading only.
    Unsure,
    /// An act is missing from some author's chain, and it may be the agreement.
    Incomplete,
    /// The house's rules were not read: canon refused the record, or the question was not one this reads.
    Unread,
    /// More readings than are judged ([`Reason::Limit`]).
    Limit,
}

/// Why a lend rule is not in effect: one plain clause each, rendered by the surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// Its value or its placement in the room was not written yet.
    Unfinished,
    /// A value was written with it, but not the one it names.
    Mismatch,
    /// Its value says something this build can't read.
    Unsupported,
    /// The house has not agreed to set limits.
    NotOptedIn,
    /// Written by when the house agreed to set limits: it never counts.
    TooEarly,
    /// Never put to the room by its writer before anyone answered it, or put where nobody decides.
    OutsideRoom,
    /// The house turned it down.
    Refused,
    /// A later rule replaced it.
    Superseded,
    /// It was withdrawn.
    Withdrawn,
}

/// What the house has done with a lend rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", content = "why", rename_all = "snake_case")]
pub enum State {
    Proposed,
    /// The house agreed it. Whether a lending computer applies it is that computer's to say.
    Agreed,
    NotInEffect(Why),
    /// An entry that could name either of two acts gives it a different state under each reading.
    Unsure,
    /// The house agreed it, but its value can't be followed here (`why`: unfinished, mismatch or unsupported): it
    /// keeps the lend it names, or every lend, shut.
    AgreedUnfollowable(Why),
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

/// Why the house turned something down: one closed set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Refusal {
    pub why: Turned,
    pub by: Vec<String>,
    pub at: i64,
}

/// A decision about the house's arrangements rather than a lend's value: its agreeing to set limits, or taking a
/// lend rule away.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Motion {
    /// Its id, for a surface to match its own entries; never shown.
    pub act: String,
    /// Its writer's first key.
    pub by: Option<String>,
    /// How an agreement to set limits would have lend rules decided.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sets: Option<Procedure>,
    /// The lend rule a removal takes away, by id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
    pub state: State,
    pub filed: Option<i64>,
    pub since: Option<i64>,
    pub deadline: Option<i64>,
    pub electorate: Vec<String>,
    pub unanswered: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs: Option<Needs>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<Refusal>,
}

/// One lend rule as the house's record holds it at the time asked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proposal {
    /// Its id, for a surface to match its own entries; never shown.
    pub rule: String,
    /// Its writer's first key.
    pub by: Option<String>,
    /// What it sets, when its value was read.
    pub terms: Option<Terms>,
    pub state: State,
    /// When it was put to the room.
    pub filed: Option<i64>,
    /// When the house agreed it, by its rules.
    pub since: Option<i64>,
    /// When its wait ends with no objection, if its procedure has one.
    pub deadline: Option<i64>,
    /// Whose say decides it, by first key: the room's holders when it was filed.
    pub electorate: Vec<String>,
    /// Who of them hasn't answered, while it waits; House rules answers are public to the house.
    pub unanswered: Vec<String>,
    /// How many more yeses carry it, while it waits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs: Option<Needs>,
    /// Who turned it down and why, when the house did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<Refusal>,
    /// The rule that replaced it, by id, when one did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaced_by: Option<String>,
}

/// What a permitted answer stands on that decide doesn't establish: the asker's standing in this house, which svrngs
/// authenticates and derives on one path for every surface (the door's register at admission). Membership read here
/// at the reader's clock would be a second decider: an admission dated by another computer's clock ahead of this
/// one's stands in the register but holds no seat yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "given", rename_all = "snake_case")]
pub enum Given {
    /// The member whose first key this is stands in the house now, as their surface verified, and has taken up each
    /// of these roles in this session under the appointment named, as it says.
    Standing {
        member: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        active: Vec<Active>,
    },
    /// A member's visit lets this guest in now, as their surface verified.
    Visit,
}

/// What `verdict`, for `who`, takes as given, with the roles `active` it stands on: only a permission does.
fn given(verdict: Verdict, who: &Who, active: &[Active]) -> Option<Given> {
    match (verdict, who) {
        (Verdict::Permitted, Who::Member(k)) => Some(Given::Standing {
            member: k.clone(),
            active: active.to_vec(),
        }),
        (Verdict::Permitted, Who::Guest) => Some(Given::Visit),
        _ => None,
    }
}

impl Given {
    /// The roles a standing names, as decide resolved them: what a later check of the same request asks under again.
    pub fn active(&self) -> Option<&[Active]> {
        match self {
            Given::Standing { active, .. } => Some(active),
            Given::Visit => None,
        }
    }
}

impl Answer {
    /// Holds a permission only on what the asker's surface verified: `who` as it asked, and each role as `sent` it or
    /// decide's resolution of one named by role alone. Any other permission is [`Reason::Malformed`], its offer gone.
    /// Whether it held.
    pub fn stand_on(&mut self, who: &Who, sent: &[Active]) -> bool {
        let resolved = |a: &Active| {
            let by_role: Vec<_> = sent.iter().filter(|s| s.role == a.role).collect();
            by_role.is_empty() || by_role.iter().any(|s| *s == a || s.appointment.is_none())
        };
        let same = match (&self.given, given(Verdict::Permitted, who, &[])) {
            (Some(Given::Standing { member, active }), Some(Given::Standing { member: m, .. })) => {
                *member == m && active.iter().all(resolved)
            }
            (given, verified) => *given == verified,
        };
        let holds = self.verdict != Verdict::Permitted || same;
        if !holds {
            self.verdict = Verdict::Unknown(Reason::Malformed);
            self.offer = None;
        }
        holds
    }

    /// Whether `member` holds, here, a role that keeps `operation` (the role `named`, if the request names one).
    pub fn holds(&self, member: &str, operation: &str, named: Option<&str>) -> bool {
        let makes =
            |r: &&Role| r.operations.contains(operation) && named.is_none_or(|n| r.role == n);
        let mut roles = self.roles.iter().filter(makes);
        roles.any(|r| r.holders.iter().any(|h| h.member == member))
    }
}

/// A role an office in force keeps operations within the lend for, and who holds it, by first key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Role {
    pub role: String,
    /// The office's id: the procedure each appointment is made under, for a surface to match its own entries.
    pub office: String,
    pub operations: BTreeSet<String>,
    pub takes_effect: TakesEffect,
    /// Whether a request names the role it is made under, or holding it is enough.
    pub takes_up: TakesUp,
    /// Whether it grants its operations alone or jointly with the other joint offices keeping them.
    #[serde(default, skip_serializing_if = "Grant::is_joint")]
    pub grant: Grant,
    /// Who holds it now, each by the appointment they hold it by.
    pub holders: Vec<Appointed>,
    /// Whom the house appointed and waits on to accept.
    pub awaiting: Vec<Appointed>,
    /// The house's ceiling on each of its operations, where it set one: the lowest in force.
    pub ceilings: Vec<Ceiling>,
}

/// A member appointed to a role, by first key, the appointment's id, and, for a holder where appointments take
/// effect on acceptance, the id of their first acceptance of it: what a session takes the role up under.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Appointed {
    pub member: String,
    pub appointment: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted: Option<String>,
}

/// The kind a member accepts an appointment with, an entry of their own: `{"appointment": its id}`. Only theirs, made
/// once the house agreed that exact appointment, counts; a vote, silence, or an acceptance of another never does.
pub const ACCEPTS: &str = "svrngs.accepts/1";

/// The field a rule holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Held {
    pub field: Field,
    pub rule: String,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "Recheck", rename_all = "snake_case")]
enum RecheckDef {
    OnSourceChange,
    Before(i64),
}

/// The answer, the same on every surface for the same input. A reader keeps what it knows of it and ignores the rest,
/// so a later field (an operation's adjusted amount, the limit refused and whose) breaks no surface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    pub verdict: Verdict,
    /// What a [`Verdict::Permitted`] holds only on: the asker's standing, verified by their surface, not here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub given: Option<Given>,
    /// The lender's offer as the house narrows it, once its rules were read.
    pub offer: Option<Offer>,
    /// For an amount over a ceiling, the most that would be permitted: a proposal to ask again, exactly.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instead: Option<Amount>,
    /// Each field the house narrowed and every rule that holds it, sorted.
    pub basis: Vec<Held>,
    /// The question asked, its time aside: an unchanged fingerprint never extends an answer.
    pub request: String,
    /// The evidence read, in no order.
    pub evidence: Option<String>,
    pub at: i64,
    /// When the same evidence can first answer otherwise.
    #[serde(with = "RecheckDef")]
    pub recheck: Recheck,
    /// The earliest moment a waiting lend rule's wait ends, if one does.
    pub deadline: Option<i64>,
    /// Whether, and when, the house agreed to set limits.
    pub adoption: Adoption,
    /// How the house decides a new lend rule now, once it agreed to set limits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub procedure: Option<Procedure>,
    /// Each agreement to set limits put to the house: the one that started it, once it did; until then, each put.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub opt_in: Vec<Motion>,
    pub proposals: Vec<Proposal>,
    /// Each role an office in force keeps operations within this lend for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub roles: Vec<Role>,
    /// Each proposal to take a lend rule away.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removals: Vec<Motion>,
    /// The rules in force a [`Reason::Unreadable`] refusal stands on, by id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unreadable: Vec<String>,
    /// What canon said when it refused the record: for a log, never for people.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    canon_core::id::digest_hex(bytes)
}

/// A person's first key from canon's actor; none for the house itself or anyone not a person.
pub(crate) fn key(actor: &str) -> Option<String> {
    actor.strip_prefix("human:").map(ToString::to_string)
}

/// The record's evidence, as a set: every act's id, canon digest and signature, and whether the chains were whole.
pub(crate) fn evidence(slice: &Slice) -> String {
    let acts = slice.members.iter().chain(&slice.acts);
    let set: BTreeSet<_> = acts
        .map(|a| (a.id.to_string(), canon_core::sign::digest(a), a.sig.clone()))
        .collect();
    let digests = |acts: &Vec<Act>| -> BTreeSet<String> {
        acts.iter().map(canon_core::sign::digest).collect()
    };
    let unsure: BTreeSet<_> = slice.unsure.iter().map(digests).collect();
    let bytes = serde_json::to_vec(&(set, slice.complete, unsure)).expect("strings serialize");
    hex(&bytes)
}

/// The house's values read for `lend`: each with the rule it was written with, or why the lend stays shut, what canon
/// said for a log, and each rule in force it can't read that shuts it.
type Read = Result<(Agreed, Vec<(Terms, String)>), (Verdict, Option<String>, Vec<String>)>;

fn read(slice: &Slice, room: &Scope, at: i64, (lend, thing): (&str, Option<&Thing>)) -> Read {
    if !slice.complete && !slice.acts.is_empty() {
        return Err((Verdict::Unknown(Reason::Incomplete), None, Vec::new()));
    }
    let read = agreed(&slice.members, &slice.acts, room, at, LEND_TERMS);
    let read = read.map_err(|e| match e {
        CanonError::Missing(_) => (Verdict::Unknown(Reason::Missing), None, Vec::new()),
        e => (
            Verdict::Unknown(Reason::Unread),
            Some(e.to_string()),
            Vec::new(),
        ),
    })?;
    let (mut terms, mut unreadable) = (Vec::new(), Vec::new());
    for v in read.clone().values().into_iter().flat_map(|v| v.in_force) {
        let parsed = serde_json::from_value::<Terms>(Value::Object(v.body.clone()));
        // A value this build can't read is never enforced in part: it shuts the lend it names, or every lend; one
        // naming a thing, that thing, or any lend whose identity isn't known.
        let named = (v.body.get("thing").cloned()).map(serde_json::from_value::<Thing>);
        let other = match named {
            Some(Ok(t)) => thing.is_some_and(|q| t != *q),
            Some(Err(_)) => false,
            None => (v.body.get("lend").and_then(Value::as_str)).is_some_and(|n| n != lend),
        };
        match parsed {
            Ok(t) => terms.push((t, v.commitment)),
            Err(_) if !other => unreadable.push(v.commitment),
            Err(_) => {}
        }
    }
    if !unreadable.is_empty() {
        unreadable.sort();
        unreadable.dedup();
        return Err((Verdict::Refused(Reason::Unreadable), None, unreadable));
    }
    // A value naming a thing by identity, asked of a lend whose identity isn't known, may or may not set it.
    if terms.iter().any(|(t, _)| t.sets(lend, thing).is_none()) {
        return Err((Verdict::Unknown(Reason::Unidentified), None, Vec::new()));
    }
    Ok((read, terms))
}

/// The answer to `question` about the house whose record is `slice`, its lend rules kept in `room`, at the reader's
/// clock `at`. Judged in [`Reason`]'s order: the lender's own use first, then the record, then the person, then the
/// count.
pub fn decide<'a>(slice: &'a Slice, room: &Scope, at: i64, question: &Question) -> Answer {
    if slice.unsure.is_empty() {
        return once(slice, room, at, question);
    }
    // Every way the unsure entries read, each entry as one of its readings; too many to read is unsure throughout.
    let mut readings: Vec<Vec<&'a Act>> = alloc::vec![Vec::new()];
    for alternatives in &slice.unsure {
        let more = |r: &Vec<&'a Act>| -> Vec<Vec<&'a Act>> {
            alternatives
                .iter()
                .map(|a| [r.as_slice(), &[a]].concat())
                .collect()
        };
        let n = readings.len().saturating_mul(alternatives.len());
        readings = if n == 0 || n > READINGS {
            Vec::new()
        } else {
            readings.iter().flat_map(more).collect()
        };
    }
    let whole = |extra: &Vec<&Act>| Slice {
        members: slice.members.clone(),
        acts: slice
            .acts
            .iter()
            .chain(extra.iter().copied())
            .cloned()
            .collect(),
        complete: slice.complete,
        unsure: Vec::new(),
    };
    let answers: Vec<Answer> = readings
        .iter()
        .map(|r| once(&whole(r), room, at, question))
        .collect();
    let alike = |a: &&Answer| {
        answers.iter().all(|b| {
            (b.verdict, &b.offer, &b.instead, &b.given)
                == (a.verdict, &a.offer, &a.instead, &a.given)
        })
    };
    let mut out = match answers.first().filter(alike) {
        Some(a) => a.clone(),
        None => Answer {
            verdict: match (&question.who, answers.is_empty()) {
                (Who::Lender, _) => Verdict::Inapplicable,
                (_, true) => Verdict::Unknown(Reason::Limit),
                (_, false) => Verdict::Unknown(Reason::Unsure),
            },
            offer: None,
            instead: None,
            ..once(&whole(&Vec::new()), room, at, question)
        },
    };
    let mut basis: Vec<_> = answers.iter().flat_map(|a| a.basis.clone()).collect();
    basis.sort_by(|x, y| (x.field, &x.rule).cmp(&(y.field, &y.rule)));
    basis.dedup();
    out.basis = if out.offer.is_some() {
        basis
    } else {
        Vec::new()
    };
    let before = answers.iter().filter_map(|a| match a.recheck {
        Recheck::Before(t) => Some(t),
        Recheck::OnSourceChange => None,
    });
    out.recheck = before
        .min()
        .map_or(Recheck::OnSourceChange, Recheck::Before);
    out.adoption = adoption(&answers);
    out.proposals = merged(&answers, |a| &a.proposals);
    out.opt_in = merged(&answers, |a| &a.opt_in);
    out.removals = merged(&answers, |a| &a.removals);
    let alike = |a: &Answer| answers.first().is_some_and(|f| f.roles == a.roles);
    out.roles = match answers.first() {
        Some(f) if answers.iter().all(alike) => f.roles.clone(),
        _ => Vec::new(),
    };
    let alike = |a: &Answer| answers.first().is_some_and(|f| f.procedure == a.procedure);
    out.procedure = answers
        .first()
        .filter(|_| answers.iter().all(alike))
        .and_then(|f| f.procedure.clone());
    let mut unreadable: Vec<String> = answers.iter().flat_map(|a| a.unreadable.clone()).collect();
    unreadable.sort();
    unreadable.dedup();
    out.unreadable = if out.verdict == Verdict::Refused(Reason::Unreadable) {
        unreadable
    } else {
        Vec::new()
    };
    let waits = out.proposals.iter().filter(|p| p.state == State::Proposed);
    out.deadline = waits.filter_map(|p| p.deadline).min();
    out.evidence = Some(evidence(slice));
    out.detail = None;
    let relied = match &out.given {
        Some(Given::Standing { active, .. }) => active.clone(),
        _ => Vec::new(),
    };
    out.given = given(out.verdict, &question.who, &relied);
    out
}

/// Whether the house agreed to set limits, as every reading of `answers` says it: alike, as they say it; adopted in
/// all at different times, both ends; anything else, or no reading judged, can't be told.
fn adoption(answers: &[Answer]) -> Adoption {
    let Some(first) = answers.first() else {
        return Adoption::CantTell {
            reason: Doubt::Limit,
        };
    };
    if answers.iter().all(|a| a.adoption == first.adoption) {
        return first.adoption;
    }
    let span = |a: &Answer| match a.adoption {
        Adoption::Adopted { at } => Some((at, at)),
        Adoption::AdoptedTimingUncertain { earliest, latest } => Some((earliest, latest)),
        _ => None,
    };
    let spans: Option<Vec<(i64, i64)>> = answers.iter().map(span).collect();
    match spans {
        Some(s) => Adoption::AdoptedTimingUncertain {
            earliest: s.iter().map(|x| x.0).min().unwrap_or(i64::MIN),
            latest: s.iter().map(|x| x.1).max().unwrap_or(i64::MAX),
        },
        None => Adoption::CantTell {
            reason: Doubt::Unsure,
        },
    }
}

/// Most readings an unsure slice is judged under: past it they can't all be read, so every question waits as unsure.
pub(crate) const READINGS: usize = 64;

/// What the record holds once per reading, by its id.
trait Each: Clone + PartialEq {
    fn id(&self) -> &str;
    /// It, where the readings give it different states: what each would say of it dropped.
    fn unsure(&self) -> Self;
}

impl Each for Proposal {
    fn id(&self) -> &str {
        &self.rule
    }
    fn unsure(&self) -> Self {
        Self {
            state: State::Unsure,
            filed: None,
            since: None,
            deadline: None,
            electorate: Vec::new(),
            unanswered: Vec::new(),
            needs: None,
            refused: None,
            replaced_by: None,
            ..self.clone()
        }
    }
}

impl Each for Motion {
    fn id(&self) -> &str {
        &self.act
    }
    fn unsure(&self) -> Self {
        Self {
            state: State::Unsure,
            filed: None,
            since: None,
            deadline: None,
            electorate: Vec::new(),
            unanswered: Vec::new(),
            needs: None,
            refused: None,
            ..self.clone()
        }
    }
}

/// Each lend rule, or motion, as every reading holds it: as it is where all hold it alike, [`State::Unsure`] where
/// they differ.
fn merged<T: Each>(answers: &[Answer], of: fn(&Answer) -> &[T]) -> Vec<T> {
    let readings: Vec<&[T]> = answers.iter().map(of).collect();
    let ids: BTreeSet<&str> = readings
        .iter()
        .flat_map(|r| r.iter().map(Each::id))
        .collect();
    let mut out = Vec::new();
    for id in ids {
        let each: Vec<Option<&T>> = (readings.iter())
            .map(|r| r.iter().find(|p| p.id() == id))
            .collect();
        let first = each
            .iter()
            .flatten()
            .next()
            .copied()
            .expect("one some reading holds");
        out.push(if each.iter().all(|p| *p == Some(first)) {
            first.clone()
        } else {
            first.unsure()
        });
    }
    out
}

/// [`decide`] for a slice every entry of which the carrier could tell.
fn once(slice: &Slice, room: &Scope, at: i64, question: &Question) -> Answer {
    let request = serde_json::to_vec(&(room.as_str(), question)).expect("a question serializes");
    let thing = question.thing.as_ref();
    let read = read(slice, room, at, (&question.lend, thing));
    let mut unreadable = Vec::new();
    // The values in force, once the house's rules were read.
    let mut held = None;
    let (verdict, offer, basis, recheck, detail) = match read {
        Err((verdict, detail, rules)) => {
            unreadable = rules;
            (verdict, None, Vec::new(), Recheck::OnSourceChange, detail)
        }
        Ok((agreed, terms)) => {
            let values: Vec<_> = terms.iter().map(|(t, _)| t.clone()).collect();
            let n = narrow(&question.offer, &question.lend, thing, &values);
            let basis = (n.by.iter())
                .map(|(field, i)| Held {
                    field: *field,
                    rule: terms[*i].1.clone(),
                })
                .collect();
            let o = &n.offer;
            let verdict = match &question.who {
                Who::Guest if !o.guests => Verdict::Refused(Reason::Guests),
                Who::Member(k) if !o.opens(k) => Verdict::Refused(Reason::Members),
                _ => match (question.count, o.limit) {
                    (Some(c), Some(l)) if c >= u32::from(l.get()) => Verdict::Refused(Reason::Full),
                    _ => Verdict::Permitted,
                },
            };
            held = Some(terms);
            (verdict, Some(n.offer), basis, agreed.recheck(), None)
        }
    };
    let Record {
        adoption,
        procedure,
        opt_in,
        proposals,
        removals,
    } = record(slice, room, at);
    let terms = held.unwrap_or_default();
    let roles = roles(slice, (&question.lend, thing, at), &terms, &proposals);
    let (mut instead, mut active) = (None, Vec::new());
    let verdict = match (&question.who, &question.operation) {
        (Who::Lender, _) => Verdict::Inapplicable,
        (_, Some(op)) if verdict == Verdict::Permitted => {
            let judged = operation(question, op, &roles, &terms, &proposals);
            (instead, active) = (judged.instead, judged.active);
            unreadable = judged.unreadable;
            judged.verdict
        }
        _ => verdict,
    };
    if verdict != Verdict::Refused(Reason::Unreadable) {
        unreadable.clear();
    }
    // A hole in a chain of a house that writes rules may hide the agreement itself, or an earlier one.
    let adoption = match adoption {
        _ if !slice.complete && !slice.acts.is_empty() => Adoption::CantTell {
            reason: Doubt::Incomplete,
        },
        a => a,
    };
    let waits = proposals.iter().filter(|p| p.state == State::Proposed);
    Answer {
        given: given(verdict, &question.who, &active),
        verdict,
        offer,
        instead,
        basis,
        request: hex(&request),
        evidence: Some(evidence(slice)),
        at,
        recheck,
        deadline: waits.filter_map(|p| p.deadline).min(),
        adoption,
        procedure,
        opt_in,
        proposals,
        roles,
        removals,
        unreadable,
        detail,
    }
}

/// Each role an office in force for `lend` keeps operations for, at `at`, and who holds it: of the appointments in
/// force made under that office, each the house agreed if it takes effect on decision, each its appointee accepted
/// since if on acceptance; the rest wait on their appointee.
fn roles(
    slice: &Slice,
    (lend, thing, at): (&str, Option<&Thing>, i64),
    terms: &[(Terms, String)],
    proposals: &[Proposal],
) -> Vec<Role> {
    let here = |t: &Terms| t.sets(lend, thing) == Some(true);
    let counted = counted(slice);
    // Only the appointee's own acceptance of this exact appointment, made once the house agreed it, by `at`.
    let accepted = |member: &str, appointment: &str| {
        let since = proposals
            .iter()
            .find(|p| p.rule == appointment)
            .and_then(|p| p.since);
        let actor = alloc::format!("human:{member}");
        let accepts = |a: &&Act| match &a.kind {
            ActKind::Annotation { kind, body } => {
                kind == ACCEPTS
                    && body.len() == 1
                    && body.get("appointment").and_then(Value::as_str) == Some(appointment)
            }
            _ => false,
        };
        let when = |a: &&Act| since.is_some_and(|s| s <= a.ts_unix) && a.ts_unix <= at;
        (counted.iter().filter(accepts).filter(when))
            .filter(|a| a.actor == actor)
            .map(|a| (a.ts_unix, a.id.to_string()))
            .min()
            .map(|(_, id)| id)
    };
    let mut out = Vec::new();
    for (t, id) in terms.iter().filter(|(t, _)| here(t)) {
        let Some(office) = &t.office else { continue };
        let mut role = Role {
            role: office.role.clone(),
            office: id.clone(),
            operations: office.operations.clone(),
            takes_effect: office.takes_effect,
            takes_up: office.takes_up,
            grant: office.grant,
            holders: Vec::new(),
            awaiting: Vec::new(),
            ceilings: Vec::new(),
        };
        for (a, appointment) in terms
            .iter()
            .filter_map(|(t, c)| Some((t.appoint.as_ref()?, c)))
        {
            if a.role != office.role || a.under != *id {
                continue;
            }
            let mut seat = Appointed {
                member: a.member.clone(),
                appointment: appointment.clone(),
                accepted: None,
            };
            match office.takes_effect {
                TakesEffect::OnDecision => role.holders.push(seat),
                TakesEffect::OnAcceptance => match accepted(&a.member, appointment) {
                    Some(id) => {
                        seat.accepted = Some(id);
                        role.holders.push(seat);
                    }
                    None => role.awaiting.push(seat),
                },
            }
        }
        for c in terms
            .iter()
            .filter(|(t, _)| here(t))
            .filter_map(|(t, _)| t.ceiling.as_ref())
        {
            if !office.operations.contains(&c.operation) {
                continue;
            }
            let alike = |x: &&mut Ceiling| x.operation == c.operation && x.most.unit == c.most.unit;
            match role.ceilings.iter_mut().find(alike) {
                Some(x) => x.most.value = x.most.value.min(c.most.value),
                None => role.ceilings.push(c.clone()),
            }
        }
        let by = |x: &Appointed, y: &Appointed| {
            (&x.member, &x.appointment).cmp(&(&y.member, &y.appointment))
        };
        role.holders.sort_by(by);
        role.awaiting.sort_by(by);
        role.ceilings
            .sort_by(|x, y| (&x.operation, &x.most.unit).cmp(&(&y.operation, &y.most.unit)));
        out.push(role);
    }
    out.sort_by(|x, y| x.office.cmp(&y.office));
    out
}

/// An operation question judged: the verdict, the most permitted instead of an amount over a ceiling, the roles
/// taken up a permission stands on, and the rules in force an unreadable refusal stands on.
struct Judged {
    verdict: Verdict,
    instead: Option<Amount>,
    active: Vec<Active>,
    unreadable: Vec<String>,
}

/// `op`, asked by someone the house lets use the lend, judged against each role in force that keeps it, then the
/// house's ceilings and the lender's: exact, never lowered. Whether any office keeps it is judged first, then its
/// amount's shape, then who asks, then how much.
fn operation(
    question: &Question,
    op: &Operation,
    roles: &[Role],
    terms: &[(Terms, String)],
    proposals: &[Proposal],
) -> Judged {
    let judged = |verdict| Judged {
        verdict,
        instead: None,
        active: Vec::new(),
        unreadable: Vec::new(),
    };
    let keeping: Vec<&Role> = roles
        .iter()
        .filter(|r| r.operations.contains(&op.name))
        .collect();
    if keeping.is_empty() {
        return judged(Verdict::Unknown(Reason::Unsupported));
    }
    let lender: Vec<&Ceiling> = (question.offer.operations.iter())
        .filter(|c| c.operation == op.name)
        .collect();
    // Exactly as the app declares it: an amount in the lender's unit, or none for an operation declared without one,
    // which no lender's ceiling caps. Never a number made up for it.
    let bare = question.offer.no_amount.contains(&op.name);
    let amount = match (bare, op.amount.as_ref()) {
        (true, None) if lender.is_empty() => None,
        (false, Some(a)) if lender.iter().all(|c| c.most.unit == a.unit) => Some(a),
        _ => return judged(Verdict::Refused(Reason::Malformed)),
    };
    let here = |t: &Terms| t.sets(&question.lend, question.thing.as_ref()) == Some(true);
    let house: Vec<(&Ceiling, &String)> = (terms.iter())
        .filter(|(t, _)| here(t))
        .filter_map(|(t, c)| Some((t.ceiling.as_ref().filter(|x| x.operation == op.name)?, c)))
        .collect();
    // A house ceiling in another unit than the app declares, or on an operation declared with no amount, can't be
    // followed: it keeps the operation shut.
    let mut other: Vec<String> = (house.iter())
        .filter(|(x, _)| amount.is_none_or(|a| x.most.unit != a.unit))
        .map(|(_, c)| (*c).clone())
        .collect();
    if !other.is_empty() {
        other.sort();
        other.dedup();
        return Judged {
            unreadable: other,
            ..judged(Verdict::Refused(Reason::Unreadable))
        };
    }
    let unbound = |a: &Active| a.appointment.is_none() && a.accepted.is_some();
    if question.active.iter().any(unbound) {
        return judged(Verdict::Refused(Reason::Malformed));
    }
    let Who::Member(k) = &question.who else {
        return judged(Verdict::Refused(Reason::NotAppointed));
    };
    // Every role the request is made under is one this asker holds now, whether or not it keeps this operation (Core
    // RBAC: each active role is assigned to the session's user): the set is judged whole, before any grant.
    for a in &question.active {
        let each: Vec<_> = (roles.iter().filter(|r| r.role == a.role))
            .map(|r| holding(k, r, core::slice::from_ref(a), terms, proposals))
            .collect();
        if !each.iter().any(Result::is_ok) {
            let why: Vec<Reason> = each.iter().filter_map(|r| r.clone().err()).collect();
            // A role no office in force here keeps anything for is one nobody is appointed to.
            let why = if each.is_empty() {
                Reason::NotAppointed
            } else {
                nearest(&why)
            };
            return judged(Verdict::Refused(why));
        }
    }
    // The offices written before alternatives keep their meaning, one grant needing every one of them, the first
    // refusal as it always was; besides it, any one role taken up that an office granting alone keeps is enough
    // (Core RBAC's CheckAccess). Each grant that holds, the permission's.
    let (mut active, mut why) = (Vec::new(), Vec::new());
    let joint: Vec<&&Role> = keeping.iter().filter(|r| r.grant == Grant::Joint).collect();
    if !joint.is_empty() {
        let each = joint
            .iter()
            .map(|r| holding(k, r, &question.active, terms, proposals));
        match each.collect::<Result<Vec<_>, _>>() {
            Ok(all) => active.extend(all),
            Err(r) => why.push(r),
        }
    }
    for role in keeping.iter().filter(|r| r.grant == Grant::Alone) {
        match holding(k, role, &question.active, terms, proposals) {
            Ok(a) => active.push(a),
            Err(r) => why.push(r),
        }
    }
    if active.is_empty() {
        return judged(Verdict::Refused(nearest(&why)));
    }
    // A house requiring roles together: every one of them taken up by this asker, under any office keeping it.
    let together = (terms.iter().filter(|(t, _)| here(t)))
        .filter_map(|(t, _)| t.together.as_ref().filter(|x| x.operation == op.name));
    for name in together.flat_map(|x| &x.roles) {
        let (mut took, mut why) = (None, Vec::new());
        for role in roles.iter().filter(|r| r.role == *name) {
            match holding(k, role, &question.active, terms, proposals) {
                Ok(a) => took = took.or(Some(a)),
                Err(r) => why.push(r),
            }
        }
        match took {
            Some(a) => active.push(a),
            None => return judged(Verdict::Refused(nearest(&why))),
        }
    }
    // In the order the offices are kept, as a permission always stood, each role once.
    let mut seen = Vec::new();
    active.retain(|a| {
        let first = !seen.contains(a);
        seen.push(a.clone());
        first
    });
    let lender = lender.iter().map(|c| c.most.value).min();
    let house = house.iter().map(|(x, _)| x.most.value).min();
    if let Some((most, amount)) = (lender.into_iter().chain(house).min())
        .zip(amount)
        .filter(|(m, a)| a.value > *m)
    {
        // Whose ceiling binds: the house's where it is the lower; the lender's where they meet, which no house raises.
        let why = match (house, lender) {
            (Some(h), Some(l)) if h < l => Reason::OverHouse,
            (Some(_), None) => Reason::OverHouse,
            _ => Reason::OverLender,
        };
        return Judged {
            instead: Some(Amount {
                value: most,
                unit: amount.unit.clone(),
            }),
            ..judged(Verdict::Refused(why))
        };
    }
    Judged {
        active,
        ..judged(Verdict::Permitted)
    }
}

/// Why none of several roles lets an asker in: the nearest to letting them, in [`Reason`]'s order; nobody holding one
/// only where nobody holds any, since someone holds the others. An empty requirement is nobody's.
fn nearest(why: &[Reason]) -> Reason {
    let held = why.iter().filter(|r| **r != Reason::NobodyHolds).min();
    held.copied().unwrap_or(Reason::NobodyHolds)
}

/// Whether member `k` holds `role` and a request made under `active` is made under it: named by role, the appointment
/// they hold it by now; taken up in a session, exactly that appointment; where holding is enough, their one
/// appointment unnamed. That role taken up, bound to its appointment, or why not.
fn holding(
    k: &str,
    role: &Role,
    active: &[Active],
    terms: &[(Terms, String)],
    proposals: &[Proposal],
) -> Result<Active, Reason> {
    let held: Vec<&Appointed> = role.holders.iter().filter(|h| h.member == k).collect();
    let taken: Vec<&Active> = (active.iter()).filter(|a| a.role == role.role).collect();
    // Taken up in a session under exactly what they hold it by now: the appointment, and the acceptance that made it
    // effective.
    let now = |a: &&&Active| {
        (held.iter())
            .any(|h| a.appointment.as_ref() == Some(&h.appointment) && h.accepted == a.accepted)
    };
    // Named with this request, or held by exactly one appointment where holding is enough: what they hold it by now.
    let named = taken.iter().any(|a| a.appointment.is_none());
    let implied = role.takes_up == TakesUp::Holding && held.len() == 1;
    let current = |h: &Appointed| Active {
        role: role.role.clone(),
        appointment: Some(h.appointment.clone()),
        accepted: h.accepted.clone(),
    };
    if !held.is_empty() {
        return match taken.iter().find(now) {
            Some(a) => Ok((*a).clone()),
            None if named || implied => Ok(current(held[0])),
            None if taken.is_empty() => Err(Reason::NotActivated),
            None => Err(Reason::StaleActivation),
        };
    }
    if role.awaiting.iter().any(|h| h.member == k) {
        return Err(Reason::AwaitingAcceptance);
    }
    let theirs =
        |t: &Terms| (t.appoint.as_ref()).is_some_and(|a| a.role == role.role && a.member == k);
    // An appointment in force made under an office no longer in force: never joined to the office that replaced it.
    let office = |id: &str| terms.iter().any(|(t, c)| c == id && t.office.is_some());
    let stale = |(t, _): &&(Terms, String)| {
        theirs(t) && t.appoint.as_ref().is_some_and(|a| !office(&a.under))
    };
    if terms.iter().any(|t| stale(&t)) {
        return Err(Reason::MixedRevisions);
    }
    let ended = |p: &&Proposal| {
        matches!(
            p.state,
            State::NotInEffect(Why::Withdrawn | Why::Superseded)
        ) && p.since.is_some()
            && p.terms.as_ref().is_some_and(theirs)
    };
    if proposals.iter().any(|p| ended(&p)) {
        return Err(Reason::Withdrawn);
    }
    if role.holders.is_empty() {
        return Err(Reason::NobodyHolds);
    }
    Err(Reason::NotAppointed)
}

/// The pin a lend rule names its value by: an assert's `source`, a supersession's `rationale` (eudoxia `canon`).
fn named(a: &Act) -> Option<&str> {
    let pinned = match &a.kind {
        ActKind::Assert { source, .. } => source.as_deref(),
        ActKind::Supersede { rationale, .. } => Some(rationale.as_str()),
        _ => None,
    };
    pinned.filter(|p| {
        p.strip_prefix(LEND_TERMS)
            .is_some_and(|r| r.starts_with(":sha256:"))
    })
}

/// What the record says of the house's arrangements at the time asked, apart from any one request.
struct Record {
    adoption: Adoption,
    procedure: Option<Procedure>,
    opt_in: Vec<Motion>,
    proposals: Vec<Proposal>,
    removals: Vec<Motion>,
}

/// Whether the house agreed to set limits, how it decides lend rules, and each lend rule and each removal of one
/// written by `at`, with what the house has done with it.
fn record(slice: &Slice, room: &Scope, at: i64) -> Record {
    let reading = canon_institution::adopted(&slice.acts, &slice.members, room, at);
    let adoption = match &reading {
        Ok(Adopted::Read(arrangements, _)) => Adoption::Adopted {
            at: arrangements.boundary,
        },
        Ok(Adopted::Not { .. }) => Adoption::NotAdopted,
        Err(_) => Adoption::CantTell {
            reason: Doubt::Unread,
        },
    };
    let opt_in = match &reading {
        Ok(Adopted::Read(arrangements, _)) => {
            let start: Vec<_> = arrangements.effects.iter().map(|e| &e.source).collect();
            opt_ins(slice, room, at, Some(&start))
        }
        Ok(Adopted::Not { .. }) => opt_ins(slice, room, at, None),
        Err(_) => Vec::new(),
    };
    let reader = match reading {
        Ok(Adopted::Read(arrangements, institution)) => {
            Some(Reader::new(slice, arrangements.boundary, institution))
        }
        _ => None,
    };
    let procedure = reader.as_ref().map(|r| {
        let now = r.institution.projection().procedure_at(Some(room), at);
        procedure(now.unwrap_or(&Ratify::Standing))
    });
    let held = |a: &&Act| a.ts_unix <= at;
    let acts: Vec<&Act> = slice.acts.iter().filter(held).collect();
    let mut out = Vec::new();
    for c in acts.iter().copied() {
        let Some(pinned) = named(c) else { continue };
        let about = |b: &&&Act| match &b.kind {
            ActKind::Annotation { kind, body } => {
                kind == LEND_TERMS
                    && body.get("about").and_then(Value::as_str) == Some(c.id.as_str())
            }
            _ => false,
        };
        let values: Vec<_> = acts.iter().filter(about).collect();
        let value = values.iter().find_map(|v| match &v.kind {
            ActKind::Annotation { body, .. } if pin(LEND_TERMS, body) == pinned => Some(body),
            _ => None,
        });
        let terms = value.map(|b| serde_json::from_value::<Terms>(Value::Object(b.clone())).ok());
        let placed = acts.iter().any(|s| {
            matches!(&s.kind, ActKind::Scoped { commitment, scope } if *commitment == c.id && scope == room)
        });
        let fresh = Proposal {
            rule: c.id.to_string(),
            by: key(&c.actor),
            terms: terms.clone().flatten(),
            state: State::Proposed,
            filed: None,
            since: None,
            deadline: None,
            electorate: Vec::new(),
            unanswered: Vec::new(),
            needs: None,
            refused: None,
            replaced_by: None,
        };
        // What its value lacks, apart from whether the house agreed it.
        let bad = match &terms {
            None if values.is_empty() => Some(Why::Unfinished),
            None => Some(Why::Mismatch),
            Some(None) => Some(Why::Unsupported),
            Some(Some(_)) => None,
        };
        let why = match (placed, &reader) {
            (false, _) => Some(Why::Unfinished),
            (_, None) => Some(Why::NotOptedIn),
            (_, Some(r)) if c.ts_unix <= r.boundary => Some(Why::TooEarly),
            _ => None,
        };
        let mut p = fresh.clone();
        match (why, &reader) {
            (None, Some(r)) => {
                judged(&mut p, c, room, at, (r, &acts));
                // Agreed, it shuts what it names though no surface can follow it; anything else it never was.
                p = match bad {
                    Some(bad) if p.state == State::Agreed => Proposal {
                        state: State::AgreedUnfollowable(bad),
                        ..p
                    },
                    Some(bad) => Proposal {
                        state: State::NotInEffect(bad),
                        ..fresh
                    },
                    None => p,
                };
            }
            _ => p.state = State::NotInEffect(bad.or(why).unwrap_or(Why::Unfinished)),
        }
        out.push(p);
    }
    let removals = removals(at, reader.as_ref(), &acts);
    Record {
        adoption,
        procedure,
        opt_in,
        proposals: out,
        removals,
    }
}

/// `r`, canon's procedure, as a surface says it.
pub(crate) fn procedure(r: &Ratify) -> Procedure {
    let n = |x: usize| u32::try_from(x).unwrap_or(u32::MAX);
    match r {
        Ratify::Standing => Procedure::Standing,
        Ratify::Joint { holders } => Procedure::Joint {
            people: holders.iter().filter_map(|h| key(h)).collect(),
        },
        Ratify::Threshold { approve, block } => Procedure::Threshold {
            approve: n(*approve),
            block: n(*block),
        },
        Ratify::Majority => Procedure::Majority,
        Ratify::Unanimous => Procedure::Unanimous,
        Ratify::Share(bar) => Procedure::Share {
            numerator: bar.numerator(),
            denominator: bar.denominator(),
            more_than: bar.more_than(),
        },
        Ratify::Consent { days } => Procedure::Consent { days: *days },
        Ratify::Twice { each, between } => Procedure::Twice {
            each: Box::new(procedure(each)),
            between: match between {
                Between::Days { days } => Gap::Days { days: *days },
                Between::Turnover => Gap::Turnover,
            },
        },
    }
}

/// Each requirement canon judged a request under, from its own record of its decisions: the room, its procedure,
/// and the refusal (when, by whom: an actor, or none), if it refused.
type Required = Vec<(Option<Scope>, Ratify, Option<(i64, String)>)>;

/// Canon's reading of a house that agreed to set limits, and what asking it what more yeses would do takes.
struct Reader {
    institution: Box<Institution>,
    boundary: i64,
    required: BTreeMap<String, Required>,
    /// The acts canon counted and the effects it applied, keys aside: a yes nobody wrote has no signature, and a
    /// key decides nothing else.
    log: Vec<Act>,
    effects: Vec<Effect>,
}

impl Reader {
    fn new(slice: &Slice, boundary: i64, institution: Box<Institution>) -> Self {
        let json = institution.to_json();
        let decisions = json["admissions"].as_array().into_iter().flatten();
        let required = decisions.filter_map(|d| {
            let each = d["requirements"].as_array()?.iter().map(|r| {
                let v = &r["verdict"];
                let by = || Some((v["at"].as_i64()?, v["by"].as_str()?.to_string()));
                let refused = if v["verdict"] == "refused" {
                    Some(by()?)
                } else {
                    None
                };
                let scope = r["scope"].as_str().and_then(Scope::new);
                Some((
                    scope,
                    serde_json::from_value(r["rule"].clone()).ok()?,
                    refused,
                ))
            });
            Some((
                d["source"].as_str()?.to_string(),
                each.collect::<Option<_>>()?,
            ))
        });
        let required = required.collect();
        let log: Vec<Act> = (counted(slice).into_iter())
            .filter(|a| !matches!(a.kind, ActKind::Key { .. }))
            .collect();
        let kept = |e: &&Effect| log.iter().any(|a| a.id == e.source);
        let effects = institution.effects().iter().filter(kept).cloned().collect();
        Self {
            institution,
            boundary,
            required,
            log,
            effects,
        }
    }

    /// Whether yeses now from `yes` would carry `put`, filed at `filed`, under every requirement canon judged it by.
    fn carries(
        &self,
        (put, filed): (&Act, i64),
        required: &Required,
        yes: &[&str],
        at: i64,
    ) -> bool {
        let (mut acts, mut effects) = (self.log.clone(), self.effects.clone());
        for who in yes {
            let a = Act::new(toward(&put.id), at, *who);
            effects.push(Effect {
                source: a.id.clone(),
                effective_at: at,
            });
            acts.push(a);
        }
        let Ok(view) = Projection::from_effects(&Log::from_acts(acts), &effects, at) else {
            return false;
        };
        required.iter().all(|(scope, rule, _)| {
            let p = canon_core::Proposal {
                id: &put.id,
                scope: scope.as_ref(),
                at: filed,
                actor: &put.actor,
            };
            matches!(
                view.ratify_under(rule, &p, at),
                canon_core::Verdict::Ratified { .. }
            )
        })
    }
}

/// The acts of `slice` whose signatures canon counts.
pub(crate) fn counted(slice: &Slice) -> Vec<Act> {
    let all: Vec<Act> = slice.members.iter().chain(&slice.acts).cloned().collect();
    let unverified = canon_core::sign::verify(&all).unverified;
    let counts = |a: &Act| !unverified.iter().any(|(id, _)| *id == a.id);
    all.into_iter().filter(counts).collect()
}

/// A yes to `id`, as one nobody has written yet would be.
pub(crate) fn toward(id: &ActId) -> ActKind {
    ActKind::Position {
        about: id.to_string(),
        citing: None,
        pull: canon_core::Pull::Toward,
        because: String::new(),
    }
}

/// Most people whose yeses are asked after: past it, how many more yeses carry something isn't said.
const ASKED: usize = 32;

/// How many more yeses from `pool` carry something, by `carries`, and whose: none if all of theirs wouldn't.
pub(crate) fn needs(pool: &[&str], carries: impl Fn(&[&str]) -> bool) -> Option<Needs> {
    if pool.is_empty() || pool.len() > ASKED || !carries(pool) {
        return None;
    }
    // The fewest that carry it: each left out while the rest still would.
    let mut fewest = pool.to_vec();
    for p in pool {
        let less: Vec<&str> = fewest.iter().copied().filter(|x| x != p).collect();
        if carries(&less) {
            fewest = less;
        }
    }
    if fewest.is_empty() {
        return None;
    }
    // Whose yes can be one of so few: one of them, or anyone who carries it in one's place.
    let swap = |p: &str| {
        let with = |q: &str| -> Vec<&str> {
            fewest
                .iter()
                .map(|x| if *x == q { p } else { *x })
                .collect()
        };
        fewest.iter().any(|q| carries(&with(q)))
    };
    let from = pool.iter().filter(|p| fewest.contains(p) || swap(p));
    Some(Needs {
        yeses: u32::try_from(fewest.len()).unwrap_or(u32::MAX),
        from: from.filter_map(|p| key(p)).collect(),
    })
}

/// Who of `electorate` hasn't answered `id`, `writer`'s: people only, by actor.
pub(crate) fn waiting<'a>(
    electorate: &BTreeSet<&'a str>,
    writer: &str,
    id: &ActId,
    acts: &[&Act],
) -> Vec<&'a str> {
    let answered: BTreeSet<&str> = (acts.iter())
        .filter_map(|a| match &a.kind {
            ActKind::Position { about, .. } if about == id.as_str() => Some(a.actor.as_str()),
            _ => None,
        })
        .collect();
    let waits = |a: &&&str| **a != writer && !answered.contains(**a) && key(a).is_some();
    electorate.iter().filter(waits).copied().collect()
}

pub(crate) fn keys<'a>(actors: impl IntoIterator<Item = &'a &'a str>) -> Vec<String> {
    actors.into_iter().filter_map(|a| key(a)).collect()
}

/// Who turned `id` down and why, from canon's refusal `(at, by)`: the objector it names, or else those of
/// `electorate` who said no.
pub(crate) fn refusal(
    (at, by): &(i64, String),
    electorate: &BTreeSet<&str>,
    id: &ActId,
    acts: &[&Act],
) -> Refusal {
    if let Some(by) = key(by) {
        return Refusal {
            why: Turned::Objection,
            by: alloc::vec![by],
            at: *at,
        };
    }
    let against = |a: &&&Act| match &a.kind {
        ActKind::Position { about, pull, .. } => {
            about == id.as_str()
                && *pull == canon_core::Pull::Against
                && electorate.contains(a.actor.as_str())
        }
        _ => false,
    };
    let mut by: Vec<String> = acts
        .iter()
        .filter(against)
        .filter_map(|a| key(&a.actor))
        .collect();
    by.sort();
    by.dedup();
    Refusal {
        why: if electorate.is_empty() {
            Turned::NobodyDecides
        } else {
            Turned::CantCarry
        },
        by,
        at: *at,
    }
}

/// Each agreement to set limits for `room` the older reading holds (`canon_institution::adopted`'s: canon's fold of
/// what it counts, less any undoing of such an agreement), or only those that `started` it.
fn opt_ins(slice: &Slice, room: &Scope, at: i64, started: Option<&[&ActId]>) -> Vec<Motion> {
    let all: Vec<&Act> = slice.members.iter().chain(&slice.acts).collect();
    let this =
        |a: &&&Act| matches!(&a.kind, ActKind::Ratification { scope: Some(s), .. } if s == room);
    let rooms: BTreeSet<&ActId> = all.iter().filter(this).map(|a| &a.id).collect();
    let undone = |a: &Act| match &a.kind {
        ActKind::Revert { targets: t, .. } | ActKind::Supersede { old: t, .. } => {
            t.iter().any(|t| rooms.contains(t))
        }
        _ => false,
    };
    let keep = |a: &Act| !undone(a) && !matches!(a.kind, ActKind::Key { .. });
    let kept: Vec<Act> = counted(slice).into_iter().filter(keep).collect();
    let fold = Log::from_acts(kept.clone()).derive_at(at);
    let stated: Vec<Effect> = (slice.members.iter())
        .map(|a| Effect {
            source: a.id.clone(),
            effective_at: a.ts_unix,
        })
        .collect();
    let held: Vec<&Act> = kept.iter().filter(|a| a.ts_unix <= at).collect();
    let mut out = Vec::new();
    for r in fold.ratifications() {
        if r.scope.as_ref() != Some(room) || started.is_some_and(|s| !s.contains(&&r.act)) {
            continue;
        }
        let electorate = fold.holders_at(Some(room), r.at);
        let mut m = Motion {
            act: r.act.to_string(),
            by: key(&r.actor),
            sets: Some(procedure(&r.rule)),
            rule: None,
            state: State::Proposed,
            filed: Some(r.at),
            since: None,
            deadline: None,
            electorate: keys(&electorate),
            unanswered: Vec::new(),
            needs: None,
            refused: None,
        };
        match &r.verdict {
            canon_core::Verdict::Ratified { since, .. } => {
                (m.state, m.since) = (State::Agreed, Some(*since));
            }
            canon_core::Verdict::Refused { at, by, .. } => {
                m.state = State::NotInEffect(Why::Refused);
                m.refused = Some(refusal(&(*at, by.clone()), &electorate, &r.act, &held));
            }
            _ => {
                let pool = waiting(&electorate, &r.actor, &r.act, &held);
                m.unanswered = keys(&pool);
                let ends = canon_institution::waits(&r.under, r.at, &stated);
                m.deadline = ends.into_iter().filter(|t| *t > at).min();
                m.needs = needs(&pool, |yes| {
                    let mut acts = kept.clone();
                    acts.extend(yes.iter().map(|w| Act::new(toward(&r.act), at, *w)));
                    let fold = Log::from_acts(acts).derive_at(at);
                    let carried = |q: &&canon_core::AdoptedRatify| {
                        q.act == r.act && matches!(q.verdict, canon_core::Verdict::Ratified { .. })
                    };
                    fold.ratifications().iter().any(|q| carried(&q))
                });
            }
        }
        out.push(m);
    }
    out
}

/// Each proposal in `acts` to take a lend rule away, as canon's institution reader holds it at `at`.
fn removals(at: i64, reader: Option<&Reader>, acts: &[&Act]) -> Vec<Motion> {
    let rules: BTreeSet<&ActId> = (acts.iter())
        .filter(|a| named(a).is_some())
        .map(|a| &a.id)
        .collect();
    let mut out = Vec::new();
    for r in acts.iter().copied() {
        let ActKind::Retract { target, .. } = &r.kind else {
            continue;
        };
        if !rules.contains(target) {
            continue;
        }
        let mut m = Motion {
            act: r.id.to_string(),
            by: key(&r.actor),
            sets: None,
            rule: Some(target.to_string()),
            state: State::Proposed,
            filed: None,
            since: None,
            deadline: None,
            electorate: Vec::new(),
            unanswered: Vec::new(),
            needs: None,
            refused: None,
        };
        let decision = reader.and_then(|x| {
            x.institution
                .decisions()
                .iter()
                .find(|d| *d.source() == r.id)
        });
        let (Some(reader), Some(d)) = (reader, decision) else {
            m.state = State::NotInEffect(match reader {
                None => Why::NotOptedIn,
                Some(x) if r.ts_unix <= x.boundary => Why::TooEarly,
                Some(_) => Why::OutsideRoom,
            });
            out.push(m);
            continue;
        };
        (m.filed, m.since) = (Some(d.filed), d.effective_at());
        m.state = match d.status() {
            _ if d.unsupported().is_some() => State::NotInEffect(Why::OutsideRoom),
            AdmissionState::Refused => State::NotInEffect(Why::Refused),
            AdmissionState::Proposed => State::Proposed,
            AdmissionState::Admitted => State::Agreed,
        };
        let required = reader.required.get(r.id.as_str());
        let (Some(required), None) = (required, d.unsupported()) else {
            out.push(m);
            continue;
        };
        let projection = reader.institution.projection();
        let holders =
            |(s, _, _): &(Option<Scope>, Ratify, _)| projection.holders_at(s.as_ref(), d.filed);
        let electorate: BTreeSet<&str> = required.iter().flat_map(holders).collect();
        m.electorate = keys(&electorate);
        if m.state == State::NotInEffect(Why::Refused) {
            let by = required.iter().find_map(|x| x.2.as_ref());
            m.refused = by.map(|by| refusal(by, &electorate, &r.id, acts));
        }
        if m.state == State::Proposed {
            let pool = waiting(&electorate, &r.actor, &r.id, acts);
            m.unanswered = keys(&pool);
            let effects = reader.institution.effects();
            let ends = required
                .iter()
                .flat_map(|(_, rule, _)| canon_institution::waits(rule, d.filed, effects));
            m.deadline = ends.filter(|t| *t > at).min();
            m.needs = needs(&pool, |yes| reader.carries((r, d.filed), required, yes, at));
        }
        out.push(m);
    }
    out
}

/// `p`, the lend rule `c`, as canon's institution reader holds it at `at`.
fn judged(p: &mut Proposal, c: &Act, room: &Scope, at: i64, (reader, acts): (&Reader, &[&Act])) {
    let institution = &reader.institution;
    let projection = institution.projection();
    let decision = institution.decisions().iter().find(|d| *d.source() == c.id);
    p.filed = decision.map(|d| d.filed);
    p.since = decision.and_then(|d| d.effective_at());
    let status = projection.get(&c.id).map(|k| k.status());
    p.state = match (status, decision) {
        (Some(Status::Active), _) => State::Agreed,
        (Some(Status::Superseded { .. }), _) => State::NotInEffect(Why::Superseded),
        (Some(Status::Retracted { .. }), _) => State::NotInEffect(Why::Withdrawn),
        (_, Some(d)) if d.unsupported().is_some() => State::NotInEffect(Why::OutsideRoom),
        (_, Some(d)) if d.status() == AdmissionState::Refused => State::NotInEffect(Why::Refused),
        (_, Some(d)) if d.status() == AdmissionState::Proposed => State::Proposed,
        (_, Some(_)) => State::Agreed,
        (_, None) => State::NotInEffect(Why::OutsideRoom),
    };
    if let Some(Status::Superseded { by }) = status {
        p.replaced_by = Some(by.to_string());
    }
    let Some(filed) = p
        .filed
        .filter(|_| decision.is_some_and(|d| d.unsupported().is_none()))
    else {
        return;
    };
    let electorate = projection.holders_at(Some(room), filed);
    p.electorate = keys(&electorate);
    let required = reader.required.get(c.id.as_str());
    if p.state == State::NotInEffect(Why::Refused) {
        let by = required.into_iter().flatten().find_map(|x| x.2.as_ref());
        p.refused = by.map(|by| refusal(by, &electorate, &c.id, acts));
    }
    if p.state != State::Proposed {
        return;
    }
    let pool = waiting(&electorate, &c.actor, &c.id, acts);
    p.unanswered = keys(&pool);
    p.needs = required.and_then(|req| needs(&pool, |yes| reader.carries((c, filed), req, yes, at)));
    let procedure = projection.procedure_at(Some(room), filed);
    let ends = procedure.map(|r| canon_institution::waits(r, filed, institution.effects()));
    p.deadline = ends.into_iter().flatten().filter(|t| *t > at).min();
}

/// What a surface sends: the slice, the room, the reader's clock and the question.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    slice: Slice,
    room: String,
    at: i64,
    question: Question,
}

/// [`decide`] over JSON, for a surface that holds the record as JSON (a page, an app): anything not exactly an
/// [`Asked`] is refused as [`Reason::Malformed`] before any rule is read.
pub fn decide_json(input: &str) -> String {
    // Said without where in the text it failed, which depends on how a surface wrote its JSON.
    let said = |e: serde_json::Error| e.to_string().split(" at line ").next().map(String::from);
    let asked = serde_json::from_str::<Asked>(input).map_err(said);
    let room = |a: Asked| {
        Scope::new(&a.room)
            .map(|r| (r, a))
            .ok_or(Some("not a room".to_string()))
    };
    let asked = asked.and_then(room);
    let answer = match asked {
        Ok((room, a)) => decide(&a.slice, &room, a.at, &a.question),
        Err(detail) => Answer {
            verdict: Verdict::Refused(Reason::Malformed),
            given: None,
            offer: None,
            instead: None,
            basis: Vec::new(),
            // The question as read, keys sorted, so the same question fingerprints alike whoever wrote it.
            request: hex(&serde_json::from_str::<Value>(input)
                .map_or(input.into(), |v| v.to_string())
                .into_bytes()),
            evidence: None,
            at: 0,
            recheck: Recheck::OnSourceChange,
            deadline: None,
            adoption: Adoption::CantTell {
                reason: Doubt::Unread,
            },
            procedure: None,
            opt_in: Vec::new(),
            proposals: Vec::new(),
            roles: Vec::new(),
            removals: Vec::new(),
            unreadable: Vec::new(),
            detail,
        },
    };
    serde_json::to_string(&answer).expect("an answer serializes")
}
