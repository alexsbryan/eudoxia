// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a group decided that bears on a use, as plain facts: the walk, the door and a page's check read these and
//! nothing else. How each was decided (proposals, answers, procedures, who holds which room, which room is inside
//! which) is the institution's reading, never this crate's: its reader hands a group's record over as one [`Facts`].
use super::{Held, ThingId, Unknown, walk::Kind};
use alloc::{
    collections::{BTreeMap, BTreeSet},
    string::String,
    vec::Vec,
};
use serde::{Deserialize, Serialize};

/// One group's record at one moment, as plain facts: each way of reading it the record leaves open, and what bears on
/// a use whichever is read.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Facts {
    /// The evidence it was read from, as one digest: equal digests, equal facts at the same moment.
    pub evidence: String,
    pub at: i64,
    /// The next moment the same evidence can read otherwise.
    pub recheck: Option<i64>,
    /// The settings as each reading holds them: one, unless the record leaves more open; none past what is judged.
    pub alternatives: Vec<Alternative>,
    /// Each setting put, by act: where it was put, from when it was in force, and whose yes it has.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub decided: BTreeMap<String, Decided>,
    /// Each question about a thing the group handed one of its rooms, from above it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub handings: Vec<Handing>,
    /// What can't be known, and what it shuts: a thing, or (none) every thing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unknown: Vec<Unknown>,
}

/// Every setting one reading holds, in or out of force.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Alternative {
    pub settings: Vec<Held>,
}

/// One setting as put: the room its words name (none: the group's main one), from when it was in force (none: it
/// never was), and each person, by first key, who put it or whose latest answer to it is yes in every reading.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decided {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<i64>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub yes: BTreeSet<String>,
}

/// Kinds of question about one thing the group handed one of its rooms, from when to when (none: not taken back),
/// and each setting, by act, put in that room or one inside it: the institution's reading of where each sits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Handing {
    pub act: String,
    pub thing: ThingId,
    pub kinds: BTreeSet<Kind>,
    pub room: String,
    pub from: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<i64>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub reaches: BTreeSet<String>,
}

#[cfg(feature = "canon")]
impl Facts {
    /// The facts a fold's `state` holds: this crate's own reading of a record, kept beside the institution's reader
    /// until that reader hands over these facts itself.
    pub fn of(state: &super::GroupState) -> Self {
        use super::Value;
        use canon_core::Scope;
        let settings = || (state.proposals.iter()).filter_map(|p| Some((p, p.setting.as_ref()?)));
        let decided: BTreeMap<String, Decided> = settings()
            .map(|(p, s)| {
                // Each person's latest answer, the later of two at one moment: a yes stands until they say otherwise.
                let mut latest: BTreeMap<&str, (i64, bool)> = BTreeMap::new();
                for a in p.answers.iter() {
                    let Some(by) = a.by.as_deref() else { continue };
                    if latest.get(by).is_none_or(|(at, _)| a.at >= *at) {
                        latest.insert(by, (a.at, a.agrees));
                    }
                }
                let answered = latest.into_iter().filter(|(_, (_, yes))| *yes);
                let yes = (p.by.iter().cloned()).chain(answered.map(|(by, _)| by.into()));
                let d = Decided {
                    room: s.scope.clone(),
                    since: p.since,
                    yes: yes.collect(),
                };
                (p.act.clone(), d)
            })
            .collect();
        let placed = |act: &str| (decided.get(act)?.room.as_deref()).and_then(Scope::new);
        let mut handings = Vec::new();
        for (p, s) in settings() {
            let (Value::Delegates(d), Some(from)) = (&s.value, p.since) else {
                continue;
            };
            let Some(room) = Scope::new(d.room.as_str()) else {
                continue;
            };
            // Only the group, from above the room, hands it a question, as canon's `Scope::over` says the higher of two
            // nested rooms decides: never the room itself, or one inside it.
            let above = |p: &Scope| p.over(Some(&room), false) == Ok(canon_core::Decides::Placed);
            if !placed(&p.act).as_ref().is_none_or(above) {
                continue;
            }
            let until = (state.proposals.iter())
                .filter(|q| q.removes.as_ref() == Some(&p.act) || q.replaces.contains(&p.act))
                .filter_map(|q| q.since)
                .min();
            let reaches = (decided.keys())
                .filter(|a| placed(a).is_some_and(|x| room.covers(&x)))
                .cloned()
                .collect();
            handings.push(Handing {
                act: p.act.clone(),
                thing: d.thing.clone(),
                kinds: d.kinds.clone(),
                room: d.room.as_str().into(),
                from,
                until,
                reaches,
            });
        }
        Facts {
            evidence: state.evidence.clone(),
            at: state.at,
            recheck: state.recheck,
            alternatives: (state.views.iter())
                .map(|v| Alternative {
                    settings: v.settings.clone(),
                })
                .collect(),
            decided,
            handings,
            unknown: state.unknown.clone(),
        }
    }
}
