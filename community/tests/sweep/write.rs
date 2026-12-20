//! A story written as a group's record, as a carrier hands it over, and the door's question for one ask: E, the
//! encoding, beside the model's plain reading.
use super::story::*;
use canon_core::{Act, ActKind};
use ed25519_dalek::SigningKey;
use eudoxia as k;
use eudoxia_community::group::{
    self, COMMANDS, Caution, Command, Declared, Entry, GroupState, Key, Learned, Limit, Offer,
    Record, Setting, Span, ThingId, Value,
    door::{self, Comes, Lend, Sent, Stated, Using},
};
use serde_json::{Value as Json, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub const GROUP: &str = "g";
const APP: &str = "rules";

pub fn key(name: &str) -> String {
    format!("{name}-key")
}

/// The key the door authenticates for `name`: the record's identity table, one entry per person.
pub fn principal(name: &str) -> k::Principal {
    let seed: [u8; 32] = Sha256::digest(name.as_bytes()).into();
    k::Principal::new(SigningKey::from_bytes(&seed).verifying_key().to_bytes()).unwrap()
}

fn rule(r: Rule) -> Json {
    match r {
        Rule::Majority => json!({"rule": "majority"}),
        Rule::Unanimous => json!({"rule": "unanimous"}),
        Rule::Threshold { approve, block } => {
            json!({"rule": "threshold", "approve": approve, "block": block})
        }
        Rule::Consent { days } => json!({"rule": "consent", "days": days}),
    }
}

pub fn command(c: &Cmd) -> Command {
    Command {
        key: (c.key.as_ref()).map(|(name, unit, min, max)| Key {
            max: *max,
            min: *min,
            name: name.clone(),
            unit: unit.clone(),
        }),
        lender: c.lender.clone(),
        names: vec![],
        people: c.people.iter().cloned().collect(),
        resource: c.resource.clone(),
        v: c.v,
        verb: c.verb.clone(),
    }
}

/// The words a term is voted in: its one form, or (for an approval spelled otherwise) a space after its first colon.
fn text(t: &Term) -> String {
    match t {
        Term::Command { cmd, spelled, .. } => {
            let one = Setting {
                scope: Some(COMMANDS.into()),
                value: Value::Command(command(cmd)),
            }
            .text();
            match spelled {
                Spelled::One => one,
                Spelled::Other => one.replacen(':', ": ", 1),
                Spelled::Reordered => {
                    let mut people = cmd.people.clone();
                    match people.len() {
                        0 => unreachable!("no one to reorder"),
                        1 => people.push(people[0].clone()),
                        _ => people.reverse(),
                    }
                    let sorted = serde_json::to_string(&command(cmd).people).unwrap();
                    one.replacen(&sorted, &serde_json::to_string(&people).unwrap(), 1)
                }
            }
        }
        Term::Limit {
            scope,
            thing,
            members,
            most,
            at_once,
            no_guests,
        } => Setting {
            scope: Some(scope.clone()),
            value: Value::Limit(Limit {
                thing: thing.clone().map(ThingId),
                at_once: at_once.and_then(std::num::NonZeroU16::new),
                no_guests: *no_guests,
                members: (members.as_ref()).map(|m| m.iter().map(|n| key(n)).collect()),
                most: (most.iter())
                    .map(|(verb, n, unit)| {
                        let amount = group::Amount {
                            value: *n,
                            unit: unit.clone(),
                        };
                        (verb.clone(), amount)
                    })
                    .collect(),
                until: None,
            }),
        }
        .text(),
        // Written as a page with a mistyped value would: the limit's own form with its number as text.
        Term::Unreadable {
            scope,
            thing,
            at_once,
        } => text(&Term::Limit {
            scope: scope.clone(),
            thing: thing.clone(),
            members: None,
            most: None,
            at_once: Some(1),
            no_guests: false,
        })
        .replacen("\"at_once\":1", &format!("\"at_once\":{at_once:?}"), 1),
        Term::Procedure { .. } => unreachable!("a procedure is a ratification, not words"),
    }
}

/// The entries written so far, each act's id by its label, and each signer's place in its own order.
#[derive(Default)]
struct Out {
    ids: BTreeMap<String, String>,
    entries: Vec<Entry>,
    seq: BTreeMap<String, u64>,
}

impl Out {
    fn push(&mut self, by: &str, writer: &Writer, at: i64, act: Json, label: Option<&str>) {
        let speaks = match writer {
            Writer::For(name) => name.as_str(),
            _ => by,
        };
        let kind: ActKind = serde_json::from_value(act.clone()).unwrap();
        let id = Act::new(kind, at, format!("human:{}", key(speaks)))
            .id
            .to_string();
        let (actor, person_key, on_behalf_of) = match writer {
            Writer::Own => (key(by), Some(key(by)), None),
            Writer::Agent => (format!("{by}-agent"), Some(key(by)), None),
            Writer::NoKey => (format!("{by}-device"), None, None),
            Writer::For(name) => (key(by), Some(key(by)), Some(name.clone())),
        };
        let n = self.seq.entry(actor.clone()).or_default();
        *n += 1;
        self.entries.push(Entry {
            id: format!("e{}", self.entries.len()),
            actor,
            person: by.into(),
            person_key,
            seq: *n,
            ts_unix: at,
            corrects: None,
            voided: false,
            payload: Some(json!({"app": APP, "kind": "act", "act": act, "refs": 2})),
            on_behalf_of,
        });
        if let Some(l) = label {
            self.ids.insert(l.to_string(), id);
        }
    }
}

impl Out {
    /// A setting's room as canon places it: by its writer, in the same second, in the room its words name.
    fn place(&mut self, by: &str, writer: &Writer, at: i64, label: &str, term: &Term) {
        let (Term::Limit { scope, .. } | Term::Unreadable { scope, .. }) = term else {
            unreachable!("only a setting's words name a room")
        };
        let act = json!({"op": "scoped", "commitment": self.ids[label], "scope": scope});
        self.push(by, writer, at, act, None);
    }
}

/// The record a story's history makes, each event an entry of its writer's in the history's order, and each act's id
/// by its label.
pub fn record(h: &History) -> (Record, BTreeMap<String, String>) {
    let mut out = Out::default();
    let founder = &h.people[0].name;
    let founding =
        json!({"op": "ratification", "text": "How we decide.", "rule": rule(h.founding)});
    out.push(founder, &Writer::Own, FOUNDED, founding, Some("founding"));
    for e in &h.events {
        let w = e.writer();
        match e {
            Event::Propose {
                label,
                by,
                at,
                term,
                ..
            } => match term {
                Term::Procedure { scope, rule: r } => {
                    let mut act = json!({"op": "ratification", "text": "How we decide here.", "rule": rule(*r)});
                    if let Some(s) = scope {
                        act["scope"] = json!(s);
                    }
                    out.push(by, &w, *at, act, Some(label));
                }
                Term::Command { placed, .. } => {
                    out.push(
                        by,
                        &w,
                        *at,
                        json!({"op": "assert", "text": text(term)}),
                        Some(label),
                    );
                    if let Some(p) = placed {
                        let id = out.ids[label].clone();
                        let act = json!({"op": "scoped", "commitment": id, "scope": COMMANDS});
                        out.push(by, &w, *p, act, None);
                    }
                }
                Term::Limit { .. } | Term::Unreadable { .. } => {
                    out.push(
                        by,
                        &w,
                        *at,
                        json!({"op": "assert", "text": text(term)}),
                        Some(label),
                    );
                    out.place(by, &w, *at, label, term);
                }
            },
            Event::Answer {
                label,
                to,
                by,
                at,
                yes,
                because,
                ..
            } => {
                let pull = if *yes { "toward" } else { "against" };
                let act = json!({"op": "position", "about": out.ids[to], "pull": pull, "because": because});
                out.push(by, &w, *at, act, Some(label));
            }
            Event::TakeBack { answer, by, at } => {
                let act = json!({"op": "revert", "targets": [out.ids[answer]], "rationale": "I take it back."});
                out.push(by, &w, *at, act, None);
            }
            Event::Withdraw {
                label, of, by, at, ..
            } => {
                let act =
                    json!({"op": "retract", "target": out.ids[of], "rationale": "Withdrawn."});
                out.push(by, &w, *at, act, Some(label));
            }
            Event::Replace {
                label,
                of,
                by,
                at,
                term,
            } => {
                let act = json!({"op": "supersede", "old": [out.ids[of]], "text": text(term)});
                out.push(by, &w, *at, act, Some(label));
                out.place(by, &w, *at, label, term);
            }
            // A real key, its act's envelope (and so its signature) gone as a carrier keeps it.
            Event::Key { label, by, at } => {
                let key = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIAhBEC1SeADABEZM6+h800BS4f3kJ9S20Dc+V7nkEB7x";
                out.push(
                    by,
                    &w,
                    *at,
                    json!({"op": "key", "keys": [key]}),
                    Some(label),
                );
            }
        }
    }
    let spans = (h.people.iter())
        .map(|p| Span {
            person: p.name.clone(),
            joined: p.joined,
            left: p.left,
            person_key: key(&p.name),
        })
        .collect();
    let record = Record {
        group: GROUP.into(),
        app: APP.into(),
        entries: out.entries,
        spans,
        gaps: vec![],
    };
    (record, out.ids)
}

pub fn state(record: &Record, at: i64) -> GroupState {
    group::fold(record, at, &Learned::default(), Caution::Light).0
}

/// The lend as its lender declared it.
pub fn lend(l: &Lent) -> Lend {
    let declared = match l.unit.as_str() {
        "" => Declared::NoAmount,
        unit => Declared::Amount {
            unit: unit.into(),
            most: l.most,
        },
    };
    let ops = BTreeMap::from([(l.verb.clone(), declared)]);
    let on = |yes: bool| -> BTreeSet<String> {
        if yes {
            [GROUP.to_string()].into()
        } else {
            BTreeSet::new()
        }
    };
    Lend {
        lender: key(&l.lender),
        resource: l.resource.clone(),
        offer: Offer {
            thing: ThingId(l.resource.clone()),
            at_once: l.at_once.and_then(std::num::NonZeroU16::new),
            guests: l.guests,
            ops,
        },
        requires: on(l.requires),
        narrows: on(l.narrows),
    }
}

/// The kind the door tells apart, for the story's.
pub fn kind(k: Kind) -> door::Kind {
    match k {
        Kind::AtOnce => door::Kind::AtOnce,
        Kind::NoGuests => door::Kind::NoGuests,
        Kind::Members => door::Kind::Members,
        Kind::Most => door::Kind::Most,
    }
}

/// The part the door tells apart, for a limit's kind, or none for a limit that can't be read.
pub fn part(k: Option<Kind>) -> door::Part {
    k.map_or(door::Part::Unreadable, |k| kind(k).into())
}

/// A part the model leaves unbound, as the door says it.
pub fn loose(l: super::model::Loose) -> door::Part {
    match l {
        super::model::Loose::Part(k) => part(k),
        super::model::Loose::Outside => door::Part::OutsideHouse,
    }
}

/// What keeps a use out of a group, as the door says it, its labels by `ids`.
pub fn refused(w: super::model::Why, ids: &BTreeMap<String, String>) -> door::Refused {
    match w {
        super::model::Why::Unapproved => door::Refused::Unapproved,
        super::model::Why::Part(label, k) => door::Refused::Setting {
            act: ids[&label].clone(),
            part: part(k),
        },
    }
}

/// What the door is told the group's layer binds on `a`: as stated, its labels by `ids`, or svrngs's choice read from
/// `record` at its moment.
pub fn binds(
    a: &Ask,
    lent: &Lent,
    record: &Record,
    ids: &BTreeMap<String, String>,
) -> Option<door::Binds> {
    match &a.binds {
        Binds::Unsaid => None,
        Binds::Stated { kinds, labels } => Some(door::Binds {
            kinds: kinds.iter().map(|k| kind(*k)).collect(),
            acts: labels.iter().filter_map(|l| ids.get(l).cloned()).collect(),
        }),
        Binds::Svrngs { handed } => {
            let comes = if a.guest { Comes::Guest } else { Comes::Member };
            let handed = handed.iter().map(|k| kind(*k)).collect();
            Some(super::svrngs::binds(
                &state(record, a.at),
                &lend(lent),
                comes,
                &handed,
            ))
        }
    }
}

/// The command `a` as sent, the group's layer binding `binds`.
pub fn sent(a: &Ask, binds: Option<door::Binds>) -> Sent {
    Sent {
        person: key(&a.who),
        principal: principal(&a.who),
        comes: if a.guest { Comes::Guest } else { Comes::Member },
        using: Using {
            everyone: a.everyone,
            ours: (a.ours.iter()).map(|n| (GROUP.to_string(), *n)).collect(),
        },
        verb: a.verb.clone(),
        amount: (a.amount.as_ref()).map(|(name, unit, value)| Stated {
            name: name.clone(),
            unit: unit.clone(),
            value: *value,
        }),
        binds: binds.map(|b| (GROUP.to_string(), b)).into_iter().collect(),
    }
}
