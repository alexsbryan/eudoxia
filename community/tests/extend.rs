//! [`Facts::extend`] at the one place a line at its author's tip is not
//! inert: beside the newest line, a fork, which freezes a visit past it.
use eudoxia_community::{
    Act, Community, Evidence, Roots, SourceFailure, SourceMember, Statement, Vocabulary, Whole,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
struct V;
impl Vocabulary for V {
    type Id = u32;
    type Person = String;
    type Device = bool;
    fn computer(device: &bool) -> bool {
        *device
    }
}

fn line(prev: Option<u32>, at: i64, act: Act<V>) -> Statement<V> {
    Statement {
        author: "host".into(),
        stands_as: "host".into(),
        prev,
        at,
        readable: true,
        delegated: false,
        act,
    }
}

/// A host's record, then its visit, then a record beside the visit, on the
/// line before it: the fork freezes the visit, so the record is not taken
/// as inert, and the facts folded whole say the visit is frozen. Past the
/// fork the host has two newest lines, and a line on either folds whole.
/// Plant: the tip check dropped, which keeps the visit counting.
#[test]
fn a_line_beside_a_visit_is_folded_whole_and_freezes_it() {
    let host = SourceMember::root("host".into(), "host".into(), true);
    let roots = Roots::<V>::genesis(BTreeMap::from([("host".into(), host)]), "host".into());
    let roots = roots.unwrap();
    let data = || Act::Data {
        part: "notes".into(),
    };
    let visit = Act::Fill {
        key: "guest".into(),
        until: 100,
        under: None,
        consent: true,
    };
    let held = BTreeMap::from([(1, line(None, 10, data())), (2, line(Some(1), 11, visit))]);
    let mut evidence = Evidence {
        held,
        forged: BTreeSet::new(),
    };
    let mut facts = Community::new(&roots, &evidence).facts();
    assert_eq!(facts.verdicts()[&2], Ok(()), "the visit counts");
    let beside = line(Some(1), 12, data());
    assert_eq!(facts.extend(&3, &beside), Err(Whole::Tip));
    evidence.held.insert(3, beside);
    let folded = Community::new(&roots, &evidence).facts();
    let frozen = matches!(folded.verdicts()[&2], Err(SourceFailure::Frozen { .. }));
    assert!(
        frozen,
        "the fork freezes the visit: {:?}",
        folded.verdicts()
    );
    let after = line(Some(2), 13, data());
    let mut extended = Community::new(&roots, &evidence).facts();
    evidence.held.insert(4, after.clone());
    assert_eq!(extended.extend(&4, &after), Err(Whole::Tip), "two tips now");
}
