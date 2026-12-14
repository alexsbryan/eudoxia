//! A house: a story's plain data turned into the library's inputs, one small
//! in-memory resource behind every lock, and the log of what it answered and did.
pub mod model;
pub mod outside;
#[cfg(feature = "canon")]
mod record;
pub mod story;

use crate::profiles::native::{self, Body, Envelope};
use crate::profiles::{id, person, reference};
use eudoxia::*;
pub use model::{Judged, Said, Voice};
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
};
pub use story::{
    ALWAYS, Amounts, Ask, FOREVER, Name, Note, NoteId, Rule, Shown, Sitting, Story, Tally, Terms,
    ask, terms,
};

const NO_DOOR: &str = "no rule covers this thing";
const STALE: &str = "this copy of the book is too old to use";
pub const TWICE: &str = "this request was already done";
pub const OVERUSED: &str = "the job used more than it reserved";
pub const UNCHECKED: &str = "the job went unchecked for too long";
/// How long a running job may go between checks, in the story's time.
pub const CHECK_WITHIN: u32 = 1;

/// How the house keeps its book.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kept {
    ByHand,
    #[cfg(feature = "canon")]
    InCanon,
}

/// What the lock said, and what the resource then did about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub said: Said,
    pub seats: BTreeMap<String, Voice>,
    /// The effect was performed.
    pub done: bool,
    /// Why nothing was performed though no seat said no or not yet.
    pub stopped: Option<String>,
    /// What the resource handed back.
    pub gave: Option<&'static str>,
}
impl Answer {
    pub fn seat(&self, seat: &str) -> &Voice {
        &self.seats[seat]
    }
    fn judged(&self) -> Judged {
        Judged {
            said: self.said,
            seats: self.seats.clone(),
        }
    }
}
/// One line of the logbook: the ask as the lock saw it, and its receipt.
#[derive(Clone, Debug)]
pub struct Entry {
    pub ask: Ask,
    pub record: Option<DecisionRecord<Request>>,
    pub answer: Answer,
}
/// One effect the resource performed, read back from what it committed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Done {
    pub who: String,
    pub op: String,
    pub thing: String,
    pub at: i64,
    pub stated: BTreeMap<String, i64>,
    /// What the resource reports was used, at most what was stated.
    pub used: BTreeMap<String, i64>,
    pub body: Vec<u8>,
    pub effect: Fingerprint,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Finding {
    /// A receipt that does not replay against the book and notes given.
    Receipt(usize, ReplayError),
    /// A receipt the plain model answers differently, or that is not its ask's.
    Recount(usize),
    /// An effect with no receipt that permits it.
    NoReceipt(usize),
    /// A receipt marked done with no effect behind it.
    NothingDone(usize),
}

/// How this resource behaves beyond asking the lock. Every thing shares these.
#[derive(Clone, Default)]
struct Habits {
    /// Quantities it states as a running total, and whose.
    counts: BTreeMap<Name, Tally>,
    spent: BTreeMap<(Name, Name, Name), i64>,
    /// What it has on file about someone, stated when the ask leaves it out.
    knows: BTreeMap<(Name, Name, Name), i64>,
    remembers: bool,
    misstates: Option<(Name, i64)>,
    reports: Option<Amounts>,
    keeps: BTreeMap<Name, &'static str>,
}

/// The book each lock read, by thing and instant.
type Books = BTreeMap<(Name, i64), Result<Basis, &'static str>>;
pub struct House {
    story: RefCell<Story>,
    kept: Kept,
    now: Cell<i64>,
    /// When this copy of the book was read, and for how long it may be used.
    heard: Option<(i64, i64)>,
    /// Hands the library its rules and facts in the opposite order.
    reversed: bool,
    signed: RefCell<BTreeMap<usize, NativeEvidence>>,
    /// Each person's public key, derived once: it is the slow step in a debug build.
    keys: RefCell<BTreeMap<Name, Principal>>,
    shown: RefCell<BTreeMap<BTreeMap<Name, Shown>, Evidence>>,
    sources: RefCell<BTreeMap<String, SourceRef>>,
    books: RefCell<Books>,
    habits: RefCell<Habits>,
    held: Cell<usize>,
    pub log: RefCell<Vec<Entry>>,
    pub done: RefCell<Vec<Done>>,
}

pub struct Turn;
pub struct Lock<'a> {
    house: &'a House,
    ask: Ask,
}
/// The resource's hold on one prepared effect; dropping it lets go.
pub struct Held<'a> {
    house: &'a House,
    exact: Fingerprint,
}
impl Drop for Held<'_> {
    fn drop(&mut self) {
        self.house.held.set(self.house.held.get() - 1);
    }
}
pub struct Opened<'a> {
    record: DecisionRecord<Request>,
    lease: Lease<Lock<'a>, Request>,
}
/// A use still going on: each further unit asks the lock again.
pub struct Job<'a> {
    ask: Ask,
    request: String,
    lease: Lease<Lock<'a>, Request>,
}
enum Passed<'a> {
    Judged(Box<DecisionRecord<Request>>),
    Stopped(Box<DecisionRecord<Request>>, String),
    Opened(Box<Opened<'a>>),
}

