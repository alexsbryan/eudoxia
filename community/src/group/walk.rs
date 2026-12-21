// SPDX-License-Identifier: AGPL-3.0-or-later
//! The one walk: a request (who, the thing, the action and its amount, the jobs it is made under) answered from the
//! folded record for every authority the use needs (the owner, by its offer, and each group on the lend's path), each
//! by whether some permission it gives covers the request within its limits. The door builds its kernel question from
//! it ([`super::door`]) and a page's check projects it ([`super::check`]), so the two never answer a use otherwise.
//!
//! Which questions about a lend a group decides is the lend's own statement ([`Gives`]). By default a group decides
//! only its door (guests) and its turns (the most one asking may ask; how many guests at once). Any other kind that
//! makes the owner's offer smaller for the group's own members (fewer at once, only some members, a job's gate on an
//! action, a sanction) binds only where the lend gives that kind or the owner said yes to that act in the record, and is
//! otherwise said ([`Unbound`]), never enforced. A group the lend requires lets in only what one of its permissions
//! covers: an approval of the exact command, or a seat in a job keeping the action. Within one authority any one
//! sufficient permission will do; every required authority must say yes, and none supplies another's.
//!
//! A refusal names what is missing and who holds the decision that would change it ([`Missing`]): absence is never a
//! yes. A check that names no lend reads as every check before lends were stated: every setting the group has in force
//! binds, so it never lets in what the owner's terms would keep out.
use super::{
    Active, Amount, COMMANDS, Command, Decision, Declared, GroupLayer, GroupState, Held, Job,
    Limit, Offer, Reason, Seated, Standing, Step, ThingId, Value, View,
    door::{Comes, Lend, Sent, Using},
};
use alloc::{
    collections::{BTreeMap, BTreeSet},
    string::String,
    vec,
    vec::Vec,
};
use canon_core::Scope;
use serde::{Deserialize, Serialize};

/// Each kind of question about a lend a group's setting can decide, as the walk tells them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    AtOnce,
    NoGuests,
    Members,
    Most,
    /// A sanction on the one asking: a lower most, or a pause.
    Sanction,
    /// Who may ask an action: a job keeping it, its seats, and jobs that grant it only together.
    Job,
}

/// What a lend gives a group to decide beyond its door and its turns: every question of these kinds, and each of
/// these settings, by act. A limit that can't be read has no kind it can be told by, so it binds wherever any does.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gives {
    pub kinds: BTreeSet<Kind>,
    pub acts: BTreeSet<String>,
}

/// Each part of a setting the walk tells apart: a limit's parts by [`Kind`], a limit that can't be read, a job's.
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
    /// A handing of questions to a room ([`super::Delegates`]).
    Delegates,
}

impl From<Kind> for Part {
    fn from(k: Kind) -> Self {
        match k {
            Kind::AtOnce => Part::AtOnce,
            Kind::NoGuests => Part::NoGuests,
            Kind::Members => Part::Members,
            Kind::Most => Part::Most,
            Kind::Sanction => Part::Sanction,
            Kind::Job => Part::Job,
        }
    }
}

/// Why a part in force is said, never enforced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unenforced {
    /// The question is the owner's: the lend gives the group neither its kind nor this act, and the owner never said
    /// yes to it.
    NotGiven,
    OutsideHouse,
    NoLadder,
    /// A seat on someone outside the house when it was put: who from outside comes in is the group's door question
    /// (guests), its own to decide within the owner's offer. Seat them once they belong, or let them in as a guest.
    NotMember,
    /// The question is another room's: the group handed it to a room and this was put elsewhere, or this was put in
    /// a room the group handed other questions, or none then.
    OtherRoom,
}

/// A part of a setting a group has in force on the thing, in some reading of its record, that doesn't bind on this
/// request: said, never enforced, and why.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Unbound {
    pub group: String,
    pub act: String,
    pub part: Part,
    pub why: Unenforced,
}

/// Why a part in force binds on a lend: the group's own door or turns, the group's jobs where the lend requires it,
/// the lend giving the group that question, or the owner's yes to that act.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Because {
    /// Who comes in as a guest, and how many at once: the group's door. A setting that can't be read binds here too.
    Door,
    /// The most one asking may ask.
    Turns,
    /// Where the lend requires the group, its jobs grant, as its approvals do.
    Required,
    /// The lend gives the group this kind of question, or this act.
    Given,
    /// The owner said yes to it in the group's record.
    OwnersYes,
    /// Put in the room the group handed this question to, while it held it.
    Delegated,
}

/// A part of a setting a group has in force on the thing that binds on this request, and why.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Bound {
    pub group: String,
    pub act: String,
    pub part: Part,
    pub because: Because,
}

/// One authority's answer to a request: let in (on the decisions named, up to `most` of the amount), not and why, or
/// why it can't be known.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum Answer {
    /// Let in: on these approvals, by act (none where the group only narrows), on these seats where a job keeps the
    /// action, within these limits it binds, by act, up to `most` of the amount.
    Yes {
        by: Vec<String>,
        most: Option<i64>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        seats: Vec<Seated>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        limits: Vec<String>,
    },
    /// Kept out, by each of these, in any reading: never empty.
    No {
        why: BTreeSet<Refused>,
    },
    Unknown {
        reason: Reason,
    },
}

/// What keeps a request out of one authority.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "refused", rename_all = "snake_case")]
pub enum Refused {
    /// Where the lend requires the group: no approval in force covers the exact command, and no seat grants it.
    Unapproved,
    /// A part of a setting in force, by its act, that binds.
    Setting { act: String, part: Part },
    /// Where the group's jobs decide who may ask the action: no seat of the one asking grants it, why (in
    /// [`Reason`]'s order, the nearest), and each job revision that decides it, by act.
    Unseated {
        jobs: BTreeSet<String>,
        reason: Reason,
    },
    /// The owner's own offer.
    Offer { part: Offered },
}

