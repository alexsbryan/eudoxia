// SPDX-License-Identifier: AGPL-3.0-or-later
//! A group's record as [`fold`](super::fold) reads it: the group's admitted entries, who stood when and what the
//! carrier knows is missing, turned into canon's acts by first key. Every surface hands its raw record here, so the
//! door, the Group rules page and an app read one group alike; a carrier keeps only its own live state and I/O.
//!
//! Ported from svrngs crates/svrngs-node/src/door/house.rs@052c72d04 (working tree, sha256 7511b033…5167), behaviour
//! kept: `membership`, `speaker`, `counted`, `refs` (and apps/canon/refs.txt), `Lined`, `acts`, `absent`, `writer` and
//! `slice`. What this adds is only said, never judged: why each entry isn't counted, its first key, and what an unsure
//! one could name, which the page shows (svrngs apps/canon/house.js `recorded`, `lined`, `entries`).
use alloc::{
    boxed::Box,
    collections::{BTreeMap, BTreeSet},
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};
use canon_core::{Act, ActId, ActKind, Scope};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// When a founder's say begins, before every recorded entry; an entry dated at or before it is not counted.
pub const FOUNDED_AT: i64 = 1;
/// What an entry's act holds that canon builds and the record never gives.
const ENVELOPE: [&str; 6] = ["id", "v", "ts_unix", "actor", "refs", "sig"];
/// The `refs` a page writes beside an act whose references are canon's ids by first key.
pub const KEYED: u64 = 2;
/// Most readings of one entry kept: past `fold`'s own most, which then holds every question unsure.
const READINGS: usize = 65;
/// The annotation kind an older page wrote a lend's value as, naming its rule by `about` ([`refs`]).
const LEND_TERMS: &str = "svrngs.lend-terms/1";
/// Each canon act's fields that name other acts by id (canon-core act.rs `ActKind`), one act a row: its op, then each
/// such field; a lend value names its rule by `about` ([`refs`]). Ported from svrngs apps/canon/refs.txt.
const REFS: [(&str, &[&str]); 14] = [
    ("assert", &["from"]),
    ("supersede", &["old"]),
    ("retract", &["target"]),
    ("horizon", &["target"]),
    ("accept", &["a", "b"]),
    ("dismiss", &["a", "b"]),
    ("revert", &["targets"]),
    ("position", &["about", "citing"]),
    ("decided", &["about", "citing"]),
    ("scoped", &["commitment"]),
    ("rank", &["commitment"]),
    ("silence", &["about"]),
    ("draw_secret", &["commit"]),
    ("draw_reveal", &["commit"]),
];

/// What a carrier verified of a group's record: its entries past admission in their total order, who stood when, and
/// what it knows is missing or doubled. The shapes are the ones svrngs hands a page (contract/svrngs.yaml `Entry`,
/// `Span`), so a carrier passes its record as it holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    /// The group, whose house acts as `house:<group>`.
    pub group: String,
    /// The `app` a House rules entry's payload carries.
    pub app: String,
    pub entries: Vec<Entry>,
    pub spans: Vec<Span>,
    /// What the carrier knows its copy lacks or holds twice; a page that sees no chain gives none.
    #[serde(default)]
    pub gaps: Vec<RecordGap>,
}

/// One entry past admission, as a carrier hands it to an app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// What a correction names.
    pub id: String,
    /// The key that signed it.
    pub actor: String,
    /// Whose key it is, by name: a name two may share.
    pub person: String,
    /// That person's first key, the same from each of their devices; none from a carrier before keys.
    #[serde(default)]
    pub person_key: Option<String>,
    /// Its place in its signer's own order.
    pub seq: u64,
    pub ts_unix: i64,
    /// The entry it replaces or voids, already applied.
    #[serde(default)]
    pub corrects: Option<String>,
    /// Carried as the carrier says it, never read: a correction is read from `corrects`.
    #[serde(default)]
    pub voided: bool,
    /// What it says; none from a correction that only voids.
    #[serde(default)]
    pub payload: Option<Value>,
    /// Whom its writer said it was for, as written and never checked.
    #[serde(default)]
    pub on_behalf_of: Option<String>,
}