fn scope(terms: &Terms) -> Scope {
    Scope {
        person: None,
        application: None,
        coverage: Coverage::Set(
            (terms.things.iter())
                .map(|t| Resource::new(*t).unwrap())
                .collect(),
        ),
        operations: (terms.may.iter())
            .map(|o| Operation::new(*o).unwrap())
            .collect(),
        interval: Interval::new(terms.from, terms.until).expect("a window has a first instant"),
        redelegations: terms.passes,
        bounds: terms.ceilings.iter().map(|(k, v)| (id(k), *v)).collect(),
    }
}
fn page(note: usize) -> SourceRef {
    reference(format!("note/{note}").as_bytes())
}
/// The bytes the resource is asked to act on: what the ask itself commands.
fn body(ask: &Ask) -> Vec<u8> {
    serde_json::to_vec(&(ask.op, ask.thing, &ask.amounts, ask.body)).unwrap()
}
fn why(error: TransitionError<&'static str>) -> String {
    match error {
        TransitionError::ContextChanged => "the book changed after the lock judged".into(),
        TransitionError::Resource(reason) => reason.into(),
    }
}

impl<'a> ResourceGuard<Request> for Lock<'a> {
    type Action = Turn;
    type Witness = Held<'a>;
    type Output = Opened<'a>;
    type Error = &'static str;
    fn ingress(&self) -> Ingress {
        self.house.ingress(&self.ask)
    }
    fn current(&mut self) -> Result<Basis, Self::Error> {
        self.house.book(self.ask.thing, self.house.now.get())
    }
    fn prepare(
        &mut self,
        effect: &Effect<Turn, Request>,
        obligations: &BTreeSet<Obligation>,
    ) -> Result<Held<'a>, Self::Error> {
        if !obligations.is_empty() {
            return Err("unknown mandatory condition");
        }
        let exact = effect.fingerprint();
        let seen = self.house.done.borrow().iter().any(|d| d.effect == exact);
        if self.house.habits.borrow().remembers && seen {
            return Err(TWICE);
        }
        self.house.held.set(self.house.held.get() + 1);
        Ok(Held {
            house: self.house,
            exact,
        })
    }
    fn commit(
        &mut self,
        authorized: Authorized<'_, Self, Request>,
    ) -> Result<Opened<'a>, Self::Error> {
        let contract = LeaseContract::new(id("job"), CHECK_WITHIN).unwrap();
        let (effect, held, record, lease) = authorized.into_lease(contract);
        if held.exact != effect.fingerprint() {
            return Err("another effect was prepared");
        }
        let (house, ask) = (self.house, &self.ask);
        let mut habits = house.habits.borrow_mut();
        let reported = habits.reports.take().unwrap_or_default();
        let used = |what: &Name| reported.get(what).copied().unwrap_or(ask.amounts[what]);
        if ask
            .amounts
            .keys()
            .any(|what| used(what) > ask.amounts[what])
        {
            return Err(OVERUSED);
        }
        let counted = |what: &Name| Some(habits.counts.get(what)?.of(ask.who, ask.thing, what));
        for key in ask.amounts.keys().filter_map(counted).collect::<Vec<_>>() {
            *habits.spent.entry(key).or_default() += used(&key.2);
        }
        let e = effect.exercise();
        let named = |amounts: &BTreeMap<Id, i64>| {
            amounts
                .iter()
                .map(|(k, v)| (k.as_str().into(), *v))
                .collect()
        };
        house.done.borrow_mut().push(Done {
            who: house.name(e.key().expect("a key asked")),
            op: e.operation().as_str().into(),
            thing: e.resource().as_str().into(),
            at: record.at,
            stated: named(e.amounts()),
            used: ask
                .amounts
                .keys()
                .map(|what| (what.to_string(), used(what)))
                .collect(),
            body: effect.arguments().to_vec(),
            effect: effect.fingerprint(),
        });
        Ok(Opened { record, lease })
    }
}
impl Default for House {
    fn default() -> Self {
        Self::kept(Kept::ByHand)
    }
}
impl House {
    fn kept(kept: Kept) -> Self {
        Self {
            story: RefCell::default(),
            kept,
            now: Cell::new(0),
            heard: None,
            reversed: false,
            signed: RefCell::default(),
            keys: RefCell::default(),
            shown: RefCell::default(),
            sources: RefCell::default(),
            books: RefCell::default(),
            habits: RefCell::default(),
            held: Cell::new(0),
            log: RefCell::default(),
            done: RefCell::default(),
        }
    }
    /// A house whose book is hand-built rules and facts.
    pub fn new() -> Self {
        Self::default()
    }
    /// A house whose seats are decided in a canon record, read through the
    /// library's canon adapter when that feature is built; by hand otherwise.
    pub fn decided() -> Self {
        #[cfg(feature = "canon")]
        return Self::kept(Kept::InCanon);
        #[cfg(not(feature = "canon"))]
        Self::new()
    }
    pub fn in_canon(&self) -> bool {
        self.kept != Kept::ByHand
    }
    /// Another computer with this house's book and notes as they stand now,
    /// and an empty logbook of its own.
    pub fn copy(&self) -> Self {
        let mut copy = Self::kept(self.kept);
        copy.story = self.story.clone();
        copy.now = self.now.clone();
        copy.signed = self.signed.clone();
        copy.keys = self.keys.clone();
        (copy.heard, copy.reversed) = (self.heard, self.reversed);
        copy
    }
    /// A copy that may be used for `good_for` from now, then must be read again.
    pub fn copy_good_for(&self, good_for: i64) -> Self {
        let mut copy = self.copy();
        copy.heard = Some((self.now.get(), good_for));
        copy
    }
    pub fn reversed(mut self) -> Self {
        self.reversed = true;
        self
    }
    pub fn story(&self) -> Story {
        self.story.borrow().clone()
    }
    fn write<T>(&self, change: impl FnOnce(&mut Story) -> T) -> T {
        self.books.borrow_mut().clear();
        change(&mut self.story.borrow_mut())
    }

