//! Canon owns institutional interpretation and canonical source pins. Profiles
//! bind its admitted standing to operational scopes and installed native carriers.
use crate::*;
use alloc::{
    collections::{BTreeMap, BTreeSet},
    string::{String, ToString},
    vec::Vec,
};
use canon_core::{Act, Log};
use canon_institution::Arrangements;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Binding {
    pub owner: Owner,
    pub scope: canon_core::Scope,
    pub authority: Scope,
    pub carriers: BTreeSet<Id>,
    pub obligations: BTreeSet<Obligation>,
}
/// Explicit authenticated mapping, never a display-name lookup.
#[derive(Clone, Debug, Serialize)]
pub struct Identity {
    pub actor: String,
    pub key: Principal,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CanonError {
    Interpretation(String),
    Identity(String),
    Source(String),
    Ambiguous(String),
    /// A rule in force names its value by [`pin`], and the record read holds no such value: what the rule set
    /// cannot be known, so nothing is read rather than read as if it set nothing.
    Missing(String),
    Structure(Invalid),
}
impl core::fmt::Display for CanonError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "canon authority basis: {self:?}")
    }
}
impl core::error::Error for CanonError {}

type Sources = BTreeMap<canon_core::ActId, (String, Option<String>)>;

/// The held acts, each well formed and one content per id, read by canon's own institution reader at `at`.
fn interpreted(
    acts: &[Act],
    arrangements: &Arrangements,
    at: i64,
) -> Result<(Sources, canon_institution::Institution), CanonError> {
    let sources = sourced(acts)?;
    let log = Log::from_acts(acts.to_vec());
    let institution =
        canon_institution::interpret(&log, arrangements, at).map_err(CanonError::Interpretation)?;
    Ok((sources, institution))
}

/// Each held act's canonical digest and signature, every act well formed and one content per id.
fn sourced(acts: &[Act]) -> Result<Sources, CanonError> {
    let mut sources = BTreeMap::new();
    for act in acts {
        if act.v > canon_core::act::FORMAT_VERSION
            || act.v < act.kind.min_version()
            || ((act.sig.is_some() || !act.refs.is_empty())
                && act.v < canon_core::act::SIGNED_VERSION)
            || Act::new(act.kind.clone(), act.ts_unix, act.actor.clone()).id != act.id
        {
            return Err(CanonError::Source(act.id.to_string()));
        }
        let value = (canon_core::sign::digest(act), act.sig.clone());
        if sources.get(&act.id).is_some_and(|old| *old != value) {
            return Err(CanonError::Ambiguous(act.id.to_string()));
        }
        sources.insert(act.id.clone(), value);
    }
    Ok(sources)
}

