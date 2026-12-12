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

/// A guard's ingress carries what it measured of the body; the effect is built
/// from that same ingress, so derive compares the amounts like the target.
fn measure(acquired: Ingress, amounts: Bounds) -> Ingress {
    acquired.measured(amounts)
}
fn measured<G: ResourceGuard<Request>>(guard: G, evidence: &Evidence) {
    let Ok(effect) = guard.ingress().effect(Id::new("job").unwrap(), vec![]) else {
        return;
    };
    let _ = with_resource(guard, |live| {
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
