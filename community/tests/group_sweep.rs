//! The proof's sweep: for generated histories of a group composed with a lender's offer, the door's verdict (the
//! group's record folded, each authority a required owner in one Basis, the kernel's judgment) equals D, a plain model
//! written from what the procedures mean (sweep/model.rs), never from the fold. The playground's stories run as named
//! histories, and an operation and unit no code names runs through the same path unchanged. Beside D, a second oracle:
//! canon's own group reader, canon-institution, reads each room of the same records as the fold does, but for the
//! reasons in sweep/institution.rs `Apart`.
//!
//! Run: `cargo test --manifest-path community/Cargo.toml --locked --all-features --test group_sweep`.
#[path = "sweep/institution.rs"]
mod institution;
#[path = "sweep/model.rs"]
mod model;
#[path = "sweep/stories.rs"]
mod stories;
#[path = "sweep/story.rs"]
mod story;
#[path = "sweep/write.rs"]
mod write;

use eudoxia as k;
use eudoxia_community::group::door;
use eudoxia_community::group::{
    self, Aside, Caution, Learned, NoEffect, Reading, Standing, State, Why, replay,
};
use model::Verdict;
use std::collections::{BTreeMap, BTreeSet};
use story::*;

/// A small deterministic generator, so a failing seed replays.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }
    fn pick<'a, T>(&mut self, of: &'a [T]) -> &'a T {
        &of[self.below(of.len() as u64) as usize]
    }
}

const HOUR: i64 = 3_600;
const RULES: [Rule; 5] = [
    Rule::Majority,
    Rule::Unanimous,
    Rule::Consent { days: 1 },
    Rule::Threshold {
        approve: 2,
        block: 1,
    },
    Rule::Consent { days: 2 },
];

/// The case swept: a history, a lend, and asks at several moments.
#[derive(Debug, Clone)]
struct Case {
    history: History,
    lent: Lent,
    asks: Vec<Ask>,
    /// Whether the door holds the group's record at all.
    held: bool,
}

fn writer(d: &mut Dice, by: &str, people: &[String]) -> Writer {
    match d.below(100) {
        0..=79 => Writer::Own,
        80..=87 => Writer::Agent,
        88..=93 => Writer::NoKey,
        _ => match d.pick(people) {
            n if n == by => Writer::Own,
            n => Writer::For(n.clone()),
        },
    }
}

