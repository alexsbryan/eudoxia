// SPDX-License-Identifier: AGPL-3.0-or-later
//! How much a gap in a house's record holds, judged on what a carrier verified before: the writers whose newest entry
//! it held (a rollback never reads whole) and who wrote House rules. The carrier keeps [`Remembered`] as it likes and
//! hands it back; this says what to keep next, and never reads a file.
//!
//! Ported from svrngs crates/svrngs-node/src/door/house.rs@052c72d04 (working tree, sha256 7511b033…5167), behaviour
//! kept: `Kept` (as [`Remembered`], the same JSON), `Kept::regressed`, `Kept::learned`, `pens`, `Caution`, `Caught`,
//! and the caution of `decided` and `judged`.
use super::record::{Entry, Read, Record, RecordGap, Whose, read_entries};
use super::{Adoption, Answer, Question, Reason, Verdict, decide};
use alloc::{
    boxed::Box,
    collections::{BTreeMap, BTreeSet},
    string::{String, ToString},
    vec::Vec,
};
use canon_core::Scope;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// How much a gap between verified entries holds. Light: a house with a sign of House rules, or a House rules writer's
/// gap. Strict: any.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Caution {
    Light,
    Strict,
}

/// What caution did to an answer: paused it on a gap, or let it through where strict caution would have paused it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Caught {
    Paused,
    LetThrough,
}

/// What a carrier verified of a group's house, never cleared by missing evidence: each writer's newest entry (its
/// place and id), who wrote House rules, and what caution did: how often it began to pause or let through, and last.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Remembered {
    pub heads: BTreeMap<String, (u64, String)>,
    #[serde(default)]
    pub writers: BTreeSet<String>,
    #[serde(default)]
    pub paused: u64,
    #[serde(default)]
    pub let_through: u64,
    #[serde(default)]
    pub last: Option<Caught>,
}

/// One answer judged on a record and what was remembered: decide's answer with caution's, whose record it waits on,
/// what caution did, and what to remember next.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decided {
    pub answer: Answer,
    pub whose: Whose,
    pub caught: Option<Caught>,
    pub remembered: Remembered,
}

/// Each key whose entry in `entries` is a House rules entry.
fn pens<'a>(entries: &'a [Entry], app: &'a str) -> impl Iterator<Item = &'a String> {
    let rules = move |e: &&Entry| {
        (e.payload.as_ref())
            .and_then(|p| p.get("app"))
            .and_then(Value::as_str)
            == Some(app)
    };
    entries.iter().filter(rules).map(|e| &e.actor)
}

impl Remembered {
    /// `held`'s gaps, and one for each writer whose newest entry held before is gone, its head kept: a rollback never
    /// reads whole. Each writer's newest entry held now is remembered.
    pub fn regressed(&mut self, entries: &[Entry], held: &[RecordGap]) -> Vec<RecordGap> {
        let refused = held.iter().filter_map(|g| match g {
            RecordGap::Refused { id, .. } => Some(id),
            _ => None,
        });
        let ids: BTreeSet<&String> = entries.iter().map(|e| &e.id).chain(refused).collect();
        let mut gaps = held.to_vec();
        let lost: BTreeMap<String, u64> = (self.heads.iter())
            .filter(|(_, (_, id))| !ids.contains(id))
            .map(|(a, (seq, _))| (a.clone(), *seq))
            .collect();
        for (actor, &seq) in &lost {
            let (actor, from, to) = (actor.clone(), seq, seq);
            gaps.push(RecordGap::SequenceHole { actor, from, to });
        }
        for e in entries.iter().filter(|e| !lost.contains_key(&e.actor)) {
            let head = self.heads.get(&e.actor);
            if head.is_none_or(|(s, i)| (e.seq, &e.id) > (*s, i)) {
                self.heads.insert(e.actor.clone(), (e.seq, e.id.clone()));
            }
        }
        gaps
    }

    /// What one answer verified, remembered: who writes House rules, and when caution began to do something new.
    pub fn learned(&mut self, entries: &[Entry], app: &str, caught: Option<Caught>) {
        self.writers.extend(pens(entries, app).cloned());
        let began = self.last != caught;
        match caught.filter(|_| began) {
            Some(Caught::Paused) => self.paused += 1,
            Some(Caught::LetThrough) => self.let_through += 1,
            None => {}
        }
        self.last = caught;
    }
}

