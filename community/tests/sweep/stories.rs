//! The playground's stories (house-playground `scenarios/`, bundled in stories.json), each read as a named history:
//! the same people, procedures and events, its terms written in the group-setting form. A filing put off is the
//! proposal written when it is filed: the voted words are the filing, and an answer given before them answers nothing
//! yet (dated before the filing, it would count for nothing either way). Guests' requests are the capacity door's, not
//! this one's, so they are left out.
use super::story::*;
use serde_json::Value as Json;
use std::collections::BTreeMap;

/// The room a house opts in to narrowing its lends in.
pub const LENDS: &str = "house.lends";

/// One story as a history, its lends, its members' requests, and the moments it is read at.
pub struct Told {
    pub name: String,
    pub history: History,
    pub lends: BTreeMap<String, Lent>,
    /// Each request, with the lend it is sent to.
    pub asks: Vec<(String, Ask)>,
    pub moments: Vec<i64>,
}

/// Seconds after the story's start: a number, or text like "2d 4h".
fn when(v: &Json) -> i64 {
    if let Some(n) = v.as_i64() {
        return n;
    }
    let (mut total, mut num) = (0, String::new());
    for c in v.as_str().unwrap().chars() {
        match c {
            '0'..='9' | '-' => num.push(c),
            'w' | 'd' | 'h' | 'm' | 's' => {
                let unit = match c {
                    'w' => 7 * DAY,
                    'd' => DAY,
                    'h' => 3_600,
                    'm' => 60,
                    _ => 1,
                };
                total += num.parse::<i64>().unwrap() * unit;
                num.clear();
            }
            _ => {}
        }
    }
    total
}

fn rule(v: &Json) -> Rule {
    match v["rule"].as_str().unwrap() {
        "majority" => Rule::Majority,
        "unanimous" => Rule::Unanimous,
        "consent" => Rule::Consent {
            days: v["days"].as_i64().unwrap(),
        },
        "threshold" => Rule::Threshold {
            approve: v["approve"].as_u64().unwrap() as usize,
            block: v["block"].as_u64().unwrap() as usize,
        },
        other => panic!("a procedure the stories don't use: {other}"),
    }
}

/// What a story's `set` on `lend` says, in the lends' room.
fn term(set: &Json, lend: Option<&str>) -> Term {
    let thing = lend.map(String::from);
    match set.get("at_once") {
        Some(Json::String(s)) => Term::Unreadable {
            scope: LENDS.into(),
            thing,
            at_once: s.clone(),
        },
        n => Term::Limit {
            scope: LENDS.into(),
            thing,
            members: (set.get("members").and_then(Json::as_array))
                .map(|m| m.iter().map(|n| n.as_str().unwrap().to_string()).collect()),
            most: None,
            at_once: n.and_then(Json::as_u64).map(|n| n as u16),
            no_guests: set.get("guests") == Some(&Json::Bool(false)),
        },
    }
}

pub fn stories() -> Vec<Told> {
    let all: Vec<Json> = serde_json::from_str(include_str!("stories.json")).unwrap();
    all.iter().map(told).collect()
}