/// One generated case: a few people, how they decide, a room procedure (sometimes changed mid-vote), command
/// approvals put to it (some late, some by another, some spelled otherwise or reordered), answers by all kinds of writers, take-backs,
/// second words (a proposer's own too), withdrawals and limits; then asks across the whole span.
fn generate(seed: u64, verb: &str, unit: &str) -> Case {
    let mut d = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    // Occupancy and guests draw from their own stream, so the histories the sweep has always made stay as they were.
    let mut o = Dice(seed.wrapping_mul(0xA24B_AED4_963E_E407) | 1);
    let n = 3 + d.below(2) as usize;
    let names: Vec<String> = ["ana", "bo", "cy", "dee"][..n]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let mut people: Vec<Person> = names.iter().map(|n| person(n)).collect();
    if d.chance(25) {
        people[n - 1].joined = Some(FOUNDED + 2 * DAY + 30 * 60);
    }
    // Someone leaves and joins again with the same key in the same second, from a stream of its own: canon orders acts
    // in one second by ids made from keys, so this is where a fold leaning on that order shows.
    let mut m = Dice(seed.wrapping_mul(0x2545_F491_4F6C_DD1D) | 1);
    if m.chance(30) {
        let i = m.below(n as u64) as usize;
        let at = people[i].joined.unwrap_or(FOUNDED) + 1 + m.below(3 * DAY as u64) as i64;
        people[i].left = Some(at);
        people.push(Person {
            joined: Some(at),
            ..person(&names[i])
        });
    }
    let lender = d.pick(&names).clone();
    let t = std::cell::Cell::new(FOUNDED + HOUR);
    let mut tick = |d: &mut Dice| {
        t.set(t.get() + 60 + d.below(9) as i64 * HOUR);
        t.get()
    };
    let mut events = vec![];
    let mut labels: Vec<String> = vec![];
    let answers = |d: &mut Dice,
                   events: &mut Vec<Event>,
                   to: &str,
                   tick: &mut dyn FnMut(&mut Dice) -> i64| {
        // Its proposer is a yes already: they never answer it here; a later word of theirs comes from its own stream.
        let by = events
            .iter()
            .rev()
            .find(|e| e.label() == to)
            .map(|e| match e {
                Event::Propose { by, .. } | Event::Withdraw { by, .. } => by.clone(),
                _ => String::new(),
            });
        for who in &names {
            if d.chance(35) || Some(who) == by.as_ref() {
                continue;
            }
            let yes = d.chance(80);
            let at = if d.chance(5) { -1 } else { tick(d) };
            let label = format!("{to}/{who}");
            events.push(Event::Answer {
                label: label.clone(),
                to: to.into(),
                by: who.clone(),
                // Never said for its proposer here, so the histories this stream makes stay as they were.
                writer: match writer(d, who, &names) {
                    Writer::For(n) if Some(&n) == by.as_ref() => Writer::Own,
                    w => w,
                },
                at,
                yes,
                because: if yes || d.chance(85) {
                    "Not now.".into()
                } else {
                    String::new()
                },
            });
            if d.chance(8) {
                let at = tick(d);
                events.push(Event::TakeBack {
                    answer: label,
                    by: who.clone(),
                    at,
                });
            }
        }
    };
    // The room's procedure, put by someone and answered.
    let at = tick(&mut d);
    let rule = *d.pick(&RULES);
    events.push(Event::Propose {
        label: "room".into(),
        by: d.pick(&names).clone(),
        writer: Writer::Own,
        at,
        term: Term::Procedure {
            scope: Some(ROOM.into()),
            rule,
        },
    });
    answers(&mut d, &mut events, "room", &mut tick);
    let approvals = 1 + d.below(2);
    for i in 0..approvals {
        let label = format!("c{i}");
        let at = tick(&mut d);
        let by = if d.chance(85) {
            lender.clone()
        } else {
            d.pick(&names).clone()
        };
        let lo = *d.pick(&[0, 50]);
        let hi = *d.pick(&[100, 200, 300]);
        let mut whom: Vec<String> = names
            .iter()
            .filter(|_| d.chance(60))
            .map(|n| write::key(n))
            .collect();
        whom.sort();
        let placed = match d.below(10) {
            0 => None,
            1 | 2 => Some(at + DAY + d.below(24) as i64 * HOUR),
            _ => Some(at + 1),
        };
        let cmd = Cmd {
            lender: write::key(&lender),
            resource: "oven".into(),
            verb: verb.into(),
            key: Some(("temperature".into(), unit.into(), lo, hi)),
            people: whom,
            v: 1,
        };
        let spelled = match d.below(100) {
            0..=4 => Spelled::Other,
            5..=11 if !cmd.people.is_empty() => Spelled::Reordered,
            _ => Spelled::One,
        };
        events.push(Event::Propose {
            label: label.clone(),
            by: by.clone(),
            writer: if d.chance(90) {
                Writer::Own
            } else {
                writer(&mut d, &by, &names)
            },
            at,
            term: Term::Command {
                cmd,
                spelled,
                placed,
            },
        });
        if let Some(p) = placed {
            t.set(t.get().max(p));
        }
        // Sometimes the room's procedure changes while this waits.
        if d.chance(15) {
            let at = tick(&mut d);
            let rule = *d.pick(&RULES);
            events.push(Event::Propose {
                label: format!("room{i}"),
                by: d.pick(&names).clone(),
                writer: Writer::Own,
                at,
                term: Term::Procedure {
                    scope: Some(ROOM.into()),
                    rule,
                },
            });
            answers(&mut d, &mut events, &format!("room{i}"), &mut tick);
        }
        answers(&mut d, &mut events, &label, &mut tick);
        labels.push(label);
    }
    if d.chance(30) {
        let at = tick(&mut d);
        let thing = Some("oven".to_string());
        let term = Term::Limit {
            scope: ROOM.into(),
            thing,
            members: d
                .chance(50)
                .then(|| names.iter().filter(|_| d.chance(60)).cloned().collect()),
            most: d
                .chance(60)
                .then(|| (verb.to_string(), *d.pick(&[80, 150, 250]), unit.to_string())),
            at_once: o.chance(40).then(|| *o.pick(&[1, 2])),
            no_guests: o.chance(25),
        };
        events.push(Event::Propose {
            label: "limit".into(),
            by: d.pick(&names).clone(),
            writer: Writer::Own,
            at,
            term,
        });
        answers(&mut d, &mut events, "limit", &mut tick);
        labels.push("limit".into());
    }
    // A withdrawal, often by what it withdraws' own author, often after it carried.
    if d.chance(45) {
        let of = d.pick(&labels).clone();
        let author = (events.iter())
            .find_map(|e| match e {
                Event::Propose { label, by, .. } if *label == of => Some(by.clone()),
                _ => None,
            })
            .unwrap();
        if d.chance(50) {
            t.set(t.get() + 2 * DAY + 1);
        }
        let at = tick(&mut d);
        let by = if d.chance(70) {
            author
        } else {
            d.pick(&names).clone()
        };
        events.push(Event::Withdraw {
            label: format!("end {of}"),
            of: of.clone(),
            by,
            writer: Writer::Own,
            at,
        });
        answers(&mut d, &mut events, &format!("end {of}"), &mut tick);
    }
    // A back-dated answer, never after what it answers: dated an hour before the proposal.
    let filed: BTreeMap<String, i64> = (events.iter())
        .filter_map(|e| match e {
            Event::Propose { label, at, .. } | Event::Withdraw { label, at, .. } => {
                Some((label.clone(), *at))
            }
            _ => None,
        })
        .collect();
    for e in &mut events {
        if let Event::Answer { to, at, .. } = e
            && *at == -1
        {
            *at = filed[to.as_str()] - HOUR;
        }
    }
    let end = t.get() + 3 * DAY;
    // Often a limit on how many at once, or no guests, from the occupancy stream alone, so nothing above moves.
    if o.chance(50) {
        let by = o.pick(&names).clone();
        let at = FOUNDED + HOUR + o.below((end - FOUNDED - DAY) as u64) as i64;
        let term = Term::Limit {
            scope: ROOM.into(),
            thing: Some("oven".to_string()),
            members: None,
            most: None,
            at_once: o.chance(85).then(|| *o.pick(&[1, 2])),
            no_guests: o.chance(50),
        };
        events.push(Event::Propose {
            label: "seats".into(),
            by: by.clone(),
            writer: Writer::Own,
            at,
            term,
        });
        for who in names.iter().filter(|w| **w != by) {
            if o.chance(70) {
                events.push(Event::Answer {
                    label: format!("seats/{who}"),
                    to: "seats".into(),
                    by: who.clone(),
                    writer: Writer::Own,
                    at: at + 60 + o.below(30) as i64 * HOUR,
                    yes: o.chance(85),
                    because: "Not now.".into(),
                });
            }
        }
    }
    // A limit put outside the house, and a key act its carrier stripped of its signature, from a stream of their own:
    // each binds nothing, the first said where it is on the thing.
    let mut x = Dice(seed.wrapping_mul(0x9FB2_1C65_1E98_DF25) | 1);
    if x.chance(30) {
        let by = x.pick(&names).clone();
        events.push(Event::Propose {
            label: "outside".into(),
            writer: writer(&mut x, &by, &names),
            by,
            at: FOUNDED + HOUR + x.below((end - FOUNDED - DAY) as u64) as i64,
            term: Term::Limit {
                scope: (*x.pick(&["lends", "houses.limits"])).into(),
                thing: x.chance(70).then(|| "oven".to_string()),
                members: None,
                most: None,
                at_once: Some(1),
                no_guests: x.chance(50),
            },
        });
    }
    if x.chance(20) {
        events.push(Event::Key {
            label: "key".into(),
            by: x.pick(&names).clone(),
            at: FOUNDED + HOUR + x.below((end - FOUNDED - DAY) as u64) as i64,
        });
    }
    // Someone speaks again on what they answered, or a proposer on their own, from a stream of its own: the same word,
    // yes then no, no then yes. A threshold sometimes takes two noes, so a second no from one person can show.
    let mut w = Dice(seed.wrapping_mul(0x94D0_49BB_1331_11EB) | 1);
    for e in &mut events {
        if let Event::Propose {
            term: Term::Procedure { rule, .. },
            ..
        } = e
            && let Rule::Threshold { block, .. } = rule
            && w.chance(40)
        {
            *block = 2;
        }
    }
    let mut again = vec![];
    for e in &events {
        let (to, by, writer, at, said) = match e {
            Event::Answer {
                to,
                by,
                writer,
                at,
                yes,
                ..
            } if w.chance(20) => (to.clone(), by.clone(), writer.clone(), *at, Some(*yes)),
            Event::Propose { label, by, at, .. } | Event::Withdraw { label, by, at, .. }
                if w.chance(12) =>
            {
                (label.clone(), by.clone(), e.writer(), *at, None)
            }
            _ => continue,
        };
        // A proposer's word is a no: their yes is already said. Otherwise the same word half the time.
        let yes = said.is_some_and(|y| if w.chance(50) { y } else { !y });
        let label = format!("{to}/{by}/again{}", again.len());
        let at = at + 1 + w.below(2 * DAY as u64) as i64;
        again.push(Event::Answer {
            label: label.clone(),
            to,
            by: by.clone(),
            writer,
            at,
            yes,
            because: if yes || w.chance(70) {
                "Changed my mind.".into()
            } else {
                String::new()
            },
        });
        if w.chance(8) {
            again.push(Event::TakeBack {
                answer: label,
                by,
                at: at + 1 + w.below(DAY as u64) as i64,
            });
        }
    }
    events.extend(again);
    // What the lend gives the group on each ask, from a stream of its own: every part, what the lender handed on the
    // lend's row as svrngs writes it, any kinds and limits, or nothing more than its door and turns.
    let mut b = Dice(seed.wrapping_mul(0xC2B2_AE3D_27D4_EB4F) | 1);
    let limits: Vec<String> = ["limit", "seats"]
        .into_iter()
        .filter(|l| events.iter().any(|e| e.label() == *l))
        .map(String::from)
        .collect();
    let mut binds = move || match b.below(100) {
        0..=34 => Binds::all(),
        35..=64 => Binds::Svrngs {
            handed: KINDS.into_iter().filter(|_| b.chance(25)).collect(),
        },
        65..=96 => Binds::Stated {
            kinds: KINDS.into_iter().filter(|_| b.chance(50)).collect(),
            labels: limits.iter().filter(|_| b.chance(40)).cloned().collect(),
        },
        _ => Binds::Unsaid,
    };
    let mut asks = vec![];
    for _ in 0..6 {
        let at = FOUNDED + d.below((end - FOUNDED) as u64) as i64;
        let everyone = (!o.chance(10)).then(|| 1 + o.below(4) as u32);
        asks.push(Ask {
            who: d.pick(&names).clone(),
            guest: false,
            everyone,
            ours: (!o.chance(15)).then(|| 1 + o.below(everyone.unwrap_or(4) as u64) as u32),
            verb: if d.chance(90) {
                verb.into()
            } else {
                "other".into()
            },
            amount: Some((
                "temperature".into(),
                if d.chance(90) {
                    unit.into()
                } else {
                    "kelvin".into()
                },
                *d.pick(&[20, 75, 120, 180, 260]),
            )),
            at,
            binds: binds(),
        });
    }
    // Two asks more by a guest, by their visit's key, from the occupancy stream.
    for _ in 0..2 {
        asks.push(Ask {
            who: "jo".into(),
            guest: true,
            verb: verb.into(),
            amount: Some(("temperature".into(), unit.into(), *o.pick(&[20, 120, 260]))),
            at: FOUNDED + o.below((end - FOUNDED) as u64) as i64,
            everyone: (!o.chance(10)).then(|| 1 + o.below(4) as u32),
            ours: (!o.chance(15)).then(|| 1 + o.below(3) as u32),
            binds: binds(),
        });
    }
    let requires = d.chance(80);
    Case {
        history: History {
            people,
            founding: *d.pick(&RULES[..3]),
            events,
        },
        lent: Lent {
            lender,
            resource: "oven".into(),
            verb: verb.into(),
            unit: unit.into(),
            most: *d.pick(&[None, Some(150), Some(250)]),
            at_once: *o.pick(&[None, None, Some(2), Some(3)]),
            guests: o.chance(70),
            requires,
            narrows: !requires,
        },
        asks,
        held: d.chance(95),
    }
}

fn verdict(d: &k::Decision) -> Verdict {
    match d {
        k::Decision::Permitted => Verdict::Permit,
        k::Decision::Refused | k::Decision::NotApplicable => Verdict::Refuse,
        k::Decision::Undetermined => Verdict::Unknown,
    }
}

std::thread_local! {
    /// Each kind of decision this thread's sweep replayed, by its kernel name.
    static REPLAYED: std::cell::RefCell<BTreeMap<String, usize>> = Default::default();
}