    pub fn on(&self, day: i64) -> &Self {
        self.now.set(day);
        self
    }
    /// A founder of a seat: there from the story's first instant.
    pub fn sits(&self, who: Name, seat: Name) {
        self.sources.borrow_mut().clear();
        self.write(|story| {
            story.meet(who);
            story.sittings.push(Sitting {
                seat,
                who,
                proposed: None,
                yes: BTreeMap::new(),
                left: None,
            });
        });
    }
    /// The house decides: from now, `seat`'s yes is required for these things,
    /// and can give at most these terms.
    pub fn rule(&self, seat: Name, terms: Terms) {
        let since = self.now.get();
        self.write(|story| story.rules.push(Rule { seat, terms, since }));
    }
    /// The plain case: a person's own seat, and a rule with no limit but the things.
    pub fn owns(&self, who: Name, things: &[Name], may: &[Name]) {
        self.sits(who, who);
        self.rule(who, terms(things, may).passes(u8::MAX));
    }
    pub fn proposes(&self, by: Name, who: Name, seat: Name) -> usize {
        let at = self.now.get();
        self.write(|story| {
            story.meet(by);
            story.meet(who);
            story.sittings.push(Sitting {
                seat,
                who,
                proposed: Some((by, at)),
                yes: BTreeMap::new(),
                left: None,
            });
            story.sittings.len() - 1
        })
    }
    pub fn accepts(&self, founder: Name, sitting: usize) {
        let at = self.now.get();
        self.write(|story| story.sittings[sitting].yes.insert(founder, at));
    }
    pub fn leaves(&self, who: Name, seat: Name) {
        let at = self.now.get();
        self.write(|story| {
            let mut there = story.sittings.iter_mut();
            let sitting = there.find(|s| s.who == who && s.seat == seat && s.left.is_none());
            sitting.expect("in the seat").left = Some(at);
        });
    }
    /// The book-keeper has seen two successors claim one seat.
    pub fn forks(&self, seat: Name, branches: [Name; 2]) {
        assert!(!self.in_canon(), "the canon adapter reports no frozen seat");
        let at = self.now.get();
        self.write(|story| story.forks.push((seat, at, branches)));
    }

    fn add(&self, note: Note) -> NoteId {
        let seat = note.seat;
        self.write(|story| {
            story.meet(note.by);
            story.meet(note.to);
            story.notes.push(note);
            NoteId {
                n: story.notes.len() - 1,
                seat,
            }
        })
    }
    /// A first note, signed by `by` for their own seat.
    pub fn note(&self, by: Name, to: Name, terms: Terms) -> NoteId {
        self.note_as(by, by, to, terms)
    }
    /// A first note for a seat that is not named after its signer.
    pub fn note_as(&self, seat: Name, by: Name, to: Name, terms: Terms) -> NoteId {
        self.add(Note {
            seat,
            by,
            to,
            under: None,
            terms,
            signed_as: None,
            written: self.now.get(),
            withdrawn: None,
        })
    }
    /// The holder of `above` passes it on.
    pub fn pass(&self, above: NoteId, to: Name, terms: Terms) -> NoteId {
        let by = self.story.borrow().notes[above.n].to;
        self.pass_by(above, by, to, terms)
    }
    /// A note that claims to hang under `above`, whoever signed it.
    pub fn pass_by(&self, above: NoteId, by: Name, to: Name, terms: Terms) -> NoteId {
        self.add(Note {
            seat: above.seat,
            by,
            to,
            under: Some(above.n),
            terms,
            signed_as: None,
            written: self.now.get(),
            withdrawn: None,
        })
    }
    /// The same signed note with a term changed afterwards.
    pub fn edit(&self, note: NoteId, change: impl FnOnce(Terms) -> Terms) -> NoteId {
        let mut edited = self.story.borrow().notes[note.n].clone();
        edited.signed_as = Some(edited.terms.clone());
        edited.terms = change(edited.terms);
        assert_ne!(Some(&edited.terms), edited.signed_as.as_ref());
        self.add(edited)
    }
    /// The book records, from now, that the note no longer stands.
    pub fn withdraw(&self, note: NoteId) {
        assert!(
            !self.in_canon(),
            "the canon adapter carries no fact about one note"
        );
        let at = self.now.get();
        self.write(|story| story.notes[note.n].withdrawn = Some(at));
    }

