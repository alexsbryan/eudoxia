//! The frozen-input comparison (lean plan §1.0, §5 stage 2): every conformance vector the old judgment answered
//! (`decide`, `decide_record`), re-encoded mechanically (map.rs) and answered by the lean engine (`fold` + `check`),
//! must give the same verdict, reason, limit, guests, members, `instead` and witness. A vector that can't be carried
//! over says why; a disagreement says which field. The counts are printed and pinned.
use canon_core::{Act, Scope};
use eudoxia_community::group::{self, Decision, GroupState, Learned, Offer, Use, Who};
use eudoxia_community::lend::house::{self, Answer, Verdict};
use serde_json::{Value as Json, json};
use std::collections::{BTreeMap, BTreeSet};

#[path = "dual_run/map.rs"]
mod map;
use map::Mapper;

/// What both engines are compared on.
#[derive(Debug, PartialEq, Eq)]
struct Said {
    verdict: String,
    limit: Option<u16>,
    guests: Option<bool>,
    members: Option<Option<BTreeSet<String>>>,
    instead: Option<(i64, String)>,
    witness: BTreeSet<(String, Option<String>)>,
}

fn old_said(a: &Answer) -> Said {
    let reason = |r: house::Reason| {
        let s = serde_json::to_value(r)
            .unwrap()
            .as_str()
            .unwrap()
            .to_string();
        match s.as_str() {
            "over_house" => "over_group".into(),
            "over_lender" => "over_owner".into(),
            _ => s,
        }
    };
    let verdict = match a.verdict {
        Verdict::Permitted | Verdict::Inapplicable => "permit".into(),
        Verdict::Refused(r) => format!("refused {}", reason(r)),
        Verdict::Unknown(r) => format!("unknown {}", reason(r)),
    };
    let permitted = a.verdict == Verdict::Permitted;
    let witness = match (&a.given, permitted) {
        (Some(house::Given::Standing { active, .. }), true) => active
            .iter()
            .filter_map(|x| Some((x.appointment.clone()?, x.accepted.clone())))
            .collect(),
        _ => BTreeSet::new(),
    };
    let o = a.offer.as_ref().filter(|_| permitted);
    Said {
        verdict,
        limit: o.and_then(|o| o.limit).map(|l| l.get()),
        guests: o.map(|o| o.guests),
        members: o.map(|o| o.members.clone()),
        instead: a.instead.as_ref().map(|i| (i.value, i.unit.clone())),
        witness,
    }
}

fn new_said(d: &Decision, use_: &Use, count: Option<u32>, m: &Mapper) -> Said {
    let reason = |r: group::Reason| {
        serde_json::to_value(r)
            .unwrap()
            .as_str()
            .unwrap()
            .to_string()
    };
    let (verdict, layers, instead, witness) = match d {
        Decision::Permit { layers, witness } => {
            ("permit".to_string(), Some(layers), None, witness.clone())
        }
        Decision::Refused { reason: r, instead } => (
            format!("refused {}", reason(*r)),
            None,
            instead.clone(),
            vec![],
        ),
        Decision::Unknown { reason: r } => (format!("unknown {}", reason(*r)), None, None, vec![]),
    };
    let owner = use_.who == Who::Owner;
    let limit = layers.and_then(|l| match (l.owner.at_once, l.group.at_once) {
        (Some(a), Some(b)) => Some(a.min(b).get()),
        (a, b) => a.or(b).map(|x| x.get()),
    });
    // The door's count: as many as a layer lets in already are.
    let full =
        !owner && layers.is_some() && count.zip(limit).is_some_and(|(c, l)| c >= u32::from(l));
    let verdict = if full { "refused full".into() } else { verdict };
    let layers = layers.filter(|_| !full && !owner);
    Said {
        verdict,
        limit: layers.and(limit),
        guests: layers.map(|l| l.owner.guests && !l.group.no_guests),
        members: layers.map(|l| l.group.members.clone()),
        instead: instead.map(|i| (i.value, i.unit)),
        witness: if full || owner {
            BTreeSet::new()
        } else {
            witness
                .iter()
                .map(|w| (m.old(&w.seat), w.accepted.as_ref().map(|a| m.old(a))))
                .collect()
        },
    }
}

#[derive(Default)]
struct Tally {
    /// Proposals (and removals) whose state, needs, refusal and deadline both engines say alike, and those they don't.
    fields: usize,
    fields_differ: Vec<String>,
    agree: usize,
    differ: Vec<String>,
    /// Each agreeing case in the lean format: group.json.
    vectors: Vec<Json>,
    unmapped: BTreeMap<String, Vec<String>>,
}

