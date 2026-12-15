//! A house, its canon record and a lend, wired as a door wires them: the
//! record read by canon's institution reader through `eudoxia::canon::values`,
//! each value parsed with the community's own shape, the lender's offer
//! narrowed, and the community's own checks asked of the result. A rule
//! proposed with a value names it by its pin, as the House rules page writes
//! it: an assert's `source`, a supersession's `rationale`.
//!
//! Every act is written as a line of JSON and read back before it counts, so
//! a story's record is what a reader would load. A signed house binds a key
//! for every person and agent first, and signs each act with OpenSSH's
//! SSHSIG in canon's namespace, so a forged name is caught the way canon
//! catches it, not by this harness.
#![allow(dead_code)]
use canon_core::{Act, ActId, ActKind, Effect, Governs, Pull, Ratify, Scope};
use canon_institution::Arrangements;
use ed25519_dalek::{Signer, SigningKey};
use eudoxia::canon::{CanonError, Unheld, Values, pin, values};
use eudoxia_community::lend::house::{LEND_TERMS, Narrowed, Offer, Terms, narrow};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha512};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::num::{NonZeroU16, NonZeroU32};

pub const HOUR: i64 = 3_600;
pub const DAY: i64 = 24 * HOUR;
/// When the house's starting agreement takes effect.
pub const START: i64 = 1_800_000_000;

pub const MIRA: &str = "human:Mira";
pub const SAM: &str = "human:Sam";
/// A member with no seat: she uses the house's things, and has no say on its rules.
pub const KIM: &str = "human:Kim";
/// Mira's assistant: it drafts rules for the house, and holds no seat.
pub const HELPER: &str = "agent:Helper";
/// An agent the house never asked for, able to append to the record.
pub const ROGUE: &str = "agent:Rogue";
pub const EVERYONE: [&str; 5] = [MIRA, SAM, KIM, HELPER, ROGUE];
/// The seats: both must agree to any change of the house's rules.
pub const SEATS: [&str; 2] = [MIRA, SAM];

pub fn house_scope() -> Scope {
    Scope::new("house").unwrap()
}

/// What the lender of the house's film server offers it.
pub fn offer() -> Offer {
    Offer {
        limit: NonZeroU16::new(5),
        longest: None,
        guests: true,
        guest_slots: 4,
        members: None,
        operations: vec![],
        no_amount: Default::default(),
    }
}

/// Why a door read no setting: it opens nothing on such a reading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Closed {
    Canon(CanonError),
}

/// What a door reads for one lend at one time.
#[derive(Debug, Clone)]
pub struct Read {
    pub values: Values,
    pub terms: Vec<Terms>,
    /// Values in force the community's shape refused, with why: recorded, not enforced.
    pub unreadable: Vec<(String, String)>,
    pub narrowed: Narrowed,
}
impl Read {
    pub fn offer(&self) -> &Offer {
        &self.narrowed.offer
    }
    pub fn recorded(&self, annotation: &str) -> Option<Unheld> {
        self.values
            .recorded
            .iter()
            .find(|(a, _)| a == annotation)
            .map(|(_, why)| *why)
    }
}

pub struct House {
    pub acts: RefCell<Vec<Act>>,
    pub clock: Cell<i64>,
    pub keys: BTreeMap<&'static str, SigningKey>,
    pub arrangements: Arrangements,
}

fn grant(holder: &str) -> Act {
    let kind = ActKind::Grant {
        holder: holder.into(),
        scope: house_scope(),
        horizon: None,
        rationale: "a seat".into(),
    };
    Act::new(kind, START, MIRA)
}

impl House {
    /// Mira and Sam hold the house's two seats, and both must agree to a change of its rules. Names are unsigned.
    pub fn new() -> Self {
        Self::with(
            Ratify::Joint {
                holders: SEATS.iter().map(|s| s.to_string()).collect(),
            },
            false,
        )
    }
    /// The same house, every person and agent with a bound key, every act signed.
    pub fn signed() -> Self {
        Self::with(
            Ratify::Joint {
                holders: SEATS.iter().map(|s| s.to_string()).collect(),
            },
            true,
        )
    }
    pub fn with(rule: Ratify, signed: bool) -> Self {
        let keys: BTreeMap<_, _> = EVERYONE
            .iter()
            .enumerate()
            .filter(|_| signed)
            .map(|(i, who)| (*who, SigningKey::from_bytes(&[i as u8 + 1; 32])))
            .collect();
        let text = "Both seats must agree to a change of the house's rules.".into();
        let ratify = ActKind::Ratification {
            text,
            rule,
            scope: Some(house_scope()),
            governs: Some(Governs::All),
            personal: None,
        };
        let founding = vec![grant(MIRA), grant(SAM), Act::new(ratify, START, MIRA)];
        let effects = founding
            .iter()
            .map(|a| Effect {
                source: a.id.clone(),
                effective_at: START,
            })
            .collect();
        let house = Self {
            acts: RefCell::new(Vec::new()),
            clock: Cell::new(START),
            keys,
            arrangements: Arrangements {
                boundary: START,
                effects,
                pending: vec![],
            },
        };
        // Each key binds its own name, signed by itself, before anything else it signs.
        for (who, key) in &house.keys {
            let line = public_line(key);
            house.put(
                Act::new(
                    ActKind::Key {
                        keys: vec![line],
                        prior: vec![],
                    },
                    START - 1,
                    *who,
                ),
                true,
            );
        }
        for act in founding {
            house.put(act, true);
        }
        house
    }