/// One person's time in the group, each end in seconds or none: a founder's start, or still standing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Span {
    pub person: String,
    pub joined: Option<i64>,
    pub left: Option<i64>,
    pub person_key: String,
}

/// What a carrier knows of its copy that bears on a house: a part missing, an entry not following its writer's last,
/// one place in a writer's order used twice, or an entry held but refused.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "gap", rename_all = "snake_case", deny_unknown_fields)]
pub enum RecordGap {
    /// `actor`'s entries `from` to `to` have not arrived.
    SequenceHole { actor: String, from: u64, to: u64 },
    /// `actor`'s entry `id` at `seq` does not follow the one before it held here.
    WrongPrevious { id: String, actor: String, seq: u64 },
    /// `actor` used `seq` for each of `ids`.
    SequenceFork {
        actor: String,
        seq: u64,
        ids: Vec<String>,
    },
    /// Entry `id` is held but not admitted: its writer's newest entry is still here.
    Refused { id: String, actor: String },
}

/// Whose record a house's answer waits on: a part known missing, or two versions of one entry, by the writer's name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "whose", content = "name", rename_all = "snake_case")]
pub enum Whose {
    Nobody,
    Missing(String),
    Forked(String),
}

/// Why a House rules entry is not counted as one act: said, never decided on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Uncounted {
    /// Not an act, a way of naming acts this build doesn't read, or not one of canon's acts.
    Unreadable,
    /// Dated at or before the house began.
    BeforeHouse,
    /// Written for its writer, whose first key the carrier doesn't say.
    NoKey,
    /// Written for someone of a name nobody here had by its time.
    NobodyNamed,
    /// Written for someone of a name more than one person here had by its time.
    SeveralNamed,
    /// Its act speaks as someone other than whom it was written for.
    NotItsWriter,
    /// It gives or takes a say in the house, which only joining or leaving does.
    Membership,
    /// It undoes who is in the house, which only joining or leaving does.
    UndoesMembership,
    /// A correction of an entry that is no act, or by someone it can't name.
    NothingUndone,
}

/// Why the fold sets aside an act the record reads as counted, before canon reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Aside {
    /// Its signature, or the key act it is, doesn't count by canon's own check (canon-core `sign::verify`).
    Unverified,
    /// An answer dated at or before what it answers: no answer at all.
    Early,
    /// It undoes a procedure, which only adopting another does.
    UndoesProcedure,
    /// Dated after the moment read.
    Ahead,
    /// Set aside in some readings of the record and not in others.
    Unsure,
    /// A setting its author placed, in the same second (canon's `scoped`), in a room its words don't name; or that
    /// placement.
    PlacedElsewhere,
}

/// Why an act canon reads binds nothing here: words, never put to the group.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoEffect {
    /// A setting put in a scope nobody in the house holds.
    OutsideHouse,
    /// A setting, or its removal, put by someone not holding its scope then.
    NotHolder,
    /// A sanction on someone not a member when it was put.
    NotMember,
    /// A sanction for a breach dated after it was put.
    BreachLater,
}

/// How one House rules entry or correction was read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "read", rename_all = "snake_case")]
pub enum Reading {
    /// Counted as this act, in the slice's `acts`.
    Counted {
        act: Act,
    },
    /// Names something more than one act here has been: each reading is in the slice's `unsure`, and `could` is every
    /// act it could name, none of which is decided while it is.
    Unsure {
        readings: Vec<Act>,
        could: Vec<String>,
    },
    /// Part of a writer's record from a fork on, in the slice's `unsure` as it may or may not be.
    Forked,
    /// Not tied to one key by its own (it says none, or is written for another): in the slice's `unsure` as this act
    /// of whom it names, and as absent, so a question both answer alike is answered and any other waits.
    Unbound {
        act: Act,
    },
    Uncounted {
        why: Uncounted,
    },
    /// Read as this act, which the fold sets aside before canon: it does nothing ([`super::GroupState::entries`]).
    SetAside {
        act: Act,
        why: Aside,
    },
    /// Read as this act, which canon reads and the group takes as words: it binds nothing here.
    NoEffect {
        act: Act,
        why: NoEffect,
    },
}

