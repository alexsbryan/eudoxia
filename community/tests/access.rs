//! Who may do what with a lent thing, and who decides: the one walk the door and a page share, read on the printer
//! a member lends a makerspace, a school's printer lent to a robotics club, and the two faults found in play.
//!
//! - A use is allowed only within a permission: the owner's offer, and in each group on the lend's path, what it lets in.
//! - Each question is decided by one institution: a group decides its door and its turns, and any other question
//!   about a member's lend only where the lend gives it or its owner said yes.
//! - Every required authority must say yes; within one, any sufficient permission will do; none supplies another's.
//! - A refusal names what is missing and who holds the decision.
mod house;
use canon_core::Act;
use eudoxia as k;
use eudoxia_community::group::{
    self, Active, Amount, Asked, Command, Decision, Declared, Delegates, GroupState, Job, Key,
    Limit, Offer, Reason, Seat, Slice, Starts, Takes, ThingId, Use, Value, Who,
    door::{
        self, Answer, Because, Comes, Decides, Gives, Holder, Kind, Lend, Missing, Offered, Part,
        Question, Refused, Sent, Stated, Unenforced, Using,
    },
};
use house::{House, key};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

const SET: &str = "set_temperature";
const STATUS: &str = "status";
const COMMANDS: &str = "house.commands";

fn principal(who: &str) -> k::Principal {
    let seed: [u8; 32] = Sha256::digest(who.as_bytes()).into();
    let key = ed25519_dalek::SigningKey::from_bytes(&seed).verifying_key();
    k::Principal::new(key.to_bytes()).unwrap()
}

fn printer() -> ThingId {
    ThingId("printer".into())
}

/// `who`'s `verb` on the printer, as a member, at `celsius` if any, alone in using it.
fn sent(who: &str, verb: &str, celsius: Option<i64>, group: &str) -> Sent {
    Sent {
        person: key(who),
        principal: principal(who),
        comes: Comes::Member,
        verb: verb.into(),
        amount: celsius.map(|value| Stated {
            name: "temperature".into(),
            unit: "celsius".into(),
            value,
        }),
        using: Using {
            everyone: Some(1),
            ours: [(group.to_string(), 1)].into(),
        },
        jobs: vec![],
    }
}

/// What a page asks of the same use.
fn asked(who: &str, verb: &str, celsius: Option<i64>, thing: ThingId) -> Use {
    Use {
        who: Who::Member(key(who)),
        thing,
        jobs: vec![],
        op: Some(Asked {
            op: verb.into(),
            amount: celsius.map(|value| Amount {
                value,
                unit: "celsius".into(),
            }),
            key: celsius.map(|_| "temperature".into()),
        }),
    }
}

/// The kernel's verdict on the door's question.
fn verdict(lend: &Lend, states: &BTreeMap<String, GroupState>, sent: &Sent) -> k::Decision {
    let d = door::door(lend, states, sent, 10_000).unwrap();
    k::inspect(&d.basis, &d.effect, &k::Evidence::default()).decision
}

fn group_state(s: GroupState) -> BTreeMap<String, GroupState> {
    BTreeMap::from([("g1".to_string(), s)])
}

/// Sam's printer: `status`, and `set_temperature` up to 260 °C, lent to Makerspace (g1), giving it who may set the
/// temperature (its jobs).
fn sams_lend() -> Lend {
    let ops = BTreeMap::from([
        (STATUS.to_string(), Declared::NoAmount),
        (
            SET.to_string(),
            Declared::Amount {
                unit: "celsius".into(),
                most: Some(260),
            },
        ),
    ]);
    Lend {
        lender: key("sam"),
        resource: printer().0,
        offer: Offer {
            thing: printer(),
            at_once: None,
            guests: false,
            ops,
        },
        requires: BTreeSet::new(),
        narrows: ["g1".to_string()].into(),
        gives: [(
            "g1".to_string(),
            Gives {
                kinds: [Kind::Job].into(),
                acts: BTreeSet::new(),
            },
        )]
        .into(),
    }
}

/// Makerspace: Sam, Kim, Bo and Ana, deciding by most of them. At 1100 it agrees Operators, who may set the printer's
/// temperature (Ana puts it, Bo and Kim say yes; Sam says nothing), and at 1200 seats Kim in it. The job's act and
/// Kim's seat.
fn makerspace() -> (House, String, String) {
    let mut h = House::new(&["sam", "kim", "bo", "ana"]);
    let job = Value::Job(Job {
        thing: Some(printer()),
        name: "operators".into(),
        may: [SET.to_string()].into(),
        starts: Starts::OnDecision,
        takes: Takes::Held,
    });
    let job = h.propose(None, job, 1100, "ana");
    h.yeses(&job, 1101, &["bo", "kim"]);
    let seat = Value::Seat(Seat {
        job: job.clone(),
        member: key("kim"),
    });
    let seat = h.propose(None, seat, 1200, "ana");
    h.yeses(&seat, 1201, &["bo", "kim"]);
    (h, job, seat)
}

/// What a page says for the same request: let in, or refused and why.
fn page(s: &GroupState, lend: &Lend, use_: &Use) -> Result<(), Reason> {
    match group::check_lend(s, lend, "g1", use_) {
        Decision::Permit { .. } => Ok(()),
        Decision::Refused { reason, .. } | Decision::Unknown { reason } => Err(reason),
    }
}

