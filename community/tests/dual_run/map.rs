//! Frozen inputs, re-encoded (lean plan §3.6): a 3-act lend rule (a pinned commitment, its placement in the room, its
//! value) becomes one proposal carrying its setting, scoped to the room it was placed in; every reference to it follows
//! it. Everything else is the frozen input's own act. An input this cannot carry over without changing what it says is
//! refused with why, never guessed.
use canon_core::{Act, ActKind};
use eudoxia::canon::pin;
use eudoxia_community::group::{
    self, Active, Amount, Asked, Declared, Job, Limit, Offer, Seat, Setting, Starts, Takes,
    ThingId, Together, Use, Value, Who,
};
use eudoxia_community::lend::house::LEND_TERMS;
use serde_json::{Map, Value as Json, json};
use std::collections::{BTreeMap, BTreeSet};

pub type Why = String;

/// A frozen rule: its commitment, value and when it was filed under the old encoding.
struct Rule {
    act: Act,
    body: Map<String, Json>,
    filed: i64,
    replaces: Vec<String>,
}

/// Old ids to new, and the acts the old encoding needed that the new one doesn't.
pub struct Mapper {
    pub ids: BTreeMap<String, String>,
    drop: BTreeSet<String>,
    rules: BTreeMap<String, Rule>,
    room: String,
    /// The thing a value by name stands for, when the question names none.
    by_name: Option<String>,
    /// The rules each rule's yeses are copied to (a joint office's `together`).
    with: BTreeMap<String, Vec<Act>>,
}

fn thing_of(t: &Json) -> ThingId {
    ThingId(format!(
        "{}/{}",
        t["owner"].as_str().unwrap_or(""),
        t["id"].as_str().unwrap_or("")
    ))
}

impl Mapper {
    /// Reads every rule in `acts` (and the unsure readings), for `question`, under `room`.
    pub fn new(
        acts: &[Act],
        room: &str,
        question: &Json,
        boundary: Option<i64>,
    ) -> Result<Self, Why> {
        let by_name = match question.get("thing") {
            Some(t) if !t.is_null() => None,
            _ => question["lend"].as_str().map(String::from),
        };
        let mut m = Mapper {
            ids: BTreeMap::new(),
            drop: BTreeSet::new(),
            rules: BTreeMap::new(),
            room: room.into(),
            by_name,
            with: BTreeMap::new(),
        };
        let pinned = |a: &Act| -> Option<(String, Vec<String>)> {
            let (p, old) = match &a.kind {
                ActKind::Assert {
                    source: Some(s), ..
                } => (s.clone(), vec![]),
                ActKind::Supersede { rationale, old, .. } => (
                    rationale.clone(),
                    old.iter().map(|o| o.to_string()).collect(),
                ),
                _ => return None,
            };
            p.starts_with(&format!("{LEND_TERMS}:sha256:"))
                .then_some((p, old))
        };
        for c in acts {
            let Some((p, replaces)) = pinned(c) else {
                continue;
            };
            let id = c.id.to_string();
            let value = acts.iter().find(|v| matches!(&v.kind, ActKind::Annotation { kind, body }
                if kind == LEND_TERMS && body.get("about").and_then(Json::as_str) == Some(&id) && pin(LEND_TERMS, body) == p));
            let Some(value) = value else {
                return Err(
                    "3-act encoding: a rule whose pinned value is missing or another".into(),
                );
            };
            let ActKind::Annotation { body, .. } = &value.kind else {
                unreachable!()
            };
            let placed = acts
                .iter()
                .filter(|s| {
                    matches!(&s.kind, ActKind::Scoped { commitment, scope }
                if commitment.as_str() == id && scope.as_str() == room)
                        && s.actor == c.actor
                })
                .map(|s| s.ts_unix)
                .min();
            // Filed when placed with its value; written by when the room was agreed, never counted: filed then.
            let filed = match boundary {
                Some(b) if c.ts_unix <= b => c.ts_unix,
                _ => placed
                    .map_or(i64::MAX, |p| p.max(c.ts_unix))
                    .max(value.ts_unix),
            };
            m.drop.insert(value.id.to_string());
            let mut body = body.clone();
            body.remove("about");
            m.rules.insert(
                id,
                Rule {
                    act: c.clone(),
                    body,
                    filed,
                    replaces,
                },
            );
        }
        for a in acts {
            match &a.kind {
                ActKind::Scoped { commitment, .. } if m.rules.contains_key(commitment.as_str()) => {
                    m.drop.insert(a.id.to_string());
                }
                ActKind::Annotation { kind, .. } if kind == LEND_TERMS => {
                    m.drop.insert(a.id.to_string());
                }
                _ => {}
            }
        }
        // A rule never placed in the room never counted: it is left out.
        let unplaced: Vec<String> = m
            .rules
            .iter()
            .filter(|(_, r)| r.filed == i64::MAX)
            .map(|(k, _)| k.clone())
            .collect();
        for k in unplaced {
            m.drop.insert(k.clone());
            m.rules.remove(&k);
        }
        // New ids in the order the new proposals are filed: a seat names its job's, a replacement its predecessors'.
        let mut order: Vec<(i64, String)> =
            m.rules.iter().map(|(k, r)| (r.filed, k.clone())).collect();
        order.sort();
        for (_, k) in &order {
            let r = &m.rules[k];
            let setting = m.setting(&r.body)?;
            let text = match setting {
                Ok(s) => s.text(),
                Err(raw) => format!("{}{}", group::SETTING, raw),
            };
            let kind = if r.replaces.is_empty() {
                json!({"op":"assert","text":text})
            } else {
                let old: Vec<String> = r
                    .replaces
                    .iter()
                    .map(|o| m.ids.get(o).cloned().unwrap_or(o.clone()))
                    .collect();
                json!({"op":"supersede","text":text,"old":old,"rationale":""})
            };
            let new = Act::new(
                serde_json::from_value(kind).unwrap(),
                r.filed,
                r.act.actor.clone(),
            );
            m.ids.insert(k.clone(), new.id.to_string());
        }
        m.joint(&order)?;
        // Every other act naming one re-encoded follows it, in time order, so an answer to a removal follows the
        // removal.
        let mut rest: Vec<&Act> = acts
            .iter()
            .filter(|a| !m.rules.contains_key(a.id.as_str()))
            .collect();
        rest.sort_by_key(|a| a.ts_unix);
        for _ in 0..2 {
            for a in &rest {
                if let Some(n) = m.act(a).first().filter(|n| n.id != a.id) {
                    m.ids.insert(a.id.to_string(), n.id.to_string());
                }
            }
        }
        Ok(m)
    }

