//! A story's plain data: who decides what, the notes people hold, each ask.
//! Nothing here calls the library, so the plain model can read it alone.
use std::collections::{BTreeMap, BTreeSet};

pub type Name = &'static str;
pub type Amounts = BTreeMap<Name, i64>;

/// A window with no first day, and one with no last.
pub const ALWAYS: i64 = i64::MIN;
pub const FOREVER: i64 = i64::MAX;

/// What a rule or a note allows. `until` is the first instant it no longer does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Terms {
    pub things: BTreeSet<Name>,
    pub may: BTreeSet<Name>,
    pub from: i64,
    pub until: i64,
    /// How many more times the holder may pass it on.
    pub passes: u8,
    /// The most one ask may state, per named quantity.
    pub ceilings: Amounts,
}
pub fn terms(things: &[Name], may: &[Name]) -> Terms {
    Terms {
        things: things.iter().copied().collect(),
        may: may.iter().copied().collect(),
        from: ALWAYS,
        until: FOREVER,
        passes: 0,
        ceilings: Amounts::new(),
    }
}
impl Terms {
    pub fn from(mut self, day: i64) -> Self {
        self.from = day;
        self
    }
    pub fn until(mut self, day: i64) -> Self {
        self.until = day;
        self
    }
    pub fn passes(mut self, onward: u8) -> Self {
        self.passes = onward;
        self
    }
    pub fn under(mut self, what: Name, limit: i64) -> Self {
        self.ceilings.insert(what, limit);
        self
    }
    pub fn also(mut self, thing: Name) -> Self {
        self.things.insert(thing);
        self
    }
    pub fn and_may(mut self, op: Name) -> Self {
        self.may.insert(op);
        self
    }
}

/// Whose uses of a quantity the resource adds up before it states the amount.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tally {
    /// Each asker's own, on each thing.
    Each,
    /// Everyone's together, on each thing.
    Together,
    /// Each asker's own, across every thing.
    Across,
}
impl Tally {
    /// The count one ask adds to; an empty name stands for everyone, or everything.
    pub fn of(self, who: Name, thing: Name, what: Name) -> (Name, Name, Name) {
        match self {
            Tally::Each => (who, thing, what),
            Tally::Together => ("", thing, what),
            Tally::Across => (who, "", what),
        }
    }
}

/// The house's decision as a plain value: one yes a thing requires, and the
/// most that yes can give. Whoever holds `seat` may sign the first note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub seat: Name,
    pub terms: Terms,
    pub since: i64,
}

/// Someone in a seat: there from the start, or proposed and waiting for a yes
/// from everyone who was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sitting {
    pub seat: Name,
    pub who: Name,
    pub proposed: Option<(Name, i64)>,
    pub yes: BTreeMap<Name, i64>,
    pub left: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    /// Whose yes it claims to carry.
    pub seat: Name,
    pub by: Name,
    pub to: Name,
    /// The note it was passed on from.
    pub under: Option<usize>,
    pub terms: Terms,
    /// What it said when it was signed, if a term was changed afterwards.
    pub signed_as: Option<Terms>,
    pub written: i64,
    pub withdrawn: Option<i64>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoteId {
    pub n: usize,
    pub seat: Name,
}

/// What the lock has in front of it for one seat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shown {
    Note(usize),
    /// The seat's explicit no, as the lock's own records give it.
    No,
    /// An earlier receipt, held up as if it were a note.
    Slip(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    pub who: Name,
    pub op: Name,
    pub thing: Name,
    /// Unset until the lock stamps it with the story's present.
    pub at: Option<i64>,
    /// As the resource measured them; unstated is not zero.
    pub amounts: Amounts,
    pub shows: BTreeMap<Name, Shown>,
    /// A name the asker gives the request, so a retry is the same request.
    pub request: Option<Name>,
    pub body: &'static str,
}
pub fn ask(who: Name, op: Name, thing: Name) -> Ask {
    Ask {
        who,
        op,
        thing,
        at: None,
        amounts: Amounts::new(),
        shows: BTreeMap::new(),
        request: None,
        body: "",
    }
}
impl Ask {
    pub fn on(mut self, day: i64) -> Self {
        self.at = Some(day);
        self
    }
    pub fn stating(mut self, what: Name, amount: i64) -> Self {
        self.amounts.insert(what, amount);
        self
    }
    pub fn showing(mut self, note: NoteId) -> Self {
        self.shows.insert(note.seat, Shown::Note(note.n));
        self
    }
    /// A note put in front of a seat it does not claim.
    pub fn filing(mut self, note: NoteId, seat: Name) -> Self {
        self.shows.insert(seat, Shown::Note(note.n));
        self
    }
    pub fn told_no_by(mut self, seat: Name) -> Self {
        self.shows.insert(seat, Shown::No);
        self
    }
    pub fn waving(mut self, slip: usize, seat: Name) -> Self {
        self.shows.insert(seat, Shown::Slip(slip));
        self
    }
    pub fn named(mut self, request: Name) -> Self {
        self.request = Some(request);
        self
    }
    pub fn carrying(mut self, body: &'static str) -> Self {
        self.body = body;
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Story {
    /// In order of first mention; a person's key comes from their place here.
    pub people: Vec<Name>,
    pub rules: Vec<Rule>,
    pub sittings: Vec<Sitting>,
    pub notes: Vec<Note>,
    /// A seat two successors both claim, from when the book-keeper saw both.
    pub forks: Vec<(Name, i64, [Name; 2])>,
}
impl Story {
    pub fn meet(&mut self, who: Name) {
        if !self.people.contains(&who) {
            self.people.push(who);
        }
    }
    /// The rule in force for a seat: its latest.
    pub fn rule(&self, seat: Name, at: i64) -> Option<&Rule> {
        let dated = self
            .rules
            .iter()
            .filter(|r| r.seat == seat && r.since <= at);
        dated.max_by_key(|r| r.since)
    }
    /// One rule per seat whose yes the thing requires.
    pub fn rules_for(&self, thing: Name, at: i64) -> Vec<&Rule> {
        let seats: BTreeSet<Name> = self.rules.iter().map(|r| r.seat).collect();
        let rules = seats.into_iter().filter_map(|seat| self.rule(seat, at));
        rules.filter(|r| r.terms.things.contains(thing)).collect()
    }
    pub fn founders(&self, seat: Name) -> BTreeSet<Name> {
        let there = self.sittings.iter().filter(|s| s.seat == seat);
        there
            .filter(|s| s.proposed.is_none())
            .map(|s| s.who)
            .collect()
    }
    /// Who sits in a seat: a founder, or someone every founder has accepted.
    pub fn holders(&self, seat: Name, at: i64) -> BTreeSet<Name> {
        let founders = self.founders(seat);
        let accepted = |s: &Sitting| {
            s.proposed.is_none()
                || founders
                    .iter()
                    .all(|f| s.yes.get(f).is_some_and(|said| *said <= at))
        };
        let there = self.sittings.iter().filter(|s| s.seat == seat);
        there
            .filter(|s| accepted(s) && s.left.is_none_or(|left| at < left))
            .map(|s| s.who)
            .collect()
    }
    pub fn fork(&self, seat: Name, at: i64) -> Option<[Name; 2]> {
        let seen = self.forks.iter().find(|f| f.0 == seat && f.1 <= at);
        seen.map(|f| f.2)
    }
    /// A note and every note above it, first-signed first.
    pub fn chain(&self, note: usize) -> Vec<&Note> {
        let mut chain = vec![&self.notes[note]];
        while let Some(above) = chain[0].under {
            chain.insert(0, &self.notes[above]);
        }
        chain
    }
}