fn told(s: &Json) -> Told {
    let start = FOUNDED;
    let at = |v: &Json| start + when(v);
    let people = (s["people"].as_array().unwrap().iter())
        .map(|p| Person {
            name: p["key"].as_str().unwrap().into(),
            joined: p.get("joined").map(at),
            left: p.get("left").map(at),
        })
        .collect();
    let mut events: Vec<(usize, &Json)> =
        s["events"].as_array().unwrap().iter().enumerate().collect();
    events.sort_by_key(|(i, e)| (when(&e["at"]), *i));
    let mut out = vec![];
    let mut later: BTreeMap<String, (String, Term)> = BTreeMap::new();
    let mut answers: Vec<(String, String, String)> = vec![];
    let mut rooms = 0;
    for (i, e) in events {
        let t = at(&e["at"]) + e.get("clock_ahead").map_or(0, when);
        let who = e["who"].as_str().map(String::from);
        let label = |k: &str| e[k].as_str().unwrap().to_string();
        match e["do"].as_str().unwrap() {
            "opt_in" => {
                rooms += 1;
                let id = (e["id"].as_str().map(String::from)).unwrap_or_else(|| match rooms {
                    1 => "opt in".into(),
                    n => format!("opt in {n}"),
                });
                out.push(Event::Propose {
                    label: id,
                    by: who.unwrap(),
                    writer: Writer::Own,
                    at: t,
                    term: Term::Procedure {
                        scope: Some(LENDS.into()),
                        rule: rule(&e["procedure"]),
                    },
                });
            }
            "propose" => {
                let term = term(&e["set"], e["lend"].as_str());
                if e["file_later"].as_bool() == Some(true) {
                    later.insert(label("id"), (who.unwrap(), term));
                } else {
                    out.push(Event::Propose {
                        label: label("id"),
                        by: who.unwrap(),
                        writer: Writer::Own,
                        at: t,
                        term,
                    });
                }
            }
            "file" => {
                let (by, term) = later.remove(&label("rule")).unwrap();
                out.push(Event::Propose {
                    label: label("rule"),
                    by: who.unwrap_or(by),
                    writer: Writer::Own,
                    at: t,
                    term,
                });
            }
            "agree" | "object" => {
                let (to, by) = (label("to"), who.unwrap());
                if later.contains_key(&to) {
                    continue;
                }
                let id = format!("{to}/{by}/{i}");
                answers.push((id.clone(), to.clone(), by.clone()));
                out.push(Event::Answer {
                    label: id,
                    to,
                    by,
                    writer: Writer::Own,
                    at: t,
                    yes: e["do"] == "agree",
                    because: e["because"].as_str().unwrap_or_default().into(),
                });
            }
            "take_back" => {
                let (to, by) = (label("to"), who.unwrap());
                let Some((id, ..)) = (answers.iter().rev()).find(|(_, t, b)| *t == to && *b == by)
                else {
                    continue;
                };
                out.push(Event::TakeBack {
                    answer: id.clone(),
                    by,
                    at: t,
                });
            }
            "remove" => out.push(Event::Withdraw {
                label: label("id"),
                of: label("rule"),
                by: who.unwrap(),
                writer: Writer::Own,
                at: t,
            }),
            "replace" => out.push(Event::Replace {
                label: label("id"),
                of: label("rule"),
                by: who.unwrap(),
                at: t,
                term: term(&e["set"], e["lend"].as_str()),
            }),
            other => panic!("a step the stories don't use: {other}"),
        }
    }
    let founding = rule(&s["first_rule"]);
    let now = at(&s["now"]);
    let lends = (s["lends"].as_array().unwrap().iter())
        .map(|l| {
            let name = l["name"].as_str().unwrap().to_string();
            let lent = Lent {
                lender: l["lender"].as_str().unwrap().into(),
                resource: name.clone(),
                verb: "use".into(),
                unit: String::new(),
                most: None,
                at_once: l["limit"].as_u64().map(|n| n as u16),
                guests: l["guests"].as_bool().unwrap_or(true),
                requires: false,
                narrows: true,
            };
            (name, lent)
        })
        .collect();
    let asks = (s["requests"].as_array().unwrap().iter())
        .map(|r| {
            // A story says how many are using it through the house before this one: one house, so everyone too.
            let with = r["using"].as_u64().map(|n| n as u32 + 1);
            let ask = Ask {
                who: r["who"].as_str().unwrap().into(),
                guest: r["guest"].as_bool() == Some(true),
                verb: "use".into(),
                amount: None,
                at: now,
                everyone: with,
                ours: with,
                binds: Binds::all(),
            };
            (r["lend"].as_str().unwrap().to_string(), ask)
        })
        .collect();
    let mut moments = vec![now];
    for x in s["expect"].as_array().unwrap() {
        moments.extend(x.get("at").or(x.get("by")).map(at));
    }
    Told {
        name: s["name"].as_str().unwrap().into(),
        history: History {
            people,
            founding,
            events: out,
        },
        lends,
        asks,
        moments,
    }
}