/// What caution does to `answer`, decided on `read` of `record`, with `writers` remembered: under Light, a gap between
/// verified entries holds only a house with a sign of House rules (its adoption said, or a House rules writer's gap).
/// A paused answer is [`Reason::Incomplete`] and offers nothing.
pub fn cautioned(
    answer: &mut Answer,
    (record, read): (&Record, &Read),
    caution: Caution,
    writers: &BTreeSet<String>,
) -> Option<Caught> {
    // Light's stated limit: a first copy, a tail not seen yet and no gap, may let in a use the whole rule withholds. It
    // keeps verified agreements only.
    let penned =
        |a: &String| writers.contains(a) || pens(&record.entries, &record.app).any(|w| w == a);
    let sign = answer.adoption != Adoption::NotAdopted || read.between.iter().any(penned);
    let holed = !read.slice.complete && answer.verdict != Verdict::Inapplicable;
    let caught = match (holed, caution, sign) {
        (false, ..) => None,
        (true, Caution::Light, false) => Some(Caught::LetThrough),
        (true, ..) => Some(Caught::Paused),
    };
    if caught == Some(Caught::Paused) {
        answer.verdict = Verdict::Unknown(Reason::Incomplete);
        answer.offer = None;
    }
    caught
}

/// `question` asked of `record`'s house kept in `room` at `at`, under `caution`, on what was `remembered`: the record
/// read with each writer's lost newest entry a gap, judged by [`decide`], held by caution, and what to remember next.
pub fn decide_record(
    record: &Record,
    room: &Scope,
    (at, question): (i64, &Question),
    (caution, remembered): (Caution, &Remembered),
) -> Decided {
    let mut next = remembered.clone();
    let gaps = next.regressed(&record.entries, &record.gaps);
    let record = Record {
        gaps,
        ..record.clone()
    };
    let read = read_entries(&record, room);
    let mut answer = decide(&read.slice, room, at, question);
    let caught = cautioned(&mut answer, (&record, &read), caution, &next.writers);
    next.learned(&record.entries, &record.app, caught);
    Decided {
        answer,
        whose: read.whose,
        caught,
        remembered: next,
    }
}

/// `answer` when what was remembered of a known house is lost (unread, or not kept): a house this carrier knew to
/// have House rules writers, or any under Strict caution, is [`Reason::Unread`]; a lender's own answer stands.
pub fn forgotten(answer: &mut Answer, caution: Caution, remembered: &Remembered) {
    let known = caution == Caution::Strict || !remembered.writers.is_empty();
    if known && answer.verdict != Verdict::Inapplicable {
        answer.verdict = Verdict::Unknown(Reason::Unread);
        answer.offer = None;
    }
}

/// What a surface sends: the record read, or a question of it decided too.
#[derive(Deserialize)]
#[serde(tag = "call", rename_all = "snake_case", deny_unknown_fields)]
enum Asked {
    Read {
        record: Record,
        room: String,
    },
    Decide {
        record: Record,
        room: String,
        at: i64,
        question: Box<Question>,
        caution: Caution,
        #[serde(default)]
        remembered: Remembered,
    },
}

/// [`read_entries`] or [`decide_record`] over JSON, for a surface that holds its record as JSON: `{"ok": …}`, a
/// [`Read`] or a [`Decided`]; or `{"error": …}` for anything not exactly an `Asked`, never a default.
pub fn record_json(input: &str) -> String {
    // Said without where in the text it failed, which depends on how a surface wrote its JSON.
    let said = |e: serde_json::Error| {
        e.to_string()
            .split(" at line ")
            .next()
            .map_or(String::new(), String::from)
    };
    let room = |r: &str| Scope::new(r).ok_or_else(|| String::from("not a room"));
    let answer = serde_json::from_str::<Asked>(input)
        .map_err(said)
        .and_then(|a| match a {
            Asked::Read { record, room: r } => {
                Ok(serde_json::json!({ "ok": read_entries(&record, &room(&r)?) }))
            }
            Asked::Decide {
                record,
                room: r,
                at,
                question,
                caution,
                remembered,
            } => {
                let decided =
                    decide_record(&record, &room(&r)?, (at, &question), (caution, &remembered));
                Ok(serde_json::json!({ "ok": decided }))
            }
        });
    answer
        .unwrap_or_else(|e| serde_json::json!({ "error": e }))
        .to_string()
}
