//! D: what a group's history permits, written from what each procedure means and nothing else. It reads the story
//! alone and calls nothing of the library, so where it and the door differ, one of them is wrong.
//!
//! The meaning, as canon states it and the group's rules say it:
//! - a proposal is decided under the procedure its scope had when it was put (one adopted before that moment);
//!   a change of procedure is decided under the one in force for its scope, else the group's main one;
//! - only someone who belongs puts a proposal, and its proposer counts as a yes;
//! - an answer counts from when it is given, if it comes after the proposal was put and its writer belongs then,
//!   until its writer takes it back;
//! - each person counts once, by their latest word: a no takes back their yes, the proposer's own included, a yes
//!   takes back their no, and the same word again is still one;
//! - a majority or unanimous is a share of a whole: the people who belong when it is put. A threshold or consent has
//!   no whole: it counts whoever belongs when they answer, yes or no alike, someone who joined after it was put too;
//! - majority: more than half say yes; unanimous: all do, one reasoned no refuses; threshold: so many yeses carry
//!   it, so many noes refuse it; consent: it holds once its days pass with no reasoned no;
//!   majority and threshold count every no, unanimous and consent only one with a reason; a majority is refused
//!   once it can no longer be reached;
//! - decided at the first moment it carries or is refused, and never reopened;
//! - a proposer takes back their own proposal alone only while it waits; ending a rule in force is the group's;
//! - a command approval counts only as its lender's, in the words of its one form, from when it is put to the room;
//! - a person's agent speaks as them, never as one more voter;
//! - an entry not tied to one key by its own is read both ways: counted as whom it names, and set aside. Where the
//!   two answer a use differently, the use can't be judged;
//! - a guest uses a thing only where its lender welcomes guests and no group on its path agreed none;
//! - at most so many at once: the lender's counts everyone using it, a group's its own people, each with this use;
//!   a count the door did not say can't be judged, never taken as none;
//! - a group decides its door and its turns always: no guests, how many at once when a guest asks, the most one asking
//!   may ask. What makes the lender's offer smaller for the group's own members (at once for members, only these
//!   members) binds only where the lend gives the group that kind or that limit, or on the lender's yes to it, tied to
//!   their own key: they put it, or their latest answer to it, given after it was put and by the moment asked and not
//!   taken back, is yes. Anyone else's yes is not theirs. A limit that can't be read has no kind, so it binds always;
//! - a limit put in a scope outside the house (not the house or under it) is never put to the group and binds
//!   nothing, though canon may agree it under the house's rule; so one on the lent thing is always said, where it
//!   is read as anyone's: tied to its writer's key, or naming someone who belongs when it is written;
//! - a key act whose signature a carrier dropped counts for nothing and changes nothing;
//! - a group that keeps a use out says what did: no approval covering it where one is needed, and each part of each
//!   limit it binds that keeps it out, judged alone; in any reading, where every reading keeps it out;
//! - a group lets a use in only where every reading lets it in on the same terms (the approvals it needs, the limits
//!   binding any part): readings that let it in on different ones leave it unknown;
use super::story::*;
use std::collections::{BTreeMap, BTreeSet};

/// What a use comes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Permit,
    Refuse,
    Unknown,
}

/// Where a proposal stands by the moment read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    /// Agreed at this moment.
    Agreed(i64),
    Refused(i64),
    Waiting,
    /// Never decided: no procedure for its scope, or the same proposal still waiting.
    Inert,
}

/// One person's answer: yes, no, or no with a reason (an objection).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Say {
    Yes,
    No,
    Objects,
}

