// SPDX-License-Identifier: AGPL-3.0-or-later
//! What a group may agree about the things lent to it, as typed values: each one narrows, never widens, what an owner
//! offers. One proposal carries exactly one [`Setting`]; assent to the proposal's id is assent to it, byte for byte.
//!
//! **Defaults** are the least friction that still never grants what an agreed setting withholds, and each is the
//! `#[default]` of its own type here, nowhere else: a setting decided by the group's main procedure
//! ([`Setting::scope`] none), a job taken up by naming it with each request ([`Takes::Named`]: the app names it with
//! each command, so the person does nothing more, and an ordinary action never uses a job's authority unasked), a
//! seat counts once agreed ([`Starts::OnDecision`]), and any one job keeping an operation grants it (no
//! [`Value::Together`]). A group opts into more, or into holding being enough, by writing it, and back out by
//! replacing it.
use alloc::{
    collections::{BTreeMap, BTreeSet},
    string::String,
    vec::Vec,
};
use core::num::NonZeroU16;
use serde::{Deserialize, Serialize};

/// How a proposal's text begins when it carries a setting: what follows is the setting as JSON. The act's id is over
/// its text, so a yes to the act is a yes to exactly this.
pub const SETTING: &str = "eudoxia.group-setting/1 ";

/// A shared thing by the stable id its owner's computer minted when it was first lent: kept across every edit, never
/// given to the thing lent in its place, whatever its name. A name is only how it is shown.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ThingId(pub String);

/// An amount at an exact integer scale with its unit: never converted, never a float.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Amount {
    pub value: i64,
    pub unit: String,
}

/// One proposal's value, and the scope whose own procedure decides it: none, the group's main procedure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setting {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    pub value: Value,
}

/// What a group can agree. Each takes away, or says what its mild-first ladder counts (a sanction's word, a repair) or
/// how it climbs (a ladder), except where a lend requires the group: there its permissions grant, an approved
/// [`Command`] or a seat in a [`Job`] keeping the action, each alone ([`crate::group::walk`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Value {
    /// A narrowing of a thing (or, with no thing, of every thing lent to the group).
    Limit(Limit),
    /// A job: the operations its holders may ask of a thing. Its act's id is its revision.
    Job(Job),
    /// A member seated in one exact job revision, by its act's id.
    Seat(Seat),
    /// The jobs named grant `op` only all together, each taken up by the one asking. Another job keeping `op` still
    /// grants it alone.
    Together(Together),
    /// One exact command the group approves on a lend that requires it: a permission, from none. Its words are its
    /// approval's ([`Command::text`]), never this JSON, and it is decided in the [`COMMANDS`] room.
    Command(Command),
    /// A step taken on one member over one adopted rule, on one thing: held to the ladder in force ([`Ladder`]).
    Sanction(Sanction),
    /// A member's repair of a breach of one adopted rule: the ladder on that rule counts from it again.
    Repair(Repair),
    /// How mild a sanction must be: by how many were in force on the same member and rule when its breach happened,
    /// since their last repair then.
    Ladder(Ladder),
    /// Questions about a thing the group hands to one of its rooms ([`Delegates`]).
    Delegates(Delegates),
}

/// Kinds of question about one thing the group hands to one of its rooms, by its own procedure: while it holds, a
/// setting of those kinds binds only from that room or one inside it. Only what the group decides itself is handed
/// (its door and turns, or what the lend gives it); taking it back ends the room's power, not what it decided.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Delegates {
    pub thing: ThingId,
    pub kinds: BTreeSet<super::walk::Kind>,
    /// The room, by name: a name with an empty part makes the setting unreadable, never a room.
    pub room: Room,
}

/// A room's name: parts separated by dots, none of them empty. Which room is inside which is the institution's to say.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Room(String);

impl Room {
    /// A name as written, trimmed; none where a part of it is empty, never repaired.
    pub fn new(name: &str) -> Option<Self> {
        let name = name.trim();
        let empty = name.is_empty() || name.split('.').any(|part| part.trim().is_empty());
        (!empty).then(|| Room(name.into()))
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for Room {
    type Error = String;
    fn try_from(name: String) -> Result<Self, String> {
        Room::new(&name).ok_or(name)
    }
}

impl From<Room> for String {
    fn from(room: Room) -> String {
        room.0
    }
}

/// A step on one member (by first key), for a breach of one adopted rule (`cites`, by act id), on one thing. Its
/// ladder counts that rule and every wording it replaced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sanction {
    pub person: String,
    pub cites: String,
    /// When the breach happened, as the group decides it: its ladder counts what was in force on the member then.
    pub breach: i64,
    pub thing: ThingId,
    pub step: Step,
}

/// What a sanction does, mildest first; every step past a word ends on its own `until`, which its words must state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Step {
    /// A recorded ask: nothing at the door.
    Word,
    /// The most this member may ask of each operation, until then.
    Lower {
        most: BTreeMap<String, Amount>,
        until: i64,
    },
    /// This member can't use the thing until then.
    Pause { until: i64 },
}