/// The printer table, row by row: what the door and the page answer, what permitted it, and who holds what is missing.
#[test]
fn the_printer_table() {
    let (mut h, job, seat) = makerspace();
    let lend = sams_lend();
    let s = h.state(2000);
    let states = group_state(s.clone());
    let walk = |sent: &Sent, states: &BTreeMap<String, GroupState>| door::walk(&lend, states, sent);

    // Kim sets 240: Sam's offer, Makerspace's Operators job and her seat in it.
    let kim = sent("kim", SET, Some(240), "g1");
    let w = walk(&kim, &states);
    assert!(
        matches!(
            w.owner,
            Answer::Yes {
                most: Some(260),
                ..
            }
        ),
        "{w:?}"
    );
    let Answer::Yes { seats, .. } = &w.groups["g1"] else {
        panic!("{w:?}")
    };
    assert_eq!(seats.len(), 1);
    assert_eq!((&seats[0].job, &seats[0].seat), (&job, &seat));
    assert!(w.missing.is_empty());
    assert_eq!(verdict(&lend, &states, &kim), k::Decision::Permitted);
    assert_eq!(
        page(&s, &lend, &asked("kim", SET, Some(240), printer())),
        Ok(())
    );

    // Kim sets 275: Sam's printer takes at most 260, and that is Sam's to change.
    let hot = sent("kim", SET, Some(275), "g1");
    let w = walk(&hot, &states);
    let over = Missing {
        refused: Refused::Offer {
            part: Offered::Most,
        },
        holder: Holder::Owner { key: key("sam") },
    };
    assert_eq!(w.missing, vec![over]);
    assert_eq!(verdict(&lend, &states, &hot), k::Decision::Refused);
    assert_eq!(
        page(&s, &lend, &asked("kim", SET, Some(275), printer())),
        Err(Reason::OverOwner)
    );

    // Bo, a member but no operator, sets 240: Makerspace decides who operates it, in its main room.
    let bo = sent("bo", SET, Some(240), "g1");
    let w = walk(&bo, &states);
    let unseated = Refused::Unseated {
        jobs: [job.clone()].into(),
        reason: Reason::NotAppointed,
    };
    let makerspace = Holder::Group {
        group: "g1".into(),
        room: None,
    };
    let missing = Missing {
        refused: unseated,
        holder: makerspace.clone(),
    };
    assert_eq!(w.missing, vec![missing]);
    assert_eq!(verdict(&lend, &states, &bo), k::Decision::Refused);
    assert_eq!(
        page(&s, &lend, &asked("bo", SET, Some(240), printer())),
        Err(Reason::NotAppointed)
    );

    // Bo reads the status: no job keeps it, so every member may.
    let status = sent("bo", STATUS, None, "g1");
    assert!(walk(&status, &states).missing.is_empty());
    assert_eq!(verdict(&lend, &states, &status), k::Decision::Permitted);
    assert_eq!(
        page(&s, &lend, &asked("bo", STATUS, None, printer())),
        Ok(())
    );

    // Makerspace removes Kim from Operators: her seat is taken back by its procedure, and she is refused.
    let mut removed = h.acts.clone();
    let gone = h.retract(&seat, 3000, "ana");
    h.yeses(&gone, 3001, &["bo", "sam"]);
    let s = h.state(4000);
    let states = group_state(s.clone());
    let w = walk(&kim, &states);
    let withdrawn = Refused::Unseated {
        jobs: [job.clone()].into(),
        reason: Reason::Withdrawn,
    };
    assert_eq!(
        w.groups["g1"],
        Answer::No {
            why: [withdrawn].into()
        }
    );
    assert_eq!(verdict(&lend, &states, &kim), k::Decision::Refused);
    assert_eq!(
        page(&s, &lend, &asked("kim", SET, Some(240), printer())),
        Err(Reason::Withdrawn)
    );
    std::mem::swap(&mut h.acts, &mut removed);

    // Sam stops offering the temperature: every set is refused, and only Sam can change that.
    let s = h.state(2000);
    let states = group_state(s.clone());
    let mut revoked = sams_lend();
    revoked.offer.ops.remove(SET);
    let w = door::walk(&revoked, &states, &kim);
    let action = Missing {
        refused: Refused::Offer {
            part: Offered::Action,
        },
        holder: Holder::Owner { key: key("sam") },
    };
    assert_eq!(w.missing, vec![action]);
    for who in ["kim", "bo", "ana"] {
        let sent = sent(who, SET, Some(240), "g1");
        assert_eq!(
            verdict(&revoked, &states, &sent),
            k::Decision::Refused,
            "{who}"
        );
    }
    assert_eq!(
        page(&s, &revoked, &asked("kim", SET, Some(240), printer())),
        Err(Reason::Malformed)
    );

    // Kim leaves Makerspace: who belongs is the carrier's, and her seat ends with her membership.
    let left = left(&h, "kim", 3000).state(4000);
    let states = group_state(left.clone());
    let w = walk(&kim, &states);
    let ended = Refused::Unseated {
        jobs: [job].into(),
        reason: Reason::Withdrawn,
    };
    assert_eq!(
        w.groups["g1"],
        Answer::No {
            why: [ended].into()
        }
    );
    assert_eq!(verdict(&lend, &states, &kim), k::Decision::Refused);
    assert_eq!(
        page(&left, &lend, &asked("kim", SET, Some(240), printer())),
        Err(Reason::Withdrawn)
    );
}

/// `h` with `who` no longer a member from `at`: the carrier's withdrawal of their place in the house.
fn left(h: &House, who: &str, at: i64) -> Leaving {
    let mut members = h.members();
    let out = json!({"op":"withdraw","holder":format!("human:{}", key(who)),"scope":"house"});
    members.push(Act::new(
        serde_json::from_value(out).unwrap(),
        at,
        "house:g1",
    ));
    Leaving {
        members,
        acts: h.acts.clone(),
    }
}

impl Leaving {
    /// `who` let back in from `at`: the carrier's grant of their place in the house again.
    fn back(mut self, who: &str, at: i64) -> Leaving {
        let again = json!({"op":"grant","holder":format!("human:{}", key(who)),"scope":"house"});
        let again = Act::new(serde_json::from_value(again).unwrap(), at, "house:g1");
        self.members.push(again);
        self
    }
}

struct Leaving {
    members: Vec<Act>,
    acts: Vec<Act>,
}

impl Leaving {
    fn state(&self, at: i64) -> GroupState {
        group::fold_slice(
            &Slice {
                members: self.members.clone(),
                acts: self.acts.clone(),
                complete: true,
                unsure: vec![],
            },
            at,
        )
    }
}

/// Taking back what a lend gives ends the group's power to decide, not what it decided: Sam's lend giving Makerspace
/// nothing more, its Operators job stands as its decision, said and not enforced, and the question is Sam's again, whose
/// lend lets every member set the temperature.
#[test]
fn taking_back_a_gift_ends_the_power_not_the_decision() {
    let (h, job, seat) = makerspace();
    let s = h.state(2000);
    let states = group_state(s.clone());
    let mut lend = sams_lend();
    lend.gives.clear();
    let w = door::walk(&lend, &states, &sent("bo", SET, Some(240), "g1"));
    assert!(w.missing.is_empty(), "{w:?}");
    let said: BTreeSet<(String, Part, Unenforced)> = (w.said.iter())
        .map(|u| (u.act.clone(), u.part, u.why))
        .collect();
    let want = [
        (job.clone(), Part::Job, Unenforced::NotGiven),
        (seat, Part::Seat, Unenforced::NotGiven),
    ]
    .into();
    assert_eq!(said, want);
    // Sam's own yes to the job gives it back that one decision.
    let mut h = h;
    h.yes(&job, 2100, "sam");
    let states = group_state(h.state(2200));
    let w = door::walk(&lend, &states, &sent("bo", SET, Some(240), "g1"));
    assert!(matches!(w.groups["g1"], Answer::No { .. }), "{w:?}");
}