/// What the owner's offer keeps out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Offered {
    /// A guest, where it welcomes none.
    Guests,
    /// An action it doesn't offer, or not in the unit it declares.
    Action,
    /// More than its most.
    Most,
    /// More people at once than it lets in.
    AtOnce,
}

/// Who holds a decision: the thing's owner, by first key, or a group, by the room that decides it there (none: its
/// main one).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "holder", rename_all = "snake_case")]
pub enum Holder {
    Owner { key: String },
    Group { group: String, room: Option<String> },
}

/// A question about a lend that one institution decides, whether or not a rule on it is in force yet.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "question", rename_all = "snake_case")]
pub enum Question {
    /// A part of the owner's offer: whom it welcomes, its actions, its most, how many at once.
    Offer { part: Offered },
    /// A kind of rule `group` may put on the thing: for those who come in as `comes`, where that changes who decides
    /// (how many at once: guests are the group's door, its own members the owner's offer).
    Rule {
        group: String,
        kind: Kind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        comes: Option<Comes>,
    },
    /// A setting of `group`'s, by act, that the lend gives it.
    Act { group: String, act: String },
    /// Where the lend requires `group`: its approval of each exact command.
    Approval { group: String },
}

/// Who decides one question about a lend, and why a group does (none: the owner's, as theirs to begin with).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Decides {
    pub question: Question,
    pub holder: Holder,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub because: Option<Because>,
}

/// Who decides every part of `lend`, from the lend alone: the owner's offer, then for each group on its path each kind
/// of rule, each act it gives, and, where it requires the group, the approval of each command. What a page draws "who
/// decides" from before any rule exists.
pub fn decides(lend: &Lend) -> Vec<Decides> {
    let owner = || Holder::Owner {
        key: lend.lender.clone(),
    };
    let parts = [
        Offered::Guests,
        Offered::Action,
        Offered::Most,
        Offered::AtOnce,
    ];
    let mut out: Vec<Decides> = (parts.into_iter())
        .map(|part| Decides {
            question: Question::Offer { part },
            holder: owner(),
            because: None,
        })
        .collect();
    let groups: BTreeSet<&String> = lend.requires.iter().chain(&lend.narrows).collect();
    // Each kind once, how many at once twice: a guest's is the group's door, a member's the owner's offer.
    let kinds = [
        (Kind::NoGuests, None),
        (Kind::AtOnce, Some(Comes::Guest)),
        (Kind::AtOnce, Some(Comes::Member)),
        (Kind::Most, None),
        (Kind::Members, None),
        (Kind::Sanction, None),
        (Kind::Job, None),
    ];
    for group in groups {
        let required = lend.requires.contains(group);
        let decided = |question, because: Option<Because>, room: Option<&str>| Decides {
            question,
            holder: match because {
                Some(_) => Holder::Group {
                    group: group.clone(),
                    room: room.map(String::from),
                },
                None => owner(),
            },
            because,
        };
        for (kind, comes) in kinds {
            let comes_as = comes.unwrap_or(Comes::Member);
            let given = Given::new(lend, group, comes_as, BTreeSet::new(), Handed::default());
            let because = match kind {
                Kind::Job => given.jobs_because("", required),
                _ => given.because("", Some(kind)),
            };
            let group = group.clone();
            out.push(decided(
                Question::Rule { group, kind, comes },
                because,
                None,
            ));
        }
        for act in lend.gives.get(group).into_iter().flat_map(|g| &g.acts) {
            let (group, act) = (group.clone(), act.clone());
            out.push(decided(
                Question::Act { group, act },
                Some(Because::Given),
                None,
            ));
        }
        if required {
            let question = Question::Approval {
                group: group.clone(),
            };
            out.push(decided(question, Some(Because::Required), Some(COMMANDS)));
        }
    }
    out
}

/// One refusal and the institution holding the decision that would let the request in.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Missing {
    pub refused: Refused,
    pub holder: Holder,
}

/// The walk's answer for a request: the owner's, each group's on the lend's path by id, each refusal with who holds
/// what would change it, and each part in force that is said, never enforced. What a page draws "why" from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Walk {
    pub owner: Answer,
    pub groups: BTreeMap<String, Answer>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing: Vec<Missing>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub said: BTreeSet<Unbound>,
    /// Each part in force that binds, and why: what a page marks as the owner's yes or the lend's gift.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub bound: BTreeSet<Bound>,
    /// Who decides every part of the lend, rule in force or not ([`decides`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decides: Vec<Decides>,
}

/// Which of a group's settings bind: every one (a check naming no lend), or those its door and turns, the lend's gift
/// and the owner's yes reach.
pub(crate) enum Given {
    Whole,
    Lend {
        /// The group's door and turns.
        floor: BTreeSet<Kind>,
        /// The kinds and acts the lend gives it.
        kinds: BTreeSet<Kind>,
        acts: BTreeSet<String>,
        /// The acts the owner said yes to.
        yes: BTreeSet<String>,
        /// What the group handed its rooms, and where and when each setting was put.
        handed: Handed,
    },
}

/// Each kind of question the group handed one of its rooms on the thing, and when, of those it decides itself; and
/// each setting's room (none: the main one) and the moment it was agreed.
#[derive(Default)]
pub(crate) struct Handed {
    rooms: Vec<(Kind, Scope, i64, Option<i64>)>,
    placed: BTreeMap<String, (Option<Scope>, i64)>,
}