    /// The resource states `what` as each asker's running total on a thing.
    pub fn counts(&self, what: Name) {
        self.tallies(what, Tally::Each);
    }
    /// The resource states `what` as a running total, and says whose.
    pub fn tallies(&self, what: Name, whose: Tally) {
        self.habits.borrow_mut().counts.insert(what, whose);
    }
    pub fn spent(&self, who: Name, thing: Name, what: Name) -> i64 {
        let habits = self.habits.borrow();
        let whose = habits.counts.get(what).copied().unwrap_or(Tally::Each);
        let total = habits.spent.get(&whose.of(who, thing, what));
        total.copied().unwrap_or(0)
    }
    /// Uses that ended, or a period that turned over: the count goes down.
    pub fn ends(&self, who: Name, thing: Name, what: Name, amount: i64) {
        let mut habits = self.habits.borrow_mut();
        let whose = habits.counts.get(what).copied().unwrap_or(Tally::Each);
        *habits.spent.entry(whose.of(who, thing, what)).or_default() -= amount;
    }
    /// What the resource has on file about `who`: it states this when the ask
    /// leaves `what` out.
    pub fn knows(&self, who: Name, thing: Name, what: Name, amount: i64) {
        let mut habits = self.habits.borrow_mut();
        habits.knows.insert((who, thing, what), amount);
    }
    /// Every count back to nothing, and nothing on file.
    pub fn forgets(&self) {
        let mut habits = self.habits.borrow_mut();
        habits.spent.clear();
        habits.knows.clear();
    }
    /// The resource keeps each request it performed and will not do one twice.
    pub fn remembers(&self) {
        self.habits.borrow_mut().remembers = true;
    }
    /// A resource that states `stated` for `what`, whatever its body commands.
    pub fn misstates(&self, what: Name, stated: i64) {
        self.habits.borrow_mut().misstates = Some((what, stated));
    }
    /// What the next job will turn out to have used.
    pub fn will_use(&self, what: Name, used: i64) {
        self.habits.borrow_mut().reports = Some([(what, used)].into());
    }
    pub fn keeps(&self, thing: Name, contents: &'static str) {
        self.habits.borrow_mut().keeps.insert(thing, contents);
    }
    /// Prepared effects the resource is holding for right now.
    pub fn holding(&self) -> usize {
        self.held.get()
    }

