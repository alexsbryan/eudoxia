//! One interpreter of group history, from what lines already carry: each
//! author's `prev` chain, the office holder's chain, and full-ID references.
//! Two strata: each act is lawful in its own causal past (binding, invitation,
//! redemption, correction chain); then the whole held set resolves the office
//! along its holder's chain, the cuts and exits that chain empowers, and
//! membership. Results are facts and reasons, never execution permits. The
//! carrier verifies its own signatures and states the results here; a signed
//! time is read only against a signed bound (an invite's `until`, a visit's
//! `until`). A visit is judged along its host computer's own chain (`guest`).
use crate::schema::{
    AuthorityChange, AuthorityRef, OfficeDispute, PeopleSnapshot, RecoveryChoice, SourceMember,
};
use alloc::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
    string::String,
    vec,
    vec::Vec,
};
use core::cell::{OnceCell, RefCell};
use core::fmt::Debug;
use serde::Serialize;

#[path = "chains.rs"]
mod chains;
#[path = "guest.rs"]
mod guest;
pub use guest::{GUESTS_DEFAULT, GUESTS_MOST, VISIT_LONGEST};

/// The carrier's own types. Interpretation never inspects them beyond order,
/// equality and whether a device is a computer.
pub trait Vocabulary: Clone + Debug {
    type Id: Ord + Clone + Debug;
    type Person: Clone + Eq + Debug;
    type Device: Copy + Eq + Debug;
    fn computer(device: &Self::Device) -> bool;
}
type Id<C> = <C as Vocabulary>::Id;
type Ref<C> = AuthorityRef<Id<C>>;
type Member<C> = SourceMember<Id<C>, <C as Vocabulary>::Person, <C as Vocabulary>::Device>;
type Snapshot<C> = PeopleSnapshot<Id<C>, <C as Vocabulary>::Person>;
type Change<C> = AuthorityChange<Id<C>, <C as Vocabulary>::Person>;
type Judged<C, T> = Result<T, SourceFailure<Id<C>>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceFault {
    Root,
    Signature,
    /// A line version this build does not read.
    Version,
    Use,
    Binding,
    Rebound,
    BareAdmit,
    Invitation,
    Consent,
    Expired,
    Office,
    Computer,
    Snapshot,
    Stale,
    Cycle,
    Recovery,
    Correction,
    Closure,
    /// A visit past a bound: too long, or its guest's key bound or used.
    Guest,
    /// A visit with none of its host's slots free.
    Full,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SourceFailure<I: Ord> {
    Refused {
        why: SourceFault,
    },
    Missing {
        sources: BTreeSet<AuthorityRef<I>>,
    },
    Frozen {
        source: AuthorityRef<I>,
        branches: BTreeSet<I>,
    },
    MissingApprovals {
        proposal: I,
        people: BTreeSet<String>,
    },
}
fn refused<I: Ord, T>(why: SourceFault) -> Result<T, SourceFailure<I>> {
    Err(SourceFailure::Refused { why })
}
fn missing<I: Ord, T>(source: AuthorityRef<I>) -> Result<T, SourceFailure<I>> {
    Err(SourceFailure::Missing {
        sources: [source].into(),
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SourceOffice<I: Ord> {
    Held {
        source: AuthorityRef<I>,
        key: String,
    },
    Frozen {
        source: AuthorityRef<I>,
        conflict: OfficeConflict<I>,
    },
    Missing {
        sources: BTreeSet<AuthorityRef<I>>,
    },
    Vacant {
        source: AuthorityRef<I>,
        exits: BTreeSet<I>,
    },
    /// Handed on, with neither the recipient's Accept nor the holder's
    /// withdrawal held. Nobody holds it; it is not vacant.
    Pending {
        source: AuthorityRef<I>,
        hand_on: I,
    },
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum OfficeConflict<I: Ord> {
    Claims {
        branches: BTreeSet<I>,
        holder: String,
    },
    Dependency {
        statement: I,
        cause: SourceFailure<I>,
    },
    Recoveries {
        commits: BTreeSet<I>,
        holder: String,
    },
}

/// What an original statement says, in this profile's terms. Signature
/// results (`sound`, `consent`) are the carrier's own checks.
#[derive(Debug, Clone)]
pub enum Act<C: Vocabulary> {
    Invite {
        until: i64,
        device_of: Option<String>,
    },
    Admit {
        person: C::Person,
        key: String,
        /// The admitted key is a well-formed, usable public key.
        sound: bool,
        redemption: Option<Redemption<C>>,
    },
    /// To another key: a hand-on. To the holder's own key: its withdrawal.
    HandOn {
        key: String,
    },
    /// The hand-on recipient's consent, on its own chain.
    Accept {
        hand_on: C::Id,
    },
    Remove {
        key: String,
        through: Vec<C::Id>,
    },
    Meets,
    /// The keeper's setting: how many guests each computer may have at once.
    Slots {
        per_computer: u8,
    },
    /// A visit, on its host computer's chain: the guest's fresh key, until
    /// when, the keeper's setting it is judged under (none: the default), and
    /// whether the guest's key consented to this host (the carrier's check).
    Fill {
        key: String,
        until: i64,
        under: Option<C::Id>,
        consent: bool,
    },
    Correct {
        corrects: C::Id,
        replacement: Option<String>,
    },
    /// An app's statement in its part.
    Data {
        part: String,
    },
    Change(Change<C>),
    /// A member's word of the relay its computer is reached by: its own, so
    /// a register act no Correct undoes.
    Relay,
    /// An older keeper's cutover, deciding nothing here: what it names still
    /// orders history, and it is a register act no Correct undoes.
    Cutover {
        through: Vec<C::Id>,
    },
    /// Not interpreted here; what it names still orders history.
    Other {
        through: Vec<C::Id>,
    },
}
#[derive(Debug, Clone)]
pub struct Redemption<C: Vocabulary> {
    pub invite: C::Id,
    pub device: C::Device,
    /// The admitted key consented to this invitation, person and device.
    pub consent: bool,
}
impl<C: Vocabulary> Act<C> {
    /// Whether this act moves the register: membership, its office, its
    /// relays and its guests. A Correct of one voids nothing.
    fn registers(&self) -> bool {
        !matches!(
            self,
            Self::Correct { .. } | Self::Data { .. } | Self::Other { .. }
        )
    }
    fn part(&self) -> Option<&String> {
        match self {
            Self::Data { part } => Some(part),
            Self::Correct { replacement, .. } => replacement.as_ref(),
            _ => None,
        }
    }
}

/// One verified original line.
#[derive(Debug, Clone)]
pub struct Statement<C: Vocabulary> {
    pub author: String,
    /// The key whose standing the line counts under: its author's, or for
    /// a line under a grant, the grant's person's (its scope is the pass's).
    pub stands_as: String,
    pub prev: Option<C::Id>,
    /// The line's own signed time; read only against a signed bound.
    pub at: i64,
    /// This build reads the line's version.
    pub readable: bool,
    /// Signed on another person's behalf.
    pub delegated: bool,
    pub act: Act<C>,
}
/// Verified originals by id, and ids whose every copy failed verification.
#[derive(Debug, Clone)]
pub struct Evidence<C: Vocabulary> {
    pub held: BTreeMap<C::Id, Statement<C>>,
    pub forged: BTreeSet<C::Id>,
}

/// Explicit trusted initial arrangement, normally verified from native genesis.
/// A request never supplies this value to an owner.
#[derive(Debug, Clone)]
pub struct Roots<C: Vocabulary> {
    members: BTreeMap<String, Member<C>>,
    office: String,
}
impl<C: Vocabulary> Roots<C> {
    pub fn genesis(members: BTreeMap<String, Member<C>>, office: String) -> Judged<C, Self> {
        match members.get(&office) {
            None => refused(SourceFault::Root),
            Some(holder) if !C::computer(&holder.device) => refused(SourceFault::Computer),
            Some(_) => Ok(Self { members, office }),
        }
    }
    pub fn members(&self) -> &BTreeMap<String, Member<C>> {
        &self.members
    }
    pub fn office(&self) -> &str {
        &self.office
    }
    pub fn snapshot(&self) -> Snapshot<C> {
        PeopleSnapshot {
            through: BTreeSet::new(),
            people: people::<C>(&self.members),
        }
    }
}
fn people<C: Vocabulary>(members: &BTreeMap<String, Member<C>>) -> BTreeMap<String, C::Person> {
    members
        .values()
        .map(|m| (m.first.clone(), m.person.clone()))
        .collect()
}

/// An office position: who holds it, from where on their chain, and what
/// supports its power.
#[derive(Clone)]
struct OfficeNode<C: Vocabulary> {
    source: Ref<C>,
    key: String,
    person: String,
    /// The holder's office acts count only after this line (its Accept or
    /// recovery commit); `None` for the genesis holder.
    after: Option<Id<C>>,
    support: BTreeSet<Id<C>>,
    cuts: Vec<SourceCut<C>>,
    /// The newest guest setting the office walk counted, to here.
    setting: Option<Id<C>>,
}
#[derive(Clone)]
struct SourceCut<C: Vocabulary> {
    by: Id<C>,
    key: String,
    through: Vec<Id<C>>,
    support: BTreeSet<Id<C>>,
}
/// One Remove of a key of the signer's own person.
struct SourceExit<C: Vocabulary> {
    by: Id<C>,
    person: String,
    actor: String,
    key: String,
    through: Vec<Id<C>>,
}
struct DataCoverage<C: Vocabulary> {
    known: BTreeSet<Id<C>>,
    missing: BTreeSet<Ref<C>>,
}
struct RecoveryPlan<'a, C: Vocabulary> {
    choice: &'a RecoveryChoice<Id<C>, C::Person>,
    eligible: BTreeSet<String>,
}
struct OfficeResult<C: Vocabulary> {
    state: SourceOffice<Id<C>>,
    cuts: Vec<SourceCut<C>>,
    selected: BTreeSet<Id<C>>,
    support: BTreeSet<Id<C>>,
    nodes: BTreeMap<Ref<C>, OfficeNode<C>>,
    setting: Option<Id<C>>,
}
/// What one lawful office act does at its position.
enum Step<C: Vocabulary> {
    Meets,
    Cut(SourceCut<C>),
    Exit,
    HandOn(String),
}
/// Where the walk from one office position ends.
enum Reached<C: Vocabulary> {
    Next(OfficeNode<C>),
    Settled(SourceOffice<Id<C>>),
    Claims(BTreeSet<Id<C>>),
    Vacated(BTreeSet<Id<C>>),
    Pending(Id<C>),
}

/// The interpreter over roots and evidence, or over a recovery's closed frame
/// of that evidence.
pub struct Community<'a, C: Vocabulary> {
    roots: &'a Roots<C>,
    evidence: &'a Evidence<C>,
    within: Option<BTreeSet<Id<C>>>,
    memo: Memo<'a, C>,
}
/// What one interpreter has resolved over its fixed held set, so a fold of
/// every statement walks each chain, proves each Admit, and resolves the
/// office, the exits, each key's binding and support, and each chain's
/// coverage once (P8). Each is a pure function of the roots and the held
/// set.
struct Memo<'a, C: Vocabulary> {
    chains: OnceCell<chains::Chains<'a, C>>,
    office: OnceCell<OfficeResult<C>>,
    exits: OnceCell<Vec<SourceExit<C>>>,
    fills: OnceCell<guest::Fills<C>>,
    members: OnceCell<BTreeMap<String, Member<C>>>,
    bound: Kept<String, Judged<C, Member<C>>>,
    proved: Kept<(String, Ref<C>), Judged<C, Member<C>>>,
    support: Kept<String, Supported<C>>,
    coverage: Kept<Heads<C>, Rc<DataCoverage<C>>>,
    /// For each key in a knot, a number its knot's keys share and no other
    /// key does, and its binding as shown inside the knot
    /// ([`Community::untie`]).
    knots: Kept<String, usize>,
    shown: Kept<String, Judged<C, Member<C>>>,
}
type Kept<K, T> = RefCell<BTreeMap<K, T>>;
/// A key's support, shared, or why it has none.
type Supported<C> = Judged<C, Rc<Support<Id<C>>>>;
/// A chain's key and the heads its coverage is read from.
type Heads<C> = (String, Vec<Id<C>>);
impl<C: Vocabulary> Default for Memo<'_, C> {
    fn default() -> Self {
        Self {
            chains: OnceCell::new(),
            office: OnceCell::new(),
            exits: OnceCell::new(),
            fills: OnceCell::new(),
            members: OnceCell::new(),
            bound: RefCell::default(),
            proved: RefCell::default(),
            support: RefCell::default(),
            coverage: RefCell::default(),
            knots: RefCell::default(),
            shown: RefCell::default(),
        }
    }
}
fn kept<K: Ord, T: Clone>(memo: &Kept<K, T>, key: K, f: impl FnOnce() -> T) -> T {
    if let Some(hit) = memo.borrow().get(&key) {
        return hit.clone();
    }
    let found = f();
    memo.borrow_mut().insert(key, found.clone());
    found
}

/// Everything one fold of the held set establishes, made once per journal
/// change: the office, every key ever bound (G1) and those standing, each
/// key out with the Remove that took it and whether that was its own exit,
/// and every held statement's verdict, each as [`Community::assess`] gives.
/// Standing and out can turn as lines arrive (P5); two answers never do,
/// short of the office's own disputes: each key cut by a cut whose reach
/// the record holds whole, and each key bound by a line such a cut retracts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts<C: Vocabulary> {
    office: SourceOffice<Id<C>>,
    bound: BTreeMap<String, Member<C>>,
    standing: BTreeSet<String>,
    out: BTreeMap<String, (Id<C>, bool)>,
    cuts: BTreeMap<String, Id<C>>,
    retracted: BTreeSet<String>,
    verdicts: BTreeMap<Id<C>, Judged<C, ()>>,
    stops: BTreeMap<Id<C>, Id<C>>,
    setting: Option<(Id<C>, u8)>,
    voided: BTreeSet<Id<C>>,
    inert: Inert<C>,
}
impl<C: Vocabulary> Facts<C> {
    pub fn office(&self) -> &SourceOffice<Id<C>> {
        &self.office
    }
    pub fn bound(&self) -> &BTreeMap<String, Member<C>> {
        &self.bound
    }
    pub fn standing(&self) -> &BTreeSet<String> {
        &self.standing
    }
    pub fn out(&self) -> &BTreeMap<String, (Id<C>, bool)> {
        &self.out
    }
    /// Each key the office has cut by a cut whose reach the record holds
    /// whole, with the first such cut: every line of the key the cut names,
    /// back to the key's first. A person's own Remove is not a cut.
    pub fn cuts(&self) -> &BTreeMap<String, Id<C>> {
        &self.cuts
    }
    /// Each key [`Facts::bound`] holds whose binding rests on a line a cut
    /// of [`Facts::cuts`] retracts: its key's, past that cut's reach. The
    /// reach is fixed once held whole, so no later line restores it.
    pub fn retracted(&self) -> &BTreeSet<String> {
        &self.retracted
    }
    pub fn verdicts(&self) -> &BTreeMap<Id<C>, Judged<C, ()>> {
        &self.verdicts
    }
    /// Each visit that counts and was stopped, with its host's Stop.
    pub fn stops(&self) -> &BTreeMap<Id<C>, Id<C>> {
        &self.stops
    }
    /// The keeper's guest setting that stands, which a new visit names; none
    /// while the keeper has set none ([`GUESTS_DEFAULT`]).
    pub fn setting(&self) -> Option<(&Id<C>, u8)> {
        self.setting.as_ref().map(|(id, n)| (id, *n))
    }
    /// What counting Corrects take back: each one's target, unless it moves
    /// the register, which no Correct undoes. A voided statement no longer
    /// counts, whatever its own verdict.
    pub fn voided(&self) -> &BTreeSet<Id<C>> {
        &self.voided
    }
    /// These facts with `line` held too, as a fold of the held set with it gives them, when it moves no earlier
    /// verdict: under no grant, an app's statement or an act naming nothing, at its author's one newest line, and
    /// named by no held line. Otherwise unchanged, with why the held set must be folded whole.
    pub fn extend(&mut self, id: &Id<C>, line: &Statement<C>) -> Result<(), Whole> {
        let inert = &self.inert;
        let ends = inert.ends.get(&line.author);
        let at_tip = match (&line.prev, ends) {
            (None, None) => true,
            (Some(prev), Some(ends)) => ends.len() == 1 && ends.contains(prev),
            _ => false,
        };
        let reading = inert.readings.get(&line.stands_as);
        let why = match () {
            _ if self.verdicts.contains_key(id) => Whole::Held,
            _ if inert.unheld.contains(id) => Whole::Named,
            _ if line.delegated || line.stands_as != line.author => Whole::Granted,
            _ if !Inert::<C>::kind(&line.act) => Whole::Kind,
            _ if !at_tip => Whole::Tip,
            _ => match reading {
                None => Whole::Unbound,
                Some(reading) => {
                    let verdict = match line.readable {
                        true => reading.verdict(id),
                        false => refused(SourceFault::Version),
                    };
                    self.verdicts.insert(id.clone(), verdict);
                    let ends = self.inert.ends.entry(line.author.clone()).or_default();
                    ends.clear();
                    ends.insert(id.clone());
                    return Ok(());
                }
            },
        };
        Err(why)
    }
}