fn acts(v: &Json) -> Vec<Act> {
    serde_json::from_value(v.clone()).unwrap_or_default()
}

/// One slice-level vector: the old answer as stored, the new from the re-encoded input.
fn slice_case(file: &str, name: &str, input: &Json, answer: &Json, n: &mut Tally) {
    let label = format!("{file}: {name}");
    let Ok(old) = serde_json::from_value::<Answer>(answer.clone()) else {
        n.unmapped
            .entry("no answer to compare".into())
            .or_default()
            .push(label);
        return;
    };
    let q = &input["question"];
    let room = input["room"].as_str().unwrap_or_default();
    if input.get("at").and_then(Json::as_i64).is_none()
        || q.get("who").is_none()
        || q.as_object().is_some_and(|o| {
            o.keys().any(|k| {
                ![
                    "lend",
                    "thing",
                    "offer",
                    "who",
                    "count",
                    "operation",
                    "active",
                ]
                .contains(&k.as_str())
            })
        })
    {
        n.unmapped
            .entry("a malformed question: the new surface refuses its JSON before any rule".into())
            .or_default()
            .push(label);
        return;
    }
    let at = input["at"].as_i64().unwrap();
    let slice = &input["slice"];
    let (members, all) = (acts(&slice["members"]), acts(&slice["acts"]));
    let unsure: Vec<Vec<Act>> =
        serde_json::from_value(slice.get("unsure").cloned().unwrap_or(json!([]))).unwrap();
    let every: Vec<Act> = all.iter().chain(unsure.iter().flatten()).cloned().collect();
    let m = match Mapper::new(&every, room, q, boundary(&old)) {
        Ok(m) => m,
        Err(why) => {
            n.unmapped.entry(why).or_default().push(label);
            return;
        }
    };
    let (offer, use_, count) = match map::question(q, &m) {
        Ok(x) => x,
        Err(why) => {
            n.unmapped.entry(why).or_default().push(label);
            return;
        }
    };
    if let Some(why) = retired(&old, q) {
        n.unmapped.entry(why.into()).or_default().push(label);
        return;
    }
    let new_slice = house::Slice {
        members,
        acts: m.acts(&all),
        complete: slice["complete"].as_bool().unwrap_or(true),
        unsure: unsure.iter().map(|r| m.acts(r)).collect(),
    };
    let state = group::fold_slice(&new_slice, at);
    let fold = as_record(&new_slice).map(|record| json!({"record": record, "at": at, "learned": Learned::default(), "caution": "light"}));
    compare(&label, &old, &state, (&offer, &use_, count), &m, n);
    keep(&label, fold, &state, (&offer, &use_), n);
}

/// When the old judgment says the room was agreed: a rule written by then never counted.
fn boundary(old: &Answer) -> Option<i64> {
    match old.adoption {
        house::Adoption::Adopted { at } => Some(at),
        house::Adoption::AdoptedTimingUncertain { latest, .. } => Some(latest),
        _ => None,
    }
}

/// What the old judgment said that the lean input has no way to ask.
fn retired(old: &Answer, q: &Json) -> Option<&'static str> {
    let session = q["active"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|a| a.get("appointment").is_some());
    match old.verdict {
        Verdict::Unknown(house::Reason::Missing) => {
            Some("3-act encoding: a rule whose value never arrived")
        }
        Verdict::Refused(house::Reason::Malformed)
            if q["active"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|a| a.get("appointment").is_none() && a.get("accepted").is_some()) =>
        {
            None
        }
        _ if session && old.verdict == Verdict::Refused(house::Reason::StaleActivation) => None,
        _ => None,
    }
}

fn compare(
    label: &str,
    old: &Answer,
    state: &GroupState,
    (offer, use_, count): (&Offer, &Use, Option<u32>),
    m: &Mapper,
    n: &mut Tally,
) {
    let d = group::check(state, offer, use_);
    let (was, now) = (old_said(old), new_said(&d, use_, count, m));
    // The witness names every seat the request was made under, not only those that granted (lean plan §3.1).
    proposals(label, old, state, m, n);
    let mut now = now;
    if was.witness.is_subset(&now.witness) {
        now.witness = was.witness.clone();
    }
    if was == now {
        n.agree += 1;
    } else {
        n.differ
            .push(format!("{label}\n    old {was:?}\n    new {now:?}"));
    }
}