/// Found in play: Ana lends her printer to the house; the house agrees "only Sam" (Bo puts it, Kim and Sam say yes) and
/// a page refused Kim. It makes Ana's offer smaller for the house's own members, so without her yes it is said, never
/// enforced, on the page as at the door; with her yes it binds on both. A check naming no lend reads as it always did.
#[test]
fn a_group_rule_naming_only_some_members_binds_only_on_the_owners_yes() {
    let mut h = House::new(&["ana", "sam", "kim", "bo"]);
    let only = Value::Limit(Limit {
        thing: Some(printer()),
        members: Some([key("sam")].into()),
        ..Limit::default()
    });
    let only = h.propose(None, only, 1100, "bo");
    h.yeses(&only, 1101, &["kim", "sam"]);
    let mut lend = sams_lend();
    lend.lender = key("ana");
    lend.gives.clear();
    let s = h.state(2000);
    let kim = asked("kim", STATUS, None, printer());
    assert_eq!(page(&s, &lend, &kim), Ok(()));
    let w = door::walk(
        &lend,
        &group_state(s.clone()),
        &sent("kim", STATUS, None, "g1"),
    );
    assert!(w.missing.is_empty(), "{w:?}");
    assert!(
        w.said
            .iter()
            .any(|u| u.act == only && u.part == Part::Members)
    );
    // A check that names no lend: every setting in force binds, as before lends were stated.
    assert!(matches!(
        group::check(&s, &lend.offer, &kim),
        Decision::Refused {
            reason: Reason::Members,
            ..
        }
    ));

    h.yes(&only, 2100, "ana");
    let s = h.state(2200);
    assert_eq!(page(&s, &lend, &kim), Err(Reason::Members));
    let states = group_state(s);
    let w = door::walk(&lend, &states, &sent("kim", STATUS, None, "g1"));
    let missing = Missing {
        refused: Refused::Setting {
            act: only.clone(),
            part: Part::Members,
        },
        holder: Holder::Group {
            group: "g1".into(),
            room: None,
        },
    };
    assert_eq!(w.missing, vec![missing]);
    let sam = sent("sam", STATUS, None, "g1");
    assert_eq!(verdict(&lend, &states, &sam), k::Decision::Permitted);

    // Her latest answer is hers: a no after her yes leaves the rule said again, never enforced.
    h.answer(&only, false, 2300, "ana");
    let s = h.state(2400);
    assert_eq!(page(&s, &lend, &kim), Ok(()));
}

/// Found in play: on a thing that needs a job, the group's own most was dropped once the job let someone in (a limit
/// of 500 let an ask at 800 through). The job and the group's most are both its decisions, met together.
#[test]
fn a_jobs_holder_is_held_to_the_groups_own_most() {
    let (mut h, _, _) = makerspace();
    let most = Value::Limit(Limit {
        thing: Some(printer()),
        most: [(
            SET.to_string(),
            Amount {
                value: 200,
                unit: "celsius".into(),
            },
        )]
        .into(),
        ..Limit::default()
    });
    let most = h.propose(None, most, 1300, "ana");
    h.yeses(&most, 1301, &["bo", "kim"]);
    let lend = sams_lend();
    let s = h.state(2000);
    let states = group_state(s.clone());
    let hot = sent("kim", SET, Some(240), "g1");
    let w = door::walk(&lend, &states, &hot);
    let refused = Refused::Setting {
        act: most.clone(),
        part: Part::Most,
    };
    assert_eq!(
        w.groups["g1"],
        Answer::No {
            why: [refused].into()
        }
    );
    assert_eq!(verdict(&lend, &states, &hot), k::Decision::Refused);
    assert_eq!(
        page(&s, &lend, &asked("kim", SET, Some(240), printer())),
        Err(Reason::OverGroup)
    );
    let ok = sent("kim", SET, Some(180), "g1");
    let w = door::walk(&lend, &states, &ok);
    assert!(
        matches!(&w.groups["g1"], Answer::Yes { most: Some(200), seats, limits, .. } if seats.len() == 1 && *limits == vec![most.clone()]),
        "{w:?}"
    );
    assert_eq!(verdict(&lend, &states, &ok), k::Decision::Permitted);
    // Bo holds no seat: the most doesn't let him in either.
    let bo = sent("bo", SET, Some(180), "g1");
    assert_eq!(verdict(&lend, &states, &bo), k::Decision::Refused);
}

/// The group's door and turns bind on any member's lend; at once for its own members only where the lend gives it.
#[test]
fn a_group_decides_its_door_and_turns_and_a_shrink_only_where_given() {
    let mut h = House::new(&["ana", "sam", "kim", "bo"]);
    let limit = Value::Limit(Limit {
        thing: Some(printer()),
        at_once: std::num::NonZeroU16::new(1),
        no_guests: true,
        ..Limit::default()
    });
    let limit = h.propose(None, limit, 1100, "bo");
    h.yeses(&limit, 1101, &["kim", "sam"]);
    let mut lend = sams_lend();
    lend.lender = key("ana");
    lend.offer.guests = true;
    lend.gives.clear();
    let states = group_state(h.state(2000));
    // Two of the house's own people at once: the house's count is said, not enforced.
    let mut two = sent("kim", STATUS, None, "g1");
    two.using.ours.insert("g1".into(), 2);
    let w = door::walk(&lend, &states, &two);
    assert!(w.missing.is_empty(), "{w:?}");
    assert!(w.said.iter().any(|u| u.part == Part::AtOnce));
    // A guest: the house's door binds.
    let guest = Sent {
        comes: Comes::Guest,
        ..two.clone()
    };
    let w = door::walk(&lend, &states, &guest);
    let why: BTreeSet<Refused> = (w.missing.iter()).map(|m| m.refused.clone()).collect();
    let door = |part| Refused::Setting {
        act: limit.clone(),
        part,
    };
    assert_eq!(why, [door(Part::NoGuests), door(Part::AtOnce)].into());
    // Given at once: it binds on members too.
    lend.gives.insert(
        "g1".into(),
        Gives {
            kinds: [Kind::AtOnce].into(),
            acts: BTreeSet::new(),
        },
    );
    let w = door::walk(&lend, &states, &two);
    assert_eq!(w.missing.len(), 1, "{w:?}");
}

/// Sam takes his printer back: his lend now offers nothing, and from then on nobody gets in, Kim's operator seat or
/// not. Withdrawing is the owner's alone and immediate: no group's answer is asked to agree.
#[test]
fn an_unshared_thing_lets_no_one_in_seat_or_not() {
    let (mut h, _, _) = makerspace();
    let mut lend = sams_lend();
    lend.offer.ops.clear();
    let states = group_state(h.state(2000));
    let owners =
        |w: &door::Walk| -> Vec<Holder> { w.missing.iter().map(|m| m.holder.clone()).collect() };
    for who in ["kim", "bo"] {
        for (verb, celsius) in [(SET, Some(200)), (STATUS, None)] {
            let x = sent(who, verb, celsius, "g1");
            assert_eq!(
                verdict(&lend, &states, &x),
                k::Decision::Refused,
                "{who} {verb}"
            );
            let w = door::walk(&lend, &states, &x);
            assert_eq!(
                w.owner,
                Answer::No {
                    why: [Refused::Offer {
                        part: Offered::Action
                    }]
                    .into()
                }
            );
            assert!(owners(&w).contains(&Holder::Owner { key: key("sam") }));
        }
    }
    // The group agreeing anything after changes nothing.
    let more = h.propose(None, Value::Limit(Limit::default()), 2100, "ana");
    h.yeses(&more, 2101, &["bo", "kim"]);
    let states = group_state(h.state(2200));
    let kim = sent("kim", SET, Some(200), "g1");
    assert_eq!(verdict(&lend, &states, &kim), k::Decision::Refused);
}

