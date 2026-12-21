// SPDX-License-Identifier: AGPL-3.0-or-later
//! A group's settings as its institution decided each filing, turned into the [`Facts`] a use is judged on. Whether
//! an act stands (filed, agreed, refused; who holds a room, who belongs) is the institution's and arrives here as a
//! fact. What a setting means about a thing is this crate's: a removal ends its target from when it is agreed, a
//! sanction is held to its ladder, a seat holds only while its member belongs, and a value lapses at its own end.
use super::{
    Answer, Held, Reason, Setting, Standing, Unknown, Unread, Value, Why,
    facts::{Alternative, Decided, Facts, Handing},
};
use alloc::{
    collections::{BTreeMap, BTreeSet},
    string::String,
    vec::Vec,
};
use serde::{Deserialize, Serialize};

/// One reading of a group's record: each setting filed, and each removal (one filing per setting it removes), in
/// filing order, as the institution decided each; each acceptance of a seat; and when the same record next reads
/// otherwise.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Filings {
    pub filings: Vec<Filing>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accepts: Vec<Accepts>,
    pub next: Option<i64>,
    /// Some part of the record couldn't be read: the reading is incomplete.
    #[serde(default)]
    pub unread: bool,
}

/// One filing: its act, its author by first key, its words (none: a removal), when it was put to its room, what it
/// removes or replaces, how it stands, each answer the institution counted, in time order, and, for an agreed seat,
/// whether its member was away.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Filing {
    pub act: String,
    pub by: Option<String>,
    pub words: Option<String>,
    pub filed: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removes: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub replaces: Vec<String>,
    pub stands: Stands,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub answers: Vec<Answer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub away: Option<Away>,
}

/// How a filing stands, as the institution decided it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "stands", content = "why", rename_all = "snake_case")]
pub enum Stands {
    Waiting,
    Agreed(i64),
    Refused,
    /// Never counted, and why: put outside the house, by someone not holding its room, and so on.
    Words(Why),
}

/// An agreed seat's member away from the group: when it was put, or since it was agreed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Away {
    AtFiling,
    SinceAgreement,
}

/// A member's own acceptance of a seat, by the seat's act.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Accepts {
    pub act: String,
    pub by: String,
    pub seat: String,
    pub at: i64,
}

/// A decision in force on a person when their breach happened: a sanction (none: a repair) citing a rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prior {
    pub act: String,
    pub cites: String,
    pub sanction: bool,
}

/// What only the institution says, asked here, never decided: which room is inside which, whether a handing comes
/// from above the room it hands to, and which decisions a sanction's ladder counts.
pub trait Institution {
    /// Whether `inner` is `outer` or inside it; none is the group's main room, which holds every room.
    fn within(&self, inner: Option<&str>, outer: Option<&str>) -> bool;
    /// Whether a handing put in `placed` (none: the main room) comes from above `room`.
    fn above(&self, placed: Option<&str>, room: &str) -> bool;
    /// Of `prior`, in the order they came into force, the acts a ladder counts against a sanction citing `cites`.
    fn counted(&self, prior: &[Prior], cites: &str) -> Vec<String>;
}

/// One filing as this crate reads its words.
struct Put<'a> {
    f: &'a Filing,
    setting: Option<Result<Setting, Unread>>,
}

impl Put<'_> {
    fn value(&self) -> Option<&Value> {
        match &self.setting {
            Some(Ok(s)) => Some(&s.value),
            _ => None,
        }
    }
    fn room(&self) -> Option<&str> {
        match &self.setting {
            Some(Ok(s)) => s.scope.as_deref(),
            Some(Err(u)) => u.scope.as_deref(),
            None => None,
        }
    }
}

/// Where one filing stands here, kept as it is decided.
#[derive(Default, Clone, PartialEq)]
struct Fate {
    inert: Option<Why>,
    agreed: Option<i64>,
    held: Option<Why>,
    refused: bool,
    ended: Option<(i64, Why)>,
}

/// What one reading holds: each setting's standing, where each filing stands, and when a value next lapses.
struct Read {
    settings: Vec<Held>,
    fates: BTreeMap<String, Fate>,
    lapses: Option<i64>,
}

/// A filing as one reading holds it, with where it stands there.
type Holds<'a> = (&'a Filing, Fate);