/// The door's verdict for `ask`: the record's bytes as they stood folded at its moment, the one path, kept; and that
/// kept decision, written out and read back, replayed from the bytes it pins alone, to the same verdict.
fn door_verdict(
    case: &Case,
    (record, ids): (&eudoxia_community::group::Record, &BTreeMap<String, String>),
    ask: &Ask,
) -> (
    Verdict,
    String,
    BTreeSet<(String, door::Part)>,
    BTreeSet<door::Refused>,
) {
    let bytes = serde_json::to_vec(record).unwrap();
    let mut records = BTreeMap::new();
    if case.held {
        let read = (bytes.clone(), Learned::default(), Caution::Light);
        records.insert(write::GROUP.to_string(), read);
    }
    let decided = replay::decide(
        &write::given(&case.lent, ask, ids),
        &records,
        &write::sent(ask),
        ask.at,
    )
    .unwrap();
    let (kept, unbound) = (decided.kept, decided.walk.said);
    let answers = kept.answers.clone();
    let back: replay::Kept = serde_json::from_slice(&serde_json::to_vec(&kept).unwrap()).unwrap();
    let given = (records.into_iter()).map(|(g, (b, ..))| (g, b)).collect();
    let decided = kept.decision.decision;
    assert_eq!(
        replay::replay(&back, &given),
        Ok(decided),
        "{ask:?} replays as decided"
    );
    REPLAYED.with(|r| *r.borrow_mut().entry(format!("{decided:?}")).or_default() += 1);
    let unbound = (unbound.into_iter()).map(|u| (u.act, u.part)).collect();
    // What kept it out of the group, where the group kept it out.
    let refused = match answers.get(write::GROUP) {
        Some(door::Answer::No { why }) => why.clone(),
        _ => BTreeSet::new(),
    };
    (verdict(&decided), format!("{answers:?}"), unbound, refused)
}

/// Every ask of `case`, the door against D; each difference said with what both read.
fn differences(
    case: &Case,
    record: &eudoxia_community::group::Record,
    ids: &BTreeMap<String, String>,
) -> Vec<String> {
    let held = case.held.then_some(&case.history);
    let mut out = vec![];
    for ask in &case.asks {
        let want = model::decide(held, &case.lent, ask);
        let (got, why, unbound, refused) = door_verdict(case, (record, ids), ask);
        // What keeps it out of the group is what the model says keeps it out, part by part.
        let path = case.lent.requires || case.lent.narrows;
        let said: BTreeSet<door::Refused> = (held.filter(|_| path).into_iter())
            .flat_map(|h| model::why(h, &case.lent, ask, case.lent.requires))
            .map(|w| write::refused(w, ids))
            .collect();
        if refused != said {
            out.push(format!(
                "ask {ask:?}\n  refused by: D {said:?}, door {refused:?}"
            ));
        }
        // Every part in force the layer doesn't bind is said, as the model reads what it doesn't bind.
        let unsaid: BTreeSet<(String, door::Part)> = (held.into_iter())
            .flat_map(|h| model::unbound(h, &case.lent, ask))
            .map(|(label, k)| (ids[&label].clone(), write::loose(k)))
            .collect();
        if unbound != unsaid {
            out.push(format!(
                "ask {ask:?}\n  unbound: D {unsaid:?}, door {unbound:?}"
            ));
        }
        if got != want {
            let state = write::state(record, ask.at);
            let states: Vec<(String, String)> = (state.proposals.iter())
                .map(|p| {
                    (
                        p.act.chars().take(8).collect(),
                        format!("{:?} since {:?}", p.state, p.since),
                    )
                })
                .collect();
            out.push(format!(
                "ask {ask:?}\n  D {want:?}, door {got:?} ({why})\n  model fates {:?}\n  fold {states:?}\n  unknown {:?}",
                model::fates(&case.history, ask.at),
                state.unknown
            ));
        }
    }
    out
}

/// Each entry the state says counted at a moment of `ats` that some reading never handed canon's fold, and each entry
/// the record reader read that the state doesn't say, in its order.
fn unreached(record: &group::Record, ats: impl Iterator<Item = i64>) -> Vec<String> {
    let room = canon_core::Scope::new("house").unwrap();
    let read = group::read_entries(record, &room);
    let mut out = vec![];
    for at in ats {
        let state = write::state(record, at);
        let handed = group::handed(&read.slice, at);
        for e in &state.entries {
            if let Reading::Counted { act } = &e.reading
                && handed.iter().any(|h| !h.contains(act.id.as_str()))
            {
                out.push(format!("at {at}: {} said counted, never folded", e.id));
            }
        }
        let ids = |es: &[group::EntryRead]| es.iter().map(|e| e.id.clone()).collect::<Vec<_>>();
        if ids(&state.entries) != ids(&read.entries) {
            out.push(format!("at {at}: entries said {:?}", ids(&state.entries)));
        }
    }
    out
}

/// `record` as another carrier could have admitted it: writers interleaved otherwise, each one's entries in order.
fn arrived(
    record: &eudoxia_community::group::Record,
    seed: u64,
) -> eudoxia_community::group::Record {
    let mut d = Dice(seed.wrapping_mul(0xD1B5_4A32_D192_ED03) | 1);
    let mut chains: BTreeMap<String, Vec<eudoxia_community::group::Entry>> = BTreeMap::new();
    for e in &record.entries {
        chains.entry(e.actor.clone()).or_default().push(e.clone());
    }
    let mut chains: Vec<_> = chains
        .into_values()
        .map(|c| c.into_iter().rev().collect::<Vec<_>>())
        .collect();
    let mut entries = vec![];
    while !chains.is_empty() {
        let i = d.below(chains.len() as u64) as usize;
        entries.push(chains[i].pop().unwrap());
        if chains[i].is_empty() {
            chains.remove(i);
        }
    }
    eudoxia_community::group::Record {
        entries,
        ..record.clone()
    }
}

fn sweep(seeds: std::ops::Range<u64>, verb: &str, unit: &str) -> (usize, Vec<String>) {
    let mut asked = 0;
    let mut failed = vec![];
    for seed in seeds {
        let case = generate(seed, verb, unit);
        let (record, ids) = write::record(&case.history);
        asked += case.asks.len();
        let mut diffs = differences(&case, &record, &ids);
        diffs.extend(unreached(&record, case.asks.iter().map(|a| a.at)));
        // Delivered in another order, each writer's own entries still in theirs: the same answers.
        let shuffled = arrived(&record, seed);
        diffs.extend(
            differences(&case, &shuffled, &ids)
                .into_iter()
                .map(|d| format!("arrived otherwise: {d}")),
        );
        if !diffs.is_empty() {
            failed.push(format!(
                "seed {seed}: {:#?}\nlend {:?}, held {}\nids {ids:?}\n{}",
                case.history,
                case.lent,
                case.held,
                diffs.join("\n")
            ));
        }
    }
    (asked, failed)
}

#[test]
fn the_door_answers_every_generated_history_as_the_plain_model_does() {
    // A wider sweep, once: SWEEP_SEEDS=5000.
    let n = std::env::var("SWEEP_SEEDS")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(400);
    let (asked, failed) = sweep(0..n, "set", "celsius");
    // Every decision was kept and replayed alike (door_verdict): permits, refusals and undetermined answers each.
    let replayed = REPLAYED.with(|r| r.borrow().clone());
    eprintln!("replayed alike: {replayed:?}");
    for kind in ["Permitted", "Refused", "Undetermined"] {
        assert!(
            replayed.get(kind) > Some(&100),
            "{kind} replayed: {replayed:?}"
        );
    }
    assert!(
        failed.is_empty(),
        "{} of {n} histories ({asked} asks) differ:\n{}",
        failed.len(),
        failed.join("\n=====\n")
    );
}