    /// Offices written before alternatives (no `grant`) that keep the same operation on the same thing grant it only
    /// all together: one `together` beside the latest of them, carried by the same yeses.
    fn joint(&mut self, order: &[(i64, String)]) -> Result<(), Why> {
        let mut by_op: BTreeMap<_, Vec<(String, String)>> =
            BTreeMap::<(Option<ThingId>, String), _>::new();
        for (_, k) in order {
            let b = &self.rules[k].body;
            let Some(o) = b.get("office") else { continue };
            if o.get("grant").and_then(Json::as_str) == Some("alone") {
                continue;
            }
            let thing = self.thing(b)?;
            for op in o["operations"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Json::as_str)
            {
                let role = o["role"].as_str().unwrap_or_default().to_string();
                by_op
                    .entry((thing.clone(), op.into()))
                    .or_default()
                    .push((k.clone(), role));
            }
        }
        for ((thing, op), offices) in by_op {
            let jobs: BTreeSet<String> = offices.iter().map(|(_, role)| role.clone()).collect();
            if jobs.len() < 2 {
                continue;
            }
            let (last, _) = offices.last().unwrap().clone();
            let r = &self.rules[&last];
            let s = Setting {
                scope: Some(self.room.clone()),
                value: Value::Together(Together { thing, op, jobs }),
            };
            let a = Act::new(
                serde_json::from_value(json!({"op":"assert","text":s.text()})).unwrap(),
                r.filed,
                r.act.actor.clone(),
            );
            self.with.entry(last).or_default().push(a);
        }
        Ok(())
    }

    fn thing(&self, b: &Map<String, Json>) -> Result<Option<ThingId>, Why> {
        match (
            b.get("thing"),
            b.get("lend").and_then(Json::as_str),
            &self.by_name,
        ) {
            (Some(t), ..) if self.by_name.is_none() => Ok(Some(thing_of(t))),
            (Some(_), ..) => Err(
                "a value naming a thing, asked of a lend with no id: every offer now carries one"
                    .into(),
            ),
            (None, None, _) => Ok(None),
            (None, Some(n), Some(_)) => Ok(Some(ThingId(n.into()))),
            (None, Some(_), None) => {
                Err("a value by name, asked of a thing by id: name-wide settings retired".into())
            }
        }
    }

