//! The same plain book, written as a canon record and read back through the
//! library's canon adapter. Canon decides who sits in a seat; the rule's terms
//! are the binding the embedding hands over beside the record.
use super::story::{Name, Rule, Sitting, Story};
use crate::profiles::{id, native, person};
use canon_core::{Act, ActKind, Effect, Governs, Pull, Ratify, Scope as Canon};
use canon_institution::Arrangements;
use eudoxia::canon::{Binding, Identity};
use eudoxia::{Basis, Owner, Scope};

/// Keys the record can name. Fixed, so a note's cited rule does not move when
/// the story meets someone new.
const ROSTER: u8 = 16;
/// The record's first instant: every founding act is in force from here.
const FOUNDED: i64 = 0;

fn actor(story: &Story, who: Name) -> String {
    let place = story.people.iter().position(|p| *p == who);
    format!("human:p{}", place.expect("met") + 1)
}
fn seat(name: Name) -> Canon {
    Canon::new(name).expect("a seat's name is one path segment")
}
pub fn binding(rule: &Rule, authority: Scope) -> Binding {
    Binding {
        owner: Owner::new(rule.seat).unwrap(),
        scope: seat(rule.seat),
        authority,
        carriers: [native::codec().id].into(),
        obligations: Default::default(),
    }
}

pub fn establish(story: &Story, at: i64, bindings: Vec<Binding>) -> Result<Basis, String> {
    let grant = |s: &Sitting, at: i64, by: String| {
        let kind = ActKind::Grant {
            holder: actor(story, s.who),
            scope: seat(s.seat),
            horizon: None,
            rationale: "holds this seat".into(),
        };
        Act::new(kind, at, by)
    };
    let mut acts = vec![];
    for s in story.sittings.iter().filter(|s| s.proposed.is_none()) {
        acts.push(grant(s, FOUNDED, "human:founder".into()));
    }
    let seats: std::collections::BTreeSet<Name> = story.sittings.iter().map(|s| s.seat).collect();
    for name in seats {
        let founders = story.founders(name).into_iter();
        let kind = ActKind::Ratification {
            text: "Everyone who founded this seat accepts a new holder".into(),
            rule: Ratify::Joint {
                holders: founders.map(|f| actor(story, f)).collect(),
            },
            scope: Some(seat(name)),
            governs: Some(Governs::All),
            personal: None,
        };
        acts.push(Act::new(kind, FOUNDED, "human:founder"));
    }
    let arrangements = Arrangements {
        boundary: FOUNDED,
        effects: (acts.iter())
            .map(|a| Effect {
                source: a.id.clone(),
                effective_at: a.ts_unix,
            })
            .collect(),
        pending: vec![],
    };
    for s in &story.sittings {
        if let Some((by, when)) = s.proposed {
            let proposal = grant(s, when, actor(story, by));
            for (who, said) in &s.yes {
                let kind = ActKind::Position {
                    about: proposal.id.to_string(),
                    citing: None,
                    pull: Pull::Toward,
                    because: "accept this holder".into(),
                };
                acts.push(Act::new(kind, *said, actor(story, who)));
            }
            acts.push(proposal);
        }
        if let Some(left) = s.left {
            let kind = ActKind::Withdraw {
                holder: actor(story, s.who),
                scope: seat(s.seat),
                rationale: "leave my own seat".into(),
            };
            acts.push(Act::new(kind, left, actor(story, s.who)));
        }
    }
    let identities: Vec<Identity> = (1..=ROSTER)
        .map(|n| Identity {
            actor: format!("human:p{n}"),
            key: person(n),
        })
        .collect();
    let codecs = vec![native::codec()];
    let book = id("house-book");
    eudoxia::canon::establish(
        &acts,
        &arrangements,
        at,
        book,
        bindings,
        &identities,
        codecs,
    )
    .map_err(|e| e.to_string())
}