impl Handed {
    /// Every handing of a question about `thing` in `state`, and every setting's room and moment.
    fn of(state: &GroupState, thing: &str) -> Self {
        let mut out = Handed::default();
        for p in &state.proposals {
            let (Some(s), Some(since)) = (&p.setting, p.since) else {
                continue;
            };
            let placed = s.scope.as_deref().and_then(Scope::new);
            out.placed.insert(p.act.clone(), (placed.clone(), since));
            let Value::Delegates(d) = &s.value else {
                continue;
            };
            if d.thing.0 != thing || !above(placed.as_ref(), &d.room) {
                continue;
            }
            let ends = (state.proposals.iter())
                .filter(|q| q.removes.as_ref() == Some(&p.act) || q.replaces.contains(&p.act))
                .filter_map(|q| q.since)
                .min();
            for k in &d.kinds {
                out.rooms.push((*k, d.room.clone(), since, ends));
            }
        }
        out
    }
    /// The room `kind` was handed to at `t`, if any.
    fn at(&self, kind: Kind, t: i64) -> Option<&Scope> {
        let holds = |(k, _, from, to): &&(Kind, Scope, i64, Option<i64>)| {
            *k == kind && *from <= t && to.is_none_or(|e| t < e)
        };
        self.rooms.iter().find(holds).map(|(_, r, ..)| r)
    }
    /// Whether `act`'s part of kind `kind` binds as its room's (some), is another room's question (none), or neither.
    fn binds(&self, act: &str, kind: Kind) -> Option<bool> {
        let (room, since) = self.placed.get(act)?;
        let inside = |r: &Scope| room.as_ref().is_some_and(|x| r.covers(x));
        match self.at(kind, *since) {
            Some(r) => Some(inside(r)),
            // Another kind put in a room once it was handed questions is that room's words; what bound before stands.
            None if (self.rooms.iter()).any(|(_, r, from, _)| *from <= *since && inside(r)) => {
                Some(false)
            }
            None => None,
        }
    }
}

/// Whether a handing put in `placed` (none: the main room) is the group's, from above the room it hands to, as canon's
/// `Scope::over` says the higher of two nested rooms decides: never the room's own, or one inside it.
fn above(placed: Option<&Scope>, room: &Scope) -> bool {
    placed.is_none_or(|p| p.over(Some(room), false) == Ok(canon_core::Decides::Placed))
}

impl Given {
    /// What `lend` lets `group` (read as `state`) decide on a request that comes as `comes`.
    pub(crate) fn of_lend(state: &GroupState, lend: &Lend, group: &str, comes: Comes) -> Self {
        let yes = owners_yes(state, &lend.lender).collect();
        Given::new(lend, group, comes, yes, Handed::of(state, &lend.resource))
    }
    /// What `lend` lets `group` decide on a request that comes as `comes`, with the owner's yes to `yes` and what the
    /// group handed its rooms: only kinds it decides itself are handed.
    fn new(lend: &Lend, group: &str, comes: Comes, yes: BTreeSet<String>, handed: Handed) -> Self {
        // The group's door and turns: guests, the most one asking may ask, and how many guests at once.
        let mut floor: BTreeSet<Kind> = [Kind::NoGuests, Kind::Most].into();
        if comes == Comes::Guest {
            floor.insert(Kind::AtOnce);
        }
        let (kinds, acts) = match lend.gives.get(group) {
            Some(g) => (g.kinds.clone(), g.acts.clone()),
            None => Default::default(),
        };
        let mut handed = handed;
        handed
            .rooms
            .retain(|(k, ..)| floor.contains(k) || kinds.contains(k));
        Given::Lend {
            floor,
            kinds,
            acts,
            yes,
            handed,
        }
    }
    /// Whether the group decides questions of `kind` itself: its door and turns, or the lend's gift.
    fn decides(&self, kind: Kind) -> bool {
        match self {
            Given::Whole => true,
            Given::Lend { floor, kinds, .. } => floor.contains(&kind) || kinds.contains(&kind),
        }
    }
    /// Whether `act`, handing questions to `room`, was put above it, by the group.
    fn handed_above(&self, act: &str, room: &Scope) -> bool {
        match self {
            Given::Whole => true,
            Given::Lend { handed, .. } => {
                (handed.placed.get(act)).is_none_or(|(r, _)| above(r.as_ref(), room))
            }
        }
    }
    /// The room the group hands `kind` to at `t`, if any.
    fn room(&self, kind: Kind, t: i64) -> Option<&str> {
        match self {
            Given::Whole => None,
            Given::Lend { handed, .. } => handed.at(kind, t).map(Scope::as_str),
        }
    }
    /// Why the part of kind `kind` of `act` is said, never enforced: another room's question, or not the group's.
    fn unbound(&self, act: &str, kind: Option<Kind>) -> Unenforced {
        match (self, kind) {
            (Given::Lend { handed, .. }, Some(k)) if handed.binds(act, k).is_some() => {
                Unenforced::OtherRoom
            }
            _ => Unenforced::NotGiven,
        }
    }
    pub(crate) fn binds(&self, act: &str, kind: Option<Kind>) -> bool {
        matches!(self, Given::Whole) || self.because(act, kind).is_some()
    }
    /// Why the part of kind `kind` (none: a setting that can't be read) of `act` binds on a lend, if it does: the
    /// group's own door and turns first, then the lend's gift, then the owner's yes.
    fn because(&self, act: &str, kind: Option<Kind>) -> Option<Because> {
        let Given::Lend {
            floor,
            kinds,
            acts,
            yes,
            handed,
        } = self
        else {
            return None;
        };
        // A question handed to a room is that room's while it held it, and none other's.
        if let Some(handed) = kind.and_then(|k| handed.binds(act, k)) {
            return handed.then_some(Because::Delegated);
        }
        let has = |set: &BTreeSet<Kind>| kind.is_some_and(|k| set.contains(&k));
        match kind {
            None => Some(Because::Door),
            Some(Kind::Most) if has(floor) => Some(Because::Turns),
            _ if has(floor) => Some(Because::Door),
            _ if acts.contains(act) || has(kinds) => Some(Because::Given),
            _ if yes.contains(act) => Some(Because::OwnersYes),
            _ => None,
        }
    }
    /// Why a job (or a together) decides who may ask, if it does: always where the lend requires the group, whose jobs
    /// then grant, as its approvals do.
    fn jobs_because(&self, act: &str, required: bool) -> Option<Because> {
        match required {
            true => Some(Because::Required),
            false => self.because(act, Some(Kind::Job)),
        }
    }
    fn jobs(&self, act: &str, required: bool) -> bool {
        matches!(self, Given::Whole) || self.jobs_because(act, required).is_some()
    }
    /// The parts of `l` (its act `act`) that bind; the rest left unset.
    pub(crate) fn of(&self, act: &str, l: &Limit) -> Limit {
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

/// Each setting `owner` said yes to in the record: they put it, or their latest answer to it is yes. The state says an
/// answer only where every reading holds it, so one not tied to their key is never theirs.
fn owners_yes<'a>(state: &'a GroupState, owner: &'a str) -> impl Iterator<Item = String> + 'a {
    let theirs = move |by: &Option<String>| by.as_deref() == Some(owner);
    (state.proposals.iter())
        .filter(move |p| {
            theirs(&p.by)
                || (p.answers.iter())
                    .filter(|a| theirs(&a.by))
                    .max_by_key(|a| a.at)
                    .is_some_and(|a| a.agrees)
        })
        .map(|p| p.act.clone())
}

/// An amount a request states: the name of its key, where a command states one, its unit and value, never converted.
pub(crate) struct Quantity<'a> {
    pub key: Option<&'a str>,
    pub unit: &'a str,
    pub value: i64,
}

/// One request: who asks (by first key; none for a guest a page asks about), how they came in, whether as the
/// thing's owner, the jobs it is made under, the action and its amount. Its time is the state's.
pub(crate) struct Request<'a> {
    pub person: Option<&'a str>,
    pub comes: Comes,
    pub owner: bool,
    pub jobs: &'a [Active],
    pub op: Option<&'a str>,
    pub amount: Option<Quantity<'a>>,
}

