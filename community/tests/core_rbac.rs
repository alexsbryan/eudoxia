//! Core RBAC as a conservative extension (svrn-docs rings/current/ACCESS_MODEL.md, proof obligation 1): every finite
//! Core RBAC state over two users, two roles, two operations and two resources, mapped into one house with every other
//! constraint neutral, and every session of it, judged by `decide` and by an independent reference of Core RBAC's
//! CheckAccess (ANSI INCITS 359-2004 §6.1.2) that shares no code with it.
//!
//! The mapping, Core RBAC state → decide's input:
//! - the authority: one house (ana, bo, cy, both users), opted in, its lend rules decided by most of it; every other
//!   constraint neutral: the lender's offer caps nothing, takes no count, lets every member in;
//! - a user u: a member, by first key `u-key`;
//! - a resource x: a lend, by name `x`; an operation o: an operation its app declares with no amount
//!   (`Offer::no_amount`), so no ceiling or amount takes part;
//! - PA: for each role r and resource x, one office `{lend: x, office: {role: r, operations: {o | ((o,x),r) ∈ PA},
//!   takes_effect: on_decision, grant: alone}}`, its operations possibly empty, so every role exists for every
//!   resource whether or not it grants anything there;
//! - UA: for each (u, r), one appointment of u to r under each of r's offices;
//! - a session of user u with active roles A ⊆ {r | (u,r) ∈ UA}: `who: {member: u-key}`, `active: [{role} | r ∈ A]`,
//!   each named by role alone, and the question `operation: {name: o}` on lend x.
//!
//! Compared: permitted by decide iff the reference permits. A denial by decide is counted apart when it is
//! `Unknown(Unsupported)` (no office for x keeps o: decide can't judge an operation no rule governs), never folded
//! into the passes. Sessions naming a role their user isn't assigned are not Core RBAC sessions; they are judged
//! apart, each one must be refused.
use canon_core::{Act, ActKind, Scope};
use eudoxia::canon::pin;
use eudoxia_community::lend::house::{LEND_TERMS, Question, Reason, Slice, Verdict, decide};
use serde_json::{Value, json};

const USERS: [&str; 2] = ["u1", "u2"];
const ROLES: [&str; 2] = ["r1", "r2"];
const OPS: [&str; 2] = ["o1", "o2"];
const RESOURCES: [&str; 2] = ["x1", "x2"];

/// Core RBAC's CheckAccess, from the standard alone: some active role is assigned the exact pair.
fn reference(pa: &[(usize, usize, usize)], active: &[usize], o: usize, x: usize) -> bool {
    active.iter().any(|r| pa.contains(&(o, x, *r)))
}

fn act(kind: Value, at: i64, by: &str) -> Act {
    Act::new(serde_json::from_value::<ActKind>(kind).unwrap(), at, by)
}

/// The house a Core RBAC state maps to: its record, as the House rules page writes it.
struct House {
    members: Vec<Act>,
    acts: Vec<Act>,
    at: i64,
}

impl House {
    fn new() -> Self {
        let g = "house:g1";
        let grant =
            |who: String, at| act(json!({"op":"grant","holder":who,"scope":"house"}), at, g);
        let mut members = vec![grant(g.into(), 0)];
        for p in ["ana", "bo", "cy", "u1", "u2"] {
            members.push(grant(format!("human:{p}-key"), 1));
        }
        let mut h = Self {
            members,
            acts: Vec::new(),
            at: 1000,
        };
        h.put(
            json!({"op":"ratification","text":"Most of you agree.","rule":{"rule":"majority"}}),
            "ana",
        );
        let room = json!({"op":"ratification","text":"Our house sets limits. Most of you agree.",
            "rule":{"rule":"majority"},"scope":"house","governs":"all"});
        let id = h.put(room, "ana");
        h.put(
            json!({"op":"position","about":id,"pull":"toward","because":""}),
            "bo",
        );
        h.put(
            json!({"op":"position","about":id,"pull":"toward","because":""}),
            "cy",
        );
        h
    }
    fn put(&mut self, kind: Value, by: &str) -> String {
        self.at += 10;
        let a = act(kind, self.at, &format!("human:{by}-key"));
        let id = a.id.to_string();
        self.acts.push(a);
        id
    }
    /// A lend rule `body`, put by ana and carried by bo's and cy's yeses.
    fn carried(&mut self, body: Value) -> String {
        let b = body.as_object().unwrap().clone();
        let id = self.put(
            json!({"op":"assert","text":"A lend rule","source":pin(LEND_TERMS, &b)}),
            "ana",
        );
        self.put(
            json!({"op":"scoped","commitment":id,"scope":"house"}),
            "ana",
        );
        let mut value = b.clone();
        value.insert("op".into(), LEND_TERMS.into());
        value.insert("about".into(), id.clone().into());
        self.put(Value::Object(value), "ana");
        for by in ["bo", "cy"] {
            self.put(
                json!({"op":"position","about":id,"pull":"toward","because":""}),
                by,
            );
        }
        id
    }
}