/// The facts of a group's record at `at`, read every way `readings` hold it, from the evidence named `evidence`;
/// `whole` is false where the record is known to be missing part of what it holds.
pub fn facts(
    readings: &[Filings],
    at: i64,
    evidence: String,
    whole: bool,
    institution: &impl Institution,
) -> Facts {
    let read: Vec<Read> = (readings.iter())
        .map(|r| reading(r, at, institution))
        .collect();
    let mut unknown = Vec::new();
    if !whole {
        unknown.push(Unknown {
            thing: None,
            reason: Reason::Incomplete,
            commands: false,
        });
    }
    if readings.iter().any(|r| r.unread) {
        unknown.push(Unknown {
            thing: None,
            reason: Reason::Unread,
            commands: false,
        });
    }
    let recheck = (readings.iter().zip(&read))
        .flat_map(|(r, x)| [r.next, x.lapses])
        .flatten()
        .filter(|t| *t > at)
        .min();
    // Each filing as every reading holds it: its moment in force only where all hold it alike.
    let acts: BTreeSet<&str> = (readings.iter().flat_map(|r| &r.filings))
        .map(|f| f.act.as_str())
        .collect();
    let each: BTreeMap<&str, Vec<Option<Holds>>> = (acts.into_iter())
        .map(|act| {
            let held = (readings.iter().zip(&read)).map(|(r, x)| {
                let f = r.filings.iter().find(|f| f.act == act)?;
                Some((f, x.fates.get(act).cloned().unwrap_or_default()))
            });
            (act, held.collect())
        })
        .collect();
    let mut decided = BTreeMap::new();
    let mut ends: Vec<(&str, i64)> = Vec::new();
    for (act, held) in &each {
        let first = held.iter().flatten().next().expect("one reading holds it");
        // Alike but for its answers, and standing alike here (agreed, ended or held out alike) in every reading.
        let bare = |(f, s): &Holds| {
            let f = Filing {
                answers: Vec::new(),
                ..(*f).clone()
            };
            (f, s.clone())
        };
        let alike = (held.iter()).all(|h| h.as_ref().is_some_and(|h| bare(h) == bare(first)));
        let since = first.1.agreed.filter(|_| alike);
        let f = first.0;
        if let Some(since) = since {
            let targets = f.removes.iter().chain(&f.replaces);
            ends.extend(targets.map(|t| (t.as_str(), since)));
        }
        let Some(Some(Ok(setting))) = f.words.as_deref().map(Setting::read) else {
            continue;
        };
        // An answer every reading holding it holds is said: a person's latest is theirs, the later of two at a moment.
        let every = |a: &&Answer| held.iter().flatten().all(|(g, _)| g.answers.contains(a));
        let mut latest: BTreeMap<&str, (i64, bool)> = BTreeMap::new();
        for a in f.answers.iter().filter(every) {
            let Some(by) = a.by.as_deref() else { continue };
            if latest.get(by).is_none_or(|(t, _)| a.at >= *t) {
                latest.insert(by, (a.at, a.agrees));
            }
        }
        let answered = latest.into_iter().filter(|(_, (_, yes))| *yes);
        let yes = (f.by.iter().cloned()).chain(answered.map(|(by, _)| by.into()));
        let d = Decided {
            room: setting.scope.clone(),
            since,
            yes: yes.collect(),
        };
        decided.insert(String::from(*act), (d, setting.value));
    }
    let mut handings = Vec::new();
    for (act, (d, value)) in &decided {
        let (Value::Delegates(h), Some(from)) = (value, d.since) else {
            continue;
        };
        let room = h.room.as_str();
        if !institution.above(d.room.as_deref(), room) {
            continue;
        }
        let until = (ends.iter().filter(|(t, _)| t == act).map(|(_, s)| *s)).min();
        let inside =
            |x: &Decided| x.room.is_some() && institution.within(x.room.as_deref(), Some(room));
        let reaches = (decided.iter()).filter(|(_, (x, _))| inside(x));
        handings.push(Handing {
            act: act.clone(),
            thing: h.thing.clone(),
            kinds: h.kinds.clone(),
            room: room.into(),
            from,
            until,
            reaches: reaches.map(|(a, _)| a.clone()).collect(),
        });
    }
    Facts {
        evidence,
        at,
        recheck,
        alternatives: (read.into_iter())
            .map(|r| Alternative {
                settings: r.settings,
            })
            .collect(),
        decided: (decided.into_iter()).map(|(a, (d, _))| (a, d)).collect(),
        handings,
        unknown,
    }
}

