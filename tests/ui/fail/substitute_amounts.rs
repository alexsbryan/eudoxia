use eudoxia::*;

// Ready comes only from a derived proof, which owns the effect it judged,
// amounts included. Preparation takes no re-measured effect beside it.
fn remeasure<'scope, G: ResourceGuard<Request>>(
    live: &mut Live<'scope, G, Request>,
    proof: Justification<'scope, G, Request>,
    unjudged: Effect<G::Action, Request>,
) {
    let _ = live.prepare(proof, unjudged);
}
fn main() {}
