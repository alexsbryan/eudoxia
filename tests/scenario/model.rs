//! The expected answer, written a second way: sets and comparisons
//! over the story's plain data. It imports nothing from the library.
use super::story::*;
use std::collections::{BTreeMap, BTreeSet};

/// What one required seat says to an ask.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Voice {
    Yes,
    No,
    /// The only thing in the way is a stated amount above this ceiling.
    Over {
        what: String,
        limit: i64,
    },
    /// No note in front of it: it waits on one from someone in the seat.
    NeedsNote {
        from: BTreeSet<String>,
    },
    /// The note has a ceiling the ask states no amount for.
    NeedsAmount(BTreeSet<String>),
    /// Two successors claim the seat, so it gives nothing until that is settled.
    Frozen,
    /// Something the model has no word for; it never equals an expected answer.
    Unread(String),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Said {
    Opens,
    Refused,
    NotYet,
    /// No rule covers the thing, so there is no lock to ask.
    NoDoor,
    /// The lock would not judge at all: its copy of the book is too old.
    NoAnswer,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Judged {
    pub said: Said,
    pub seats: BTreeMap<String, Voice>,
}
impl Judged {
    /// A no beats a not-yet, a not-yet beats a yes, and every seat is heard.
    pub fn of(seats: BTreeMap<String, Voice>) -> Self {
        let no = |v: &Voice| matches!(v, Voice::No | Voice::Over { .. } | Voice::Unread(_));
        let said = if seats.is_empty() {
            Said::NoDoor
        } else if seats.values().any(no) {
            Said::Refused
        } else if seats.values().all(|v| *v == Voice::Yes) {
            Said::Opens
        } else {
            Said::NotYet
        };
        Self { said, seats }
    }
}

pub fn answer(story: &Story, ask: &Ask) -> Judged {
    let at = ask.at.expect("the lock stamps every ask");
    let rules = story.rules_for(ask.thing, at).into_iter();
    Judged::of(
        rules
            .map(|rule| (rule.seat.to_string(), voice(story, rule, ask, at)))
            .collect(),
    )
}

/// `child` asks for no more than `parent` gives. Passing a note on uses up a pass.
fn within(parent: &Terms, child: &Terms, passed_on: bool) -> bool {
    !child.things.is_empty()
        && child.things.is_subset(&parent.things)
        && !child.may.is_empty()
        && child.may.is_subset(&parent.may)
        && parent.from <= child.from
        && child.until <= parent.until
        && (parent.ceilings.iter()).all(|(what, limit)| {
            child
                .ceilings
                .get(what)
                .is_some_and(|restated| restated <= limit)
        })
        && if passed_on {
            child.passes < parent.passes
        } else {
            child.passes <= parent.passes
        }
}

fn voice(story: &Story, rule: &Rule, ask: &Ask, at: i64) -> Voice {
    let names = |set: BTreeSet<Name>| set.into_iter().map(String::from).collect();
    if !rule.terms.may.contains(ask.op) {
        return Voice::No;
    }
    if story.fork(rule.seat, at).is_some() {
        return Voice::Frozen;
    }
    let holders = story.holders(rule.seat, at);
    if holders.is_empty() {
        return Voice::No;
    }
    let chain = match ask.shows.get(rule.seat) {
        None => {
            return Voice::NeedsNote {
                from: names(holders),
            };
        }
        Some(Shown::Note(note)) => story.chain(*note),
        Some(Shown::No | Shown::Slip(_)) => return Voice::No,
    };
    let (first, last) = (chain[0], chain[chain.len() - 1]);
    let stands = |note: &Note| {
        note.signed_as.is_none()
            && note.seat == rule.seat
            && (story.rule(note.seat, note.written)).is_some_and(|cited| cited.terms == rule.terms)
            && note.withdrawn.is_none_or(|withdrawn| at < withdrawn)
            && note.terms.from <= at
            && at < note.terms.until
    };
    let rooted = holders.contains(first.by)
        && rule.terms.from <= at
        && at < rule.terms.until
        && within(&rule.terms, &first.terms, false);
    let linked = chain
        .windows(2)
        .all(|pair| pair[1].by == pair[0].to && within(&pair[0].terms, &pair[1].terms, true));
    let fits = last.to == ask.who
        && last.terms.things.contains(ask.thing)
        && last.terms.may.contains(ask.op);
    if !(chain.iter().all(|note| stands(note)) && rooted && linked && fits) {
        return Voice::No;
    }
    let stated = |what: &Name| ask.amounts.get(what);
    let over = (last.terms.ceilings.iter())
        .find(|(what, limit)| stated(what).is_some_and(|amount| amount > *limit));
    if let Some((what, limit)) = over {
        return Voice::Over {
            what: what.to_string(),
            limit: *limit,
        };
    }
    let unstated: BTreeSet<Name> = (last.terms.ceilings.keys())
        .filter(|what| stated(what).is_none())
        .copied()
        .collect();
    if !unstated.is_empty() {
        return Voice::NeedsAmount(names(unstated));
    }
    Voice::Yes
}