/// One entry as read: the record's id, the first key of whom it speaks for when that can be told, and how it reads.
// No deny_unknown_fields: serde can't read it back beside a flattened field, and a state carries these back to check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntryRead {
    pub id: String,
    pub key: Option<String>,
    #[serde(flatten)]
    pub reading: Reading,
}

/// A record read: what `fold` reads, whose record it waits on, each writer with a part missing between verified
/// entries, and each House rules entry and correction as read, in the record's order.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Read {
    pub slice: Slice,
    pub whose: Whose,
    pub between: Vec<String>,
    pub entries: Vec<EntryRead>,
}

/// canon's actor for the person whose first key is `key`.
fn human(key: &str) -> String {
    format!("human:{key}")
}

/// `op`, a grant or a withdrawal of a say in `room`, to `holder`, as canon reads it.
fn say(op: &str, holder: &str, room: &Scope) -> ActKind {
    let act = serde_json::json!({ "op": op, "holder": holder, "scope": room.as_str() });
    serde_json::from_value(act).expect("a grant or its undoing of a say is an act")
}

/// Who stood when, as the house's grants of a say; `who` names each: first key, or the old name.
///
/// Each person's spans are joined into the stretches they stood, so no grant and withdrawal of one person ever share a
/// second: canon orders acts in one second by id, made from keys, and who stood must not hang on how keys sort.
fn membership(group: &str, spans: &[Span], room: &Scope, who: fn(&Span) -> &str) -> Vec<Act> {
    let house = format!("house:{group}");
    let mut acts = vec![Act::new(say("grant", &house, room), 0, &house)];
    for (who, stood) in stretches(spans, who) {
        let who = human(who);
        for (from, until) in stood {
            acts.push(Act::new(say("grant", &who, room), from, &house));
            let left = until.map(|at| Act::new(say("withdraw", &who, room), at, &house));
            acts.extend(left);
        }
    }
    acts
}

/// The stretches one person stood: from, until (none: still).
type Stood = Vec<(i64, Option<i64>)>;

/// Each person `who` names, in the order first spanned, with the stretches they stood, apart and in order. A span
/// starting when or before another ends continues it; one ending when or before it starts holds nothing.
fn stretches(spans: &[Span], who: fn(&Span) -> &str) -> Vec<(&str, Stood)> {
    let mut out: Vec<(&str, Stood)> = Vec::new();
    for s in spans {
        let span = (s.joined.unwrap_or(FOUNDED_AT), s.left);
        if span.1.is_some_and(|until| until <= span.0) {
            continue;
        }
        match out.iter_mut().find(|(w, _)| *w == who(s)) {
            Some((_, stood)) => stood.push(span),
            None => out.push((who(s), alloc::vec![span])),
        }
    }
    for (_, stood) in &mut out {
        stood.sort();
        let mut joined: Stood = Vec::new();
        for (from, until) in stood.drain(..) {
            match joined.last_mut() {
                Some((_, last)) if last.is_none_or(|l| from <= l) => {
                    *last = last.zip(until).map(|(l, u)| l.max(u));
                }
                _ => joined.push((from, until)),
            }
        }
        *stood = joined;
    }
    out
}

fn key(s: &Span) -> &str {
    &s.person_key
}

fn name(s: &Span) -> &str {
    &s.person
}

/// Whom `e` speaks for: its writer's key; or, for older records only (admission hands on none signed for another),
/// that name's one joined person.
fn speaker<'a>(e: &'a Entry, spans: &'a [Span]) -> Result<&'a str, Uncounted> {
    let named = (e.on_behalf_of.as_deref()).filter(|n| *n != e.person);
    let Some(named) = named else {
        return e.person_key.as_deref().ok_or(Uncounted::NoKey);
    };
    joined_one(named, e.ts_unix, spans)?.ok_or(Uncounted::NobodyNamed)
}

/// The one person named `named` who had joined by `ts`: none, or several as an error; the one place both readers ask.
/// A person is their key: one who left and joined again is one, however many spans say so.
fn joined_one<'a>(named: &str, ts: i64, spans: &'a [Span]) -> Result<Option<&'a str>, Uncounted> {
    let joined = |s: &&Span| s.joined.unwrap_or(FOUNDED_AT) <= ts;
    let keys: BTreeSet<&str> = spans
        .iter()
        .filter(|s| name(s) == named)
        .filter(joined)
        .map(key)
        .collect();
    let mut keys = keys.into_iter();
    match (keys.next(), keys.next()) {
        (one, None) => Ok(one),
        _ => Err(Uncounted::SeveralNamed),
    }
}

