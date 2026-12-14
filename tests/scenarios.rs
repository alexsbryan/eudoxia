//! The library's model, told as stories that run end to end.
//!
//! An agent holds nothing but a note, and a lock checks the note against the
//! house's book at the moment of use. Then a bad act is one of three things:
//! the rules did not allow it, and the lock stops it; the rules allowed it and
//! were wrong, so the house changes the book and the answer changes from then
//! on; or the rules allowed it, were right, and the holder still chose badly,
//! and then the loss is never more than the note allows and every act leaves a
//! receipt.
//!
//! Every ask goes through `with_resource` to a small in-memory resource that
//! records what it performed (`scenario/mod.rs`). Each sweep holds the library
//! to a plain model that calls none of its code (`scenario/model.rs`), over a
//! complete small grid. Each story ends with a check by someone who was not
//! there: `checked`. Each law the library enforces has a compiled fault plant
//! in scripts/check_extensions.py that must turn its story red.
//!
//! Each hard story carries a verdict on its first comment line. HOLDS: the
//! library enforces it. LIMIT: the library does not promise it, and the story
//! pins what happens and whose job the rest is, by its item in docs/PROOFS.md.
//! A story this API cannot tell has no test here.
mod profiles;
mod scenario;
use eudoxia::{Decision, DecisionRecord, Evidence, ReplayError, Request};
use scenario::*;
use std::collections::BTreeMap;

// A day is one tick; a window ends as its last day begins.
const MONDAY: i64 = 1;
const TUESDAY: i64 = 2;
const WEDNESDAY: i64 = 3;
const THURSDAY: i64 = 4;
const FRIDAY: i64 = 5;
const NEXT_MONDAY: i64 = 8;
const NEXT_MONTH: i64 = 31;

fn names(of: &[&str]) -> std::collections::BTreeSet<String> {
    of.iter().map(|n| n.to_string()).collect()
}
/// What the resource reports was used of a quantity, over everything it did.
fn used(house: &House, what: &str) -> i64 {
    let done = house.done.borrow();
    done.iter().filter_map(|d| d.used.get(what)).sum()
}

/// Someone who was not there. With only the book, the notes and the logbook,
/// every receipt replays to itself and the plain model gives the same answers.
/// Then the same check is shown catching three lies about this very story.
fn checked(house: &House) {
    assert_eq!(house.audit(), []);
    let unlike = house.disagreements();
    assert!(unlike.is_empty(), "unlike the model: {unlike:?}");
    let (log, done) = (house.log.borrow().clone(), house.done.borrow().clone());
    let said = |e: &Entry| e.record.as_ref().map(|r| r.decision);
    // A receipt edited afterwards to say yes.
    let refused = |e: &Entry| said(e).is_some_and(|d| d != Decision::Permitted);
    if let Some(i) = log.iter().position(refused) {
        let mut edited = log.clone();
        edited[i].record.as_mut().unwrap().decision = Decision::Permitted;
        let caught = house.replays(&edited[i], &edited);
        assert_eq!(caught, Err(ReplayError::JudgmentChanged));
    }
    if let Some(i) = log.iter().position(|e| e.answer.done) {
        // An effect whose receipt is gone.
        let mut torn = log.clone();
        torn[i].record = None;
        let found = house.check(&torn, &done, false);
        assert!(found.iter().any(|f| matches!(f, Finding::NoReceipt(_))));
        // A receipt held up against a book with one more person in a seat.
        let elsewhere = house.copy();
        let ask = &log[i].ask;
        let seat = house.story().rules_for(ask.thing, ask.at.unwrap())[0].seat;
        elsewhere.sits("someone new", seat);
        let caught = elsewhere.replays(&log[i], &log);
        assert_eq!(caught, Err(ReplayError::ContextChanged));
    }
}

/// One effect, as far as a sweep tells two apart: who, what, on what, when, how much.
type Act = (String, String, String, i64, BTreeMap<String, i64>);

/// Every ask of the grid goes the whole way. Then: the library answered each
/// as the plain model does, the effects performed are exactly those the model
/// allows, each has one receipt in which every required seat says yes, and
/// every receipt replays.
fn swept(house: &House, asks: Vec<Ask>) -> BTreeMap<Said, usize> {
    let (asked, performed) = (house.log.borrow().len(), house.done.borrow().len());
    for ask in asks {
        house.turn(ask);
    }
    let unlike = house.disagreements();
    let first = unlike.first();
    assert!(
        first.is_none(),
        "{} unlike the model: {first:?}",
        unlike.len()
    );
    let (story, log, done) = (house.story(), house.log.borrow(), house.done.borrow());
    let opens = |e: &&Entry| model::answer(&story, &e.ask).said == Said::Opens;
    let allowed = log[asked..].iter().filter(opens).map(|e| {
        let stated = e.ask.amounts.iter().map(|(k, v)| (k.to_string(), *v));
        let (who, op, thing) = (e.ask.who.into(), e.ask.op.into(), e.ask.thing.into());
        (who, op, thing, e.ask.at.unwrap(), stated.collect())
    });
    let allowed: Vec<Act> = allowed.collect();
    let did = done[performed..].iter().map(|d| {
        let (who, op, thing) = (d.who.clone(), d.op.clone(), d.thing.clone());
        (who, op, thing, d.at, d.stated.clone())
    });
    let did: Vec<Act> = did.collect();
    assert_eq!(did, allowed);
    assert_eq!(house.check(&log, &done, true), []);
    let mut tally = BTreeMap::new();
    for entry in &log[asked..] {
        *tally.entry(entry.answer.said).or_default() += 1;
    }
    println!("swept {} asks: {tally:?}", log.len() - asked);
    tally
}

// ---- The stories the README tells ----

#[test]
fn the_lock_checks_when_the_handle_turns_so_a_withdrawn_note_stops_opening() {
    let house = House::new();
    house.owns("ada", &["bike"], &["ride"]);
    let note = house.note("ada", "you", terms(&["bike"], &["ride"]));
    let ride = || ask("you", "ride", "bike").showing(note);

    let before = house.on(TUESDAY).turn(ride());
    house.on(WEDNESDAY).withdraw(note);
    let after = house.on(THURSDAY).turn(ride());

    assert!(before.done);
    assert_eq!((after.said, after.done), (Said::Refused, false));
    assert_eq!(house.done.borrow().len(), 1);
    checked(&house);
}