    /// The next hour: each act a story writes happens after the one before it.
    pub fn tick(&self) -> i64 {
        self.clock.set(self.clock.get() + HOUR);
        self.clock.get()
    }
    pub fn now(&self) -> i64 {
        self.clock.get()
    }

    /// Append `act`, signed by its actor's own key when `honest` and the house is signed.
    pub fn put(&self, mut act: Act, honest: bool) -> String {
        if let Some(key) = self.keys.get(act.actor.as_str()).filter(|_| honest) {
            let message = canon_core::sign::prepare(&mut act, &self.acts.borrow());
            act.sig = Some(sshsig(key, message.as_bytes()));
        }
        // Written as a line and read back, as a reader loads it.
        let line = serde_json::to_string(&act).unwrap();
        let act: Act = serde_json::from_str(&line).unwrap();
        let id = act.id.to_string();
        self.acts.borrow_mut().push(act);
        id
    }
    pub fn act(&self, by: &str, kind: ActKind) -> String {
        let at = self.tick();
        self.put(Act::new(kind, at, by), true)
    }

    /// `by` proposes a rule in the house's scope, with `value` written beside it at the same moment.
    pub fn propose(&self, by: &str, text: &str, value: Value) -> String {
        let at = self.tick();
        let id = self.put(
            Act::new(
                ActKind::Assert {
                    text: text.into(),
                    from: None,
                    source: Some(pinned(&value)),
                },
                at,
                by,
            ),
            true,
        );
        self.put(Act::new(scoped(&id), at, by), true);
        self.put(Act::new(annotation(&id, value), at, by), true);
        id
    }
    /// A rule proposed with no value beside it: words only.
    pub fn propose_words(&self, by: &str, text: &str) -> String {
        let at = self.tick();
        let id = self.put(
            Act::new(
                ActKind::Assert {
                    text: text.into(),
                    from: None,
                    source: None,
                },
                at,
                by,
            ),
            true,
        );
        self.put(Act::new(scoped(&id), at, by), true);
        id
    }
    /// `by` proposes that `old` give way to a new rule, with its own value.
    pub fn supersede(&self, by: &str, old: &str, text: &str, value: Value) -> String {
        let at = self.tick();
        let kind = ActKind::Supersede {
            text: text.into(),
            old: vec![ActId::from_raw(old)],
            rationale: pinned(&value),
        };
        let id = self.put(Act::new(kind, at, by), true);
        self.put(Act::new(scoped(&id), at, by), true);
        self.put(Act::new(annotation(&id, value), at, by), true);
        id
    }
    /// `by` writes a value about `about` now, at a moment of its own.
    pub fn annotate(&self, by: &str, about: &str, value: Value) -> String {
        let at = self.tick();
        self.put(Act::new(annotation(about, value), at, by), true)
    }
    /// `by` writes a value about `about`, dated `at`, which nobody checks but the reader.
    pub fn annotate_at(&self, by: &str, about: &str, value: Value, at: i64) -> String {
        self.put(Act::new(annotation(about, value), at, by), true)
    }
    pub fn yes(&self, by: &str, about: &str) -> String {
        self.act(by, position(about, Pull::Toward))
    }
    pub fn no(&self, by: &str, about: &str) -> String {
        self.act(by, position(about, Pull::Against))
    }
    /// Both seats agree to `about`.
    pub fn adopt(&self, about: &str) {
        for seat in SEATS {
            self.yes(seat, about);
        }
    }
    pub fn retract(&self, by: &str, target: &str) -> String {
        self.act(
            by,
            ActKind::Retract {
                target: ActId::from_raw(target),
                rationale: "remove it".into(),
            },
        )
    }
    /// `by` writes an act under `as_name`, unsigned: in a signed house, a forgery.
    pub fn forge(&self, as_name: &str, kind: ActKind) -> String {
        let at = self.tick();
        self.put(Act::new(kind, at, as_name), false)
    }

