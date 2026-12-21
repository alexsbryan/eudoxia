// SPDX-License-Identifier: AGPL-3.0-or-later
//! A group's record read once: who belongs, each setting proposal decided by canon under the procedure its scope had
//! when it was filed, and what to remember so a record that later arrives shorter never reads whole.
use super::{
    ACCEPTS, Adopts, Answer, Aside, Change, Entry, EntryRead, Gap, GroupState, Held, Needs,
    NoEffect, Nos, Procedure, Proposal, Reading as Read, Reason, Record, RecordGap, Refusal,
    RoomChange, Setting, Slice, Standing, State, Stops, Turned, Uncounted, Unknown, Value, View,
    Whose, Why, read_entries,
};
use alloc::{
    boxed::Box,
    collections::{BTreeMap, BTreeSet},
    string::{String, ToString},
    vec::Vec,
};
use canon_core::{
    Act, ActId, ActKind, Between, Canon, Decides, Effect, Log, Projection, Ratify, Scope, Verdict,
};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use sha2::{Digest, Sha256};

/// The scope every member holds a say in, as a carrier states membership.
const MEMBERS: &str = "house";

/// What a reader remembers of a group between readings, never cleared by missing evidence: each writer's newest entry
/// (its place and id), who has written to the group's rules, and each fork seen. [`fold`] returns the next one; its
/// owner keeps it.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Learned {
    pub heads: BTreeMap<String, (u64, String)>,
    #[serde(default)]
    pub writers: BTreeSet<String>,
    /// Each fork a carrier told, by its writer and place: every line seen there by its id, whole where it was held. A
    /// newest entry proves a chain went on only where it never branched, so a copy holding one branch is still the fork.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub forks: BTreeMap<String, BTreeMap<u64, BTreeMap<String, Option<Entry>>>>,
}

/// How much a part of the record known missing holds back. Light: once the group has rules, or its writer has
/// written them. Strict: always.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Caution {
    #[default]
    Light,
    Strict,
}

impl Learned {
    /// `held`, with one gap more for each writer whose newest entry learned before is gone; each newest held now
    /// learned.
    fn regressed(&mut self, entries: &[Entry], held: &[RecordGap]) -> Vec<RecordGap> {
        let refused = held.iter().filter_map(|g| match g {
            RecordGap::Refused { id, .. } => Some(id),
            _ => None,
        });
        let ids: BTreeSet<&String> = entries.iter().map(|e| &e.id).chain(refused).collect();
        let ids_held = |id: &String| ids.contains(id);
        let lost: BTreeMap<String, (u64, String)> = (self.heads.iter())
            .filter(|(_, (_, id))| !ids.contains(id))
            .map(|(a, head)| (a.clone(), head.clone()))
            .collect();
        let mut gaps = held.to_vec();
        for (actor, &(seq, _)) in &lost {
            let (actor, from, to) = (actor.clone(), seq, seq);
            gaps.push(RecordGap::SequenceHole { actor, from, to });
        }
        // Each fork seen, told again wherever the record doesn't tell it whole; a line of it gone unread is a hole.
        let told = |actor: &str, seq: u64, seen: &BTreeMap<String, Option<Entry>>| {
            held.iter().any(|g| {
                matches!(g, RecordGap::SequenceFork { actor: a, seq: s, ids }
                if a == actor && *s == seq && seen.keys().all(|i| ids.contains(i)))
            })
        };
        for (actor, at) in &self.forks {
            for (&seq, seen) in at.iter().filter(|(s, seen)| !told(actor, **s, seen)) {
                let ids = seen.keys().cloned().collect();
                gaps.push(RecordGap::SequenceFork {
                    actor: actor.clone(),
                    seq,
                    ids,
                });
                if seen.iter().any(|(id, e)| e.is_none() && !ids_held(id)) {
                    let (actor, from, to) = (actor.clone(), seq, seq);
                    gaps.push(RecordGap::SequenceHole { actor, from, to });
                }
            }
        }
        self.went_on(entries.iter().filter(|e| !lost.contains_key(&e.actor)));
        gaps
    }

    /// Each line of a fork seen that `entries` no longer hold, whole as it was held: the fork read as seen.
    fn restored(&self, entries: &[Entry]) -> Vec<Entry> {
        let held: BTreeSet<&String> = entries.iter().map(|e| &e.id).collect();
        let lines = self.forks.values().flat_map(|at| at.values()).flatten();
        let gone = lines.filter(|(id, _)| !held.contains(id));
        gone.filter_map(|(_, e)| e.clone()).collect()
    }

    /// Each fork `gaps` tell, learned with every line of it: whole where `entries` hold it.
    fn forked(&mut self, entries: &[Entry], gaps: &[RecordGap]) {
        for g in gaps {
            let RecordGap::SequenceFork { actor, seq, ids } = g else {
                continue;
            };
            let seen = self
                .forks
                .entry(actor.clone())
                .or_default()
                .entry(*seq)
                .or_default();
            for id in ids {
                let held = entries.iter().find(|e| &e.id == id).cloned();
                let line = seen.entry(id.clone()).or_default();
                if line.is_none() {
                    *line = held;
                }
            }
        }
    }

    /// Each of `entries` its writer's newest where it comes after what was learned: the one step [`fold`] and
    /// [`advance`] both take.
    fn went_on<'a>(&mut self, entries: impl Iterator<Item = &'a Entry>) {
        for e in entries {
            let head = self.heads.get(&e.actor);
            if head.is_none_or(|(s, i)| (e.seq, &e.id) > (*s, i)) {
                self.heads.insert(e.actor.clone(), (e.seq, e.id.clone()));
            }
        }
    }
}

/// How many places in the digest [`Seen`] keeps besides the first of the [`plain`] entries ending the record read, so one
/// differing only after a place is hashed again from there.
const MARKS: usize = 16;

/// A record's evidence digest: the record, with the gaps read, and what was learned, laid out as
/// `serde_json::to_vec(&(&record, &next))` lays them, the entries hashed one at a time so a longer record goes on
/// from a shorter, from the nearest place kept before where it differs.
#[derive(Debug, Clone)]
struct Seen {
    hash: Sha256,
    entries: usize,
    /// The digest after so many entries: where the [`plain`] entries ending the record read begin, then the latest few.
    marks: Vec<(usize, Sha256)>,
}