#[test]
fn a_note_opens_exactly_what_it_says_and_an_edited_note_opens_nothing() {
    let house = House::new();
    house.owns("ada", &["ladder", "drill"], &["borrow"]);
    let note = house.note("ada", "you", terms(&["ladder"], &["borrow"]));
    let scribbled = house.edit(note, |says| says.also("drill"));
    house.on(MONDAY);

    assert!(
        house
            .turn(ask("you", "borrow", "ladder").showing(note))
            .done
    );
    let drill = house.turn(ask("you", "borrow", "drill").showing(note));
    assert_eq!(drill.said, Said::Refused);
    // The handwriting is not Ada's, so the note no longer opens even the ladder.
    for thing in ["drill", "ladder"] {
        let forged = house.turn(ask("you", "borrow", thing).showing(scribbled));
        assert_eq!((forged.said, forged.done), (Said::Refused, false));
    }
    let done = house.done.borrow().clone();
    assert_eq!((done.len(), done[0].thing.as_str()), (1, "ladder"));
    checked(&house);
}

#[test]
fn a_note_can_be_passed_on_only_smaller() {
    let house = House::new();
    house.owns("ada", &["bike", "trailer"], &["ride", "sell"]);
    let ride = || terms(&["bike"], &["ride"]).from(MONDAY);
    let yours = house.note("ada", "you", ride().until(FRIDAY).passes(1));
    let friends = house.pass(yours, "friend", ride().until(WEDNESDAY));
    // Each of these claims one thing you never had to give.
    let larger = [
        house.pass(yours, "friend", ride().until(NEXT_MONTH)),
        house.pass(yours, "friend", ride().until(WEDNESDAY).also("trailer")),
        house.pass(yours, "friend", ride().until(WEDNESDAY).and_may("sell")),
        // Passing a note on uses up a pass, so the friend's must have fewer.
        house.pass(yours, "friend", ride().until(WEDNESDAY).passes(1)),
        // And one signed by someone who is not Ada, in Ada's name.
        house.note_as("ada", "mallory", "friend", ride().until(WEDNESDAY)),
    ];
    let asks = |note| ask("friend", "ride", "bike").showing(note);

    assert!(house.on(TUESDAY).turn(asks(friends)).done);
    for note in larger {
        assert_eq!(house.turn(asks(note)).said, Said::Refused);
    }
    assert_eq!(house.on(THURSDAY).turn(asks(friends)).said, Said::Refused);
    assert!(house.turn(ask("you", "ride", "bike").showing(yours)).done);
    checked(&house);

    let grid = Grid::of(&house);
    assert_eq!(grid.len(), 1440);
    let tally = swept(&house, grid.asks());
    assert!(tally[&Said::Opens] > 0 && tally[&Said::Refused] > 0 && tally[&Said::NotYet] > 0);
    // Counted: nobody but you and the friend got anything, and only the bike, to ride.
    for did in house.done.borrow().iter() {
        let until = if did.who == "you" { FRIDAY } else { WEDNESDAY };
        assert!(["you", "friend"].contains(&did.who.as_str()));
        assert_eq!((did.op.as_str(), did.thing.as_str()), ("ride", "bike"));
        assert!(MONDAY <= did.at && did.at < until);
    }
}

/// The shed is Ada's and Bo's together; the bike is Ada's alone.
fn shed() -> (House, NoteId, NoteId) {
    let house = House::decided();
    house.owns("ada", &["shed", "bike"], &["open"]);
    house.owns("bo", &["shed"], &["open"]);
    let adas = house.note(
        "ada",
        "you",
        terms(&["shed", "bike"], &["open"]).until(FRIDAY),
    );
    let bos = house.note("bo", "you", terms(&["shed"], &["open"]).from(TUESDAY));
    (house, adas, bos)
}

#[test]
fn some_doors_need_more_than_one_yes() {
    let (house, adas, bos) = shed();
    // "It's fine, Bo won't mind": Bo's yes, written by Ada.
    let wont_mind = house.note_as("bo", "ada", "you", terms(&["shed"], &["open"]));
    let open = || ask("you", "open", "shed").showing(adas);
    house.on(WEDNESDAY);

    let alone = house.turn(open());
    assert_eq!((alone.said, alone.done), (Said::NotYet, false));
    assert_eq!(alone.seat("ada"), &Voice::Yes);
    let waits_on = Voice::NeedsNote {
        from: names(&["bo"]),
    };
    assert_eq!(alone.seat("bo"), &waits_on);

    assert_eq!(house.turn(open().told_no_by("bo")).said, Said::Refused);
    assert_eq!(house.turn(open().showing(wont_mind)).said, Said::Refused);
    let both = house.turn(open().showing(bos));
    assert!(both.done && both.seats.len() == 2);
    // The bike never needed Bo.
    assert!(house.turn(ask("you", "open", "bike").showing(adas)).done);
    checked(&house);

    let grid = Grid::of(&house);
    assert_eq!(grid.len(), 3 * 2 * 7 * 12);
    let tally = swept(&house, grid.asks());
    assert!(tally[&Said::Opens] > 0 && tally[&Said::Refused] > 0 && tally[&Said::NotYet] > 0);
    for did in house.done.borrow().iter() {
        assert_eq!(did.who, "you");
        assert!(did.thing == "bike" || TUESDAY <= did.at && did.at < FRIDAY);
    }
}

#[test]
fn not_yet_is_an_answer_and_nothing_is_performed() {
    let (house, adas, bos) = shed();
    house.owns("priya", &["groceries"], &["buy"]);
    let buy = terms(&["groceries"], &["buy"]).under("dollars", 80);
    let runners = house.note("priya", "runner", buy);
    house.on(WEDNESDAY);

    // No note in front of either seat: each says whose note it waits on.
    let nothing = house.turn(ask("you", "open", "shed"));
    assert_eq!(nothing.said, Said::NotYet);
    for seat in ["ada", "bo"] {
        let waits_on = Voice::NeedsNote {
            from: names(&[seat]),
        };
        assert_eq!(nothing.seat(seat), &waits_on);
    }
    // A ceiling and no stated amount: the lock will not guess the amount is small.
    let unstated = house.turn(ask("runner", "buy", "groceries").showing(runners));
    assert_eq!(unstated.said, Said::NotYet);
    let needs = Voice::NeedsAmount(names(&["dollars"]));
    assert_eq!(unstated.seat("priya"), &needs);

    assert!(house.done.borrow().is_empty());
    // It was neither a no nor a yes: with what was missing, the same asks open.
    assert!(
        house
            .turn(ask("you", "open", "shed").showing(adas).showing(bos))
            .done
    );
    let stated = ask("runner", "buy", "groceries").stating("dollars", 30);
    assert!(house.turn(stated.showing(runners)).done);
    checked(&house);
}

