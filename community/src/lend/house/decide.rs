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
use super::{Field, LEND_TERMS, Offer, Terms, narrow};
use alloc::{
    boxed::Box,
    collections::BTreeSet,
    string::{String, ToString},
    vec::Vec,
};
use canon_core::{Act, ActId, ActKind, Between, Ratify, Scope, Status};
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
    /// A member, by their first key.
    Member(String),
    /// A guest of a member's visit.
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
}

/// One governed operation as its app declares it on the lend: its name, the amount asked in the declared unit at an
/// exact integer scale, and whether the app lets a lower amount run in its place. No house rule governs operations
/// yet, so a question naming one is [`Reason::Unsupported`]; the shape is fixed now so adding them breaks no caller.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Operation {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<Amount>,
    pub adjust: Adjust,
}

/// An amount at an exact integer scale, never a float: `celsius` 260, not 260.0.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Amount {
    pub value: i64,
    pub unit: String,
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
    /// The house doesn't open the lend to guests.
    Guests,
    /// The house names who may use the lend, and not this member.
    Members,
    /// As many as the house lets use it at once already are.
    Full,
    /// A question this build can't judge yet: an operation within the lend, before any house rule governs one.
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
}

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
    /// The lender's offer as the house narrows it, once its rules were read.
    pub offer: Option<Offer>,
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
    pub proposals: Vec<Proposal>,
    /// The rules in force a [`Reason::Unreadable`] refusal stands on, by id.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unreadable: Vec<String>,
    /// What canon said when it refused the record: for a log, never for people.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

fn hex(bytes: &[u8]) -> String {
    canon_core::id::digest_hex(bytes)
}

/// A person's first key from canon's actor; none for the house itself or anyone not a person.
fn key(actor: &str) -> Option<String> {
    actor.strip_prefix("human:").map(ToString::to_string)
}

/// The record's evidence, as a set: every act's id, canon digest and signature, and whether the chains were whole.
fn evidence(slice: &Slice) -> String {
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

fn read(slice: &Slice, room: &Scope, at: i64, lend: &str) -> Read {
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
        // A value this build can't read is never enforced in part: it shuts the lend it names, or every lend.
        let other = (v.body.get("lend").and_then(Value::as_str)).is_some_and(|n| n != lend);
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
        answers
            .iter()
            .all(|b| (b.verdict, &b.offer) == (a.verdict, &a.offer))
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
const READINGS: usize = 64;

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
            ..self.clone()
        }
    }
}

/// Each lend rule as every reading holds it: as it is where all hold it alike, [`State::Unsure`] where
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
    let read = read(slice, room, at, &question.lend);
    let mut unreadable = Vec::new();
    let (verdict, offer, basis, recheck, detail) = match read {
        Err((verdict, detail, rules)) => {
            unreadable = rules;
            (verdict, None, Vec::new(), Recheck::OnSourceChange, detail)
        }
        Ok((agreed, terms)) => {
            let values: Vec<_> = terms.iter().map(|(t, _)| t.clone()).collect();
            let n = narrow(&question.offer, &question.lend, &values);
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
            (verdict, Some(n.offer), basis, agreed.recheck(), None)
        }
    };
    let verdict = match question.who {
        Who::Lender => Verdict::Inapplicable,
        _ if question.operation.is_some() => Verdict::Unknown(Reason::Unsupported),
        _ => verdict,
    };
    if verdict != Verdict::Refused(Reason::Unreadable) {
        unreadable.clear();
    }
    let Record {
        adoption,
        procedure,
        proposals,
    } = record(slice, room, at);
    // A hole in a chain of a house that writes rules may hide the agreement itself, or an earlier one.
    let adoption = match adoption {
        _ if !slice.complete && !slice.acts.is_empty() => Adoption::CantTell {
            reason: Doubt::Incomplete,
        },
        a => a,
    };
    let waits = proposals.iter().filter(|p| p.state == State::Proposed);
    Answer {
        verdict,
        offer,
        basis,
        request: hex(&request),
        evidence: Some(evidence(slice)),
        at,
        recheck,
        deadline: waits.filter_map(|p| p.deadline).min(),
        adoption,
        procedure,
        proposals,
        unreadable,
        detail,
    }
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
    proposals: Vec<Proposal>,
}

/// Whether the house agreed to set limits, how it decides lend rules, and each lend rule written by `at` with what
/// the house has done with it.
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
    let reader = match reading {
        Ok(Adopted::Read(arrangements, institution)) => Some(Reader {
            institution,
            boundary: arrangements.boundary,
        }),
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
    Record {
        adoption,
        procedure,
        proposals: out,
    }
}

/// `r`, canon's procedure, as a surface says it.
fn procedure(r: &Ratify) -> Procedure {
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

/// Canon's reading of a house that agreed to set limits, from when it did.
struct Reader {
    institution: Box<Institution>,
    boundary: i64,
}

/// Who of `electorate` hasn't answered `id`, `writer`'s: people only, by actor.
fn waiting<'a>(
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

fn keys<'a>(actors: impl IntoIterator<Item = &'a &'a str>) -> Vec<String> {
    actors.into_iter().filter_map(|a| key(a)).collect()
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
    let Some(filed) = p
        .filed
        .filter(|_| decision.is_some_and(|d| d.unsupported().is_none()))
    else {
        return;
    };
    let electorate = projection.holders_at(Some(room), filed);
    p.electorate = keys(&electorate);
    if p.state != State::Proposed {
        return;
    }
    let pool = waiting(&electorate, &c.actor, &c.id, acts);
    p.unanswered = keys(&pool);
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
            offer: None,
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
            proposals: Vec::new(),
            unreadable: Vec::new(),
            detail,
        },
    };
    serde_json::to_string(&answer).expect("an answer serializes")
}
