//! Keys whose bindings rest on one another in a loop: a fold of them ends,
//! on a small stack, whatever the loop's length, and a key's binding never
//! counts on itself. Each history is folded on a thread with a 2 MiB stack,
//! the stack an embedding's worker thread is commonly given, with ids in
//! the order lines were written and in the reverse order, so the held set
//! meets a loop's lines both ways round.
use eudoxia_community::{
    Act, AuthorityRef, Community, Evidence, Facts, Redemption, Roots, SourceFailure, SourceFault,
    SourceMember, Statement, Vocabulary,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone)]
struct V;
impl Vocabulary for V {
    type Id = u32;
    type Person = String;
    type Device = bool;
    fn computer(device: &bool) -> bool {
        *device
    }
}

const KEEPER: &str = "keeper";

/// How ids sort against the order lines were written.
#[derive(Debug, Clone, Copy)]
enum Ids {
    AsWritten,
    Newest,
}

/// A history as it is written: each line chained to its author's last.
struct History {
    ids: Ids,
    held: BTreeMap<u32, Statement<V>>,
    tips: BTreeMap<String, u32>,
}
impl History {
    fn new(ids: Ids) -> Self {
        let (held, tips) = (BTreeMap::new(), BTreeMap::new());
        Self { ids, held, tips }
    }
    fn write(&mut self, by: &str, stands_as: &str, act: Act<V>) -> u32 {
        let written = self.held.len() as u32 + 1;
        let id = match self.ids {
            Ids::AsWritten => written,
            Ids::Newest => u32::MAX - written,
        };
        let line = Statement {
            author: by.into(),
            stands_as: stands_as.into(),
            prev: self.tips.insert(by.into(), id),
            at: i64::from(written),
            readable: true,
            delegated: false,
            act,
        };
        self.held.insert(id, line);
        id
    }
    fn invite(&mut self, by: &str) -> u32 {
        let act = Act::Invite {
            until: i64::MAX,
            device_of: None,
        };
        self.write(by, by, act)
    }
    fn admit(&mut self, by: &str, invite: u32, key: &str) -> u32 {
        let act = Act::Admit {
            person: key.into(),
            key: key.into(),
            sound: true,
            redemption: Some(Redemption {
                invite,
                device: true,
                consent: true,
            }),
        };
        self.write(by, by, act)
    }
    /// An Invite, then an Admit of `key` under it.
    fn let_in(&mut self, by: &str, key: &str) -> u32 {
        let invite = self.invite(by);
        self.admit(by, invite, key)
    }
    /// Folds the history on a 2 MiB stack, then asks each Admit's binding
    /// of a second interpreter, newest id first.
    fn fold(self) -> (Facts<V>, BTreeMap<u32, bool>) {
        let folded = std::thread::Builder::new()
            .stack_size(2 << 20)
            .spawn(move || {
                let keeper = SourceMember::root(KEEPER.into(), KEEPER.into(), true);
                let roots = Roots::<V>::genesis([(KEEPER.into(), keeper)].into(), KEEPER.into());
                let roots = roots.unwrap();
                let forged = BTreeSet::new();
                let evidence = Evidence {
                    held: self.held,
                    forged,
                };
                let facts = Community::new(&roots, &evidence).facts();
                let apart = Community::new(&roots, &evidence);
                let mut identities = BTreeMap::new();
                for (id, line) in evidence.held.iter().rev() {
                    if let Act::Admit { key, .. } = &line.act {
                        let source = AuthorityRef::Act(*id);
                        identities.insert(*id, apart.identity(key, &source).is_ok());
                    }
                }
                (facts, identities)
            })
            .unwrap();
        folded.join().unwrap()
    }
}

fn standing(facts: &Facts<V>) -> Vec<&str> {
    facts.standing().iter().map(String::as_str).collect()
}

/// The six lines of a mutual Admit: the keeper lets in `a`, `a` lets in
/// `b`, `b` lets `a` in again.
fn mutual(ids: Ids) -> (History, [u32; 3]) {
    let mut h = History::new(ids);
    let keepers = h.let_in(KEEPER, "a");
    let a_lets_b = h.let_in("a", "b");
    let b_lets_a = h.let_in("b", "a");
    (h, [keepers, a_lets_b, b_lets_a])
}

/// Who is bound, and who stands.
fn who(facts: &Facts<V>) -> (Vec<&str>, Vec<&str>) {
    let bound = facts.bound().keys().map(String::as_str);
    (bound.collect(), standing(facts))
}