/// Why a line cannot extend kept [`Facts`] ([`Facts::extend`]), so the held set with it is folded whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Whole {
    /// The line is held already.
    Held,
    /// A held line names it: as the line before it, or in what its act names.
    Named,
    /// It is signed under a grant, or on another's behalf.
    Granted,
    /// Its act is one the interpreter reads: neither an app's statement nor one naming nothing.
    Kind,
    /// It is not at its author's one newest line: a fork, a hole, or a first line beside others.
    Tip,
    /// No key these facts read the binding of signed it.
    Unbound,
}

/// What [`Facts::extend`] reads: each id a held line names that is not held, each author's held lines no held line
/// names as the line before it, and each bound key's [`Reading`].
#[derive(Debug, Clone, PartialEq, Eq)]
struct Inert<C: Vocabulary> {
    unheld: BTreeSet<Id<C>>,
    ends: BTreeMap<String, BTreeSet<Id<C>>>,
    readings: BTreeMap<String, Reading<C>>,
}
impl<C: Vocabulary> Inert<C> {
    /// An app's statement, or an act naming nothing: [`Community::assess`] reads neither past its key's standing.
    fn kind(act: &Act<C>) -> bool {
        match act {
            Act::Data { .. } => true,
            Act::Other { through } => through.is_empty(),
            _ => false,
        }
    }
}

/// [`Community::assess`]'s verdict on an inert line of one key that no held line names: the same for every such
/// line, but for where its id sorts among the lines its key's binding rests on, which an exit reads in order.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Reading<C: Vocabulary> {
    /// Its key's binding and support, then the office's cuts, each of which takes a line nothing names.
    cuts: Judged<C, ()>,
    /// The first exit of its own key, which takes it, a line no exit's reach holds.
    own: Option<SourceFailure<Id<C>>>,
    /// The least line of its key's support an exit takes, with why.
    support: Option<(Id<C>, SourceFailure<Id<C>>)>,
}
impl<C: Vocabulary> Reading<C> {
    fn verdict(&self, id: &Id<C>) -> Judged<C, ()> {
        self.cuts.clone()?;
        match (&self.own, &self.support) {
            (Some(own), Some((line, _))) if id < line => Err(own.clone()),
            (_, Some((_, taken))) => Err(taken.clone()),
            (Some(own), None) => Err(own.clone()),
            (None, None) => Ok(()),
        }
    }
}