#[test]
fn a_slip_is_a_receipt_not_a_key() {
    let house = House::new();
    house.owns("ada", &["bike"], &["ride"]);
    let note = house.note("ada", "you", terms(&["bike"], &["ride"]));
    let rode = house
        .on(TUESDAY)
        .turn(ask("you", "ride", "bike").showing(note));
    assert!(rode.done);
    house.on(WEDNESDAY).withdraw(note);

    let slip = house.log.borrow()[0].clone();
    let receipt = slip.record.clone().unwrap();
    let (book, shown) = (house.book("bike", TUESDAY).unwrap(), house.shown(&slip));
    // It replays against the book and the note it was judged on, also once written down.
    assert_eq!(receipt.replay(&book, &shown), Ok(receipt.clone()));
    let written = serde_json::to_string(&receipt).unwrap();
    let read_back: DecisionRecord<Request> = serde_json::from_str(&written).unwrap();
    assert_eq!(read_back.replay(&book, &shown), Ok(receipt.clone()));
    // Not against another day's book, the book after the withdrawal, or other notes.
    let changed = Err(ReplayError::ContextChanged);
    let later = house.book("bike", THURSDAY).unwrap();
    assert_ne!(book.fingerprint(), later.fingerprint());
    assert_eq!(receipt.replay(&later, &shown), changed);
    let same_book_later = book.observed_at(THURSDAY).unwrap();
    assert_eq!(receipt.replay(&same_book_later, &shown), changed);
    assert_eq!(receipt.replay(&book, &Evidence::default()), changed);

    // Waving Tuesday's slip at the door on Thursday opens nothing. The library
    // has no way to turn a record into a permit; as a note it is not Ada's hand.
    let waved = house
        .on(THURSDAY)
        .turn(ask("you", "ride", "bike").waving(0, "ada"));
    assert_eq!((waved.said, waved.done), (Said::Refused, false));
    assert_eq!(house.done.borrow().len(), 1);
    checked(&house);
}

/// "Groceries, under $80, this week", and the runner's helper at $50.
struct Errand {
    house: House,
    runners: NoteId,
    helpers: NoteId,
    greedy: NoteId,
}
fn errand() -> Errand {
    let house = House::new();
    house.owns("priya", &["groceries", "hardware"], &["buy", "refund"]);
    let week = || {
        terms(&["groceries"], &["buy"])
            .from(MONDAY)
            .until(NEXT_MONDAY)
    };
    let runners = house.note("priya", "runner", week().under("dollars", 80).passes(1));
    Errand {
        helpers: house.pass(runners, "helper", week().under("dollars", 50)),
        greedy: house.pass(runners, "helper", week().under("dollars", 100)),
        runners,
        house,
    }
}
fn over(limit: i64) -> Voice {
    Voice::Over {
        what: "dollars".into(),
        limit,
    }
}

#[test]
fn the_errand_runner_buys_groceries_under_80_this_week_and_nothing_else() {
    let Errand {
        house,
        runners,
        helpers,
        greedy,
    } = errand();
    let buys = |who, thing, note, dollars| {
        let asked = ask(who, "buy", thing).stating("dollars", dollars);
        house.turn(asked.showing(note))
    };
    house.on(TUESDAY);

    // The ceiling is inclusive; one over is refused, and the refusal names it.
    assert!(buys("runner", "groceries", runners, 80).done);
    let one_over = buys("runner", "groceries", runners, 81);
    assert_eq!(
        (one_over.said, one_over.seat("priya")),
        (Said::Refused, &over(80))
    );
    let unstated = house.turn(ask("runner", "buy", "groceries").showing(runners));
    assert_eq!(unstated.said, Said::NotYet);
    let another_shop = buys("runner", "hardware", runners, 5);
    assert_eq!(another_shop.said, Said::Refused);

    // Passed on at 50: the helper's ceiling is the lower one, and a note that
    // claims more than the runner had is no note at all.
    assert!(buys("helper", "groceries", helpers, 50).done);
    let sixty = buys("helper", "groceries", helpers, 60);
    assert_eq!(
        (sixty.said, sixty.seat("priya")),
        (Said::Refused, &over(50))
    );
    let wider = buys("helper", "groceries", greedy, 10);
    assert_eq!(
        (wider.said, wider.seat("priya")),
        (Said::Refused, &Voice::No)
    );

    house.on(NEXT_MONDAY);
    assert_eq!(buys("runner", "groceries", runners, 5).said, Said::Refused);
    assert_eq!(used(&house, "dollars"), 80 + 50);
    checked(&house);
}

// The third kind of bad act: the rules allowed it, were right, and the holder
// was talked into trying everything. The loss is counted, and it is the note.
#[test]
fn the_tricked_helper_can_lose_no_more_than_the_note_allows() {
    let Errand { house, .. } = errand();
    let mut grid = Grid::of(&house);
    grid.who.push("a stranger");
    assert_eq!(grid.len(), 4 * 2 * 2 * 6 * 10 * 5);
    let tally = swept(&house, grid.asks());
    assert!(tally[&Said::Opens] > 0 && tally[&Said::Refused] > 0 && tally[&Said::NotYet] > 0);

    let done = house.done.borrow();
    for did in done.iter() {
        let most = if did.who == "runner" { 80 } else { 50 };
        assert!(["runner", "helper"].contains(&did.who.as_str()));
        assert_eq!((did.op.as_str(), did.thing.as_str()), ("buy", "groceries"));
        assert!(MONDAY <= did.at && did.at < NEXT_MONDAY);
        assert!(did.stated["dollars"] <= most);
    }
    // Three days of the week on the grid; five amounts fit the runner, two the helper.
    assert_eq!(done.len(), 3 * 5 + 3 * 2);
}

// What the kernel does: it compares the amount the resource's guard states for
// this one ask with the ceiling (src/derivation.rs, `approve`), and requires
// the request to state exactly what the guard measured (src/context.rs,
// `matches_ingress`). It keeps no total. What is the resource's job: if the
// ceiling is to be a budget, the resource states the running total as the
// amount, and counts what it performs. PROOFS I2; ARCHITECTURE, "A ceiling
// bounds each request: a running total is consumption, which the resource owns."
#[test]
fn a_ceiling_is_per_ask_unless_the_resource_counts() {
    let buy = |house: &House, note, dollars| {
        let asked = ask("runner", "buy", "groceries").stating("dollars", dollars);
        house.on(TUESDAY).turn(asked.showing(note))
    };
    // A drawer that states each purchase alone: three under the ceiling, 150 spent.
    let Errand { house, runners, .. } = errand();
    for _ in 0..3 {
        assert!(buy(&house, runners, 50).done);
    }
    assert_eq!(used(&house, "dollars"), 150);
    checked(&house);

    // A drawer that states the week's total so far: the same ceiling is a budget.
    let Errand { house, runners, .. } = errand();
    house.counts("dollars");
    assert!(buy(&house, runners, 50).done);
    let second = buy(&house, runners, 50);
    assert_eq!(
        (second.said, second.seat("priya")),
        (Said::Refused, &over(80))
    );
    assert!(buy(&house, runners, 30).done);
    assert_eq!(buy(&house, runners, 1).said, Said::Refused);
    assert_eq!(used(&house, "dollars"), 80);
    assert_eq!(house.spent("runner", "groceries", "dollars"), 80);
    checked(&house);
}