/// A proposal as the model reads it.
#[derive(Clone, Debug)]
struct Put {
    label: String,
    by: String,
    filed: i64,
    scope: Option<String>,
    what: What,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum What {
    Procedure(Rule),
    Term(Term),
    Withdraw(String),
    Replace(String, Term),
}

/// What a proposal says, whenever it was put.
fn words(w: &What) -> What {
    match w {
        What::Term(Term::Command { cmd, spelled, .. }) => What::Term(Term::Command {
            cmd: cmd.clone(),
            spelled: *spelled,
            placed: None,
        }),
        w => w.clone(),
    }
}

/// Whom an event speaks for, and whether that is tied by its own key.
fn whom(by: &str, w: &Writer) -> (String, bool) {
    match w {
        Writer::Own | Writer::Agent => (by.to_string(), true),
        Writer::For(name) => (name.clone(), false),
        Writer::NoKey => (by.to_string(), false),
    }
}

pub fn key(name: &str) -> String {
    format!("{name}-key")
}

/// Whether `scope` is the house's: the house or under it. Nobody holds any other.
pub fn inside(scope: &str) -> bool {
    scope == "house" || scope.starts_with("house.")
}

/// Who belongs at `t`: anyone with a stretch holding it.
fn holders(h: &History, t: i64) -> BTreeSet<String> {
    (h.people.iter())
        .filter(|p| p.joined.unwrap_or(i64::MIN) <= t && p.left.is_none_or(|l| l > t))
        .map(|p| p.name.clone())
        .collect()
}

/// Every proposal in the history read with the events in `aside` set aside, as it stands at `at`.
struct Reading<'h> {
    h: &'h History,
    aside: &'h BTreeSet<usize>,
    at: i64,
    puts: Vec<Put>,
    fates: BTreeMap<String, Fate>,
    /// Each procedure adopted: its scope, rule and since.
    procedures: Vec<(Option<String>, Rule, i64)>,
}

impl<'h> Reading<'h> {
    fn new(h: &'h History, aside: &'h BTreeSet<usize>, at: i64) -> Self {
        let mut puts = Vec::new();
        for (i, e) in h.events.iter().enumerate() {
            if aside.contains(&i) || e.at() > at {
                continue;
            }
            let (by, _) = whom(
                match e {
                    Event::Propose { by, .. }
                    | Event::Withdraw { by, .. }
                    | Event::Replace { by, .. } => by,
                    _ => continue,
                },
                &e.writer(),
            );
            let put = |filed, scope, what| Put {
                label: e.label().to_string(),
                by: by.clone(),
                filed,
                scope,
                what,
            };
            match e {
                Event::Propose { at: t, term, .. } => match term {
                    Term::Procedure { scope, rule } => {
                        puts.push(put(*t, scope.clone(), What::Procedure(*rule)))
                    }
                    Term::Command {
                        cmd,
                        spelled,
                        placed,
                    } => {
                        // Its lender's, in its one form, from when it is put to the room.
                        let placed = placed.filter(|p| *p <= at);
                        if let (Spelled::One, Some(p), true) =
                            (spelled, placed, key(&by) == cmd.lender)
                        {
                            let filed = p.max(*t);
                            puts.push(put(filed, Some(ROOM.into()), What::Term(term.clone())));
                        }
                    }
                    Term::Limit { scope, .. } | Term::Unreadable { scope, .. } if inside(scope) => {
                        puts.push(put(*t, Some(scope.clone()), What::Term(term.clone())))
                    }
                    Term::Limit { .. } | Term::Unreadable { .. } => {}
                },
                Event::Withdraw { at: t, of, .. } => {
                    puts.push(put(*t, None, What::Withdraw(of.clone())))
                }
                Event::Replace {
                    at: t, of, term, ..
                } => {
                    let scope = match term {
                        Term::Limit { scope, .. } | Term::Unreadable { scope, .. } => {
                            Some(scope.clone())
                        }
                        _ => Some(ROOM.into()),
                    };
                    puts.push(put(*t, scope, What::Replace(of.clone(), term.clone())))
                }
                _ => {}
            }
        }
        // Only someone who belongs when they put it puts a proposal.
        puts.retain(|p| holders(h, p.filed).contains(&p.by));
        puts.sort_by_key(|p| p.filed);
        // A withdrawal is decided in the scope of what it withdraws.
        let scopes: BTreeMap<String, Option<String>> = (puts.iter())
            .map(|p| (p.label.clone(), p.scope.clone()))
            .collect();
        for p in &mut puts {
            if let What::Withdraw(of) = &p.what {
                p.scope = scopes.get(of).cloned().flatten();
            }
        }
        let mut r = Reading {
            h,
            aside,
            at,
            puts,
            fates: BTreeMap::new(),
            procedures: vec![(None, h.founding, FOUNDED)],
        };
        r.decide();
        r
    }