/// How hard a step is, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Word,
    Lower,
    Pause,
}

impl Step {
    pub fn severity(&self) -> Severity {
        match self {
            Step::Word => Severity::Word,
            Step::Lower { .. } => Severity::Lower,
            Step::Pause { .. } => Severity::Pause,
        }
    }
    /// When it ends; none for a word, which never does anything to end.
    pub fn until(&self) -> Option<i64> {
        match self {
            Step::Word => None,
            Step::Lower { until, .. } | Step::Pause { until } => Some(*until),
        }
    }
}

/// A member's repair of a breach of one adopted rule, by act id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Repair {
    pub person: String,
    pub cites: String,
}

/// The rungs a sanction climbs: the first with no sanction in force on the same member and rule when its breach
/// happened, since their last repair then; the next with one, and so on; past the last, the last.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ladder {
    pub rungs: Vec<Rung>,
}

/// The hardest step a rung allows, and the most days it may last (none: as long as the group says).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rung {
    pub step: Severity,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub days: Option<u32>,
}

impl Rung {
    /// Whether `step`, in force from `since`, is within this rung: no harder, and no longer.
    pub fn allows(&self, step: &Step, since: i64) -> bool {
        let long = |until: i64| {
            self.days
                .is_some_and(|d| until.saturating_sub(since) > i64::from(d) * 86_400)
        };
        step.severity() <= self.step && !step.until().is_some_and(long)
    }
}

/// The room a group approves commands in: only a procedure adopted for exactly it decides them.
pub const COMMANDS: &str = "house.commands";

/// One command a group approves: `people` (first keys) may send `verb` on `lender`'s `resource`, with its key's
/// amount in range, or with none. Fields in byte order, so serde writes them sorted, as svrngs's pages do; `people` a
/// set, so one choice of people is one list, in byte order with none twice, and any other order is words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Command {
    pub key: Option<Key>,
    /// The lender's first key: only theirs puts it forward.
    pub lender: String,
    /// Each of `people`'s name, as its lender gives it: words to read, never what decides.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<String>,
    pub people: BTreeSet<String>,
    pub resource: String,
    /// Its form's version: a door follows 1 alone.
    pub v: u8,
    pub verb: String,
}

/// The amount a command's key states, and the range approved, both ends in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub max: i64,
    pub min: i64,
    pub name: String,
    pub unit: String,
}

/// The words a group votes on to approve a command: `{"svrngs.command": …}`, the bytes svrngs's pages write.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Approval {
    #[serde(rename = "svrngs.command")]
    command: Command,
}