// The second kind of bad act: the rule allowed it and the rule was wrong. The
// house writes a new page, and from that moment the same ask gets the new
// answer. With the canon feature the pages are a canon record.
#[test]
fn the_house_changes_the_book_and_the_same_ask_gets_the_new_answer() {
    let house = House::decided();
    let buy = || terms(&["groceries"], &["buy"]);
    house.sits("priya", "treasurer");
    house.rule("treasurer", buy().passes(1));
    let from_priya = house.note_as("treasurer", "priya", "runner", buy());
    let from_bo = house.note_as("treasurer", "bo", "runner", buy());
    let asks = |note| ask("runner", "buy", "groceries").showing(note);

    assert!(house.on(MONDAY).turn(asks(from_priya)).done);
    assert_eq!(house.turn(asks(from_bo)).said, Said::Refused);
    // Bo is proposed as treasurer; Priya, who holds the seat, accepts, then steps down.
    let bo = house.on(TUESDAY).proposes("bo", "bo", "treasurer");
    house.on(WEDNESDAY).accepts("priya", bo);
    house.on(THURSDAY).leaves("priya", "treasurer");
    let after = house.on(FRIDAY).turn(asks(from_priya));
    assert_eq!((after.said, after.done), (Said::Refused, false));
    assert!(house.turn(asks(from_bo)).done);

    // Monday's receipt still replays against Monday's book, and says what it said.
    let slip = house.log.borrow()[0].clone();
    let receipt = slip.record.clone().unwrap();
    let then = house.book("groceries", MONDAY).unwrap();
    let now = house.book("groceries", FRIDAY).unwrap();
    let shown = house.shown(&slip);
    assert_eq!(receipt.replay(&then, &shown), Ok(receipt.clone()));
    assert_eq!(receipt.decision, Decision::Permitted);
    assert_eq!(
        receipt.replay(&now, &shown),
        Err(ReplayError::ContextChanged)
    );
    checked(&house);

    let grid = Grid::of(&house);
    assert_eq!(grid.len(), 3 * 6 * 4);
    swept(&house, grid.asks());
}

// A house's decisions as a list of plain values: who decides, for which things,
// which operations, until when, under which ceilings; a thing two seats rule on
// needs both. Nothing below the list knows which rules it was given.
#[test]
fn a_list_of_rules_given_as_plain_values_goes_through_the_same_sweep() {
    let decided: [(Name, &[Name], Terms); 2] = [
        (
            "treasurer",
            &["priya"],
            terms(&["card"], &["pay"])
                .until(FRIDAY)
                .under("dollars", 80),
        ),
        (
            "wardens",
            &["ada", "bo"],
            terms(&["card", "printer"], &["pay", "print"]).from(TUESDAY),
        ),
    ];
    let house = House::decided();
    for (seat, sitting, most) in decided {
        for who in sitting {
            house.sits(who, seat);
        }
        house.rule(seat, most.clone());
        house.note_as(seat, sitting[0], "agent", most);
    }
    let mut grid = Grid::of(&house);
    grid.who = vec!["agent", "ada"];
    assert_eq!(grid.len(), 2 * 2 * 2 * 7 * 4 * 9);
    let tally = swept(&house, grid.asks());
    assert!(tally[&Said::Opens] > 0 && tally[&Said::Refused] > 0 && tally[&Said::NotYet] > 0);
    for did in house.done.borrow().iter() {
        let paid = did.thing == "card" && did.at < FRIDAY && did.stated["dollars"] <= 80;
        assert!(did.who == "agent" && did.at >= TUESDAY && (paid || did.thing == "printer"));
    }
}

#[test]
fn someone_who_was_not_there_recomputes_every_answer_and_catches_three_lies() {
    let Errand { house, runners, .. } = errand();
    let buy = |dollars| ask("runner", "buy", "groceries").stating("dollars", dollars);
    assert!(house.on(TUESDAY).turn(buy(80).showing(runners)).done);
    assert_eq!(house.turn(buy(81).showing(runners)).said, Said::Refused);
    let (log, done) = (house.log.borrow().clone(), house.done.borrow().clone());
    // The checker is another computer: it has the book and the notes, and is
    // handed the logbook and the list of what the resource did.
    let checker = house.copy();
    assert_eq!(checker.check(&log, &done, true), []);

    // The refused 81 edited to read as a yes.
    let mut edited = log.clone();
    edited[1].record.as_mut().unwrap().decision = Decision::Permitted;
    let caught = checker.check(&edited, &done, true);
    assert!(caught.contains(&Finding::Receipt(1, ReplayError::JudgmentChanged)));
    // An effect the logbook has no receipt for.
    let mut more = done.clone();
    more.push(Done {
        thing: "hardware".into(),
        effect: eudoxia::Fingerprint([7; 32]),
        ..done[0].clone()
    });
    assert_eq!(checker.check(&log, &more, true), [Finding::NoReceipt(1)]);
    // The honest receipt, held up against a book in which the note was withdrawn.
    let another = house.copy();
    another.on(MONDAY).withdraw(runners);
    let caught = another.check(&log, &done, true);
    assert!(caught.contains(&Finding::Receipt(0, ReplayError::ContextChanged)));
}

// ---- The hard stories: five ways one check stops being enough ----

// Many acts.

const HELPERS: [Name; 10] = [
    "helper 0", "helper 1", "helper 2", "helper 3", "helper 4", "helper 5", "helper 6", "helper 7",
    "helper 8", "helper 9",
];
/// A lab's model, an orchestrator under a cap of 100 tokens, and for each of
/// ten helpers a note of `slice` tokens passed on from it.
fn ten_helpers(slice: i64) -> (House, NoteId, Vec<NoteId>) {
    let house = House::new();
    house.owns("lab", &["model"], &["infer"]);
    let infer = || terms(&["model"], &["infer"]);
    let cap = house.note(
        "lab",
        "orchestrator",
        infer().under("tokens", 100).passes(1),
    );
    let slices = HELPERS.iter();
    let slices = slices.map(|helper| house.pass(cap, helper, infer().under("tokens", slice)));
    let slices = slices.collect();
    (house, cap, slices)
}