    fn seed(&self, who: Name) -> u8 {
        let place = self.story.borrow().people.iter().position(|p| *p == who);
        place.expect("everyone in a story is met before they act") as u8 + 1
    }
    fn key(&self, who: Name) -> Principal {
        let known = self.keys.borrow().get(who).copied();
        known.unwrap_or_else(|| {
            let key = person(self.seed(who));
            self.keys.borrow_mut().insert(who, key);
            key
        })
    }
    fn name(&self, key: Principal) -> String {
        let people = self.story.borrow().people.clone();
        let found = people.into_iter().find(|p| self.key(p) == key);
        found.map_or("someone unknown".into(), String::from)
    }
    /// The identity of one rule: its seat and terms, as the book's page for it.
    fn source(&self, rule: &Rule) -> SourceRef {
        let key = format!("{}: {:?}", rule.seat, rule.terms);
        if let Some(found) = self.sources.borrow().get(&key) {
            return found.clone();
        }
        let source = match self.kept {
            Kept::ByHand => reference(key.as_bytes()),
            #[cfg(feature = "canon")]
            Kept::InCanon => {
                let binding = record::binding(rule, scope(&rule.terms));
                let alone = record::establish(&self.story.borrow(), 0, vec![binding]);
                alone.expect("a record's own rule").policies()[0]
                    .source
                    .clone()
            }
        };
        self.sources.borrow_mut().insert(key, source.clone());
        source
    }
    /// A note's signed bytes, made once.
    fn signed(&self, n: usize) -> NativeEvidence {
        if let Some(found) = self.signed.borrow().get(&n) {
            return found.clone();
        }
        let story = self.story.borrow();
        let note = &story.notes[n];
        let cited = story.rule(note.seat, note.written);
        let mut sources: BTreeSet<SourceRef> =
            [cited.map_or(page(usize::MAX), |r| self.source(r))].into();
        if !self.in_canon() {
            sources.insert(page(n));
        }
        let body = |terms: &Terms| Body::Delegation {
            owner: Owner::new(note.seat).unwrap(),
            holder: self.key(note.to),
            scope: scope(terms),
            sources: sources.clone(),
        };
        let by = self.seed(note.by);
        let mut signed = native::sign(body(note.signed_as.as_ref().unwrap_or(&note.terms)), by);
        if note.signed_as.is_some() {
            let mut envelope: Envelope = serde_json::from_slice(&signed.bytes).unwrap();
            envelope.body = serde_json::to_vec(&body(&note.terms)).unwrap();
            signed.bytes = serde_json::to_vec(&envelope).unwrap();
        }
        self.signed.borrow_mut().insert(n, signed.clone());
        signed
    }
    fn evidence(&self, shows: &BTreeMap<Name, Shown>, log: &[Entry]) -> Evidence {
        if let Some(found) = self.shown.borrow().get(shows) {
            return found.clone();
        }
        let evidence = self.gather(shows, log);
        if !shows.values().any(|s| matches!(s, Shown::Slip(_))) {
            self.shown
                .borrow_mut()
                .insert(shows.clone(), evidence.clone());
        }
        evidence
    }
    fn gather(&self, shows: &BTreeMap<Name, Shown>, log: &[Entry]) -> Evidence {
        let proof = |shown: &Shown| match shown {
            Shown::No => OwnerProof::Absent,
            Shown::Note(n) => {
                let mut chain = vec![self.signed(*n)];
                let mut above = self.story.borrow().notes[*n].under;
                while let Some(n) = above {
                    chain.insert(0, self.signed(n));
                    above = self.story.borrow().notes[n].under;
                }
                OwnerProof::Native(chain)
            }
            Shown::Slip(i) => OwnerProof::Native(vec![NativeEvidence {
                codec: native::codec().id,
                bytes: serde_json::to_vec(&log[*i].record).unwrap(),
            }]),
        };
        let mut entries: Vec<_> = shows.iter().collect();
        if self.reversed {
            entries.reverse();
        }
        let proofs = entries.into_iter();
        Evidence::new(proofs.map(|(seat, shown)| (Owner::new(*seat).unwrap(), proof(shown))))
            .unwrap()
    }
    /// What the resource measured for this ask, in its own way of counting.
    fn states(&self, ask: &Ask) -> Amounts {
        let habits = self.habits.borrow();
        let state = |(what, amount): (&Name, &i64)| {
            let whose = habits.counts.get(what);
            let spent = whose.and_then(|w| habits.spent.get(&w.of(ask.who, ask.thing, what)));
            let stated = match habits.misstates {
                Some((lied, stated)) if lied == *what => stated,
                _ if whose.is_some() => spent.copied().unwrap_or(0) + amount,
                _ => *amount,
            };
            (*what, stated)
        };
        let on_file = habits
            .knows
            .iter()
            .filter_map(|((who, thing, what), amount)| {
                let theirs = *who == ask.who && *thing == ask.thing;
                (theirs && !ask.amounts.contains_key(what)).then_some((*what, *amount))
            });
        ask.amounts.iter().map(state).chain(on_file).collect()
    }
    fn ingress(&self, ask: &Ask) -> Ingress {
        let key = self.key(ask.who);
        Ingress::profile(
            Actor::Key { key },
            Subject::Principal { principal: key },
            AuthorityUse::Personal,
            Operation::new(ask.op).unwrap(),
            Resource::new(ask.thing).unwrap(),
        )
        .measured(self.states(ask).iter().map(|(k, v)| (id(k), *v)).collect())
    }
    /// The book as the lock on `thing` reads it at one instant.
    pub fn book(&self, thing: Name, at: i64) -> Result<Basis, &'static str> {
        if let Some(found) = self.books.borrow().get(&(thing, at)) {
            return found.clone();
        }
        let read = self.read_book(thing, at);
        self.books.borrow_mut().insert((thing, at), read.clone());
        read
    }
    fn read_book(&self, thing: Name, at: i64) -> Result<Basis, &'static str> {
        let story = self.story.borrow();
        let (read_at, recheck) = match self.heard {
            Some((heard, good_for)) => (heard, Recheck::Before(heard + good_for)),
            None => (at, Recheck::OnSourceChange),
        };
        let rules = story.rules_for(thing, read_at);
        if rules.is_empty() {
            return Err(NO_DOOR);
        }
        let basis = match self.kept {
            Kept::ByHand => {
                let key = |who: &Name| self.key(who);
                let policy = |rule: &&Rule| Policy {
                    owner: Owner::new(rule.seat).unwrap(),
                    source: self.source(rule),
                    scope: scope(&rule.terms),
                    approval: ApprovalRule::Delegated(
                        story.holders(rule.seat, read_at).iter().map(key).collect(),
                    ),
                    actor: None,
                    effect: None,
                    requires: Default::default(),
                    admitters: Default::default(),
                    carriers: [native::codec().id].into(),
                    obligations: Default::default(),
                };
                let ruled = |rule: &&Rule| Fact {
                    source: self.source(rule),
                    state: match story.fork(rule.seat, read_at) {
                        Some(branches) => FactState::Frozen(
                            branches.iter().map(|b| reference(b.as_bytes())).collect(),
                        ),
                        None => FactState::Established,
                    },
                };
                let noted = |(n, note): (usize, &Note)| Fact {
                    source: page(n),
                    state: match note.withdrawn {
                        Some(withdrawn) if withdrawn <= read_at => {
                            FactState::Refused(Reason::Profile(id("withdrawn")))
                        }
                        _ => FactState::Established,
                    },
                };
                let mut policies: Vec<Policy> = rules.iter().map(policy).collect();
                let mut facts: Vec<Fact> = rules.iter().map(ruled).collect();
                let written = story.notes.iter().enumerate();
                facts.extend(written.filter(|(_, n)| n.written <= read_at).map(noted));
                if self.reversed {
                    policies.reverse();
                    facts.reverse();
                }
                let codecs = vec![native::codec()];
                Basis::interpreted(id("house-book"), read_at, policies, facts, codecs, recheck)
                    .expect("a well-formed book")
            }
            #[cfg(feature = "canon")]
            Kept::InCanon => {
                let bindings = rules.iter().map(|r| record::binding(r, scope(&r.terms)));
                record::establish(&story, read_at, bindings.collect()).expect("a readable record")
            }
        };
        basis.observed_at(at).map_err(|_| STALE)
    }

    /// The ask as the lock sees it: its amounts are what the resource states.
    fn seen(&self, ask: &Ask) -> Ask {
        Ask {
            amounts: self.states(ask),
            ..ask.clone()
        }
    }
    fn stamp(&self, mut ask: Ask) -> (Ask, String) {
        if !self.story.borrow().people.contains(&ask.who) {
            self.write(|story| story.meet(ask.who));
        }
        self.now.set(ask.at.unwrap_or(self.now.get()));
        ask.at = Some(self.now.get());
        let request = match ask.request {
            Some(named) => named.to_string(),
            None => format!("ask-{}", self.log.borrow().len()),
        };
        (ask, request)
    }
    /// Ask the lock and, if it opens, have the resource perform the effect.
    pub fn turn(&self, ask: Ask) -> Answer {
        self.run(ask, || {}).0
    }
    /// The same, with something happening after the resource has prepared the
    /// effect and before it commits.
    pub fn turn_while(&self, ask: Ask, between: impl FnOnce()) -> Answer {
        self.run(ask, between).0
    }
    /// A use that goes on: the first unit now, the rest by `next`.
    pub fn start(&self, ask: Ask) -> (Answer, Option<Job<'_>>) {
        self.run(ask, || {})
    }
    fn run(&self, ask: Ask, between: impl FnOnce()) -> (Answer, Option<Job<'_>>) {
        let (ask, request) = self.stamp(ask);
        let seen = self.seen(&ask);
        let evidence = self.evidence(&ask.shows, &self.log.borrow());
        let lock = Lock {
            house: self,
            ask: ask.clone(),
        };
        let effect = lock.ingress().effect::<Turn>(id(&request), body(&ask));
        let effect = effect.expect("a person asking for themselves");
        let passed = with_resource(lock, |live| {
            let proof = match live.derive(effect, &evidence) {
                Ok(proof) => proof,
                Err(DeriveError::Judgment(record)) => return Passed::Judged(record),
                Err(other) => panic!("the lock built an ask its own ingress refuses: {other}"),
            };
            let judged = Box::new(proof.record().clone());
            let ready = match live.prepare(proof) {
                Ok(ready) => ready,
                Err(stopped) => return Passed::Stopped(judged, why(stopped)),
            };
            between();
            match live.execute(ready) {
                Ok(opened) => Passed::Opened(Box::new(opened)),
                Err(stopped) => Passed::Stopped(judged, why(stopped)),
            }
        });
        self.close(ask, seen, request, passed.map_err(String::from))
    }
    /// One effect on state the caller owns, through the library's `atomic`:
    /// `apply` runs once if every seat says yes, and not at all otherwise.
    pub fn turn_as_one<S>(&self, ask: Ask, state: S, apply: impl FnOnce(S)) -> Answer {
        let (ask, request) = self.stamp(ask);
        let seen = self.seen(&ask);
        let evidence = self.evidence(&ask.shows, &self.log.borrow());
        let ingress = self.ingress(&ask);
        let effect = ingress.effect::<Turn>(id(&request), body(&ask)).unwrap();
        let Ok(basis) = self.book(ask.thing, self.now.get()) else {
            return self.settle(seen, None, Some(NO_DOOR.into()), false);
        };
        let who = ask.who.to_string();
        let commit = |effect: Effect<Turn, Request>, state: S, record: DecisionRecord<Request>| {
            apply(state);
            let e = effect.exercise();
            self.done.borrow_mut().push(Done {
                who,
                op: e.operation().as_str().into(),
                thing: e.resource().as_str().into(),
                at: record.at,
                stated: BTreeMap::new(),
                used: BTreeMap::new(),
                body: effect.arguments().to_vec(),
                effect: effect.fingerprint(),
            });
            record
        };
        match atomic(
            basis,
            ingress,
            Purpose::Live,
            state,
            effect,
            &evidence,
            commit,
        ) {
            Ok(record) => self.settle(seen, Some(record), None, true),
            Err(AtomicError::Derive(DeriveError::Judgment(record))) => {
                self.settle(seen, Some(*record), None, false)
            }
            Err(other) => panic!("a fixed book and an owned state cannot stop: {other}"),
        }
    }
    /// The next unit of a running job, judged afresh at the story's present.
    pub fn next<'a>(&'a self, job: Job<'a>) -> (Answer, Option<Job<'a>>) {
        let mut ask = job.ask;
        ask.at = Some(self.now.get());
        let seen = self.seen(&ask);
        let lock = Lock {
            house: self,
            ask: ask.clone(),
        };
        let passed = match job.lease.execute_unit(lock) {
            Ok(opened) => Ok(Passed::Opened(Box::new(opened))),
            Err(LeaseError::Derivation(DeriveError::Judgment(record))) => {
                Ok(Passed::Judged(record))
            }
            Err(LeaseError::CheckBoundary) => Err(UNCHECKED.into()),
            Err(LeaseError::Resource(reason)) => Err(reason.into()),
            Err(LeaseError::Transition(stopped)) => Err(why(stopped)),
            Err(LeaseError::Derivation(other)) => panic!("a unit is its first ask again: {other}"),
        };
        self.close(ask, seen, job.request, passed)
    }
    fn close<'a>(
        &'a self,
        ask: Ask,
        seen: Ask,
        request: String,
        passed: Result<Passed<'a>, String>,
    ) -> (Answer, Option<Job<'a>>) {
        let (record, stopped, lease) = match passed {
            Ok(Passed::Judged(record)) => (Some(*record), None, None),
            Ok(Passed::Stopped(record, why)) => (Some(*record), Some(why), None),
            Ok(Passed::Opened(opened)) => (Some(opened.record), None, Some(opened.lease)),
            Err(why) => (None, Some(why), None),
        };
        let answer = self.settle(seen, record, stopped, lease.is_some());
        let job = lease.map(|lease| Job {
            ask,
            request,
            lease,
        });
        (answer, job)
    }
    /// Write the logbook's line for one ask.
    fn settle(
        &self,
        seen: Ask,
        record: Option<DecisionRecord<Request>>,
        stopped: Option<String>,
        done: bool,
    ) -> Answer {
        let judged = match (&record, stopped.as_deref()) {
            (Some(record), _) => self.read(record),
            (None, Some(NO_DOOR)) => Judged::of(BTreeMap::new()),
            (None, _) => Judged {
                said: Said::NoAnswer,
                seats: BTreeMap::new(),
            },
        };
        let kept = self.habits.borrow().keeps.get(seen.thing).copied();
        let answer = Answer {
            said: judged.said,
            seats: judged.seats,
            done,
            stopped: stopped.filter(|why| why != NO_DOOR),
            gave: kept.filter(|_| done),
        };
        self.log.borrow_mut().push(Entry {
            ask: seen,
            record,
            answer: answer.clone(),
        });
        answer
    }
    /// A receipt in the story's words. The verdict is the library's own; only
    /// each seat's reason is put into the model's vocabulary.
    fn read(&self, record: &DecisionRecord<Request>) -> Judged {
        let names = |ids: &BTreeSet<Id>| ids.iter().map(|k| k.as_str().into()).collect();
        let voice = |decision: &OwnerDecision| match decision {
            OwnerDecision::Permitted { .. } => Voice::Yes,
            OwnerDecision::Refused(Reason::Exceeds { key, limit }) => Voice::Over {
                what: key.as_str().into(),
                limit: *limit,
            },
            OwnerDecision::Refused(_) | OwnerDecision::NotApplicable => Voice::No,
            OwnerDecision::Undetermined(need) if !need.conflicts.is_empty() => Voice::Frozen,
            OwnerDecision::Undetermined(need) if !need.amounts.is_empty() => {
                Voice::NeedsAmount(names(&need.amounts))
            }
            OwnerDecision::Undetermined(need)
                if need.sources.is_empty() && need.codecs.is_empty() && !need.admission =>
            {
                Voice::NeedsNote {
                    from: need.issuers.iter().map(|key| self.name(*key)).collect(),
                }
            }
            other => Voice::Unread(format!("{other:?}")),
        };
        Judged {
            said: match record.decision {
                Decision::Permitted => Said::Opens,
                Decision::Refused => Said::Refused,
                Decision::Undetermined => Said::NotYet,
                Decision::NotApplicable => Said::NoDoor,
            },
            seats: (record.owners.iter())
                .map(|o| (o.owner.as_str().to_string(), voice(&o.decision)))
                .collect(),
        }
    }

    /// The evidence one logged ask was judged on, rebuilt from the notes.
    pub fn shown(&self, entry: &Entry) -> Evidence {
        self.evidence(&entry.ask.shows, &self.log.borrow())
    }
    /// One receipt, replayed by the library against this house's book and notes.
    pub fn replays(&self, entry: &Entry, log: &[Entry]) -> Result<(), ReplayError> {
        let Some(record) = &entry.record else {
            return Ok(());
        };
        let basis = self.book(entry.ask.thing, record.at);
        let basis = basis.map_err(|_| ReplayError::ContextChanged)?;
        let shown = self.evidence(&entry.ask.shows, log);
        record.replay(&basis, &shown).map(drop)
    }
    /// Someone who was not there, with only this house's book, notes and
    /// logbook, recomputes every answer.
    pub fn audit(&self) -> Vec<Finding> {
        self.check(&self.log.borrow(), &self.done.borrow(), true)
    }
    /// The same check of a logbook and a list of effects handed over, against
    /// this house's book and notes. Without `replay` it recounts by the plain
    /// model and matches effects to receipts, and leaves the library out.
    pub fn check(&self, log: &[Entry], done: &[Done], replay: bool) -> Vec<Finding> {
        let reader = self.copy();
        let story = reader.story();
        let mut findings = vec![];
        let mut unmatched: Vec<Fingerprint> = done.iter().map(|d| d.effect).collect();
        for (i, entry) in log.iter().enumerate() {
            let Some(record) = &entry.record else {
                continue;
            };
            let asked = reader.ingress(&Ask {
                amounts: Amounts::new(),
                ..entry.ask.clone()
            });
            let amounts = entry.ask.amounts.iter().map(|(k, v)| (id(k), *v)).collect();
            let its_own = record
                .exercise
                .matches_ingress(&asked.measured(amounts))
                .is_ok()
                && Some(record.at) == entry.ask.at;
            if !its_own || reader.read(record) != model::answer(&story, &entry.ask) {
                findings.push(Finding::Recount(i));
            }
            let replayed = replay.then(|| reader.replays(entry, log));
            if let Some(Err(changed)) = replayed {
                findings.push(Finding::Receipt(i, changed));
            }
            if entry.answer.done {
                let effect = unmatched
                    .iter()
                    .position(|f| *f == record.exercise_fingerprint);
                match effect.filter(|_| record.decision == Decision::Permitted) {
                    Some(found) => drop(unmatched.remove(found)),
                    None => findings.push(Finding::NothingDone(i)),
                }
            }
        }
        for left in unmatched {
            let effect = done.iter().position(|d| d.effect == left).unwrap();
            findings.push(Finding::NoReceipt(effect));
        }
        findings
    }
    /// Every entry of the logbook, against the plain model alone.
    pub fn disagreements(&self) -> Vec<(Ask, Judged, Judged)> {
        let story = self.story();
        let log = self.log.borrow();
        let judged = log.iter().filter(|e| e.answer.said != Said::NoAnswer);
        judged
            .map(|e| {
                (
                    e.ask.clone(),
                    e.answer.judged(),
                    model::answer(&story, &e.ask),
                )
            })
            .filter(|(_, library, model)| library != model)
            .collect()
    }
}