impl Seen {
    /// The digest begun: up to the first entry.
    fn open(record: &Record) -> Self {
        let mut hash = Sha256::new();
        let json = |v: &str| serde_json::to_vec(v).expect("a string serializes");
        hash.update(br#"[{"group":"#);
        hash.update(json(&record.group));
        hash.update(br#","app":"#);
        hash.update(json(&record.app));
        hash.update(br#","entries":["#);
        Self {
            hash,
            entries: 0,
            marks: Vec::new(),
        }
    }

    /// `entries` hashed after those before.
    fn add<'a>(&mut self, entries: impl Iterator<Item = &'a Entry>) {
        for e in entries {
            if self.entries > 0 {
                self.hash.update(b",");
            }
            let bytes = serde_json::to_vec(e).expect("an entry serializes");
            self.hash.update(bytes);
            self.entries += 1;
        }
    }

    /// This place kept: the first kept always, then only the latest [`MARKS`].
    fn mark(&mut self) {
        if self.marks.len() > MARKS {
            self.marks.remove(1);
        }
        self.marks.push((self.entries, self.hash.clone()));
    }

    /// Back to the latest place kept at or before entry `at`, if any is.
    fn back_to(&mut self, at: usize) -> bool {
        let Some((n, hash)) = self.marks.iter().rev().find(|(n, _)| *n <= at).cloned() else {
            return false;
        };
        self.marks.retain(|(m, _)| *m <= n);
        (self.entries, self.hash) = (n, hash);
        true
    }

    /// The digest, closed with `spans`, the `gaps` read and what was `next` learned; the entries so far kept open.
    fn close(&self, spans: &[super::Span], gaps: &[RecordGap], next: &Learned) -> String {
        let mut hash = self.hash.clone();
        hash.update(br#"],"spans":"#);
        hash.update(serde_json::to_vec(spans).expect("spans serialize"));
        hash.update(br#","gaps":"#);
        hash.update(serde_json::to_vec(gaps).expect("gaps serialize"));
        hash.update(b"},");
        hash.update(serde_json::to_vec(next).expect("what was learned serializes"));
        hash.update(b"]");
        hash.finalize()
            .iter()
            .map(|b| alloc::format!("{b:02x}"))
            .collect()
    }
}

/// What a fold read, kept by its reader so a record that later differs only in entries of other apps at its end is
/// read on from it ([`advance`]), not again whole.
#[derive(Debug, Clone)]
pub struct Folded {
    state: GroupState,
    next: Learned,
    /// The record's own spans and gaps, as read.
    spans: Vec<super::Span>,
    held: Vec<RecordGap>,
    /// The gaps read: the record's, then a hole for each writer whose newest entry learned is gone.
    gaps: Vec<RecordGap>,
    /// Every actor a gap read names, a writer whose newest entry is gone among them: an entry of theirs changes what
    /// is read.
    named: BTreeSet<String>,
    /// Whether the record was read as held, no line of a fork seen put back: only then does a later one go on from it.
    whole: bool,
    seen: Seen,
}

/// Whether `e` changes nothing a fold reads but the evidence and its writer's newest entry: a line of another app than
/// `app`, no correction, by no actor a gap names (`named`: a writer whose newest entry is gone is one).
fn plain(e: &Entry, app: &str, named: &BTreeSet<String>) -> bool {
    !super::rules(e, app) && e.corrects.is_none() && !named.contains(&e.actor)
}

/// `record` read on from `folded` at `at`, on what was `learned`: where it holds what `folded` read before entry `from`
/// and only [`plain`] entries from there, and `folded` kept a place in its digest among plain ones at or before it, the
/// same evidence read at `at`. Equal to [`fold`] of the whole record wherever it answers; none where it can't.
pub fn advance(
    folded: &mut Folded,
    record: &Record,
    (from, at): (usize, i64),
    learned: &Learned,
) -> Option<(GroupState, Learned)> {
    let state = &folded.state;
    let fresh = state.at <= at && state.recheck.is_none_or(|r| at < r);
    let same =
        folded.next == *learned && folded.spans == record.spans && folded.held == record.gaps;
    let after = folded.whole && from <= folded.seen.entries;
    let new = record.entries.get(from..)?;
    if !(fresh && same && after && new.iter().all(|e| plain(e, &record.app, &folded.named))) {
        return None;
    }
    if !folded.seen.back_to(from) {
        return None;
    }
    let again = &record.entries[folded.seen.entries..];
    folded.next.went_on(again.iter());
    folded.seen.add(again.iter());
    folded.seen.mark();
    folded.state.evidence = folded.seen.close(&record.spans, &folded.gaps, &folded.next);
    folded.state.at = at;
    Some((folded.state.clone(), folded.next.clone()))
}

/// `record` read at `at` on what was `learned`: the state, and what to learn next. Pure: nothing is written here.
pub fn fold(
    record: &Record,
    at: i64,
    learned: &Learned,
    caution: Caution,
) -> (GroupState, Learned) {
    let (state, next, _) = fold_kept(record, at, learned, caution);
    (state, next)
}

/// [`fold`], and what it read kept, for [`advance`] to go on from.
pub fn fold_kept(
    record: &Record,
    at: i64,
    learned: &Learned,
    caution: Caution,
) -> (GroupState, Learned, Folded) {
    let (spans, held) = (record.spans.clone(), record.gaps.clone());
    let mut next = learned.clone();
    // A line of a fork seen and gone, read as seen, in admission's order: a copy dropping one branch is the fork.
    let mut entries = record.entries.clone();
    let back = next.restored(&entries);
    let whole = back.is_empty();
    for e in back {
        let key = |x: &Entry| (x.ts_unix, x.actor.clone(), x.seq, x.id.clone());
        let at = entries.partition_point(|x| key(x) <= key(&e));
        entries.insert(at, e);
    }
    let gaps = next.regressed(&entries, &record.gaps);
    next.forked(&entries, &gaps);
    // Field by field: `..record.clone()` would copy every entry only to drop them.
    let record = Record {
        group: record.group.clone(),
        app: record.app.clone(),
        spans: record.spans.clone(),
        gaps,
        entries,
    };
    let room = Scope::new(MEMBERS).expect("a scope");
    let read = read_entries(&record, &room);
    let rules = |e: &&Entry| {
        (e.payload.as_ref()).and_then(|p| p.get("app")?.as_str()) == Some(record.app.as_str())
    };
    next.writers
        .extend(record.entries.iter().filter(rules).map(|e| e.actor.clone()));
    let (mut state, readings) = fold_read(&read.slice, at);
    state.entries = taken(&read.entries, &readings);
    if let Some(reason) = withheld(&record, &read) {
        state.unknown.push(Unknown {
            thing: None,
            reason,
            commands: true,
        });
    }
    let wrote =
        !read.slice.acts.is_empty() || read.between.iter().any(|a| next.writers.contains(a));
    let holds = !read.slice.complete && (caution == Caution::Strict || wrote);
    if holds && !state.unknown.iter().any(|u| u.reason == Reason::Incomplete) {
        state.unknown.push(Unknown {
            thing: None,
            reason: Reason::Incomplete,
            commands: false,
        });
    }
    // Every entry whole, not only its id: the same id saying something else is other evidence.
    let actor = |g: &RecordGap| match g {
        RecordGap::SequenceHole { actor, .. }
        | RecordGap::WrongPrevious { actor, .. }
        | RecordGap::SequenceFork { actor, .. }
        | RecordGap::Refused { actor, .. } => actor.clone(),
    };
    let named: BTreeSet<String> = record.gaps.iter().map(actor).collect();
    let tail = (record.entries.iter().rev())
        .take_while(|e| plain(e, &record.app, &named))
        .count();
    let first_plain = record.entries.len() - tail;
    let mut seen = Seen::open(&record);
    seen.add(record.entries[..first_plain].iter());
    seen.mark();
    seen.add(record.entries[first_plain..].iter());
    seen.mark();
    state.evidence = seen.close(&record.spans, &record.gaps, &next);
    state.whose = read.whose;
    // Whose computer wrote each act, where its entry was written there for someone else.
    let entries: BTreeMap<&str, &Entry> = (record.entries.iter())
        .map(|e| (e.id.as_str(), e))
        .collect();
    let mut via: BTreeMap<String, String> = BTreeMap::new();
    for r in &read.entries {
        let Some(e) = entries.get(r.id.as_str()) else {
            continue;
        };
        let (Some(_), Some(key)) = (
            e.on_behalf_of.as_ref().filter(|n| **n != e.person),
            &e.person_key,
        ) else {
            continue;
        };
        let acts: Vec<&Act> = match &r.reading {
            Read::Counted { act } | Read::Unbound { act } => alloc::vec![act],
            Read::Unsure { readings, .. } => readings.iter().collect(),
            _ => Vec::new(),
        };
        via.extend(acts.into_iter().map(|a| (a.id.to_string(), key.clone())));
    }
    // An answer written for another is never every reading's, so only a proposal can be said with its computer.
    for p in &mut state.proposals {
        p.via = via.get(&p.act).cloned();
    }
    let folded = Folded {
        state: state.clone(),
        next: next.clone(),
        spans,
        held,
        gaps: record.gaps,
        named,
        whole,
        seen,
    };
    (state, next, folded)
}

/// Why the group's command approvals can't be read, as svrngs's reader withholds them: an act of its rules this build
/// can't read, which could be any answer. None where no act's words are an approval's.
fn withheld(record: &Record, read: &super::Read) -> Option<Reason> {
    let approves = |e: &&Entry| {
        let text = e
            .payload
            .as_ref()
            .and_then(|p| p.get("act")?.get("text")?.as_str());
        super::rules(e, &record.app) && text.is_some_and(|t| super::Command::read(t).is_some())
    };
    record.entries.iter().find(approves)?;
    let entry = |id: &str| record.entries.iter().find(|e| e.id == id);
    let act = |e: &Entry| {
        let kind = e.payload.as_ref().and_then(|p| p.get("kind")?.as_str());
        kind.is_some_and(|k| k == "act" || k.ends_with("/act"))
    };
    let unreadable = |r: &&super::EntryRead| match &r.reading {
        Read::Uncounted {
            why: Uncounted::Unreadable,
        } => entry(&r.id).is_some_and(act),
        _ => false,
    };
    read.entries
        .iter()
        .find(unreadable)
        .map(|_| Reason::Unreadable)
}

/// The state of a record already read as canon's acts: one reading per way its unsure entries read.
pub fn fold_slice(slice: &Slice, at: i64) -> GroupState {
    fold_read(slice, at).0
}

/// Each reading of `slice` at `at`: the acts it hands canon's log, by id. What a counted entry is said to be is read
/// from the same readings ([`GroupState::entries`]), so one reached canon wherever it is said counted.
pub fn handed(slice: &Slice, at: i64) -> Vec<BTreeSet<String>> {
    fold_read(slice, at)
        .1
        .into_iter()
        .map(|r| r.handed)
        .collect()
}

/// Each entry as `entries` read it, a counted one as every reading took its act: set aside or words where every
/// reading says so alike, unsure where they differ. One decider: the readings that made the state.
fn taken(entries: &[EntryRead], readings: &[Reading]) -> Vec<EntryRead> {
    (entries.iter())
        .map(|e| {
            let Read::Counted { act } = &e.reading else {
                return e.clone();
            };
            let each: Vec<Option<Took>> = (readings.iter())
                .map(|r| r.took.get(act.id.as_str()).copied())
                .collect();
            let took = match each.first().copied().flatten() {
                _ if each.iter().any(|t| *t != each[0]) => Some(Took::Aside(Aside::Unsure)),
                t => t,
            };
            let act = act.clone();
            let reading = match took {
                None => Read::Counted { act },
                Some(Took::Aside(why)) => Read::SetAside { act, why },
                Some(Took::Words(why)) => Read::NoEffect { act, why },
            };
            EntryRead {
                reading,
                ..e.clone()
            }
        })
        .collect()
}

/// [`fold_slice`], with the readings it was made from.
fn fold_read(slice: &Slice, at: i64) -> (GroupState, Vec<Reading>) {
    let mut readings: Option<Vec<Vec<&Act>>> = Some(alloc::vec![Vec::new()]);
    for each in &slice.unsure {
        readings = readings
            .filter(|r| r.len().saturating_mul(each.len()) <= READINGS && !each.is_empty())
            .map(|r| {
                (r.iter())
                    .flat_map(|r| each.iter().map(move |a| [r.as_slice(), &[a]].concat()))
                    .collect()
            });
    }
    let read: Vec<Reading> = (readings.unwrap_or_default().iter())
        .map(|extra| {
            let acts: Vec<Act> = slice
                .acts
                .iter()
                .chain(extra.iter().copied())
                .cloned()
                .collect();
            reading(&slice.members, &acts, at)
        })
        .collect();
    let mut unknown = Vec::new();
    if !slice.complete && !slice.acts.is_empty() {
        unknown.push(Unknown {
            thing: None,
            reason: Reason::Incomplete,
            commands: false,
        });
    }
    if read.iter().any(|r| r.unread) {
        unknown.push(Unknown {
            thing: None,
            reason: Reason::Unread,
            commands: false,
        });
    }
    let first = read.first();
    let alike =
        |f: fn(&Reading) -> &Procedures| first.filter(|x| read.iter().all(|r| f(r) == f(x))).map(f);
    let state = GroupState {
        evidence: evidence(slice),
        at,
        recheck: read.iter().filter_map(|r| r.recheck).min(),
        procedures: alike(|r| &r.procedures).cloned().unwrap_or_default(),
        proposals: merged(&read),
        views: read.iter().map(|r| r.view.clone()).collect(),
        unknown,
        whose: Whose::Nobody,
        entries: Vec::new(),
    };
    (state, read)
}

/// Each proposal as every reading holds it: as it is where all agree, unsure where they don't.
fn merged(read: &[Reading]) -> Vec<Proposal> {
    let ids: BTreeSet<&str> = read
        .iter()
        .flat_map(|r| r.proposals.iter().map(|p| p.act.as_str()))
        .collect();
    let mut out = Vec::new();
    for id in ids {
        let each: Vec<Option<&Proposal>> = (read.iter())
            .map(|r| r.proposals.iter().find(|p| p.act == id))
            .collect();
        let first = each
            .iter()
            .flatten()
            .next()
            .copied()
            .expect("one reading holds it");
        // Where they hold it alike but for its answers, it stands, with the answers every reading holds.
        let bare = |p: &Proposal| Proposal {
            answers: Vec::new(),
            ..p.clone()
        };
        let alike = (each.iter()).all(|p| p.is_some_and(|p| bare(p) == bare(first)));
        // An answer every reading holding it holds is said, however they hold the proposal: whose yes it has is known.
        let every = |a: &&Answer| each.iter().flatten().all(|p| p.answers.contains(a));
        let answers = first.answers.iter().filter(every).cloned().collect();
        out.push(if alike {
            Proposal {
                answers,
                ..first.clone()
            }
        } else {
            Proposal {
                state: State::Unsure,
                since: None,
                deadline: None,
                electorate: Vec::new(),
                unanswered: Vec::new(),
                needs: None,
                refused: None,
                replaced_by: None,
                answers,
                ..first.clone()
            }
        });
    }
    out.sort_by_key(|p| (p.filed, p.act.clone()));
    out
}

/// Each scope's procedure in force, as said to people.
type Procedures = Vec<(Option<String>, Procedure)>;

struct Reading {
    proposals: Vec<Proposal>,
    view: View,
    procedures: Procedures,
    recheck: Option<i64>,
    unread: bool,
    /// Each act given that did nothing here, by id, and why: the fold's own accounting, read back per entry.
    took: BTreeMap<String, Took>,
    /// Each act handed to canon's log, by id.
    handed: BTreeSet<String>,
}

/// What became of an act given to a reading that does nothing here: set aside before canon, or words canon reads.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Took {
    Aside(Aside),
    Words(NoEffect),
}

/// One setting proposal or removal, as written.
struct Put<'a> {
    act: &'a Act,
    /// Its setting (a removal's: none), or what can be read of one this build can't read.
    setting: Option<Result<Setting, super::Unread>>,
    /// The room it is put in: who holds it puts it.
    scope: Option<Scope>,
    /// The room that decides it, by canon's nested rooms: its own, but for a removal placed above what it ends (put
    /// there), or a replacement put below what it replaces (that room's).
    room: Option<Scope>,
    replaces: Vec<String>,
    removes: Option<String>,
    /// When it was put to its scope: a command when placed in the room, if later than written; else when written.
    filed: i64,
}

impl Put<'_> {
    fn sanction(&self) -> Option<&super::Sanction> {
        match &self.setting {
            Some(Ok(Setting {
                value: Value::Sanction(s),
                ..
            })) => Some(s),
            _ => None,
        }
    }
}

/// Where one proposal stands, kept as it is decided.
#[derive(Default, Clone)]
struct Fate {
    inert: Option<Why>,
    agreed: Option<i64>,
    /// Agreed, and held out of force from then: a sanction its ladder doesn't allow, or none was in force for.
    held: Option<Why>,
    refused: Option<(i64, String)>,
    ended: Option<(i64, Why, Option<String>)>,
}

/// Whether `acts` are each well formed and one content per id: canon's own source check, or the record is unread.
fn sound(acts: &[Act]) -> bool {
    let mut seen = BTreeMap::new();
    acts.iter().all(|a| {
        let v = a.v <= canon_core::FORMAT_VERSION
            && a.v >= a.kind.min_version()
            && !((a.sig.is_some() || !a.refs.is_empty()) && a.v < canon_core::SIGNED_VERSION)
            && Act::new(a.kind.clone(), a.ts_unix, a.actor.clone()).id == a.id;
        let d = (canon_core::sign::digest(a), a.sig.clone());
        v && seen
            .insert(a.id.clone(), d.clone())
            .is_none_or(|old| old == d)
    })
}

fn reading(members: &[Act], acts: &[Act], at: i64) -> Reading {
    let slice = Slice {
        members: members.to_vec(),
        acts: acts.to_vec(),
        complete: true,
        unsure: Vec::new(),
    };
    let mut took: BTreeMap<String, Took> = BTreeMap::new();
    let (all, unverified) = counted(&slice);
    took.extend(
        unverified
            .iter()
            .map(|id| (id.to_string(), Took::Aside(Aside::Unverified))),
    );
    let mut unread = !sound(&all);
    let held: Vec<&Act> = all
        .iter()
        .filter(|a| a.ts_unix <= at && !members.contains(a))
        .collect();
    // Where each commitment was placed, by canon's reading of the placing acts alone: a command counts only in its room.
    let placing: Vec<Act> = (held.iter())
        .filter(|a| matches!(a.kind, ActKind::Scoped { .. }))
        .map(|a| (*a).clone())
        .collect();
    let placed = (!placing.is_empty()).then(|| Log::from_acts(placing).derive_at(at));
    // Each setting proposal, then each removal of one.
    let mut puts: Vec<Put> = Vec::new();
    for a in &held {
        let (text, replaces) = match &a.kind {
            ActKind::Assert { text, .. } => (text, Vec::new()),
            ActKind::Supersede { text, old, .. } => {
                (text, old.iter().map(ToString::to_string).collect())
            }
            _ => continue,
        };
        let Some(setting) = Setting::read(text) else {
            continue;
        };
        // Only its lender puts a command forward, and only in the room: by another, or elsewhere, it is words.
        if let Ok(Setting {
            value: Value::Command(c),
            ..
        }) = &setting
        {
            let room = (placed.as_ref()).and_then(|l| l.scope_of(&a.id));
            let theirs = key(&a.actor).as_deref() == Some(c.lender.as_str());
            if room.map(Scope::as_str) != Some(super::COMMANDS) || !theirs {
                continue;
            }
        }
        // A command is put to the room by its placing: a wait counts from then, never from an earlier date it bears.
        let placing = |p: &&&Act| matches!(&p.kind, ActKind::Scoped { commitment, .. } if *commitment == a.id);
        let filed = match &setting {
            Ok(Setting {
                value: Value::Command(_),
                ..
            }) => (held.iter().filter(placing).map(|p| p.ts_unix)).fold(a.ts_unix, i64::max),
            _ => a.ts_unix,
        };
        let scope = match &setting {
            Ok(s) => s.scope.clone(),
            Err(u) => u.scope.clone(),
        };
        let scope = scope.and_then(|s| Scope::new(&s));
        puts.push(Put {
            act: a,
            setting: Some(setting),
            room: scope.clone(),
            scope,
            replaces,
            removes: None,
            filed,
        });
    }
    // A setting's room is its words'. Its author may also place it there in the same second, as canon's group reader
    // reads a room; one placed elsewhere is set aside with its placement. Unplaced reads by its words, as old records do.
    let placings_of = |a: &Act| -> Vec<(&ActId, &Scope)> {
        (held.iter())
            .filter(|s| s.ts_unix == a.ts_unix && s.actor == a.actor)
            .filter_map(|s| match &s.kind {
                ActKind::Scoped { commitment, scope } if *commitment == a.id => {
                    Some((&s.id, scope))
                }
                _ => None,
            })
            .collect()
    };
    let placings = |p: &Put| placings_of(p.act);
    let command =
        |p: &Put| matches!(&p.setting, Some(Ok(s)) if matches!(s.value, Value::Command(_)));
    let placed: Vec<(&Put, Vec<(&ActId, &Scope)>)> = (puts.iter())
        .filter(|p| !command(p))
        .map(|p| (p, placings(p)))
        .collect();
    let agrees = |(p, at): &(&Put, Vec<(&ActId, &Scope)>)| {
        !at.is_empty() && at.iter().all(|(_, s)| p.scope.as_ref() == Some(*s))
    };
    let mut misplaced: BTreeMap<String, Aside> = BTreeMap::new();
    for x @ (p, at) in &placed {
        if at.is_empty() || agrees(x) {
            continue;
        }
        misplaced.insert(p.act.id.to_string(), Aside::PlacedElsewhere);
        misplaced.extend(
            at.iter()
                .map(|(id, _)| (id.to_string(), Aside::PlacedElsewhere)),
        );
    }
    puts.retain(|p| !misplaced.contains_key(p.act.id.as_str()));
    let ids: BTreeSet<String> = puts.iter().map(|p| p.act.id.to_string()).collect();
    for a in &held {
        let targets: Vec<String> = match &a.kind {
            ActKind::Retract { target, .. } => alloc::vec![target.to_string()],
            ActKind::Revert { targets, .. } => targets.iter().map(ToString::to_string).collect(),
            _ => continue,
        };
        // Placed by its author in the same second, it is put to the room canon's nested rooms say decides it.
        let at = placings_of(a);
        for t in targets.into_iter().filter(|t| ids.contains(t)) {
            let target = puts
                .iter()
                .find(|p| p.act.id.as_str() == t)
                .and_then(|p| p.scope.clone());
            let rooms: BTreeSet<Option<Option<Scope>>> = (at.iter())
                .map(|(_, placed)| removal_room(placed, target.as_ref()))
                .collect();
            let scope = match rooms.into_iter().collect::<Vec<_>>().as_slice() {
                [] => target,
                [Some(room)] => room.clone(),
                _ => {
                    misplaced.insert(a.id.to_string(), Aside::PlacedElsewhere);
                    let placing = at
                        .iter()
                        .map(|(id, _)| (id.to_string(), Aside::PlacedElsewhere));
                    misplaced.extend(placing);
                    continue;
                }
            };
            puts.push(Put {
                act: a,
                setting: None,
                room: scope.clone(),
                scope,
                replaces: Vec::new(),
                removes: Some(t),
                filed: a.ts_unix,
            });
        }
    }
    puts.retain(|p| !misplaced.contains_key(p.act.id.as_str()));
    // A replacement put below a setting it replaces is that setting's room's to decide, the highest such room's.
    let below: Vec<Option<Option<Scope>>> = (puts.iter())
        .map(|p| {
            let room = p.scope.as_ref()?;
            let theirs = |o: &String| {
                puts.iter()
                    .find(|q| q.removes.is_none() && q.act.id.as_str() == o)
            };
            let above = |q: &&Put| room.over(q.scope.as_ref(), false) == Ok(Decides::Target);
            let highest = (p.replaces.iter().filter_map(theirs).filter(above))
                .min_by_key(|q| q.scope.as_ref().map_or(0, Scope::depth));
            highest.map(|q| q.scope.clone())
        })
        .collect();
    for (p, room) in puts.iter_mut().zip(below) {
        if let Some(room) = room {
            p.room = room;
        }
    }
    puts.sort_by(|x, y| (x.filed, &x.act.id).cmp(&(y.filed, &y.act.id)));
    let now = |a: &&Act| a.ts_unix <= at || members.contains(a);
    // A procedure changes only by adopting another: canon's older reading lets one person undo it alone, its
    // institution reader never does (canon-institution `adopted`), so neither does this.
    let procedures: BTreeSet<&ActId> = (all.iter())
        .filter(|a| matches!(a.kind, ActKind::Ratification { .. }))
        .map(|a| &a.id)
        .collect();
    let undoes_procedure = |a: &Act| match &a.kind {
        ActKind::Revert { targets: t, .. } | ActKind::Supersede { old: t, .. } => {
            t.iter().any(|t| procedures.contains(t))
        }
        _ => false,
    };
    // Each act not handed to canon, and why; the rest are.
    for a in &all {
        let why = match () {
            _ if !now(&a) => Aside::Ahead,
            _ if undoes_procedure(a) => Aside::UndoesProcedure,
            _ if let Some(why) = misplaced.get(a.id.as_str()) => *why,
            _ => continue,
        };
        took.insert(a.id.to_string(), Took::Aside(why));
    }
    let kept: Vec<Act> = (all.iter())
        .filter(|a| !took.contains_key(a.id.as_str()))
        .cloned()
        .collect();
    let canon = Log::from_acts(kept.clone()).derive_at(at);
    // The answers canon counts: a yes taken back, or dated at or before what it answers, is no answer at all, so who
    // is still waited on and whose yes could carry it are read from these alone.
    let counts: BTreeSet<&canon_core::ActId> = canon.positions().iter().map(|s| &s.act).collect();
    // Only who holds a scope when they put something there puts it: by anyone else it is words, as canon reads a
    // change of procedure; in a scope nobody in the house holds, words of nobody's here. Each is said, never dropped.
    let rooms = Rooms::read(&kept, members, at, &canon);
    unread |= rooms.unread;
    let holders = |scope: Option<&Scope>, t: i64| rooms.holders(&canon, scope, t);
    let holds =
        |a: &Act, scope: Option<&Scope>, t: i64| holders(scope, t).contains(a.actor.as_str());
    // A sanction is only ever on a member: on anyone else (a guest's visit key) it is words.
    let house = Scope::new(MEMBERS).expect("a scope");
    let stranger = |p: &Put| {
        p.sanction().is_some_and(|s| {
            !holders(Some(&house), p.filed).contains(alloc::format!("human:{}", s.person).as_str())
        })
    };
    // Nor for a breach after it was put: a sanction answers what happened, never what might.
    let later = |p: &Put| p.sanction().is_some_and(|s| s.breach > p.filed);
    let words_of: Vec<Option<NoEffect>> = (puts.iter())
        .map(|p| {
            let (scope, t) = (p.scope.as_ref(), p.filed);
            match () {
                _ if !holds(p.act, scope, t) && holders(scope, t).is_empty() => {
                    Some(NoEffect::OutsideHouse)
                }
                _ if !holds(p.act, scope, t) => Some(NoEffect::NotHolder),
                _ if stranger(p) => Some(NoEffect::NotMember),
                _ if later(p) => Some(NoEffect::BreachLater),
                _ => None,
            }
        })
        .collect();
    for (p, w) in puts.iter().zip(&words_of) {
        if let Some(w) = w {
            took.insert(p.act.id.to_string(), Took::Words(*w));
        }
    }
    let decider = Decider::new(&kept, members, at, holds, &rooms);
    // Each answer canon counts, with its words, by what it answers.
    let mut said: BTreeMap<&str, Vec<Answer>> = BTreeMap::new();
    for s in canon.positions() {
        said.entry(s.about.as_str()).or_default().push(Answer {
            act: s.act.to_string(),
            by: key(&s.by),
            via: None,
            agrees: s.position.pull == canon_core::Pull::Toward,
            because: s.position.because.clone(),
            at: s.at,
        });
    }
    // Which words answer what canon decides; every word is handed to it, and the answers shown are those it counts.
    let said = |id: &str, filed: i64| -> Vec<Answer> {
        let answer = |a: &&Answer| answers_at(a.at, filed);
        (said.get(id).into_iter().flatten().filter(answer).cloned()).collect()
    };
    // Its answers canon counts, by what they answer.
    let answers = |id: &str, filed: i64| -> Vec<&Act> {
        (decider.answers.get(id).into_iter().flatten().copied())
            .filter(|a| counts.contains(&a.id) && answers_at(a.ts_unix, filed))
            .collect()
    };

    let mut fates: Vec<Fate> = (words_of.iter())
        .map(|w| Fate {
            inert: w.map(|w| match w {
                NoEffect::OutsideHouse => Why::OutsideHouse,
                NoEffect::NotHolder => Why::NotHolder,
                NoEffect::NotMember => Why::NotMember,
                NoEffect::BreachLater => Why::BreachLater,
            }),
            ..Fate::default()
        })
        .collect();
    let find = |id: &str| {
        puts.iter()
            .position(|p| p.removes.is_none() && p.act.id.as_str() == id)
    };
    for i in 0..puts.len() {
        let p = &puts[i];
        let filed = p.filed;
        if fates[i].inert.is_some() {
            continue;
        }
        let Some(rule) = decider.rule(p.room.as_ref(), filed) else {
            fates[i].inert = Some(Why::NoProcedure);
            continue;
        };
        // One submission counted once: the same writer's same proposal, with the same predecessor, still open.
        let text = |p: &Put| match &p.act.kind {
            ActKind::Assert { text, .. } | ActKind::Supersede { text, .. } => Some(text.clone()),
            _ => None,
        };
        let again = (0..i).any(|j| {
            let q = &puts[j];
            fates[j].inert.is_none()
                && p.removes.is_none()
                && q.removes.is_none()
                && q.act.actor == p.act.actor
                && text(q) == text(p)
                && q.replaces == p.replaces
                && q.filed < filed
                && decider.open(&puts, &fates, j, filed)
        });
        if again {
            fates[i].inert = Some(Why::AlreadyProposed);
            continue;
        }
        // Withdrawing one's own proposal while it waits is one's own to do.
        if let Some(t) = p.removes.as_deref().and_then(find)
            && puts[t].act.actor == p.act.actor
            && decider.open(&puts, &fates, t, filed)
        {
            fates[i].agreed = Some(filed);
            continue;
        }
        match decider.settled((p.act, p.room.as_ref(), filed), rule, at) {
            Settled::Agreed(since) => fates[i].agreed = Some(since),
            Settled::Refused(at, by) => fates[i].refused = Some((at, by)),
            Settled::Waiting => {}
        }
    }
    let allows = ladder(&puts, &mut fates, &all);
    // A seat on someone outside the house when it was put is said, never enforced: who from outside comes in is the
    // group's door question. One whose member belonged then and has left since ends, and stays ended on return (below).
    for (p, f) in puts.iter().zip(fates.iter_mut()) {
        let outsider = |s: &super::Seat| {
            let member = alloc::format!("human:{}", s.member);
            !holders(Some(&house), p.filed).contains(member.as_str())
        };
        let value = p
            .setting
            .as_ref()
            .and_then(|s| s.as_ref().ok())
            .map(|s| &s.value);
        if f.agreed.is_some() && matches!(value, Some(Value::Seat(s)) if outsider(s)) {
            f.held = Some(Why::NotMember);
        }
    }
    // What an agreed removal or replacement ends, from when it was agreed. One ended before it would have carried
    // never carries, and ends nothing: read again until none is.
    loop {
        fates.iter_mut().for_each(|f| f.ended = None);
        for i in 0..puts.len() {
            let Some(since) = fates[i].agreed.filter(|_| fates[i].held.is_none()) else {
                continue;
            };
            let p = &puts[i];
            let ends: Vec<(usize, Why)> = match &p.removes {
                Some(t) => find(t).map(|t| (t, Why::Withdrawn)).into_iter().collect(),
                None => p
                    .replaces
                    .iter()
                    .filter_map(|o| find(o))
                    .map(|o| (o, Why::Superseded))
                    .collect(),
            };
            for (t, why) in ends {
                let by = (why == Why::Superseded).then(|| p.act.id.to_string());
                if fates[t].ended.as_ref().is_none_or(|(s, ..)| since < *s) {
                    fates[t].ended = Some((since, why, by));
                }
            }
        }
        let mut unborn = false;
        for f in &mut fates {
            if let (Some(agreed), Some((ended, ..))) = (f.agreed, &f.ended)
                && *ended < agreed
            {
                f.agreed = None;
                unborn = true;
            }
        }
        if !unborn {
            break;
        }
    }
    let mut proposals = Vec::new();
    let mut settings = Vec::new();
    let mut deadlines = Vec::new();
    for ((p, f), allows) in puts.iter().zip(&fates).zip(allows) {
        let agreed = f.agreed.is_some();
        // A setting with its own end lapses there: read again then, with nothing more written.
        let until = match &p.setting {
            Some(Ok(s)) => until(&s.value),
            _ => None,
        };
        let live = agreed && f.inert.is_none() && f.held.is_none() && f.ended.is_none();
        let lapsed = live && until.is_some_and(|u| u <= at);
        deadlines.extend(until.filter(|u| live && *u > at));
        let state = match (f.inert, &f.ended, &f.refused) {
            (Some(why), ..) => State::NotInEffect(why),
            _ if let Some(why) = f.held => State::NotInEffect(why),
            (_, Some((_, why, _)), _) => State::NotInEffect(*why),
            (_, _, Some(_)) => State::NotInEffect(Why::Refused),
            _ if lapsed => State::NotInEffect(Why::Lapsed),
            _ if agreed && matches!(p.setting, Some(Err(_))) => State::Unfollowable,
            _ if agreed => State::Agreed,
            _ => State::Proposed,
        };
        let filed = p.filed;
        let mut out = Proposal {
            act: p.act.id.to_string(),
            by: key(&p.act.actor),
            via: None,
            text: words(p.act),
            adopts: None,
            setting: p.setting.clone().and_then(Result::ok),
            removes: p.removes.clone(),
            replaces: p.replaces.clone(),
            state,
            filed,
            since: f.agreed,
            deadline: None,
            electorate: Vec::new(),
            unanswered: Vec::new(),
            needs: None,
            refused: None,
            replaced_by: f.ended.as_ref().and_then(|e| e.2.clone()),
            answers: said(p.act.id.as_str(), filed),
            allows,
        };
        if f.inert.is_none() {
            let electorate = holders(p.room.as_ref(), filed);
            out.electorate = keys(&electorate);
            let answers = answers(p.act.id.as_str(), filed);
            if let Some(r) = &f.refused {
                out.refused = Some(refusal(r, &electorate, (&p.act.id, filed), &answers));
            }
            if state == State::Proposed {
                let rule = decider
                    .rule(p.room.as_ref(), filed)
                    .expect("decided under it");
                let asked = (p.act, p.room.as_ref(), filed);
                decider.pending(&mut out, asked, rule, &electorate, &answers);
                deadlines.extend(out.deadline);
            }
        }
        if p.removes.is_none() {
            // A seat holds only while its member belongs, from its yes on: leaving ends it, and coming back doesn't restore
            // it (that would be a yes nobody gave). Who belongs changes only at a carrier's act or a place's end.
            let gone = |s: &super::Seat| {
                let member = alloc::format!("human:{}", s.member);
                let since = f.agreed.unwrap_or(p.filed).min(at);
                let ends = members.iter().flat_map(|a| match &a.kind {
                    ActKind::Grant { horizon, .. } => [Some(a.ts_unix), horizon.map(|h| h + 1)],
                    _ => [Some(a.ts_unix), None],
                });
                let mut moments = ends.flatten().filter(|t| (since..=at).contains(t));
                let away = |t: i64| !holders(Some(&house), t).contains(member.as_str());
                away(since) || away(at) || moments.any(away)
            };
            let left =
                matches!(&p.setting, Some(Ok(Setting { value: Value::Seat(s), .. })) if gone(s));
            let standing = match (&f.ended, agreed && f.inert.is_none()) {
                _ if f.inert == Some(Why::OutsideHouse) => Standing::Outside,
                _ if matches!(f.held, Some(Why::NoLadder | Why::NotMember)) => Standing::Said,
                _ if f.held.is_some() => Standing::Out,
                (Some(_), true) => Standing::Ended,
                (None, true) if lapsed || left => Standing::Ended,
                (None, true) if f.refused.is_none() => Standing::In,
                _ => Standing::Out,
            };
            let (value, thing) = match &p.setting {
                Some(Ok(s)) => (Some(s.value.clone()), s.value.thing().cloned()),
                Some(Err(u)) => (None, u.thing.clone()),
                None => (None, None),
            };
            let accepted = match (&value, f.agreed) {
                (Some(Value::Seat(s)), Some(since)) => {
                    accepted(&all, &p.act.id.to_string(), &s.member, (since, at))
                }
                _ => None,
            };
            settings.push(Held {
                act: out.act.clone(),
                value,
                thing,
                standing,
                accepted,
            });
        }
        proposals.push(out);
    }
    // Each rule in prose, as canon's own reading holds it, and each change of how the group decides, as decided here.
    for a in &held {
        let (verdict, scope, rule, adopts) = match &a.kind {
            ActKind::Ratification {
                rule: adopted,
                scope,
                ..
            } => {
                let Some((under, settled)) = decider.changes.get(&a.id) else {
                    continue;
                };
                let adopts = Adopts {
                    scope: scope.as_ref().map(|s| s.as_str().to_string()),
                    procedure: procedure(adopted),
                };
                let state = match settled {
                    Settled::Agreed(since) => (State::Agreed, Some(*since), None),
                    Settled::Refused(at, by) => (
                        State::NotInEffect(Why::Refused),
                        None,
                        Some((*at, by.clone())),
                    ),
                    Settled::Waiting => (State::Proposed, None, None),
                };
                (state, scope.as_ref(), under, Some(adopts))
            }
            ActKind::Assert { .. } | ActKind::Supersede { .. } if !ids.contains(a.id.as_str()) => {
                let Some(c) = canon.get(&a.id) else {
                    continue;
                };
                let scope = canon.scope_of(&a.id);
                let since = match canon.ratify(c, at) {
                    Verdict::Ratified { since, .. } => Some(since),
                    _ => None,
                };
                let state = match c.status() {
                    canon_core::Status::Active => (State::Agreed, since, None),
                    canon_core::Status::Proposed { .. } => (State::Proposed, None, None),
                    canon_core::Status::Refused { at, by, .. } => (
                        State::NotInEffect(Why::Refused),
                        None,
                        Some((*at, by.clone())),
                    ),
                    canon_core::Status::Superseded { .. } => {
                        (State::NotInEffect(Why::Superseded), None, None)
                    }
                    canon_core::Status::Retracted { .. } => {
                        (State::NotInEffect(Why::Withdrawn), None, None)
                    }
                };
                (
                    state,
                    scope,
                    canon.ratification_for_at(scope, a.ts_unix),
                    None,
                )
            }
            _ => continue,
        };
        let (state, since, refused) = verdict;
        let electorate = holders(scope, a.ts_unix);
        let answers = answers(a.id.as_str(), a.ts_unix);
        let mut out = Proposal {
            act: a.id.to_string(),
            by: key(&a.actor),
            via: None,
            text: words(a),
            adopts,
            setting: None,
            removes: None,
            replaces: Vec::new(),
            state,
            filed: a.ts_unix,
            since,
            deadline: None,
            electorate: keys(&electorate),
            unanswered: Vec::new(),
            needs: None,
            refused: refused.map(|r| refusal(&r, &electorate, (&a.id, a.ts_unix), &answers)),
            replaced_by: None,
            answers: said(a.id.as_str(), a.ts_unix),
            allows: None,
        };
        if state == State::Proposed {
            decider.pending(&mut out, (a, scope, a.ts_unix), rule, &electorate, &answers);
            deadlines.extend(out.deadline);
        }
        proposals.push(out);
    }
    let procedures = decider.in_force(at);
    let recheck = (all.iter().map(|a| a.ts_unix))
        .chain(deadlines)
        .filter(|t| *t > at)
        .min();
    let handed = kept.iter().map(|a| a.id.to_string()).collect();
    Reading {
        proposals,
        view: View {
            settings,
            rooms: rooms.changes(members, |a, filed| decider.stops(a, filed)),
        },
        procedures,
        recheck,
        unread,
        took,
        handed,
    }
}

/// Who holds each room inside the house other than the house's own: each grant and withdrawal of one as
/// canon-institution admits it, put to the procedures of the rooms covering it, so no one member gives or takes back a
/// room alone. Who belongs is the carrier's, never read here.
#[derive(Default)]
struct Rooms {
    /// Each grant or withdrawal of a room admitted, and from when.
    admitted: Vec<(Act, i64)>,
    /// Each grant or withdrawal of a room turned down, and who turned it down why.
    turned: Vec<(Act, Refusal)>,
    /// Each grant or withdrawal of a room still waiting, and when it was put to the room that decides it.
    asked: Vec<(Act, i64)>,
    /// Each join the house admitted, and from when: its decision, never a member (canon's view never reads it).
    joined: Vec<(Act, i64)>,
    /// Who belongs and each room admitted, as canon's projection: none where no room is given, the house's alone.
    view: Option<Projection>,
    /// canon-institution couldn't read some room: who holds it can't be known.
    unread: bool,
}

/// The room a grant or withdrawal in the record names: one inside the house, or the house itself for a join, a
/// grant of a place in it put to its own procedure. Who belongs is the carrier's: its own acts are never read here.
fn room_of(a: &Act, members: &[Act]) -> Option<Scope> {
    match &a.kind {
        _ if members.contains(a) => None,
        ActKind::Grant { scope, .. } => Some(scope.clone()),
        ActKind::Withdraw { scope, .. } if scope.as_str() != MEMBERS => Some(scope.clone()),
        _ => None,
    }
}

impl Rooms {
    /// Each room given in `kept`, read a level at a time from the house down: a room's grants are put to canon with
    /// every procedure in force and every room given above, and canon puts them to the room that made it.
    fn read(kept: &[Act], members: &[Act], at: i64, canon: &Canon) -> Rooms {
        let mut rooms = Rooms::default();
        let scopes: BTreeSet<(usize, Scope)> = (kept.iter())
            .filter_map(|a| room_of(a, members))
            .map(|s| (s.depth(), s))
            .collect();
        if scopes.is_empty() {
            return rooms;
        }
        let log = Log::from_acts(kept.to_vec());
        let depths: BTreeSet<usize> = scopes.iter().map(|(d, _)| *d).collect();
        for d in depths {
            rooms.view = rooms.project(&log, members, at);
            let holds = |a: &Act, s: Option<&Scope>, t| {
                rooms.holders(canon, s, t).contains(a.actor.as_str())
            };
            let decider = Decider::new(kept, members, at, holds, &rooms);
            let (mut read, mut joined, mut unread) = (Admitted::default(), Vec::new(), false);
            // Every procedure in force and every room given so far: which of them decides is canon's (Scope::given_by).
            let procedures = (decider.adopted.iter())
                .filter(|r| !decider.lapsed(r, at.saturating_add(1)))
                .map(|r| (r.act, r.since));
            let given = rooms.admitted.iter().map(|(a, t)| (a, *t));
            let stated: Vec<(&Act, i64)> = procedures.chain(given).collect();
            for (_, room) in scopes.iter().filter(|(e, _)| *e == d) {
                match admit(room, kept, members, &stated, at) {
                    Ok(found) if room.as_str() == MEMBERS => {
                        joined.extend(found.given);
                        read.refused.extend(found.refused);
                        read.asked.extend(found.asked);
                    }
                    Ok(found) => {
                        read.given.extend(found.given);
                        read.refused.extend(found.refused);
                        read.asked.extend(found.asked);
                    }
                    Err(_) => unread = true,
                }
            }
            drop(decider);
            rooms.admitted.extend(read.given);
            rooms.turned.extend(read.refused);
            rooms.asked.extend(read.asked);
            rooms.joined.extend(joined);
            rooms.unread |= unread;
        }
        rooms.view = rooms.project(&log, members, at);
        rooms
    }