    /// A rule's value as a setting, or (Err(Ok)) the raw JSON of one this build can't read, its thing mapped.
    fn setting(&self, b: &Map<String, Json>) -> Result<Result<Setting, String>, Why> {
        let thing = self.thing(b)?;
        let scope = Some(self.room.clone());
        let known = [
            "lend", "thing", "at_once", "guests", "members", "office", "ceiling", "appoint",
            "together",
        ];
        let mut whole = b.clone();
        whole.insert("about".into(), json!(""));
        let strict =
            serde_json::from_value::<eudoxia_community::lend::house::Terms>(Json::Object(whole))
                .is_err();
        if strict
            || b.keys().any(|k| {
                !known.contains(&k.as_str()) && !matches!(k.as_str(), "longest" | "guest_slots")
            })
        {
            let mut raw = b.clone();
            raw.insert("thing".into(), json!(thing));
            return Ok(Err(
                json!({"scope": scope, "value": {"limit": raw}}).to_string()
            ));
        }
        if b.get("longest").is_some_and(|v| !v.is_null())
            || b.get("guest_slots").is_some_and(|v| !v.is_null())
        {
            return Err("a value narrowing longest or guest_slots: fields the lean layer has no counterpart for".into());
        }
        let value = if let Some(o) = b.get("office") {
            if o.get("takes_up")
                .is_some_and(|t| !t.is_null() && t != "with_each_change" && t != "holding")
            {
                return Ok(Err(json!({"scope": scope, "value": {"job": o}}).to_string()));
            }
            Value::Job(Job {
                thing,
                name: o["role"].as_str().unwrap_or_default().into(),
                may: serde_json::from_value(o["operations"].clone()).map_err(|e| e.to_string())?,
                starts: serde_json::from_value(o["takes_effect"].clone())
                    .unwrap_or(Starts::OnDecision),
                takes: if o.get("takes_up").and_then(Json::as_str) == Some("holding") {
                    Takes::Held
                } else {
                    Takes::Named
                },
            })
        } else if let Some(a) = b.get("appoint") {
            let under = a["under"].as_str().unwrap_or_default();
            Value::Seat(Seat {
                job: self.ids.get(under).cloned().unwrap_or(under.into()),
                member: a["member"].as_str().unwrap_or_default().into(),
            })
        } else if let Some(t) = b.get("together") {
            Value::Together(Together {
                thing,
                op: t["operation"].as_str().unwrap_or_default().into(),
                jobs: serde_json::from_value(t["roles"].clone()).map_err(|e| e.to_string())?,
            })
        } else {
            let mut most = BTreeMap::new();
            if let Some(c) = b.get("ceiling") {
                most.insert(
                    c["operation"].as_str().unwrap_or_default().into(),
                    serde_json::from_value::<Amount>(c["most"].clone())
                        .map_err(|e| e.to_string())?,
                );
            }
            Value::Limit(Limit {
                thing,
                at_once: b
                    .get("at_once")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .flatten(),
                no_guests: b.get("guests") == Some(&json!(false)),
                members: b
                    .get("members")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .flatten(),
                most,
            })
        };
        Ok(Ok(Setting { scope, value }))
    }

    fn new_id(&self, id: &str) -> String {
        self.ids.get(id).cloned().unwrap_or(id.into())
    }

    /// One frozen act in the new encoding: none where the old one only held a placement or a value; else the act,
    /// references followed (and, for a joint office's yes, a yes to its `together` too).
    pub fn act(&self, a: &Act) -> Vec<Act> {
        let id = a.id.to_string();
        if self.drop.contains(&id) {
            return vec![];
        }
        if let Some(r) = self.rules.get(&id) {
            let setting = self.setting(&r.body).expect("read once already");
            let text = match setting {
                Ok(s) => s.text(),
                Err(raw) => format!("{}{}", group::SETTING, raw),
            };
            let kind = if r.replaces.is_empty() {
                json!({"op":"assert","text":text})
            } else {
                let old: Vec<String> = r.replaces.iter().map(|o| self.new_id(o)).collect();
                json!({"op":"supersede","text":text,"old":old,"rationale":""})
            };
            let new = Act::new(
                serde_json::from_value(kind).unwrap(),
                r.filed,
                r.act.actor.clone(),
            );
            assert_eq!(new.id.to_string(), self.ids[&id], "ids made in order");
            let mut out = vec![new];
            out.extend(self.with.get(&id).cloned().unwrap_or_default());
            return out;
        }
        let mut k = serde_json::to_value(&a.kind).unwrap();
        let mut also = None;
        let mut changed = false;
        for f in ["about", "target", "citing", "appointment"] {
            if let Some(v) = k.get(f).and_then(Json::as_str).map(String::from)
                && let Some(n) = self.ids.get(&v)
            {
                k[f] = json!(n);
                changed = true;
                if f == "about" {
                    also = self.with.get(&v);
                }
            }
        }
        for f in ["old", "targets"] {
            if let Some(vs) = k.get(f).and_then(Json::as_array).cloned() {
                let n: Vec<Json> = vs
                    .iter()
                    .map(|v| json!(self.new_id(v.as_str().unwrap_or(""))))
                    .collect();
                changed |= n != vs;
                k[f] = json!(n);
            }
        }
        if !changed {
            return vec![a.clone()];
        }
        let new = |k: Json| {
            Act::new(
                serde_json::from_value(k).unwrap(),
                a.ts_unix,
                a.actor.clone(),
            )
        };
        let mut out = vec![new(k.clone())];
        for t in also.into_iter().flatten() {
            k["about"] = json!(t.id.to_string());
            out.push(new(k.clone()));
        }
        out
    }