/// A proposal's state as a class: waiting, agreed (followable or not), out, or unsure.
fn class(state: &Json) -> &'static str {
    match state["state"].as_str().unwrap_or_default() {
        "proposed" => "waiting",
        "agreed" | "agreed_unfollowable" | "unfollowable" => "agreed",
        "unsure" => "unsure",
        _ => "out",
    }
}

/// Each old rule and removal against the proposal its re-encoding is: state class, needs, refusal and deadline.
fn proposals(label: &str, old: &Answer, state: &GroupState, m: &Mapper, n: &mut Tally) {
    let olds = (old
        .proposals
        .iter()
        .map(|p| (p.rule.clone(), serde_json::to_value(p).unwrap())))
    .chain(
        old.removals
            .iter()
            .map(|p| (p.act.clone(), serde_json::to_value(p).unwrap())),
    );
    for (id, o) in olds {
        let Some(new_id) = m.ids.get(&id) else {
            continue;
        };
        let Some(p) = state.proposals.iter().find(|p| p.act == *new_id) else {
            continue;
        };
        let p = serde_json::to_value(p).unwrap();
        let said = |x: &Json| {
            (
                class(&x["state"]),
                x["needs"].clone(),
                x["refused"]["why"].clone(),
                x["deadline"].clone(),
            )
        };
        let (a, b) = (said(&o), said(&p));
        let b = (b.0, if b.1.is_null() { Json::Null } else { b.1 }, b.2, b.3);
        let a = (a.0, if a.1.is_null() { Json::Null } else { a.1 }, a.2, a.3);
        if a == b {
            n.fields += 1;
        } else {
            n.fields_differ
                .push(format!("{label} {id}: old {a:?} new {b:?}"));
        }
    }
}