    /// The procedure for `scope` in force for something put at `t`.
    fn rule(&self, scope: Option<&str>, t: i64) -> Option<Rule> {
        (self.procedures.iter())
            .filter(|(s, _, since)| s.as_deref() == scope && *since < t)
            .max_by_key(|(_, _, since)| *since)
            .map(|(_, r, _)| *r)
    }

    /// Every answer to `label` that counts by `t`, latest per person: yes, a no with a reason, or one without. One given
    /// by someone who doesn't belong then is none.
    fn says(&self, label: &str, filed: i64, t: i64) -> BTreeMap<String, Say> {
        let mut latest: BTreeMap<String, (i64, Say)> = BTreeMap::new();
        for (i, e) in self.h.events.iter().enumerate() {
            let Event::Answer {
                label: id,
                to,
                by,
                writer,
                at,
                yes,
                because,
            } = e
            else {
                continue;
            };
            // canon counts an answer dated from the second it answers on, never one before.
            if to != label || self.aside.contains(&i) || *at < filed || *at > t {
                continue;
            }
            let taken = self.h.events.iter().any(
                |x| matches!(x, Event::TakeBack { answer, at: b, .. } if answer == id && *b <= t),
            );
            if taken {
                continue;
            }
            let (who, _) = whom(by, writer);
            if !holders(self.h, *at).contains(&who) {
                continue;
            }
            let say = match (yes, because.is_empty()) {
                (true, _) => Say::Yes,
                (false, false) => Say::Objects,
                (false, true) => Say::No,
            };
            if latest.get(&who).is_none_or(|(a, _)| *a < *at) {
                latest.insert(who, (*at, say));
            }
        }
        latest.into_iter().map(|(k, (_, y))| (k, y)).collect()
    }

    fn settle(&self, p: &Put, rule: Rule) -> Fate {
        let electorate = holders(self.h, p.filed);
        let mut moments: BTreeSet<i64> = BTreeSet::from([p.filed, self.at]);
        for e in &self.h.events {
            match e {
                Event::Answer { to, at, .. } if *to == p.label => {
                    moments.insert(*at);
                }
                Event::TakeBack { at, .. } => {
                    moments.insert(*at);
                }
                _ => {}
            }
        }
        if let Rule::Consent { days } = rule {
            moments.insert(p.filed + days * DAY);
        }
        for m in moments
            .into_iter()
            .filter(|m| p.filed <= *m && *m <= self.at)
        {
            let says = self.says(&p.label, p.filed, m);
            // Its proposer is a yes until they say otherwise: their own later word replaces it, as anyone's does.
            let say =
                |w: &String| (says.get(w).copied()).or_else(|| (*w == p.by).then_some(Say::Yes));
            // Whom it counts: a share, its whole; a threshold or consent, its proposer and whoever answered.
            let counted: BTreeSet<&String> = match rule {
                Rule::Majority | Rule::Unanimous => electorate.iter().collect(),
                Rule::Threshold { .. } | Rule::Consent { .. } => {
                    says.keys().chain([&p.by]).collect()
                }
            };
            let count = |want: &[Say]| {
                (counted.iter())
                    .filter(|w| say(w).is_some_and(|s| want.contains(&s)))
                    .count()
            };
            let yes = count(&[Say::Yes]);
            let (no, objects, n) = (
                count(&[Say::No, Say::Objects]),
                count(&[Say::Objects]),
                electorate.len(),
            );
            let decided = match rule {
                Rule::Majority if 2 * yes > n => Some(true),
                // Refused once more than half can no longer say yes.
                Rule::Majority if 2 * (n - no) <= n => Some(false),
                Rule::Unanimous if yes == n => Some(true),
                Rule::Unanimous if objects > 0 => Some(false),
                Rule::Threshold { approve, .. } if yes >= approve => Some(true),
                Rule::Threshold { block, .. } if no >= block => Some(false),
                Rule::Consent { .. } if objects > 0 => Some(false),
                Rule::Consent { days } if m >= p.filed + days * DAY => Some(true),
                _ => None,
            };
            match decided {
                Some(true) => return Fate::Agreed(m),
                Some(false) => return Fate::Refused(m),
                None => {}
            }
        }
        Fate::Waiting
    }