/// Whom `e` is counted as, and whether its own key ties it there: its writer's first key, written for its writer;
/// else the one joined person of the name it is written for (its writer's own, where it says no key), never tied.
fn attributed<'a>(e: &'a Entry, spans: &'a [Span]) -> Result<(&'a str, bool), Uncounted> {
    let other = (e.on_behalf_of.as_deref()).filter(|n| *n != e.person);
    if let (None, Some(k)) = (other, e.person_key.as_deref()) {
        return Ok((k, true));
    }
    match joined_one(other.unwrap_or(&e.person), e.ts_unix, spans)? {
        Some(one) => Ok((one, false)),
        None if other.is_none() => Err(Uncounted::NoKey),
        None => Err(Uncounted::NobodyNamed),
    }
}

/// How an entry names acts: by ids a page before keys made from names, or by first key, marked [`KEYED`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Refs {
    Named,
    Keyed,
}

/// A House rules entry counted, before canon's id is made.
struct Kept {
    /// The record's entry it was read from.
    id: String,
    ts: i64,
    /// canon's actor as pages before keys made it, the person's name: what an old reference's id was made from.
    before: String,
    /// canon's actor, the person's first key.
    actor: String,
    /// Whether its own key ties it to `actor`.
    tied: bool,
    refs: Refs,
    act: Map<String, Value>,
}

/// Whether `e` is a House rules entry: its payload's `app`. Its kind is checked as it is counted.
pub(crate) fn rules(e: &Entry, app: &str) -> bool {
    (e.payload.as_ref()).is_some_and(|p| p.get("app").and_then(Value::as_str) == Some(app))
}

/// A House rules entry as canon's act by its writer, unsigned as its carrier vouches; or why it is not counted, none
/// for an entry that isn't House rules'.
fn counted(
    e: &Entry,
    ours: &BTreeSet<ActId>,
    spans: &[Span],
    (app, room): (&str, &Scope),
) -> Result<Kept, Option<Uncounted>> {
    let payload = e.payload.as_ref().filter(|_| rules(e, app)).ok_or(None)?;
    // The carrier's own kind, its app's part first (`<part>/act`); a page reads its app's own, `act`.
    let kind = payload.get("kind").and_then(Value::as_str);
    if !kind.is_some_and(|k| k == "act" || k.ends_with("/act")) {
        return Err(Some(Uncounted::Unreadable));
    }
    if e.ts_unix <= FOUNDED_AT {
        return Err(Some(Uncounted::BeforeHouse));
    }
    let refs = match payload.get("refs") {
        None => Refs::Named,
        Some(v) if v.as_u64() == Some(KEYED) => Refs::Keyed,
        Some(_) => return Err(Some(Uncounted::Unreadable)),
    };
    let before = human(e.on_behalf_of.as_deref().unwrap_or(&e.person));
    let (actor, tied) = attributed(e, spans)?;
    let actor = human(actor);
    let act = payload.get("act").and_then(Value::as_object);
    let mut act = act.ok_or(Uncounted::Unreadable)?.clone();
    // A page before keys named its writer by name; either is its writer.
    if (act.get("actor")).is_some_and(|a| a.as_str() != Some(&actor) && a.as_str() != Some(&before))
    {
        return Err(Some(Uncounted::NotItsWriter));
    }
    act.retain(|k, _| !ENVELOPE.contains(&k.as_str()));
    let kind: ActKind =
        serde_json::from_value(Value::Object(act.clone())).map_err(|_| Uncounted::Unreadable)?;
    match &kind {
        ActKind::Grant { scope, .. } | ActKind::Withdraw { scope, .. } if scope == room => {
            Err(Some(Uncounted::Membership))
        }
        ActKind::Revert { targets, .. } if targets.iter().any(|t| ours.contains(t)) => {
            Err(Some(Uncounted::UndoesMembership))
        }
        _ => Ok(Kept {
            id: e.id.clone(),
            ts: e.ts_unix,
            before,
            actor,
            tied,
            refs,
            act,
        }),
    }
}