/// A complete small grid of asks: everyone, every operation, every thing, the
/// instants at and either side of each boundary, the amounts at, under and
/// over each ceiling and unstated, and each thing that could be shown a seat.
#[derive(Clone, Debug)]
pub struct Grid {
    pub who: Vec<Name>,
    pub ops: Vec<Name>,
    pub things: Vec<Name>,
    pub times: Vec<i64>,
    pub amounts: Vec<Amounts>,
    pub shows: Vec<BTreeMap<Name, Shown>>,
}
impl Grid {
    pub fn of(house: &House) -> Self {
        let story = house.story();
        let all = || {
            story
                .rules
                .iter()
                .map(|r| &r.terms)
                .chain(story.notes.iter().map(|n| &n.terms))
        };
        let named = |pick: fn(&Terms) -> &BTreeSet<Name>| -> Vec<Name> {
            let found: BTreeSet<Name> = all().flat_map(|t| pick(t).iter().copied()).collect();
            found.into_iter().collect()
        };
        let mut edges: BTreeSet<i64> = all().flat_map(|t| [t.from, t.until]).collect();
        edges.extend(story.rules.iter().map(|r| r.since));
        edges.extend(story.notes.iter().filter_map(|n| n.withdrawn));
        edges.extend(story.forks.iter().map(|f| f.1));
        for s in &story.sittings {
            edges.extend(
                s.proposed
                    .map(|p| p.1)
                    .into_iter()
                    .chain(s.left)
                    .chain(s.yes.values().copied()),
            );
        }
        // No ask comes before the book has a page for each note it may be shown.
        let first = story
            .notes
            .iter()
            .map(|n| n.written)
            .max()
            .unwrap_or(0)
            .max(0);
        let real = edges.into_iter().filter(|e| ![ALWAYS, FOREVER].contains(e));
        let times: BTreeSet<i64> = real
            .flat_map(|e| [e - 1, e, e + 1])
            .filter(|t| *t >= first)
            .collect();
        let mut amounts = vec![Amounts::new()];
        let ceilings: BTreeSet<(Name, i64)> = all()
            .flat_map(|t| t.ceilings.iter().map(|(k, v)| (*k, *v)))
            .collect();
        let quantities: BTreeSet<Name> = ceilings.iter().map(|c| c.0).collect();
        for what in quantities {
            let limits = ceilings.iter().filter(|c| c.0 == what);
            let near: BTreeSet<i64> = limits.flat_map(|c| [c.1 - 1, c.1, c.1 + 1]).collect();
            let stated = |sofar: &Amounts| {
                let with = |n: &i64| {
                    sofar
                        .iter()
                        .map(|(k, v)| (*k, *v))
                        .chain([(what, *n)])
                        .collect()
                };
                near.iter().map(with).collect::<Vec<Amounts>>()
            };
            let more: Vec<Amounts> = amounts.iter().flat_map(stated).collect();
            amounts.extend(more);
        }
        let mut shows = vec![BTreeMap::new()];
        let seats: BTreeSet<Name> = story.rules.iter().map(|r| r.seat).collect();
        for seat in seats {
            let notes = story
                .notes
                .iter()
                .enumerate()
                .filter(|(_, n)| n.seat == seat);
            let options: Vec<Shown> = [Shown::No]
                .into_iter()
                .chain(notes.map(|(n, _)| Shown::Note(n)))
                .collect();
            let shown = |sofar: &BTreeMap<Name, Shown>| {
                let with = |s: &Shown| {
                    sofar
                        .iter()
                        .map(|(k, v)| (*k, *v))
                        .chain([(seat, *s)])
                        .collect()
                };
                options
                    .iter()
                    .map(with)
                    .collect::<Vec<BTreeMap<Name, Shown>>>()
            };
            let more: Vec<_> = shows.iter().flat_map(shown).collect();
            shows.extend(more);
        }
        Self {
            who: story.people.clone(),
            ops: named(|t| &t.may),
            things: named(|t| &t.things),
            times: times.into_iter().collect(),
            amounts,
            shows,
        }
    }
    pub fn len(&self) -> usize {
        [
            self.who.len(),
            self.ops.len(),
            self.things.len(),
            self.times.len(),
            self.amounts.len(),
            self.shows.len(),
        ]
        .iter()
        .product()
    }
    pub fn asks(&self) -> Vec<Ask> {
        let mut asks = vec![];
        for (who, op, thing) in self.who.iter().flat_map(|w| {
            self.ops
                .iter()
                .flat_map(move |o| self.things.iter().map(move |t| (*w, *o, *t)))
        }) {
            for at in &self.times {
                for amounts in &self.amounts {
                    for shows in &self.shows {
                        asks.push(Ask {
                            at: Some(*at),
                            amounts: amounts.clone(),
                            shows: shows.clone(),
                            ..ask(who, op, thing)
                        });
                    }
                }
            }
        }
        asks
    }
}