fn vectors(file: &str) -> Vec<Json> {
    let path = format!("{}/tests/conformance/{file}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// One raw-record vector: entries re-encoded where they hold the old encoding, through `fold` + `check`.
fn record_case(name: &str, input: &Json, answer: &Json, n: &mut Tally) {
    let label = format!("entries.json: {name}");
    if input["call"] != "decide" {
        n.unmapped
            .entry("a record read, no question: compared on `whose` below".into())
            .or_default()
            .push(label);
        return;
    }
    let Some(old) = answer
        .pointer("/ok/answer")
        .and_then(|a| serde_json::from_value::<Answer>(a.clone()).ok())
    else {
        n.unmapped
            .entry("no answer to compare".into())
            .or_default()
            .push(label);
        return;
    };
    let record: house::Record = serde_json::from_value(input["record"].clone()).unwrap();
    let room = Scope::new(input["room"].as_str().unwrap()).unwrap();
    let q = &input["question"];
    let read = house::read_entries(&record, &room);
    let every: Vec<Act> = read
        .slice
        .acts
        .iter()
        .chain(read.slice.unsure.iter().flatten())
        .cloned()
        .collect();
    let m = match Mapper::new(&every, room.as_str(), q, boundary(&old)) {
        Ok(m) => m,
        Err(why) => {
            n.unmapped.entry(why).or_default().push(label);
            return;
        }
    };
    let (offer, use_, count) = match map::question(q, &m) {
        Ok(x) => x,
        Err(why) => {
            n.unmapped.entry(why).or_default().push(label);
            return;
        }
    };
    let record = match rewritten(&record, &read, &m) {
        Ok(r) => r,
        Err(why) => {
            n.unmapped.entry(why).or_default().push(label);
            return;
        }
    };
    let remembered: Learned = serde_json::from_value(
        input
            .get("remembered")
            .cloned()
            .unwrap_or(json!({"heads":{}})),
    )
    .unwrap();
    let caution = serde_json::from_value(input["caution"].clone()).unwrap();
    let (state, _) = group::fold(&record, input["at"].as_i64().unwrap(), &remembered, caution);
    if std::env::var("DUAL_DEBUG").is_ok_and(|d| name.contains(&d)) {
        let short = |a: &Act| {
            let mut k = serde_json::to_value(&a.kind).unwrap();
            if let Some(t) = k.get("text").and_then(Json::as_str) {
                k["text"] = json!(t.chars().take(160).collect::<String>());
            }
            format!("{} {} {} {}", a.id, a.ts_unix, a.actor, k)
        };
        println!("== {name} at {}", input["at"]);
        for a in &read.slice.acts {
            println!("OLD {}", short(a));
        }
        for r in &read.slice.unsure {
            for a in r {
                println!("OLD? {}", short(a));
            }
        }
        let new = house::read_entries(&record, &room);
        for a in &new.slice.acts {
            println!("NEW {}", short(a));
        }
        for r in &new.slice.unsure {
            for a in r {
                println!("NEW? {}", short(a));
            }
        }
        for p in &state.proposals {
            println!(
                "P {} {:?} since {:?} removes {:?}",
                p.act, p.state, p.since, p.removes
            );
        }
        println!("unknown {:?} views {}", state.unknown, state.views.len());
    }
    compare(&label, &old, &state, (&offer, &use_, count), &m, n);
    let fold = json!({"record": record, "at": input["at"], "learned": remembered, "caution": input["caution"]});
    keep(&label, Some(fold), &state, (&offer, &use_), n);
}

/// A case both engines answered alike, kept as a lean vector: its record folded (the same state the comparison read),
/// then checked. A count the door would refuse on is the door's, so such a case is kept as the permit it is here.
fn keep(
    label: &str,
    fold: Option<Json>,
    state: &GroupState,
    (offer, use_): (&Offer, &Use),
    n: &mut Tally,
) {
    if n.differ
        .iter()
        .any(|d| d.starts_with(&format!("{label}\n")))
    {
        return;
    }
    let Some(fold) = fold else { return };
    let (folded, _) = group::fold(
        &serde_json::from_value(fold["record"].clone()).unwrap(),
        fold["at"].as_i64().unwrap(),
        &serde_json::from_value(fold["learned"].clone()).unwrap(),
        serde_json::from_value(fold["caution"].clone()).unwrap(),
    );
    let answer = group::check(&folded, offer, use_);
    assert_eq!(
        answer,
        group::check(state, offer, use_),
        "{label}: its record reads as its slice did"
    );
    n.vectors.push(json!({"name": label, "input": {"fold": fold, "offer": offer, "use": use_}, "answer": answer}));
}

/// A slice as the record a carrier would hand over: each person's span, each act an entry of theirs by first key.
/// None where an act isn't a person's, or the slice has readings a record can't say.
fn as_record(slice: &house::Slice) -> Option<house::Record> {
    if !slice.unsure.is_empty() {
        return None;
    }
    let person = |actor: &str| actor.strip_prefix("human:").map(String::from);
    let mut spans: BTreeMap<String, house::Span> = BTreeMap::new();
    for a in &slice.members {
        let kind = serde_json::to_value(&a.kind).unwrap();
        let Some(k) = kind["holder"].as_str().and_then(person) else {
            continue;
        };
        let s = spans.entry(k.clone()).or_insert(house::Span {
            person: k.clone(),
            joined: None,
            left: None,
            person_key: k.clone(),
        });
        match kind["op"].as_str() {
            Some("grant") if a.ts_unix > house::FOUNDED_AT => s.joined = Some(a.ts_unix),
            Some("withdraw") => s.left = Some(a.ts_unix),
            _ => {}
        }
    }
    let mut seq: BTreeMap<String, u64> = BTreeMap::new();
    let mut entries = Vec::new();
    for (i, a) in slice.acts.iter().enumerate() {
        let k = person(&a.actor)?;
        if a.ts_unix <= house::FOUNDED_AT || a.sig.is_some() {
            return None;
        }
        let n = seq.entry(k.clone()).or_default();
        *n += 1;
        let mut act = serde_json::to_value(&a.kind).unwrap();
        act.as_object_mut()?.remove("actor");
        entries.push(house::Entry {
            id: format!("{i:064x}"),
            actor: k.clone(),
            person: k.clone(),
            person_key: Some(k),
            seq: *n,
            ts_unix: a.ts_unix,
            corrects: None,
            voided: false,
            payload: Some(
                json!({"app": "group-rules", "kind": "act", "act": act, "refs": house::KEYED}),
            ),
            on_behalf_of: None,
        });
    }
    entries.sort_by_key(|e| e.ts_unix);
    Some(house::Record {
        group: "g1".into(),
        app: "group-rules".into(),
        entries,
        spans: spans.into_values().collect(),
        gaps: if slice.complete {
            vec![]
        } else {
            vec![house::RecordGap::SequenceHole {
                actor: "a-gap".into(),
                from: 1,
                to: 1,
            }]
        },
    })
}

/// `record` with each entry the old encoding needed re-encoded: a rule's act moved to the last of its three entries
/// (when it was filed), the other two left as entries of no act, and each act naming one of them following it.
fn rewritten(
    record: &house::Record,
    read: &house::Read,
    m: &Mapper,
) -> Result<house::Record, String> {
    let mut out = record.clone();
    let mut by_id: BTreeMap<&str, Act> = BTreeMap::new();
    for e in &read.entries {
        match &e.reading {
            house::Reading::Counted { act } => {
                by_id.insert(e.id.as_str(), act.clone());
            }
            house::Reading::Unsure { readings, .. }
                if readings.iter().any(|a| m.act(a) != vec![a.clone()]) =>
            {
                return Err("an unsure entry naming an old rule".into());
            }
            // A forked entry is read as it is written: by first key, as a page with keys writes it.
            house::Reading::Forked => {
                let entry = record.entries.iter().find(|x| x.id == e.id).unwrap();
                let Some(p) = entry.payload.as_ref().filter(|p| p["act"].is_object()) else {
                    continue;
                };
                if p["refs"] != json!(house::KEYED) {
                    return Err(
                        "a forked entry naming acts by the ids a page before keys made".into(),
                    );
                }
                let mut kind = p["act"].clone();
                for f in ["id", "v", "ts_unix", "actor", "refs", "sig"] {
                    kind.as_object_mut().unwrap().remove(f);
                }
                let who = format!("human:{}", entry.person_key.as_deref().unwrap_or_default());
                by_id.insert(
                    e.id.as_str(),
                    Act::new(serde_json::from_value(kind).unwrap(), entry.ts_unix, who),
                );
            }
            _ => {}
        }
    }
    // Where each new act goes: a rule's to the entry holding the latest of its acts at its filing time.
    let mut placed: BTreeMap<String, Vec<Act>> = BTreeMap::new();
    let mut emptied = BTreeSet::new();
    for (entry, act) in &by_id {
        let new = m.act(act);
        if new == vec![act.clone()] {
            continue;
        }
        emptied.insert(entry.to_string());
        for a in new {
            let mut homes: Vec<String> = (by_id.iter())
                .filter(|(_, x)| x.actor == a.actor && x.ts_unix == a.ts_unix)
                .map(|(e, _)| e.to_string())
                .filter(|e| !placed.contains_key(e))
                .collect();
            // The entry that held the act it re-encodes first, then the latest.
            let first = |e: &String| {
                by_id
                    .get(e.as_str())
                    .is_some_and(|x| x.id.to_string() == m.old(&a.id.to_string()))
            };
            homes.sort_by_key(|e| {
                (
                    !first(e),
                    std::cmp::Reverse(record.entries.iter().position(|x| x.id == *e)),
                )
            });
            let Some(home) = homes.into_iter().next() else {
                return Err(
                    "a re-encoded act with no entry of its writer at its time to hold it".into(),
                );
            };
            placed.entry(home).or_default().push(a);
        }
    }
    for e in &mut out.entries {
        if !emptied.contains(&e.id) && !placed.contains_key(&e.id) {
            continue;
        }
        let mut p = e.payload.clone().unwrap_or(json!({}));
        let acts = placed.get(&e.id).cloned().unwrap_or_default();
        match acts.as_slice() {
            [] => {
                p["kind"] = json!("note");
                p.as_object_mut().unwrap().remove("act");
            }
            [a] => {
                let mut act = serde_json::to_value(&a.kind).unwrap();
                act.as_object_mut().unwrap().remove("actor");
                p["act"] = act;
                p["refs"] = json!(house::KEYED);
                if p["kind"] == "note" {
                    p["kind"] = json!("act");
                }
            }
            _ => return Err("two re-encoded acts for one entry".into()),
        }
        e.payload = Some(p);
    }
    Ok(out)
}

/// The vectors the lean engine answers otherwise, each by a rule the plan states (lean plan §3.2, ?9).
const BY_DESIGN: &[(&str, &str)] = &[
    (
        "a yes that could be the house agreeing to set limits can-",
        "its two readings were 'too early' and 'not opted in' to the old reader, so unsure; both are 'no procedure' to the lean one, so one state",
    ),
    (
        "can-d138915f23be",
        "the same second submission, in every other unsure.json case: inert",
    ),
    (
        "a yes to one of two rules",
        "one submission, counted once: ana's second identical proposal, filed while her first was open, is inert",
    ),
    (
        "a_yes_taken_back_before_adoption_is_judged_as_canon_judges_it",
        "a yes its writer corrected before the decisive instant is removed (house-review's ruling): Mira and Sam are two of four and it waits; the outcomes are asserted in group.rs a_yes_corrected_before_agreement_is_removed_and_after_it_reverses_nothing",
    ),
    (
        "a_yes_from_a_computer_whose_clock_is_behind_counts_for_nothing",
        "the predated yes is no answer, so its writer is still waited on and their fresh yes could carry it (the vote review; group.rs a_yes_dated_the_second_of_its_proposal_is_no_answer_and_a_later_one_is)",
    ),
    (
        "a_fork_in_a_members_answer_holds_only_what_it_decides_in_either_order",
        "the yes is dated the same second as the rule it answers: an answer at or before its proposal counts for nothing",
    ),
    (
        "majority 1",
        "placed after its yes: the old reader said 'outside the room', the lean one keeps it waiting with the predated yes uncounted; the verdict agrees",
    ),
    (
        "a_rule_corrected_away_before_it_was_agreed_never_comes_in",
        "its writer's correction withdraws it while it waits: the old list still showed it waiting; the verdict agrees",
    ),
];

#[test]
fn every_frozen_vector_answers_alike_through_fold_and_check() {
    let mut n = Tally::default();
    for file in [
        "pages.json",
        "door.json",
        "airlock.json",
        "arrangements.json",
        "curator.json",
        "taking_up.json",
        "access_model.json",
        "unsure.json",
        "written_before.json",
    ] {
        for v in vectors(file) {
            slice_case(
                file,
                v["name"].as_str().unwrap(),
                &v["input"],
                &v["answer"],
                &mut n,
            );
        }
    }
    for v in vectors("entries.json") {
        record_case(
            v["name"].as_str().unwrap(),
            &v["input"],
            &v["answer"],
            &mut n,
        );
    }
    println!(
        "dual run: {} agree, {} differ, {} not mappable",
        n.agree,
        n.differ.len(),
        n.unmapped.values().map(Vec::len).sum::<usize>()
    );
    println!(
        "proposal fields: {} alike, {} differ",
        n.fields,
        n.fields_differ.len()
    );
    for d in &n.fields_differ {
        println!("FIELDS {d}");
    }
    for d in &n.differ {
        println!("DIFFER {d}");
    }
    for (why, cases) in &n.unmapped {
        println!("NOT MAPPABLE ({}) {why}", cases.len());
        for c in cases {
            println!("    {c}");
        }
    }
    // Each disagreement, and why the lean engine answers otherwise by design. Nothing else may differ.
    let known = |d: &String| BY_DESIGN.iter().find(|(case, _)| d.contains(case));
    let unexplained: Vec<&String> = n
        .differ
        .iter()
        .chain(&n.fields_differ)
        .filter(|d| known(d).is_none())
        .collect();
    assert!(
        unexplained.is_empty(),
        "{} differ unexplained, first {:?}",
        unexplained.len(),
        unexplained.first()
    );
    let counts = (
        n.agree,
        n.differ.len(),
        n.unmapped.values().map(Vec::len).sum::<usize>(),
        n.fields,
        n.fields_differ.len(),
    );
    assert_eq!(counts, (427, 8, 163, 861, 21));
    // The agreeing cases, in the lean format, for every surface (group.json): blessed with CONFORMANCE_BLESS=1.
    let path = format!(
        "{}/tests/conformance/group.json",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::env::var_os("CONFORMANCE_BLESS").is_some() {
        std::fs::write(
            &path,
            serde_json::to_string_pretty(&n.vectors).unwrap() + "\n",
        )
        .unwrap();
    }
    let kept: Vec<Json> = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(kept, n.vectors, "group.json is these cases, as written");
    for v in &kept {
        let fold = &v["input"]["fold"];
        let state = group::group_json(&json!({"fold": fold}).to_string());
        let state: Json = serde_json::from_str(&state).unwrap();
        let checked = group::group_json(&json!({"check": {"state": state["ok"]["state"], "offer": v["input"]["offer"], "use": v["input"]["use"]}}).to_string());
        assert_eq!(
            serde_json::from_str::<Json>(&checked).unwrap()["ok"],
            v["answer"],
            "{}",
            v["name"]
        );
    }
    let _ = (Offer::clone, GroupState::clone);
}