impl<'a, C: Vocabulary> Community<'a, C> {
    pub fn new(roots: &'a Roots<C>, evidence: &'a Evidence<C>) -> Self {
        Self {
            roots,
            evidence,
            within: None,
            memo: Memo::default(),
        }
    }
    fn resolution(&self) -> &OfficeResult<C> {
        self.memo.office.get_or_init(|| self.resolve_office())
    }
    fn final_exits(&self) -> &[SourceExit<C>] {
        let resolution = self.resolution();
        self.memo
            .exits
            .get_or_init(|| self.exits(&resolution.cuts, &resolution.support))
    }
    fn lookup(&self, id: &Id<C>) -> Option<&'a Statement<C>> {
        let inside = self.within.as_ref().is_none_or(|w| w.contains(id));
        self.evidence.held.get(id).filter(|_| inside)
    }
    fn held(&self) -> impl Iterator<Item = (&'a Id<C>, &'a Statement<C>)> + '_ {
        let evidence: &'a Evidence<C> = self.evidence;
        evidence
            .held
            .iter()
            .filter(|(id, _)| self.within.as_ref().is_none_or(|w| w.contains(*id)))
    }
    fn get(&self, id: &Id<C>) -> Judged<C, &'a Statement<C>> {
        if let Some(op) = self.lookup(id) {
            return Ok(op);
        }
        if self.evidence.forged.contains(id) {
            return refused(SourceFault::Signature);
        }
        missing(AuthorityRef::Act(id.clone()))
    }
    /// G2: an authority act counts only with its author's chain held from
    /// the first line to it.
    fn chained(&self, op: &Statement<C>) -> Judged<C, ()> {
        let Some(prev) = &op.prev else {
            return Ok(());
        };
        match self.chains().end(prev) {
            Some(end) => end.clone(),
            None => self.get(prev).map(drop),
        }
    }
    /// Whether `ancestor` is on `op`'s own chain before it.
    fn descends(&self, ancestor: &Id<C>, op: &Statement<C>) -> bool {
        let chains = self.chains();
        (op.prev.as_ref()).is_some_and(|prev| chains.reaches(prev, ancestor))
    }
    /// The binding `op` counts under. `of`: the key whose binding is being
    /// proved, if `op` is read for that proof.
    fn person(&self, op: &'a Statement<C>, of: Option<&str>) -> Judged<C, Member<C>> {
        if op.delegated {
            return refused(SourceFault::Use);
        }
        if !op.readable {
            return refused(SourceFault::Version);
        }
        self.asked(&op.stands_as, of)
    }
    /// The binding of `key` as a proof of `of`'s binding reads it: as shown
    /// so far if the two are in one knot (see [`Self::untie`]), otherwise
    /// decided.
    fn asked(&self, key: &str, of: Option<&str>) -> Judged<C, Member<C>> {
        let knots = self.memo.knots.borrow();
        if let Some(of) = of
            && let Some(knot) = knots.get(key)
            && knots.get(of) == Some(knot)
        {
            return self.memo.shown.borrow()[key].clone();
        }
        drop(knots);
        self.bound(key)
    }
    /// G1: a key's binding is the roots' or its counting Admits', never cited.
    /// [`Self::decide`] is the one place a binding is decided: once per key,
    /// after every binding its proof asks for, so a proof never asks for a
    /// binding whose proof is under way.
    fn bound(&self, key: &str) -> Judged<C, Member<C>> {
        if let Some(found) = self.memo.bound.borrow().get(key) {
            return found.clone();
        }
        self.decide(key);
        let decided = self.memo.bound.borrow().get(key).cloned();
        decided.unwrap_or(refused(SourceFault::Binding))
    }
    /// Decides the binding of `key` and of every key it rests on not yet
    /// decided: [`chains::knots`] walks what each rests on with its own
    /// stack and gives them knot by knot, each after every knot it rests on.
    /// A key alone is proved once; a knot, keys whose bindings rest on one
    /// another, is untied.
    fn decide(&self, key: &str) {
        let decided = |key: &str| {
            self.memo.bound.borrow().contains_key(key) || self.memo.knots.borrow().contains_key(key)
        };
        let rests = |key: &str| {
            let mut on = self.rests(key);
            on.retain(|on| !decided(on));
            on
        };
        for knot in chains::knots(key, rests) {
            match knot.keys.as_slice() {
                [alone] if !knot.tied => {
                    let found = self.binding_of(alone);
                    self.memo.bound.borrow_mut().insert((*alone).into(), found);
                }
                keys => self.untie(keys),
            }
        }
    }
    /// Decides a knot. Inside it, a proof reads another binding of the knot
    /// as shown so far, and counts only on one shown to stand. Each key
    /// starts unshown, as resting on itself (a cycle), and is proved again
    /// each time a key it rests on is shown to stand: a key whose every
    /// binding rests on itself, directly or through the knot, is never
    /// shown to stand. Then each key not shown to stand starts unshown again
    /// and is proved again each time a key it rests on is shown a refusal of
    /// its own, so a refusal is the one its proof meets, not that it was
    /// asked before. Last, each key's binding is decided by proofs that read
    /// the knot as shown: a second Admit of a key, which a proof meets only
    /// once the key is shown, can freeze it. The keys are proved in their
    /// order, so a knot is decided the same whichever key was asked first.
    fn untie(&self, knot: &[&str]) {
        let index = self.memo.knots.borrow().len();
        let mut leaning: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        let keys: BTreeSet<&str> = knot.iter().copied().collect();
        let unshown = || refused(SourceFault::Cycle);
        for &key in knot {
            self.memo.knots.borrow_mut().insert(key.into(), index);
            self.memo.shown.borrow_mut().insert(key.into(), unshown());
            for on in self.rests(key) {
                if keys.contains(on) {
                    leaning.entry(on).or_default().push(key);
                }
            }
        }
        let stand = self.show(keys.clone(), BTreeSet::new(), &leaning, Result::is_ok);
        let fallen: BTreeSet<&str> = keys.difference(&stand).copied().collect();
        for key in &fallen {
            let mut shown = self.memo.shown.borrow_mut();
            shown.insert((*key).into(), unshown());
        }
        self.show(fallen, stand, &leaning, |found| *found != unshown());
        let decided: Vec<_> = (keys.iter())
            .map(|key| (String::from(*key), self.binding_of(key)))
            .collect();
        self.memo.bound.borrow_mut().extend(decided);
    }
    /// Proves each key of `pending` and keeps what it shows, and proves
    /// again each key resting on one whose proof `settles`, until none is
    /// left. A key whose proof settles, or in `settled`, is proved no more,
    /// so each is proved at most once more per key of the knot it rests on.
    /// The keys settled.
    fn show<'k>(
        &self,
        mut pending: BTreeSet<&'k str>,
        mut settled: BTreeSet<&'k str>,
        leaning: &BTreeMap<&'k str, Vec<&'k str>>,
        settles: impl Fn(&Judged<C, Member<C>>) -> bool,
    ) -> BTreeSet<&'k str> {
        while let Some(key) = pending.pop_first() {
            let found = self.binding_of(key);
            let settles = settles(&found);
            self.memo.shown.borrow_mut().insert(key.into(), found);
            if settles {
                settled.insert(key);
                let lean = leaning.get(key).into_iter().flatten().copied();
                pending.extend(lean.filter(|on| !settled.contains(on)));
            }
        }
        settled
    }
    fn binding_of(&self, key: &str) -> Judged<C, Member<C>> {
        if let Some(member) = self.roots.members.get(key) {
            return Ok(member.clone());
        }
        let mut first = None;
        for &id in self.chains().admits(key) {
            match self.checked_binding(key, &AuthorityRef::Act(id.clone())) {
                Ok(member) => return Ok(member),
                Err(failure) => {
                    first.get_or_insert(failure);
                }
            }
        }
        Err(first.unwrap_or(SourceFailure::Refused {
            why: SourceFault::Binding,
        }))
    }
    fn binding(&self, key: &str, source: &Ref<C>) -> Judged<C, Member<C>> {
        if *source == AuthorityRef::Genesis {
            return self
                .roots
                .members
                .get(key)
                .cloned()
                .ok_or(SourceFailure::Refused {
                    why: SourceFault::Binding,
                });
        }
        let AuthorityRef::Act(id) = source else {
            return refused(SourceFault::Binding);
        };
        if self.roots.members.contains_key(key) {
            return refused(SourceFault::Rebound);
        }
        self.admitted_binding(key, id)
    }
    fn admitted_binding(&self, key: &str, id: &Id<C>) -> Judged<C, Member<C>> {
        chains::proof();
        let op = self.get(id)?;
        let Act::Admit {
            person,
            key: target,
            sound,
            redemption,
        } = &op.act
        else {
            return refused(SourceFault::Binding);
        };
        if target != key || !sound {
            return refused(SourceFault::Binding);
        }
        self.chained(op)?;
        let issuer = self.person(op, Some(key))?;
        let Some(redemption) = redemption else {
            return refused(SourceFault::BareAdmit);
        };
        let offered = self.get(&redemption.invite)?;
        let Act::Invite { until, device_of } = &offered.act else {
            return refused(SourceFault::Invitation);
        };
        if offered.author != op.author {
            return refused(SourceFault::Invitation);
        }
        self.invitation(&redemption.invite, Some(key))?;
        self.open_link(key, id, op, &redemption.invite)?;
        if op.at >= *until {
            return refused(SourceFault::Expired);
        }
        if !redemption.consent {
            return refused(SourceFault::Consent);
        }
        let (first, person) = match device_of {
            Some(first) if *first == issuer.first => (first.clone(), issuer.person),
            Some(_) => return refused(SourceFault::Binding),
            None => (key.into(), person.clone()),
        };
        Ok(SourceMember {
            first,
            person,
            device: redemption.device,
            source: AuthorityRef::Act(id.clone()),
        })
    }
    fn invitation(&self, id: &Id<C>, of: Option<&str>) -> Judged<C, ()> {
        let op = self.get(id)?;
        if !matches!(op.act, Act::Invite { .. }) {
            return refused(SourceFault::Invitation);
        }
        self.chained(op)?;
        self.person(op, of)?;
        Ok(())
    }
    /// The open link at an Admit's position is its issuer's newest Invite
    /// before it on the issuer's chain. Both are the issuer's lines, so only a
    /// fork of that chain makes a redemption concurrent with its close.
    fn open_link(
        &self,
        key: &str,
        id: &Id<C>,
        admit: &Statement<C>,
        invite: &Id<C>,
    ) -> Judged<C, ()> {
        if !self.descends(invite, admit) {
            return refused(SourceFault::Invitation);
        }
        for &(newer, candidate) in self.chains().invites(&admit.author) {
            if newer == invite
                || !self.descends(invite, candidate)
                || self.invitation(newer, Some(key)).is_err()
            {
                continue;
            }
            if self.descends(newer, admit) {
                return refused(SourceFault::Invitation);
            }
            if !self.descends(id, candidate) {
                return Err(SourceFailure::Frozen {
                    source: AuthorityRef::Act(invite.clone()),
                    branches: [id.clone(), newer.clone()].into(),
                });
            }
        }
        Ok(())
    }
    /// The binding `source` establishes for `key`, or why it does not.
    pub fn identity(&self, key: &str, source: &Ref<C>) -> Judged<C, Member<C>> {
        let mut rests = self.rests(key);
        if let AuthorityRef::Act(id) = source {
            rests.extend(self.line_rests(id));
        }
        for on in rests {
            let _ = self.bound(on);
        }
        self.checked_binding(key, source)
    }
    /// Every key whose binding a proof of `key`'s binding asks for: those
    /// [`Self::line_rests`] gives for each of its Admits. None for a root's
    /// key. [`Self::decide`] reads no other, so a key a proof asks for and
    /// this leaves out would be proved inside another's proof.
    fn rests(&self, key: &str) -> Vec<&'a str> {
        if self.roots.members.contains_key(key) {
            return Vec::new();
        }
        let admits = self.chains().admits(key).iter();
        admits.flat_map(|id| self.line_rests(id)).collect()
    }
    /// The keys a proof of the Admit `id` asks for: the key it stands as,
    /// the key the line it redeems stands as, and each key its author's
    /// Invites stand as, which its open link asks about.
    fn line_rests(&self, id: &Id<C>) -> Vec<&'a str> {
        let Some(op) = self.lookup(id) else {
            return Vec::new();
        };
        let mut rests = vec![op.stands_as.as_str()];
        if let Act::Admit {
            redemption: Some(r),
            ..
        } = &op.act
            && let Some(redeemed) = self.lookup(&r.invite)
        {
            rests.push(redeemed.stands_as.as_str());
        }
        rests.extend(self.chains().invite_keys(&op.author));
        rests
    }
    /// A proof is kept once every binding it reads is decided: not while
    /// its key's knot is being untied, whose bindings may yet be shown.
    fn checked_binding(&self, key: &str, source: &Ref<C>) -> Judged<C, Member<C>> {
        let untying = self.memo.knots.borrow().contains_key(key)
            && !self.memo.bound.borrow().contains_key(key);
        if untying {
            return self.proved(key, source);
        }
        let proof = (key.into(), source.clone());
        kept(&self.memo.proved, proof, || self.proved(key, source))
    }
    fn proved(&self, key: &str, source: &Ref<C>) -> Judged<C, Member<C>> {
        let member = self.binding(key, source)?;
        let AuthorityRef::Act(id) = source else {
            return Ok(member);
        };
        let mut conflicts = BTreeSet::from([id.clone()]);
        for &other_id in self.chains().admits(key) {
            if other_id == id {
                continue;
            }
            // A later attempt cannot invalidate the source it acknowledges.
            if self.known_dependency(id, other_id) {
                continue;
            }
            let other_source = AuthorityRef::Act(other_id.clone());
            let Ok(other) = self.binding(key, &other_source) else {
                continue;
            };
            if self.known_dependency(other_id, id) {
                return refused(SourceFault::Rebound);
            }
            if (member.first.as_str(), &member.person, member.device)
                != (other.first.as_str(), &other.person, other.device)
            {
                conflicts.insert(other_id.clone());
            }
        }
        if conflicts.len() > 1 {
            return Err(SourceFailure::Frozen {
                source: source.clone(),
                branches: conflicts,
            });
        }
        Ok(member)
    }
    fn raw_members(&self) -> &BTreeMap<String, Member<C>> {
        self.memo.members.get_or_init(|| self.every_binding())
    }
    fn every_binding(&self) -> BTreeMap<String, Member<C>> {
        let mut members = self.roots.members.clone();
        let mut conflicts = BTreeSet::new();
        for (id, op) in self.held() {
            let Act::Admit { key, .. } = &op.act else {
                continue;
            };
            let Ok(member) = self.identity(key, &AuthorityRef::Act(id.clone())) else {
                continue;
            };
            if let Some(old) = members.get(key) {
                if (old.first.as_str(), &old.person, old.device)
                    != (member.first.as_str(), &member.person, member.device)
                {
                    conflicts.insert(key.clone());
                }
            } else {
                members.insert(key.clone(), member);
            }
        }
        members.retain(|key, _| !conflicts.contains(key));
        members
    }
    fn root_office(&self) -> OfficeNode<C> {
        OfficeNode {
            source: AuthorityRef::Genesis,
            key: self.roots.office.clone(),
            person: self.roots.members[&self.roots.office].first.clone(),
            after: None,
            support: BTreeSet::new(),
            cuts: Vec::new(),
            setting: None,
        }
    }
    /// The lines a key's binding rests on: its Admit, that Admit's invite, and
    /// their issuer's own binding, back to the roots. Kept once per key and
    /// shared: a support links its author's rather than copying it.
    /// The walk follows each binding's author with its own stack, to a key
    /// whose support is known, a root, or a failure; a key met twice has a
    /// binding that rests on itself, and no support (a cycle). Each key on
    /// the way is given its support from the far end back.
    fn key_support(&self, key: &str) -> Supported<C> {
        let mut way: Vec<(&str, Id<C>, &'a Statement<C>)> = Vec::new();
        let mut met = BTreeSet::new();
        let mut at = key;
        let end: Supported<C> = loop {
            if self.roots.members.contains_key(at) {
                break Ok(Rc::default());
            }
            if let Some(known) = self.memo.support.borrow().get(at) {
                break known.clone();
            }
            if !met.insert(at) {
                break refused(SourceFault::Cycle);
            }
            let source = match self.bound(at) {
                Ok(member) => member.source,
                Err(failure) => break Err(failure),
            };
            let AuthorityRef::Act(id) = source else {
                break Ok(Rc::default());
            };
            let op = match self.get(&id) {
                Ok(op) => op,
                Err(failure) => break Err(failure),
            };
            way.push((at, id, op));
            at = &op.author;
        };
        let mut below = end;
        for (key, id, op) in way.into_iter().rev() {
            below = below.and_then(|author| self.own_support(&id, op, author));
            (self.memo.support.borrow_mut()).insert(key.into(), below.clone());
        }
        below
    }
    /// A support from its own line, `id`, and its author's: and for an
    /// Admit, the support of the Invite it redeems, which is its author's.
    fn own_support(
        &self,
        id: &Id<C>,
        op: &Statement<C>,
        author: Rc<Support<Id<C>>>,
    ) -> Supported<C> {
        let mut support = Support::of(id.clone());
        if let Act::Admit {
            redemption: Some(r),
            ..
        } = &op.act
        {
            self.get(&r.invite)?;
            let mut invite = Support::of(r.invite.clone());
            invite.on.push(author.clone());
            support.on.push(author);
            support.on.push(Rc::new(invite));
        } else {
            support.on.push(author);
        }
        Ok(Rc::new(support))
    }
    /// Every id a statement names: its previous line, then what its act names.
    /// The order fixes which missing source a closure reports first.
    fn references(op: &Statement<C>) -> Vec<Id<C>> {
        fn act<I: Clone + Ord>(source: &AuthorityRef<I>) -> Option<I> {
            match source {
                AuthorityRef::Act(id) => Some(id.clone()),
                _ => None,
            }
        }
        let mut refs: Vec<_> = op.prev.iter().cloned().collect();
        match &op.act {
            Act::Correct { corrects, .. } => refs.push(corrects.clone()),
            Act::Admit {
                redemption: Some(r),
                ..
            } => refs.push(r.invite.clone()),
            Act::Accept { hand_on } => refs.push(hand_on.clone()),
            Act::Fill { under, .. } => refs.extend(under.iter().cloned()),
            Act::Remove { through, .. } | Act::Cutover { through } | Act::Other { through } => {
                refs.extend(through.iter().cloned())
            }
            Act::Change(AuthorityChange::RecoveryProposal { choice }) => {
                refs.extend(act(choice.dispute.source()));
                refs.extend(choice.dispute.evidence().into_iter().cloned());
                refs.extend(choice.departed.iter().cloned());
                refs.extend(choice.snapshot.through.iter().cloned());
            }
            Act::Change(AuthorityChange::RecoveryVote { proposal }) => refs.push(proposal.clone()),
            Act::Change(AuthorityChange::RecoveryCommit {
                proposal,
                votes,
                snapshot,
            }) => {
                refs.push(proposal.clone());
                refs.extend(votes.values().cloned());
                refs.extend(snapshot.through.iter().cloned());
            }
            _ => {}
        }
        refs
    }
    fn closure(&self, heads: impl IntoIterator<Item = Id<C>>) -> Judged<C, BTreeSet<Id<C>>> {
        let mut pending: Vec<_> = heads.into_iter().collect();
        let mut closed = BTreeSet::new();
        while let Some(id) = pending.pop() {
            if closed.insert(id.clone()) {
                pending.extend(Self::references(self.get(&id)?));
            }
        }
        Ok(closed)
    }
    fn data_coverage(
        &self,
        key: &str,
        heads: impl IntoIterator<Item = Id<C>>,
    ) -> Rc<DataCoverage<C>> {
        let heads: Vec<_> = heads.into_iter().collect();
        kept(&self.memo.coverage, (key.into(), heads.clone()), || {
            Rc::new(self.covered(key, heads))
        })
    }
    fn covered(&self, key: &str, mut pending: Vec<Id<C>>) -> DataCoverage<C> {
        let mut known = BTreeSet::new();
        let mut missing = BTreeSet::new();
        while let Some(id) = pending.pop() {
            if known.contains(&id) {
                continue;
            }
            match self.get(&id) {
                Ok(op) if op.stands_as == key => {
                    known.insert(id);
                    pending.extend(op.prev.clone());
                }
                Ok(_) => {}
                Err(_) => {
                    missing.insert(AuthorityRef::Act(id));
                }
            }
        }
        DataCoverage { known, missing }
    }
    /// The lines a statement rests on: itself and its key's support.
    fn checked(&self, id: &Id<C>) -> Supported<C> {
        let op = self.get(id)?;
        self.key_support(&op.stands_as)
    }
    /// A cut retracts its key's lines outside its `through` coverage, except a
    /// line that supports the cut's own power: without that exemption a cut
    /// removing its own support has no fixpoint.
    fn allowed_by_cuts(
        &self,
        id: &Id<C>,
        cuts: &[SourceCut<C>],
        power: &BTreeSet<Id<C>>,
    ) -> Judged<C, ()> {
        if power.contains(id) {
            return Ok(());
        }
        let support = self.checked(id)?;
        for cut in cuts {
            self.cut_spares(cut, sources(id, support.lines()), power)?;
        }
        Ok(())
    }
    /// Whether `cut` retracts none of `lines`.
    fn cut_spares<'s>(
        &self,
        cut: &SourceCut<C>,
        lines: impl Iterator<Item = &'s Id<C>>,
        power: &BTreeSet<Id<C>>,
    ) -> Judged<C, ()>
    where
        Id<C>: 's,
    {
        let coverage = self.data_coverage(&cut.key, cut.through.clone());
        for source in lines {
            let entry = self.get(source)?;
            if entry.stands_as != cut.key
                || coverage.known.contains(source)
                || cut.support.contains(source)
                || power.contains(source)
            {
                continue;
            }
            return Err(beyond(&coverage));
        }
        Ok(())
    }
    /// An exit retracts its key's lines past its coverage: the Remove's own
    /// ancestry when the key signed it, and the lines `through` names. It
    /// never retracts another exit (`exits`).
    fn allowed_by_exits(
        &self,
        id: &Id<C>,
        exits: &[SourceExit<C>],
        power: &BTreeSet<Id<C>>,
    ) -> Judged<C, ()> {
        if power.contains(id) {
            return Ok(());
        }
        let support = self.checked(id)?;
        // Every line of a support was held when the support was made, so
        // with no exit the walk below can neither refuse nor fail.
        if exits.is_empty() {
            return Ok(());
        }
        let lines = support.lines();
        for source in sources(id, lines).filter(|source| !power.contains(*source)) {
            self.exit_spares(source, exits)?;
        }
        Ok(())
    }
    /// Whether every exit spares `source`: none of its key's, but its own,
    /// whose coverage lacks it.
    fn exit_spares(&self, source: &Id<C>, exits: &[SourceExit<C>]) -> Judged<C, ()> {
        let op = self.get(source)?;
        for exit in exits {
            if exit.by == *source || exit.key != op.stands_as {
                continue;
            }
            let coverage = self.exit_coverage(exit);
            if !coverage.known.contains(source) {
                return Err(beyond(&coverage));
            }
        }
        Ok(())
    }
    /// The lines of its key an exit covers.
    fn exit_coverage(&self, exit: &SourceExit<C>) -> Rc<DataCoverage<C>> {
        let own = (exit.actor == exit.key).then(|| exit.by.clone());
        let heads = exit.through.iter().cloned().chain(own);
        self.data_coverage(&exit.key, heads)
    }
    /// What [`Self::assess`] gives a line of `key`'s under no grant, of a
    /// kind it reads no further, that no held line names (`Facts::extend`).
    /// No cut's or exit's coverage holds such a line, so each cut and each
    /// exit of `key` takes it.
    fn reading(&self, key: &str) -> Reading<C> {
        let resolution = self.resolution();
        let power = &resolution.support;
        let cuts = self.bound(key).and_then(|_| {
            let support = self.key_support(key)?;
            for cut in &resolution.cuts {
                if cut.key == key {
                    return Err(beyond(&self.data_coverage(&cut.key, cut.through.clone())));
                }
                self.cut_spares(cut, support.lines().iter(), power)?;
            }
            Ok(support)
        });
        let exits = self.final_exits();
        let (own, support) = match &cuts {
            Ok(support) => {
                let own = exits.iter().find(|exit| exit.key == key);
                let mut lines = support.lines().iter().filter(|line| !power.contains(*line));
                let taken =
                    |line: &Id<C>| Some((line.clone(), self.exit_spares(line, exits).err()?));
                let own = own.map(|exit| beyond(&self.exit_coverage(exit)));
                (own, lines.find_map(taken))
            }
            Err(_) => (None, None),
        };
        Reading {
            cuts: cuts.map(drop),
            own,
            support,
        }
    }
    /// A Remove of a key of the signer's own person: always lawful.
    fn exit(&self, id: &Id<C>) -> Judged<C, SourceExit<C>> {
        let op = self.get(id)?;
        let person = self.person(op, None)?;
        let Act::Remove { key, through } = &op.act else {
            return refused(SourceFault::Use);
        };
        let members = self.raw_members();
        if members
            .get(key)
            .is_none_or(|member| member.first != person.first)
        {
            return refused(SourceFault::Use);
        }
        Ok(SourceExit {
            by: id.clone(),
            person: person.first,
            actor: op.author.clone(),
            key: key.clone(),
            through: through.clone(),
        })
    }
    /// Every exit no cut retracts. Exits never void each other: each takes its
    /// key out, whatever another Remove of that person says or retracts, so
    /// what they take out only grows with the held set, short of the office's
    /// cut of the key that signed one, or a fork of a binding it rests on.
    fn exits(&self, cuts: &[SourceCut<C>], power: &BTreeSet<Id<C>>) -> Vec<SourceExit<C>> {
        self.held()
            .filter(|(_, op)| matches!(op.act, Act::Remove { .. }))
            .filter_map(|(id, _)| {
                self.exit(id)
                    .ok()
                    .filter(|_| self.allowed_by_cuts(id, cuts, power).is_ok())
            })
            .collect()
    }
    /// Positive causal evidence only. An unheld edge proves no ordering and is
    /// not allowed to poison an existing binding before its own proof succeeds.
    fn known_dependency(&self, ancestor: &Id<C>, head: &Id<C>) -> bool {
        let mut pending = vec![head.clone()];
        let mut seen = BTreeSet::new();
        while let Some(id) = pending.pop() {
            if id == *ancestor {
                return true;
            }
            if seen.insert(id.clone())
                && let Some(op) = self.lookup(&id)
            {
                pending.extend(Self::references(op));
            }
        }
        false
    }
    fn snapshot_frame(&self, snapshot: &Snapshot<C>, op: &Statement<C>) -> Judged<C, Self> {
        let heads = snapshot.through.iter().cloned().chain(Self::references(op));
        Ok(Self {
            roots: self.roots,
            evidence: self.evidence,
            within: Some(self.closure(heads)?),
            memo: Memo::default(),
        })
    }
    /// Whether this line is an office act at all (G5).
    fn office_kind(op: &Statement<C>) -> bool {
        matches!(
            op.act,
            Act::HandOn { .. } | Act::Meets | Act::Slots { .. } | Act::Remove { .. }
        )
    }
    /// What a lawful office act by `holder` does; its refusal otherwise.
    fn step(&self, holder: &str, id: &Id<C>, op: &'a Statement<C>) -> Judged<C, Step<C>> {
        if let Act::Remove { key, .. } = &op.act
            && key == holder
            && self.exit(id).is_ok()
        {
            return Ok(Step::Exit);
        }
        self.chained(op)?;
        if op.author != holder {
            return refused(SourceFault::Office);
        }
        let actor = self.person(op, None)?;
        if !C::computer(&actor.device) {
            return refused(SourceFault::Computer);
        }
        match &op.act {
            Act::HandOn { key } => {
                let recipient = self.bound(key)?;
                if !C::computer(&recipient.device) {
                    return refused(SourceFault::Computer);
                }
                if *key == op.author {
                    return refused(SourceFault::Office);
                }
                Ok(Step::HandOn(key.clone()))
            }
            Act::Remove { key, through } => {
                let removed = self.bound(key)?;
                if removed.first == actor.first {
                    return refused(SourceFault::Use);
                }
                Ok(Step::Cut(SourceCut {
                    by: id.clone(),
                    key: key.clone(),
                    through: through.clone(),
                    support: BTreeSet::new(),
                }))
            }
            Act::Meets => Ok(Step::Meets),
            Act::Slots { per_computer } if *per_computer <= GUESTS_MOST => Ok(Step::Meets),
            _ => refused(SourceFault::Office),
        }
    }
    /// The holder's office acts after `from`, plus Removes of its key by
    /// another of its person's keys, which no chain orders against them.
    fn office_acts(
        &self,
        node: &OfficeNode<C>,
        from: Option<&Id<C>>,
    ) -> Vec<(&'a Id<C>, &'a Statement<C>)> {
        self.held()
            .filter(|(_, op)| {
                let own = op.author == node.key
                    && Self::office_kind(op)
                    && from.is_none_or(|f| self.descends(f, op));
                let other_exit = op.author != node.key
                    && matches!(&op.act, Act::Remove { key, .. } if *key == node.key);
                own || other_exit
            })
            .collect()
    }
    /// The office along its holder's chain. Office acts on two branches of the
    /// chain freeze it (never a pick); a hand-on passes it with the
    /// recipient's Accept, lapses with the holder's withdrawal, and freezes
    /// with both; a holder's exit vacates it; a unique recovery resumes it.
    fn resolve_office(&self) -> OfficeResult<C> {
        let mut node = self.root_office();
        let mut selected = BTreeSet::new();
        let mut nodes = BTreeMap::new();
        loop {
            if nodes.contains_key(&node.source) {
                let state = SourceOffice::Missing {
                    sources: [node.source.clone()].into(),
                };
                return finish(node, state, selected, nodes);
            }
            nodes.insert(node.source.clone(), node.clone());
            let mut from = node.after.clone();
            let reached = loop {
                let mut lawful = Vec::new();
                let mut needs = BTreeSet::new();
                let mut blocked = None;
                for (id, op) in self.office_acts(&node, from.as_ref()) {
                    match self.step(&node.key, id, op) {
                        Ok(step) => lawful.push((id, op, step)),
                        Err(SourceFailure::Missing { sources }) => needs.extend(sources),
                        Err(cause @ SourceFailure::Frozen { .. }) => {
                            blocked = Some(OfficeConflict::Dependency {
                                statement: id.clone(),
                                cause,
                            });
                        }
                        Err(_) => {}
                    }
                }
                let earliest: BTreeSet<_> = lawful
                    .iter()
                    .filter(|(id, op, _)| {
                        !lawful
                            .iter()
                            .any(|(other, _, _)| other != id && self.descends(other, op))
                    })
                    .map(|(id, _, _)| (*id).clone())
                    .collect();
                if earliest.len() > 1 {
                    break Reached::Claims(earliest);
                }
                let Some((id, op, step)) =
                    lawful.into_iter().find(|(id, ..)| earliest.contains(*id))
                else {
                    let source = node.source.clone();
                    break Reached::Settled(match (blocked, needs.is_empty()) {
                        (Some(conflict), _) => SourceOffice::Frozen { source, conflict },
                        (None, false) => SourceOffice::Missing { sources: needs },
                        (None, true) => SourceOffice::Held {
                            source,
                            key: node.key.clone(),
                        },
                    });
                };
                match step {
                    Step::Meets if matches!(op.act, Act::Slots { .. }) => {
                        node.setting = Some(id.clone())
                    }
                    Step::Meets => {}
                    Step::Cut(mut cut) => {
                        node.support.insert(id.clone());
                        cut.support = node.support.clone();
                        node.cuts.push(cut);
                    }
                    Step::Exit => break Reached::Vacated([id.clone()].into()),
                    Step::HandOn(key) => {
                        let unaccepted = |d: &OfficeDispute<Id<C>>| matches!(d, OfficeDispute::Unaccepted { hand_on, .. } if hand_on == id);
                        let recovered = || self.recoveries(&node, unaccepted).into_keys();
                        match (self.accepted(id, &key, &node), self.withdrawn(id, op)) {
                            // An Accept beside a recovery of its hand-on
                            // never accepted: both held, neither picked (P6).
                            (Some(accept), None) if recovered().next().is_some() => {
                                break Reached::Claims(recovered().chain([accept]).collect());
                            }
                            (Some(accept), None) => {
                                selected.insert(id.clone());
                                let mut support = node.support.clone();
                                support.extend([id.clone(), accept.clone()]);
                                let recipient = self.key_support(&key);
                                if let Ok(recipient) = recipient {
                                    support.extend(recipient.lines().iter().cloned());
                                }
                                let person = self.bound(&key).map(|m| m.first);
                                break Reached::Next(OfficeNode {
                                    source: AuthorityRef::Act(id.clone()),
                                    person: person.unwrap_or_else(|_| key.clone()),
                                    key,
                                    after: Some(accept),
                                    support,
                                    cuts: node.cuts.clone(),
                                    setting: node.setting.clone(),
                                });
                            }
                            (None, Some(withdrawal)) => {
                                selected.insert(withdrawal.clone());
                                from = Some(withdrawal);
                                continue;
                            }
                            (Some(accept), Some(withdrawal)) => {
                                break Reached::Claims([accept, withdrawal].into());
                            }
                            (None, None) => break Reached::Pending(id.clone()),
                        }
                    }
                }
                selected.insert(id.clone());
                node.support.insert(id.clone());
                from = Some(id.clone());
            };
            let (claims, vacated, pending) = match reached {
                Reached::Next(child) => {
                    node = child;
                    continue;
                }
                Reached::Settled(state) => return finish(node, state, selected, nodes),
                Reached::Claims(branches) => (Some(branches), None, None),
                Reached::Vacated(exits) => (None, Some(exits), None),
                // The hand-on counts; the office waits on its recipient, or
                // on a recovery when it never comes (`Unaccepted`).
                Reached::Pending(hand_on) => {
                    selected.insert(hand_on.clone());
                    (None, None, Some(hand_on))
                }
            };
            // A recovery resolves only the dispute this position reached.
            let reached = |d: &OfficeDispute<Id<C>>| match d {
                OfficeDispute::Claims { .. } => claims.is_some(),
                OfficeDispute::Vacancy { .. } => vacated.is_some(),
                OfficeDispute::Unaccepted { .. } => pending.is_some(),
            };
            let recovered = self.recoveries(&node, reached);
            if let Some((id, recovered)) = recovered.iter().next().filter(|_| recovered.len() == 1)
            {
                selected.insert(id.clone());
                node = recovered.clone();
                continue;
            }
            let source = node.source.clone();
            let holder = node.key.clone();
            let state = match (claims, vacated, pending) {
                _ if recovered.len() > 1 => SourceOffice::Frozen {
                    source,
                    conflict: OfficeConflict::Recoveries {
                        commits: recovered.into_keys().collect(),
                        holder,
                    },
                },
                (Some(branches), ..) => SourceOffice::Frozen {
                    source,
                    conflict: OfficeConflict::Claims { branches, holder },
                },
                (_, _, Some(hand_on)) => SourceOffice::Pending { source, hand_on },
                (_, exits, _) => SourceOffice::Vacant {
                    source,
                    exits: exits.unwrap_or_default(),
                },
            };
            return finish(node, state, selected, nodes);
        }
    }
    /// The recipient's Accept naming this hand-on, lawful on its own chain.
    fn accepted(&self, hand_on: &Id<C>, key: &str, node: &OfficeNode<C>) -> Option<Id<C>> {
        self.held()
            .find(|(id, op)| {
                op.author == key
                    && matches!(&op.act, Act::Accept { hand_on: named } if named == hand_on)
                    && self.chained(op).is_ok()
                    && self.allowed_by_cuts(id, &node.cuts, &node.support).is_ok()
            })
            .map(|(id, _)| id.clone())
    }
    /// The holder's earliest later HandOn to its own key: the hand-on withdrawn.
    fn withdrawn(&self, hand_on: &Id<C>, op: &Statement<C>) -> Option<Id<C>> {
        let withdrawals: Vec<_> = self
            .held()
            .filter(|(_, line)| {
                line.author == op.author
                    && matches!(&line.act, Act::HandOn { key } if *key == op.author)
                    && self.descends(hand_on, line)
                    && self.chained(line).is_ok()
            })
            .collect();
        withdrawals
            .iter()
            .find(|(_, line)| {
                !withdrawals
                    .iter()
                    .any(|(other, _)| self.descends(other, line))
            })
            .map(|(id, _)| (*id).clone())
    }
    fn recovery_plan(
        &self,
        proposal: &Id<C>,
        base: &OfficeNode<C>,
    ) -> Judged<C, RecoveryPlan<'a, C>> {
        let op = self.get(proposal)?;
        self.chained(op)?;
        let actor = self.person(op, None)?;
        let Act::Change(AuthorityChange::RecoveryProposal { choice }) = &op.act else {
            return refused(SourceFault::Recovery);
        };
        if op.author != choice.target || !C::computer(&actor.device) {
            return refused(SourceFault::Consent);
        }
        if choice.target == base.key {
            return refused(SourceFault::Recovery);
        }
        let frame = self.snapshot_frame(&choice.snapshot, op)?;
        let office = frame.office();
        if !dispute_matches(&choice.dispute, &office) {
            return refused(SourceFault::Recovery);
        }
        let members = frame.members();
        if people::<C>(&members) != choice.snapshot.people {
            return refused(SourceFault::Snapshot);
        }
        let target = self.bound(&choice.target)?;
        if !C::computer(&target.device) || !members.contains_key(&choice.target) {
            return refused(SourceFault::Computer);
        }
        let mut eligible: BTreeSet<_> = choice
            .snapshot
            .people
            .keys()
            .filter(|key| **key != base.person)
            .cloned()
            .collect();
        let mut departed = BTreeSet::new();
        for exit in &choice.departed {
            let exit_line = self.exit(exit)?;
            self.allowed_by_cuts(exit, &base.cuts, &base.support)?;
            eligible.remove(&exit_line.person);
            departed.insert(exit_line.person);
        }
        if eligible.is_empty() {
            return refused(SourceFault::Recovery);
        }
        self.uncontested(proposal, choice, &departed, base)?;
        Ok(RecoveryPlan { choice, eligible })
    }
    /// A person missing from the snapshot, admitted under an invite at or
    /// before its inviter's snapshot position, contests the recovery. Admits
    /// under later invites came after it and contest nothing.
    fn uncontested(
        &self,
        proposal: &Id<C>,
        choice: &RecoveryChoice<Id<C>, C::Person>,
        departed: &BTreeSet<String>,
        base: &OfficeNode<C>,
    ) -> Judged<C, ()> {
        for (key, member) in self.raw_members() {
            let AuthorityRef::Act(admit) = &member.source else {
                continue;
            };
            if choice.snapshot.people.contains_key(&member.first)
                || departed.contains(&member.first)
                || base.cuts.iter().any(|cut| cut.key == *key)
            {
                continue;
            }
            let Some(Act::Admit {
                redemption: Some(r),
                ..
            }) = self.lookup(admit).map(|op| &op.act)
            else {
                continue;
            };
            let Some(invite) = self.lookup(&r.invite) else {
                continue;
            };
            let seen = choice.snapshot.through.iter().any(|position| {
                *position == r.invite
                    || self.lookup(position).is_some_and(|line| {
                        line.author == invite.author && self.descends(&r.invite, line)
                    })
            });
            if seen {
                return Err(SourceFailure::Frozen {
                    source: choice.dispute.source().clone(),
                    branches: [proposal.clone(), admit.clone()].into(),
                });
            }
        }
        Ok(())
    }
    fn recovery_vote(
        &self,
        vote: &Id<C>,
        proposal: &Id<C>,
        plan: &RecoveryPlan<'_, C>,
        base: &OfficeNode<C>,
    ) -> Judged<C, Member<C>> {
        let op = self.get(vote)?;
        if !matches!(&op.act, Act::Change(AuthorityChange::RecoveryVote { proposal: target }) if target == proposal)
        {
            return refused(SourceFault::Recovery);
        }
        self.chained(op)?;
        let actor = self.person(op, None)?;
        self.allowed_by_cuts(vote, &base.cuts, &base.support)?;
        if !plan.eligible.contains(&actor.first) {
            return refused(SourceFault::Recovery);
        }
        Ok(actor)
    }
    fn recovery_node(&self, id: &Id<C>, base: &OfficeNode<C>) -> Judged<C, OfficeNode<C>> {
        let op = self.get(id)?;
        self.chained(op)?;
        let actor = self.person(op, None)?;
        let Act::Change(AuthorityChange::RecoveryCommit {
            proposal,
            votes,
            snapshot,
        }) = &op.act
        else {
            return refused(SourceFault::Recovery);
        };
        let plan = self.recovery_plan(proposal, base)?;
        if op.author != plan.choice.target || !C::computer(&actor.device) {
            return refused(SourceFault::Consent);
        }
        let frame = self.snapshot_frame(snapshot, op)?;
        if !dispute_matches(&plan.choice.dispute, &frame.office()) {
            return refused(SourceFault::Stale);
        }
        let members = frame.members();
        if people::<C>(&members) != snapshot.people || !members.contains_key(&op.author) {
            return refused(SourceFault::Snapshot);
        }
        let mut support = base.support.clone();
        support.insert(proposal.clone());
        let mut missing = BTreeSet::new();
        for person in &plan.eligible {
            let Some(vote) = votes.get(person) else {
                missing.insert(person.clone());
                continue;
            };
            let voter = self.recovery_vote(vote, proposal, &plan, base)?;
            if voter.first != *person {
                return refused(SourceFault::Recovery);
            }
            support.insert(vote.clone());
            let voter = self.key_support(&self.get(vote)?.author)?;
            support.extend(voter.lines().iter().cloned());
        }
        if !missing.is_empty() {
            return Err(SourceFailure::MissingApprovals {
                proposal: proposal.clone(),
                people: missing,
            });
        }
        if votes.keys().any(|person| !plan.eligible.contains(person)) {
            return refused(SourceFault::Recovery);
        }
        support.extend(plan.choice.departed.iter().cloned());
        let author = self.key_support(&op.author)?;
        support.extend(author.lines().iter().cloned());
        support.insert(id.clone());
        Ok(OfficeNode {
            source: AuthorityRef::Act(id.clone()),
            key: op.author.clone(),
            person: actor.first,
            after: Some(id.clone()),
            support,
            cuts: base.cuts.clone(),
            setting: base.setting.clone(),
        })
    }
    fn recoveries(
        &self,
        base: &OfficeNode<C>,
        disputes: impl Fn(&OfficeDispute<Id<C>>) -> bool,
    ) -> BTreeMap<Id<C>, OfficeNode<C>> {
        let mut candidates = BTreeMap::new();
        for (id, op) in self.held() {
            let Act::Change(AuthorityChange::RecoveryCommit { proposal, .. }) = &op.act else {
                continue;
            };
            let Ok(proposed) = self.get(proposal) else {
                continue;
            };
            let Act::Change(AuthorityChange::RecoveryProposal { choice }) = &proposed.act else {
                continue;
            };
            if *choice.dispute.source() != base.source || !disputes(&choice.dispute) {
                continue;
            }
            if let Ok(node) = self.recovery_node(id, base) {
                candidates.insert(id.clone(), node);
            }
        }
        candidates
    }
    pub fn office(&self) -> SourceOffice<Id<C>> {
        self.resolution().state.clone()
    }
    pub fn members(&self) -> BTreeMap<String, Member<C>> {
        let mut members = self.raw_members().clone();
        let resolution = self.resolution();
        let exits = self.final_exits();
        members.retain(|_, member| match &member.source {
            AuthorityRef::Act(id) => {
                self.allowed_by_cuts(id, &resolution.cuts, &resolution.support)
                    .is_ok()
                    && self
                        .allowed_by_exits(id, exits, &resolution.support)
                        .is_ok()
            }
            _ => true,
        });
        for cut in &resolution.cuts {
            members.remove(&cut.key);
        }
        for exit in exits {
            members.remove(&exit.key);
        }
        members
    }
    /// One fold of every held statement: [`Facts`].
    pub fn facts(&self) -> Facts<C> {
        let resolution = self.resolution();
        let mut out = BTreeMap::new();
        for cut in &resolution.cuts {
            out.entry(cut.key.clone())
                .or_insert((cut.by.clone(), false));
        }
        for exit in self.final_exits() {
            out.entry(exit.key.clone())
                .or_insert((exit.by.clone(), true));
        }
        let whole: Vec<_> = (resolution.cuts.iter())
            .filter(|cut| self.reached(cut))
            .cloned()
            .collect();
        let mut cuts = BTreeMap::new();
        for cut in &whole {
            cuts.entry(cut.key.clone()).or_insert(cut.by.clone());
        }
        let bound = self.raw_members().clone();
        let retracted = (bound.iter())
            .filter(|(_, member)| self.retracted(member, &whole, &resolution.support))
            .map(|(key, _)| key.clone())
            .collect();
        let verdicts: BTreeMap<_, _> = (self.held())
            .map(|(id, _)| (id.clone(), self.assess(id)))
            .collect();
        Facts {
            office: resolution.state.clone(),
            bound,
            standing: self.members().into_keys().collect(),
            out,
            cuts,
            retracted,
            voided: (verdicts.iter())
                .filter(|(_, verdict)| verdict.is_ok())
                .filter_map(|(id, _)| match &self.lookup(id)?.act {
                    Act::Correct { corrects, .. } => Some(corrects),
                    _ => None,
                })
                .filter(|target| !self.lookup(target).is_some_and(|t| t.act.registers()))
                .cloned()
                .collect(),
            verdicts,
            stops: self.fills().stops.clone(),
            setting: (resolution.setting.clone())
                .and_then(|id| Some((id.clone(), self.setting(&id).ok()?))),
            inert: self.inert(),
        }
    }
    /// What [`Facts::extend`] reads of the held set.
    fn inert(&self) -> Inert<C> {
        let mut unheld = BTreeSet::new();
        let mut followed = BTreeSet::new();
        for (_, op) in self.held() {
            followed.extend(op.prev.iter());
            let named = Self::references(op).into_iter();
            unheld.extend(named.filter(|id| self.lookup(id).is_none()));
        }
        let mut ends: BTreeMap<String, BTreeSet<Id<C>>> = BTreeMap::new();
        for (id, op) in self.held() {
            let ends = ends.entry(op.author.clone()).or_default();
            if !followed.contains(id) {
                ends.insert(id.clone());
            }
        }
        let keys = self.raw_members().keys();
        let readings = keys.map(|key| (key.clone(), self.reading(key))).collect();
        Inert {
            unheld,
            ends,
            readings,
        }
    }
    /// Whether the record holds `cut`'s reach whole: every line of its key it
    /// names, back to the key's first. Until then it counts for no delete: a
    /// line it lacks may bind the key's person a key the cut leaves standing.
    fn reached(&self, cut: &SourceCut<C>) -> bool {
        let reach = self.data_coverage(&cut.key, cut.through.clone());
        reach.missing.is_empty()
    }
    /// Whether `whole`, cuts whose reach the record holds, retract `member`'s
    /// binding: the rule [`Community::members`] reads cuts by, where it can
    /// only refuse for good. Exits are not read: a later cut can take one back.
    fn retracted(
        &self,
        member: &Member<C>,
        whole: &[SourceCut<C>],
        power: &BTreeSet<Id<C>>,
    ) -> bool {
        let AuthorityRef::Act(admit) = &member.source else {
            return false;
        };
        let past_reach = SourceFailure::Refused {
            why: SourceFault::Binding,
        };
        self.allowed_by_cuts(admit, whole, power) == Err(past_reach)
    }
    /// Whether one held statement is established: lawful in its own past and
    /// standing after the whole held set's office, cuts and exits.
    pub fn assess(&self, id: &Id<C>) -> Judged<C, ()> {
        let op = self.get(id)?;
        let actor = self.person(op, None)?;
        let resolution = self.resolution();
        self.allowed_by_cuts(id, &resolution.cuts, &resolution.support)?;
        // An exit counts whatever another exit says (`exits`).
        if matches!(op.act, Act::Remove { .. }) && self.exit(id).is_ok() {
            return Ok(());
        }
        self.allowed_by_exits(id, self.final_exits(), &resolution.support)?;
        let base = |dispute: &OfficeDispute<Id<C>>| {
            resolution
                .nodes
                .get(dispute.source())
                .ok_or(SourceFailure::Refused {
                    why: SourceFault::Recovery,
                })
        };
        let proposed = |proposal: &Id<C>| match &self.get(proposal)?.act {
            Act::Change(AuthorityChange::RecoveryProposal { choice }) => Ok(choice),
            _ => refused(SourceFault::Recovery),
        };
        match &op.act {
            Act::Correct {
                corrects,
                replacement,
            } => {
                let target = self.get(corrects)?;
                let author = self.person(target, None)?;
                if author.first != actor.first {
                    return refused(SourceFault::Correction);
                }
                // A person's word against their own line no app states (a
                // visit's Stop): it counts, and moves no app's part.
                if matches!(
                    target.act,
                    Act::Other { .. } | Act::Relay | Act::Cutover { .. } | Act::Fill { .. }
                ) && replacement.is_none()
                {
                    return Ok(());
                }
                let mut at = target;
                let mut visited = BTreeSet::new();
                let part = loop {
                    if let Some(part) = at.act.part() {
                        break part;
                    }
                    let Act::Correct { corrects, .. } = &at.act else {
                        return refused(SourceFault::Correction);
                    };
                    if !visited.insert(corrects.clone()) {
                        return refused(SourceFault::Cycle);
                    }
                    at = self.get(corrects)?;
                };
                if replacement.as_ref().is_some_and(|p| p != part) {
                    return refused(SourceFault::Correction);
                }
                Ok(())
            }
            Act::Invite { .. } => self.invitation(id, None),
            Act::Admit { key, .. } => self.identity(key, &AuthorityRef::Act(id.clone())).map(drop),
            Act::Accept { .. } => self.chained(op),
            Act::Fill { .. } if !C::computer(&actor.device) => refused(SourceFault::Computer),
            Act::Fill { .. } => {
                self.fills()
                    .verdicts
                    .get(id)
                    .cloned()
                    .unwrap_or(Err(SourceFailure::Refused {
                        why: SourceFault::Cycle,
                    }))
            }
            Act::HandOn { .. } | Act::Meets | Act::Slots { .. } | Act::Remove { .. } => {
                if resolution.selected.contains(id) {
                    return Ok(());
                }
                self.chained(op)?;
                if let Act::HandOn { key } | Act::Remove { key, .. } = &op.act
                    && *key != op.author
                {
                    self.bound(key)?;
                }
                if let Some(failure) = office_failure(&resolution.state) {
                    return Err(failure);
                }
                if resolution.nodes.values().any(|node| node.key == op.author) {
                    return refused(SourceFault::Stale);
                }
                // A non-holder's Remove of another is an ask: it cuts nobody.
                match &op.act {
                    Act::Remove { .. } => Ok(()),
                    _ => refused(SourceFault::Office),
                }
            }
            Act::Change(AuthorityChange::RecoveryProposal { choice }) => {
                self.recovery_plan(id, base(&choice.dispute)?).map(drop)
            }
            Act::Change(AuthorityChange::RecoveryVote { proposal }) => {
                let choice = proposed(proposal)?;
                let base = base(&choice.dispute)?;
                let plan = self.recovery_plan(proposal, base)?;
                self.recovery_vote(id, proposal, &plan, base).map(drop)
            }
            Act::Change(AuthorityChange::RecoveryCommit { proposal, .. }) => {
                let choice = proposed(proposal)?;
                self.recovery_node(id, base(&choice.dispute)?)?;
                if resolution.selected.contains(id) {
                    return Ok(());
                }
                Err(
                    office_failure(&resolution.state).unwrap_or(SourceFailure::Refused {
                        why: SourceFault::Stale,
                    }),
                )
            }
            _ => Ok(()),
        }
    }
}