    /// Whether `label` still waits at `t`: not decided by then, nor taken back.
    fn open(&self, label: &str, t: i64) -> bool {
        let decided = match self.fates.get(label) {
            Some(Fate::Agreed(s) | Fate::Refused(s)) => *s <= t,
            Some(Fate::Waiting) => false,
            _ => true,
        };
        !decided
    }

    fn decide(&mut self) {
        for i in 0..self.puts.len() {
            let p = self.puts[i].clone();
            let rule = match &p.what {
                What::Procedure(_) => {
                    (self.rule(p.scope.as_deref(), p.filed)).or_else(|| self.rule(None, p.filed))
                }
                _ => self.rule(p.scope.as_deref(), p.filed),
            };
            let Some(rule) = rule else {
                self.fates.insert(p.label.clone(), Fate::Inert);
                continue;
            };
            // The same proposal by the same person, still waiting, is one proposal.
            let again = self.puts[..i].iter().any(|q| {
                q.by == p.by
                    && words(&q.what) == words(&p.what)
                    && q.filed < p.filed
                    && self.open(&q.label, p.filed)
            });
            if again {
                self.fates.insert(p.label.clone(), Fate::Inert);
                continue;
            }
            let own = match &p.what {
                What::Withdraw(of) => (self.puts.iter())
                    .any(|q| q.label == *of && q.by == p.by && self.open(of, p.filed)),
                _ => false,
            };
            let fate = if own {
                Fate::Agreed(p.filed)
            } else {
                self.settle(&p, rule)
            };
            if let (What::Procedure(r), Fate::Agreed(s)) = (&p.what, fate) {
                self.procedures.push((p.scope.clone(), *r, s));
            }
            self.fates.insert(p.label.clone(), fate);
        }
    }

    /// Each term in force at the moment read, by its label: agreed, and not ended by an agreed withdrawal or
    /// replacement.
    fn in_force(&self) -> Vec<(&str, &Term)> {
        let ended: BTreeSet<&str> = (self.puts.iter())
            .filter(|p| matches!(self.fates.get(&p.label), Some(Fate::Agreed(_))))
            .filter_map(|p| match &p.what {
                What::Withdraw(of) | What::Replace(of, _) => Some(of.as_str()),
                _ => None,
            })
            .collect();
        (self.puts.iter())
            .filter(|p| matches!(self.fates.get(&p.label), Some(Fate::Agreed(_))))
            .filter(|p| !ended.contains(p.label.as_str()))
            .filter_map(|p| match &p.what {
                What::Term(t) | What::Replace(_, t) => Some((p.label.as_str(), t)),
                _ => None,
            })
            .collect()
    }
}

/// What the group's layer binds on `ask`: each kind, and each limit by label.
pub type Bound = (BTreeSet<Kind>, BTreeSet<String>);

/// Whether `lender` said yes to `label` by `at`, in their own name: they put it, or their latest answer to it, given
/// after it was put and not taken back by then, is yes.
fn lenders_yes(h: &History, lender: &str, label: &str, at: i64) -> bool {
    let mut filed = None;
    for e in &h.events {
        match e {
            Event::Propose { label: l, by, .. } | Event::Replace { label: l, by, .. }
                if l == label =>
            {
                if whom(by, &e.writer()) == (lender.to_string(), true) {
                    return true;
                }
                filed = Some(e.at());
            }
            _ => {}
        }
    }
    let Some(filed) = filed else {
        return false;
    };
    let mut latest: Option<(i64, bool)> = None;
    for e in &h.events {
        let Event::Answer {
            label: id,
            to,
            by,
            writer,
            at: t,
            yes,
            ..
        } = e
        else {
            continue;
        };
        let taken = (h.events.iter()).any(
            |x| matches!(x, Event::TakeBack { answer, at: b, .. } if answer == id && *b <= at),
        );
        let own = whom(by, writer) == (lender.to_string(), true);
        if to == label
            && own
            && filed < *t
            && *t <= at
            && !taken
            && latest.is_none_or(|(l, _)| l < *t)
        {
            latest = Some((*t, *yes));
        }
    }
    latest.is_some_and(|(_, yes)| yes)
}