/// The playground's stories as named histories: at each moment a story is read, every term's standing as the fold
/// holds it is the model's, and each member's request gets the model's answer from the door.
#[test]
fn every_playground_story_reads_at_the_door_as_the_plain_model_does() {
    let mut out = vec![];
    for told in stories::stories() {
        let (record, ids) = write::record(&told.history);
        for &at in &told.moments {
            let state = write::state(&record, at);
            let held: BTreeMap<&String, bool> = (ids.iter())
                .filter_map(|(label, id)| {
                    let h = state
                        .views
                        .first()?
                        .settings
                        .iter()
                        .find(|h| h.act == *id)?;
                    Some((label, h.standing == eudoxia_community::group::Standing::In))
                })
                .collect();
            for (label, want) in model::standing(&told.history, at) {
                let got = held.get(&label).copied().unwrap_or(false);
                if got != want {
                    out.push(format!(
                        "{} at {at}: {label} in force: fold {got}, model {want}",
                        told.name
                    ));
                }
            }
            // Each request with every part of every limit given, then with nothing handed on the lend's row.
            let svrngs = Binds::Svrngs {
                handed: Default::default(),
            };
            let each = (told.asks.iter()).flat_map(|(l, a)| {
                [
                    (l, a.clone()),
                    (
                        l,
                        Ask {
                            binds: svrngs.clone(),
                            ..a.clone()
                        },
                    ),
                ]
            });
            for (lend, ask) in each {
                let ask = Ask { at, ..ask };
                let case = Case {
                    history: told.history.clone(),
                    lent: told.lends[lend].clone(),
                    asks: vec![],
                    held: true,
                };
                let want = model::decide(Some(&told.history), &case.lent, &ask);
                let (got, why, ..) = door_verdict(&case, (&record, &ids), &ask);
                if got != want {
                    out.push(format!(
                        "{} at {at}: {ask:?} on {lend}: D {want:?}, door {got:?} ({why})",
                        told.name
                    ));
                }
            }
        }
    }
    assert_eq!(stories::stories().len(), 19);
    assert!(out.is_empty(), "{}", out.join("\n"));
}

/// Generality: an operation and a unit no code names (`glow_level`, in `lux`) are approved and narrowed through the
/// same path, nothing new but this test's data: swept, and once by hand with each answer said.
#[test]
fn an_operation_and_unit_no_code_names_are_approved_and_narrowed() {
    let (asked, failed) = sweep(0..200, "glow_level", "lux");
    assert!(
        failed.is_empty(),
        "{} of 200 ({asked} asks) differ:\n{}",
        failed.len(),
        failed.join("\n=====\n")
    );
    let (verb, unit) = ("glow_level".to_string(), "lux".to_string());
    let (history, lent) = lamp();
    let case = Case {
        history: history.clone(),
        lent,
        asks: vec![],
        held: true,
    };
    let (record, ids) = write::record(&history);
    // Bo within all three; past the group's limit; past the offer; Cy, whom nothing approves.
    for (who, level, want) in [
        ("bo", 250, Verdict::Permit),
        ("bo", 350, Verdict::Refuse),
        ("bo", 450, Verdict::Refuse),
        ("cy", 250, Verdict::Refuse),
    ] {
        let ask = Ask {
            who: who.into(),
            guest: false,
            verb: verb.clone(),
            amount: Some(("level".into(), unit.clone(), level)),
            at: FOUNDED + DAY,
            everyone: Some(1),
            ours: Some(1),
            binds: Binds::all(),
        };
        assert_eq!(
            model::decide(Some(&history), &case.lent, &ask),
            want,
            "D for {who} at {level}"
        );
        let (got, why, ..) = door_verdict(&case, (&record, &ids), &ask);
        assert_eq!(got, want, "the door for {who} at {level}: {why}");
    }
}

/// Occupancy and guests, by hand: the lender lets 2 at once and welcomes guests only when it says so; the group agreed
/// 1 of its own at once and no guests. Each count is the embedding's, with this use; one unsaid is never none.
#[test]
fn people_at_once_and_guests_are_judged_from_the_counts_stated() {
    let propose = |label: &str, at, term| Event::Propose {
        label: label.into(),
        by: "ana".into(),
        writer: Writer::Own,
        at: FOUNDED + at,
        term,
    };
    let yes = |to: &str, at| Event::Answer {
        label: format!("{to}/bo"),
        to: to.into(),
        by: "bo".into(),
        writer: Writer::Own,
        at: FOUNDED + at,
        yes: true,
        because: String::new(),
    };
    let limit = |at_once, no_guests| Term::Limit {
        scope: ROOM.into(),
        thing: Some("films".into()),
        members: None,
        most: None,
        at_once,
        no_guests,
    };
    let history = |term| History {
        people: ["ana", "bo", "cy"].map(person).to_vec(),
        founding: Rule::Majority,
        events: vec![
            propose(
                "room",
                100,
                Term::Procedure {
                    scope: Some(ROOM.into()),
                    rule: Rule::Majority,
                },
            ),
            yes("room", 200),
            propose("limit", 300, term),
            yes("limit", 400),
        ],
    };
    let lent = |guests| Lent {
        lender: "ana".into(),
        resource: "films".into(),
        verb: "use".into(),
        unit: String::new(),
        most: None,
        at_once: Some(2),
        guests,
        requires: false,
        narrows: true,
    };
    let ask = |who: &str, guest, everyone, ours| Ask {
        who: who.into(),
        guest,
        verb: "use".into(),
        amount: None,
        at: FOUNDED + DAY,
        everyone,
        ours,
        binds: Binds::all(),
    };
    use Verdict::*;
    let cases = [
        // The lender's 2 and the group's 1, each with this use.
        (
            limit(Some(1), false),
            true,
            ask("bo", false, Some(2), Some(1)),
            Permit,
        ),
        (
            limit(Some(1), false),
            true,
            ask("bo", false, Some(3), Some(1)),
            Refuse,
        ),
        (
            limit(Some(1), false),
            true,
            ask("bo", false, Some(2), Some(2)),
            Refuse,
        ),
        // A count unsaid where a limit needs it: unknown, never none; a refusal still refuses.
        (
            limit(Some(1), false),
            true,
            ask("bo", false, None, Some(1)),
            Unknown,
        ),
        (
            limit(Some(1), false),
            true,
            ask("bo", false, Some(1), None),
            Unknown,
        ),
        (
            limit(Some(1), false),
            true,
            ask("bo", false, Some(3), None),
            Refuse,
        ),
        // No limit of the group's: its count is never asked for.
        (
            limit(None, true),
            true,
            ask("bo", false, Some(1), None),
            Permit,
        ),
        // Guests: the lender's welcome and the group's none.
        (
            limit(None, false),
            true,
            ask("jo", true, Some(1), Some(1)),
            Permit,
        ),
        (
            limit(None, false),
            false,
            ask("jo", true, Some(1), Some(1)),
            Refuse,
        ),
        (
            limit(None, true),
            true,
            ask("jo", true, Some(1), Some(1)),
            Refuse,
        ),
    ];
    for (i, (term, guests, ask, want)) in cases.into_iter().enumerate() {
        let history = history(term);
        let case = Case {
            history: history.clone(),
            lent: lent(guests),
            asks: vec![],
            held: true,
        };
        assert_eq!(
            model::decide(Some(&history), &case.lent, &ask),
            want,
            "D, case {i}"
        );
        let (record, ids) = write::record(&history);
        let (got, why, ..) = door_verdict(&case, (&record, &ids), &ask);
        assert_eq!(got, want, "the door, case {i}: {why}");
    }
}

