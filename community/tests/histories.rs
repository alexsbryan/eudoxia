//! Generated membership histories, each judged whole and held to a recorded
//! digest of every answer the interpreter gives of it: the office, each
//! binding, who stands, who is out and by which Remove, each cut, each
//! statement's verdict, each guest's Stop, and the same asked one answer at a
//! time of a second interpreter, in another order. A change to how the
//! interpreter works that turns any answer turns a digest.
//!
//! The histories are made from a seed, so they are the same on every run:
//! one inviter for everyone, inviters spread, people invited by the invited,
//! long runs of other records around an issuer's Invites, linked devices,
//! Removes of every kind, bindings that repeat, conflict or ask for
//! themselves, invitations closed, expired, redeemed twice or forked, the
//! office handed on, forked, vacated and recovered, and guests. More than
//! half of them are then damaged: lines lost or forged, chains forked,
//! looped or crossed, flags turned.
//!
//! To record again after a change that is meant to turn an answer:
//! `cargo test --release --test histories -- --nocapture` prints each
//! family's digest and how often each outcome came up.
use eudoxia_community::{
    Act, AuthorityChange, AuthorityRef, Community, Evidence, OfficeConflict, OfficeDispute,
    PeopleSnapshot, RecoveryChoice, Redemption, Roots, SourceFailure, SourceMember, SourceOffice,
    Statement, Vocabulary, Whole,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{Debug, Write as _};

#[derive(Debug, Clone, PartialEq, Eq)]
struct V;
impl Vocabulary for V {
    type Id = u32;
    type Person = String;
    /// Whether the device is a computer.
    type Device = bool;
    fn computer(device: &bool) -> bool {
        *device
    }
}

const KEEPER: &str = "keeper";
const HOUR: i64 = 3_600;

/// SplitMix64: the same draws from the same seed, everywhere.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn chance(&mut self, percent: u64) -> bool {
        self.next() % 100 < percent
    }
}

/// A key the generator believes bound: its person's first key, and whether
/// it is a computer. The belief steers what is written next; it is never
/// compared with an answer.
#[derive(Clone)]
struct Key {
    key: String,
    first: String,
    computer: bool,
}

/// One history as it is written: lines by id, each author's newest line,
/// and what the generator believes of it so far.
struct World {
    rng: Rng,
    roots: BTreeMap<String, SourceMember<u32, String, bool>>,
    held: BTreeMap<u32, Statement<V>>,
    forged: BTreeSet<u32>,
    used: BTreeSet<u32>,
    tips: BTreeMap<String, u32>,
    clock: i64,
    keys: Vec<Key>,
    inviters: Vec<String>,
    holder: String,
    named: u32,
}

impl World {
    /// A house: its keeper's computer, sometimes the keeper's second
    /// computer, another person's computer and a third person's phone.
    fn new(seed: u64) -> Self {
        let mut world = World {
            rng: Rng(seed),
            roots: BTreeMap::new(),
            held: BTreeMap::new(),
            forged: BTreeSet::new(),
            used: BTreeSet::new(),
            tips: BTreeMap::new(),
            clock: 1_000,
            keys: Vec::new(),
            inviters: Vec::new(),
            holder: KEEPER.into(),
            named: 0,
        };
        let root = |world: &mut World, key: &str, first: &str, computer: bool| {
            let member = SourceMember::root(first.into(), first.into(), computer);
            world.roots.insert(key.into(), member);
            world.keys.push(Key {
                key: key.into(),
                first: first.into(),
                computer,
            });
        };
        root(&mut world, KEEPER, KEEPER, true);
        if world.rng.chance(40) {
            root(&mut world, "keeper-laptop", KEEPER, true);
        }
        if world.rng.chance(70) {
            root(&mut world, "rosa", "rosa", true);
        }
        if world.rng.chance(40) {
            root(&mut world, "phone", "phone", false);
        }
        world
    }
    fn evidence(&self) -> Evidence<V> {
        Evidence {
            held: self.held.clone(),
            forged: self.forged.clone(),
        }
    }
    fn genesis(&self) -> Roots<V> {
        Roots::genesis(self.roots.clone(), KEEPER.into()).unwrap()
    }
    /// An id no line has had: ids fall in no order of writing, so the order
    /// the interpreter meets lines in is not the order they were written in.
    fn id(&mut self) -> u32 {
        loop {
            let id = 1 + self.rng.below(60_000) as u32;
            if self.used.insert(id) {
                return id;
            }
        }
    }
    fn put(&mut self, author: &str, prev: Option<u32>, act: Act<V>) -> u32 {
        let id = self.id();
        self.clock += 1 + self.rng.below(3) as i64;
        let line = Statement {
            author: author.into(),
            stands_as: author.into(),
            prev,
            at: self.clock,
            readable: true,
            delegated: false,
            act,
        };
        self.held.insert(id, line);
        id
    }
    /// `author`'s next line, after its newest.
    fn write(&mut self, author: &str, act: Act<V>) -> u32 {
        let prev = self.tips.get(author).copied();
        let id = self.put(author, prev, act);
        self.tips.insert(author.into(), id);
        id
    }
    fn invite(&mut self, by: &str, device_of: Option<String>) -> u32 {
        let until = self.clock + 5_000;
        self.write(by, Act::Invite { until, device_of })
    }
    fn admit_act(key: &str, person: &str, invite: Option<u32>, device: bool) -> Act<V> {
        Act::Admit {
            person: person.into(),
            key: key.into(),
            sound: true,
            redemption: invite.map(|invite| Redemption {
                invite,
                device,
                consent: true,
            }),
        }
    }
    fn admit(&mut self, by: &str, invite: Option<u32>, key: &str, device: bool) -> u32 {
        self.write(by, Self::admit_act(key, key, invite, device))
    }
    fn name(&mut self, kind: &str) -> String {
        self.named += 1;
        format!("{kind}{}", self.named)
    }
    fn believe(&mut self, key: &str, first: &str, computer: bool) {
        self.keys.push(Key {
            key: key.into(),
            first: first.into(),
            computer,
        });
    }
    /// `by` lets a new person in: an Invite, then its Admit.
    fn let_in(&mut self, by: &str) -> String {
        let key = self.name("m");
        let computer = self.rng.chance(70);
        let invite = self.invite(by, None);
        self.admit(by, Some(invite), &key, computer);
        self.believe(&key, &key, computer);
        self.inviters.push(by.into());
        key
    }
    /// `by` links another device of its own person.
    fn link(&mut self, by: &str) -> String {
        let first = self.first_of(by);
        let key = self.name("d");
        let computer = self.rng.chance(50);
        let invite = self.invite(by, Some(first.clone()));
        self.admit(by, Some(invite), &key, computer);
        self.believe(&key, &first, computer);
        key
    }
    /// Records no rule here reads, on `by`'s chain.
    fn noise(&mut self, by: &str, lines: usize) {
        for _ in 0..lines {
            let act = if self.rng.chance(70) {
                let part = ["notes", "money"][self.rng.below(2)].into();
                Act::Data { part }
            } else {
                let through = self.some_lines(2);
                Act::Other { through }
            };
            self.write(by, act);
        }
    }
    fn some_lines(&mut self, most: usize) -> Vec<u32> {
        let ids: Vec<u32> = self.held.keys().copied().collect();
        let count = self.rng.below(most + 1).min(ids.len());
        (0..count).map(|_| ids[self.rng.below(ids.len())]).collect()
    }
    fn a_line(&mut self) -> u32 {
        let ids: Vec<u32> = self.held.keys().copied().collect();
        match ids.len() {
            0 => 7,
            n => ids[self.rng.below(n)],
        }
    }
    fn first_of(&self, key: &str) -> String {
        let known = self.keys.iter().find(|k| k.key == key);
        known.map_or(key.into(), |k| k.first.clone())
    }
    fn anyone(&mut self) -> String {
        self.keys[self.rng.below(self.keys.len())].key.clone()
    }
    fn a_computer(&mut self) -> String {
        let computers: Vec<_> = self.keys.iter().filter(|k| k.computer).collect();
        computers[self.rng.below(computers.len())].key.clone()
    }
    /// A key of another person than `key`'s, when the generator knows one.
    fn another(&mut self, key: &str) -> String {
        let first = self.first_of(key);
        let others: Vec<_> = self.keys.iter().filter(|k| k.first != first).collect();
        match others.len() {
            0 => "nobody".into(),
            n => others[self.rng.below(n)].key.clone(),
        }
    }
    /// Lines of `key`'s chain a Remove of it may name: none, its newest, or
    /// any of them.
    fn through(&mut self, key: &str) -> Vec<u32> {
        let tip = self.tips.get(key).copied();
        let own: Vec<u32> = (self.held.iter())
            .filter(|(_, line)| line.author == key)
            .map(|(id, _)| *id)
            .collect();
        match (self.rng.below(3), tip) {
            (1, Some(tip)) => vec![tip],
            (2, Some(_)) => vec![own[self.rng.below(own.len())]],
            _ => Vec::new(),
        }
    }
    fn remove(&mut self, by: &str, key: &str) -> u32 {
        let through = self.through(key);
        let key = key.into();
        self.write(by, Act::Remove { key, through })
    }
    /// `people` more people, each let in by `who` chooses, with other
    /// records between.
    fn grow(&mut self, people: usize, who: Inviting) {
        let mut last: String = KEEPER.into();
        for _ in 0..people {
            let by = match who {
                Inviting::Keeper => KEEPER.into(),
                Inviting::Anyone => self.anyone(),
                Inviting::Last => last.clone(),
            };
            if self.rng.chance(30) {
                let lines = self.rng.below(4);
                self.noise(&by, lines);
            }
            last = self.let_in(&by);
        }
    }
    /// The interpreter's own reading of what is held so far, for a line
    /// that must restate it (a recovery's dispute and snapshot).
    fn read(&self) -> (SourceOffice<u32>, BTreeMap<String, String>) {
        let (roots, evidence) = (self.genesis(), self.evidence());
        let community = Community::new(&roots, &evidence);
        let people = (community.members().values())
            .map(|m| (m.first.clone(), m.person.clone()))
            .collect();
        (community.office(), people)
    }
    fn snapshot(&self, people: &BTreeMap<String, String>) -> PeopleSnapshot<u32, String> {
        PeopleSnapshot {
            through: self.tips.values().copied().collect(),
            people: people.clone(),
        }
    }
}