/// The fields `op` names acts by ([`REFS`]; a lend value's `about`); never others.
fn refs(op: &str) -> &'static [&'static str] {
    if op == LEND_TERMS {
        return &["about"];
    }
    REFS.iter().find(|(o, _)| *o == op).map_or(&[], |(_, f)| f)
}

/// What an older reference may name: an act by its id now, or an entry here that isn't counted.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Target {
    Act(ActId),
    Uncounted(usize),
}

/// An entry read: its act, or its act under each reading of an older id; with each id it named and how many things
/// that could name.
#[derive(Clone)]
enum Made {
    Line(Box<Act>, Vec<(ActId, usize)>),
    /// It names an older id more than one thing here could have: which it meant can't be told, so every reading is
    /// kept, with every act it could name.
    Unsure(Vec<Act>, Vec<(ActId, usize)>, BTreeSet<String>),
    Unread,
}

impl Made {
    fn acts(&self) -> &[Act] {
        match self {
            Made::Line(a, _) => core::slice::from_ref(a.as_ref()),
            Made::Unsure(acts, ..) => acts,
            Made::Unread => &[],
        }
    }
}

/// Ids a page before keys made, each to the entries it was made for, every line id made, and each entry once read.
struct Lined<'a> {
    kept: &'a [Kept],
    named: BTreeMap<ActId, Vec<usize>>,
    /// Every reading's id too, so what an older reference could name stays seen.
    ids: BTreeSet<ActId>,
    made: Vec<Option<Made>>,
    busy: BTreeSet<usize>,
}

impl Lined<'_> {
    /// What older reference `v` of entry `i` can name: an act made by first key, or an entry it was made for by name,
    /// as each reading of it.
    fn targets(&mut self, i: usize, v: &ActId) -> BTreeSet<Target> {
        let mut found: BTreeSet<_> = self
            .ids
            .get(v)
            .cloned()
            .map(Target::Act)
            .into_iter()
            .collect();
        for j in self.named.get(v).cloned().unwrap_or_default() {
            if j == i {
                continue;
            }
            let acts = self.line(j);
            found.extend(acts.iter().map(|a| Target::Act(a.id.clone())));
            if acts.is_empty() {
                found.insert(Target::Uncounted(j));
            }
        }
        found
    }

    /// Entry `i` as canon's act by first key under each reading, an older id it names made that act's id now.
    fn line(&mut self, i: usize) -> Vec<Act> {
        if self.made[i].is_none() {
            // An older reference that leads back to itself names nothing.
            if !self.busy.insert(i) {
                return Vec::new();
            }
            let made = self.make(i);
            self.busy.remove(&i);
            self.ids.extend(made.acts().iter().map(|a| a.id.clone()));
            self.made[i] = Some(made);
        }
        self.made[i]
            .as_ref()
            .map_or(Vec::new(), |m| m.acts().to_vec())
    }

    /// Entry `i` read. A reference keeps its id as written only when it names nothing here: the same facts read alike in
    /// any order they arrive.
    fn make(&mut self, i: usize) -> Made {
        let kept = self.kept;
        let e = &kept[i];
        let op = e.act.get("op").and_then(Value::as_str).unwrap_or_default();
        // Only an unmarked entry's references are read as ids a page before keys may have made.
        let fields = if e.refs == Refs::Named { refs(op) } else { &[] };
        let (mut readings, mut read, mut could) =
            (vec![e.act.clone()], Vec::new(), BTreeSet::new());
        for f in fields {
            let at: Vec<(Option<usize>, &str)> = match e.act.get(*f) {
                Some(Value::Array(vs)) => (vs.iter().enumerate())
                    .filter_map(|(k, v)| Some((Some(k), v.as_str()?)))
                    .collect(),
                Some(v) => v.as_str().map(|v| (None, v)).into_iter().collect(),
                None => vec![],
            };
            for (k, old) in at {
                let old = ActId::from_raw(old);
                let found = self.targets(i, &old);
                read.push((old.clone(), found.len()));
                // An older reference names the one thing it can; two and each is a reading.
                let mut each: BTreeSet<String> = (found.iter())
                    .map(|t| match t {
                        Target::Act(now) => now.to_string(),
                        Target::Uncounted(_) => old.to_string(),
                    })
                    .collect();
                if each.is_empty() {
                    each.insert(old.to_string());
                }
                if each.len() > 1 {
                    let acts = found.iter().filter_map(|t| match t {
                        Target::Act(now) => Some(now.to_string()),
                        Target::Uncounted(_) => None,
                    });
                    could.extend(acts);
                }
                let to = |r: &Map<String, Value>, now: &String| {
                    let mut r = r.clone();
                    match (r.get_mut(*f), k) {
                        (Some(Value::Array(vs)), Some(k)) => vs[k] = Value::from(now.as_str()),
                        (Some(v), None) => *v = Value::from(now.as_str()),
                        _ => {}
                    }
                    r
                };
                readings = (readings.iter())
                    .flat_map(|r| each.iter().map(move |now| to(r, now)))
                    .take(READINGS)
                    .collect();
            }
        }
        let acts: Option<Vec<Act>> = (readings.into_iter())
            .map(|r| {
                serde_json::from_value(Value::Object(r))
                    .ok()
                    .map(|kind| Act::new(kind, e.ts, &e.actor))
            })
            .collect();
        match acts {
            None => Made::Unread,
            Some(mut acts) if acts.len() == 1 => Made::Line(Box::new(acts.remove(0)), read),
            Some(acts) => Made::Unsure(acts, read, could),
        }
    }
}