/// The house for UA and PA, both as bit sets: UA bit 2u+r, PA bit 4r+2x+o.
fn mapped(ua: u32, pa: u32) -> (Slice, i64) {
    let mut h = House::new();
    let mut offices = vec![Vec::new(); ROLES.len()];
    for (r, role) in ROLES.iter().enumerate() {
        for (x, lend) in RESOURCES.iter().enumerate() {
            let ops: Vec<&str> = (0..OPS.len())
                .filter(|o| pa & 1 << (4 * r + 2 * x + o) != 0)
                .map(|o| OPS[o])
                .collect();
            let office = json!({"lend":lend,"office":{"role":role,"operations":ops,"takes_effect":"on_decision","grant":"alone"}});
            offices[r].push(h.carried(office));
        }
    }
    for (u, user) in USERS.iter().enumerate() {
        for (r, role) in ROLES.iter().enumerate() {
            if ua & 1 << (2 * u + r) != 0 {
                for under in offices[r].clone() {
                    h.carried(json!({"appoint":{"role":role,"member":format!("{user}-key"),"under":under}}));
                }
            }
        }
    }
    let at = h.at + 100;
    let slice = Slice {
        members: h.members,
        acts: h.acts,
        complete: true,
        unsure: Vec::new(),
    };
    (slice, at)
}

fn question(u: usize, active: &[usize], o: usize, x: usize) -> Question {
    let roles: Vec<Value> = active.iter().map(|r| json!({"role": ROLES[*r]})).collect();
    serde_json::from_value(json!({
        "lend": RESOURCES[x],
        "offer": {"limit":null,"longest":null,"guests":false,"guest_slots":0,"members":null,"no_amount":OPS},
        "who": {"member": format!("{}-key", USERS[u])},
        "operation": {"name": OPS[o], "adjust": "never"},
        "active": roles,
    }))
    .unwrap()
}

#[derive(Default, Debug)]
struct Counts {
    states: usize,
    agree_permit: usize,
    agree_deny: usize,
    unsupported: usize,
    disagree: Vec<String>,
    invalid_refused: usize,
    invalid_unsupported: usize,
    invalid_not_refused: Vec<String>,
    crossed: usize,
}

fn compare(ua: u32, pa: u32, n: &mut Counts) {
    let (slice, at) = mapped(ua, pa);
    let room = Scope::new("house").unwrap();
    let grants: Vec<(usize, usize, usize)> = (0..2)
        .flat_map(|r| (0..2).flat_map(move |x| (0..2).map(move |o| (o, x, r))))
        .filter(|(o, x, r)| pa & 1 << (4 * r + 2 * x + o) != 0)
        .collect();
    n.states += 1;
    for u in 0..USERS.len() {
        for subset in 0u32..4 {
            let active: Vec<usize> = (0..2).filter(|r| subset & 1 << r != 0).collect();
            let valid = active.iter().all(|r| ua & 1 << (2 * u + r) != 0);
            for o in 0..OPS.len() {
                for x in 0..RESOURCES.len() {
                    let got = decide(&slice, &room, at, &question(u, &active, o, x)).verdict;
                    let what = format!(
                        "UA {ua:04b} PA {pa:08b} u{} active {active:?} o{} x{}: {got:?}",
                        u + 1,
                        o + 1,
                        x + 1
                    );
                    if !valid {
                        match got {
                            Verdict::Refused(_) => n.invalid_refused += 1,
                            Verdict::Unknown(Reason::Unsupported) => n.invalid_unsupported += 1,
                            _ => n.invalid_not_refused.push(what),
                        }
                        continue;
                    }
                    let want = reference(&grants, &active, o, x);
                    // Crossed: the session's roles grant o on the other resource, or the other operation on x, but not
                    // (o, x) itself.
                    let elsewhere = grants
                        .iter()
                        .any(|(go, gx, r)| active.contains(r) && (*go != o || *gx != x));
                    if elsewhere && !want {
                        n.crossed += 1;
                    }
                    match (want, got) {
                        (true, Verdict::Permitted) => n.agree_permit += 1,
                        (false, Verdict::Unknown(Reason::Unsupported)) => n.unsupported += 1,
                        (false, Verdict::Refused(_)) => n.agree_deny += 1,
                        _ => n.disagree.push(format!("{what}, Core RBAC {want}")),
                    }
                }
            }
        }
    }
}

