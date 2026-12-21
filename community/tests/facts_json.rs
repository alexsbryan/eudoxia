//! The facts-level vectors (conformance/facts.json) answered by `facts_json`, as the wasm build answers them: each
//! check alike, and anything not exactly one call refused.
use eudoxia_community::group::facts_json;
use serde_json::{Value, json};

#[test]
fn every_facts_vector_is_answered_as_recorded() {
    let file: Value = serde_json::from_str(include_str!("conformance/facts.json")).unwrap();
    let vectors = file["vectors"].as_array().unwrap();
    assert!(!vectors.is_empty());
    for v in vectors {
        let ask = json!({ "check": v["input"] }).to_string();
        let got: Value = serde_json::from_str(&facts_json(&ask)).unwrap();
        assert_eq!(got["ok"], v["answer"], "{}", v["name"]);
    }
}

#[test]
fn a_call_that_is_not_exactly_one_is_refused() {
    for ask in ["{}", r#"{"check": {}}"#, r#"{"fold": {}}"#, "not json"] {
        let got: Value = serde_json::from_str(&facts_json(ask)).unwrap();
        assert!(
            got.get("error").is_some() && got.get("ok").is_none(),
            "{ask}: {got}"
        );
    }
}