/// The lines a key's binding rests on: its own, and the supports of the
/// keys those rest on, linked, not copied. A key's support is made once,
/// whatever its depth; its lines are gathered, once, only where read.
struct Support<I> {
    own: Option<I>,
    on: Vec<Rc<Support<I>>>,
    lines: OnceCell<BTreeSet<I>>,
}
impl<I> Default for Support<I> {
    fn default() -> Self {
        Self {
            own: None,
            on: Vec::new(),
            lines: OnceCell::new(),
        }
    }
}
/// Let go of a long line of supports one at a time, not by a drop that
/// recurses once for each support it frees.
impl<I> Drop for Support<I> {
    fn drop(&mut self) {
        let mut freed = core::mem::take(&mut self.on);
        while let Some(on) = freed.pop() {
            if let Ok(mut on) = Rc::try_unwrap(on) {
                freed.append(&mut on.on);
            }
        }
    }
}
impl<I: Ord + Clone> Support<I> {
    fn of(line: I) -> Self {
        Self {
            own: Some(line),
            on: Vec::new(),
            lines: OnceCell::new(),
        }
    }
    /// Every line of this support, gathered by a walk with its own stack.
    fn lines(&self) -> &BTreeSet<I> {
        self.lines.get_or_init(|| {
            let mut lines = BTreeSet::new();
            let mut met = BTreeSet::new();
            let mut walk = vec![self];
            while let Some(support) = walk.pop() {
                if !met.insert(core::ptr::from_ref(support)) {
                    continue;
                }
                if let Some(gathered) = support.lines.get() {
                    lines.extend(gathered.iter().cloned());
                    continue;
                }
                lines.extend(support.own.iter().cloned());
                walk.extend(support.on.iter().map(|on| &**on));
            }
            lines
        })
    }
}