/// What binds on `ask` in `h`: the group's door and turns, what the lend gives it, and each limit the lender said yes to.
pub fn bound(h: &History, lent: &Lent, ask: &Ask) -> Bound {
    let mut kinds: BTreeSet<Kind> = [Kind::NoGuests, Kind::Most].into();
    if ask.guest {
        kinds.insert(Kind::AtOnce);
    }
    let mut labels: BTreeSet<String> = BTreeSet::new();
    match &ask.binds {
        Binds::Unsaid => {}
        Binds::Stated {
            kinds: k,
            labels: l,
        } => {
            kinds.extend(k);
            labels.extend(l.iter().cloned());
        }
        Binds::Svrngs { handed } => kinds.extend(handed),
    }
    labels.extend(
        (h.events.iter())
            .filter(|e| {
                matches!(
                    e,
                    Event::Propose {
                        term: Term::Limit { .. } | Term::Unreadable { .. },
                        ..
                    } | Event::Replace { .. }
                )
            })
            .map(|e| e.label().to_string())
            .filter(|l| lenders_yes(h, &lent.lender, l, ask.at)),
    );
    (kinds, labels)
}

/// Every set of the unbound events to set aside: each read counted and set aside.
fn asides(h: &History) -> Vec<BTreeSet<usize>> {
    let unbound: Vec<usize> = (h.events.iter().enumerate())
        .filter(|(_, e)| !matches!(e, Event::TakeBack { .. }) && !whom("", &e.writer()).1)
        .map(|(i, _)| i)
        .collect();
    let mut all = vec![BTreeSet::new()];
    for i in unbound {
        let with: Vec<BTreeSet<usize>> = (all.iter())
            .map(|s| {
                let mut s = s.clone();
                s.insert(i);
                s
            })
            .collect();
        all.extend(with);
    }
    all
}

/// Whether `cmd` covers `ask` on `lent`: its lender, resource and verb, the key in range, the person named.
fn covers(cmd: &Cmd, lent: &Lent, ask: &Ask) -> bool {
    let keyed = match (&cmd.key, &ask.amount) {
        (None, None) => true,
        (Some((n, u, lo, hi)), Some((an, au, v))) => n == an && u == au && lo <= v && v <= hi,
        _ => false,
    };
    cmd.v == 1
        && cmd.lender == key(&lent.lender)
        && cmd.resource == lent.resource
        && cmd.verb == ask.verb
        && keyed
        && cmd.people.contains(&key(&ask.who))
}

/// At most `most` at once, by `count`: within, past it, or not counted.
fn at_once_of(most: Option<u16>, count: Option<u32>) -> Verdict {
    match (most, count) {
        (None, _) => Verdict::Permit,
        (Some(_), None) => Verdict::Unknown,
        (Some(n), Some(c)) if c <= u32::from(n) => Verdict::Permit,
        _ => Verdict::Refuse,
    }
}

/// What keeps a use out of a group, in the model's words: no approval covering it where one is needed, or a part of a
/// limit in force by its label (none: a limit that can't be read).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why {
    Unapproved,
    Part(String, Option<Kind>),
}