/// Makerspace seats Zed, who isn't a member, as an operator: who from outside comes in is its door's question
/// (guests), so the seat is said, never enforced, and why; never silently ended. Zed sent as a guest stays out by the
/// owner's "no guests".
#[test]
fn a_job_given_to_someone_outside_the_group_is_said_not_enforced() {
    let (mut h, job, _) = makerspace();
    let zed = Value::Seat(Seat {
        job: job.clone(),
        member: key("zed"),
    });
    let zed = h.propose(None, zed, 1300, "ana");
    h.yeses(&zed, 1301, &["bo", "kim"]);
    let s = h.state(2000);
    let seat = (s.views[0].settings.iter()).find(|x| x.act == zed).unwrap();
    assert_eq!(seat.standing, group::Standing::Said);
    let p = s.proposals.iter().find(|p| p.act == zed).unwrap();
    assert_eq!(p.state, group::State::NotInEffect(group::Why::NotMember));
    let lend = sams_lend();
    let states = group_state(s);
    let w = door::walk(&lend, &states, &sent("kim", SET, Some(200), "g1"));
    let said = door::Unbound {
        group: "g1".into(),
        act: zed.clone(),
        part: Part::Seat,
        why: Unenforced::NotMember,
    };
    assert!(w.said.contains(&said), "{w:?}");
    let guest = Sent {
        comes: Comes::Guest,
        ..sent("zed", SET, Some(200), "g1")
    };
    assert_eq!(verdict(&lend, &states, &guest), k::Decision::Refused);
}

/// Each rule that binds on a lend says why, so a page can mark it: the group's door and turns are its own, a job binds
/// because the lend gives who may ask, and a rule naming only some members because the owner said yes to it.
#[test]
fn each_rule_that_binds_says_why() {
    let (mut h, job, seat) = makerspace();
    let limit = Value::Limit(Limit {
        thing: Some(printer()),
        no_guests: true,
        members: Some([key("kim"), key("sam")].into()),
        most: [(
            SET.to_string(),
            Amount {
                value: 250,
                unit: "celsius".into(),
            },
        )]
        .into(),
        ..Limit::default()
    });
    let limit = h.propose(None, limit, 1300, "bo");
    h.yeses(&limit, 1301, &["kim", "ana"]);
    let lend = sams_lend();
    let kim = sent("kim", SET, Some(240), "g1");
    let bound = |w: &door::Walk| -> BTreeSet<(String, Part, Because)> {
        (w.bound.iter())
            .map(|b| (b.act.clone(), b.part, b.because))
            .collect()
    };
    let w = door::walk(&lend, &group_state(h.state(2000)), &kim);
    let mut want: BTreeSet<(String, Part, Because)> = [
        (limit.clone(), Part::NoGuests, Because::Door),
        (limit.clone(), Part::Most, Because::Turns),
        (job.clone(), Part::Job, Because::Given),
        (seat.clone(), Part::Seat, Because::Given),
    ]
    .into();
    assert_eq!(bound(&w), want);
    assert!(
        w.said
            .iter()
            .any(|u| u.act == limit && u.part == Part::Members)
    );
    // Sam says yes to it: who may use his printer among the group's members now binds, by his yes.
    h.yes(&limit, 2100, "sam");
    let w = door::walk(&lend, &group_state(h.state(2200)), &kim);
    want.insert((limit.clone(), Part::Members, Because::OwnersYes));
    assert_eq!(bound(&w), want);
    assert!(w.said.is_empty(), "{w:?}");
}

/// The robotics club: a school lends its printer; printing needs the school's yes (a teacher's, in its commands room)
/// and the club's (by most of it). Projects are a command's key: the arm is project 7, the gripper 8.
mod robotics {
    use super::*;

    pub const ARM: i64 = 7;
    pub const GRIPPER: i64 = 8;

    pub fn lend() -> Lend {
        let ops = BTreeMap::from([(
            "print".to_string(),
            Declared::Amount {
                unit: "project".into(),
                most: None,
            },
        )]);
        Lend {
            lender: key("school"),
            resource: "printer".into(),
            offer: Offer {
                thing: printer(),
                at_once: None,
                guests: false,
                ops,
            },
            requires: ["school".to_string(), "club".to_string()].into(),
            narrows: BTreeSet::new(),
            gives: BTreeMap::new(),
        }
    }

    pub fn approval(project: i64) -> Value {
        Value::Command(Command {
            key: Some(Key {
                max: project,
                min: project,
                name: "project".into(),
                unit: "project".into(),
            }),
            lender: key("school"),
            names: vec![],
            people: [key("kim")].into(),
            resource: "printer".into(),
            v: 1,
            verb: "print".into(),
        })
    }

    /// The school's lend's approval of `project` put to `h`'s commands room at `at`.
    pub fn put(h: &mut House, project: i64, at: i64) -> String {
        let id = h.propose(Some(COMMANDS), approval(project), at, "school");
        h.place(&id, COMMANDS, at, "school");
        id
    }

    /// The school: its lending account and Tess, a teacher, whose yes alone decides its commands room.
    pub fn school() -> House {
        let mut h = House::new(&["school", "tess"]);
        h.adopt(
            COMMANDS,
            json!({"rule":"joint","holders":[format!("human:{}", key("tess"))]}),
            1100,
            "school",
        );
        h
    }

    /// The club: the school's lending account and five students, deciding its commands by most of them.
    pub fn club() -> House {
        let mut h = House::new(&["school", "kim", "ana", "bo", "cy", "dee"]);
        h.adopt(COMMANDS, json!({"rule":"majority"}), 1100, "school");
        h
    }

    pub fn kims(project: i64) -> Sent {
        Sent {
            person: key("kim"),
            principal: principal("kim"),
            comes: Comes::Member,
            verb: "print".into(),
            amount: Some(Stated {
                name: "project".into(),
                unit: "project".into(),
                value: project,
            }),
            using: Using::default(),
            jobs: vec![],
        }
    }

    pub fn states(school: &House, club: &House, at: i64) -> BTreeMap<String, GroupState> {
        BTreeMap::from([
            ("school".to_string(), school.state(at)),
            ("club".to_string(), club.state(at)),
        ])
    }

    pub fn commands(group: &str) -> Holder {
        Holder::Group {
            group: group.into(),
            room: Some(COMMANDS.into()),
        }
    }
}

/// Both must agree: Tess's yes and the club's carry Kim's arm; either alone does not, and what is missing names the one
/// that hasn't.
#[test]
fn the_school_and_the_club_must_both_agree() {
    use robotics::*;
    let (mut school, mut club) = (robotics::school(), robotics::club());
    let s = put(&mut school, ARM, 2000);
    let c = put(&mut club, ARM, 2000);
    club.yeses(&c, 2001, &["kim", "ana", "bo"]);
    club.answer(&c, false, 2002, "cy");
    club.answer(&c, false, 2003, "dee");
    // The club has said yes, the school not yet.
    let w = door::walk(&lend(), &states(&school, &club, 3000), &kims(ARM));
    let missing = Missing {
        refused: Refused::Unapproved,
        holder: commands("school"),
    };
    assert_eq!(w.missing, vec![missing]);
    assert!(matches!(&w.groups["club"], Answer::Yes { by, .. } if *by == vec![c.clone()]));
    assert_eq!(
        verdict(&lend(), &states(&school, &club, 3000), &kims(ARM)),
        k::Decision::Refused
    );
    school.yes(&s, 3100, "tess");
    let both = states(&school, &club, 4000);
    assert_eq!(verdict(&lend(), &both, &kims(ARM)), k::Decision::Permitted);
}