/// Supply the held original set, BEFORE any lossy short-ID Log construction.
/// Conflicting content/signature variants cannot be discarded into authority.
pub fn establish(
    acts: &[Act],
    arrangements: &Arrangements,
    at: i64,
    profile: Id,
    mut bindings: Vec<Binding>,
    identities: &[Identity],
    codecs: Vec<Codec>,
) -> Result<Basis, CanonError> {
    let (sources, institution) = interpreted(acts, arrangements, at)?;
    let mut identities = identities.to_vec();
    identities.sort_by(|a, b| a.actor.cmp(&b.actor));
    let mut keys = BTreeSet::new();
    for (index, identity) in identities.iter().enumerate() {
        if identity.actor.is_empty()
            || !keys.insert(identity.key)
            || identities
                .get(index + 1)
                .is_some_and(|n| n.actor == identity.actor)
        {
            return Err(CanonError::Identity(identity.actor.clone()));
        }
    }
    bindings.sort_by(|a, b| a.owner.cmp(&b.owner));
    let certificate = institution.to_json();
    let arrangements_id = certificate
        .get("arrangements_sha256")
        .and_then(|v| v.as_str())
        .ok_or_else(|| CanonError::Interpretation("missing canon arrangements identity".into()))?;
    let mut policies = Vec::new();
    let mut facts = BTreeSet::new();
    for binding in bindings {
        let source = SourceRef {
            namespace: profile.clone(),
            algorithm: Id::new("eudoxia-frame4-sha256").expect("constant"),
            digest: crate::model::fingerprint(
                b"canon-mapping/v1",
                &(arrangements_id, &binding, &identities),
            )
            .0
            .to_vec(),
        };
        facts.insert(source.clone());
        let mut issuers = BTreeSet::new();
        let mut requires = BTreeSet::new();
        for grant in institution
            .projection()
            .grants()
            .iter()
            .filter(|g| g.held_at(at) && g.scope.covers(&binding.scope))
        {
            let identity = identities
                .iter()
                .find(|i| i.actor == grant.actor)
                .ok_or_else(|| CanonError::Identity(grant.actor.clone()))?;
            issuers.insert(identity.key);
            let (pin, _) = sources
                .get(&grant.act)
                .ok_or_else(|| CanonError::Source(grant.act.to_string()))?;
            let reference = SourceRef {
                namespace: profile.clone(),
                algorithm: Id::new("canon-canonical-sha256-hex").expect("constant"),
                digest: pin.as_bytes().to_vec(),
            };
            facts.insert(reference.clone());
            requires.insert(reference);
        }
        policies.push(Policy {
            owner: binding.owner,
            source,
            scope: binding.authority,
            approval: ApprovalRule::Delegated(issuers),
            actor: None,
            effect: None,
            requires,
            admitters: BTreeSet::new(),
            carriers: binding.carriers,
            obligations: binding.obligations,
        });
    }
    let next = acts
        .iter()
        .map(|a| a.ts_unix)
        .chain(
            institution
                .projection()
                .grants()
                .iter()
                .filter_map(|g| g.horizon.and_then(|h| h.checked_add(1))),
        )
        .filter(|t| *t > at)
        .min();
    Basis::interpreted(
        profile,
        at,
        policies,
        facts
            .into_iter()
            .map(|source| Fact {
                source,
                state: FactState::Established,
            })
            .collect(),
        codecs,
        next.map_or(Recheck::OnSourceChange, Recheck::Before),
    )
    .map_err(CanonError::Structure)
}

/// A typed value a house wrote with one of its commitments, held while canon holds that commitment in force.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Valued {
    /// The commitment the value was written with.
    pub commitment: String,
    /// The annotation act that carries it, and canon's digest of that act.
    pub annotation: String,
    pub pin: String,
    pub body: serde_json::Map<String, serde_json::Value>,
}
/// Why an annotation of the asked kind holds no value now: recorded, not enforced.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Unheld {
    /// It names no commitment in the record.
    NotARule,
    /// Its commitment is a proposal not yet adopted, or retracted or superseded, at the time asked.
    NotInForce,
    /// Its commitment does not name it by [`pin`], so a yes to the commitment was not a yes to this value.
    Unpinned,
}