/// The six lines of a mutual Admit, and the seven: before b's Admit of
/// `a`, `a` writes one more Invite. Whether that Invite counts asks for
/// a's binding; b's Admit of `a` asks for b's binding, whose proof asks
/// whether a's later Invite closed the link b was let in by: a's binding
/// resting on itself. The fold ends, the later Invite changes who is bound
/// and who stands in neither order, and it counts as a's first does.
/// Each Admit's binding is proved. Which of a's two bindings is a's is
/// the first that counts in the held set's order: the keeper's, and all
/// stand; or b's, which rests on a's own, so a has no support, and neither
/// a nor b, whose binding rests on a's, stands.
/// Plant: 4cc1211, where the seven lines' fold recursed without end
/// (stack overflow, the test process aborted).
#[test]
fn a_binding_that_rests_on_itself_through_a_later_invite_has_no_support() {
    for ids in [Ids::AsWritten, Ids::Newest] {
        let (six, _) = mutual(ids);
        let (six, _) = six.fold();
        let mut h = History::new(ids);
        let keepers = h.let_in(KEEPER, "a");
        let first = h.invite("a");
        let a_lets_b = h.admit("a", first, "b");
        let later = h.invite("a");
        let b_lets_a = h.let_in("b", "a");
        let (facts, identities) = h.fold();
        assert_eq!(who(&facts), who(&six), "{ids:?}");
        let verdict = |id: u32| facts.verdicts()[&id].clone();
        assert_eq!(verdict(later), verdict(first), "{ids:?}");
        assert!([keepers, a_lets_b, b_lets_a].map(|id| identities[&id]) == [true; 3]);
        let a = &facts.bound()["a"].source;
        match ids {
            Ids::AsWritten => {
                assert_eq!(*a, AuthorityRef::Act(keepers));
                assert_eq!(standing(&facts), ["a", "b", KEEPER]);
            }
            Ids::Newest => {
                assert_eq!(*a, AuthorityRef::Act(b_lets_a));
                assert_eq!(standing(&facts), [KEEPER]);
            }
        }
    }
}

/// The second form: a's later Invite stands as `b`, the key a's own Admit
/// lets in, so whether it closed b's link asks for b's binding inside b's
/// proof. It counts on no binding of b's that rests on it: b is shown to
/// stand without it, and then it counts, after the Admit it would close.
/// Plant: 4cc1211, as above.
#[test]
fn an_invite_standing_as_the_key_its_issuer_is_letting_in_counts_only_after() {
    for ids in [Ids::AsWritten, Ids::Newest] {
        let mut h = History::new(ids);
        h.let_in(KEEPER, "a");
        let a_lets_b = h.let_in("a", "b");
        let act = Act::Invite {
            until: i64::MAX,
            device_of: None,
        };
        let later = h.write("a", "b", act);
        let (facts, identities) = h.fold();
        assert_eq!(standing(&facts), ["a", "b", KEEPER], "{ids:?}");
        assert!(identities[&a_lets_b], "{ids:?}");
        assert!(facts.verdicts().values().all(Result::is_ok), "{ids:?}");
        assert!(facts.verdicts()[&later].is_ok(), "{ids:?}");
    }
}

/// `people` keys, each let in by the next and the last by the first: a
/// loop of bindings with no way in from the roots. With `rooted`, the
/// keeper lets the first in too, written before the loop.
fn a_loop(people: usize, rooted: bool, ids: Ids) -> (Facts<V>, BTreeMap<u32, bool>) {
    let key = |i: usize| format!("k{}", i % people);
    let mut h = History::new(ids);
    if rooted {
        h.let_in(KEEPER, &key(0));
    }
    for i in 0..people {
        h.let_in(&key(i + 1), &key(i));
    }
    h.fold()
}

/// Loops of 2, 50 and 10,000 keys fold on a 2 MiB stack. Unrooted, no key
/// of the loop is bound: each binding rests on itself. Rooted, every key
/// is bound, the first by the first of its Admits that counts in the held
/// set's order: the keeper's, and all stand; or the loop's, which rests on
/// the first key's own, and none of the loop stands.
/// Plant: 4cc1211, where a loop of 2,000 keys overflowed the stack (the
/// test process aborted) and this test had not ended after 20 minutes.
#[test]
fn a_loop_of_ten_thousand_keys_each_let_in_by_the_next_folds_on_a_small_stack() {
    for ids in [Ids::AsWritten, Ids::Newest] {
        for people in [2, 50, 10_000] {
            let shape = format!("{people}, {ids:?}");
            let (facts, identities) = a_loop(people, false, ids);
            assert_eq!(standing(&facts), [KEEPER], "{shape}");
            assert_eq!(facts.bound().len(), 1, "{shape}");
            assert!(identities.values().all(|proved| !proved), "{shape}");
            let (facts, identities) = a_loop(people, true, ids);
            assert_eq!(facts.bound().len(), people + 1, "{shape}");
            assert!(identities.values().all(|proved| *proved), "{shape}");
            let stand = match ids {
                Ids::AsWritten => people + 1,
                Ids::Newest => 1,
            };
            assert_eq!(facts.standing().len(), stand, "{shape}");
        }
    }
}

/// A knot none of whose keys stands, refused for a reason one key's own
/// proof meets: `p` admits `c` under an Invite `a` wrote, which is not
/// p's to redeem; `c` lets in `b`, `b` lets in `a`. Each key's refusal is
/// the one its proof meets, c's own and, through their issuers, b's and
/// a's, not that a proof asked for a key before its refusal was shown.
/// Plant: the second pass of `untie` left out; a and b were refused as
/// resting on themselves (a cycle).
#[test]
fn a_knot_refused_is_refused_for_what_its_proofs_meet() {
    for ids in [Ids::AsWritten, Ids::Newest] {
        let mut h = History::new(ids);
        h.let_in(KEEPER, "p");
        let as_invite = h.invite("a");
        let crossed = h.admit("p", as_invite, "c");
        let c_lets_b = h.let_in("c", "b");
        let b_lets_a = h.let_in("b", "a");
        let (facts, identities) = h.fold();
        assert_eq!(standing(&facts), [KEEPER, "p"], "{ids:?}");
        let invitation = Err(SourceFailure::Refused {
            why: SourceFault::Invitation,
        });
        for id in [crossed, c_lets_b, b_lets_a] {
            assert_eq!(facts.verdicts()[&id], invitation, "{ids:?}");
            assert!(!identities[&id], "{ids:?}");
        }
    }
}
