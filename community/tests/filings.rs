//! What a setting means, read from filings as an institution decided them, with no record and no institution's
//! crate: an agreed removal ends its target from then, a seat holds only while its member belongs, a value lapses at
//! its own end, and a room's handing reaches only what the institution says is inside it.
use eudoxia_community::group::{
    Delegates, Limit, Room, Seat, Setting, Standing, ThingId, Value,
    door::Kind,
    facts::Facts,
    filings::{Away, Filing, Filings, Institution, Prior, Stands, facts},
};

/// Rooms by name, the main room holding every room: only for these tests, never a jurisdiction rule.
struct Names;

impl Institution for Names {
    fn within(&self, inner: Option<&str>, outer: Option<&str>) -> bool {
        match (inner, outer) {
            (_, None) => true,
            (Some(i), Some(o)) => i == o || i.starts_with(&format!("{o}.")),
            (None, Some(_)) => false,
        }
    }
    fn above(&self, placed: Option<&str>, room: &str) -> bool {
        placed.is_none_or(|p| room.starts_with(&format!("{p}.")))
    }
    fn counted(&self, prior: &[Prior], _: &str) -> Vec<String> {
        prior.iter().map(|p| p.act.clone()).collect()
    }
}

fn printer() -> ThingId {
    ThingId("printer".into())
}

fn put(act: &str, room: Option<&str>, value: Value, stands: Stands) -> Filing {
    let text = Setting {
        scope: room.map(Into::into),
        value,
    }
    .text();
    Filing {
        act: act.into(),
        by: Some("kim-key".into()),
        words: Some(text),
        filed: 1000,
        removes: None,
        replaces: vec![],
        stands,
        answers: vec![],
        away: None,
    }
}

fn removal(act: &str, target: &str, stands: Stands) -> Filing {
    Filing {
        act: act.into(),
        by: Some("kim-key".into()),
        words: None,
        filed: 1500,
        removes: Some(target.into()),
        replaces: vec![],
        stands,
        answers: vec![],
        away: None,
    }
}

fn limit(until: Option<i64>) -> Value {
    Value::Limit(Limit {
        thing: Some(printer()),
        no_guests: true,
        until,
        ..Limit::default()
    })
}

fn seat() -> Value {
    Value::Seat(Seat {
        job: "job".into(),
        member: "kim-key".into(),
    })
}

fn read(filings: Vec<Filing>, at: i64) -> Facts {
    let one = Filings {
        filings,
        ..Filings::default()
    };
    facts(&[one], at, "digest".into(), true, &Names)
}

fn standing(f: &Facts, act: &str) -> Standing {
    (f.alternatives[0].settings.iter())
        .find(|h| h.act == act)
        .unwrap()
        .standing
}

/// An agreed removal ends its target from when it is agreed; one still waiting ends nothing.
#[test]
fn an_agreed_removal_ends_its_target_and_a_waiting_one_does_not() {
    let mine = put("a", None, limit(None), Stands::Agreed(1001));
    let f = read(
        vec![mine.clone(), removal("r", "a", Stands::Agreed(1501))],
        2000,
    );
    assert_eq!(standing(&f, "a"), Standing::Ended);
    let f = read(vec![mine, removal("r", "a", Stands::Waiting)], 2000);
    assert_eq!(standing(&f, "a"), Standing::In);
}

/// A seat whose member was away when it was put is said, never enforced; one whose member left since ends.
#[test]
fn a_seat_holds_only_while_its_member_belongs() {
    let mut s = put("s", None, seat(), Stands::Agreed(1001));
    assert_eq!(standing(&read(vec![s.clone()], 2000), "s"), Standing::In);
    s.away = Some(Away::AtFiling);
    assert_eq!(standing(&read(vec![s.clone()], 2000), "s"), Standing::Said);
    s.away = Some(Away::SinceAgreement);
    assert_eq!(standing(&read(vec![s], 2000), "s"), Standing::Ended);
}

/// A limit with its own end holds until then, and the facts say to read again at that moment.
#[test]
fn a_value_lapses_at_its_own_end() {
    let l = put("l", None, limit(Some(3000)), Stands::Agreed(1001));
    let f = read(vec![l.clone()], 2000);
    assert_eq!((standing(&f, "l"), f.recheck), (Standing::In, Some(3000)));
    assert_eq!(standing(&read(vec![l], 3000), "l"), Standing::Ended);
}

/// The house hands the Lab its turns; taken back at 1501, the handing ends then and reaches only the Lab's settings.
#[test]
fn a_handing_reaches_what_is_inside_its_room_until_it_is_taken_back() {
    let hand = Value::Delegates(Delegates {
        thing: printer(),
        kinds: [Kind::Most].into(),
        room: Room::new("house.lab").unwrap(),
    });
    let f = read(
        vec![
            put("h", None, hand, Stands::Agreed(1001)),
            put("lab", Some("house.lab"), limit(None), Stands::Agreed(1100)),
            put(
                "shop",
                Some("house.shop"),
                limit(None),
                Stands::Agreed(1100),
            ),
            removal("back", "h", Stands::Agreed(1501)),
        ],
        2000,
    );
    let h = &f.handings[0];
    assert_eq!((h.from, h.until), (1001, Some(1501)));
    assert_eq!(h.reaches, ["lab".to_string()].into());
}

/// Removed in one reading and not the other, a setting's moment in force is unsure: neither reading's is the facts'.
#[test]
fn a_setting_one_reading_ends_has_no_sure_moment() {
    let mine = put("a", None, limit(None), Stands::Agreed(1001));
    let kept = Filings {
        filings: vec![mine.clone()],
        ..Filings::default()
    };
    let ended = Filings {
        filings: vec![mine, removal("r", "a", Stands::Agreed(1501))],
        ..Filings::default()
    };
    let f = facts(
        &[kept.clone(), kept.clone()],
        2000,
        "d".into(),
        true,
        &Names,
    );
    assert_eq!(f.decided["a"].since, Some(1001));
    let f = facts(&[kept, ended], 2000, "d".into(), true, &Names);
    assert_eq!(f.decided["a"].since, None);
}
