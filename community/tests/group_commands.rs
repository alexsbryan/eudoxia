//! A group's command approvals, read by the one fold that reads its settings: svrngs's reader cases
//! (conformance/commands.json, copied from svrngs apps/house-rules/reader/cases.json), each answered alike.
//!
//! Run: `cargo test --manifest-path community/Cargo.toml --locked --all-features --test group_commands`.
use eudoxia_community::group::{
    self, Caution, Command, Entry, Learned, Reading, Record, Span, Status,
};
use serde_json::{Value, json};

/// `v` with each "@label" its canon id as svrngs's reader makes it, and "$approval" the file's approval.
fn resolve(v: &Value, ids: &[(String, String)], approval: &str) -> Value {
    match v {
        Value::String(s) if s == "$approval" => json!(approval),
        Value::String(s) if s.starts_with('@') => {
            json!(ids.iter().find(|(l, _)| *l == s[1..]).unwrap().1)
        }
        Value::Array(a) => Value::Array(a.iter().map(|x| resolve(x, ids, approval)).collect()),
        Value::Object(o) => Value::Object(
            (o.iter())
                .map(|(k, x)| (k.clone(), resolve(x, ids, approval)))
                .collect(),
        ),
        o => o.clone(),
    }
}

/// One case as a record a carrier hands the fold: its name, record, moment, labels (each to its entry), expectation.
pub struct Case {
    pub name: String,
    pub record: Record,
    pub at: i64,
    pub labels: Vec<(String, String)>,
    pub expect: Value,
}

/// Each label with what it names.
type Labels = Vec<(String, String)>;

/// The file's cases, each entry made the record's: its writer's device signs it, its person's first key as given.
pub fn cases() -> Vec<Case> {
    let file: Value = serde_json::from_str(include_str!("conformance/commands.json")).unwrap();
    let approval = file["approval"].as_str().unwrap();
    let mut done: Vec<(String, Vec<Entry>, Labels, Labels)> = vec![];
    let mut out = vec![];
    for case in file["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap().to_string();
        let (mut entries, mut ids, mut labels) = match case["from"].as_str() {
            Some(f) => (done.iter().find(|d| d.0 == f))
                .map(|d| (d.1.clone(), d.2.clone(), d.3.clone()))
                .unwrap(),
            None => (vec![], vec![], vec![]),
        };
        for e in case["entries"].as_array().unwrap() {
            let act = resolve(&e["act"], &ids, approval);
            let (person, ts) = (
                e["person"].as_str().unwrap(),
                e["ts_unix"].as_i64().unwrap(),
            );
            let n = entries.len();
            if let Some(label) = e["label"].as_str() {
                let mut kind = act.clone();
                kind.as_object_mut().unwrap().remove("actor");
                let kind: canon_core::ActKind = serde_json::from_value(kind).unwrap();
                let id = canon_core::Act::new(kind, ts, format!("human:{person}")).id;
                ids.push((label.into(), id.to_string()));
                labels.push((label.into(), format!("e{n}")));
            }
            let key = (e.get("person_key").cloned()).unwrap_or(json!(format!("{person}-key")));
            let app = e.get("app").cloned().unwrap_or(json!("canon"));
            entries.push(Entry {
                id: format!("e{n}"),
                actor: format!("device-{person}"),
                person: person.into(),
                person_key: key.as_str().map(String::from),
                seq: n as u64,
                ts_unix: ts,
                corrects: None,
                voided: false,
                payload: Some(json!({"kind": "act", "app": app, "act": act})),
                on_behalf_of: e["on_behalf_of"].as_str().map(String::from),
            });
        }
        let spans = case.get("spans").unwrap_or(&file["spans"]).clone();
        let spans: Vec<Span> = serde_json::from_value(spans).unwrap();
        let record = Record {
            group: file["group"].as_str().unwrap().into(),
            app: "canon".into(),
            entries: entries.clone(),
            spans,
            gaps: vec![],
        };
        let at = case["at"].as_i64().unwrap();
        let expect = resolve(&case["expect"], &labels, "");
        out.push(Case {
            name: name.clone(),
            record,
            at,
            labels: labels.clone(),
            expect,
        });
        done.push((name, entries, ids, labels));
    }
    out
}