/// Even a unanimous club can't override the school's no.
#[test]
fn a_unanimous_club_cannot_override_the_schools_refusal() {
    use robotics::*;
    let (mut school, mut club) = (robotics::school(), robotics::club());
    let s = put(&mut school, ARM, 2000);
    school.answer(&s, false, 2001, "tess");
    let c = put(&mut club, ARM, 2000);
    club.yeses(&c, 2001, &["kim", "ana", "bo", "cy", "dee"]);
    let all = states(&school, &club, 3000);
    let w = door::walk(&lend(), &all, &kims(ARM));
    assert!(matches!(w.groups["club"], Answer::Yes { .. }));
    let missing = Missing {
        refused: Refused::Unapproved,
        holder: commands("school"),
    };
    assert_eq!(w.missing, vec![missing]);
    assert_eq!(verdict(&lend(), &all, &kims(ARM)), k::Decision::Refused);
}

/// The teacher can't turn a losing club vote into a win: her yes, written into the club's record, is no club member's.
#[test]
fn a_teacher_cannot_turn_a_losing_club_vote_into_a_win() {
    use robotics::*;
    let (mut school, mut club) = (robotics::school(), robotics::club());
    let s = put(&mut school, ARM, 2000);
    school.yes(&s, 2001, "tess");
    let c = put(&mut club, ARM, 2000);
    club.yeses(&c, 2001, &["kim", "ana"]);
    for no in ["bo", "cy", "dee"] {
        club.answer(&c, false, 2002, no);
    }
    club.yes(&c, 2003, "tess");
    let all = states(&school, &club, 3000);
    let w = door::walk(&lend(), &all, &kims(ARM));
    assert!(matches!(w.groups["school"], Answer::Yes { .. }));
    let missing = Missing {
        refused: Refused::Unapproved,
        holder: commands("club"),
    };
    assert_eq!(w.missing, vec![missing]);
    assert_eq!(verdict(&lend(), &all, &kims(ARM)), k::Decision::Refused);
}

/// An approval for another project can't fill the gap: the club approved the gripper, the school the arm.
#[test]
fn an_approval_for_another_project_does_not_fill_the_gap() {
    use robotics::*;
    let (mut school, mut club) = (robotics::school(), robotics::club());
    let s = put(&mut school, ARM, 2000);
    school.yes(&s, 2001, "tess");
    let c = put(&mut club, GRIPPER, 2000);
    club.yeses(&c, 2001, &["kim", "ana", "bo"]);
    let all = states(&school, &club, 3000);
    assert_eq!(verdict(&lend(), &all, &kims(ARM)), k::Decision::Refused);
    let w = door::walk(&lend(), &all, &kims(ARM));
    let missing = Missing {
        refused: Refused::Unapproved,
        holder: commands("club"),
    };
    assert_eq!(w.missing, vec![missing]);
    // And the gripper has the club's yes but not the school's.
    let w = door::walk(&lend(), &all, &kims(GRIPPER));
    let missing = Missing {
        refused: Refused::Unapproved,
        holder: commands("school"),
    };
    assert_eq!(w.missing, vec![missing]);
}

/// The club changes how it decides: by its own rule its commands room is now Dee's yes, an elected safety officer's. The
/// school's question is the same lend, the school's record the same bytes; Dee's yes alone now carries the club's
/// answer, and with the school's yes Kim prints. Change the club's answer alone and permission changes.
#[test]
fn the_club_changes_how_it_decides_and_the_schools_question_is_unchanged() {
    use robotics::*;
    let (mut school, mut club) = (robotics::school(), robotics::club());
    let s = put(&mut school, ARM, 2000);
    school.yes(&s, 2001, "tess");
    club.adopt(
        COMMANDS,
        json!({"rule":"joint","holders":[format!("human:{}", key("dee"))]}),
        2100,
        "kim",
    );
    let c = put(&mut club, ARM, 2300);
    // Most of the club says yes, but the room is Dee's now.
    club.yeses(&c, 2301, &["kim", "ana", "bo"]);
    let before = states(&school, &club, 2400);
    assert_eq!(verdict(&lend(), &before, &kims(ARM)), k::Decision::Refused);
    club.yes(&c, 2500, "dee");
    let after = states(&school, &club, 2600);
    assert_eq!(after["school"].evidence, before["school"].evidence);
    assert_eq!(verdict(&lend(), &after, &kims(ARM)), k::Decision::Permitted);
    // Dee withdraws the approval by the room's procedure: the school still says yes, and Kim is refused.
    let gone = club.retract(&c, 2700, "dee");
    club.place(&gone, COMMANDS, 2700, "dee");
    let withdrawn = states(&school, &club, 2800);
    assert_eq!(withdrawn["school"].evidence, before["school"].evidence);
    assert_eq!(
        verdict(&lend(), &withdrawn, &kims(ARM)),
        k::Decision::Refused
    );
}

/// On a page, an amount whose key it doesn't name covers no keyed approval: absence is never a yes.
#[test]
fn a_keyed_approval_covers_only_the_key_it_names() {
    use robotics::*;
    let mut school = robotics::school();
    let s = put(&mut school, ARM, 2000);
    school.yes(&s, 2001, "tess");
    let at = 3000;
    let state = school.state(at);
    let lend = lend();
    let mut use_ = Use {
        who: Who::Member(key("kim")),
        thing: printer(),
        jobs: Vec::<Active>::new(),
        op: Some(Asked {
            op: "print".into(),
            amount: Some(Amount {
                value: ARM,
                unit: "project".into(),
            }),
            key: Some("project".into()),
        }),
    };
    assert!(matches!(
        group::check_lend(&state, &lend, "school", &use_),
        Decision::Permit { .. }
    ));
    use_.op.as_mut().unwrap().key = None;
    assert_eq!(
        group::check_lend(&state, &lend, "school", &use_),
        Decision::Refused {
            reason: Reason::Unapproved,
            instead: None
        }
    );
}

/// The one walk is what a page calls over JSON, and what it gets back is plain data.
#[test]
fn the_walk_is_plain_data_over_json() {
    let (h, _, _) = makerspace();
    let states = group_state(h.state(2000));
    let sent = sent("bo", SET, Some(240), "g1");
    let call = json!({"walk": {"lend": sams_lend(), "states": states, "sent": sent}});
    let out: serde_json::Value =
        serde_json::from_str(&group::group_json(&call.to_string())).unwrap();
    let back: door::Walk = serde_json::from_value(out["ok"].clone()).unwrap();
    assert_eq!(back, door::walk(&sams_lend(), &states, &sent));
    assert_eq!(out["ok"]["missing"][0]["holder"]["holder"], "group");
}