/// Why a line a coverage lacks is retracted: what the coverage lacks, else
/// for good.
fn beyond<C: Vocabulary>(coverage: &DataCoverage<C>) -> SourceFailure<Id<C>> {
    match coverage.missing.is_empty() {
        true => SourceFailure::Refused {
            why: SourceFault::Binding,
        },
        false => SourceFailure::Missing {
            sources: coverage.missing.clone(),
        },
    }
}

/// `id` and the lines of `support`, each once, in order: the lines a
/// statement rests on, read in place.
fn sources<'s, I: Ord>(id: &'s I, support: &'s BTreeSet<I>) -> impl Iterator<Item = &'s I> {
    use core::ops::Bound::{Excluded, Unbounded};
    let before = support.range::<I, _>(..id);
    let after = support.range::<I, _>((Excluded(id), Unbounded));
    before.chain(core::iter::once(id)).chain(after)
}

fn finish<C: Vocabulary>(
    node: OfficeNode<C>,
    state: SourceOffice<Id<C>>,
    selected: BTreeSet<Id<C>>,
    nodes: BTreeMap<Ref<C>, OfficeNode<C>>,
) -> OfficeResult<C> {
    OfficeResult {
        state,
        cuts: node.cuts,
        selected,
        support: node.support,
        nodes,
        setting: node.setting,
    }
}