/// One reading's settings: each filing's fate as decided, held to what its words mean here.
fn reading(r: &Filings, at: i64, institution: &impl Institution) -> Read {
    let puts: Vec<Put> = (r.filings.iter())
        .map(|f| Put {
            f,
            setting: f.words.as_deref().and_then(Setting::read),
        })
        .collect();
    let mut fates: Vec<Fate> = (puts.iter())
        .map(|p| match p.f.stands {
            Stands::Words(why) => Fate {
                inert: Some(why),
                ..Fate::default()
            },
            Stands::Agreed(t) => Fate {
                agreed: Some(t),
                ..Fate::default()
            },
            Stands::Refused => Fate {
                refused: true,
                ..Fate::default()
            },
            Stands::Waiting => Fate::default(),
        })
        .collect();
    ladder(&puts, &mut fates, institution);
    // A seat on someone away from the group when it was put is said, never enforced: who comes in is the door's.
    for (p, f) in puts.iter().zip(fates.iter_mut()) {
        if f.agreed.is_some()
            && matches!(p.value(), Some(Value::Seat(_)))
            && p.f.away == Some(Away::AtFiling)
        {
            f.held = Some(Why::NotMember);
        }
    }
    let find = |id: &str| (puts.iter()).position(|p| p.f.removes.is_none() && p.f.act == id);
    // What an agreed removal or replacement ends, from when it was agreed. One ended before it would have carried
    // never carries, and ends nothing: read again until none is.
    loop {
        fates.iter_mut().for_each(|f| f.ended = None);
        for i in 0..puts.len() {
            let Some(since) = fates[i].agreed.filter(|_| fates[i].held.is_none()) else {
                continue;
            };
            let f = puts[i].f;
            let ends: Vec<(usize, Why)> = match &f.removes {
                Some(t) => find(t).map(|t| (t, Why::Withdrawn)).into_iter().collect(),
                None => (f.replaces.iter().filter_map(|o| find(o)))
                    .map(|o| (o, Why::Superseded))
                    .collect(),
            };
            for (t, why) in ends {
                if fates[t].ended.is_none_or(|(s, _)| since < s) {
                    fates[t].ended = Some((since, why));
                }
            }
        }
        let mut unborn = false;
        for f in &mut fates {
            if let (Some(agreed), Some((ended, _))) = (f.agreed, f.ended)
                && ended < agreed
            {
                f.agreed = None;
                unborn = true;
            }
        }
        if !unborn {
            break;
        }
    }
    let mut settings = Vec::new();
    let mut kept = BTreeMap::new();
    let mut lapses = None::<i64>;
    for (p, f) in puts.iter().zip(&fates) {
        kept.insert(p.f.act.clone(), f.clone());
        if p.f.removes.is_some() {
            continue;
        }
        let agreed = f.agreed.is_some();
        let until = p.value().and_then(until);
        let live = agreed && f.inert.is_none() && f.held.is_none() && f.ended.is_none();
        let lapsed = live && until.is_some_and(|u| u <= at);
        if let Some(u) = until.filter(|u| live && *u > at) {
            lapses = Some(lapses.map_or(u, |l| l.min(u)));
        }
        // A seat holds only while its member belongs, from its yes on: leaving ends it, and coming back doesn't.
        let left =
            matches!(p.value(), Some(Value::Seat(_))) && p.f.away == Some(Away::SinceAgreement);
        let standing = match (&f.ended, agreed && f.inert.is_none()) {
            _ if f.inert == Some(Why::OutsideHouse) => Standing::Outside,
            _ if matches!(f.held, Some(Why::NoLadder | Why::NotMember)) => Standing::Said,
            _ if f.held.is_some() => Standing::Out,
            (Some(_), true) => Standing::Ended,
            (None, true) if lapsed || left => Standing::Ended,
            (None, true) if !f.refused => Standing::In,
            _ => Standing::Out,
        };
        let (value, thing) = match &p.setting {
            Some(Ok(s)) => (Some(s.value.clone()), s.value.thing().cloned()),
            Some(Err(u)) => (None, u.thing.clone()),
            None => (None, None),
        };
        let accepted = match (&value, f.agreed) {
            (Some(Value::Seat(s)), Some(since)) => (r.accepts.iter())
                .filter(|a| a.seat == p.f.act && a.by == s.member)
                .filter(|a| since <= a.at && a.at <= at)
                .map(|a| (a.at, a.act.clone()))
                .min()
                .map(|(_, act)| act),
            _ => None,
        };
        settings.push(Held {
            act: p.f.act.clone(),
            value,
            thing,
            standing,
            accepted,
        });
    }
    Read {
        settings,
        fates: kept,
        lapses,
    }
}