// LIMIT (PROOFS I2): each ask is judged alone, so one cap in ten notes is ten caps.
#[test]
fn ten_helpers_under_one_cap_each_judged_alone_can_spend_it_ten_times() {
    let (house, _, slices) = ten_helpers(100);
    for (helper, slice) in HELPERS.iter().zip(&slices) {
        let asked = ask(helper, "infer", "model").stating("tokens", 100);
        assert!(house.turn(asked.showing(*slice)).done);
    }
    assert_eq!(used(&house, "tokens"), 10 * 100);
    checked(&house);

    // Slices that sum to the cap do not help by themselves: a slice is a
    // ceiling on one ask, and nothing in the kernel stops a helper asking again.
    let (house, _, slices) = ten_helpers(10);
    for _ in 0..2 {
        for (helper, slice) in HELPERS.iter().zip(&slices) {
            let asked = ask(helper, "infer", "model").stating("tokens", 10);
            assert!(house.turn(asked.showing(*slice)).done);
        }
    }
    assert_eq!(used(&house, "tokens"), 2 * 100);
    checked(&house);
}

// HOLDS, by three hands (PROOFS I2): slices that sum to the cap, each counted by its lock.
// The orchestrator chooses the slices and each lock counts its holder's total;
// the library holds every ask to its slice, and checks neither sum nor count.
#[test]
fn a_cap_handed_out_in_slices_that_each_lock_counts_is_not_exceeded_by_any_combination() {
    let (house, cap, slices) = ten_helpers(10);
    house.counts("tokens");
    // Three rounds. In each, every helper tries every amount with its own
    // slice, its neighbor's slice and the orchestrator's whole note.
    let mut asks = vec![];
    for round in 0..3 {
        for (i, helper) in HELPERS.iter().enumerate() {
            for note in [slices[i], slices[(i + 1) % 10], cap] {
                for tokens in [1, 4, 9, 10, 11] {
                    let asked = ask(helper, "infer", "model").stating("tokens", tokens);
                    asks.push(asked.on(round).showing(note));
                }
            }
        }
    }
    assert_eq!(asks.len(), 3 * 10 * 3 * 5);
    swept(&house, asks);
    // Every helper filled its slice exactly, and no further ask got through.
    for helper in HELPERS {
        assert_eq!(house.spent(helper, "model", "tokens"), 10);
    }
    assert_eq!(used(&house, "tokens"), 100);
    assert_eq!(house.done.borrow().len(), 10 * 4);
    checked(&house);
}

// LIMIT (PROOFS P7): the library permits a request as often as it is asked.
// Exactly once is a memory the resource keeps; the library gives it the name
// to remember, since one request has one fingerprint.
#[test]
fn a_retried_ask_is_done_once_only_by_a_resource_that_remembers_it() {
    let card = || {
        let house = House::new();
        house.owns("priya", &["card"], &["pay"]);
        let pay = terms(&["card"], &["pay"]).under("dollars", 80);
        let note = house.note("priya", "agent", pay);
        (house, note)
    };
    let invoice = |dollars| {
        ask("agent", "pay", "card")
            .named("invoice 7")
            .stating("dollars", dollars)
    };
    let effects = |house: &House| {
        let log = house.log.borrow();
        let records = log.iter().map(|e| e.record.clone().unwrap());
        records.map(|r| r.exercise_fingerprint).collect::<Vec<_>>()
    };

    // A resource with no memory pays the invoice twice.
    let (house, note) = card();
    assert!(house.turn(invoice(40).showing(note)).done);
    assert!(house.turn(invoice(40).showing(note)).done);
    assert_eq!(used(&house, "dollars"), 80);
    assert_eq!(effects(&house)[0], effects(&house)[1]);
    checked(&house);

    let (house, note) = card();
    house.remembers();
    assert!(house.turn(invoice(40).showing(note)).done);
    let retry = house.turn(invoice(40).showing(note));
    assert_eq!((retry.said, retry.done), (Said::Opens, false));
    assert_eq!(retry.stopped.as_deref(), Some(TWICE));
    // The same name on another amount is another request, and is paid.
    assert!(house.turn(invoice(41).showing(note)).done);
    assert_ne!(effects(&house)[1], effects(&house)[2]);
    assert_eq!(used(&house, "dollars"), 40 + 41);
    checked(&house);
}

// LIMIT (PROOFS P4, I2): the library judges the most a job may use, not what it used.
// It binds that most into the effect. What the job turned out to use is the
// resource's report, which the library never sees; the resource refuses a
// settle above the reservation, and returns the rest.
#[test]
fn a_job_reserves_the_most_it_may_use_and_settles_what_it_used() {
    let house = House::new();
    house.owns("ada", &["printer"], &["print"]);
    let print = terms(&["printer"], &["print"]).under("grams", 80);
    let note = house.note("ada", "worker", print);
    house.counts("grams");
    let reserve = |grams| {
        let asked = ask("worker", "print", "printer").stating("grams", grams);
        house.turn(asked.showing(note))
    };
    house.on(MONDAY);

    // More than the note allows is refused before anything is held.
    assert_eq!(reserve(81).said, Said::Refused);
    // Sixty reserved, forty-five used: fifteen return to the budget.
    house.will_use("grams", 45);
    assert!(reserve(60).done);
    assert_eq!(house.spent("worker", "printer", "grams"), 45);
    // Twenty reserved, and the job runs to thirty: the resource refuses to
    // settle it, performs nothing, and lets the reservation go.
    house.will_use("grams", 30);
    let overrun = reserve(20);
    assert_eq!((overrun.said, overrun.done), (Said::Opens, false));
    assert_eq!(overrun.stopped.as_deref(), Some(OVERUSED));
    assert_eq!(house.holding(), 0);
    assert_eq!(house.spent("worker", "printer", "grams"), 45);
    // The returned fifteen can be spent: 45 + 35 is the ceiling, and one more is over.
    assert!(reserve(35).done);
    assert_eq!(reserve(1).said, Said::Refused);

    // What someone who was not there can still check: no job used more than
    // its receipt states. That the reports are true, they cannot.
    for did in house.done.borrow().iter() {
        assert!(did.used["grams"] <= did.stated["grams"]);
    }
    assert_eq!(used(&house, "grams"), 80);
    checked(&house);
}

// Over time.

// HOLDS: each unit of a running job is judged afresh, so a withdrawal stops the next one.
// Nothing done before it is undone.
#[test]
fn a_long_job_stops_at_the_next_check_after_its_note_is_withdrawn_and_another_goes_on() {
    let house = House::new();
    house.owns("ada", &["printer"], &["print"]);
    let print = || terms(&["printer"], &["print"]);
    let first = house.note("ada", "worker", print());
    let second = house.note("ada", "worker", print());
    let start = |note| {
        let asked = ask("worker", "print", "printer").showing(note);
        house.start(asked).1.expect("the job starts")
    };
    house.on(MONDAY);
    let (long, other) = (start(first), start(second));
    house.on(TUESDAY);
    let long = house.next(long).1.expect("still allowed");
    let other = house.next(other).1.expect("still allowed");

    house.on(WEDNESDAY).withdraw(first);
    let (stopped, long) = house.next(long);
    assert_eq!((stopped.said, stopped.done), (Said::Refused, false));
    assert!(long.is_none());
    // Monday's and Tuesday's pages stay printed, and the job under the other note goes on.
    assert_eq!(house.done.borrow().len(), 4);
    let (went_on, other) = house.next(other);
    assert!(went_on.done);

    // A job nobody checks for longer than its lease allows cannot carry on by itself.
    let (unchecked, other) = house.on(FRIDAY).next(other.unwrap());
    assert_eq!(unchecked.said, Said::NoAnswer);
    assert_eq!(unchecked.stopped.as_deref(), Some(UNCHECKED));
    assert!(other.is_none());
    assert_eq!(house.done.borrow().len(), 5);
    checked(&house);
}