impl<'a> Request<'a> {
    pub(crate) fn sent(s: &'a Sent) -> Self {
        Request {
            person: Some(&s.person),
            comes: s.comes,
            owner: false,
            jobs: &s.jobs,
            op: Some(&s.verb),
            amount: (s.amount.as_ref()).map(|a| Quantity {
                key: Some(&a.name),
                unit: &a.unit,
                value: a.value,
            }),
        }
    }
}

/// What a reading's walk is told: the thing, the owner's offer, the lend where one is named, the group, which of its
/// settings bind, whether the lend requires it, and the counts the door states (none on a page, which counts nothing).
pub(crate) struct Ctx<'a> {
    pub thing: &'a ThingId,
    pub offer: &'a Offer,
    pub lend: Option<&'a Lend>,
    pub group: &'a str,
    pub given: &'a Given,
    pub required: bool,
    pub using: Option<&'a Using>,
}

/// Where in the walk a finding is made, in the order a page's check says the first: [`Reason`]'s order of judgment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Stage {
    Unreadable,
    Guests,
    Members,
    Sanctioned,
    Unsupported,
    Action,
    Units,
    Pins,
    Guest,
    Named,
    Granted,
    Over,
    Approval,
    Count,
}

/// One thing that keeps a request out: what the door refuses by (none where only a page's check stops, as a job's
/// action no job keeps), and what a page's check says of it.
pub(crate) struct Finding {
    pub stage: Stage,
    pub refused: Option<Refused>,
    pub says: Decision,
}

/// One reading's walk for one group: every finding, a count left unsaid, the least most it binds, and what let it in.
#[derive(Default)]
pub(crate) struct Judged {
    pub findings: Vec<Finding>,
    pub uncounted: bool,
    pub most: Option<i64>,
    pub by: Vec<String>,
    pub seats: Vec<Seated>,
    pub limits: Vec<String>,
    /// The parts that bind, met: the group's layer a page shows.
    pub layer: GroupLayer,
    /// The group's least most on the action in the unit asked, where it binds.
    pub least: Option<i64>,
}

fn finding(stage: Stage, refused: Option<Refused>, says: Decision) -> Finding {
    Finding {
        stage,
        refused,
        says,
    }
}

fn refuse(reason: Reason) -> Decision {
    Decision::Refused {
        reason,
        instead: None,
    }
}

fn setting(act: &str, part: Part) -> Option<Refused> {
    Some(Refused::Setting {
        act: act.into(),
        part,
    })
}

/// Whether a value for `of` (none: every thing) sets `thing`.
pub(crate) fn sets(of: Option<&ThingId>, thing: &ThingId) -> bool {
    of.is_none_or(|t| t == thing)
}

