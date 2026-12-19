//! A group's history as plain data: who belongs when, and each thing someone writes to its rules. Nothing here calls
//! the library, so the plain model reads it alone.

pub const DAY: i64 = 86_400;
/// When the group begins: its founder writes how it decides, by most of it.
pub const FOUNDED: i64 = 1_000_000;
/// The room a group approves commands in.
pub const ROOM: &str = "house.commands";

/// How a scope decides what is put to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// More than half of those who decide it when it is put; the one who put it counts as a yes.
    Majority,
    /// Every one of them; one no turns it down.
    Unanimous,
    /// This many yeses carry it; this many noes turn it down: of whoever belongs when they answer.
    Threshold { approve: usize, block: usize },
    /// It holds after this many days unless someone who belongs when they answer objects with a reason.
    Consent { days: i64 },
}

/// Whom an entry is tied to by the record: its writer's own key, or none of their own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Writer {
    Own,
    /// Written for the person of this name (an agent for its person, or on someone else's computer).
    For(String),
    /// Written with no key of its writer's: only their name.
    NoKey,
    /// Signed by their agent's own key, under a pass to act as them: their key, its signer another.
    Agent,
}

/// One stretch a person belongs, by their one key: someone who left and joined again is two.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub name: String,
    pub joined: Option<i64>,
    pub left: Option<i64>,
}

/// One exact command a group may approve.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cmd {
    pub lender: String,
    pub resource: String,
    pub verb: String,
    /// The key's name and unit, and the range approved.
    pub key: Option<(String, String, i64, i64)>,
    pub people: Vec<String>,
    pub v: u8,
}

/// How an approval's words are spelled: the one form, or any other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spelled {
    One,
    Other,
    /// Its people in another order, or its first one twice: the same people to a lenient reader.
    Reordered,
}

/// What a proposal says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Term {
    /// How a scope decides from now on (none: everything not set apart).
    Procedure { scope: Option<String>, rule: Rule },
    /// A command approval, put to the room at `placed`.
    Command {
        cmd: Cmd,
        spelled: Spelled,
        placed: Option<i64>,
    },
    /// A limit on a lent thing, decided in `scope`: only `members` (by name), at most `most` of a verb in a unit.
    Limit {
        scope: String,
        thing: Option<String>,
        members: Option<Vec<String>>,
        most: Option<(String, i64, String)>,
        at_once: Option<u16>,
        no_guests: bool,
    },
    /// A limit whose `at_once` is written as text: agreed, it can't be followed.
    Unreadable {
        scope: String,
        thing: Option<String>,
        at_once: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Propose {
        label: String,
        by: String,
        writer: Writer,
        at: i64,
        term: Term,
    },
    Answer {
        label: String,
        to: String,
        by: String,
        writer: Writer,
        at: i64,
        yes: bool,
        because: String,
    },
    /// Its writer takes an answer of theirs back.
    TakeBack { answer: String, by: String, at: i64 },
    /// A proposal to end `of`.
    Withdraw {
        label: String,
        of: String,
        by: String,
        writer: Writer,
        at: i64,
    },
    /// A proposal that `term` replaces `of`.
    Replace {
        label: String,
        of: String,
        by: String,
        at: i64,
        term: Term,
    },
    /// canon's own key act, as a carrier keeps it: its signature gone, so it counts for nothing and changes nothing.
    Key { label: String, by: String, at: i64 },
}

impl Event {
    pub fn label(&self) -> &str {
        match self {
            Event::Propose { label, .. }
            | Event::Answer { label, .. }
            | Event::Withdraw { label, .. }
            | Event::Replace { label, .. }
            | Event::Key { label, .. } => label,
            Event::TakeBack { answer, .. } => answer,
        }
    }
    pub fn at(&self) -> i64 {
        match self {
            Event::Propose { at, .. }
            | Event::Answer { at, .. }
            | Event::TakeBack { at, .. }
            | Event::Withdraw { at, .. }
            | Event::Replace { at, .. }
            | Event::Key { at, .. } => *at,
        }
    }
    pub fn writer(&self) -> Writer {
        match self {
            Event::Propose { writer, .. }
            | Event::Answer { writer, .. }
            | Event::Withdraw { writer, .. } => writer.clone(),
            _ => Writer::Own,
        }
    }
}

/// A group's history: who belongs when, how its founder said it decides, and what was written, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct History {
    pub people: Vec<Person>,
    pub founding: Rule,
    pub events: Vec<Event>,
}

/// One command sent to a lend that requires the group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    pub who: String,
    /// A guest, by their visit's key: no member of the group.
    pub guest: bool,
    pub verb: String,
    pub amount: Option<(String, String, i64)>,
    pub at: i64,
    /// How many people would be using the thing with this use, as the door counts them: everyone the lender lends it
    /// to, and the group's own people. None where the door said no count.
    pub everyone: Option<u32>,
    pub ours: Option<u32>,
    /// What the door is told the group's layer binds on this ask.
    pub binds: Binds,
}

/// Each part a group's limit sets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    AtOnce,
    NoGuests,
    Members,
    Most,
}

pub const KINDS: [Kind; 4] = [Kind::AtOnce, Kind::NoGuests, Kind::Members, Kind::Most];

/// What the door is told a group's layer binds: nothing said, or the parts of these kinds and the limits put under
/// these labels, or svrngs's choice, with what the lender handed the group on the lend's row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Binds {
    Unsaid,
    Stated {
        kinds: std::collections::BTreeSet<Kind>,
        labels: std::collections::BTreeSet<String>,
    },
    Svrngs {
        handed: std::collections::BTreeSet<Kind>,
    },
}

impl Binds {
    /// Every part of every limit: how a group bound before its embedding said otherwise.
    pub fn all() -> Self {
        Binds::Stated {
            kinds: KINDS.into(),
            labels: Default::default(),
        }
    }
}

/// A lend as its lender declared it: the verb it offers in a unit up to its most, and whether the group is on its path:
/// required (none until it approves) or narrowing (all, less its limits).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lent {
    pub lender: String,
    pub resource: String,
    pub verb: String,
    pub unit: String,
    pub most: Option<i64>,
    /// At most this many people at once, counted over everyone it is lent to.
    pub at_once: Option<u16>,
    /// Whether guests may use it at all.
    pub guests: bool,
    pub requires: bool,
    pub narrows: bool,
}

pub fn person(name: &str) -> Person {
    Person {
        name: name.into(),
        joined: None,
        left: None,
    }
}