#[derive(Clone, Copy)]
enum Inviting {
    Keeper,
    Anyone,
    Last,
}

fn one_inviter(w: &mut World) {
    let people = 1 + w.rng.below(10);
    w.grow(people, Inviting::Keeper);
    let lines = w.rng.below(6);
    w.noise(KEEPER, lines);
}

fn inviters_spread(w: &mut World) {
    let people = 2 + w.rng.below(12);
    w.grow(people, Inviting::Anyone);
    for _ in 0..w.rng.below(4) {
        let by = w.anyone();
        w.noise(&by, 2);
    }
}

fn invited_by_the_invited(w: &mut World) {
    let people = 2 + w.rng.below(8);
    w.grow(people, Inviting::Last);
    for _ in 0..w.rng.below(4) {
        let by = w.anyone();
        w.noise(&by, 2);
    }
}

/// Twelve to fourteen levels of people each let in by the one before.
fn a_long_line(w: &mut World) {
    let people = 12 + w.rng.below(3);
    w.grow(people, Inviting::Last);
    let by = w.anyone();
    w.noise(&by, 3);
}

/// Long runs of other records on an issuer's chain before its Invites,
/// between an Invite and its Admit, and after.
fn long_runs(w: &mut World) {
    let before = 20 + w.rng.below(60);
    w.noise(KEEPER, before);
    for _ in 0..1 + w.rng.below(5) {
        let by = if w.rng.chance(60) {
            KEEPER.into()
        } else {
            w.anyone()
        };
        let key = w.name("m");
        let invite = w.invite(&by, None);
        let between = w.rng.below(20);
        w.noise(&by, between);
        w.admit(&by, Some(invite), &key, true);
        w.believe(&key, &key, true);
        let after = w.rng.below(25);
        w.noise(&by, after);
    }
    let after = w.rng.below(40);
    w.noise(KEEPER, after);
}

fn linked_devices(w: &mut World) {
    let people = 1 + w.rng.below(4);
    w.grow(people, Inviting::Anyone);
    for _ in 0..1 + w.rng.below(4) {
        let by = w.anyone();
        match w.rng.below(6) {
            // A link naming another person's first key.
            0 => {
                let other = w.another(&by);
                let other = w.first_of(&other);
                let key = w.name("d");
                let invite = w.invite(&by, Some(other));
                w.admit(&by, Some(invite), &key, true);
            }
            // A new device that then lets a person in, or links another.
            1 => {
                let device = w.link(&by);
                if w.rng.chance(50) {
                    w.let_in(&device);
                } else {
                    w.link(&device);
                }
            }
            _ => drop(w.link(&by)),
        }
    }
    let by = w.anyone();
    w.noise(&by, 2);
}

