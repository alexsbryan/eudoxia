//! Laws of what a Correct takes back: a counting Correct voids its target,
//! unless the target moves the register (membership, office,
//! relays, guests), which no Correct undoes. A Correct that does not count
//! voids nothing.
use eudoxia_community::{
    Act, Community, Evidence, Facts, Roots, SourceMember, Statement, Vocabulary,
};
use std::collections::BTreeSet;

#[derive(Debug, Clone)]
struct V;
impl Vocabulary for V {
    type Id = u32;
    type Person = &'static str;
    type Device = bool;
    fn computer(device: &bool) -> bool {
        *device
    }
}

const KEEPER: &str = "keeper";
const SAM: &str = "sam";

fn roots() -> Roots<V> {
    let member = |key: &'static str| (key.to_string(), SourceMember::root(key.into(), key, true));
    Roots::genesis(
        [KEEPER, SAM].map(member).into_iter().collect(),
        KEEPER.into(),
    )
    .unwrap()
}

fn line(by: &str, prev: Option<u32>, act: Act<V>) -> Statement<V> {
    Statement {
        author: by.to_string(),
        stands_as: by.to_string(),
        prev,
        at: 100,
        readable: true,
        delegated: false,
        act,
    }
}

fn correct(by: &str, prev: Option<u32>, corrects: u32) -> Statement<V> {
    line(
        by,
        prev,
        Act::Correct {
            corrects,
            replacement: None,
        },
    )
}

fn holding(lines: Vec<(u32, Statement<V>)>) -> Facts<V> {
    let roots = roots();
    let evidence = Evidence {
        held: lines.into_iter().collect(),
        forged: BTreeSet::new(),
    };
    Community::new(&roots, &evidence).facts()
}

#[test]
fn a_counting_correct_voids_its_target_but_never_a_register_act() {
    let data = || Act::Data {
        part: "money".into(),
    };
    let facts = holding(vec![
        (1, line(SAM, None, data())),
        (2, line(SAM, Some(1), Act::Relay)),
        (
            3,
            line(
                SAM,
                Some(2),
                Act::Cutover {
                    through: Vec::new(),
                },
            ),
        ),
        (4, correct(SAM, Some(3), 1)),
        (5, correct(SAM, Some(4), 2)),
        (6, correct(SAM, Some(5), 3)),
        (7, correct(SAM, Some(6), 99)),
        (
            8,
            line(
                SAM,
                Some(7),
                Act::Other {
                    through: Vec::new(),
                },
            ),
        ),
        (9, correct(SAM, Some(8), 8)),
    ]);
    for id in [4, 5, 6, 9] {
        assert_eq!(facts.verdicts()[&id], Ok(()), "{id} counts");
    }
    assert!(
        facts.verdicts()[&7].is_err(),
        "a Correct of a line not held waits"
    );
    assert_eq!(facts.voided(), &BTreeSet::from([1, 8]), "data and other");
}

/// The keeper's Correct of Sam's line does not count, so voids nothing.
#[test]
fn a_correct_that_does_not_count_voids_nothing() {
    let facts = holding(vec![
        (
            1,
            line(
                SAM,
                None,
                Act::Data {
                    part: "money".into(),
                },
            ),
        ),
        (2, correct(KEEPER, None, 1)),
    ]);
    assert!(facts.verdicts()[&2].is_err());
    assert!(facts.voided().is_empty(), "{:?}", facts.voided());
}