/// Who decides each part of a lend, from the lend alone, before any rule exists: Sam his offer, and members at once,
/// which his lend keeps; Makerspace its door, its turns, and who may set the temperature, which the lend gives it. A
/// lend that requires the club gives it its jobs and the approval of each command, in its commands room.
#[test]
fn who_decides_each_part_of_a_lend_is_said_before_any_rule() {
    let sam = || Holder::Owner { key: key("sam") };
    let group = |g: &str, room: Option<&str>| Holder::Group {
        group: g.into(),
        room: room.map(String::from),
    };
    let offer = |part| Decides {
        question: Question::Offer { part },
        holder: sam(),
        because: None,
    };
    let rule = |g: &str, kind, comes, holder, because| Decides {
        question: Question::Rule {
            group: g.into(),
            kind,
            comes,
        },
        holder,
        because,
    };
    let g1 = || group("g1", None);
    let mut said = vec![
        offer(Offered::Guests),
        offer(Offered::Action),
        offer(Offered::Most),
        offer(Offered::AtOnce),
        rule("g1", Kind::NoGuests, None, g1(), Some(Because::Door)),
        rule(
            "g1",
            Kind::AtOnce,
            Some(Comes::Guest),
            g1(),
            Some(Because::Door),
        ),
        rule("g1", Kind::AtOnce, Some(Comes::Member), sam(), None),
        rule("g1", Kind::Most, None, g1(), Some(Because::Turns)),
        rule("g1", Kind::Members, None, sam(), None),
        rule("g1", Kind::Sanction, None, sam(), None),
        rule("g1", Kind::Job, None, g1(), Some(Because::Given)),
    ];
    assert_eq!(door::decides(&sams_lend()), said);
    // The walk says it too, on a group with no rule at all.
    let h = House::new(&["sam", "kim", "bo", "ana"]);
    let w = door::walk(
        &sams_lend(),
        &group_state(h.state(2000)),
        &sent("kim", SET, Some(240), "g1"),
    );
    assert_eq!(w.decides, said);

    // Required, the club decides who may ask an action, and each command's approval; an act given is the club's too.
    let mut lend = sams_lend();
    lend.requires = ["g1".to_string()].into();
    lend.gives.get_mut("g1").unwrap().kinds.clear();
    lend.gives.get_mut("g1").unwrap().acts = ["can-x".to_string()].into();
    said[10] = rule("g1", Kind::Job, None, g1(), Some(Because::Required));
    said.extend([
        Decides {
            question: Question::Act {
                group: "g1".into(),
                act: "can-x".into(),
            },
            holder: g1(),
            because: Some(Because::Given),
        },
        Decides {
            question: Question::Approval { group: "g1".into() },
            holder: group("g1", Some(COMMANDS)),
            because: Some(Because::Required),
        },
    ]);
    assert_eq!(door::decides(&lend), said);
}

/// A seat ends when its member leaves and isn't restored when they come back: giving it again is the group's yes, and
/// nobody gave that one. Kim leaves Makerspace, is let back in, and is refused on her old seat until the group seats
/// her again; what she set while she held it stands.
#[test]
fn a_seat_ends_when_its_member_leaves_and_is_not_restored_on_return() {
    let (mut h, job, seat) = makerspace();
    let lend = sams_lend();
    let kim = sent("kim", SET, Some(240), "g1");
    let ended = Refused::Unseated {
        jobs: [job.clone()].into(),
        reason: Reason::Withdrawn,
    };
    let refused = |s: &GroupState| {
        let states = group_state(s.clone());
        let w = door::walk(&lend, &states, &kim);
        assert_eq!(
            w.groups["g1"],
            Answer::No {
                why: [ended.clone()].into()
            }
        );
        assert_eq!(verdict(&lend, &states, &kim), k::Decision::Refused);
        let held = s.views[0].settings.iter().find(|h| h.act == seat).unwrap();
        assert_eq!(held.standing, group::Standing::Ended);
    };
    let back = left(&h, "kim", 3000).back("kim", 3500);
    refused(&back.state(4000));
    // The group seats her again: from its yes, she may set the temperature.
    let again = Value::Seat(Seat {
        job: job.clone(),
        member: key("kim"),
    });
    let again = h.propose(None, again, 4100, "ana");
    h.yeses(&again, 4101, &["bo", "sam"]);
    let back = left(&h, "kim", 3000).back("kim", 3500);
    let s = back.state(5000);
    let states = group_state(s.clone());
    assert_eq!(verdict(&lend, &states, &kim), k::Decision::Permitted);
    let held = |act: &str| {
        s.views[0]
            .settings
            .iter()
            .find(|h| h.act == act)
            .unwrap()
            .standing
    };
    assert_eq!(
        (held(&seat), held(&again)),
        (group::Standing::Ended, group::Standing::In)
    );
}

/// The Lab: a room inside Makerspace that Kim holds, deciding by one holder's yes, as the house agreed.
const LAB: &str = "house.lab";

/// Makerspace, with the Lab given to Kim by the house's procedure.
fn department() -> (House, String) {
    let (mut h, job, _) = makerspace();
    h.adopt(LAB, json!({"rule":"standing"}), 1400, "ana");
    let lab = h.grant(LAB, "kim", 1410, "ana");
    h.yeses(&lab, 1411, &["bo", "sam"]);
    (h, job)
}

/// The house hands `kinds` of question about the printer to the Lab, by its own procedure, at `at`.
fn delegate(h: &mut House, kinds: &[Kind], at: i64) -> String {
    let d = Value::Delegates(Delegates {
        thing: printer(),
        kinds: kinds.iter().copied().collect(),
        room: group::Room::new(LAB).unwrap(),
    });
    let d = h.propose(None, d, at, "ana");
    h.yeses(&d, at + 1, &["bo", "sam"]);
    d
}

/// The most the temperature may be set to, put in `room` (none: the house's main one).
fn hottest(h: &mut House, room: Option<&str>, celsius: i64, at: i64) -> String {
    let most = Value::Limit(Limit {
        thing: Some(printer()),
        most: [(
            SET.to_string(),
            Amount {
                value: celsius,
                unit: "celsius".into(),
            },
        )]
        .into(),
        ..Limit::default()
    });
    let id = h.propose(room, most, at, "kim");
    if room.is_none() {
        h.yeses(&id, at + 1, &["bo", "ana"]);
    }
    id
}

/// Each part said, never enforced, by act: its part and why.
fn said_of(w: &door::Walk) -> BTreeSet<(String, Part, Unenforced)> {
    (w.said.iter())
        .map(|u| (u.act.clone(), u.part, u.why))
        .collect()
}

/// The house hands the Lab its turns on the printer: the Lab's most binds, and a refusal names the Lab's room as who
/// decides it, as the walk's "who decides" does.
#[test]
fn a_labs_rule_within_what_the_house_handed_it_binds() {
    let (mut h, _) = department();
    delegate(&mut h, &[Kind::Most], 1500);
    let lab = hottest(&mut h, Some(LAB), 200, 1600);
    let s = h.state(2000);
    let states = group_state(s.clone());
    let lend = sams_lend();
    let hot = sent("kim", SET, Some(220), "g1");
    let w = door::walk(&lend, &states, &hot);
    let over = Refused::Setting {
        act: lab.clone(),
        part: Part::Most,
    };
    let room = Holder::Group {
        group: "g1".into(),
        room: Some(LAB.into()),
    };
    assert_eq!(
        w.missing,
        vec![Missing {
            refused: over,
            holder: room.clone()
        }]
    );
    assert!(
        w.bound
            .iter()
            .any(|b| b.act == lab && b.because == Because::Delegated),
        "{w:?}"
    );
    assert_eq!(verdict(&lend, &states, &hot), k::Decision::Refused);
    let cool = sent("kim", SET, Some(180), "g1");
    assert_eq!(verdict(&lend, &states, &cool), k::Decision::Permitted);
    let turns = (w.decides.iter())
        .find(|d| {
            matches!(
                &d.question,
                Question::Rule {
                    kind: Kind::Most,
                    ..
                }
            )
        })
        .unwrap();
    assert_eq!(
        (&turns.holder, turns.because),
        (&room, Some(Because::Delegated))
    );
}