    /// What a door reads of `lend` at `at`.
    pub fn read_at(&self, at: i64, lend: &str) -> Result<Read, Closed> {
        let values = values(&self.acts.borrow(), &self.arrangements, at, LEND_TERMS)
            .map_err(Closed::Canon)?;
        let (mut terms, mut unreadable) = (Vec::new(), Vec::new());
        for v in &values.in_force {
            match serde_json::from_value::<Terms>(Value::Object(v.body.clone())) {
                Ok(t) => terms.push(t),
                Err(e) => unreadable.push((v.annotation.clone(), e.to_string())),
            }
        }
        let narrowed = narrow(&offer(), lend, None, &terms);
        Ok(Read {
            values,
            terms,
            unreadable,
            narrowed,
        })
    }
    /// What a door reads of the film server now.
    pub fn read(&self) -> Read {
        self.read_at(self.now(), "films").expect("a reading")
    }
}

/// The pin a commitment carries for `value`, as the House rules page writes it.
pub fn pinned(value: &Value) -> String {
    pin(LEND_TERMS, value.as_object().expect("a value is an object"))
}
pub fn scoped(commitment: &str) -> ActKind {
    ActKind::Scoped {
        commitment: ActId::from_raw(commitment),
        scope: house_scope(),
    }
}
pub fn position(about: &str, pull: Pull) -> ActKind {
    ActKind::Position {
        about: about.into(),
        citing: None,
        pull,
        because: "my view".into(),
    }
}
pub fn annotation(about: &str, value: Value) -> ActKind {
    let mut body = match value {
        Value::Object(m) => m,
        _ => Map::new(),
    };
    body.insert("about".into(), json!(about));
    ActKind::Annotation {
        kind: LEND_TERMS.into(),
        body,
    }
}

// ── OpenSSH's SSHSIG, in canon's namespace (canon-core sign.rs, `check`) ──

fn put_string(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
    out.extend_from_slice(bytes);
}
fn key_blob(key: &SigningKey) -> Vec<u8> {
    let mut blob = Vec::new();
    put_string(&mut blob, b"ssh-ed25519");
    put_string(&mut blob, key.verifying_key().as_bytes());
    blob
}
pub fn public_line(key: &SigningKey) -> String {
    format!(
        "ssh-ed25519 {}",
        canon_core::sign::base64_encode(&key_blob(key))
    )
}
pub fn sshsig(key: &SigningKey, message: &[u8]) -> String {
    let mut signed = b"SSHSIG".to_vec();
    for field in [
        b"canon".as_slice(),
        b"",
        b"sha512",
        &Sha512::digest(message),
    ] {
        put_string(&mut signed, field);
    }
    let mut inner = Vec::new();
    put_string(&mut inner, b"ssh-ed25519");
    put_string(&mut inner, &key.sign(&signed).to_bytes());
    let mut blob = b"SSHSIG".to_vec();
    blob.extend_from_slice(&1u32.to_be_bytes());
    for field in [key_blob(key).as_slice(), b"canon", b"", b"sha512", &inner] {
        put_string(&mut blob, field);
    }
    canon_core::sign::base64_encode(&blob)
}

// ── how the stories measure an offer ──

/// Whether `after` allows anything `before` did not, field by field.
pub fn looser(after: &Offer, before: &Offer) -> Vec<&'static str> {
    let mut found = Vec::new();
    let more = |a: Option<u32>, b: Option<u32>| match (a, b) {
        (None, Some(_)) => true,
        (Some(a), Some(b)) => a > b,
        _ => false,
    };
    if more(
        after.limit.map(|l| l.get().into()),
        before.limit.map(|l| l.get().into()),
    ) {
        found.push("at once");
    }
    if more(
        after.longest.map(NonZeroU32::get),
        before.longest.map(NonZeroU32::get),
    ) {
        found.push("longest");
    }
    if after.guests && !before.guests {
        found.push("guests");
    }
    if after.guest_slots > before.guest_slots {
        found.push("guest slots");
    }
    let widened = match (&after.members, &before.members) {
        (None, Some(_)) => true,
        (Some(a), Some(b)) => !a.is_subset(b),
        _ => false,
    };
    if widened {
        found.push("members");
    }
    found
}
pub fn members(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|n| n.to_string()).collect()
}