fn removes(w: &mut World) {
    let people = 3 + w.rng.below(6);
    w.grow(people, Inviting::Anyone);
    for _ in 0..w.rng.below(3) {
        let by = w.anyone();
        w.link(&by);
    }
    for _ in 0..1 + w.rng.below(4) {
        let key = w.anyone();
        let own: Vec<String> = (w.keys.iter())
            .filter(|k| k.first == w.first_of(&key) && k.key != key)
            .map(|k| k.key.clone())
            .collect();
        match (w.rng.below(8), own.first()) {
            // A person takes their own key out, from it or from another.
            (0, _) => drop(w.remove(&key, &key)),
            (1, Some(other)) => drop(w.remove(other, &key)),
            // Two devices of one person remove each other.
            (2, Some(other)) => {
                w.remove(&key, other);
                w.remove(other, &key);
            }
            // The keeper cuts a key, or one that let others in.
            (3 | 4, _) => {
                let target = w.another(KEEPER);
                w.remove(KEEPER, &target);
            }
            (5, _) if !w.inviters.is_empty() => {
                let inviter = w.inviters[w.rng.below(w.inviters.len())].clone();
                if w.rng.chance(50) {
                    w.remove(KEEPER, &inviter);
                } else {
                    w.remove(&inviter, &inviter);
                }
            }
            // Someone who does not hold the office asks.
            (6, _) => {
                let target = w.another(&key);
                w.remove(&key, &target);
            }
            // Every key of a person, cut one after another.
            _ => {
                let target = w.another(KEEPER);
                let first = w.first_of(&target);
                let all: Vec<String> = (w.keys.iter())
                    .filter(|k| k.first == first)
                    .map(|k| k.key.clone())
                    .collect();
                for key in all {
                    w.remove(KEEPER, &key);
                }
            }
        }
        // What the keys go on to write, removed or not.
        let by = w.anyone();
        match w.rng.below(3) {
            0 => drop(w.let_in(&by)),
            1 => w.noise(&by, 2),
            _ => {}
        }
    }
}

/// Bindings that repeat, conflict, name a root, or ask for themselves.
fn bindings_in_conflict(w: &mut World) {
    let people = 2 + w.rng.below(4);
    w.grow(people, Inviting::Anyone);
    for _ in 0..1 + w.rng.below(3) {
        let by = w.anyone();
        match w.rng.below(9) {
            // A second Admit of a bound key, alike or not, by a key that
            // was bound before it.
            0 | 1 => {
                let at = w.rng.below(w.keys.len());
                let known = w.keys[at].clone();
                let by = &w.keys[w.rng.below(at + 1)];
                let by = match by.first == known.first {
                    true => KEEPER.into(),
                    false => by.key.clone(),
                };
                let invite = w.invite(&by, None);
                let alike = w.rng.chance(50);
                w.admit(&by, Some(invite), &known.key, known.computer == alike);
            }
            // The same issuer admits a key twice.
            2 => {
                let key = w.let_in(&by);
                let invite = w.invite(&by, None);
                let device = w.rng.chance(50);
                w.admit(&by, Some(invite), &key, device);
            }
            // An Admit of a key the roots name.
            3 => {
                let invite = w.invite(&by, None);
                w.admit(&by, Some(invite), KEEPER, true);
            }
            // A key nobody bound admits itself.
            4 => {
                let key = w.name("x");
                let invite = w.invite(&key, None);
                w.admit(&key, Some(invite), &key, true);
                // And a key that stands admits it too, alike or not.
                if w.rng.chance(60) {
                    let invite = w.invite(&by, None);
                    let alike = w.rng.chance(50);
                    w.admit(&by, Some(invite), &key, alike);
                }
                w.noise(&key, 1);
            }
            // Two keys nobody bound admit each other, and one a third.
            5 => {
                let (one, two) = (w.name("x"), w.name("x"));
                let invite = w.invite(&one, None);
                w.admit(&one, Some(invite), &two, true);
                let invite = w.invite(&two, None);
                w.admit(&two, Some(invite), &one, true);
                w.let_in(&two);
            }
            // A person let in admits the one who let them in, again,
            // alike or not; then lets others in.
            6 => {
                let (one, two) = (w.name("m"), w.name("m"));
                let invite = w.invite(&by, None);
                w.admit(&by, Some(invite), &one, true);
                let invite = w.invite(&one, None);
                w.admit(&one, Some(invite), &two, true);
                let alike = w.rng.chance(50);
                // The second Admit on the new person's own chain, or on
                // the first inviter's, standing as the new person.
                if w.rng.chance(70) {
                    let invite = w.invite(&two, None);
                    w.admit(&two, Some(invite), &one, alike);
                } else {
                    let invite = w.invite(&by, None);
                    let admit = w.admit(&by, Some(invite), &one, alike);
                    w.held.get_mut(&admit).unwrap().stands_as = two.clone();
                }
                w.noise(&one, 1);
                if w.rng.chance(50) {
                    w.let_in(&two);
                }
            }
            // A key bound twice: by one it then lets in itself, and by
            // another who stands; one of the two may fail.
            7 => {
                let (key, other) = (w.name("m"), w.name("m"));
                // The first by the other key, or by a key that stands
                // under an Invite standing as the other key.
                let first = match w.rng.chance(70) {
                    true => other.clone(),
                    false => by.clone(),
                };
                let early = w.invite(&first, None);
                w.held.get_mut(&early).unwrap().stands_as = other.clone();
                let mine = w.admit(&first, Some(early), &key, true);
                let invite = w.invite(&key, None);
                w.admit(&key, Some(invite), &other, true);
                let invite = w.invite(&by, None);
                let alike = w.rng.chance(60);
                w.admit(&by, Some(invite), &key, alike);
                if w.rng.chance(30) {
                    w.held.get_mut(&mine).unwrap().at += 9_000;
                }
                w.noise(&key, 1);
                w.noise(&other, 1);
            }
            // A chain of keys under one nobody bound.
            _ => {
                let mut by = w.name("x");
                for _ in 0..1 + w.rng.below(3) {
                    let key = w.name("x");
                    let invite = w.invite(&by, None);
                    w.admit(&by, Some(invite), &key, true);
                    by = key;
                }
            }
        }
    }
}