    /// Each grant and withdrawal admitted, as the state says it, in the order they took effect.
    fn changes(
        &self,
        members: &[Act],
        stops: impl Fn(&Act, i64) -> Option<Stops>,
    ) -> Vec<RoomChange> {
        let mut out: Vec<RoomChange> = (self.admitted.iter().chain(&self.joined))
            .filter_map(|(a, from)| {
                let (holder, scope, change, until) = match &a.kind {
                    ActKind::Grant {
                        holder,
                        scope,
                        horizon,
                        ..
                    } => (holder, scope, Change::Given, *horizon),
                    ActKind::Withdraw { holder, scope, .. } => {
                        (holder, scope, Change::TakenBack, None)
                    }
                    _ => return None,
                };
                Some(RoomChange {
                    act: a.id.to_string(),
                    room: scope.to_string(),
                    holder: key(holder).unwrap_or_else(|| holder.clone()),
                    change,
                    from: *from,
                    until,
                    refused: None,
                    stops: None,
                })
            })
            .collect();
        for (a, filed) in &self.asked {
            let (ActKind::Grant { holder, scope, .. } | ActKind::Withdraw { holder, scope, .. }) =
                &a.kind
            else {
                continue;
            };
            out.push(RoomChange {
                act: a.id.to_string(),
                room: scope.to_string(),
                holder: key(holder).unwrap_or_else(|| holder.clone()),
                change: Change::Asked,
                from: *filed,
                until: None,
                refused: None,
                stops: stops(a, *filed),
            });
        }
        for (a, r) in &self.turned {
            let (ActKind::Grant { holder, scope, .. } | ActKind::Withdraw { holder, scope, .. }) =
                &a.kind
            else {
                continue;
            };
            out.push(RoomChange {
                act: a.id.to_string(),
                room: scope.to_string(),
                holder: key(holder).unwrap_or_else(|| holder.clone()),
                change: Change::TurnedDown,
                from: r.at,
                until: None,
                refused: Some(r.clone()),
                stops: None,
            });
        }
        // A grant canon ended at its holder's leaving the house: the carrier's act that let them go, and when.
        let grants = self.view.iter().flat_map(|v| v.grants());
        for g in grants.filter(|g| self.admitted.iter().any(|(a, _)| a.id == g.act)) {
            let Some(t) = g.withdrawn_at else { continue };
            let left = members.iter().find(|a| {
                a.ts_unix == t
                    && matches!(&a.kind, ActKind::Withdraw { holder, scope, .. }
                        if *holder == g.actor && scope.as_str() == MEMBERS)
            });
            if let Some(a) = left {
                out.push(RoomChange {
                    act: a.id.to_string(),
                    room: g.scope.to_string(),
                    holder: key(&g.actor).unwrap_or_else(|| g.actor.clone()),
                    change: Change::Left,
                    from: t,
                    until: None,
                    refused: None,
                    stops: None,
                });
            }
        }
        out.sort_by(|x, y| (x.from, &x.act).cmp(&(y.from, &y.act)));
        out
    }

