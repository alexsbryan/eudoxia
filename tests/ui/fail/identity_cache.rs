#[path = "../../profiles/vocabulary.rs"]
mod vocabulary;
use eudoxia::*;

fn main() {
    let mut app = vocabulary::app(1, vocabulary::Class::Writer);
    app.identity = AuthorityId::from_bytes([0; 32]);
}