fn office_failure<I: Ord + Clone>(office: &SourceOffice<I>) -> Option<SourceFailure<I>> {
    match office {
        SourceOffice::Frozen {
            source,
            conflict:
                OfficeConflict::Claims {
                    branches: evidence, ..
                }
                | OfficeConflict::Recoveries {
                    commits: evidence, ..
                },
        } => Some(SourceFailure::Frozen {
            source: source.clone(),
            branches: evidence.clone(),
        }),
        SourceOffice::Frozen {
            conflict: OfficeConflict::Dependency { cause, .. },
            ..
        } => Some(cause.clone()),
        SourceOffice::Missing { sources } => Some(SourceFailure::Missing {
            sources: sources.clone(),
        }),
        _ => None,
    }
}

fn dispute_matches<I: Ord>(dispute: &OfficeDispute<I>, office: &SourceOffice<I>) -> bool {
    match (dispute, office) {
        (
            OfficeDispute::Claims {
                source: expected,
                branches,
            },
            SourceOffice::Frozen {
                source,
                conflict:
                    OfficeConflict::Claims {
                        branches: actual, ..
                    },
            },
        ) => expected == source && branches.len() >= 2 && branches.is_subset(actual),
        (
            OfficeDispute::Vacancy {
                source: expected,
                exits,
            },
            SourceOffice::Vacant {
                source,
                exits: actual,
                ..
            },
        ) => expected == source && !exits.is_empty() && exits.is_subset(actual),
        (
            OfficeDispute::Unaccepted {
                source: expected,
                hand_on: named,
            },
            SourceOffice::Pending { source, hand_on },
        ) => expected == source && named == hand_on,
        _ => false,
    }
}