/// Invitations closed, expired, redeemed twice, borrowed, bare or forked.
fn invitations(w: &mut World) {
    let people = 1 + w.rng.below(4);
    w.grow(people, Inviting::Anyone);
    for _ in 0..2 + w.rng.below(4) {
        let by = w.anyone();
        let key = w.name("m");
        match w.rng.below(12) {
            // Closed by a newer Invite before its Admit.
            0 => {
                let old = w.invite(&by, None);
                w.invite(&by, None);
                w.admit(&by, Some(old), &key, true);
            }
            // Redeemed, closed by a newer Invite, then redeemed again.
            1 => {
                let old = w.invite(&by, None);
                w.admit(&by, Some(old), &key, true);
                w.invite(&by, None);
                let late = w.name("m");
                w.admit(&by, Some(old), &late, true);
            }
            // Expired when redeemed.
            2 => {
                let until = w.clock + 2;
                let device_of = None;
                let invite = w.write(&by, Act::Invite { until, device_of });
                w.noise(&by, 2);
                w.admit(&by, Some(invite), &key, true);
            }
            // Redeemed twice: for two keys, or for one.
            3 => {
                let invite = w.invite(&by, None);
                w.admit(&by, Some(invite), &key, true);
                let again = match w.rng.chance(50) {
                    true => w.name("m"),
                    false => key.clone(),
                };
                w.admit(&by, Some(invite), &again, true);
            }
            // No invitation named.
            4 => drop(w.admit(&by, None, &key, true)),
            // Another author's Invite.
            5 => {
                let other = w.another(&by);
                let invite = w.invite(&other, None);
                w.admit(&by, Some(invite), &key, true);
            }
            // A line that is no Invite, or one not held.
            6 => {
                let named = match w.rng.chance(50) {
                    true => w.a_line(),
                    false => w.id(),
                };
                w.admit(&by, Some(named), &key, true);
            }
            // Without the key's consent, or with a key that is none.
            7 => {
                let invite = w.invite(&by, None);
                let id = w.admit(&by, Some(invite), &key, true);
                let consent = w.rng.chance(50);
                if let Act::Admit {
                    sound, redemption, ..
                } = &mut w.held.get_mut(&id).unwrap().act
                {
                    *sound = consent;
                    redemption.as_mut().unwrap().consent = !consent;
                }
            }
            // The issuer's chain forks at the Invite: its Admit on one
            // branch, a newer Invite on the other.
            8 => {
                let old = w.invite(&by, None);
                w.admit(&by, Some(old), &key, true);
                let until = w.clock + 5_000;
                let device_of = None;
                let newer = w.put(&by, Some(old), Act::Invite { until, device_of });
                if w.rng.chance(50) {
                    w.tips.insert(by.clone(), newer);
                }
            }
            // An Invite its issuer wrote on another's behalf, or in a
            // version this build does not read.
            9 => {
                let invite = w.invite(&by, None);
                let line = w.held.get_mut(&invite).unwrap();
                match w.rng.chance(50) {
                    true => line.delegated = true,
                    false => line.readable = false,
                }
                w.admit(&by, Some(invite), &key, true);
            }
            // Many open Invites, redeemed out of order.
            10 => {
                let invites: Vec<u32> = (0..3).map(|_| w.invite(&by, None)).collect();
                let which = invites[w.rng.below(3)];
                w.admit(&by, Some(which), &key, true);
            }
            _ => drop(w.let_in(&by)),
        }
    }
}

fn office(w: &mut World) {
    let people = 2 + w.rng.below(4);
    w.grow(people, Inviting::Anyone);
    if w.rng.chance(40) {
        let by = w.anyone();
        w.link(&by);
    }
    for _ in 0..2 + w.rng.below(5) {
        let holder = w.holder.clone();
        match w.rng.below(12) {
            0 => drop(w.write(&holder, Act::Meets)),
            1 => {
                let per_computer = [0, 1, 3, 8, 9][w.rng.below(5)];
                w.write(&holder, Act::Slots { per_computer });
            }
            2 => {
                let by = w.anyone();
                w.write(&by, Act::Meets);
            }
            3 => {
                let target = w.another(&holder);
                w.remove(&holder, &target);
            }
            // A hand-on: accepted, withdrawn, both, or neither.
            4..=6 => {
                let key = match w.rng.below(6) {
                    0 => w.anyone(),
                    1 => "nobody".into(),
                    _ => w.a_computer(),
                };
                let hand_on = w.write(&holder, Act::HandOn { key: key.clone() });
                let how = w.rng.below(5);
                if how == 1 || how == 2 {
                    let key = holder.clone();
                    w.write(&holder, Act::HandOn { key });
                }
                if how >= 2 {
                    w.write(&key, Act::Accept { hand_on });
                    w.holder = key;
                }
            }
            // The holder's chain forks: an office act on each branch.
            7 => {
                let prev = w.tips.get(&holder).copied();
                w.put(&holder, prev, Act::Meets);
                w.write(&holder, Act::Slots { per_computer: 2 });
            }
            // The holder leaves.
            8 => drop(w.remove(&holder, &holder)),
            // An Accept of a line that handed nothing on, or by another.
            9 => {
                let (by, hand_on) = (w.anyone(), w.a_line());
                w.write(&by, Act::Accept { hand_on });
            }
            // The first keeper acts again, or the holder cuts a key two
            // Admits bind unlike.
            10 if w.rng.chance(50) => drop(w.write(KEEPER, Act::Meets)),
            10 => {
                let key = w.name("m");
                for device in [true, false] {
                    let by = w.anyone();
                    let invite = w.invite(&by, None);
                    w.admit(&by, Some(invite), &key, device);
                }
                w.remove(&holder, &key);
            }
            _ => {
                let by = w.anyone();
                w.let_in(&by);
            }
        }
    }
}