/// The room as svrngs's reader answers it: adopted and each approval's id and status, ids as entry labels; or an
/// error.
pub fn answer(case: &Case) -> Value {
    let (state, _) = group::fold(&case.record, case.at, &Learned::default(), Caution::Light);
    let room = canon_core::Scope::new("house").unwrap();
    let read = group::read_entries(&case.record, &room);
    // Each act read back to the entry it was read from, so an approval is named as the case names it.
    let entry = |act: &str| {
        (read.entries.iter())
            .find(|r| matches!(&r.reading, Reading::Counted { act: a } if a.id.as_str() == act))
            .map(|r| r.id.clone())
            .unwrap_or_else(|| act.to_string())
    };
    let status = |s: Status| match s {
        Status::Approved => "approved",
        Status::Waiting => "waiting",
        Status::Ended => "ended",
        Status::Unsure => "unsure",
    };
    match group::room(&state) {
        Err(_) => json!({ "error": true }),
        Ok(room) => {
            let each =
                |p: &group::Placed| json!({ "id": entry(&p.act), "status": status(p.status) });
            let approvals: Vec<Value> = room.iter().flatten().map(each).collect();
            json!({ "adopted": room.is_some(), "approvals": approvals })
        }
    }
}

#[test]
fn every_reader_case_answers_alike() {
    let cases = cases();
    assert_eq!(cases.len(), 23, "every case read");
    let mut unlike = vec![];
    for case in &cases {
        let got = answer(case);
        if got != case.expect {
            unlike.push(format!(
                "{}\n  got    {got}\n  expect {}",
                case.name, case.expect
            ));
        }
    }
    assert!(
        unlike.is_empty(),
        "{} unlike:\n{}",
        unlike.len(),
        unlike.join("\n")
    );
}

#[test]
fn an_approval_is_its_one_spelling_and_names_are_words() {
    let file: Value = serde_json::from_str(include_str!("conformance/commands.json")).unwrap();
    let approval = file["approval"].as_str().unwrap();
    let c = Command::read(approval).expect("the file's approval");
    assert_eq!(c.text(), approval);
    assert!(c.names.is_empty() && c.key.is_some() && c.v == 1);
    // What svrngs's page writes: names said, a key or null.
    let named = Command {
        names: vec!["Bo".into()],
        key: None,
        ..c.clone()
    };
    let text = named.text();
    assert!(
        text.contains(r#""key":null"#) && text.contains(r#""names":["Bo"]"#),
        "{text}"
    );
    assert_eq!(Command::read(&text), Some(named));
    // Another spelling of one command approves nothing: a key left unsaid, names said empty, a space, keys unsorted.
    let others = [
        text.replace(r#""key":null,"#, ""),
        approval.replace(r#""lender""#, r#""names":[],"lender""#),
        approval.replacen(':', ": ", 1),
        r#"{"svrngs.command":{"v":1,"lender":"cy-key","resource":"printer","verb":"set_temperature","key":{"name":"temperature","unit":"celsius","min":0,"max":260},"people":["bo-key"]}}"#.to_string(),
    ];
    for other in others {
        assert_eq!(Command::read(&other), None, "{other}");
        assert_eq!(group::Setting::read(&other), None, "{other}: words");
    }
    // Nor does a command written as a group setting: a command's only words are its approval's.
    let as_setting = format!(
        "{}{}",
        group::SETTING,
        json!({"scope": "house.commands", "value": {"command": serde_json::to_value(&c).unwrap()}})
    );
    assert_eq!(group::Setting::read(&as_setting), None, "{as_setting}");
}