impl View {
    pub(crate) fn held(&self) -> impl Iterator<Item = (&Held, &Value)> {
        (self.settings.iter()).filter_map(|h| Some((h, h.value.as_ref()?)))
    }
    pub(crate) fn limits<'a>(
        &'a self,
        thing: &'a ThingId,
    ) -> impl Iterator<Item = (&'a Held, &'a Limit)> {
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

/// Past the least of the owner's most and the group's: refused, as over whose (the group's where it is the lower),
/// with the most that would be let in.
fn over(q: &Quantity, owner: Option<i64>, group: Option<i64>) -> Option<Decision> {
    let m = owner.into_iter().chain(group).min()?;
    (q.value > m).then(|| {
        let reason = match (group, owner) {
            (Some(g), Some(o)) if g < o => Reason::OverGroup,
            (Some(_), None) => Reason::OverGroup,
            _ => Reason::OverOwner,
        };
        let instead = Some(Amount {
            value: m,
            unit: q.unit.into(),
        });
        Decision::Refused { reason, instead }
    })
}

/// The owner's most on the action, as its offer declares it.
fn owners_most(offer: &Offer, op: &str) -> Option<i64> {
    match offer.ops.get(op) {
        Some(Declared::Amount { most, .. }) => *most,
        _ => None,
    }
}

/// The owner's own layer for `r`: guests only where it welcomes them, the action it offers in its declared unit, up to
/// its most, and no more people at once than it lets in, by the count `using` states (a page states none). Its
/// findings, whether a count it needs is unsaid, and its most.
pub(crate) fn offered(
    offer: &Offer,
    r: &Request,
    using: Option<&Using>,
    least: Option<i64>,
) -> (Vec<Finding>, bool, Option<i64>) {
    let mut out = Vec::new();
    let mut uncounted = false;
    let owner = |part| Some(Refused::Offer { part });
    if r.owner {
        return (out, false, None);
    }
    if r.comes == Comes::Guest && !offer.guests {
        out.push(Finding {
            stage: Stage::Guests,
            refused: owner(Offered::Guests),
            says: refuse(Reason::Guests),
        });
    }
    let mut most = None;
    if let Some(op) = r.op {
        match (offer.ops.get(op), &r.amount) {
            (Some(Declared::Amount { unit, most: m }), Some(q)) if *unit == q.unit => {
                most = *m;
                if let Some(says) = m.filter(|m| q.value > *m).and_then(|_| over(q, *m, least)) {
                    out.push(Finding {
                        stage: Stage::Over,
                        refused: owner(Offered::Most),
                        says,
                    });
                }
            }
            (Some(Declared::NoAmount), None) => {}
            _ => out.push(Finding {
                stage: Stage::Action,
                refused: owner(Offered::Action),
                says: refuse(Reason::Malformed),
            }),
        }
    }
    if let (Some(n), Some(u)) = (offer.at_once, using) {
        match u.everyone {
            None => uncounted = true,
            Some(c) if c > u32::from(n.get()) => out.push(Finding {
                stage: Stage::Count,
                refused: owner(Offered::AtOnce),
                says: refuse(Reason::Full),
            }),
            Some(_) => {}
        }
    }
    (out, uncounted, most)
}

/// Whether approval `c` covers `r` on `lend`: the lend's lender, resource and the action, the key's name and unit with
/// its amount in range (or neither keyed), the one asking among those named.
fn covers(c: &Command, lend: &Lend, r: &Request) -> bool {
    let key = match (&c.key, &r.amount) {
        (None, None) => true,
        (Some(k), Some(q)) => {
            q.key == Some(k.name.as_str()) && k.unit == q.unit && (k.min..=k.max).contains(&q.value)
        }
        _ => false,
    };
    c.v == 1
        && c.lender == lend.lender
        && c.resource == lend.resource
        && r.op == Some(c.verb.as_str())
        && key
        && r.person.is_some_and(|p| c.people.iter().any(|x| x == p))
}

/// One reading's walk for one group, every step in [`Stage`]'s order and none skipped, so every finding is said: what
/// can't be read, the group's door, its members, sanctions, its jobs, its mosts, its counts, and its approvals where
/// the lend requires it. Only the parts `c.given` binds are judged.
pub(crate) fn judge(v: &View, c: &Ctx, r: &Request) -> Judged {
    let thing = c.thing;
    let mut j = Judged::default();
    let held = (v.settings.iter()).filter(|h| h.standing == Standing::In);
    // A bound setting in force for the thing that can't be read keeps everyone out: never followed in part.
    for h in held.clone() {
        if h.value.is_none() && sets(h.thing.as_ref(), thing) && c.given.binds(&h.act, None) {
            let f = finding(
                Stage::Unreadable,
                setting(&h.act, Part::Unreadable),
                refuse(Reason::Unreadable),
            );
            j.findings.push(f);
        }
    }
    let limits: Vec<(&str, Limit)> = (v.limits(thing))
        .map(|(h, l)| (h.act.as_str(), c.given.of(&h.act, l)))
        .collect();
    let mut other = Vec::new();
    j.layer = GroupLayer::meet(limits.iter().map(|(_, l)| l), &mut other);
    for (act, l) in &limits {
        let bound = l.at_once.is_some() || l.no_guests || l.members.is_some() || !l.most.is_empty();
        if bound {
            j.limits.push(String::from(*act));
        }
        if l.no_guests && r.comes == Comes::Guest {
            let f = finding(
                Stage::Guests,
                setting(act, Part::NoGuests),
                refuse(Reason::Guests),
            );
            j.findings.push(f);
        }
        if let Some(p) = r.person
            && l.members.as_ref().is_some_and(|m| !m.contains(p))
        {
            let f = finding(
                Stage::Members,
                setting(act, Part::Members),
                refuse(Reason::Members),
            );
            j.findings.push(f);
        }
        // The group's own people at once, with this use: a count the door left unsaid is unknown, never none.
        if let (Some(n), Some(using)) = (l.at_once, c.using) {
            match using.ours.get(c.group) {
                None => j.uncounted = true,
                Some(&k) if k > u32::from(n.get()) => {
                    let f = finding(
                        Stage::Count,
                        setting(act, Part::AtOnce),
                        refuse(Reason::Full),
                    );
                    j.findings.push(f);
                }
                Some(_) => {}
            }
        }
    }
    // A sanction in force on the one asking for the thing: a pause keeps them out, a lower most as a limit's does.
    let sanctions = held.clone().filter_map(|h| match &h.value {
        Some(Value::Sanction(s))
            if s.thing == *thing
                && r.person == Some(s.person.as_str())
                && c.given.binds(&h.act, Some(Kind::Sanction)) =>
        {
            Some((h.act.as_str(), &s.step))
        }
        _ => None,
    });
    for (act, step) in sanctions {
        let refused = setting(act, Part::Sanction);
        match step {
            Step::Word => {}
            Step::Pause { .. } => {
                let f = finding(Stage::Sanctioned, refused, refuse(Reason::Sanctioned));
                j.findings.push(f);
            }
            Step::Lower { most, .. } => {
                let Some(m) = r.op.and_then(|op| most.get(op)) else {
                    continue;
                };
                match &r.amount {
                    Some(q) if q.unit == m.unit && q.value <= m.value => {
                        j.most = Some(j.most.map_or(m.value, |had| had.min(m.value)));
                    }
                    q => {
                        let instead = q.as_ref().filter(|q| q.unit == m.unit).map(|_| m.clone());
                        let says = Decision::Refused {
                            reason: Reason::Sanctioned,
                            instead,
                        };
                        j.findings.push(finding(Stage::Sanctioned, refused, says));
                    }
                }
            }
        }
    }
    let Some(op) = r.op else {
        return j;
    };
    // The group's most on the action: one in another unit, or with no amount stated, can't be read against it.
    let unit = r.amount.as_ref().map(|q| q.unit);
    j.least = (limits.iter())
        .filter_map(|(_, l)| l.most.get(op))
        .filter(|m| Some(m.unit.as_str()) == unit)
        .map(|m| m.value)
        .min();
    for (act, l) in &limits {
        let Some(m) = l.most.get(op) else {
            continue;
        };
        match &r.amount {
            Some(q) if q.unit == m.unit && q.value <= m.value => {
                j.most = Some(j.most.map_or(m.value, |had| had.min(m.value)));
            }
            Some(q) if q.unit == m.unit => {
                let says =
                    over(q, owners_most(c.offer, op), j.least).unwrap_or(refuse(Reason::OverGroup));
                j.findings
                    .push(finding(Stage::Over, setting(act, Part::Most), says));
            }
            _ => {
                let f = finding(
                    Stage::Units,
                    setting(act, Part::Most),
                    refuse(Reason::Unreadable),
                );
                j.findings.push(f);
            }
        }
    }
    let (granted, mut seated) = jobs(v, c, r, op, &mut j.seats);
    if c.required {
        let lend = c.lend.expect("a required group is on a lend's path");
        j.by = (held.clone())
            .filter_map(|h| match &h.value {
                Some(Value::Command(cmd)) if covers(cmd, lend, r) => Some(h.act.clone()),
                _ => None,
            })
            .collect();
        j.by.sort();
        // Any one sufficient permission: an approval covering it lets it in whatever the jobs say.
        if !j.by.is_empty() {
            seated.clear();
        } else if !granted {
            let f = finding(
                Stage::Approval,
                Some(Refused::Unapproved),
                refuse(Reason::Unapproved),
            );
            seated.push(f);
        }
    }
    j.findings.extend(seated);
    j
}

/// The jobs that decide who may ask `op` here (every one where `c.given` is whole, those the lend gives or requires
/// the group for otherwise): the active set judged whole before any grant, then whether a job keeping `op` grants it,
/// taken up; a job named in a together only with every job it names. Whether one grants it, and what keeps it out;
/// the seats it stood on into `seats`. Where no job keeps `op`, nothing here decides it: a page's whole check says
/// it can't judge that.
fn jobs(v: &View, c: &Ctx, r: &Request, op: &str, seats: &mut Vec<Seated>) -> (bool, Vec<Finding>) {
    let thing = c.thing;
    let mut out = Vec::new();
    let deciding = |h: &Held| h.standing == Standing::In && c.given.jobs(&h.act, c.required);
    let jobs: Vec<(&Held, &Job)> = v.jobs(thing).filter(|(h, _)| deciding(h)).collect();
    let keeping: Vec<(&Held, &Job)> = (jobs.iter().copied())
        .filter(|(_, j)| j.may.contains(op))
        .collect();
    if keeping.is_empty() {
        if matches!(c.given, Given::Whole) {
            out.push(Finding {
                stage: Stage::Unsupported,
                refused: None,
                says: Decision::Unknown {
                    reason: Reason::Unsupported,
                },
            });
        }
        return (false, out);
    }
    let acts = |of: &[(&Held, &Job)]| -> BTreeSet<String> {
        of.iter().map(|(h, _)| h.act.clone()).collect()
    };
    let kept = acts(&keeping);
    let unseated = |jobs: BTreeSet<String>, reason| Finding {
        stage: Stage::Granted,
        refused: Some(Refused::Unseated { jobs, reason }),
        says: refuse(reason),
    };
    if (r.jobs.iter()).any(|a| a.seat.is_none() && a.accepted.is_some()) {
        out.push(Finding {
            stage: Stage::Pins,
            ..unseated(kept.clone(), Reason::Malformed)
        });
    }
    let (Comes::Member, Some(k)) = (r.comes, r.person) else {
        out.push(Finding {
            stage: Stage::Guest,
            ..unseated(kept, Reason::NotAppointed)
        });
        return (false, out);
    };
    // The active set, whole, before any grant: each job named is one this member holds now.
    let mut witness = Vec::new();
    for a in r.jobs {
        let named: Vec<(&Held, &Job)> = (jobs.iter().copied())
            .filter(|(_, j)| j.name == a.job)
            .collect();
        let each: Vec<Result<Vec<Seated>, Reason>> =
            named.iter().map(|j| standing(v, *j, k, Some(a))).collect();
        match each.iter().find_map(|r| r.as_ref().ok()) {
            Some(s) => witness.extend(s.iter().cloned()),
            None => {
                let why: Vec<Reason> = each.iter().filter_map(|r| r.clone().err()).collect();
                let reason = if why.is_empty() {
                    Reason::NotAppointed
                } else {
                    nearest(&why)
                };
                let jobs = if named.is_empty() { kept } else { acts(&named) };
                out.push(Finding {
                    stage: Stage::Named,
                    ..unseated(jobs, reason)
                });
                return (false, out);
            }
        }
    }
    // Any one job keeping it grants it, taken up; a job named in a `together` only with every job it names.
    let named = |j: &Job| r.jobs.iter().find(|a| a.job == j.name);
    let took = |j: (&Held, &Job)| standing(v, j, k, named(j.1));
    let mut why = Vec::new();
    let mut granted = false;
    for &(h, j) in &keeping {
        let alone = took((h, j));
        let together = v.held().filter_map(|(t, x)| match x {
            Value::Together(x)
                if t.standing == Standing::In
                    && c.given.jobs(&t.act, c.required)
                    && x.op == op
                    && sets(x.thing.as_ref(), thing) =>
            {
                Some(x)
            }
            _ => None,
        });
        let with: Vec<&String> = together
            .filter(|x| x.jobs.contains(&j.name))
            .flat_map(|x| &x.jobs)
            .collect();
        let mut all = vec![alone];
        for name in with.into_iter().filter(|n| **n != j.name) {
            let each: Vec<_> = (jobs.iter())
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
    if !granted {
        out.push(unseated(kept, nearest(&why)));
        return (false, out);
    }
    witness.sort();
    witness.dedup();
    *seats = witness;
    (true, out)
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
                .map(|s| vec![seated(s)])
                .or_else(|| implied.then(|| vec![seated(held[0])]))
                .ok_or(Reason::StaleActivation),
            Some(_) => Ok(held.iter().map(|s| seated(s)).collect()),
            None if implied => Ok(vec![seated(held[0])]),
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

/// What a page's check says of one reading: the first finding of the owner's or the group's, in [`Stage`]'s order,
/// or let in under the layers that bind, on the seats the request stood on.
pub(crate) fn project(owner: &[Finding], j: &Judged, offer: &Offer) -> Decision {
    match owner.iter().chain(&j.findings).min_by_key(|f| f.stage) {
        Some(f) => f.says.clone(),
        None => Decision::Permit {
            layers: super::Layers {
                owner: offer.clone(),
                group: j.layer.clone(),
                basis: Vec::new(),
            },
            witness: j.seats.clone(),
        },
    }
}

/// One reading's answer for the door: kept out by whatever it found, then unknown where a count is unsaid, then let
/// in on what permitted it.
fn answered(j: Judged) -> Answer {
    let why: BTreeSet<Refused> = j.findings.into_iter().filter_map(|f| f.refused).collect();
    if !why.is_empty() {
        return Answer::No { why };
    }
    if j.uncounted {
        return Answer::Unknown {
            reason: Reason::Uncounted,
        };
    }
    Answer::Yes {
        by: j.by,
        most: j.most,
        seats: j.seats,
        limits: j.limits,
    }
}

/// What can't be known in `state` that shuts its answer on `thing`: where the lend requires the group, what hides its
/// approvals too. A check naming no lend reads only what shuts the thing's settings.
pub(crate) fn shut(
    state: &GroupState,
    thing: &ThingId,
    given: &Given,
    required: bool,
) -> Option<Reason> {
    let shuts = |u: &&super::Unknown| match given {
        Given::Whole => !u.commands && sets(u.thing.as_ref(), thing),
        Given::Lend { .. } => (required && u.commands) || sets(u.thing.as_ref(), thing),
    };
    state.unknown.iter().filter(shuts).map(|u| u.reason).min()
}

/// `state`'s answer for `group` to `sent` on `lend`: what every reading of its record answers, unknown where they
/// differ or where something it rests on can't be known.
pub fn answer(state: &GroupState, lend: &Lend, sent: &Sent, group: &str) -> Answer {
    let thing = ThingId(lend.resource.clone());
    let required = lend.requires.contains(group);
    let given = Given::of_lend(state, lend, group, sent.comes);
    if let Some(reason) = shut(state, &thing, &given, required) {
        return Answer::Unknown { reason };
    }
    let r = Request::sent(sent);
    let c = Ctx {
        thing: &thing,
        offer: &lend.offer,
        lend: Some(lend),
        group,
        given: &given,
        required,
        using: Some(&sent.using),
    };
    let each: Vec<Answer> = (state.views.iter())
        .map(|v| answered(judge(v, &c, &r)))
        .collect();
    let Some(first) = each.first() else {
        return Answer::Unknown {
            reason: Reason::Limit,
        };
    };
    // Readings that all let it in, all keep it out, or all can't count it answer alike, whichever terms each rests
    // on; one keeping it out where another can't count it is unsure.
    let kind = |a: &Answer| core::mem::discriminant(a);
    if each.iter().any(|a| kind(a) != kind(first)) {
        return Answer::Unknown {
            reason: Reason::Unsure,
        };
    }
    match first {
        Answer::Yes { .. } => {
            let (mut by, mut seats, mut limits, mut most) = (vec![], vec![], vec![], None::<i64>);
            for a in &each {
                if let Answer::Yes {
                    by: b,
                    most: m,
                    seats: s,
                    limits: l,
                } = a
                {
                    by.extend(b.iter().cloned());
                    seats.extend(s.iter().cloned());
                    limits.extend(l.iter().cloned());
                    most = m.map_or(most, |m| Some(most.map_or(m, |had| had.min(m))));
                }
            }
            for v in [&mut by, &mut limits] {
                v.sort();
                v.dedup();
            }
            seats.sort();
            seats.dedup();
            Answer::Yes {
                by,
                most,
                seats,
                limits,
            }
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

/// Each part of a setting `state` has in force on `lend`'s thing, for `group` on a request that comes as `comes`: those
/// that don't bind (a limit's parts, a sanction and a job, its seats and togethers with it, the lend leaves with the
/// owner; a setting put outside the house; a sanction with no ladder), and those that do, each with why. An approval is
/// read wherever the group is required and lets in nothing more where it only narrows, so it is in neither.
fn said(
    state: &GroupState,
    lend: &Lend,
    group: &str,
    comes: Comes,
) -> (BTreeSet<Unbound>, BTreeSet<Bound>) {
    let thing = ThingId(lend.resource.clone());
    let given = Given::of_lend(state, lend, group, comes);
    let required = lend.requires.contains(group);
    let (mut out, mut bound) = (BTreeSet::new(), BTreeSet::new());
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
            if !sets(at, &thing) {
                continue;
            }
            use Unenforced::NotGiven;
            let parts: Vec<(Part, Option<Because>, Unenforced)> = match &h.value {
                _ if h.standing == Standing::Outside => {
                    vec![(Part::OutsideHouse, None, Unenforced::OutsideHouse)]
                }
                Some(Value::Seat(_)) if h.standing == Standing::Said => {
                    vec![(Part::Seat, None, Unenforced::NotMember)]
                }
                _ if h.standing == Standing::Said => {
                    vec![(Part::NoLadder, None, Unenforced::NoLadder)]
                }
                None => vec![(Part::Unreadable, given.because(&h.act, None), NotGiven)],
                Some(Value::Delegates(d)) if !given.handed_above(&h.act, &d.room) => {
                    vec![(Part::Delegates, None, Unenforced::OtherRoom)]
                }
                Some(Value::Delegates(d)) => match d.kinds.iter().all(|k| given.decides(*k)) {
                    true => vec![],
                    false => vec![(Part::Delegates, None, NotGiven)],
                },
                Some(Value::Limit(l)) => [
                    (l.at_once.is_some(), Kind::AtOnce),
                    (l.no_guests, Kind::NoGuests),
                    (l.members.is_some(), Kind::Members),
                    (!l.most.is_empty(), Kind::Most),
                ]
                .into_iter()
                .filter(|(set, _)| *set)
                .map(|(_, k)| {
                    (
                        k.into(),
                        given.because(&h.act, Some(k)),
                        given.unbound(&h.act, Some(k)),
                    )
                })
                .collect(),
                Some(Value::Job(_)) => {
                    let why = given.unbound(&h.act, Some(Kind::Job));
                    vec![(Part::Job, given.jobs_because(&h.act, required), why)]
                }
                Some(Value::Seat(s)) => {
                    let why = given.unbound(&s.job, Some(Kind::Job));
                    vec![(Part::Seat, given.jobs_because(&s.job, required), why)]
                }
                Some(Value::Together(_)) => {
                    vec![(
                        Part::Together,
                        given.jobs_because(&h.act, required),
                        NotGiven,
                    )]
                }
                Some(Value::Sanction(s)) if s.step != Step::Word => {
                    let bound = given.because(&h.act, Some(Kind::Sanction));
                    let why = given.unbound(&h.act, Some(Kind::Sanction));
                    vec![(Part::Sanction, bound, why)]
                }
                Some(
                    Value::Command(_) | Value::Sanction(_) | Value::Repair(_) | Value::Ladder(_),
                ) => vec![],
            };
            for (part, because, why) in parts {
                let (group, act) = (group.into(), h.act.clone());
                match because {
                    Some(because) => bound.insert(Bound {
                        group,
                        act,
                        part,
                        because,
                    }),
                    None => out.insert(Unbound {
                        group,
                        act,
                        part,
                        why,
                    }),
                };
            }
        }
    }
    (out, bound)
}

/// Who holds the decision `r` names, for `group` (read as `state`) on `lend`: the owner, for its offer; the group's
/// commands room, for an approval; the room a setting or the job deciding the action was put in.
fn holder(state: &GroupState, lend: &Lend, group: &str, r: &Refused) -> Holder {
    let room = |act: &str| {
        (state.proposals.iter())
            .find(|p| p.act == act)
            .and_then(|p| p.setting.as_ref()?.scope.clone())
    };
    let group = |room| Holder::Group {
        group: group.into(),
        room,
    };
    match r {
        Refused::Offer { .. } => Holder::Owner {
            key: lend.lender.clone(),
        },
        Refused::Unapproved => group(Some(String::from(COMMANDS))),
        Refused::Setting { act, .. } => group(room(act)),
        Refused::Unseated { jobs, .. } => group(jobs.iter().find_map(|j| room(j))),
    }
}

/// The walk for `sent` on `lend`: the owner's answer by its offer, then each group on the lend's path by `states` (a
/// group with no state here is missing, never a yes), each refusal with who holds what would change it, and what is
/// said, never enforced.
pub fn walk(lend: &Lend, states: &BTreeMap<String, GroupState>, sent: &Sent) -> Walk {
    let r = Request::sent(sent);
    let (found, uncounted, most) = offered(&lend.offer, &r, Some(&sent.using), None);
    let owner = answered(Judged {
        findings: found,
        uncounted,
        most,
        ..Judged::default()
    });
    let mut missing = Vec::new();
    if let Answer::No { why } = &owner {
        missing.extend(why.iter().map(|w| Missing {
            refused: w.clone(),
            holder: Holder::Owner {
                key: lend.lender.clone(),
            },
        }));
    }
    let mut groups = BTreeMap::new();
    let (mut told, mut bound) = (BTreeSet::new(), BTreeSet::new());
    for group in lend.requires.iter().chain(&lend.narrows) {
        if groups.contains_key(group) {
            continue;
        }
        let answer = match states.get(group) {
            Some(state) => {
                let (unbound, binding) = said(state, lend, group, sent.comes);
                told.extend(unbound);
                bound.extend(binding);
                let a = answer(state, lend, sent, group);
                if let Answer::No { why } = &a {
                    missing.extend(why.iter().map(|w| Missing {
                        refused: w.clone(),
                        holder: holder(state, lend, group, w),
                    }));
                }
                a
            }
            None => Answer::Unknown {
                reason: Reason::Incomplete,
            },
        };
        groups.insert(group.clone(), answer);
    }
    Walk {
        owner,
        groups,
        missing,
        said: told,
        bound,
        decides: handed(decides(lend), lend, states),
    }
}

/// `said` with each question a group handed one of its rooms named as that room's, as the group's state now reads.
fn handed(
    mut said: Vec<Decides>,
    lend: &Lend,
    states: &BTreeMap<String, GroupState>,
) -> Vec<Decides> {
    for d in &mut said {
        let Question::Rule { group, kind, comes } = &d.question else {
            continue;
        };
        let (Some(state), Some(Because::Door | Because::Turns | Because::Given)) =
            (states.get(group), d.because)
        else {
            continue;
        };
        let given = Given::of_lend(state, lend, group, comes.unwrap_or(Comes::Member));
        if let Some(room) = given.room(*kind, state.at) {
            let room = Some(String::from(room));
            d.holder = Holder::Group {
                group: group.clone(),
                room,
            };
            d.because = Some(Because::Delegated);
        }
    }
    said
}