/// Visits, their Stops, and corrections of other lines.
fn guests(w: &mut World) {
    let people = 1 + w.rng.below(3);
    w.grow(people, Inviting::Anyone);
    let mut settings = Vec::new();
    let mut fills = Vec::new();
    let mut data = Vec::new();
    for _ in 0..3 + w.rng.below(8) {
        let host = match w.rng.chance(80) {
            true => w.a_computer(),
            false => w.anyone(),
        };
        match w.rng.below(10) {
            0 => {
                let per_computer = [1, 2, 4, 9][w.rng.below(4)];
                settings.push(w.write(KEEPER, Act::Slots { per_computer }));
            }
            1..=4 => {
                let key = match w.rng.below(8) {
                    0 => w.anyone(),
                    1 => "g1".into(),
                    _ => w.name("g"),
                };
                let lasts = [5, 40, HOUR, 48 * HOUR, 48 * HOUR + 9, 0][w.rng.below(6)];
                let under = match w.rng.below(4) {
                    0 if !settings.is_empty() => Some(settings[w.rng.below(settings.len())]),
                    1 => Some(w.a_line()),
                    _ => None,
                };
                let fill = Act::Fill {
                    key,
                    until: w.clock + lasts,
                    under,
                    consent: !w.rng.chance(8),
                };
                fills.push(w.write(&host, fill));
            }
            // A Stop, by the host or by another.
            5 | 6 if !fills.is_empty() => {
                let corrects = fills[w.rng.below(fills.len())];
                let by = match w.rng.chance(75) {
                    true => w.held[&corrects].author.clone(),
                    false => w.anyone(),
                };
                let replacement = None;
                w.write(
                    &by,
                    Act::Correct {
                        corrects,
                        replacement,
                    },
                );
            }
            // An app's line, and corrections of it and of each other.
            7 | 8 => {
                let part: String = ["notes", "money"][w.rng.below(2)].into();
                let first = w.write(&host, Act::Data { part: part.clone() });
                data.push(first);
                let corrects = data[w.rng.below(data.len())];
                let replacement = match w.rng.below(3) {
                    0 => None,
                    1 => Some(part),
                    _ => Some("other".into()),
                };
                let by = match w.rng.chance(70) {
                    true => w.held[&corrects].author.clone(),
                    false => w.anyone(),
                };
                data.push(w.write(
                    &by,
                    Act::Correct {
                        corrects,
                        replacement,
                    },
                ));
            }
            // More visits at once than the host has slots.
            9 if w.rng.chance(50) => {
                for _ in 0..3 + w.rng.below(3) {
                    let fill = Act::Fill {
                        key: w.name("g"),
                        until: w.clock + 40 * HOUR,
                        under: settings.last().copied(),
                        consent: true,
                    };
                    fills.push(w.write(&host, fill));
                }
            }
            // A correction of a line no app wrote.
            _ => {
                let corrects = w.a_line();
                let by = w.held.get(&corrects).map_or(host, |l| l.author.clone());
                let replacement = match w.rng.chance(50) {
                    true => None,
                    false => Some("notes".into()),
                };
                w.write(
                    &by,
                    Act::Correct {
                        corrects,
                        replacement,
                    },
                );
            }
        }
        w.clock += [0, 30, 2 * HOUR][w.rng.below(3)];
    }
}

/// The office disputed, then recovered or not: a proposal restating the
/// dispute and the people, each person's vote, the commit.
fn recoveries(w: &mut World) {
    if !w.roots.contains_key("rosa") {
        let member = SourceMember::root("rosa".into(), "rosa".into(), true);
        w.roots.insert("rosa".into(), member);
        w.believe("rosa", "rosa", true);
    }
    let people = 1 + w.rng.below(3);
    w.grow(people, Inviting::Anyone);
    if w.rng.chance(30) {
        let by = w.anyone();
        w.link(&by);
    }
    let left = w.rng.chance(30).then(|| {
        let key = w.another(KEEPER);
        w.remove(&key, &key)
    });
    match w.rng.below(3) {
        0 => drop(w.remove(KEEPER, KEEPER)),
        1 => {
            let prev = w.tips.get(KEEPER).copied();
            w.put(KEEPER, prev, Act::Meets);
            w.write(KEEPER, Act::Meets);
        }
        _ => {
            let key = w.another(KEEPER);
            w.write(KEEPER, Act::HandOn { key });
        }
    }
    let twist = w.rng.below(12);
    let mut proposed = Vec::new();
    for round in 0..1 + usize::from(twist == 0) {
        let (office, mut people) = w.read();
        let dispute = match office {
            SourceOffice::Vacant { source, exits } => OfficeDispute::Vacancy { source, exits },
            SourceOffice::Pending { source, hand_on } => {
                OfficeDispute::Unaccepted { source, hand_on }
            }
            SourceOffice::Frozen {
                source,
                conflict: OfficeConflict::Claims { branches, .. },
            } => OfficeDispute::Claims { source, branches },
            // Not the dispute this family writes: a recovery of nothing.
            _ => OfficeDispute::Vacancy {
                source: AuthorityRef::Genesis,
                exits: [w.a_line()].into(),
            },
        };
        let target = match (twist, round) {
            (1, _) => KEEPER.into(),
            (2, _) => w.anyone(),
            (_, 1) => "rosa".into(),
            _ => w.a_computer(),
        };
        // A person let in whom the proposal's snapshot leaves out.
        if twist == 3 {
            let by = w.another(KEEPER);
            w.let_in(&by);
        }
        if twist == 4 {
            let gone = people.keys().next().cloned();
            people.remove(&gone.unwrap());
        }
        let departed = match (twist, left) {
            (5, _) => [w.a_line()].into(),
            (_, Some(exit)) if w.rng.chance(70) => [exit].into(),
            _ => BTreeSet::new(),
        };
        let choice = RecoveryChoice {
            dispute,
            target: target.clone(),
            departed,
            snapshot: w.snapshot(&people),
        };
        let proposal = w.write(
            &target,
            Act::Change(AuthorityChange::RecoveryProposal { choice }),
        );
        let mut votes = BTreeMap::new();
        let voters: Vec<Key> = w.keys.clone();
        for voter in voters {
            if votes.contains_key(&voter.first) || (voter.first == KEEPER && twist != 6) {
                continue;
            }
            let named = match twist {
                7 => w.a_line(),
                _ => proposal,
            };
            let vote = AuthorityChange::RecoveryVote { proposal: named };
            let vote = w.write(&voter.key, Act::Change(vote));
            votes.insert(voter.first, vote);
        }
        if twist == 8 {
            let lost = votes.keys().next().cloned();
            votes.remove(&lost.unwrap());
        }
        if twist == 9 {
            let by = w.another(KEEPER);
            w.let_in(&by);
        }
        proposed.push((target, proposal, votes));
    }
    // Each commit restates what stood before any of them.
    let (_, people) = w.read();
    let snapshot = w.snapshot(&people);
    for (target, proposal, votes) in proposed {
        let snapshot = match twist {
            10 => w.snapshot(&people),
            _ => snapshot.clone(),
        };
        let commit = AuthorityChange::RecoveryCommit {
            proposal,
            votes,
            snapshot,
        };
        w.write(&target, Act::Change(commit));
        w.holder = target;
    }
    // What the recovered office goes on to do.
    let holder = w.holder.clone();
    match w.rng.below(4) {
        0 => drop(w.write(&holder, Act::Meets)),
        1 => {
            let target = w.another(&holder);
            w.remove(&holder, &target);
        }
        2 => drop(w.let_in(&holder)),
        _ => {}
    }
}

