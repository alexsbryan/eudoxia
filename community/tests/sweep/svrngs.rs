//! svrngs's choice of what a group's layer binds on a member's lend, as an embedding states it to the door: one example
//! of [`Binds`], kept with the tests, since whose say a limit is belongs to the embedding, never to the door.
//!
//! A group's door and turns bind always: no guests, how many at once when a guest asks, and the most one asking may
//! ask. What makes the lender's offer smaller for the group's own members (at once for members, only these members)
//! binds only on the lender's yes: that kind handed to the group on the lend's row, or their own yes to that limit.
use eudoxia_community::group::{
    GroupState, Proposal,
    door::{Binds, Comes, Kind, Lend},
};
use std::collections::BTreeSet;

/// What `group`'s layer (read as `state`) binds on a command that comes as `comes` to `lend`, the lender having handed
/// the group `handed` on the lend's row.
pub fn binds(state: &GroupState, lend: &Lend, comes: Comes, handed: &BTreeSet<Kind>) -> Binds {
    let mut kinds: BTreeSet<Kind> = [Kind::NoGuests, Kind::Most].into();
    if comes == Comes::Guest {
        kinds.insert(Kind::AtOnce);
    }
    kinds.extend(handed);
    let lender = Some(&lend.lender);
    // Their own yes: they put it, or their answer is yes. The state says an answer only where every reading holds it,
    // so one not tied to their key is never theirs.
    let yes = |p: &&Proposal| {
        p.by.as_ref() == lender
            || (p.answers.iter())
                .filter(|a| a.by.as_ref() == lender)
                .max_by_key(|a| a.at)
                .is_some_and(|a| a.agrees)
    };
    let acts = (state.proposals.iter())
        .filter(yes)
        .map(|p| p.act.clone())
        .collect();
    Binds { kinds, acts }
}