    /// Who belongs, by the carrier, and each room admitted, from when: canon's projection of exactly those.
    fn project(&mut self, log: &Log, members: &[Act], at: i64) -> Option<Projection> {
        let stated = (members.iter())
            .filter(|a| a.ts_unix <= at)
            .map(|a| (a.id.clone(), a.ts_unix));
        let admitted = self.admitted.iter().map(|(a, t)| (a.id.clone(), *t));
        let effects: Vec<Effect> = (stated.chain(admitted))
            .map(|(source, effective_at)| Effect {
                source,
                effective_at,
            })
            .collect();
        let view = Projection::from_effects(log, &effects, at);
        self.unread |= view.is_err();
        view.ok()
    }

    /// Who holds `scope` at `t`, at its narrowest level, as canon reads holders.
    fn holders<'c>(&'c self, canon: &'c Canon, scope: Option<&Scope>, t: i64) -> BTreeSet<&'c str> {
        match &self.view {
            Some(v) => v.holders_at(scope, t),
            None => canon.holders_at(scope, t),
        }
    }

    /// The last moment before `t` that `scope` was taken back: a grant of exactly it ended, and none of it held then.
    fn back(&self, scope: &Scope, t: i64) -> Option<i64> {
        let grants: Vec<&canon_core::Grant> = (self.view.iter())
            .flat_map(|v| v.grants())
            .filter(|g| g.scope == *scope)
            .collect();
        let ends = (grants.iter())
            .flat_map(|g| g.withdrawn_at.into_iter().chain(g.horizon.map(|h| h + 1)));
        ends.filter(|e| *e < t && !grants.iter().any(|g| g.held_at(*e)))
            .max()
    }
}

/// The grants and withdrawals of `room` canon-institution admits, and from when: read from who belongs, the procedures
/// and rooms in force as `stated` (each from when it came into force), the room's own grants and withdrawals, and the
/// answers to them; canon puts them to the room that made it, so a nested room's own procedure never decides its holders.
fn admit(
    room: &Scope,
    kept: &[Act],
    members: &[Act],
    stated: &[(&Act, i64)],
    at: i64,
) -> Result<Admitted, String> {
    let own: Vec<&Act> = (kept.iter())
        .filter(|a| room_of(a, members).as_ref() == Some(room))
        .collect();
    let ids: BTreeSet<&str> = own.iter().map(|a| a.id.as_str()).collect();
    let about = |a: &&Act| matches!(&a.kind, ActKind::Position { about, .. } if ids.contains(about.as_str()));
    let answers: Vec<&Act> = kept.iter().filter(about).collect();
    let answered: BTreeSet<&str> = answers.iter().map(|a| a.id.as_str()).collect();
    let undoes = |a: &&Act| matches!(&a.kind, ActKind::Revert { targets, .. } if targets.iter().any(|t| answered.contains(t.as_str())));
    let undoings = kept.iter().filter(undoes);
    let mut acts: Vec<Act> = members.to_vec();
    acts.extend(stated.iter().map(|(a, _)| (*a).clone()));
    acts.extend(own.iter().chain(&answers).copied().chain(undoings).cloned());
    let effects = (members.iter().map(|a| (a, a.ts_unix)))
        .chain(stated.iter().copied())
        .map(|(a, t)| Effect {
            source: a.id.clone(),
            effective_at: t,
        })
        .collect();
    let arrangements = canon_institution::Arrangements {
        boundary: 0,
        effects,
        pending: Vec::new(),
    };
    let read = canon_institution::interpret(&Log::from_acts(acts), &arrangements, at)?;
    let admitted = (read.decisions().iter())
        .filter(|d| d.status() == canon_institution::AdmissionState::Admitted)
        .filter_map(|d| Some((own.iter().find(|a| a.id == *d.source())?, d.effective_at()?)));
    // Those turned down: canon names who and when only in a decision's serialized requirements.
    let deciders = read.projection().holders_at(Some(&room.given_by()), at);
    let refused = (read.decisions().iter())
        .filter(|d| d.status() == canon_institution::AdmissionState::Refused)
        .filter_map(|d| {
            let a = own.iter().find(|a| a.id == *d.source())?;
            let r = refused_by(&serde_json::to_value(d).ok()?)?;
            Some((
                (*a).clone(),
                refusal(&r, &deciders, (&a.id, d.filed), &answers),
            ))
        });
    let asked = (read.decisions().iter())
        .filter(|d| d.status() == canon_institution::AdmissionState::Proposed)
        .filter_map(|d| {
            Some((
                (*own.iter().find(|a| a.id == *d.source())?).clone(),
                d.filed,
            ))
        });
    Ok(Admitted {
        given: admitted.map(|(a, t)| ((*a).clone(), t)).collect(),
        refused: refused.collect(),
        asked: asked.collect(),
    })
}

/// A room's grants and withdrawals as canon-institution reads them: admitted, from when; turned down, by whom and
/// why; still waiting, from when they were put.
#[derive(Default)]
struct Admitted {
    given: Vec<(Act, i64)>,
    refused: Vec<(Act, Refusal)>,
    asked: Vec<(Act, i64)>,
}

/// When and by whom canon refused a decision, read from its serialized requirements: the first refused verdict.
fn refused_by(decision: &serde_json::Value) -> Option<(i64, String)> {
    let verdicts = decision.get("requirements")?.as_array()?.iter();
    let v = verdicts
        .filter_map(|r| r.get("verdict"))
        .find(|v| v.get("verdict").and_then(|k| k.as_str()) == Some("refused"))?;
    Some((v.get("at")?.as_i64()?, v.get("by")?.as_str()?.into()))
}

/// When a value ends of itself: a sanction's step past a word, a limit that says so.
fn until(v: &Value) -> Option<i64> {
    match v {
        Value::Sanction(s) => s.step.until(),
        Value::Limit(l) => l.until,
        _ => None,
    }
}

/// The room that decides a removal its author placed in `placed`, of a setting in `target` (none: the main room), as
/// canon's `Scope::over` says; the house's own room is the group's main one, above every other. None: canon refuses
/// it, placed below or beside what it ends.
fn removal_room(placed: &Scope, target: Option<&Scope>) -> Option<Option<Scope>> {
    if placed.as_str() == MEMBERS {
        return Some(None);
    }
    match placed.over(target, true) {
        Ok(Decides::Placed) => Some(Some(placed.clone())),
        Ok(Decides::Target | Decides::Each) => Some(target.cloned()),
        Err(_) => None,
    }
}

/// One sanction or repair as canon's ladder counts a decision: the rule it cites, a sanction as a conflict, a repair as
/// support.
struct Counts<'a> {
    act: &'a ActId,
    citing: Vec<ActId>,
    outcome: canon_core::Outcome,
}

