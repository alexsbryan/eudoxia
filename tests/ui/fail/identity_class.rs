#[path = "../../profiles/vocabulary.rs"]
mod vocabulary;

fn main() {
    let mut app = vocabulary::app(1, vocabulary::Class::Writer);
    app.class = vocabulary::Class::Reader;
}