/// When a value ends of itself: a sanction's step past a word, a limit that says so.
fn until(v: &Value) -> Option<i64> {
    match v {
        Value::Sanction(s) => s.step.until(),
        Value::Limit(l) => l.until,
        _ => None,
    }
}

/// Whether puts[j] was in force just before `t`: agreed before then, not held out of force, and not ended by an
/// agreed removal or replacement before then. A lapse ends nothing it counts.
fn in_force(puts: &[Put], fates: &[Fate], j: usize, t: i64) -> bool {
    let id = puts[j].f.act.as_str();
    let ends = |q: &Put| q.f.removes.as_deref() == Some(id) || q.f.replaces.iter().any(|o| o == id);
    let ended = (puts.iter().zip(fates))
        .any(|(q, f)| ends(q) && f.held.is_none() && f.agreed.is_some_and(|a| a < t));
    let f = &fates[j];
    f.agreed.is_some_and(|a| a < t) && f.inert.is_none() && f.held.is_none() && !ended
}

/// How deep a room's name sits: the main room none, then one per part.
fn depth(room: Option<&str>) -> usize {
    room.map_or(0, |r| r.split('.').count())
}

/// Each sanction agreed, in the order they came into force, held to the ladder in force before it was filed, of the
/// deepest room covering its own; the institution says which decisions in force on its member at the breach count.
/// One harder or longer than its rung allows is held out of force; with no ladder in force it is said, never enforced.
fn ladder(puts: &[Put], fates: &mut [Fate], institution: &impl Institution) {
    let mut order: Vec<usize> = (0..puts.len())
        .filter(|&i| fates[i].agreed.is_some() && fates[i].inert.is_none())
        .filter(|&i| matches!(puts[i].value(), Some(Value::Sanction(_))))
        .collect();
    order.sort_by_key(|&i| (fates[i].agreed, puts[i].f.filed, puts[i].f.act.clone()));
    for i in order {
        let (Some(Value::Sanction(s)), Some(since)) = (puts[i].value(), fates[i].agreed) else {
            continue;
        };
        let p = &puts[i];
        let ladder = (0..puts.len())
            .filter(|&j| institution.within(p.room(), puts[j].room()))
            .filter(|&j| in_force(puts, fates, j, p.f.filed))
            .filter_map(|j| match puts[j].value() {
                Some(Value::Ladder(l)) => Some((j, l)),
                _ => None,
            })
            .max_by_key(|(j, _)| {
                (
                    depth(puts[*j].room()),
                    fates[*j].agreed,
                    puts[*j].f.act.clone(),
                )
            });
        let Some((_, ladder)) = ladder else {
            fates[i].held = Some(Why::NoLadder);
            continue;
        };
        let mut prior: Vec<(i64, Prior)> = Vec::new();
        for j in (0..puts.len()).filter(|&j| j != i && in_force(puts, fates, j, s.breach)) {
            let (cites, sanction) = match puts[j].value() {
                Some(Value::Sanction(o)) if o.person == s.person => (&o.cites, true),
                Some(Value::Repair(r)) if r.person == s.person => (&r.cites, false),
                _ => continue,
            };
            let act = puts[j].f.act.clone();
            let agreed = fates[j].agreed.expect("in force");
            prior.push((
                agreed,
                Prior {
                    act,
                    cites: cites.clone(),
                    sanction,
                },
            ));
        }
        prior.sort_by(|x, y| (x.0, &x.1.act).cmp(&(y.0, &y.1.act)));
        let prior: Vec<Prior> = prior.into_iter().map(|(_, p)| p).collect();
        let n = institution.counted(&prior, &s.cites).len();
        let rung = (ladder.rungs).get(n.min(ladder.rungs.len().saturating_sub(1)));
        if !rung.is_some_and(|r| r.allows(&s.step, since)) {
            fates[i].held = Some(Why::Harsher);
        }
    }
}