impl canon_core::Counted for Counts<'_> {
    fn about(&self) -> &str {
        ""
    }
    fn citing(&self) -> &[ActId] {
        &self.citing
    }
    fn outcome(&self) -> canon_core::Outcome {
        self.outcome
    }
}

/// `cites` and every act it replaced, by canon's supersessions: a rule reworded keeps its ladder.
fn lineage(cites: &str, all: &[Act]) -> Vec<ActId> {
    let mut ids = alloc::vec![ActId::from_raw(cites)];
    let mut i = 0;
    while let Some(id) = ids.get(i).cloned() {
        for a in all.iter().filter(|a| a.id == id) {
            if let ActKind::Supersede { old, .. } = &a.kind {
                ids.extend(
                    old.iter()
                        .filter(|o| !ids.contains(o))
                        .cloned()
                        .collect::<Vec<_>>(),
                );
            }
        }
        i += 1;
    }
    ids
}

/// Whether puts[j] was in force just before `t`: agreed before then, not held out of force, and not ended by an
/// agreed removal or replacement before then. A lapse ends nothing it counts.
fn in_force(puts: &[Put], fates: &[Fate], j: usize, t: i64) -> bool {
    let id = puts[j].act.id.as_str();
    let ends = |q: &Put| q.removes.as_deref() == Some(id) || q.replaces.iter().any(|o| o == id);
    let ended = (puts.iter().zip(fates))
        .any(|(q, f)| ends(q) && f.held.is_none() && f.agreed.is_some_and(|a| a < t));
    let f = &fates[j];
    f.agreed.is_some_and(|a| a < t) && f.inert.is_none() && f.held.is_none() && !ended
}