/// Membership, acts, unsure readings, whose chain forked, and each entry as read.
type Acts = (
    Vec<Act>,
    Vec<Act>,
    Vec<Vec<Act>>,
    Option<String>,
    Vec<EntryRead>,
);

/// The house's membership and House rules entries as canon's acts by first key, each unsure entry's readings, whose
/// chain forked, and each entry as read.
fn acts(record: &Record, room: &Scope) -> Acts {
    let (ops, spans, gaps) = (&record.entries[..], &record.spans[..], &record.gaps[..]);
    let members = membership(&record.group, spans, room, key);
    // An undoing of the house's acts by the ids they had before keys is refused as one by their ids now.
    let before = membership(&record.group, spans, room, name);
    let ours: BTreeSet<_> = members
        .iter()
        .chain(&before)
        .map(|a| a.id.clone())
        .collect();
    let mut read: Vec<(usize, EntryRead)> = Vec::new();
    let mut kept = Vec::new();
    for (n, op) in ops.iter().enumerate() {
        match counted(op, &ours, spans, (&record.app, room)) {
            Ok(k) => kept.push((n, k)),
            Err(None) => {}
            Err(Some(why)) => read.push((
                n,
                EntryRead {
                    id: op.id.clone(),
                    key: speaker(op, spans).ok().map(String::from),
                    reading: Reading::Uncounted { why },
                },
            )),
        }
    }
    let (place, kept): (Vec<usize>, Vec<Kept>) = kept.into_iter().unzip();
    let mut named: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for (i, e) in kept
        .iter()
        .enumerate()
        .filter(|(_, e)| e.refs == Refs::Named)
    {
        let Ok(kind) = serde_json::from_value(Value::Object(e.act.clone())) else {
            continue;
        };
        named
            .entry(Act::new(kind, e.ts, &e.before).id)
            .or_default()
            .push(i);
    }
    let mut lined = Lined {
        kept: &kept,
        named,
        ids: BTreeSet::new(),
        made: vec![None; kept.len()],
        busy: BTreeSet::new(),
    };
    (0..kept.len()).for_each(|i| drop(lined.line(i)));
    // An act read later, in the same second, may be one more thing an older reference could name: asked again of all.
    for i in 0..kept.len() {
        let was = match lined.made[i].clone() {
            Some(Made::Line(_, read) | Made::Unsure(_, read, _)) => read,
            _ => continue,
        };
        let grew = was.iter().any(|(v, n)| lined.targets(i, v).len() != *n);
        if grew {
            let made = lined.make(i);
            lined.ids.extend(made.acts().iter().map(|a| a.id.clone()));
            lined.made[i] = Some(made);
        }
    }
    let made: Vec<Made> = lined
        .made
        .into_iter()
        .map(|m| m.unwrap_or(Made::Unread))
        .collect();
    let at: BTreeMap<&str, usize> = kept
        .iter()
        .enumerate()
        .map(|(i, e)| (e.id.as_str(), i))
        .collect();
    let of = |id: &str| at.get(id).map_or(&[][..], |&i| made[i].acts());
    // A correction says no why: its writer taking the line back then, canon's undoing at its time, never unsaid.
    let mut undone: BTreeMap<&str, Vec<Act>> = BTreeMap::new();
    let mut undoing: BTreeMap<&str, (usize, Option<String>)> = BTreeMap::new();
    for (n, c) in ops.iter().enumerate() {
        let Some(x) = c.corrects.as_deref() else {
            continue;
        };
        let was = of(x).iter().chain(undone.get(x).into_iter().flatten());
        let targets: Vec<ActId> = was.map(|a| a.id.clone()).collect();
        let by = speaker(c, spans).ok();
        if !targets.is_empty() {
            undoing.insert(&c.id, (n, by.map(String::from)));
        }
        let Some(by) = by.map(human).filter(|_| !targets.is_empty()) else {
            continue;
        };
        let undo = |t| {
            let kind = ActKind::Revert {
                targets: vec![t],
                rationale: String::new(),
            };
            Act::new(kind, c.ts_unix, &by)
        };
        undone.insert(&c.id, targets.into_iter().map(undo).collect());
    }
    // A fork, told whole only as two House rules acts and nothing after, each a reading; else, with no ancestry, each
    // act of theirs from it may be absent.
    let mut first: BTreeMap<&str, (u64, &[String], usize)> = BTreeMap::new();
    for g in gaps {
        if let RecordGap::SequenceFork { actor, seq, ids } = g {
            let f = first.entry(actor).or_insert((*seq, ids, 0));
            if *seq < f.0 {
                (f.0, f.1) = (*seq, ids);
            }
            f.2 += 1;
        }
    }
    let (mut forked, mut whose, mut unsure) = (BTreeSet::<usize>::new(), None, Vec::new());
    let mut forked_undoes = BTreeSet::new();
    for (actor, (seq, ids, forks)) in first {
        let later: Vec<&Entry> = ops
            .iter()
            .filter(|o| o.actor == actor && o.seq >= seq)
            .collect();
        let simple = forks == 1 && later.len() == 2 && ids.iter().all(|id| of(id).len() == 1);
        let mine: Vec<usize> = later
            .iter()
            .filter_map(|o| at.get(o.id.as_str()).copied())
            .collect();
        // An undoing of an act of theirs from there on is already its absent reading; one of an earlier act may be
        // absent.
        let theirs: BTreeSet<&ActId> = mine
            .iter()
            .flat_map(|&i| made[i].acts())
            .map(|a| &a.id)
            .collect();
        let earlier = |u: &Act| !matches!(&u.kind, ActKind::Revert { targets, .. } if targets.iter().all(|t| theirs.contains(t)));
        let mut undoes = Vec::new();
        for o in &later {
            if let Some(u) = undone.remove(o.id.as_str()) {
                forked_undoes.insert(o.id.as_str());
                undoes.extend(u.into_iter().filter(earlier));
            }
        }
        if mine.is_empty() && undoes.is_empty() {
            continue;
        }
        whose = whose.or_else(|| Some(writer(actor, (ops, spans))));
        forked.extend(&mine);
        if simple {
            unsure.push(ids.iter().flat_map(|id| of(id).to_vec()).collect());
            continue;
        }
        let each = (mine.iter().map(|&i| made[i].acts().to_vec()))
            .chain(undoes.into_iter().map(|u| vec![u]));
        for r in each {
            if let Some(gone) = r.first().map(absent) {
                unsure.push([r, vec![gone]].concat());
            }
        }
    }
    let mut acts = Vec::new();
    for (i, m) in made.iter().enumerate() {
        let reading = match m {
            _ if forked.contains(&i) => Reading::Forked,
            // Counted and set aside, each a reading: whom it names may not have said it.
            Made::Line(a, _) if !kept[i].tied => {
                unsure.push(vec![a.as_ref().clone(), absent(a)]);
                Reading::Unbound {
                    act: a.as_ref().clone(),
                }
            }
            Made::Unsure(readings, _, _) if !kept[i].tied => {
                let gone = readings.first().map(absent);
                unsure.push(readings.iter().cloned().chain(gone).collect());
                Reading::Unbound {
                    act: readings[0].clone(),
                }
            }
            Made::Line(a, _) => {
                acts.push(a.as_ref().clone());
                Reading::Counted {
                    act: a.as_ref().clone(),
                }
            }
            Made::Unsure(readings, _, could) => {
                unsure.push(readings.clone());
                Reading::Unsure {
                    readings: readings.clone(),
                    could: could.iter().cloned().collect(),
                }
            }
            Made::Unread => Reading::Uncounted {
                why: Uncounted::Unreadable,
            },
        };
        let k = kept[i].actor.strip_prefix("human:").map(String::from);
        read.push((
            place[i],
            EntryRead {
                id: kept[i].id.clone(),
                key: k,
                reading,
            },
        ));
    }
    for (id, (n, key)) in &undoing {
        let reading = match undone.get(id) {
            _ if forked_undoes.contains(id) => Reading::Forked,
            Some(u) if u.len() == 1 => Reading::Counted { act: u[0].clone() },
            Some(u) => Reading::Unsure {
                readings: u.clone(),
                could: u.iter().flat_map(revert_targets).collect(),
            },
            None => Reading::Uncounted {
                why: Uncounted::NothingUndone,
            },
        };
        let id = (*id).to_string();
        read.push((
            *n,
            EntryRead {
                id,
                key: key.clone(),
                reading,
            },
        ));
    }
    for mut undo in undone.into_values() {
        match undo.len() {
            1 => acts.append(&mut undo),
            _ => unsure.push(undo),
        }
    }
    read.sort_by_key(|(n, _)| *n);
    let read = read.into_iter().map(|(_, r)| r).collect();
    (members, acts, unsure, whose, read)
}