impl Counts {
    fn add(&mut self, o: Counts) {
        self.states += o.states;
        self.agree_permit += o.agree_permit;
        self.agree_deny += o.agree_deny;
        self.unsupported += o.unsupported;
        self.disagree.extend(o.disagree);
        self.invalid_refused += o.invalid_refused;
        self.invalid_unsupported += o.invalid_unsupported;
        self.invalid_not_refused.extend(o.invalid_not_refused);
        self.crossed += o.crossed;
    }
}

/// `state` (UA, PA) with users, roles, resources and operations each swapped where `swap` says (bits 0..4).
fn renamed((ua, pa): (u32, u32), swap: u32) -> (u32, u32) {
    let f = |i: usize, bit: u32| if swap & 1 << bit != 0 { 1 - i } else { i };
    let mut out = (0, 0);
    for (u, r) in (0..2).flat_map(|u| (0..2).map(move |r| (u, r))) {
        if ua & 1 << (2 * u + r) != 0 {
            out.0 |= 1 << (2 * f(u, 0) + f(r, 1));
        }
        for (x, o) in (0..2).flat_map(|x| (0..2).map(move |o| (x, o))) {
            if u == 0 && pa & 1 << (4 * r + 2 * x + o) != 0 {
                out.1 |= 1 << (4 * f(r, 1) + 2 * f(x, 2) + f(o, 3));
            }
        }
    }
    out
}

/// Each state judged, over as many threads as there are, and the counts.
fn judged(states: Vec<(u32, u32)>) -> Counts {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let chunk = states.len().div_ceil(threads).max(1);
    let mut n = Counts::default();
    std::thread::scope(|s| {
        let each: Vec<_> = (states.chunks(chunk))
            .map(|c| {
                s.spawn(move || {
                    let mut n = Counts::default();
                    for (ua, pa) in c {
                        compare(*ua, *pa, &mut n);
                    }
                    n
                })
            })
            .collect();
        for h in each {
            n.add(h.join().unwrap());
        }
    });
    n
}

fn said(n: &Counts, of: &str) {
    println!(
        "core rbac, {of}: {} states; {} sessions permitted alike, {} refused alike ({} of them crossed), {} unsupported \
         (Core RBAC denies, decide unknown); {} sessions naming a role their user isn't assigned: {} refused, {} \
         unsupported, {} otherwise",
        n.states,
        n.agree_permit,
        n.agree_deny,
        n.crossed,
        n.unsupported,
        n.invalid_refused + n.invalid_unsupported + n.invalid_not_refused.len(),
        n.invalid_refused,
        n.invalid_unsupported,
        n.invalid_not_refused.len(),
    );
}

fn holds(n: &Counts) {
    assert!(
        n.disagree.is_empty(),
        "{} disagree, first {:?}",
        n.disagree.len(),
        n.disagree.first()
    );
    assert!(
        n.invalid_not_refused.is_empty(),
        "{:?}",
        n.invalid_not_refused.first()
    );
}

/// Every UA (16) and PA (256) up to renaming: each state whose (PA, UA) is the least of the 16 states it becomes by
/// swapping the two users, roles, resources or operations, any of them. Neither side reads a name but as a label,
/// so every one of the 4096 states is a renaming of one judged here. Each session of each user under every subset of
/// roles (the empty one included), each operation on each resource.
#[test]
fn decide_is_core_rbac_on_every_small_state_up_to_renaming() {
    let all = (0..16u32).flat_map(|ua| (0..256u32).map(move |pa| (ua, pa)));
    let least = |s: &(u32, u32)| {
        (0..16).all(|w| {
            let (ua, pa) = renamed(*s, w);
            (s.1, s.0) <= (pa, ua)
        })
    };
    let states: Vec<_> = all.filter(least).collect();
    let n = judged(states);
    said(&n, "every state up to renaming");
    holds(&n);
    // The orbits of the 4096 states under the 16 renamings, counted apart.
    assert_eq!(n.states, 412);
}

/// Every one of the 4096 states, none left to renaming: `cargo test --release --features canon --test core_rbac --
/// --ignored` (about a minute on ten threads; hours unoptimized).
#[test]
#[ignore]
fn decide_is_core_rbac_on_every_small_state() {
    let n = judged(
        (0..16u32)
            .flat_map(|ua| (0..256u32).map(move |pa| (ua, pa)))
            .collect(),
    );
    said(&n, "every state");
    holds(&n);
    assert_eq!(n.states, 4096);
}