impl Command {
    /// Its approval's words: the one spelling, keys sorted, `key` always said, `names` only when there are some.
    pub fn text(&self) -> String {
        let approval = Approval {
            command: self.clone(),
        };
        serde_json::to_string(&approval).expect("a command serializes")
    }
    /// The command `text` approves, only if it is exactly [`Command::text`] of it: any other words approve nothing.
    pub fn read(text: &str) -> Option<Command> {
        if !text.starts_with("{\"svrngs.command\":") {
            return None;
        }
        let approval: Approval = serde_json::from_str(text).ok()?;
        (approval.command.text() == text).then_some(approval.command)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limit {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thing: Option<ThingId>,
    /// At most this many of the group's own people at once: the group's own count, beside the owner's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_once: Option<NonZeroU16>,
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    pub no_guests: bool,
    /// Only these members, by first key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub members: Option<BTreeSet<String>>,
    /// The most one asking of each operation may ask, in the unit the owner declares it in.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub most: BTreeMap<String, Amount>,
    /// When it ends of itself, if its words say: a ruling's, say. None: until the group ends it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Job {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thing: Option<ThingId>,
    pub name: String,
    /// The operations, by the names the thing's app declares, only a holder may ask. None: nobody may, never anybody.
    pub may: BTreeSet<String>,
    #[serde(default)]
    pub starts: Starts,
    #[serde(default)]
    pub takes: Takes,
}

/// When a seat counts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Starts {
    /// Once the group agrees it.
    #[default]
    OnDecision,
    /// Once, after that, the member seated accepts that exact seat.
    OnAcceptance,
}

/// How a holder takes a job up to ask one of its operations.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Takes {
    /// Holding it by one seat is enough; naming it still works.
    Held,
    /// Each request names it.
    #[default]
    Named,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seat {
    pub job: String,
    pub member: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Together {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thing: Option<ThingId>,
    pub op: String,
    pub jobs: BTreeSet<String>,
}

impl Value {
    /// The thing it sets; none for a seat (its job's) or every thing.
    pub fn thing(&self) -> Option<&ThingId> {
        match self {
            Value::Limit(l) => l.thing.as_ref(),
            Value::Job(j) => j.thing.as_ref(),
            Value::Together(t) => t.thing.as_ref(),
            Value::Sanction(s) => Some(&s.thing),
            Value::Delegates(d) => Some(&d.thing),
            Value::Seat(_) | Value::Command(_) | Value::Repair(_) | Value::Ladder(_) => None,
        }
    }
}

impl Setting {
    /// The proposal text carrying it; a command's is its approval's, its room set by placing it there.
    pub fn text(&self) -> String {
        if let Value::Command(c) = &self.value {
            return c.text();
        }
        let json = serde_json::to_string(self).expect("a setting serializes");
        alloc::format!("{SETTING}{json}")
    }
    /// The setting a proposal's text carries: none for prose, and for a value spelled other than [`Setting::text`]
    /// writes it (one value, one text, so one act a yes is to); `Err` with what scope and thing can still be read, for
    /// one this build can't read whole (a value is never read in part).
    pub fn read(text: &str) -> Option<Result<Setting, Unread>> {
        if let Some(command) = Command::read(text) {
            let scope = Some(String::from(COMMANDS));
            let value = Value::Command(command);
            return Some(Ok(Setting { scope, value }));
        }
        let json = text.strip_prefix(SETTING)?;
        let read = serde_json::from_str::<Setting>(json);
        // Words, never enforced: another spelling would be a second act a yes could be to, for the same value.
        if read.as_ref().is_ok_and(|s| s.text() != text) {
            return None;
        }
        Some(read.map_err(|_| {
            let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
            let thing = (v["value"].as_object().and_then(|o| o.values().next()))
                .and_then(|x| x.get("thing"))
                .and_then(|t| serde_json::from_value(t.clone()).ok());
            Unread {
                scope: v["scope"].as_str().map(String::from),
                thing,
            }
        }))
    }
}

/// What can still be read of a setting this build can't read: whose procedure decides it, and the thing it names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unread {
    pub scope: Option<String>,
    pub thing: Option<ThingId>,
}

/// What an owner offers the group: the owner's own layer. The app's operations, each with its declared unit and the
/// owner's most, or declared with no amount.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Offer {
    pub thing: ThingId,
    /// At most this many people at once, counted over everyone the owner lends it to.
    #[serde(default)]
    pub at_once: Option<NonZeroU16>,
    pub guests: bool,
    #[serde(default)]
    pub ops: BTreeMap<String, Declared>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Declared {
    Amount { unit: String, most: Option<i64> },
    NoAmount,
}

/// The group's layer: every setting in force for a thing, met. `at_once` is the group's own count, never the owner's.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupLayer {
    pub at_once: Option<NonZeroU16>,
    pub no_guests: bool,
    pub members: Option<BTreeSet<String>>,
    pub most: BTreeMap<String, Amount>,
}

/// The two layers a thing is used under, and each setting in force that narrows the group's, by act id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layers {
    pub owner: Offer,
    pub group: GroupLayer,
    pub basis: Vec<String>,
}

impl GroupLayer {
    /// The meet of `limits`: the fewest at once, no guests if any says so, the members every one names, the least
    /// most per operation. A most in another unit than one already met is kept apart in `other`, never compared.
    pub fn meet<'a>(limits: impl IntoIterator<Item = &'a Limit>, other: &mut Vec<String>) -> Self {
        let mut g = GroupLayer::default();
        for l in limits {
            if let Some(n) = l.at_once {
                g.at_once = Some(g.at_once.map_or(n, |m| m.min(n)));
            }
            g.no_guests |= l.no_guests;
            if let Some(m) = &l.members {
                g.members = Some(match &g.members {
                    Some(had) => had.intersection(m).cloned().collect(),
                    None => m.clone(),
                });
            }
            for (op, a) in &l.most {
                match g.most.get_mut(op) {
                    Some(had) if had.unit == a.unit => had.value = had.value.min(a.value),
                    Some(_) => other.push(op.clone()),
                    None => {
                        g.most.insert(op.clone(), a.clone());
                    }
                }
            }
        }
        g
    }
}