/// Each sanction agreed, in the order they came into force, held to the ladder in force before it was filed: counted
/// by canon's ladder over this member's sanctions in force (conflicts) and repairs (support) on the cited rule's
/// lineage, in force strictly before its breach, so a second decision on one breach climbs no rung. One harder or
/// longer than its rung allows is held out of force; with no ladder in force it is said, never enforced. Returns what
/// each was allowed and why, so a page says what would carry.
fn ladder(puts: &[Put], fates: &mut [Fate], all: &[Act]) -> Vec<Option<super::Allowed>> {
    let value = |i: usize| match &puts[i].setting {
        Some(Ok(s)) => Some(&s.value),
        _ => None,
    };
    let mut out = alloc::vec![None; puts.len()];
    let mut order: Vec<usize> = (0..puts.len())
        .filter(|&i| fates[i].agreed.is_some() && fates[i].inert.is_none())
        .filter(|&i| matches!(value(i), Some(Value::Sanction(_))))
        .collect();
    order.sort_by_key(|&i| (fates[i].agreed, puts[i].filed, puts[i].act.id.clone()));
    for i in order {
        let (Some(Value::Sanction(s)), Some(since)) = (value(i), fates[i].agreed) else {
            continue;
        };
        let p = &puts[i];
        let covers = |q: &Put| match (&q.scope, &p.scope) {
            (None, _) => true,
            (Some(a), Some(b)) => a.covers(b),
            (Some(_), None) => false,
        };
        // The ladder in force before it was filed: of a room covering its own, the deepest, then the latest agreed.
        let ladder = (0..puts.len())
            .filter(|&j| covers(&puts[j]) && in_force(puts, fates, j, p.filed))
            .filter_map(|j| match value(j) {
                Some(Value::Ladder(l)) => Some((j, l)),
                _ => None,
            })
            .max_by_key(|(j, _)| {
                let depth = puts[*j].scope.as_ref().map_or(0, Scope::depth);
                (depth, fates[*j].agreed, puts[*j].act.id.clone())
            });
        let Some((at, ladder)) = ladder else {
            fates[i].held = Some(Why::NoLadder);
            continue;
        };
        // What canon counts is Eudoxia's to choose: what was in force on the member when the breach happened.
        let mut prior: Vec<(i64, Counts)> = Vec::new();
        for j in (0..puts.len()).filter(|&j| j != i && in_force(puts, fates, j, s.breach)) {
            let (cites, outcome) = match value(j) {
                Some(Value::Sanction(o)) if o.person == s.person => {
                    (&o.cites, canon_core::Outcome::Conflicts)
                }
                Some(Value::Repair(r)) if r.person == s.person => {
                    (&r.cites, canon_core::Outcome::Supported)
                }
                _ => continue,
            };
            let citing = alloc::vec![ActId::from_raw(cites)];
            let agreed = fates[j].agreed.expect("in force");
            let act = &puts[j].act.id;
            prior.push((
                agreed,
                Counts {
                    act,
                    citing,
                    outcome,
                },
            ));
        }
        // canon's ladder reads decisions in time order.
        prior.sort_by(|x, y| (x.0, x.1.act).cmp(&(y.0, y.1.act)));
        let lineage = lineage(&s.cites, all);
        let keyed = canon_core::Keyed::Cited(&lineage);
        let counted = canon_core::ladder(prior.iter().map(|(_, c)| c), keyed, true);
        let n = counted.len();
        let rung = ladder
            .rungs
            .get(n.min(ladder.rungs.len().saturating_sub(1)));
        out[i] = rung.map(|r| super::Allowed {
            counted: counted.iter().map(|c| c.act.to_string()).collect(),
            ladder: puts[at].act.id.to_string(),
            rung: r.clone(),
        });
        if !rung.is_some_and(|r| r.allows(&s.step, since)) {
            fates[i].held = Some(Why::Harsher);
        }
    }
    out
}

/// The member's own acceptance of `seat`, made once the group agreed it and by `at`: the earliest, by id.
fn accepted(acts: &[Act], seat: &str, member: &str, (since, at): (i64, i64)) -> Option<String> {
    let actor = alloc::format!("human:{member}");
    let names = |a: &&Act| match &a.kind {
        ActKind::Annotation { kind, body } => {
            kind == ACCEPTS
                && body.len() == 1
                && body.get("appointment").and_then(Json::as_str) == Some(seat)
        }
        _ => false,
    };
    (acts.iter().filter(names))
        .filter(|a| a.actor == actor && since <= a.ts_unix && a.ts_unix <= at)
        .map(|a| (a.ts_unix, a.id.to_string()))
        .min()
        .map(|(_, id)| id)
}

/// The words `act` was written with, if it has any.
fn words(act: &Act) -> Option<String> {
    match &act.kind {
        ActKind::Assert { text, .. }
        | ActKind::Supersede { text, .. }
        | ActKind::Ratification { text, .. } => Some(text.clone()),
        _ => None,
    }
}