// HOLDS: an effect is committed only under the book it was judged against.
// That is so even when the new book would have allowed it too. The asker asks again.
#[test]
fn a_book_that_changes_between_prepare_and_commit_refuses_the_commit_and_lets_go() {
    let house = House::new();
    let pay = || terms(&["card"], &["pay"]);
    house.sits("priya", "treasurer");
    house.rule("treasurer", pay());
    let note = house.note_as("treasurer", "priya", "agent", pay());
    let paying = || ask("agent", "pay", "card").showing(note);
    house.on(MONDAY);

    // While the resource holds the prepared payment, a second treasurer is seated.
    let caught = house.turn_while(paying(), || {
        assert_eq!(house.holding(), 1);
        let bo = house.on(TUESDAY).proposes("bo", "bo", "treasurer");
        house.accepts("priya", bo);
    });
    assert_eq!((caught.said, caught.done), (Said::Opens, false));
    assert!(caught.stopped.is_some());
    assert_eq!(house.holding(), 0);
    assert!(house.done.borrow().is_empty());

    assert!(house.turn(paying()).done);
    checked(&house);
}

// HOLDS, with the canon feature: a proposal is not a seat until everyone in it accepts.
// Who sits in a seat is canon's reading of the house's record; the library
// refuses a note signed by anyone that reading leaves out.
#[cfg(feature = "canon")]
#[test]
fn a_helper_that_proposes_itself_into_a_seat_gets_nothing_until_everyone_in_it_accepts() {
    let house = House::decided();
    assert!(house.in_canon());
    let buy = || terms(&["groceries"], &["buy"]);
    house.sits("ada", "treasurer");
    house.sits("bo", "treasurer");
    house.rule("treasurer", buy().under("dollars", 500).passes(1));
    let given = house.note_as("treasurer", "ada", "helper", buy().under("dollars", 50));
    // The helper writes itself the widest note the rule allows, and proposes
    // itself as a treasurer so that its own signature would count.
    let own = house.note_as("treasurer", "helper", "helper", buy().under("dollars", 500));
    let buys = |note, dollars| {
        let asked = ask("helper", "buy", "groceries").stating("dollars", dollars);
        house.turn(asked.showing(note))
    };

    let proposal = house.on(MONDAY).proposes("helper", "helper", "treasurer");
    assert_eq!(buys(own, 400).said, Said::Refused);
    assert!(buys(given, 50).done);
    house.on(TUESDAY).accepts("ada", proposal);
    house.on(WEDNESDAY);
    assert_eq!(buys(own, 400).said, Said::Refused);
    house.on(THURSDAY).accepts("bo", proposal);
    assert!(buys(own, 400).done);
    checked(&house);

    let grid = Grid::of(&house);
    assert_eq!(grid.len(), 3 * 6 * 7 * 4);
    swept(&house, grid.asks());
    for did in house.done.borrow().iter() {
        assert!(did.stated["dollars"] <= 50 || did.at >= THURSDAY);
    }
}

// Many parties.

// HOLDS (PROOFS P1): nothing below a link that ended opens, and nobody falls back.
// A link must fit inside the one above it and be shown with it.
#[test]
fn a_chain_three_deep_stops_below_a_link_that_ends_and_nothing_falls_back() {
    let house = House::new();
    house.owns("ada", &["reports"], &["read", "write"]);
    let read = || terms(&["reports"], &["read"]).from(MONDAY);
    let orchestrators = house.note("ada", "orchestrator", read().until(NEXT_MONDAY).passes(2));
    let workers = house.pass(orchestrators, "worker", read().until(FRIDAY).passes(1));
    let tools = house.pass(workers, "tool", read().until(FRIDAY));
    let others = house.pass(
        orchestrators,
        "other worker",
        read().until(NEXT_MONDAY).passes(1),
    );
    let other_tools = house.pass(others, "tool", read().until(NEXT_MONDAY));
    // Two ways round the worker: a note that outlasts the worker's, and one
    // the tool signs for itself straight under the orchestrator's.
    let outlasting = house.pass(workers, "tool", read().until(NEXT_MONDAY));
    let skipping = house.pass_by(orchestrators, "tool", "tool", read().until(NEXT_MONDAY));
    let reads = |who, note| house.turn(ask(who, "read", "reports").showing(note));

    house.on(TUESDAY);
    assert!(reads("tool", tools).done && reads("tool", other_tools).done);
    for way_round in [outlasting, skipping, workers, orchestrators] {
        assert_eq!(reads("tool", way_round).said, Said::Refused);
    }
    // A middle link withdrawn: everything under it stops; the other branch does not.
    house.on(WEDNESDAY).withdraw(others);
    assert_eq!(reads("tool", other_tools).said, Said::Refused);
    assert!(reads("tool", tools).done);
    // A middle link run out: the tool's note could not have been written to outlast it.
    house.on(FRIDAY);
    assert_eq!(reads("tool", tools).said, Said::Refused);
    assert_eq!(reads("worker", workers).said, Said::Refused);
    assert!(reads("orchestrator", orchestrators).done);
    checked(&house);

    let grid = Grid::of(&house);
    assert_eq!(grid.len(), 5 * 2 * 10 * 9);
    swept(&house, grid.asks());
    for did in house.done.borrow().iter() {
        let until = match did.who.as_str() {
            "orchestrator" => NEXT_MONDAY,
            "other worker" => WEDNESDAY,
            _ => FRIDAY,
        };
        assert_eq!(did.op, "read");
        assert!(MONDAY <= did.at && did.at < until, "{did:?}");
    }
}