/// The group's say on `ask`, by one reading, with only what `bound` binds: let in, kept out (and by what: each part
/// that keeps it out, judged alone), or not counted. A refusal comes before a count unsaid.
fn group_once(
    r: &Reading,
    lent: &Lent,
    ask: &Ask,
    required: bool,
    bound: &Bound,
) -> (Verdict, BTreeSet<Why>, BTreeSet<String>) {
    let (kinds, labels) = bound;
    let binds = |label: &str, kind: Kind| kinds.contains(&kind) || labels.contains(label);
    let terms = r.in_force();
    let mut why = BTreeSet::new();
    // What a let-in rests on: each approval covering it where one is needed, and each limit binding any part.
    let mut rests = BTreeSet::new();
    for (label, t) in &terms {
        if let Term::Command { cmd, .. } = t
            && required
            && covers(cmd, lent, ask)
        {
            rests.insert(format!("approval {label}"));
        }
    }
    let approved = !rests.is_empty();
    if required && !approved {
        why.insert(Why::Unapproved);
    }
    let reaches = |thing: &Option<String>| thing.as_ref().is_none_or(|t| *t == lent.resource);
    // An agreed limit that can't be read keeps everyone out wherever it binds: never followed in part.
    for (label, t) in &terms {
        if let Term::Unreadable { thing, .. } = t
            && reaches(thing)
            && (!kinds.is_empty() || labels.contains(*label))
        {
            why.insert(Why::Part(label.to_string(), None));
        }
    }
    let mut uncounted = false;
    for (label, t) in &terms {
        let Term::Limit {
            thing,
            members,
            most,
            at_once,
            no_guests,
            ..
        } = t
        else {
            continue;
        };
        if !reaches(thing) {
            continue;
        }
        let some = |on: bool, k| on && binds(label, k);
        if some(members.is_some(), Kind::Members)
            || some(*no_guests, Kind::NoGuests)
            || some(most.is_some(), Kind::Most)
            || some(at_once.is_some(), Kind::AtOnce)
        {
            rests.insert(format!("limit {label}"));
        }
        let part = |k| Why::Part(label.to_string(), Some(k));
        let members = members.as_ref().filter(|_| binds(label, Kind::Members));
        if members.is_some_and(|m| !m.contains(&ask.who)) {
            why.insert(part(Kind::Members));
        }
        if *no_guests && ask.guest && binds(label, Kind::NoGuests) {
            why.insert(part(Kind::NoGuests));
        }
        if let Some((verb, n, unit)) = most
            && *verb == ask.verb
            && binds(label, Kind::Most)
        {
            match &ask.amount {
                Some((_, u, v)) if u == unit && v <= n => {}
                _ => {
                    why.insert(part(Kind::Most));
                }
            }
        }
        if let Some(n) = at_once.filter(|_| binds(label, Kind::AtOnce)) {
            match at_once_of(Some(n), ask.ours) {
                Verdict::Refuse => {
                    why.insert(part(Kind::AtOnce));
                }
                Verdict::Unknown => uncounted = true,
                Verdict::Permit => {}
            }
        }
    }
    let verdict = if !why.is_empty() {
        Verdict::Refuse
    } else if uncounted {
        Verdict::Unknown
    } else {
        Verdict::Permit
    };
    (verdict, why, rests)
}

/// The group's answer to `ask`: every way of reading its unbound entries alike, or unknown.
pub fn group(h: &History, lent: &Lent, ask: &Ask, required: bool) -> Verdict {
    judged(h, lent, ask, required).0
}

/// What keeps `ask` out of the group, where it does: whatever keeps it out in any reading.
pub fn why(h: &History, lent: &Lent, ask: &Ask, required: bool) -> BTreeSet<Why> {
    judged(h, lent, ask, required).1
}

fn judged(h: &History, lent: &Lent, ask: &Ask, required: bool) -> (Verdict, BTreeSet<Why>) {
    let bound = bound(h, lent, ask);
    let each: Vec<(Verdict, BTreeSet<Why>, BTreeSet<String>)> = (asides(h).iter())
        .map(|aside| group_once(&Reading::new(h, aside, ask.at), lent, ask, required, &bound))
        .collect();
    // A let-in stands only where every reading lets it in on the same terms: a reading in doubt is never a yes.
    let alike = |(v, _, rests): &(Verdict, _, BTreeSet<String>)| {
        *v == each[0].0 && (*v != Verdict::Permit || *rests == each[0].2)
    };
    if !each.iter().all(alike) {
        return (Verdict::Unknown, BTreeSet::new());
    }
    let why = (each.iter())
        .flat_map(|(_, w, _)| w.iter().cloned())
        .collect();
    (each[0].0, why)
}

/// Each part of a limit in force on the lent thing, in any reading, that the group's layer doesn't bind on `ask`, by
/// label: a part's kind, or none for a limit that can't be read.
/// A part the door leaves unbound: a limit's part (none for one that can't be read), or a whole limit put outside.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Loose {
    Part(Option<Kind>),
    Outside,
}