/// A change of how a scope decides, agreed: in force for what is put there after `since`.
struct Adopted<'a> {
    act: &'a Act,
    scope: Option<&'a Scope>,
    rule: &'a Ratify,
    since: i64,
}

/// Canon's verdicts on the settings and on each change of procedure, read as time passes: a proposal is agreed (or
/// turned down) at the first moment the record as it stood then says so, and nothing written later reopens it.
struct Decider<'a> {
    members: &'a [Act],
    /// Who belongs, as the facts a wait is counted from.
    stated: Vec<Effect>,
    at: i64,
    /// Each answer, by what it answers; each undoing, by what it undoes.
    answers: BTreeMap<&'a str, Vec<&'a Act>>,
    undoings: BTreeMap<&'a str, Vec<&'a Act>>,
    /// Each change of procedure agreed, in the order put.
    adopted: Vec<Adopted<'a>>,
    /// Each change of procedure: the procedure it was decided under, and where it stands.
    changes: BTreeMap<ActId, (Ratify, Settled)>,
    /// Who holds each room inside the house, and when each was taken back.
    rooms: &'a Rooms,
}

/// A proposal as canon is asked it: its act, scope, and when it was put there.
type Asked<'p> = (&'p Act, Option<&'p Scope>, i64);

/// Where a proposal stands by some moment.
#[derive(Clone)]
enum Settled {
    Agreed(i64),
    Refused(i64, String),
    Waiting,
}

impl<'a> Decider<'a> {
    fn new(
        kept: &'a [Act],
        members: &'a [Act],
        at: i64,
        holds: impl Fn(&Act, Option<&Scope>, i64) -> bool,
        rooms: &'a Rooms,
    ) -> Self {
        let (mut answers, mut undoings) =
            (BTreeMap::<_, Vec<_>>::new(), BTreeMap::<_, Vec<_>>::new());
        for a in kept {
            match &a.kind {
                ActKind::Position { about, .. } => {
                    answers.entry(about.as_str()).or_default().push(a)
                }
                ActKind::Revert { targets, .. } => {
                    for t in targets {
                        undoings.entry(t.as_str()).or_default().push(a);
                    }
                }
                _ => {}
            }
        }
        let stated = (members.iter())
            .map(|a| Effect {
                source: a.id.clone(),
                effective_at: a.ts_unix,
            })
            .collect();
        let mut d = Decider {
            members,
            stated,
            at,
            answers,
            undoings,
            adopted: Vec::new(),
            changes: BTreeMap::new(),
            rooms,
        };
        // Each change of procedure in the order put, under the one its scope had then (deepest covering, else canon's
        // default, standing): its own adoption never decides it.
        let mut put: Vec<&Act> = (kept.iter())
            .filter(|a| a.ts_unix <= at && matches!(a.kind, ActKind::Ratification { .. }))
            .collect();
        put.sort_by(|x, y| (x.ts_unix, &x.id).cmp(&(y.ts_unix, &y.id)));
        for a in put {
            let ActKind::Ratification { rule, scope, .. } = &a.kind else {
                continue;
            };
            if !holds(a, scope.as_ref(), a.ts_unix) {
                continue;
            }
            let under = d.deciding(scope.as_ref(), a.ts_unix);
            let settled = d.settled((a, scope.as_ref(), a.ts_unix), &under, at);
            if let Settled::Agreed(since) = settled {
                d.adopted.push(Adopted {
                    act: a,
                    scope: scope.as_ref(),
                    rule,
                    since,
                });
            }
            d.changes.insert(a.id.clone(), (under, settled));
        }
        d
    }

    /// The procedure deciding a change of how `scope` decides, put at `t`: the deepest adopted covering it before then.
    fn deciding(&self, scope: Option<&Scope>, t: i64) -> Ratify {
        let covers = |r: &&Adopted| match (r.scope, scope) {
            (None, _) => true,
            (Some(s), Some(target)) => s.covers(target),
            (Some(_), None) => false,
        };
        self.deepest(t, covers)
            .map_or(Ratify::Standing, |r| r.rule.clone())
    }

    /// The deepest procedure in force before `t` whose scope `covers` asks for, the latest adopted among equals.
    fn deepest(&self, t: i64, covers: impl Fn(&&Adopted) -> bool) -> Option<&Adopted<'a>> {
        let depth = |r: &Adopted| r.scope.map_or(0, Scope::depth);
        (self.adopted.iter())
            .filter(|r| r.since < t && !self.lapsed(r, t))
            .filter(covers)
            .max_by(|x, y| {
                let key = |r: &Adopted| (depth(r), r.since, r.act.ts_unix, r.act.id.clone());
                key(x).cmp(&key(y))
            })
    }

    /// Whether `r`, adopted for a room, lapsed by `t`: the room was taken back once it was in force, so the people it
    /// was adopted for no longer hold the room.
    fn lapsed(&self, r: &Adopted, t: i64) -> bool {
        let back = r.scope.and_then(|s| self.rooms.back(s, t));
        back.is_some_and(|m| r.since <= m)
    }

    /// The procedure adopted for exactly `scope` (none: the group's main one) and in force before `t`. A room taken
    /// back is decided by the deepest procedure covering it, as canon decides a room with no procedure of its own.
    fn rule(&self, scope: Option<&Scope>, t: i64) -> Option<&Ratify> {
        let own = (self.adopted.iter())
            .filter(|r| r.scope == scope && r.since < t && !self.lapsed(r, t))
            .max_by(|x, y| {
                (x.since, x.act.ts_unix, &x.act.id).cmp(&(y.since, y.act.ts_unix, &y.act.id))
            });
        let back = scope.and_then(|s| self.rooms.back(s, t));
        let above = |r: &&Adopted| match (r.scope, scope) {
            (None, s) => s.is_some(),
            (Some(a), Some(s)) => a.covers(s) && a != s,
            (Some(_), None) => false,
        };
        match (own, back) {
            (Some(r), _) => Some(r.rule),
            (None, Some(_)) => self.deepest(t, above).map(|r| r.rule),
            (None, None) => None,
        }
    }

    /// Each scope's procedure in force at `at`, the group's main one (none) first.
    fn in_force(&self, at: i64) -> Procedures {
        let scopes: BTreeSet<Option<&Scope>> = self.adopted.iter().map(|r| r.scope).collect();
        (scopes.into_iter())
            .filter_map(|s| {
                let r = self.rule(s, at.saturating_add(1))?;
                Some((s.map(|s| s.as_str().to_string()), procedure(r)))
            })
            .collect()
    }

    fn asked<'p>((act, scope, filed): Asked<'p>) -> canon_core::Proposal<'p> {
        canon_core::Proposal {
            id: &act.id,
            scope,
            at: filed,
            actor: &act.actor,
        }
    }

    /// The record as it bears on `p` alone: who belongs and who holds each room when it was put, `p`, each answer to it
    /// and each undoing of an answer. Canon's verdict on `p` reads nothing else, so it is read from this.
    fn own(&self, (p, _, filed): Asked) -> Vec<&'a Act> {
        let answers = self
            .answers
            .get(p.id.as_str())
            .into_iter()
            .flatten()
            .copied();
        let undone = |a: &&'a Act| {
            self.undoings
                .get(a.id.as_str())
                .into_iter()
                .flatten()
                .copied()
        };
        let answers: Vec<&'a Act> = answers.collect();
        let undoings: Vec<&'a Act> = answers.iter().flat_map(undone).collect();
        let rooms = (self.rooms.admitted.iter()).filter(|(_, t)| *t <= filed);
        (self.members.iter())
            .chain(rooms.map(|(a, _)| a))
            .chain(answers)
            .chain(undoings)
            .collect()
    }

    /// `p` under `rule`, by `until`: judged at each moment something bearing on it was written, or a wait ends, from
    /// its filing.
    fn settled(&self, asked: Asked, rule: &Ratify, until: i64) -> Settled {
        let (act, _, filed) = asked;
        let own = self.own(asked);
        let mut times: BTreeSet<i64> = own.iter().map(|a| a.ts_unix).collect();
        times.extend(canon_institution::waits(rule, filed, &self.stated));
        times.insert(until);
        for t in times.into_iter().filter(|t| filed <= *t && *t <= until) {
            let then = own
                .iter()
                .filter(|a| a.ts_unix <= t || self.members.contains(a));
            let mut acts: Vec<Act> = then.map(|a| (*a).clone()).collect();
            acts.push(act.clone());
            let canon = Log::from_acts(acts).derive_at(t);
            match canon.ratify_under(rule, &Self::asked(asked), t) {
                Verdict::Ratified { since, .. } if since <= t => return Settled::Agreed(since),
                Verdict::Refused { at, by, .. } if at <= t => return Settled::Refused(at, by),
                _ => {}
            }
        }
        Settled::Waiting
    }

    /// Whether puts[i] still waits at `t`: neither agreed nor turned down nor taken away by then. Read from what is
    /// already decided of it (`fates[i]`, settled once and never reopened), so it derives nothing.
    fn open(&self, puts: &[Put], fates: &[Fate], i: usize, t: i64) -> bool {
        let p = &puts[i];
        if self.rule(p.room.as_ref(), p.filed).is_none() {
            return false;
        }
        let id = p.act.id.as_str();
        let taken = (puts.iter().zip(fates))
            .any(|(r, f)| r.removes.as_deref() == Some(id) && f.agreed.is_some_and(|s| s <= t));
        let f = &fates[i];
        let decided =
            f.agreed.is_some_and(|s| s <= t) || f.refused.as_ref().is_some_and(|(r, _)| *r <= t);
        !decided && !taken
    }

    /// The record as it bears on `p` alone, `p` with it, as canon reads it now.
    fn canon_of(&self, asked: Asked) -> Canon {
        let mut acts: Vec<Act> = self.own(asked).into_iter().cloned().collect();
        acts.push(asked.0.clone());
        Log::from_acts(acts).derive_at(self.at)
    }

    /// The vote on `p` canon counts now under `rule`, read from `canon`, the record as it bears on `p`.
    fn vote(&self, canon: &Canon, asked: Asked, rule: &Ratify) -> Vote {
        let (_, scope, filed) = asked;
        let first = Vote::Open {
            since: filed,
            first: true,
        };
        let Ratify::Twice { each, between } = rule else {
            return first;
        };
        // Canon's first vote is `each` alone from the filing, as ratify_under judges it: still open, it is the one.
        let carried = match canon.ratify_under(each, &Self::asked(asked), self.at) {
            Verdict::Ratified { since, .. } if since <= self.at => since,
            _ => return first,
        };
        let opens = canon.second_vote_opens(between, scope, carried);
        match opens {
            Some(since) if since <= self.at => Vote::Open {
                since,
                first: false,
            },
            opens => Vote::Between(opens),
        }
    }

    /// Whether yeses now from `yes` would carry `p`, in `scope`, under `rule`.
    fn carries(&self, asked: Asked, rule: &Ratify, yes: &[&str]) -> bool {
        let words: Vec<_> = yes.iter().map(|w| (*w, canon_core::Pull::Toward)).collect();
        matches!(
            self.sway(asked, rule, &words, self.at),
            Verdict::Ratified { .. }
        )
    }

    /// Whether `no` saying no now would stop the room's grant or withdrawal `a`, put at `filed`, under the procedure
    /// of the room that decides it, and who could: how many nos, and whose. None where it isn't open to a vote now.
    fn stops(&self, a: &Act, filed: i64) -> Option<Stops> {
        let (ActKind::Grant { scope, .. } | ActKind::Withdraw { scope, .. }) = &a.kind else {
            return None;
        };
        let by = scope.given_by();
        let rule = self.rule((by.as_str() != MEMBERS).then_some(&by), filed)?;
        let asked = (a, Some(&by), filed);
        let canon = self.canon_of(asked);
        let electorate = canon.holders_at(Some(&by), filed);
        // Anyone who decides it: a no again from one who said no adds none, so they are never named.
        let pool: Vec<&str> = electorate
            .iter()
            .filter(|p| key(p).is_some())
            .copied()
            .collect();
        // Each no, and each yes of the rest, as words said now, judged once any wait it has is over. A no already said
        // stands, as canon counts it: the rest are those who haven't said one.
        let own = self.own(asked);
        let words = last_words((&a.id, filed), &own, self.at);
        let undecided = |w: &str| words.get(w) != Some(&canon_core::Pull::Against);
        let after = canon_institution::waits(rule, filed, &self.stated).into_iter();
        let over = after.chain([self.at]).max().unwrap_or(self.at);
        let said = |no: &[&str], rest: bool| {
            let words: Vec<(&str, canon_core::Pull)> = (pool.iter().copied())
                .filter_map(|w| match no.contains(&w) {
                    true => Some((w, canon_core::Pull::Against)),
                    false => (rest && undecided(w)).then_some((w, canon_core::Pull::Toward)),
                })
                .collect();
            self.sway(asked, rule, &words, if rest { over } else { self.at })
        };
        let refuses = |no: &[&str]| matches!(said(no, false), Verdict::Refused { .. });
        // Unable to pass: not carried with everyone else's yes. Where no nos are needed for that (a second vote still to
        // come), `needs` finds none and it isn't said.
        let passes = |no: &[&str]| matches!(said(no, true), Verdict::Ratified { .. });
        let fails = |no: &[&str]| !passes(no);
        let nos = |n: Needs| Nos {
            nos: n.yeses,
            from: n.from,
        };
        let refused = needs(&pool, refuses).map(nos);
        let cannot_pass = needs(&pool, fails).map(nos);
        (refused.is_some() || cannot_pass.is_some()).then_some(Stops {
            refused,
            cannot_pass,
        })
    }

    /// canon's verdict on `p` by `when`, were each of `words` said now, a no with a reason.
    fn sway(
        &self,
        (p, scope, filed): Asked,
        rule: &Ratify,
        words: &[(&str, canon_core::Pull)],
        when: i64,
    ) -> Verdict {
        let who: Vec<&str> = words.iter().map(|(w, _)| *w).collect();
        // A word asked after is dated now, so its sayer's word in this same second gives way to it: canon would order
        // the two by act id, and a renaming could change who is said to carry it. Earlier words stand.
        let swayed = |a: &Act| {
            matches!(&a.kind, ActKind::Position { about, .. } if *about == p.id.as_str())
                && a.ts_unix >= self.at
                && who.contains(&a.actor.as_str())
        };
        let own = self.own((p, scope, filed));
        let gone: BTreeSet<&str> = own
            .iter()
            .filter(|a| swayed(a))
            .map(|a| a.id.as_str())
            .collect();
        let undoes_gone = |a: &Act| matches!(&a.kind, ActKind::Revert { targets, .. } if targets.iter().all(|t| gone.contains(t.as_str())));
        let kept = own.into_iter().filter(|a| !swayed(a) && !undoes_gone(a));
        let mut acts: Vec<Act> = kept.cloned().collect();
        acts.push(p.clone());
        let said =
            |(w, pull): &(&str, canon_core::Pull)| Act::new(position(&p.id, *pull), self.at, *w);
        acts.extend(words.iter().map(said));
        let canon = Log::from_acts(acts).derive_at(when);
        canon.ratify_under(rule, &Self::asked((p, scope, filed)), when)
    }

    /// While `out` waits under `rule`, of the vote canon counts now (`electorate` its first one's people, `answered`
    /// the answers canon counts): whom it still waits on, how many more yeses carry it and whose (anyone whose latest
    /// word in it isn't yes, who said no included), and when its wait ends. Between two votes it waits on nobody.
    fn pending(
        &self,
        out: &mut Proposal,
        asked: Asked,
        rule: &Ratify,
        electorate: &BTreeSet<&str>,
        answered: &[&Act],
    ) {
        let p = asked.0;
        let canon = self.canon_of(asked);
        let ends = canon_institution::waits(rule, asked.2, &self.stated);
        let (since, first) = match self.vote(&canon, asked, rule) {
            Vote::Open { since, first } => (since, first),
            Vote::Between(opens) => {
                out.deadline = ends.into_iter().chain(opens).filter(|t| *t > self.at).min();
                return;
            }
        };
        // A second vote is put to whoever holds the scope when it opens, and counts only what is said after then.
        let second;
        let electorate = match first {
            true => electorate,
            false => {
                second = canon.holders_at(asked.1, since);
                out.electorate = keys(&second);
                &second
            }
        };
        // A second vote counts only what is said after it opens (canon's `judge_twice`); a first, every answer.
        let answered: Vec<&Act> = answered
            .iter()
            .copied()
            .filter(|a| first || a.ts_unix > since)
            .collect();
        let writer = first.then_some(p.actor.as_str());
        out.unanswered = keys(&waiting(electorate, writer, &p.id, &answered));
        let pool = unswayed(electorate, writer, (&p.id, asked.2), &answered);
        out.needs = needs(&pool, |yes| self.carries(asked, rule, yes));
        out.deadline = ends.into_iter().filter(|t| *t > self.at).min();
    }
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