impl World {
    /// Damage: what a copy can hold of a history nobody wrote this way.
    fn damage(&mut self, spared: Spared) {
        for _ in 0..1 + self.rng.below(3) {
            let id = self.a_line();
            let other = self.a_line();
            let key = self.anyone();
            let fresh = self.id();
            let kind = self.rng.below(13);
            let Some(line) = self.held.get_mut(&id) else {
                continue;
            };
            let admit = matches!(line.act, Act::Admit { .. });
            match kind {
                5 | 6 | 9 if spared == Spared::NamingLaterLines => {}
                8 if admit && spared == Spared::AdmitsTwice => {}
                // A line lost, or held only in copies that fail to verify.
                0 | 1 => {
                    self.held.remove(&id);
                    if kind == 1 {
                        self.forged.insert(id);
                    }
                }
                2 => line.readable = false,
                3 => line.delegated = true,
                // A fork: the line beside the one it followed.
                4 => {
                    let before = line.prev;
                    let earlier = before.and_then(|p| self.held.get(&p)).map(|l| l.prev);
                    if let Some(prev) = earlier {
                        self.held.get_mut(&id).unwrap().prev = prev;
                    }
                }
                // A chain crossed onto another line, or looped onto itself.
                5 => line.prev = Some(other),
                6 => {
                    let mut at = line.prev;
                    let mut first = id;
                    let mut seen = BTreeSet::from([id]);
                    while let Some(prev) = at.filter(|p| seen.insert(*p)) {
                        first = prev;
                        at = self.held.get(&prev).and_then(|l| l.prev);
                    }
                    if let Some(line) = self.held.get_mut(&first) {
                        line.prev = Some(id);
                    }
                }
                // A line standing as another key: an Invite or an Admit as
                // one the roots name.
                7 => {
                    let root = self.roots.keys().nth(fresh as usize % self.roots.len());
                    line.stands_as = match line.act {
                        Act::Invite { .. } | Act::Admit { .. } => root.unwrap().clone(),
                        _ => key,
                    };
                }
                // The same line under a second id, a binding's device turned.
                8 => {
                    let mut twin = line.clone();
                    if let Act::Admit {
                        redemption: Some(r),
                        ..
                    } = &mut twin.act
                    {
                        r.device = !r.device;
                    }
                    self.held.insert(fresh, twin);
                }
                9 => match &mut line.act {
                    Act::Admit {
                        redemption: Some(r),
                        ..
                    } => r.invite = other,
                    Act::Remove { key: named, .. } | Act::HandOn { key: named } => *named = key,
                    Act::Accept { hand_on } => *hand_on = other,
                    Act::Correct { corrects, .. } => *corrects = other,
                    _ => line.prev = None,
                },
                10 => match &mut line.act {
                    Act::Invite { until, .. } => *until = line.at,
                    Act::Admit { sound, .. } => *sound = false,
                    Act::Fill { consent, .. } => *consent = false,
                    _ => line.at += 9_000,
                },
                11 => drop(self.forged.insert(fresh)),
                _ => {
                    if let Act::Admit {
                        redemption: Some(r),
                        ..
                    } = &mut line.act
                    {
                        r.consent = false;
                    }
                }
            }
        }
    }
}

/// Damage a family's histories are spared: its own lines already say as much.
#[derive(Clone, Copy, PartialEq)]
enum Spared {
    Nothing,
    /// A line that names one written after it, which a recovery's snapshot
    /// would then hold.
    NamingLaterLines,
    /// An Admit under a second id, where keys already admit each other.
    AdmitsTwice,
}

/// How often each outcome came up, over every history.
type Tally = BTreeMap<String, usize>;

fn outcome<T>(of: &Result<T, SourceFailure<u32>>) -> String {
    match of {
        Ok(_) => "established".into(),
        Err(SourceFailure::Refused { why }) => format!("refused, {why:?}"),
        Err(SourceFailure::Missing { .. }) => "missing".into(),
        Err(SourceFailure::Frozen { .. }) => "frozen".into(),
        Err(SourceFailure::MissingApprovals { .. }) => "missing approvals".into(),
    }
}

fn office_outcome(office: &SourceOffice<u32>) -> &'static str {
    match office {
        SourceOffice::Held { .. } => "held",
        SourceOffice::Missing { .. } => "missing",
        SourceOffice::Vacant { .. } => "vacant",
        SourceOffice::Pending { .. } => "pending",
        SourceOffice::Frozen { conflict, .. } => match conflict {
            OfficeConflict::Claims { .. } => "frozen, claims",
            OfficeConflict::Dependency { .. } => "frozen, dependency",
            OfficeConflict::Recoveries { .. } => "frozen, recoveries",
        },
    }
}

/// How much of a history is asked: all of it, or its fold alone.
#[derive(Clone, Copy, PartialEq)]
enum Asked {
    Everything,
    TheFold,
}

/// Every answer the interpreter gives of one history, as text.
fn answers(world: &World, asked: Asked, tally: &mut Tally) -> String {
    let (roots, evidence) = (world.genesis(), world.evidence());
    let mut count = |what: &str, outcome: &str, times: usize| {
        *tally.entry(format!("{what}: {outcome}")).or_default() += times;
    };
    let mut out = String::new();
    let mut say = |what: &str, answer: &dyn Debug| writeln!(out, "{what} {answer:?}").unwrap();
    let whole = Community::new(&roots, &evidence);
    let facts = whole.facts();
    say("office", facts.office());
    say("bound", facts.bound());
    say("standing", facts.standing());
    say("out", facts.out());
    say("cuts", facts.cuts());
    say("retracted", facts.retracted());
    say("verdicts", facts.verdicts());
    say("stops", facts.stops());
    say("setting", &facts.setting());
    count("office", office_outcome(facts.office()), 1);
    for (id, verdict) in facts.verdicts() {
        count("verdict", &outcome(verdict), 1);
        let kind = format!("{:?}", evidence.held[id].act);
        let kind = kind.strip_prefix("Change(").unwrap_or(&kind);
        let kind = kind.split([' ', '(', '{']).next().unwrap();
        let counts = if verdict.is_ok() {
            "counts"
        } else {
            "does not"
        };
        count(kind, counts, 1);
    }
    if !matches!(
        facts.office(),
        SourceOffice::Held {
            source: AuthorityRef::Genesis,
            ..
        }
    ) && matches!(facts.office(), SourceOffice::Held { .. })
    {
        count("office", "held, handed on or recovered", 1);
    }
    for (_, own) in facts.out().values() {
        count("out", if *own { "by their own" } else { "cut" }, 1);
    }
    count("fold", "keys bound", facts.bound().len());
    count("fold", "keys standing", facts.standing().len());
    count("fold", "cuts held whole", facts.cuts().len());
    count("fold", "bindings retracted", facts.retracted().len());
    count("fold", "visits stopped", facts.stops().len());
    count("fold", "settings standing", facts.setting().iter().len());
    if asked == Asked::TheFold {
        return out;
    }
    say("members after", &whole.members());
    // A second interpreter, asked one answer at a time, newest id first.
    let apart = Community::new(&roots, &evidence);
    let admits: Vec<(u32, String)> = (evidence.held.iter().rev())
        .filter_map(|(id, line)| match &line.act {
            Act::Admit { key, .. } => Some((*id, key.clone())),
            _ => None,
        })
        .collect();
    let mut ask = |key: &str, source: AuthorityRef<u32>| {
        let binding = apart.identity(key, &source);
        count("binding", &outcome(&binding), 1);
        say("binding", &(key, source, binding));
    };
    for (i, (id, key)) in admits.iter().enumerate() {
        ask(key, AuthorityRef::Act(*id));
        // Another key's Admit, and the roots, asked for this key.
        ask(&admits[(i + 1) % admits.len()].1, AuthorityRef::Act(*id));
        ask(key, AuthorityRef::Genesis);
    }
    ask(KEEPER, AuthorityRef::Genesis);
    ask(KEEPER, AuthorityRef::Act(0));
    ask("nobody", AuthorityRef::Act(0));
    for id in (evidence.held.keys().rev())
        .chain(&evidence.forged)
        .chain([&0])
    {
        say("verdict", &(id, apart.assess(id)));
    }
    say("members", &apart.members());
    say("office", &apart.office());
    // A third, asked who stands before anything else.
    let third = Community::new(&roots, &evidence);
    say("members first", &third.members());
    out
}