/// The acts a revert undoes, by id.
fn revert_targets(a: &Act) -> Vec<String> {
    match &a.kind {
        ActKind::Revert { targets, .. } => targets.iter().map(ToString::to_string).collect(),
        _ => Vec::new(),
    }
}

/// `a` absent, as a reading: a question by its writer at its time, which canon carries and no lend rule reads.
fn absent(a: &Act) -> Act {
    let kind = serde_json::json!({ "op": "question", "text": format!("absent {}", a.id) });
    Act::new(
        serde_json::from_value(kind).expect("a question is an act"),
        a.ts_unix,
        &a.actor,
    )
}

/// The name of the person who signs as `actor`, by an entry of theirs or their first key, as the words say it.
fn writer(actor: &str, (ops, spans): (&[Entry], &[Span])) -> String {
    let op = ops.iter().find(|o| o.actor == actor).map(|o| &o.person);
    let first = || {
        spans
            .iter()
            .find(|s| s.person_key == actor)
            .map(|s| &s.person)
    };
    op.or_else(first).map_or("a member".into(), Clone::clone)
}

/// What `fold` reads of a group's house kept in `room`, whose record it waits on, whose chain has a gap between
/// verified entries, unlike a tail not seen yet, and each entry as read.
pub fn read_entries(record: &Record, room: &Scope) -> Read {
    let (members, acts, unsure, forked, entries) = acts(record, room);
    let between: Vec<String> = (record.gaps.iter())
        .filter_map(|g| match g {
            RecordGap::SequenceHole { actor, .. } | RecordGap::WrongPrevious { actor, .. } => {
                Some(actor.clone())
            }
            _ => None,
        })
        .collect();
    let whose = match (between.first(), forked) {
        (Some(actor), _) => Whose::Missing(writer(actor, (&record.entries, &record.spans))),
        (None, Some(name)) => Whose::Forked(name),
        (None, None) => Whose::Nobody,
    };
    let slice = Slice {
        members,
        acts,
        complete: between.is_empty(),
        unsure,
    };
    Read {
        slice,
        whose,
        between,
        entries,
    }
}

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
    /// is answered, any other waits as [`super::Reason::Unsure`]. None is dropped or picked by when it arrived.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unsure: Vec<Vec<Act>>,
}
