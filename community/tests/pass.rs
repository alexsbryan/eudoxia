//! Laws of a holder's line under a pass: it counts in its person's place
//! only by their approval of that exact line. A pass naming no approval
//! records nothing, and is refused last, so any other refusal is named first.
use eudoxia_community::pass::{self, Act, Entry, Part, Pass, Why};

/// The Ed25519 base point: a key that reads as one.
const PERSON: [u8; 32] = [
    0x58, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66,
    0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66,
];
const HEX: &str = "5866666666666666666666666666666666666666666666666666666666666666";

fn pass(approves: Option<&str>) -> Pass<'static> {
    Pass {
        person: HEX,
        key: Some(PERSON),
        holder: "holder",
        app: "money",
        reads: Vec::new(),
        until: 2_000,
        approver: Some("approver"),
        approves: approves.map(String::from),
        signed: true,
        lender: None,
    }
}

fn line(content: &str, act: Act) -> Entry<'_> {
    Entry {
        actor: "holder",
        written: 100,
        content,
        act,
    }
}

fn write() -> Act {
    Act::Write(Part {
        kind: "money".into(),
        label: "money".into(),
    })
}

#[test]
fn a_holder_s_line_counts_only_by_its_exact_approval() {
    let counted = |p: &Pass, e: &Entry| pass::entry(p, e, || ());
    let exact = pass(Some("line"));
    assert_eq!(counted(&exact, &line("line", write())), Ok(()), "approved");
    assert_eq!(
        counted(&exact, &line("other", write())),
        Err(Why::Unapproved),
        "another line approved"
    );
    assert_eq!(
        counted(&pass(None), &line("line", write())),
        Err(Why::Unapproved),
        "no approval named"
    );
}

/// The missing approval is the last refusal: a correction of a line not held
/// is said Unheld, a lapsed pass Lapsed, as they were before it.
#[test]
fn a_pass_naming_no_approval_is_refused_last() {
    let unheld = Act::Correct {
        target: None,
        replacement: None,
    };
    let broad = pass(None);
    assert_eq!(
        pass::entry(&broad, &line("c", unheld), || ()),
        Err(Why::Unheld)
    );
    let late = Entry {
        written: 3_000,
        ..line("line", write())
    };
    assert_eq!(pass::entry(&broad, &late, || ()), Err(Why::Lapsed));
}