/// Every setting in force on the thing is either bound or said unbound, and why: a job, a seat (by its job's thing) and
/// a together where the lend leaves who may ask with its owner; a limit's parts beyond the group's door and turns. One
/// on another thing is neither.
#[test]
fn every_setting_in_force_is_bound_or_said() {
    use eudoxia_community::group::{Held, Job, Limit, Seat, Standing, ThingId, Together, Value};
    let history = History {
        people: ["ana", "bo"].map(person).to_vec(),
        founding: Rule::Majority,
        events: vec![],
    };
    let (record, _) = write::record(&history);
    let mut state = write::state(&record, FOUNDED + DAY);
    let films = || Some(ThingId("films".into()));
    let job = |thing| Job {
        thing,
        name: "projectionist".into(),
        may: ["use".to_string()].into(),
        starts: Default::default(),
        takes: Default::default(),
    };
    let held = |act: &str, value| Held {
        act: act.into(),
        thing: Value::thing(&value).cloned(),
        value: Some(value),
        standing: Standing::In,
        accepted: None,
    };
    let seat = |of: &str| Seat {
        job: of.into(),
        member: write::key("bo"),
    };
    let limit = Limit {
        thing: films(),
        at_once: std::num::NonZeroU16::new(1),
        no_guests: true,
        members: None,
        most: Default::default(),
        until: None,
    };
    state.views = vec![eudoxia_community::group::View {
        settings: vec![
            held("job", Value::Job(job(films()))),
            held("seat", Value::Seat(seat("job"))),
            held(
                "together",
                Value::Together(Together {
                    thing: None,
                    op: "use".into(),
                    jobs: ["job".to_string()].into(),
                }),
            ),
            held("limit", Value::Limit(limit)),
            // On another thing: neither bound nor said.
            held("lamp job", Value::Job(job(Some(ThingId("lamp".into()))))),
            held("lamp seat", Value::Seat(seat("lamp job"))),
        ],
        rooms: Vec::new(),
    }];
    let lent = Lent {
        lender: "ana".into(),
        resource: "films".into(),
        verb: "use".into(),
        unit: String::new(),
        most: None,
        at_once: None,
        guests: true,
        requires: false,
        narrows: true,
    };
    let ask = Ask {
        who: "bo".into(),
        guest: false,
        verb: "use".into(),
        amount: None,
        at: FOUNDED + DAY,
        everyone: Some(1),
        ours: Some(1),
        binds: Binds::Unsaid,
    };
    use door::{Part, Unenforced};
    let states = [(write::GROUP.to_string(), state)].into();
    let said = |gives: Option<door::Gives>| -> BTreeSet<(String, Part)> {
        let mut lend = write::lend(&lent);
        lend.gives = gives
            .map(|g| (write::GROUP.to_string(), g))
            .into_iter()
            .collect();
        let d = door::door(&lend, &states, &write::sent(&ask), ask.at).unwrap();
        assert!(d.walk.said.iter().all(|u| u.why == Unenforced::NotGiven));
        (d.walk.said.iter())
            .map(|u| (u.act.clone(), u.part))
            .collect()
    };
    let of = |parts: &[(&str, Part)]| -> BTreeSet<(String, Part)> {
        parts.iter().map(|(a, p)| (a.to_string(), *p)).collect()
    };
    // Given nothing more: at once for members is the owner's, and so is who may use it, job, seat and together.
    let jobs = [
        ("job", Part::Job),
        ("seat", Part::Seat),
        ("together", Part::Together),
    ];
    let at_once = ("limit", Part::AtOnce);
    assert_eq!(said(None), of(&[jobs[0], jobs[1], jobs[2], at_once]));
    // Given jobs, or the owner's yes to that job (its seats with it), they bind; at once is still said.
    let kinds = door::Gives {
        kinds: [door::Kind::Job].into(),
        acts: BTreeSet::new(),
    };
    assert_eq!(said(Some(kinds)), of(&[at_once]));
    let act = door::Gives {
        kinds: BTreeSet::new(),
        acts: ["job".to_string()].into(),
    };
    assert_eq!(said(Some(act)), of(&[jobs[2], at_once]));
}

/// Who a threshold or consent counts is canon's rule: whoever belongs when they answer, yes or no alike, someone who
/// joined after it was put included; an answer given before its writer belongs is none. Sweep seed 743 of 3,000 found
/// it: Cy joined after Ana put "seats" and their no refused it under threshold 2/1, though Bo's yes came after.
#[test]
fn a_threshold_or_consent_counts_whoever_belongs_when_they_answer() {
    let joins = FOUNDED + 2 * DAY;
    let answer = |to: &str, by: &str, at, yes, because: &str| Event::Answer {
        label: format!("{to}/{by}"),
        to: to.into(),
        by: by.into(),
        writer: Writer::Own,
        at: FOUNDED + at,
        yes,
        because: because.into(),
    };
    let seats = Term::Limit {
        scope: ROOM.into(),
        thing: Some("films".into()),
        members: None,
        most: None,
        at_once: Some(1),
        no_guests: false,
    };
    // The room decides by `rule` (Ana and Bo, the two who belong, agree it), Ana puts "seats", then `said`.
    let history = |rule, said: Vec<Event>| {
        let mut events = vec![
            Event::Propose {
                label: "room".into(),
                by: "ana".into(),
                writer: Writer::Own,
                at: FOUNDED + 100,
                term: Term::Procedure {
                    scope: Some(ROOM.into()),
                    rule,
                },
            },
            answer("room", "bo", 200, true, ""),
            Event::Propose {
                label: "seats".into(),
                by: "ana".into(),
                writer: Writer::Own,
                at: FOUNDED + DAY,
                term: seats.clone(),
            },
        ];
        events.extend(said);
        let mut people = ["ana", "bo", "cy"].map(person).to_vec();
        people[2].joined = Some(joins);
        History {
            people,
            founding: Rule::Majority,
            events,
        }
    };
    let after = 3 * DAY;
    let threshold = |approve| Rule::Threshold { approve, block: 1 };
    let cases = [
        // Seed 743's shape: Cy's no, once they belong, refuses it; Bo's yes after it is too late.
        (
            history(
                threshold(2),
                vec![
                    answer("seats", "cy", after, false, "Not now."),
                    answer("seats", "bo", after + 100, true, ""),
                ],
            ),
            false,
        ),
        // Cy's yes, once they belong, is the third that carries it.
        (
            history(
                threshold(3),
                vec![
                    answer("seats", "bo", after, true, ""),
                    answer("seats", "cy", after + 100, true, ""),
                ],
            ),
            true,
        ),
        // Cy's yes given before they belong is none.
        (
            history(
                threshold(3),
                vec![
                    answer("seats", "cy", DAY + 100, true, ""),
                    answer("seats", "bo", after, true, ""),
                ],
            ),
            false,
        ),
        // Under consent, Cy's reasoned no inside the wait, once they belong, refuses it.
        (
            history(
                Rule::Consent { days: 2 },
                vec![answer(
                    "seats",
                    "cy",
                    joins - FOUNDED + 100,
                    false,
                    "Not now.",
                )],
            ),
            false,
        ),
    ];
    let at = FOUNDED + 5 * DAY;
    for (i, (history, want)) in cases.into_iter().enumerate() {
        assert_eq!(
            model::standing(&history, at).get("seats"),
            Some(&want),
            "D, case {i}: {:?}",
            model::fates(&history, at)
        );
        let (record, ids) = write::record(&history);
        let state = write::state(&record, at);
        let held = (state.views.first().into_iter())
            .flat_map(|v| &v.settings)
            .find(|h| h.act == ids["seats"])
            .map(|h| h.standing == eudoxia_community::group::Standing::In);
        assert_eq!(held, Some(want), "the fold, case {i}");
    }
}

/// Each person counts once, by their latest word, as canon counts: a second no is not a second, a no takes back a yes
/// (the proposer's own included), a yes takes back a no; and first word wins, so a no after it carried changes nothing.
#[test]
fn each_person_counts_once_by_their_latest_word() {
    let answer = |by: &str, at, yes| Event::Answer {
        label: format!("seats/{by}/{at}"),
        to: "seats".into(),
        by: by.into(),
        writer: Writer::Own,
        at: FOUNDED + DAY + at,
        yes,
        because: if yes {
            String::new()
        } else {
            "Not now.".into()
        },
    };
    let seats = Term::Limit {
        scope: ROOM.into(),
        thing: Some("films".into()),
        members: None,
        most: None,
        at_once: Some(1),
        no_guests: false,
    };
    // The room decides by threshold `approve`/2 (Ana, Bo and Cy agree it), Ana puts "seats", then `said`.
    let history = |approve, said: Vec<Event>| {
        let yes = |by: &str, at| Event::Answer {
            label: format!("room/{by}"),
            to: "room".into(),
            by: by.into(),
            writer: Writer::Own,
            at: FOUNDED + at,
            yes: true,
            because: String::new(),
        };
        let mut events = vec![
            Event::Propose {
                label: "room".into(),
                by: "ana".into(),
                writer: Writer::Own,
                at: FOUNDED + 100,
                term: Term::Procedure {
                    scope: Some(ROOM.into()),
                    rule: Rule::Threshold { approve, block: 2 },
                },
            },
            yes("bo", 200),
            yes("cy", 300),
            Event::Propose {
                label: "seats".into(),
                by: "ana".into(),
                writer: Writer::Own,
                at: FOUNDED + DAY,
                term: seats.clone(),
            },
        ];
        events.extend(said);
        History {
            people: ["ana", "bo", "cy", "dee"].map(person).to_vec(),
            founding: Rule::Majority,
            events,
        }
    };
    let cases = [
        // Bo's second no is still one no, so Cy's yes carries it with Ana's.
        (
            2,
            vec![
                answer("bo", 100, false),
                answer("bo", 200, false),
                answer("cy", 300, true),
            ],
            true,
        ),
        // Bo's no takes back their yes, so Cy's makes two of the three needed.
        (
            3,
            vec![
                answer("bo", 100, true),
                answer("bo", 200, false),
                answer("cy", 300, true),
            ],
            false,
        ),
        // Bo's yes takes back their no, so Cy's no is one, and Dee's yes is the third.
        (
            3,
            vec![
                answer("bo", 100, false),
                answer("bo", 200, true),
                answer("cy", 300, false),
                answer("dee", 400, true),
            ],
            true,
        ),
        // Ana's own no takes back the yes her proposal was, so Bo's is the only one.
        (
            2,
            vec![answer("ana", 100, false), answer("bo", 200, true)],
            false,
        ),
        // First word wins: carried at Bo's yes, it stays carried though Bo and Cy say no after.
        (
            2,
            vec![
                answer("bo", 100, true),
                answer("bo", 200, false),
                answer("cy", 300, false),
            ],
            true,
        ),
    ];
    let at = FOUNDED + 3 * DAY;
    for (i, (approve, said, want)) in cases.into_iter().enumerate() {
        let history = history(approve, said);
        assert_eq!(
            model::standing(&history, at).get("seats"),
            Some(&want),
            "D, case {i}: {:?}",
            model::fates(&history, at)
        );
        let (record, ids) = write::record(&history);
        let state = write::state(&record, at);
        let held = (state.views.first().into_iter())
            .flat_map(|v| &v.settings)
            .find(|h| h.act == ids["seats"])
            .map(|h| h.standing == eudoxia_community::group::Standing::In);
        assert_eq!(held, Some(want), "the fold, case {i}");
    }
}

