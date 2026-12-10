//! Laws of a guest's visit at their host's computer: a visit is on from its
//! fill's time, a clock allowance ahead, until its end, its host's Stop or
//! its host's cut, whichever comes first; it opens only a lend that is its
//! host's own, still lent to the visit's group, and named in the visit. The
//! refusals come in that order, the first that holds.
use eudoxia_community::lend::{self, Span, Unvisited, Visit};

/// The Ed25519 base point: a key that reads as one.
const NODE: [u8; 32] = [
    0x58, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66,
    0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66, 0x66,
];
const AHEAD: i64 = 301;
const SPAN: Span = Span {
    begun: 1_000,
    until: 2_000,
    stopped: None,
    cut: None,
};
const OPEN: Visit = Visit {
    span: SPAN,
    hosted: true,
    own: true,
    lent: true,
    named: true,
};

/// The time check, row by row: begun allows the clock allowance, the end,
/// a Stop and a cut each end it at their own time, exclusive.
#[test]
fn a_visit_is_on_from_its_fill_until_its_first_end() {
    let rows: &[(Span, i64, bool, &str)] = &[
        (SPAN, 1_000, true, "at its fill"),
        (
            SPAN,
            1_000 - AHEAD,
            true,
            "its fill the whole allowance ahead",
        ),
        (SPAN, 999 - AHEAD, false, "its fill past the allowance"),
        (SPAN, 1_999, true, "a second before its end"),
        (SPAN, 2_000, false, "at its end"),
        (
            Span {
                stopped: Some(1_500),
                ..SPAN
            },
            1_499,
            true,
            "before its Stop",
        ),
        (
            Span {
                stopped: Some(1_500),
                ..SPAN
            },
            1_500,
            false,
            "at its Stop",
        ),
        (
            Span {
                cut: Some(1_200),
                ..SPAN
            },
            1_200,
            false,
            "at its host's cut",
        ),
        (
            Span {
                cut: Some(3_000),
                ..SPAN
            },
            1_500,
            true,
            "a cut after now",
        ),
    ];
    for (span, now, on, why) in rows {
        assert_eq!(lend::live(*span, *now, AHEAD), *on, "{why}");
    }
}

/// Each refusal, alone, and the order they are named in when several hold.
#[test]
fn a_visit_opens_only_its_host_s_own_lend_named_and_lent_while_on() {
    let at = |visit: Visit, now| lend::visit(&NODE, "shelf", now, AHEAD, visit);
    assert_eq!(at(OPEN, 1_500), Ok(()), "on, own, lent, named");
    let rows: &[(Visit, i64, Unvisited, &str)] = &[
        (
            Visit {
                hosted: false,
                ..OPEN
            },
            1_500,
            Unvisited::Unhosted,
            "no host here",
        ),
        (
            Visit {
                span: Span {
                    cut: Some(1_400),
                    ..SPAN
                },
                ..OPEN
            },
            1_500,
            Unvisited::Gone,
            "host cut",
        ),
        (
            Visit {
                span: Span {
                    stopped: Some(1_400),
                    ..SPAN
                },
                ..OPEN
            },
            1_500,
            Unvisited::Stopped,
            "host stopped it",
        ),
        (OPEN, 2_000, Unvisited::Over, "its time is up"),
        (OPEN, 999 - AHEAD, Unvisited::Over, "not begun"),
        (
            Visit { own: false, ..OPEN },
            1_500,
            Unvisited::NotOwn,
            "not the host's",
        ),
        (
            Visit {
                lent: false,
                ..OPEN
            },
            1_500,
            Unvisited::NotLent,
            "not lent to its group",
        ),
        (
            Visit {
                named: false,
                ..OPEN
            },
            1_500,
            Unvisited::Unnamed,
            "not named",
        ),
        // Several at once: the first in order.
        (
            Visit {
                span: Span {
                    cut: Some(1_400),
                    stopped: Some(1_300),
                    ..SPAN
                },
                own: false,
                ..OPEN
            },
            1_500,
            Unvisited::Gone,
            "cut before Stop",
        ),
        (
            Visit {
                span: Span {
                    stopped: Some(1_300),
                    ..SPAN
                },
                named: false,
                ..OPEN
            },
            2_500,
            Unvisited::Stopped,
            "Stop before over",
        ),
        (
            Visit {
                own: false,
                lent: false,
                named: false,
                ..OPEN
            },
            2_500,
            Unvisited::Over,
            "over before not own",
        ),
        (
            Visit {
                lent: false,
                named: false,
                ..OPEN
            },
            1_500,
            Unvisited::NotLent,
            "not lent before unnamed",
        ),
        (
            Visit {
                hosted: false,
                own: false,
                ..OPEN
            },
            2_500,
            Unvisited::Unhosted,
            "unhosted first",
        ),
    ];
    for (visit, now, why, row) in rows {
        assert_eq!(at(*visit, *now), Err(*why), "{row}");
    }
}

/// A host key that does not read as one decides nothing: never let in.
#[test]
fn no_deciding_key_lets_no_visit_in() {
    let mut node = [0; 32];
    node[0] = 2; // y = 2 is on no curve point
    let refused = lend::visit(&node, "shelf", 1_500, AHEAD, OPEN);
    assert!(refused.is_err(), "{refused:?}");
}