/// Most readings an unsure slice is judged under: past it they can't all be read, so every question waits as unsure.
const READINGS: usize = 64;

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

/// The acts of `slice` whose signatures canon counts, and the ids of those it doesn't.
fn counted(slice: &Slice) -> (Vec<Act>, Vec<ActId>) {
    let all: Vec<Act> = slice.members.iter().chain(&slice.acts).cloned().collect();
    let unverified: Vec<ActId> = (canon_core::sign::verify(&all).unverified.into_iter())
        .map(|(id, _)| id)
        .collect();
    let counts = |a: &Act| !unverified.contains(&a.id);
    (all.into_iter().filter(counts).collect(), unverified)
}

/// A yes to `id`, as one nobody has written yet would be.
/// A word asked after: a yes, or a no with a reason, since only a reasoned no is an objection canon refuses on.
fn position(id: &ActId, pull: canon_core::Pull) -> ActKind {
    let because = match pull {
        canon_core::Pull::Toward => String::new(),
        canon_core::Pull::Against => String::from("No."),
    };
    ActKind::Position {
        about: id.to_string(),
        citing: None,
        pull,
        because,
    }
}

/// The vote canon counts on a proposal now.
enum Vote {
    /// Open since a moment: an answer after it counts, and in a first vote the proposal is its writer's yes.
    Open { since: i64, first: bool },
    /// Between a twice rule's votes: the second opens then, once anyone knows when.
    Between(Option<i64>),
}

/// Most people whose yeses are asked after: past it, how many more yeses carry something isn't said.
const ASKED: usize = 32;

/// How many more yeses from `pool` carry something, by `carries`, and whose: none if all of theirs wouldn't.
fn needs(pool: &[&str], carries: impl Fn(&[&str]) -> bool) -> Option<Needs> {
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

/// Who of `electorate` hasn't answered `id`, whose `writer` (if their proposal is their yes) never waits: people only.
fn waiting<'a>(
    electorate: &BTreeSet<&'a str>,
    writer: Option<&str>,
    id: &ActId,
    acts: &[&Act],
) -> Vec<&'a str> {
    let answered: BTreeSet<&str> = (acts.iter())
        .filter_map(|a| match &a.kind {
            ActKind::Position { about, .. } if about == id.as_str() => Some(a.actor.as_str()),
            _ => None,
        })
        .collect();
    let waits = |a: &&&str| Some(**a) != writer && !answered.contains(**a) && key(a).is_some();
    electorate.iter().filter(waits).copied().collect()
}

/// Who of `electorate` could still add a yes to `id`, put at `filed`: people whose latest word canon counts isn't yes,
/// so who never answered or last said no; `writer`, whose proposal is their yes, only after their own no.
fn unswayed<'a>(
    electorate: &BTreeSet<&'a str>,
    writer: Option<&str>,
    (id, filed): (&ActId, i64),
    acts: &[&Act],
) -> Vec<&'a str> {
    let latest = last_words((id, filed), acts, i64::MAX);
    let open = |a: &&&str| match latest.get(**a) {
        Some(pull) => *pull != canon_core::Pull::Toward,
        None => Some(**a) != writer,
    };
    let people = electorate.iter().filter(|a| key(a).is_some());
    people.filter(open).copied().collect()
}

/// Whether a word dated `said` answers what was put at `filed`: canon counts none dated before it (canon-core
/// ratify.rs `answers`, which canon keeps private), so what is shown matches what canon counted.
fn answers_at(said: i64, filed: i64) -> bool {
    said >= filed
}

/// Each person's last word on `id`, put at `filed`, at or before `by`, as canon's tally reads them in time order.
fn last_words<'a>(
    (id, filed): (&ActId, i64),
    acts: &[&'a Act],
    by: i64,
) -> BTreeMap<&'a str, canon_core::Pull> {
    let mut latest: BTreeMap<&str, (i64, canon_core::Pull)> = BTreeMap::new();
    let answer = |a: &&&Act| a.ts_unix <= by && answers_at(a.ts_unix, filed);
    for a in acts.iter().filter(answer) {
        if let ActKind::Position { about, pull, .. } = &a.kind
            && about == id.as_str()
            && latest
                .get(a.actor.as_str())
                .is_none_or(|(t, _)| *t <= a.ts_unix)
        {
            latest.insert(a.actor.as_str(), (a.ts_unix, *pull));
        }
    }
    latest
        .into_iter()
        .map(|(who, (_, pull))| (who, pull))
        .collect()
}

fn keys<'a>(actors: impl IntoIterator<Item = &'a &'a str>) -> Vec<String> {
    actors.into_iter().filter_map(|a| key(a)).collect()
}

/// Who turned `asked` (its id, and when it was put) down and why, from canon's refusal `(at, by)`: the objector it
/// names, or else those of `electorate` who said no.
fn refusal(
    (at, by): &(i64, String),
    electorate: &BTreeSet<&str>,
    asked: (&ActId, i64),
    acts: &[&Act],
) -> Refusal {
    if let Some(by) = key(by) {
        return Refusal {
            why: Turned::Objection,
            by: alloc::vec![by],
            at: *at,
        };
    }
    // Each decider's last word by the refusal: a no said after never rewrites who refused it.
    let stood = last_words(asked, acts, *at);
    let no = |(actor, pull): (&&str, &canon_core::Pull)| {
        (*pull == canon_core::Pull::Against && electorate.contains(actor)).then(|| key(actor))
    };
    let mut by: Vec<String> = stood.iter().filter_map(no).flatten().collect();
    by.sort();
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