pub fn unbound(h: &History, lent: &Lent, ask: &Ask) -> BTreeSet<(String, Loose)> {
    let (kinds, labels) = bound(h, lent, ask);
    let reaches = |thing: &Option<String>| thing.as_ref().is_none_or(|t| *t == lent.resource);
    let mut out = BTreeSet::new();
    for aside in asides(h) {
        let r = Reading::new(h, &aside, ask.at);
        for (label, t) in r.in_force() {
            let parts = match t {
                Term::Limit {
                    thing,
                    members,
                    most,
                    at_once,
                    no_guests,
                    ..
                } if reaches(thing) => [
                    (at_once.is_some(), Kind::AtOnce),
                    (*no_guests, Kind::NoGuests),
                    (members.is_some(), Kind::Members),
                    (most.is_some(), Kind::Most),
                ]
                .into_iter()
                .filter(|(set, _)| *set)
                .map(|(_, k)| Some(k))
                .collect(),
                Term::Unreadable { thing, .. } if reaches(thing) => vec![None],
                _ => vec![],
            };
            let binds = |k: Option<Kind>| {
                labels.contains(label) || k.map_or(!kinds.is_empty(), |k| kinds.contains(&k))
            };
            out.extend(
                parts
                    .into_iter()
                    .filter(|k| !binds(*k))
                    .map(|k| (label.to_string(), Loose::Part(k))),
            );
        }
        // Each limit put outside the house by the moment asked, on the thing, in this reading. One not tied to a key
        // speaks for whoever of its name belongs then; with nobody, it is read as nobody's act.
        for (i, e) in h.events.iter().enumerate() {
            let Event::Propose {
                label,
                at,
                term,
                by,
                writer,
            } = e
            else {
                continue;
            };
            let (who, tied) = whom(by, writer);
            if !tied && !holders(h, *at).contains(&who) {
                continue;
            }
            let outside = match term {
                Term::Limit { scope, thing, .. } | Term::Unreadable { scope, thing, .. } => {
                    !inside(scope) && reaches(thing)
                }
                _ => false,
            };
            if outside && *at <= ask.at && !aside.contains(&i) {
                out.insert((label.clone(), Loose::Outside));
            }
        }
    }
    out
}

/// The lender's answer: guests only if it welcomes them, the verb it offers, in its unit, up to its most, and no more
/// people at once than it lets in.
pub fn lender(lent: &Lent, ask: &Ask) -> Verdict {
    // No unit: the verb takes no amount.
    let ok = ask.verb == lent.verb
        && (lent.guests || !ask.guest)
        && match &ask.amount {
            Some((_, u, v)) => *u == lent.unit && lent.most.is_none_or(|m| *v <= m),
            None => lent.unit.is_empty(),
        };
    if ok {
        at_once_of(lent.at_once, ask.everyone)
    } else {
        Verdict::Refuse
    }
}

/// D: the use is permitted where every authority on the lend's path permits it; one refusal refuses; otherwise a
/// missing answer leaves it unknown. `history` is none where the door holds no record of the group.
pub fn decide(history: Option<&History>, lent: &Lent, ask: &Ask) -> Verdict {
    let mut each = vec![lender(lent, ask)];
    if lent.requires || lent.narrows {
        each.push(history.map_or(Verdict::Unknown, |h| group(h, lent, ask, lent.requires)));
    }
    if each.contains(&Verdict::Refuse) {
        Verdict::Refuse
    } else if each.contains(&Verdict::Unknown) {
        Verdict::Unknown
    } else {
        Verdict::Permit
    }
}

/// Whether each term put is in force at `at`, by its label, every unbound entry counted.
pub fn standing(h: &History, at: i64) -> BTreeMap<String, bool> {
    let none = BTreeSet::new();
    let r = Reading::new(h, &none, at);
    let ended: BTreeSet<&str> = (r.puts.iter())
        .filter(|p| matches!(r.fates.get(&p.label), Some(Fate::Agreed(_))))
        .filter_map(|p| match &p.what {
            What::Withdraw(of) | What::Replace(of, _) => Some(of.as_str()),
            _ => None,
        })
        .collect();
    (r.puts.iter())
        .filter(|p| matches!(p.what, What::Term(_) | What::Replace(..)))
        .map(|p| {
            let agreed = matches!(r.fates.get(&p.label), Some(Fate::Agreed(_)));
            (p.label.clone(), agreed && !ended.contains(p.label.as_str()))
        })
        .collect()
}

/// Each proposal's fate at `at`, every unbound entry counted: what the record shows a person.
pub fn fates(h: &History, at: i64) -> BTreeMap<String, Fate> {
    Reading::new(h, &BTreeSet::new(), at).fates
}