    pub fn acts(&self, acts: &[Act]) -> Vec<Act> {
        acts.iter().flat_map(|a| self.act(a)).collect()
    }

    /// The old id a new one was made for.
    pub fn old(&self, new: &str) -> String {
        self.ids
            .iter()
            .find(|(_, n)| *n == new)
            .map_or(new.into(), |(o, _)| o.clone())
    }
}

/// The question's offer and use, re-encoded; the count kept apart, as the door's.
pub fn question(q: &Json, m: &Mapper) -> Result<(Offer, Use, Option<u32>), Why> {
    let thing = match q.get("thing") {
        Some(t) if !t.is_null() => thing_of(t),
        _ => ThingId(q["lend"].as_str().unwrap_or_default().into()),
    };
    let o = &q["offer"];
    if !o["members"].is_null() {
        return Err("an owner's own member list: the lean offer has none".into());
    }
    let mut ops = BTreeMap::new();
    for c in o["operations"].as_array().into_iter().flatten() {
        let most: Amount = serde_json::from_value(c["most"].clone()).map_err(|e| e.to_string())?;
        ops.insert(
            c["operation"].as_str().unwrap_or_default().to_string(),
            Declared::Amount {
                unit: most.unit,
                most: Some(most.value),
            },
        );
    }
    for n in o["no_amount"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Json::as_str)
    {
        ops.insert(n.to_string(), Declared::NoAmount);
    }
    let op = match q.get("operation") {
        Some(op) => {
            let amount: Option<Amount> = match op.get("amount") {
                Some(a) => Some(serde_json::from_value(a.clone()).map_err(|_| {
                    "an amount that is not whole: the use is malformed JSON now".to_string()
                })?),
                None => None,
            };
            let name = op["name"].as_str().ok_or("no operation name")?.to_string();
            // An operation the offer doesn't declare and asked with an amount was asked in its own unit, uncapped.
            if let (false, Some(a)) = (ops.contains_key(&name), &amount) {
                ops.insert(
                    name.clone(),
                    Declared::Amount {
                        unit: a.unit.clone(),
                        most: None,
                    },
                );
            }
            Some(Asked { op: name, amount })
        }
        None => None,
    };
    let offer = Offer {
        thing: thing.clone(),
        at_once: serde_json::from_value(o["limit"].clone()).map_err(|e| e.to_string())?,
        guests: o["guests"].as_bool().ok_or("guests")?,
        ops,
    };
    let who = match &q["who"] {
        Json::String(s) if s == "guest" => Who::Guest,
        Json::String(s) if s == "lender" => Who::Owner,
        w => Who::Member(w["member"].as_str().ok_or("who")?.into()),
    };
    let jobs = q["active"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|a| Active {
            job: a["role"].as_str().unwrap_or_default().into(),
            seat: a["appointment"].as_str().map(|s| m.new_id(s)),
            accepted: a["accepted"].as_str().map(|s| m.new_id(s)),
        })
        .collect();
    let count = match q.get("count") {
        None => None,
        Some(c) => Some(
            c.as_u64()
                .and_then(|c| u32::try_from(c).ok())
                .ok_or("a count that is not a whole number: the count is the door's now")?,
        ),
    };
    Ok((
        offer,
        Use {
            who,
            thing,
            jobs,
            op,
        },
        count,
    ))
}