/// The house hands the Lab its turns: a most the Shop beside it puts after, in a room the handing never reaches, is
/// said, never enforced, and 220 °C goes through.
#[test]
fn a_rule_from_a_room_beside_the_one_handed_the_question_is_said() {
    let (mut h, _) = department();
    h.adopt("house.shop", json!({"rule":"standing"}), 1420, "ana");
    let shop = h.grant("house.shop", "bo", 1430, "ana");
    h.yeses(&shop, 1431, &["kim", "sam"]);
    delegate(&mut h, &[Kind::Most], 1500);
    let most = Value::Limit(Limit {
        thing: Some(printer()),
        most: [(
            SET.to_string(),
            Amount {
                value: 200,
                unit: "celsius".into(),
            },
        )]
        .into(),
        ..Limit::default()
    });
    let beside = h.propose(Some("house.shop"), most, 1600, "bo");
    let states = group_state(h.state(2000));
    let hot = sent("kim", SET, Some(220), "g1");
    let w = door::walk(&sams_lend(), &states, &hot);
    let other = (beside.clone(), Part::Most, Unenforced::OtherRoom);
    assert!(said_of(&w).contains(&other), "{w:?}");
    assert!(w.bound.iter().all(|b| b.act != beside), "{w:?}");
    assert_eq!(verdict(&sams_lend(), &states, &hot), k::Decision::Permitted);
}

/// What the house didn't hand the Lab stays the house's: the Lab's own no-guests rule is said, never enforced, and who
/// decides it is the house's main room, even after the Lab hands it to itself; while the Lab holds the turns, a most
/// the house puts after is said too.
#[test]
fn a_labs_rule_beyond_what_the_house_handed_it_is_said_naming_the_house() {
    let (mut h, _) = department();
    delegate(&mut h, &[Kind::Most], 1500);
    // The Lab handing itself the door hands it nothing: only the house, from above, hands its questions on.
    let itself = Value::Delegates(Delegates {
        thing: printer(),
        kinds: [Kind::NoGuests].into(),
        room: group::Room::new(LAB).unwrap(),
    });
    let itself = h.propose(Some(LAB), itself, 1550, "kim");
    let closed = Value::Limit(Limit {
        thing: Some(printer()),
        no_guests: true,
        ..Limit::default()
    });
    let closed = h.propose(Some(LAB), closed, 1600, "kim");
    let house = hottest(&mut h, None, 150, 1700);
    let states = group_state(h.state(2000));
    let w = door::walk(&sams_lend(), &states, &sent("kim", SET, Some(220), "g1"));
    assert!(matches!(w.groups["g1"], Answer::Yes { .. }), "{w:?}");
    let want = [
        (itself, Part::Delegates, Unenforced::OtherRoom),
        (closed, Part::NoGuests, Unenforced::OtherRoom),
        (house, Part::Most, Unenforced::OtherRoom),
    ];
    assert_eq!(said_of(&w), want.into());
    let door = (w.decides.iter())
        .find(|d| {
            matches!(
                &d.question,
                Question::Rule {
                    kind: Kind::NoGuests,
                    ..
                }
            )
        })
        .unwrap();
    let main = Holder::Group {
        group: "g1".into(),
        room: None,
    };
    assert_eq!(door.holder, main);
}

/// The kernel's verdict on the door's question, at the moment `s` was read.
fn at_cut(lend: &Lend, s: GroupState, ask: &Sent) -> k::Decision {
    let at = s.at;
    let d = door::door(lend, &group_state(s), ask, at).unwrap();
    k::inspect(&d.basis, &d.effect, &k::Evidence::default()).decision
}

/// A most the Lab put at 1450, before the house handed it anything, bound as the house's and binds still: a handing at
/// 1500, of the door or of the turns, reaches only what is put from then, and taking it back changes nothing either.
#[test]
fn a_handing_reaches_only_what_is_put_from_when_it_holds() {
    for kind in [Kind::NoGuests, Kind::Most] {
        for back in [false, true] {
            let (mut h, _) = department();
            let lab = hottest(&mut h, Some(LAB), 200, 1450);
            let hot = sent("kim", SET, Some(220), "g1");
            let refused = |h: &House, at| at_cut(&sams_lend(), h.state(at), &hot);
            assert_eq!(
                refused(&h, 1460),
                k::Decision::Refused,
                "{kind:?}: before any handing"
            );
            let d = delegate(&mut h, &[kind], 1500);
            if back {
                let undo = h.retract(&d, 1700, "ana");
                h.yeses(&undo, 1701, &["bo", "sam"]);
            }
            for at in [1502, 2000] {
                let why = format!("{kind:?}, taken back {back}, at {at}");
                assert_eq!(refused(&h, at), k::Decision::Refused, "{why}");
                let ask = asked("kim", SET, Some(220), printer());
                assert!(
                    page(&h.state(at), &sams_lend(), &ask).is_err(),
                    "{why}: on the page"
                );
            }
            let w = door::walk(&sams_lend(), &group_state(h.state(2000)), &hot);
            assert!(w.said.iter().all(|u| u.act != lab), "{kind:?}: {w:?}");
        }
    }
}

/// The house takes the turns back: what the Lab decided while it held them stands, and binds; what it decides after is
/// said, never enforced, and the question is the house's again.
#[test]
fn taking_back_what_the_house_handed_the_lab_ends_its_power_not_its_decisions() {
    let (mut h, _) = department();
    let d = delegate(&mut h, &[Kind::Most], 1500);
    let before = hottest(&mut h, Some(LAB), 200, 1600);
    let back = h.retract(&d, 1700, "ana");
    h.yeses(&back, 1701, &["bo", "sam"]);
    let after = hottest(&mut h, Some(LAB), 150, 1800);
    let states = group_state(h.state(2000));
    let lend = sams_lend();
    let w = door::walk(&lend, &states, &sent("kim", SET, Some(180), "g1"));
    assert!(matches!(w.groups["g1"], Answer::Yes { .. }), "{w:?}");
    assert_eq!(
        said_of(&w),
        [(after, Part::Most, Unenforced::OtherRoom)].into()
    );
    let hot = sent("kim", SET, Some(220), "g1");
    let w = door::walk(&lend, &states, &hot);
    let stands = Refused::Setting {
        act: before,
        part: Part::Most,
    };
    assert_eq!(
        w.groups["g1"],
        Answer::No {
            why: [stands].into()
        }
    );
    let turns = (w.decides.iter())
        .find(|d| {
            matches!(
                &d.question,
                Question::Rule {
                    kind: Kind::Most,
                    ..
                }
            )
        })
        .unwrap();
    let main = Holder::Group {
        group: "g1".into(),
        room: None,
    };
    assert_eq!(
        (&turns.holder, turns.because),
        (&main, Some(Because::Turns))
    );
}