/// FNV-1a, 64 bits.
fn digest(of: &str, mut hash: u64) -> u64 {
    for byte in of.bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3);
    }
    hash
}

use Asked::{Everything, TheFold};
use Spared::{AdmitsTwice, NamingLaterLines, Nothing};

type Family = (&'static str, fn(&mut World), u64, Asked, Spared, u64);

/// Each family of histories: how many, how much is asked of each, and the
/// digest of their answers.
const FAMILIES: &[Family] = &[
    (
        "one inviter",
        one_inviter,
        400,
        Everything,
        Nothing,
        0x6419_AF31_D714_A839,
    ),
    (
        "inviters spread",
        inviters_spread,
        400,
        Everything,
        Nothing,
        0x653C_6620_180A_DDC8,
    ),
    (
        "invited by the invited",
        invited_by_the_invited,
        300,
        Everything,
        Nothing,
        0x6100_4F56_F41A_3A58,
    ),
    (
        "a long line",
        a_long_line,
        12,
        TheFold,
        Nothing,
        0x0AE2_7E3B_32A5_16E0,
    ),
    (
        "long runs",
        long_runs,
        200,
        Everything,
        Nothing,
        0xED4C_06CA_FA2A_230E,
    ),
    (
        "linked devices",
        linked_devices,
        400,
        Everything,
        Nothing,
        0x1599_42BC_8C37_4FA6,
    ),
    (
        "removes",
        removes,
        500,
        Everything,
        Nothing,
        0x2825_FC76_11BF_0DC5,
    ),
    (
        "bindings in conflict",
        bindings_in_conflict,
        600,
        Everything,
        AdmitsTwice,
        0xDC90_7BF3_E6FD_0440,
    ),
    (
        "invitations",
        invitations,
        500,
        Everything,
        Nothing,
        0x6D02_1E2D_1C96_725C,
    ),
    (
        "office",
        office,
        500,
        Everything,
        Nothing,
        0x8960_05AB_71CB_5DDB,
    ),
    (
        "guests",
        guests,
        400,
        Everything,
        Nothing,
        0x71C0_E654_B784_BB0D,
    ),
    (
        "recoveries",
        recoveries,
        600,
        Everything,
        NamingLaterLines,
        0x4397_57D1_FDE0_E4F9,
    ),
];

/// What the families must reach between them: each kind of line counting
/// and not, each answer a binding and a statement can get (every refusal but
/// `Root`, which only the roots themselves are refused by), each state of
/// the office, and a key out by each kind of Remove.
const REACHED: &[&str] = &[
    "Accept: counts",
    "Accept: does not",
    "Admit: counts",
    "Admit: does not",
    "Correct: counts",
    "Correct: does not",
    "Data: counts",
    "Data: does not",
    "Fill: counts",
    "Fill: does not",
    "HandOn: counts",
    "HandOn: does not",
    "Invite: counts",
    "Invite: does not",
    "Meets: counts",
    "Meets: does not",
    "Other: counts",
    "Other: does not",
    "RecoveryCommit: counts",
    "RecoveryCommit: does not",
    "RecoveryProposal: counts",
    "RecoveryProposal: does not",
    "RecoveryVote: counts",
    "RecoveryVote: does not",
    "Remove: counts",
    "Remove: does not",
    "Slots: counts",
    "Slots: does not",
    "binding: established",
    "binding: frozen",
    "binding: missing",
    "binding: refused, BareAdmit",
    "binding: refused, Binding",
    "binding: refused, Consent",
    "binding: refused, Cycle",
    "binding: refused, Expired",
    "binding: refused, Invitation",
    "binding: refused, Rebound",
    "binding: refused, Signature",
    "binding: refused, Use",
    "binding: refused, Version",
    "office: frozen, claims",
    "office: frozen, dependency",
    "office: frozen, recoveries",
    "office: held",
    "office: held, handed on or recovered",
    "office: missing",
    "office: pending",
    "office: vacant",
    "out: by their own",
    "out: cut",
    "verdict: established",
    "verdict: frozen",
    "verdict: missing",
    "verdict: missing approvals",
    "verdict: refused, BareAdmit",
    "verdict: refused, Binding",
    "verdict: refused, Closure",
    "verdict: refused, Computer",
    "verdict: refused, Consent",
    "verdict: refused, Correction",
    "verdict: refused, Cycle",
    "verdict: refused, Expired",
    "verdict: refused, Full",
    "verdict: refused, Guest",
    "verdict: refused, Invitation",
    "verdict: refused, Office",
    "verdict: refused, Rebound",
    "verdict: refused, Recovery",
    "verdict: refused, Signature",
    "verdict: refused, Snapshot",
    "verdict: refused, Stale",
    "verdict: refused, Use",
    "verdict: refused, Version",
];

fn family(index: usize, tally: &mut Tally) -> u64 {
    let (_, write, histories, asked, spared, _) = FAMILIES[index];
    let mut hash = 0xCBF2_9CE4_8422_2325;
    for seed in 0..histories {
        let mut world = World::new(seed * 1_000 + index as u64);
        write(&mut world);
        // Two in five as written; the rest damaged.
        if seed % 5 >= 2 {
            world.damage(spared);
        }
        hash = digest(&answers(&world, asked, tally), hash);
    }
    hash
}

/// Plants, each turning a digest: a redemption counted though a newer
/// Invite had closed its own; a line counted as before another on a fork's
/// other branch; a binding found inside a proof kept for a key whose
/// binding rests on itself, whether by an Admit of it, by the key that
/// Admit stands as, or by the key the redeemed Invite stands as.
#[test]
fn every_answer_of_every_generated_history_is_as_recorded() {
    let mut tally = Tally::new();
    let found: Vec<u64> = (0..FAMILIES.len())
        .map(|index| family(index, &mut tally))
        .collect();
    for ((name, _, histories, ..), digest) in FAMILIES.iter().zip(&found) {
        println!("{name}: {histories} histories, digest {digest:#018x}");
    }
    for (outcome, times) in &tally {
        println!("{times:>8}  {outcome}");
    }
    for ((name, .., recorded), digest) in FAMILIES.iter().zip(&found) {
        assert_eq!(digest, recorded, "an answer turned in: {name}");
    }
    for outcome in REACHED {
        assert!(tally.contains_key(*outcome), "never reached: {outcome}");
    }
}

impl World {
    /// Lines written after a history: mostly an app's statements and acts
    /// naming nothing, at their authors' tips, from keys bound, cut, out or
    /// never bound; among them what must fold whole: a line beside its
    /// author's newest, one naming held lines, a correction, a Remove, one
    /// signed on another's behalf or standing as another key, one unread.
    /// Plain: only statements and acts naming nothing, by keys the history
    /// binds, at their tips.
    fn late(&mut self, plain: bool) {
        let mut stranger = None;
        let lines = 8 + self.rng.below(10);
        for _ in 0..lines {
            if plain {
                let by = self.anyone();
                self.write(
                    &by,
                    Act::Data {
                        part: "notes".into(),
                    },
                );
                continue;
            }
            let by = match self.rng.below(12) {
                0 => stranger.get_or_insert_with(|| self.name("s")).clone(),
                _ => self.anyone(),
            };
            let part = ["notes", "money"][self.rng.below(2)].into();
            let act = match self.rng.below(20) {
                0 => {
                    let corrects = self.a_line();
                    Act::Correct {
                        corrects,
                        replacement: None,
                    }
                }
                1 => Act::Other {
                    through: self.some_lines(2),
                },
                2 => {
                    let key = self.anyone();
                    self.remove(&by, &key);
                    continue;
                }
                3..=6 => Act::Other {
                    through: Vec::new(),
                },
                _ => Act::Data { part },
            };
            let id = match self.rng.below(16) {
                // Beside the author's newest: a fork.
                0 => {
                    let tip = self.tips.get(&by).copied();
                    let before = tip.and_then(|t| self.held.get(&t)).and_then(|l| l.prev);
                    self.put(&by, before, act)
                }
                _ => self.write(&by, act),
            };
            let line = self.held.get_mut(&id).unwrap();
            match self.rng.below(24) {
                0 => line.delegated = true,
                1 => line.readable = false,
                2 => line.stands_as = KEEPER.into(),
                _ => {}
            }
        }
    }
}

/// Facts kept, then extended by each line [`Facts::extend`] takes, equal a
/// fold of the held set with it, over every family's histories, as written
/// and damaged, with lines delivered in the order written or any other: a
/// child before its parent, a fork, a Remove before or after the lines it
/// takes. A line refused is folded whole. Of an undamaged history's plain
/// lines delivered as written, statements by keys it binds, nine in ten
/// extend.
/// Plants: a line beside its author's newest taken (no tip check); a
/// correction taken as inert; a line taken though a held line names it.
#[test]
fn facts_extended_by_a_line_are_the_facts_of_the_held_set_with_it() {
    let (mut extended, mut whole) = (0usize, BTreeMap::<Whole, usize>::new());
    let mut refused = 0usize;
    let (mut plains, mut plain_extended) = (0usize, 0usize);
    for (index, (_, write, histories, _, spared, _)) in FAMILIES.iter().enumerate() {
        for seed in 0..(*histories).min(60) {
            let mut world = World::new(seed * 1_000 + index as u64 + 7);
            write(&mut world);
            let damaged = seed % 5 >= 2;
            let (as_written, plain) = (seed % 3 != 1, seed % 3 == 0 && !damaged);
            if damaged {
                world.damage(*spared);
            }
            let before: BTreeSet<u32> = world.held.keys().copied().collect();
            let mut order = Vec::new();
            let mut written = world.clone_held();
            world.late(plain);
            for id in world.held.keys() {
                if !before.contains(id) {
                    order.push(*id);
                }
            }
            // Ids fall in no order of writing; the order written is by time.
            order.sort_by_key(|id| (world.held[id].at, *id));
            if !as_written {
                for i in (1..order.len()).rev() {
                    order.swap(i, world.rng.below(i + 1));
                }
            }
            let roots = world.genesis();
            let mut evidence = Evidence {
                held: std::mem::take(&mut written),
                forged: world.forged.clone(),
            };
            let mut facts = Community::new(&roots, &evidence).facts();
            for id in order {
                let line = world.held[&id].clone();
                let kind = match &line.act {
                    Act::Data { .. } => true,
                    Act::Other { through } => through.is_empty(),
                    _ => false,
                };
                let inert = kind && !line.delegated && line.stands_as == line.author;
                evidence.held.insert(id, line.clone());
                let folded = Community::new(&roots, &evidence).facts();
                let tried = facts.extend(&id, &line);
                if plain && inert {
                    plains += 1;
                    plain_extended += usize::from(tried.is_ok());
                }
                match tried {
                    Ok(()) => {
                        extended += 1;
                        refused += usize::from(facts.verdicts()[&id].is_err());
                        assert_eq!(
                            facts, folded,
                            "family {index}, seed {seed}: line {id} extended"
                        );
                    }
                    Err(why) => {
                        *whole.entry(why).or_default() += 1;
                        facts = folded;
                    }
                }
            }
        }
    }
    println!(
        "{extended} extended, {refused} of them refused, {plain_extended} of {plains} plain; whole: {whole:?}"
    );
    assert!(refused > 0, "no line extended as one that does not count");
    let enough = plain_extended * 10 >= plains * 9;
    assert!(enough, "{plain_extended} of {plains} plain lines extended");
    for why in [
        Whole::Held,
        Whole::Named,
        Whole::Granted,
        Whole::Kind,
        Whole::Tip,
        Whole::Unbound,
    ] {
        if why != Whole::Held {
            assert!(whole.contains_key(&why), "never folded whole as {why:?}");
        }
    }
}

impl World {
    /// The lines held now, apart from what is written next.
    fn clone_held(&self) -> BTreeMap<u32, Statement<V>> {
        self.held.clone()
    }
}
