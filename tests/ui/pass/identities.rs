#[path = "../../profiles/vocabulary.rs"]
mod vocabulary;
use eudoxia::*;

fn main() {
    let app = vocabulary::app(1, vocabulary::Class::Writer);
    let part = Resource::identified(&vocabulary::part(1, &app));
    let application = Application::classified(&app);
    let operation = Operation::classified::<vocabulary::Test>(vocabulary::Op::Write);
    let wire = serde_json::to_vec(&(application.clone(), part, operation)).unwrap();
    let decoded: (Application, Resource, Operation) = serde_json::from_slice(&wire).unwrap();
    assert_eq!(decoded.0, application);
    let typed = serde_json::to_vec(&app).unwrap();
    assert_eq!(
        serde_json::from_slice::<vocabulary::App>(&typed).unwrap(),
        app
    );
}
