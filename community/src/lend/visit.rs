// SPDX-License-Identifier: AGPL-3.0-or-later
//! Whether a guest's visit opens a lend at their host's computer, decided by
//! rules as data under that computer's own key. A visit is on from its fill's
//! time, allowing the carrier's clock allowance ahead, until the first of its
//! end, its host's Stop and its host's cut ([`live`]); it opens only a lend
//! that is its host's own port, still lent to the visit's group with its host
//! a member there, and named in the visit. The carrier looks each up and
//! states it; a refusal is the first rule in [`Check`]'s order that forbade.
use crate::rule::{Check as _, Facts, decide, flag, holds, under};
use eudoxia::{Asked, Operation, Purpose, Resource, Rule, Verdict};

/// A visit's times, as its host's fill and the record give them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    /// The fill's own signed time.
    pub begun: i64,
    pub until: i64,
    /// The time on its host's counting Stop.
    pub stopped: Option<i64>,
    /// The time on the act that cut its host's key.
    pub cut: Option<i64>,
}

impl Span {
    pub const fn new(begun: i64, until: i64, stopped: Option<i64>, cut: Option<i64>) -> Self {
        Self {
            begun,
            until,
            stopped,
            cut,
        }
    }
}

/// What the carrier states of a visit asking for a lend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Visit {
    pub span: Span,
    /// The visit's host key binds to a person here, a member or removed.
    pub hosted: bool,
    /// The lend is its host's own port: never a carried app.
    pub own: bool,
    /// The lend reaches the visit's group, and its host is a member there.
    pub lent: bool,
    /// The visit names the lend at its host.
    pub named: bool,
}

/// Why a visit does not open a lend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unvisited {
    /// Nobody here hosts it.
    Unhosted,
    /// Its host's key was cut.
    Gone,
    /// Its host stopped it.
    Stopped,
    /// Not begun, or past its end.
    Over,
    /// The lend is not its host's own.
    NotOwn,
    /// The lend no longer reaches the visit's group.
    NotLent,
    /// The visit does not name the lend.
    Unnamed,
}

/// Whether `span` is on at `now`, its fill allowed up to `ahead` seconds
/// ahead of `now`: before its end, its Stop and its host's cut.
pub fn live(span: Span, now: i64, ahead: i64) -> bool {
    let ends = [Some(span.until), span.stopped, span.cut];
    span.begun <= now.saturating_add(ahead) && ends.iter().flatten().all(|&e| now < e)
}

macro_rules! checks {
    ($($check:ident),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        enum Check { $($check),+ }
        impl crate::rule::Check for Check {
            const PROFILE: &'static str = "community-visit";
            const ALL: &'static [Self] = &[$(Check::$check),+];
            fn rule(self) -> Rule {
                self.rule()
            }
        }
    };
}
checks!(
    Unhosted, Gone, Stopped, Over, NotOwn, NotLent, Unnamed, Opens
);

impl Check {
    fn rule(self) -> Rule {
        use Check::*;
        let forbid = |fact| (Verdict::Forbid, holds(fact));
        let unless = |fact| (Verdict::Forbid, crate::rule::not(holds(fact)));
        let (verdict, condition) = match self {
            Unhosted => unless("hosted"),
            Gone => forbid("gone"),
            Stopped => forbid("stopped"),
            Over => unless("live"),
            NotOwn => unless("own"),
            NotLent => unless("lent"),
            Unnamed => unless("named"),
            Opens => (
                Verdict::Permit,
                eudoxia::Condition::All(alloc::vec::Vec::new()),
            ),
        };
        Rule {
            id: self.id(),
            verdict,
            operations: [operation()].into(),
            condition,
        }
    }
}

fn operation() -> Operation {
    Operation::new("community-visit/Open").expect("fixed")
}

/// Whether `visit` opens the lend `label` at `now`, the host computer's
/// clock, its key `node`, a fill allowed `ahead` seconds ahead of it.
pub fn visit(
    node: &[u8; 32],
    label: &str,
    now: i64,
    ahead: i64,
    visit: Visit,
) -> Result<(), Unvisited> {
    let refused = |check| match check {
        Some(Check::Unhosted) => Unvisited::Unhosted,
        Some(Check::Gone) => Unvisited::Gone,
        Some(Check::Stopped) => Unvisited::Stopped,
        Some(Check::Over) => Unvisited::Over,
        Some(Check::NotOwn) => Unvisited::NotOwn,
        Some(Check::NotLent) => Unvisited::NotLent,
        _ => Unvisited::Unnamed,
    };
    let span = visit.span;
    let mut facts = Facts::new();
    let stated = [
        ("hosted", visit.hosted),
        ("gone", span.cut.is_some_and(|c| c <= now)),
        ("stopped", span.stopped.is_some_and(|s| s <= now)),
        ("live", live(span, now, ahead)),
        ("own", visit.own),
        ("lent", visit.lent),
        ("named", visit.named),
    ];
    for (name, value) in stated {
        flag(&mut facts, name, value);
    }
    let resource = Resource::new(label).map_err(|_| refused(None))?;
    let asked = Asked {
        at: now,
        operation: operation(),
        resource: resource.clone(),
        facts,
    };
    let ingress = under(node, "community-visit-v1", operation(), resource);
    decide(ingress, asked, &["host"], Purpose::Live, || ()).map_err(|r| refused(r.rule()))
}