/// What a group decides, by hand: on Ana's lend, a limit Bo put binds at the group's door (a guest) and in its turns (the
/// most one may ask) always, and shrinks what Ana offers the group's own members only on her yes (her own answer, her
/// own proposal, or the kind handed on the lend's row), never on anyone else's. Each limit part it doesn't bind is said.
#[test]
fn a_groups_door_and_turns_bind_always_and_a_shrink_only_on_the_lenders_yes() {
    let propose = |label: &str, by: &str, at, term| Event::Propose {
        label: label.into(),
        by: by.into(),
        writer: Writer::Own,
        at: FOUNDED + at,
        term,
    };
    let answer = |to: &str, by: &str, at, yes| Event::Answer {
        label: format!("{to}/{by}"),
        to: to.into(),
        by: by.into(),
        writer: Writer::Own,
        at: FOUNDED + at,
        yes,
        because: String::new(),
    };
    let limit = |at_once, no_guests, members: Option<&[&str]>| Term::Limit {
        scope: ROOM.into(),
        thing: Some("films".into()),
        members: members.map(|m| m.iter().map(|n| n.to_string()).collect()),
        most: None,
        at_once,
        no_guests,
    };
    // The limit, put by `by`, then each of `said` answers it.
    let history = |by: &str, term, said: &[(&str, bool)]| {
        let mut events = vec![
            propose(
                "room",
                "ana",
                100,
                Term::Procedure {
                    scope: Some(ROOM.into()),
                    rule: Rule::Majority,
                },
            ),
            answer("room", "bo", 200, true),
            propose("limit", by, 300, term),
        ];
        for (i, (who, yes)) in said.iter().enumerate() {
            events.push(answer("limit", who, 400 + i as i64, *yes));
        }
        History {
            people: ["ana", "bo", "cy"].map(person).to_vec(),
            founding: Rule::Majority,
            events,
        }
    };
    let lent = Lent {
        lender: "ana".into(),
        resource: "films".into(),
        verb: "use".into(),
        unit: String::new(),
        most: None,
        at_once: Some(5),
        guests: true,
        requires: false,
        narrows: true,
    };
    let ask = |who: &str, guest, handed: &[Kind]| Ask {
        who: who.into(),
        guest,
        verb: "use".into(),
        amount: None,
        at: FOUNDED + DAY,
        everyone: Some(2),
        ours: Some(2),
        binds: Binds::Svrngs {
            handed: handed.iter().copied().collect(),
        },
    };
    let one = limit(Some(1), false, None);
    let turn = Term::Limit {
        scope: ROOM.into(),
        thing: Some("films".into()),
        members: None,
        most: Some(("use".into(), 2, "hours".into())),
        at_once: None,
        no_guests: false,
    };
    // Asking for `n` hours, on Ana's lend of films by the hour: a lend with no unit takes no amount.
    let asks = |who: &str, guest, n| Ask {
        amount: Some(("length".into(), "hours".into(), n)),
        ..ask(who, guest, &[])
    };
    let hours = Lent {
        unit: "hours".into(),
        ..lent.clone()
    };
    use Verdict::*;
    let cases = [
        // At once for members: Cy's yes carries it, and it isn't Ana's; Ana's own no; Ana's yes; handed on the row.
        (
            history("bo", one.clone(), &[("cy", true)]),
            ask("cy", false, &[]),
            Permit,
        ),
        (
            history("bo", one.clone(), &[("cy", true), ("ana", false)]),
            ask("cy", false, &[]),
            Permit,
        ),
        (
            history("bo", one.clone(), &[("ana", true)]),
            ask("cy", false, &[]),
            Refuse,
        ),
        (
            history("bo", one.clone(), &[("cy", true)]),
            ask("cy", false, &[Kind::AtOnce]),
            Refuse,
        ),
        // Ana put it herself: her yes.
        (
            history("ana", one.clone(), &[("cy", true)]),
            ask("cy", false, &[]),
            Refuse,
        ),
        // At once for a guest, and no guests: the group's door, without Ana's yes.
        (
            history("bo", one.clone(), &[("cy", true)]),
            ask("jo", true, &[]),
            Refuse,
        ),
        (
            history("bo", limit(None, true, None), &[("cy", true)]),
            ask("jo", true, &[]),
            Refuse,
        ),
        // Only Bo: Cy is let in unless Ana said yes.
        (
            history("bo", limit(None, false, Some(&["bo"])), &[("cy", true)]),
            ask("cy", false, &[]),
            Permit,
        ),
        (
            history("bo", limit(None, false, Some(&["bo"])), &[("ana", true)]),
            ask("cy", false, &[]),
            Refuse,
        ),
        // The most one may ask: the group's turns, binding member and guest alike, without Ana's yes.
        (
            history("bo", turn.clone(), &[("cy", true)]),
            asks("cy", false, 3),
            Refuse,
        ),
        (
            history("bo", turn.clone(), &[("cy", true)]),
            asks("jo", true, 3),
            Refuse,
        ),
    ];
    for (i, (history, ask, want)) in cases.into_iter().enumerate() {
        let lent = if ask.amount.is_some() { &hours } else { &lent };
        let case = Case {
            history: history.clone(),
            lent: lent.clone(),
            asks: vec![],
            held: true,
        };
        assert_eq!(
            model::decide(Some(&history), lent, &ask),
            want,
            "D, case {i}"
        );
        let (record, ids) = write::record(&history);
        let (got, why, unbound, _) = door_verdict(&case, (&record, &ids), &ask);
        assert_eq!(got, want, "the door, case {i}: {why}");
        let said: BTreeSet<_> = (model::unbound(&history, lent, &ask).into_iter())
            .map(|(label, k)| (ids[&label].clone(), write::loose(k)))
            .collect();
        assert_eq!(unbound, said, "what isn't bound, case {i}");
        assert_eq!(unbound.is_empty(), want == Refuse, "case {i}: {unbound:?}");
    }
}

/// A lamp Ana lends, whose `glow_level` in `lux` (names no code holds) the group requires and has approved for Bo, 0 to
/// 500, then limited to 300; Ana offers up to 400.
fn lamp() -> (History, Lent) {
    let (verb, unit) = ("glow_level".to_string(), "lux".to_string());
    let propose = |label: &str, at, term| Event::Propose {
        label: label.into(),
        by: "ana".into(),
        writer: Writer::Own,
        at: FOUNDED + at,
        term,
    };
    let yes = |to: &str, at| Event::Answer {
        label: format!("{to}/bo"),
        to: to.into(),
        by: "bo".into(),
        writer: Writer::Own,
        at: FOUNDED + at,
        yes: true,
        because: String::new(),
    };
    let cmd = Cmd {
        lender: write::key("ana"),
        resource: "lamp".into(),
        verb: verb.clone(),
        key: Some(("level".into(), unit.clone(), 0, 500)),
        people: vec![write::key("bo")],
        v: 1,
    };
    let room = Term::Procedure {
        scope: Some(ROOM.into()),
        rule: Rule::Majority,
    };
    let approval = Term::Command {
        cmd,
        spelled: Spelled::One,
        placed: Some(FOUNDED + 301),
    };
    let limit = Term::Limit {
        scope: ROOM.into(),
        thing: Some("lamp".into()),
        members: None,
        most: Some((verb.clone(), 300, unit.clone())),
        at_once: None,
        no_guests: false,
    };
    let history = History {
        people: ["ana", "bo", "cy"].map(person).to_vec(),
        founding: Rule::Majority,
        events: vec![
            propose("room", 100, room),
            yes("room", 200),
            propose("glow", 300, approval),
            yes("glow", 400),
            propose("limit", 500, limit),
            yes("limit", 600),
        ],
    };
    let lent = Lent {
        lender: "ana".into(),
        resource: "lamp".into(),
        verb: verb.clone(),
        unit: unit.clone(),
        most: Some(400),
        at_once: None,
        guests: false,
        requires: true,
        narrows: false,
    };
    (history, lent)
}

