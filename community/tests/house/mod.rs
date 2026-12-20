//! A house of members by first key `<name>-key`, deciding by most of them from 1000, its acts written by hand: what the
//! room, sanction and dispute stories share.
#![allow(dead_code)]
use canon_core::{Act, ActKind};
use eudoxia_community::group::{self, GroupState, Proposal, Setting, Slice, State, Value};
use serde_json::{Value as Json, json};

pub const DAY: i64 = 86_400;

pub fn key(who: &str) -> String {
    format!("{who}-key")
}

pub fn act(v: Json, at: i64, by: &str) -> Act {
    let kind = serde_json::from_value::<ActKind>(v).unwrap();
    Act::new(kind, at, format!("human:{}", key(by)))
}

pub struct House {
    pub people: Vec<&'static str>,
    pub acts: Vec<Act>,
}

impl House {
    pub fn new(people: &[&'static str]) -> Self {
        let mut h = House {
            people: people.to_vec(),
            acts: vec![],
        };
        let most =
            json!({"op":"ratification","text":"Most of you agree.","rule":{"rule":"majority"}});
        h.put(most, 1000, people[0]);
        h
    }
    pub fn put(&mut self, v: Json, at: i64, by: &str) -> String {
        let a = act(v, at, by);
        let id = a.id.to_string();
        self.acts.push(a);
        id
    }
    /// `value` proposed in `scope` (none: the main room) by `by`.
    pub fn propose(&mut self, scope: Option<&str>, value: Value, at: i64, by: &str) -> String {
        let text = Setting {
            scope: scope.map(String::from),
            value,
        }
        .text();
        self.put(json!({"op":"assert","text":text}), at, by)
    }
    pub fn answer(&mut self, id: &str, yes: bool, at: i64, by: &str) -> String {
        let pull = if yes { "toward" } else { "against" };
        let because = if yes { "" } else { "I object." };
        let v = json!({"op":"position","about":id,"pull":pull,"because":because});
        self.put(v, at, by)
    }
    pub fn yes(&mut self, id: &str, at: i64, by: &str) {
        self.answer(id, true, at, by);
    }
    /// A yes from each of `who` at `at`.
    pub fn yeses(&mut self, id: &str, at: i64, who: &[&str]) {
        for w in who {
            self.yes(id, at, w);
        }
    }
    /// A way of deciding for `scope`, adopted by everyone's yes a second after `by` puts it.
    pub fn adopt(&mut self, scope: &str, rule: Json, at: i64, by: &str) -> String {
        let v =
            json!({"op":"ratification","text":"How this room decides.","rule":rule,"scope":scope});
        let id = self.put(v, at, by);
        let rest: Vec<&str> = self
            .people
            .clone()
            .into_iter()
            .filter(|p| *p != by)
            .collect();
        self.yeses(&id, at + 1, &rest);
        id
    }
    pub fn grant(&mut self, scope: &str, to: &str, at: i64, by: &str) -> String {
        let v = json!({"op":"grant","holder":format!("human:{}", key(to)),"scope":scope});
        self.put(v, at, by)
    }
    pub fn withdraw(&mut self, scope: &str, from: &str, at: i64, by: &str) -> String {
        let v = json!({"op":"withdraw","holder":format!("human:{}", key(from)),"scope":scope});
        self.put(v, at, by)
    }
    pub fn retract(&mut self, target: &str, at: i64, by: &str) -> String {
        self.put(json!({"op":"retract","target":target}), at, by)
    }
    /// Its author's placement of `id` in `scope`.
    pub fn place(&mut self, id: &str, scope: &str, at: i64, by: &str) -> String {
        self.put(json!({"op":"scoped","commitment":id,"scope":scope}), at, by)
    }
    pub fn members(&self) -> Vec<Act> {
        let g = "house:g1";
        let grant = |who: String, at| {
            let v = json!({"op":"grant","holder":who,"scope":"house"});
            Act::new(serde_json::from_value(v).unwrap(), at, g)
        };
        let mut m = vec![grant(g.into(), 0)];
        m.extend(
            self.people
                .iter()
                .map(|p| grant(format!("human:{}", key(p)), 1)),
        );
        m
    }
    pub fn state(&self, at: i64) -> GroupState {
        group::fold_slice(
            &Slice {
                members: self.members(),
                acts: self.acts.clone(),
                complete: true,
                unsure: vec![],
            },
            at,
        )
    }
}

pub fn proposal<'a>(s: &'a GroupState, id: &str) -> &'a Proposal {
    s.proposals.iter().find(|p| p.act == id).unwrap()
}

pub fn state_of(s: &GroupState, id: &str) -> State {
    proposal(s, id).state
}