/// How a commitment names the one value of `kind` it carries: the SHA-256 of the value's body, its `about` aside,
/// as canonical JSON. The commitment's own content holds it (an assert's `source`), so its id, which every yes
/// names, fixes the value; nobody can add or swap one afterwards, whatever name or date they write.
pub fn pin(kind: &str, body: &serde_json::Map<String, serde_json::Value>) -> String {
    use sha2::{Digest, Sha256};
    let mut value = body.clone();
    value.remove("about");
    let bytes =
        serde_json::to_vec(&serde_json::Value::Object(value)).expect("a JSON map serializes");
    let digest: String = Sha256::digest(bytes)
        .iter()
        .map(|b| alloc::format!("{b:02x}"))
        .collect();
    alloc::format!("{kind}:sha256:{digest}")
}
/// The pin a commitment carries, in the field the House rules page writes it to: an assert's `source`, a
/// supersession's `rationale`. Only that field names the commitment's value; a pin quoted in its text names nothing.
fn pinned(c: &Act) -> Option<&str> {
    match &c.kind {
        canon_core::ActKind::Assert { source, .. } => source.as_deref(),
        canon_core::ActKind::Supersede { rationale, .. } => Some(rationale),
        _ => None,
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Values {
    pub in_force: Vec<Valued>,
    pub recorded: Vec<(String, Unheld)>,
    /// The record read: every counted act's id and content, in no order, with the arrangements it was read under.
    pub evidence: Fingerprint,
    /// The next time something in the record could change the answer.
    #[serde(skip)]
    pub recheck: Recheck,
}

/// The values of `kind` a house's record holds in force at `at`, as canon's institution reader reads the record. A
/// value is an annotation about a commitment whose own content names it by [`pin`], and holds while canon holds that
/// commitment active. An act canon's signature check does not count (`sign::verify`) is left out of
/// the reading, as canon's own projection leaves it out, so a forged act neither counts nor closes the reading.
pub fn values(
    acts: &[Act],
    arrangements: &Arrangements,
    at: i64,
    kind: &str,
) -> Result<Values, CanonError> {
    let counted = counted(acts);
    let (sources, institution) = interpreted(&counted, arrangements, at)?;
    read(
        acts,
        (&counted, sources),
        &institution,
        arrangements,
        (at, kind),
    )
}

/// The acts canon's signature check counts (`sign::verify`); a forged act is left out, as canon's own projection
/// leaves it out, so it neither counts nor closes the reading.
fn counted(acts: &[Act]) -> Vec<Act> {
    let unverified: BTreeSet<_> = canon_core::sign::verify(acts)
        .unverified
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    acts.iter()
        .filter(|a| !unverified.contains(&a.id))
        .cloned()
        .collect()
}

/// The values of `kind` canon's reading `institution` of the `counted` acts holds at `at`.
fn read(
    acts: &[Act],
    (counted, sources): (&[Act], Sources),
    institution: &canon_institution::Institution,
    arrangements: &Arrangements,
    (at, kind): (i64, &str),
) -> Result<Values, CanonError> {
    let projection = institution.projection();
    let (mut in_force, mut recorded) = (Vec::new(), Vec::new());
    for act in counted {
        let canon_core::ActKind::Annotation { kind: k, body } = &act.kind else {
            continue;
        };
        if k != kind {
            continue;
        }
        let about = body
            .get("about")
            .and_then(|v| v.as_str())
            .unwrap_or_default();
        let id = canon_core::ActId::from_raw(about);
        let commits = |c: &Act| {
            matches!(
                c.kind,
                canon_core::ActKind::Assert { .. } | canon_core::ActKind::Supersede { .. }
            )
        };
        let named = |c: &Act| pinned(c) == Some(pin(kind, body).as_str());
        let unheld = match projection.get(&id) {
            None if counted.iter().any(|c| c.id == id && commits(c)) => Some(Unheld::NotInForce),
            None => Some(Unheld::NotARule),
            Some(_) if !counted.iter().any(|c| c.id == id && named(c)) => Some(Unheld::Unpinned),
            Some(c) if !matches!(c.status(), canon_core::Status::Active) => {
                Some(Unheld::NotInForce)
            }
            Some(_) => None,
        };
        match unheld {
            Some(why) => recorded.push((act.id.to_string(), why)),
            None => in_force.push(Valued {
                commitment: about.to_string(),
                annotation: act.id.to_string(),
                pin: sources
                    .get(&act.id)
                    .map(|(d, _)| d.clone())
                    .unwrap_or_default(),
                body: body.clone(),
            }),
        }
    }
    // A pin in a rule in force with no value of it held: the rule set something this record does not say.
    let prefix = alloc::format!("{kind}:sha256:");
    for c in counted {
        let held = |p: &str| {
            (in_force.iter()).any(|v| v.commitment == c.id.as_str() && pin(kind, &v.body) == p)
        };
        let missing = pinned(c)
            .filter(|p| p.len() == prefix.len() + 64 && p.starts_with(&prefix))
            .filter(|p| {
                (p[prefix.len()..].bytes())
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            })
            .is_some_and(|p| !held(p));
        if missing
            && projection
                .get(&c.id)
                .is_some_and(|r| matches!(r.status(), canon_core::Status::Active))
        {
            return Err(CanonError::Missing(c.id.to_string()));
        }
    }
    let mut effects: Vec<_> = (arrangements.effects.iter())
        .map(|e| (e.source.to_string(), e.effective_at))
        .collect();
    effects.sort();
    let mut pending: Vec<_> = arrangements.pending.iter().map(|p| p.to_string()).collect();
    pending.sort();
    let read: Vec<_> = (sources.iter())
        .map(|(id, (digest, sig))| (id.to_string(), digest, sig))
        .collect();
    let evidence = crate::model::fingerprint(
        b"canon-values-evidence/v1",
        &(arrangements.boundary, effects, pending, read),
    );
    // What can change the answer with nothing new written: an act dated ahead, a stated fact due later, a seat's
    // horizon, and a consent wait canon says ends.
    let next = (acts.iter().map(|a| a.ts_unix))
        .chain(arrangements.effects.iter().map(|e| e.effective_at))
        .chain(
            (projection.grants().iter()).filter_map(|g| g.horizon.and_then(|h| h.checked_add(1))),
        )
        .chain(institution.next)
        .filter(|t| *t > at)
        .min();
    Ok(Values {
        in_force,
        recorded,
        evidence,
        recheck: next.map_or(Recheck::OnSourceChange, Recheck::Before),
    })
}

/// What a group holds in force, or that it has not opted in yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Agreed {
    /// The group has not adopted canon's institution reader for the room: nothing it recorded narrows anything.
    /// `recheck` is when the same record can first say otherwise (an act dated ahead, or the end of a consent wait on
    /// the adoption), so a cached "not yet" knows when to read again.
    NotYet { recheck: Recheck },
    /// It has, and these are its values.
    Values(Values),
}
impl Agreed {
    /// Its values, or `None` before the group opted in.
    pub fn values(self) -> Option<Values> {
        match self {
            Self::Values(v) => Some(v),
            Self::NotYet { .. } => None,
        }
    }
    /// When the answer can next change with nothing new written.
    pub fn recheck(&self) -> Recheck {
        match self {
            Self::Values(v) => v.recheck,
            Self::NotYet { recheck } => *recheck,
        }
    }
}

/// The values of `kind` a group holds in force at `at`, when a carrier, not the record, says who belongs: `members`
/// are the carrier's statements of who joined and who left, each a grant or withdrawal at its time, and `acts` are
/// what people recorded. [`Agreed::NotYet`] until the group adopted canon's institution reader for `room`
/// (`canon_institution::adopted`). From then canon decides everything, how the adoption can be undone included.
pub fn agreed(
    members: &[Act],
    acts: &[Act],
    room: &canon_core::Scope,
    at: i64,
    kind: &str,
) -> Result<Agreed, CanonError> {
    use canon_institution::Adopted;
    let reading = match canon_institution::adopted(acts, members, room, at) {
        Ok(Adopted::Not { next }) => {
            let recheck = next.map_or(Recheck::OnSourceChange, Recheck::Before);
            return Ok(Agreed::NotYet { recheck });
        }
        Ok(Adopted::Read(arrangements, institution)) => Ok((arrangements, institution)),
        Err(e) => Err(CanonError::Interpretation(e)),
    };
    let all: Vec<Act> = members.iter().chain(acts).cloned().collect();
    let counted = counted(&all);
    // A malformed or ambiguous record is said as that before anything canon read from it.
    let sources = sourced(&counted)?;
    let (arrangements, institution) = reading?;
    read(
        &all,
        (&counted, sources),
        &institution,
        &arrangements,
        (at, kind),
    )
    .map(Agreed::Values)
}