/// The house can hand on only what it decides itself: Sam's lend gives it no say over which members may use the
/// printer, so handing that to the Lab hands nothing. The handing is said, never enforced, and the Lab's rule on it is
/// Sam's question still.
#[test]
fn the_house_cannot_hand_the_lab_what_the_lend_never_gave_it() {
    let (mut h, _) = department();
    let d = delegate(&mut h, &[Kind::Members], 1500);
    let only = Value::Limit(Limit {
        thing: Some(printer()),
        members: Some([key("kim")].into()),
        ..Limit::default()
    });
    let only = h.propose(Some(LAB), only, 1600, "kim");
    let states = group_state(h.state(2000));
    let w = door::walk(&sams_lend(), &states, &sent("bo", SET, Some(220), "g1"));
    let want = [
        (d, Part::Delegates, Unenforced::NotGiven),
        (only, Part::Members, Unenforced::NotGiven),
    ];
    assert_eq!(said_of(&w), want.into());
    let members = (w.decides.iter())
        .find(|d| {
            matches!(
                &d.question,
                Question::Rule {
                    kind: Kind::Members,
                    ..
                }
            )
        })
        .unwrap();
    assert_eq!(members.holder, Holder::Owner { key: key("sam") });
}

/// A handing names its room as canon names one: a room canon can't name is no room, so the handing can't be followed
/// and hands nothing. The Lab's most stays the house's turns, as with no handing at all.
#[test]
fn a_handing_to_a_room_canon_cannot_name_hands_nothing() {
    let (mut h, _) = department();
    let d = group::Setting {
        scope: None,
        value: Value::Delegates(Delegates {
            thing: printer(),
            kinds: [Kind::Most].into(),
            room: group::Room::new(LAB).unwrap(),
        }),
    };
    let text = d
        .text()
        .replace(r#""room":"house.lab""#, r#""room":"house..lab""#);
    assert_ne!(text, d.text(), "the room is renamed");
    let d = h.put(json!({"op":"assert","text":text}), 1500, "ana");
    h.yeses(&d, 1501, &["bo", "sam"]);
    let lab = hottest(&mut h, Some(LAB), 200, 1600);
    let s = h.state(2000);
    let p = s.proposals.iter().find(|p| p.act == d).unwrap();
    assert_eq!(p.state, group::State::Unfollowable);
    let states = group_state(s);
    let w = door::walk(&sams_lend(), &states, &sent("kim", SET, Some(220), "g1"));
    assert!(said_of(&w).is_empty(), "{:?}", said_of(&w));
    let over = Refused::Setting {
        act: lab,
        part: Part::Most,
    };
    assert!(
        w.missing.iter().any(|m| m.refused == over),
        "{:?}",
        w.missing
    );
}

/// Sam's command to set the printer, put to the commands room by his placing it there; placed at once in another room
/// too, it is in no one room, and neither the page nor the door lets Kim use it, however the room answers.
#[test]
fn no_command_without_a_unique_initial_room() {
    let mut lend = sams_lend();
    lend.requires = std::mem::take(&mut lend.narrows);
    let mut request = sent("kim", SET, Some(240), "g1");
    request.amount.as_mut().unwrap().name = "celsius".into();
    let mut view = asked("kim", SET, Some(240), printer());
    view.op.as_mut().unwrap().key = Some("celsius".into());
    // The kernel's verdict on the door's question, at the moment `s` was read.
    let at_door = |s: GroupState| {
        let at = s.at;
        let d = door::door(&lend, &group_state(s), &request, at).unwrap();
        k::inspect(&d.basis, &d.effect, &k::Evidence::default()).decision
    };
    let mut let_in = vec![];
    for other in [
        None,
        Some("house.a"),
        Some("house.b"),
        Some("house.c"),
        Some("house.d"),
    ]
    .into_iter()
    .chain(["house.e", "house.f", "house.g", "house.h"].map(Some))
    {
        let mut h = House::new(&["sam", "kim", "bo"]);
        h.adopt(COMMANDS, json!({"rule":"majority"}), 1050, "sam");
        let c = Command {
            v: 1,
            lender: key("sam"),
            resource: "printer".into(),
            verb: SET.into(),
            names: vec![],
            key: Some(Key {
                name: "celsius".into(),
                unit: "celsius".into(),
                min: 0,
                max: 260,
            }),
            people: [key("kim")].into(),
        };
        let p = h.propose(Some(COMMANDS), Value::Command(c), 1300, "sam");
        h.place(&p, COMMANDS, 1300, "sam");
        if let Some(room) = other {
            h.place(&p, room, 1300, "sam");
        }
        h.yes(&p, 1301, "bo");
        let state = h.state(1301);
        let shown = page(&state, &lend, &view).is_ok();
        let passed = at_door(state) == k::Decision::Permitted;
        match other {
            None => {
                assert!(
                    shown && passed,
                    "placed in the one room with a majority, it works"
                );
                assert!(page(&h.state(1300), &lend, &view).is_err());
                assert_ne!(at_door(h.state(1300)), k::Decision::Permitted);
            }
            Some(room) if shown || passed => let_in.push((room, shown, passed)),
            Some(_) => {}
        }
    }
    assert_eq!(let_in, vec![], "(room, on the page, at the door)");
}

/// Kim's seat as an operator, read two ways: the record can't tell which of two appointments made it. Each reading alone
/// lets her set the printer; the two together disagree on why, so neither the page nor the door lets her in on them.
#[test]
fn two_different_appointments_for_the_same_person() {
    let mut h = House::new(&["kim"]);
    let job = h.propose(
        None,
        Value::Job(Job {
            thing: Some(printer()),
            name: "operators".into(),
            may: [SET.to_string()].into(),
            starts: Starts::OnDecision,
            takes: Takes::Held,
        }),
        1100,
        "kim",
    );
    let seat = Value::Seat(Seat {
        job,
        member: key("kim"),
    });
    let mut choices = Vec::new();
    for t in [1200, 1300] {
        h.propose(None, seat.clone(), t, "kim");
        choices.push(h.acts.pop().unwrap());
    }
    let mut lend = sams_lend();
    lend.requires = std::mem::take(&mut lend.narrows);
    let query = asked("kim", SET, Some(240), printer());
    let ask = sent("kim", SET, Some(240), "g1");
    let read = |alts: Vec<Act>| {
        let slice = Slice {
            members: h.members(),
            acts: h.acts.clone(),
            complete: true,
            unsure: vec![alts],
        };
        group::fold_slice(&slice, 2000)
    };
    // The kernel's verdict on the door's question, at the moment `s` was read.
    let at_door = |s: GroupState| {
        let at = s.at;
        let d = door::door(&lend, &group_state(s), &ask, at).unwrap();
        k::inspect(&d.basis, &d.effect, &k::Evidence::default()).decision
    };
    for option in &choices {
        let one = read(vec![option.clone()]);
        assert!(page(&one, &lend, &query).is_ok());
        assert_eq!(at_door(one), k::Decision::Permitted);
    }
    let s = read(choices);
    assert_eq!(s.views.len(), 2);
    assert!(page(&s, &lend, &query).is_err());
    assert_ne!(
        at_door(s),
        k::Decision::Permitted,
        "the door lets her in on an unsure reading"
    );
}
