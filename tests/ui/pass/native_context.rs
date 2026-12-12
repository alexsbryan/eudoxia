#[path = "../../profiles/vocabulary.rs"]
mod vocabulary;
use eudoxia::*;

fn lawful<G: ResourceGuard<Request>>(guard: G, request: Request, evidence: &Evidence) {
    let _ = with_resource(guard, |live| {
        if let Ok(proof) = live.derive(Effect::from_bytes(request, vec![]), evidence) {
            if let Ok(ready) = live.prepare(proof) {
                let _ = live.execute(ready);
            }
        }
    });
}

/// The measured path: the resource states its amounts, then derives over them.
fn measured<G: ResourceGuard<Request>>(
    guard: G,
    ingress: &Ingress,
    amounts: Bounds,
    evidence: &Evidence,
) {
    let _ = with_resource(guard, |live| {
        let Ok(effect) = ingress.measured_effect(Id::new("job").unwrap(), vec![], amounts) else {
            return;
        };
        if let Ok(proof) = live.derive(effect, evidence) {
            if let Ok(ready) = live.prepare(proof) {
                let _ = live.execute(ready);
            }
        }
    });
}

fn main() {
    let _ = Request::<vocabulary::Test>::new;
}