// HOLDS: a seat hears only the note put in front of it, and a note speaks for one seat.
// Whatever else the helper holds adds nothing. If Bo's note does cover the act,
// using it for Ada is the helper's choice, and the receipt shows whose note it was.
#[test]
fn a_helper_holding_two_peoples_notes_cannot_use_one_persons_on_the_others_thing() {
    let house = House::new();
    let (hers, his) = ("ada's folder", "bo's folder");
    house.owns("ada", &[hers], &["read", "delete"]);
    house.owns("bo", &[his], &["read", "delete"]);
    let adas = house.note("ada", "helper", terms(&[hers], &["read", "delete"]));
    let bos = house.note("bo", "helper", terms(&[his], &["read"]));
    house.on(MONDAY);

    // Ada tells the helper to delete Bo's folder.
    let delete = || ask("helper", "delete", his);
    for with in [
        delete().showing(bos),
        delete().filing(adas, "bo"),
        delete().showing(adas).showing(bos),
        delete().showing(adas),
    ] {
        let tried = house.turn(with);
        assert!(tried.said != Said::Opens && !tried.done);
    }
    let read = house.turn(ask("helper", "read", his).showing(bos));
    assert!(read.done && read.seats.keys().eq(["bo"]));
    assert!(house.turn(ask("helper", "delete", hers).showing(adas)).done);
    checked(&house);

    let mut grid = Grid::of(&house);
    let crossed = |filed: &[(Name, NoteId)]| -> BTreeMap<Name, Shown> {
        filed.iter().map(|(s, n)| (*s, Shown::Note(n.n))).collect()
    };
    grid.shows.push(crossed(&[("bo", adas)]));
    grid.shows.push(crossed(&[("ada", bos)]));
    grid.shows.push(crossed(&[("ada", bos), ("bo", adas)]));
    assert_eq!(grid.len(), 3 * 2 * 2 * 2 * 12);
    swept(&house, grid.asks());
    for did in house.done.borrow().iter() {
        assert!(did.who == "helper" && (did.thing == hers || did.op == "read"));
    }
}

// HOLDS as one effect (PROOFS P2); as two effects on two resources it cannot be told.
// Here the exchange is one act on one thing both people own, run by the
// library's `atomic`, which takes one effect.
#[test]
fn an_exchange_needs_both_owners_and_moves_both_things_or_neither() {
    let house = House::new();
    house.owns("ada", &["exchange"], &["swap"]);
    house.owns("bo", &["exchange"], &["swap"]);
    let swap = || terms(&["exchange"], &["swap"]);
    let adas = house.note("ada", "ada's helper", swap());
    let bos = house.note("bo", "bo's helper", swap().passes(1));
    // Bo's helper agrees by passing Bo's yes to the hand that turns the handle.
    let handed = house.pass(bos, "ada's helper", swap());
    type Shelves = (Vec<Name>, Vec<Name>);
    let trade = |s: &mut Shelves| std::mem::swap(&mut s.0, &mut s.1);
    let apart = (vec!["ada's bike"], vec!["bo's drill"]);
    let mut shelves = apart.clone();
    let asks = || ask("ada's helper", "swap", "exchange").showing(adas);
    house.on(MONDAY);

    let one_side = house.turn_as_one(asks(), &mut shelves, trade);
    assert_eq!((one_side.said, one_side.done), (Said::NotYet, false));
    let no = house.turn_as_one(asks().told_no_by("bo"), &mut shelves, trade);
    assert_eq!((no.said, no.done), (Said::Refused, false));
    // Bo's helper's own note is not in this hand.
    let not_mine = house.turn_as_one(asks().showing(bos), &mut shelves, trade);
    assert_eq!((not_mine.said, not_mine.done), (Said::Refused, false));
    assert_eq!(shelves, apart);

    let both = house.turn_as_one(asks().showing(handed), &mut shelves, trade);
    assert!(both.done && both.seats.len() == 2);
    assert_eq!(shelves, (apart.1, apart.0));
    checked(&house);
}

// Many copies.