/// Replay: a kept decision, written out and read back, gives its verdict again from the record bytes it pins and from
/// nothing else, a refusal and an undetermined answer as a permit does. A later record, a kept decision whose head is
/// gone, an offer byte changed or a refusal rewritten as a permit gives no verdict, never another one.
#[test]
fn a_kept_decision_replays_from_the_bytes_it_pins_and_from_nothing_else() {
    let (history, lent) = lamp();
    let (record, ids) = write::record(&history);
    let bytes = serde_json::to_vec(&record).unwrap();
    let at = FOUNDED + DAY;
    let ask = |who: &str| Ask {
        who: who.into(),
        guest: false,
        verb: "glow_level".into(),
        amount: Some(("level".into(), "lux".into(), 250)),
        at,
        everyone: Some(1),
        ours: Some(1),
        binds: Binds::all(),
    };
    let held = BTreeMap::from([(
        write::GROUP.to_string(),
        (bytes.clone(), Learned::default(), Caution::Light),
    )]);
    let keep = |records: &BTreeMap<String, (Vec<u8>, Learned, Caution)>, who| {
        let lend = write::given(&lent, &ask(who), &ids);
        let decided = replay::decide(&lend, records, &write::sent(&ask(who)), at).unwrap();
        serde_json::to_value(&decided.kept).unwrap()
    };
    let given = BTreeMap::from([(write::GROUP.to_string(), bytes.clone())]);
    let replay = |kept: &serde_json::Value, given: &BTreeMap<String, Vec<u8>>| {
        let kept: replay::Kept = serde_json::from_value(kept.clone()).unwrap();
        replay::replay(&kept, given)
    };
    // Bo permitted, Cy refused, and with no record held, undetermined: each replays as it was decided.
    let permit = keep(&held, "bo");
    let refusal = keep(&held, "cy");
    let unheld = keep(&BTreeMap::new(), "bo");
    assert_eq!(replay(&permit, &given), Ok(k::Decision::Permitted));
    assert_eq!(replay(&refusal, &given), Ok(k::Decision::Refused));
    assert_eq!(
        replay(&unheld, &BTreeMap::new()),
        Ok(k::Decision::Undetermined)
    );
    // A refusal rewritten as a permit: the kernel's judgment of the same inputs differs.
    let text = refusal.to_string();
    assert_eq!(text.matches("\"decision\":\"Refused\"").count(), 1);
    let rewritten = text.replace("\"decision\":\"Refused\"", "\"decision\":\"Permitted\"");
    assert_eq!(
        replay(&serde_json::from_str(&rewritten).unwrap(), &given),
        Err(replay::Unreplayed::Kernel(k::ReplayError::JudgmentChanged))
    );
    // Why the group kept Cy out, rewritten: the kernel's judgment is the same, the group's answer is not.
    assert_eq!(text.matches(r#"{"refused":"unapproved"}"#).count(), 1);
    let blamed = text.replace(
        r#"{"refused":"unapproved"}"#,
        &format!(
            r#"{{"refused":"setting","act":"{}","part":"most"}}"#,
            ids["glow"]
        ),
    );
    assert_eq!(
        replay(&serde_json::from_str(&blamed).unwrap(), &given),
        Err(replay::Unreplayed::Answered(write::GROUP.into()))
    );
    // The record as it stands after a later withdrawal of Bo's approval: not the head read, so no verdict.
    let mut later = history.clone();
    later.events.push(Event::Withdraw {
        label: "end glow".into(),
        of: "glow".into(),
        by: "ana".into(),
        writer: Writer::Own,
        at: at + 60,
    });
    let after = serde_json::to_vec(&write::record(&later).0).unwrap();
    let after = BTreeMap::from([(write::GROUP.to_string(), after)]);
    let not_pinned = Err(replay::Unreplayed::NotPinned(write::GROUP.into()));
    assert_eq!(replay(&permit, &after), not_pinned);
    assert_eq!(replay(&refusal, &after), not_pinned);
    // A kept decision whose head is gone: unreadable with its digest dropped, another context with its read dropped.
    let mut headless = permit.clone();
    headless["read"][write::GROUP]
        .as_object_mut()
        .unwrap()
        .remove("sha256");
    assert!(serde_json::from_value::<replay::Kept>(headless).is_err());
    let mut unread = permit.clone();
    unread["read"] = serde_json::json!({});
    let changed = Err(replay::Unreplayed::Kernel(k::ReplayError::ContextChanged));
    assert_eq!(replay(&unread, &given), changed);
    // One byte of the offer changed, its thing's id, which no ceiling reads: another context.
    let text = permit.to_string();
    assert_eq!(text.matches("\"thing\":\"lamp\"").count(), 1);
    let tampered = text.replace("\"thing\":\"lamp\"", "\"thing\":\"lamq\"");
    assert_eq!(
        replay(&serde_json::from_str(&tampered).unwrap(), &given),
        changed
    );
    // The command kept said to have come with another count than the one judged: another context.
    let text = permit.to_string();
    assert_eq!(text.matches("\"everyone\":1").count(), 1);
    let recounted = text.replace("\"everyone\":1", "\"everyone\":5");
    assert_eq!(
        replay(&serde_json::from_str(&recounted).unwrap(), &given),
        changed
    );
}

/// A key act a carrier keeps without its signature counts for nothing in canon (canon-core `sign::verify`): the
/// fold sets it aside, and the entry says so, never counted. Everything else reads as with no key act at all.
#[test]
fn a_key_act_stripped_of_its_signature_is_said_set_aside_never_counted() {
    let room = Event::Propose {
        label: "room".into(),
        by: "ana".into(),
        writer: Writer::Own,
        at: FOUNDED + 100,
        term: Term::Procedure {
            scope: Some(ROOM.into()),
            rule: Rule::Majority,
        },
    };
    let key = Event::Key {
        label: "key".into(),
        by: "bo".into(),
        at: FOUNDED + 200,
    };
    let history = |events: Vec<Event>| History {
        people: ["ana", "bo", "cy"].map(person).to_vec(),
        founding: Rule::Majority,
        events,
    };
    let (record, ids) = write::record(&history(vec![room.clone(), key]));
    let (plain, _) = write::record(&history(vec![room]));
    let at = FOUNDED + DAY;
    let state = write::state(&record, at);
    let said = (state.entries.iter())
        .map(|e| match &e.reading {
            Reading::SetAside { act, why } => (act.id.to_string(), Some(*why)),
            Reading::Counted { act } => (act.id.to_string(), None),
            r => panic!("{r:?}"),
        })
        .find(|(id, _)| *id == ids["key"]);
    assert_eq!(said, Some((ids["key"].clone(), Some(Aside::Unverified))));
    let unchanged = write::state(&plain, at);
    assert_eq!(state.proposals, unchanged.proposals);
    assert_eq!(state.views, unchanged.views);
    assert!(unreached(&record, [at].into_iter()).is_empty());
}

/// A limit put in a scope nobody in the house holds is never put to the group, though canon agrees it under the
/// house's rule (Ana's yes makes a majority): the state says it took no effect, its entry says so, and on the lent
/// thing the door says it binds nothing, never dropped. A guest it would keep out is let in.
#[test]
fn a_limit_put_outside_the_house_is_said_to_take_no_effect() {
    let outside = |scope: &str| Event::Propose {
        label: "outside".into(),
        by: "bo".into(),
        writer: Writer::Own,
        at: FOUNDED + 100,
        term: Term::Limit {
            scope: scope.into(),
            thing: Some("films".into()),
            members: None,
            most: None,
            at_once: None,
            no_guests: true,
        },
    };
    let history = History {
        people: ["ana", "bo", "cy"].map(person).to_vec(),
        founding: Rule::Majority,
        events: vec![
            outside("lends"),
            Event::Answer {
                label: "outside/ana".into(),
                to: "outside".into(),
                by: "ana".into(),
                writer: Writer::Own,
                at: FOUNDED + 200,
                yes: true,
                because: String::new(),
            },
        ],
    };
    let (record, ids) = write::record(&history);
    let at = FOUNDED + DAY;
    let state = write::state(&record, at);
    let id = &ids["outside"];
    let put = state
        .proposals
        .iter()
        .find(|p| p.act == *id)
        .map(|p| p.state);
    assert_eq!(put, Some(State::NotInEffect(Why::OutsideHouse)));
    let held = (state.views[0].settings.iter()).find(|h| h.act == *id);
    assert_eq!(held.map(|h| h.standing), Some(Standing::Outside));
    let entry = state.entries.iter().find_map(|e| match &e.reading {
        Reading::NoEffect { act, why } if act.id.as_str() == id => Some(*why),
        _ => None,
    });
    assert_eq!(entry, Some(NoEffect::OutsideHouse));
    let lent = Lent {
        lender: "ana".into(),
        resource: "films".into(),
        verb: "use".into(),
        unit: String::new(),
        most: None,
        at_once: None,
        guests: true,
        requires: false,
        narrows: true,
    };
    let ask = Ask {
        who: "jo".into(),
        guest: true,
        verb: "use".into(),
        amount: None,
        at,
        everyone: Some(1),
        ours: Some(1),
        binds: Binds::all(),
    };
    let case = Case {
        history: history.clone(),
        lent: lent.clone(),
        asks: vec![],
        held: true,
    };
    let (got, why, unbound, _) = door_verdict(&case, (&record, &ids), &ask);
    assert_eq!(got, Verdict::Permit, "{why}");
    assert_eq!(unbound, [(id.clone(), door::Part::OutsideHouse)].into());
    assert_eq!(model::decide(Some(&history), &lent, &ask), Verdict::Permit);
    let said = model::unbound(&history, &lent, &ask);
    assert_eq!(said, [("outside".into(), model::Loose::Outside)].into());
}

/// canon's group reader, over each generated history and each playground story at every moment read, reads each room
/// as the fold does but for a closed list of reasons (`institution::Apart`), each checked on the record.
#[test]
fn canon_s_group_reader_reads_each_room_as_the_fold_does_but_for_its_known_gaps() {
    let mut failed = vec![];
    let mut seen: BTreeMap<institution::Apart, usize> = BTreeMap::new();
    let mut check =
        |name: String, record: &group::Record, at: i64| match institution::apart(record, at) {
            Ok(apart) => apart
                .into_iter()
                .for_each(|(_, why)| *seen.entry(why).or_default() += 1),
            Err(e) => failed.push(format!("{name} at {at}:\n{e}")),
        };
    for seed in 0..400 {
        let case = generate(seed, "set", "celsius");
        let (record, _) = write::record(&case.history);
        for ask in &case.asks {
            check(format!("seed {seed}"), &record, ask.at);
            check(
                format!("seed {seed}, unplaced"),
                &institution::unplaced(&record),
                ask.at,
            );
        }
    }
    for told in stories::stories() {
        let (record, _) = write::record(&told.history);
        for &at in &told.moments {
            check(told.name.clone(), &record, at);
            check(
                format!("{}, unplaced", told.name),
                &institution::unplaced(&record),
                at,
            );
        }
    }
    assert!(
        failed.is_empty(),
        "{} differ:\n{}",
        failed.len(),
        failed.join("\n=====\n")
    );
    // Every reason in the list is met: none is kept for a gap the records no longer show.
    eprintln!("apart: {seen:?}");
    assert_eq!(seen.len(), institution::Apart::ALL.len(), "{seen:?}");
}

/// A setting's room is in its words and in its author's placement in the same second, alike. Placed elsewhere, it is
/// set aside with its placement; unplaced, it reads by its words, whatever others placed; a record placing none reads
/// as it always did; and a placement written later moves nothing.
#[test]
fn a_settings_room_is_its_words_and_its_authors_placement_alike() {
    let limit = |label: &str, by: &str, at: i64| Event::Propose {
        label: label.into(),
        by: by.into(),
        writer: Writer::Own,
        at: FOUNDED + at,
        term: Term::Limit {
            scope: ROOM.into(),
            thing: Some("oven".into()),
            members: None,
            most: None,
            at_once: Some(1),
            no_guests: false,
        },
    };
    let yes = |to: &str, by: &str, at: i64| Event::Answer {
        label: format!("{to}/{by}"),
        to: to.into(),
        by: by.into(),
        writer: Writer::Own,
        at: FOUNDED + at,
        yes: true,
        because: String::new(),
    };
    let room = Event::Propose {
        label: "room".into(),
        by: "ana".into(),
        writer: Writer::Own,
        at: FOUNDED + 100,
        term: Term::Procedure {
            scope: Some(ROOM.into()),
            rule: Rule::Majority,
        },
    };
    let history = |first: i64, second: i64| History {
        people: ["ana", "bo", "cy"].map(person).to_vec(),
        founding: Rule::Majority,
        events: vec![
            room.clone(),
            yes("room", "bo", 200),
            limit("a", "ana", first),
            yes("a", "bo", first + 100),
            limit("b", "bo", second),
            yes("b", "cy", second + 100),
        ],
    };
    let at = FOUNDED + DAY;
    // Each entry renumbered in its writer's order, as a carrier would hand the record over.
    let rebuilt = |record: &group::Record, entries: Vec<group::Entry>| {
        let mut seq: BTreeMap<String, u64> = BTreeMap::new();
        let entries = (entries.into_iter().enumerate())
            .map(|(i, e)| {
                let n = seq.entry(e.actor.clone()).or_default();
                *n += 1;
                group::Entry {
                    id: format!("e{i}"),
                    seq: *n,
                    ..e
                }
            })
            .collect();
        group::Record {
            entries,
            ..record.clone()
        }
    };
    let placing = |e: &group::Entry, id: &str| {
        let act = &e.payload.as_ref().unwrap()["act"];
        act["op"] == "scoped" && act["commitment"] == id
    };
    let read = |record: &group::Record, id: &str| {
        let state = write::state(record, at);
        let entry = (state.entries.iter()).find_map(|e| match &e.reading {
            Reading::SetAside { act, why } if act.id.as_str() == id => Some(Some(*why)),
            Reading::Counted { act } if act.id.as_str() == id => Some(None),
            _ => None,
        });
        let put = state
            .proposals
            .iter()
            .find(|p| p.act == id)
            .map(|p| p.state);
        (entry.flatten(), put)
    };
    let (native, ids) = write::record(&history(300, 400));
    let b = ids["b"].as_str();
    assert_eq!(read(&native, b), (None, Some(State::Agreed)));
    // B placed in another room than its words name: set aside, its placement too, and A stands as before.
    let mut elsewhere = native.entries.clone();
    for e in elsewhere.iter_mut().filter(|e| placing(e, b)) {
        e.payload.as_mut().unwrap()["act"]["scope"] = "house.lends".into();
    }
    let elsewhere = rebuilt(&native, elsewhere);
    assert_eq!(read(&elsewhere, b), (Some(Aside::PlacedElsewhere), None));
    let state = write::state(&elsewhere, at);
    let aside = |r: &Reading| {
        matches!(
            r,
            Reading::SetAside {
                why: Aside::PlacedElsewhere,
                ..
            }
        )
    };
    assert_eq!(
        state.entries.iter().filter(|e| aside(&e.reading)).count(),
        2
    );
    assert_eq!(read(&elsewhere, &ids["a"]), read(&native, &ids["a"]));
    // Ana's A placed, then Bo's B unplaced: B still counts by its words. Placing one's own setting never sets aside
    // another's; a writer can void only their own, as with a retraction.
    let unplaced = (native.entries.iter())
        .filter(|e| !placing(e, b))
        .cloned()
        .collect();
    let unplaced = rebuilt(&native, unplaced);
    assert_eq!(read(&unplaced, b), (None, Some(State::Agreed)));
    assert_eq!(read(&unplaced, &ids["a"]), read(&native, &ids["a"]));
    assert!(unreached(&unplaced, [at].into_iter()).is_empty());
    // A record placing no setting reads exactly as the same record placed.
    let scoped = |e: &group::Entry| e.payload.as_ref().unwrap()["act"]["op"] == "scoped";
    let legacy = rebuilt(
        &native,
        native
            .entries
            .iter()
            .filter(|e| !scoped(e))
            .cloned()
            .collect(),
    );
    let (was, is) = (write::state(&native, at), write::state(&legacy, at));
    assert_eq!(was.proposals, is.proposals);
    assert_eq!(was.views, is.views);
    // B's author placing it in another room a day later moves nothing: only the placement written with it counts.
    let mut later = native.entries.clone();
    let mut moved = later.iter().find(|e| placing(e, b)).unwrap().clone();
    moved.ts_unix += DAY / 2;
    moved.payload.as_mut().unwrap()["act"]["scope"] = "house.lends".into();
    later.push(moved);
    let later = rebuilt(&native, later);
    assert_eq!(read(&later, b), (None, Some(State::Agreed)));
}