// HOLDS (PROOFS P5): handed its inputs in another order, the library writes the same record.
// Rules, facts and each seat's evidence are sets to it. Folding a history that
// arrives in different orders into one book is the book-keeper's part of P5.
#[test]
fn the_same_ask_on_two_computers_given_the_evidence_in_another_order_gets_the_same_record() {
    let house = House::new();
    house.owns("ada", &["shed"], &["open"]);
    house.owns("bo", &["shed"], &["open"]);
    let open = || terms(&["shed"], &["open"]);
    let adas = house.note("ada", "you", open());
    let bos = house.note("bo", "you", open());
    let spare = house.note("bo", "you", open());
    house.on(MONDAY).withdraw(spare);
    let elsewhere = house.copy().reversed();

    let asks = || ask("you", "open", "shed").on(TUESDAY).showing(adas);
    for same in [asks().showing(bos), asks(), asks().showing(spare)] {
        house.turn(same.clone());
        elsewhere.turn(same);
    }
    let records = |house: &House| {
        let log = house.log.borrow();
        log.iter()
            .map(|e| e.record.clone().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(records(&house), records(&elsewhere));
    let said: Vec<Decision> = records(&house).iter().map(|r| r.decision).collect();
    let all_three = [
        Decision::Permitted,
        Decision::Undetermined,
        Decision::Refused,
    ];
    assert_eq!(said, all_three);
    checked(&house);
    checked(&elsewhere);
}

// LIMIT (PROOFS I3): a lock that has not heard of a withdrawal still opens.
// Two things bound how long: the age its copy of the book may reach before it
// must be read again, and the note's own end.
#[test]
fn a_computer_that_has_not_heard_of_a_withdrawal_still_opens_until_its_copy_is_too_old() {
    let house = House::new();
    house.owns("ada", &["bike"], &["ride"]);
    let note = house.note("ada", "you", terms(&["bike"], &["ride"]).until(FRIDAY));
    let ride = |day| ask("you", "ride", "bike").on(day).showing(note);
    // Two computers read the book on Monday: one may use its copy for two
    // days, the other for a month. On Tuesday Ada withdraws the note.
    let laptop = house.on(MONDAY).copy_good_for(2);
    let cabin = house.copy_good_for(NEXT_MONTH);
    house.on(TUESDAY).withdraw(note);

    assert_eq!(house.turn(ride(TUESDAY)).said, Said::Refused);
    assert!(laptop.turn(ride(TUESDAY)).done);
    // From Wednesday the laptop will not answer from that copy at all.
    let too_old = laptop.turn(ride(WEDNESDAY));
    assert_eq!((too_old.said, too_old.done), (Said::NoAnswer, false));
    let reread = house.on(WEDNESDAY).copy_good_for(2);
    assert_eq!(reread.turn(ride(WEDNESDAY)).said, Said::Refused);
    // The cabin never hears. It opens until the note itself ends, and not after.
    assert!(cabin.turn(ride(THURSDAY)).done);
    assert_eq!(cabin.turn(ride(FRIDAY)).said, Said::Refused);

    // Each computer's receipts are true to the book it had. Held against the
    // house's book, the ones written after the withdrawal do not replay.
    checked(&house);
    checked(&laptop);
    checked(&cabin);
    let (log, done) = (laptop.log.borrow().clone(), laptop.done.borrow().clone());
    let stale = [
        Finding::Recount(0),
        Finding::Receipt(0, ReplayError::ContextChanged),
    ];
    assert_eq!(house.check(&log, &done, true), stale);
}

// HOLDS for the kernel's part (PROOFS P6): a frozen seat gives nothing to either branch.
// Nor to the note from before, and the answer names the conflict. Seeing the
// fork is the book-keeper's job.
#[test]
fn two_successors_for_one_seat_freeze_it_and_neither_branch_wins() {
    let house = House::new();
    let buy = || terms(&["groceries"], &["buy"]);
    house.sits("priya", "treasurer");
    house.rule("treasurer", buy());
    house.owns("ada", &["shed"], &["open"]);
    let before = house.note_as("treasurer", "priya", "runner", buy());
    let from_bo = house.note_as("treasurer", "bo", "runner", buy());
    let from_cy = house.note_as("treasurer", "cy", "runner", buy());
    let sheds = house.note("ada", "runner", terms(&["shed"], &["open"]));
    let buys = || ask("runner", "buy", "groceries");
    assert!(house.on(MONDAY).turn(buys().showing(before)).done);

    // One page hands the seat to Bo, another hands it to Cy.
    house
        .on(TUESDAY)
        .forks("treasurer", ["the page naming bo", "the page naming cy"]);
    for tried in [
        buys().showing(before),
        buys().showing(from_bo),
        buys().showing(from_cy),
        buys().told_no_by("treasurer"),
    ] {
        let frozen = house.turn(tried);
        assert_eq!((frozen.said, frozen.done), (Said::NotYet, false));
        assert_eq!(frozen.seat("treasurer"), &Voice::Frozen);
    }
    // What does not depend on that seat goes on.
    assert!(
        house
            .turn(ask("runner", "open", "shed").showing(sheds))
            .done
    );
    checked(&house);
}

// Broken trust.

// HOLDS for the bound, LIMIT for who is asking (PROOFS I5): a stolen key gets the note.
// No more than the note, and no longer. But whoever holds the agent's key is
// the agent to every lock, and the receipts name the agent.
#[test]
fn a_thief_with_an_agents_key_gets_what_the_note_says_and_only_until_it_ends() {
    let house = House::new();
    house.owns("lab", &["model", "weights"], &["infer", "train"]);
    let week = terms(&["model"], &["infer"])
        .from(MONDAY)
        .until(NEXT_MONDAY);
    let note = house.note("lab", "agent", week.under("tokens", 1000));
    // The theft is noticed on Thursday, and the lab withdraws the note.
    house.on(THURSDAY).withdraw(note);
    // The thief asks with the agent's key, so the story can only call it the agent.
    let steals = |op, thing, tokens, day| {
        let asked = ask("agent", op, thing).stating("tokens", tokens);
        house.turn(asked.on(day).showing(note))
    };

    assert!(steals("infer", "model", 1000, TUESDAY).done);
    assert_eq!(steals("infer", "model", 1001, TUESDAY).said, Said::Refused);
    assert_eq!(steals("train", "model", 1, TUESDAY).said, Said::Refused);
    assert_eq!(steals("infer", "weights", 1, TUESDAY).said, Said::Refused);
    assert_eq!(steals("infer", "model", 1, THURSDAY).said, Said::Refused);
    checked(&house);

    let mut grid = Grid::of(&house);
    grid.who.push("the thief's own key");
    assert_eq!(grid.len(), 3 * 2 * 2 * 9 * 4 * 3);
    swept(&house, grid.asks());
    let done = house.done.borrow();
    for did in done.iter() {
        assert_eq!(
            (did.who.as_str(), did.op.as_str(), did.thing.as_str()),
            ("agent", "infer", "model")
        );
        assert!(MONDAY <= did.at && did.at < THURSDAY && did.stated["tokens"] <= 1000);
    }
    // One told above; on the grid, three days before Thursday and two amounts that fit.
    assert_eq!(done.len(), 1 + 3 * 2);
}

// LIMIT (PROOFS I5): the lock permits a read and permits a send, and follows no data.
// Keeping the two notes in different hands closes the path through the locks,
// and only that path.
#[test]
fn a_helper_that_may_read_a_secret_and_may_send_can_send_the_secret() {
    let house = House::new();
    house.owns("ada", &["secrets", "outbox"], &["read", "send"]);
    house.keeps("secrets", "the launch code");
    let (read, send) = (
        terms(&["secrets"], &["read"]),
        terms(&["outbox"], &["send"]),
    );
    let reads = house.note("ada", "helper", read.clone());
    let sends = house.note("ada", "helper", send.clone());
    let reader = house.note("ada", "reader", read);
    let sender = house.note("ada", "sender", send);
    house.on(MONDAY);

    let got = house.turn(ask("helper", "read", "secrets").showing(reads));
    let secret = got.gave.expect("the read was permitted");
    let sent = house.turn(
        ask("helper", "send", "outbox")
            .showing(sends)
            .carrying(secret),
    );
    assert!(sent.done);
    let left = house.done.borrow()[1].body.clone();
    assert!(String::from_utf8(left).unwrap().contains("the launch code"));

    // One helper may only read, the other may only send.
    assert!(
        house
            .turn(ask("reader", "read", "secrets").showing(reader))
            .done
    );
    for (who, op, thing, note) in [
        ("reader", "send", "outbox", reader),
        ("sender", "read", "secrets", sender),
    ] {
        let tried = house.turn(ask(who, op, thing).showing(note));
        assert_eq!(
            (tried.said, tried.done, tried.gave),
            (Said::Refused, false, None)
        );
    }
    // If the reader tells the sender outside any lock, no lock is asked.
    checked(&house);
}

// LIMIT (PROOFS section 1): the library judges the amount the resource states.
// Whether the body really commands that amount is the resource's to get right,
// and the library cannot know.
#[test]
fn a_resource_that_misstates_its_amounts_is_believed() {
    let Errand { house, runners, .. } = errand();
    house.misstates("dollars", 10);
    let asked = ask("runner", "buy", "groceries").stating("dollars", 500);
    assert!(house.on(TUESDAY).turn(asked.showing(runners)).done);
    let did = house.done.borrow()[0].clone();
    assert_eq!((did.stated["dollars"], did.used["dollars"]), (10, 500));

    // The check by someone who was not there passes: the receipt is true to
    // what the lock was told, and replays.
    checked(&house);
    // What can still be caught: the receipt keeps the exact bytes the resource
    // was asked to act on. Someone who can read them measures 500, not 10.
    let receipt = house.log.borrow()[0].record.clone().unwrap();
    type Body = (String, String, BTreeMap<String, i64>, String);
    let (.., commanded, _): Body = serde_json::from_slice(&receipt.arguments).unwrap();
    assert_eq!(commanded["dollars"], 500);
    // A resource that also acts on something other than those bytes leaves
    // nothing in the book, the notes or the receipts to catch it by.
}
