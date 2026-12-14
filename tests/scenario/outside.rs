//! Rules other groups wrote for themselves, copied word for word from the
//! documents they publish, each with what it comes to in this suite's plain
//! form: seats, the most each seat's yes can give, the notes people hold, and
//! the asks the rule's own words settle. Plain data; nothing here calls the
//! library. A rule is told only if telling it leaves what it says unchanged.
use super::model::Said;
use super::story::{Ask, Name, Tally, Terms, ask, terms};

/// The kind of group a rule comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Homes,
    Workshops,
    Clusters,
    Labs,
    Money,
    Lending,
    Projects,
    Bots,
    Meetings,
}

/// Why a rule is not told here. A closed set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why {
    /// It needs a number or share of a group's yes: a vote, a majority, any two signers.
    ShareOfAGroup,
    /// It sets an order or a fair share among people waiting.
    OrderAmongWaiting,
    /// It turns on who people are to each other: the same person, one family, one employer.
    WhoTheyAreToEachOther,
    /// It stands unless someone objects, and a seat that says nothing waits.
    SilenceIsYes,
    /// It is a matter of judgment or manners.
    Judgment,
    /// It asks for something beside or after the use: tell others, refuel, keep a record.
    BesideTheUse,
    /// It describes or disclaims, and there is no use to allow or stop.
    NothingToOpen,
    /// It turns on who or what is holding a key, and a lock sees only the key.
    BehindTheKey,
}

use Why::*;

pub enum Told {
    /// The note settles it, with amounts that are the size of the ask itself.
    NoteAlone(Book),
    /// The resource must also count or keep something on file; the words say what.
    WithTheThing(&'static str, Book),
    Cannot(Why),
}
pub struct Outside {
    pub kind: Kind,
    pub words: &'static str,
    pub url: &'static str,
    pub told: Told,
}

/// A note in a book: `under` is the note it was passed on from.
pub struct Written {
    pub seat: Name,
    pub by: Name,
    pub to: Name,
    pub under: Option<usize>,
    pub terms: Terms,
}
/// What happens, in order, once the notes are written.
pub enum Step {
    On(i64),
    /// An ask, the notes shown with it, and what the rule's words say of it.
    Try(Ask, Vec<usize>, Said),
    Withdraw(usize),
    /// What the resource has on file: who, thing, what, how much.
    Knows(Name, Name, Name, i64),
    /// Uses that ended, or a period that turned over.
    Ends(Name, Name, Name, i64),
}
/// One rule's value: each seat with who sits in it and the most its yes gives,
/// the notes, what the resource counts, and the asks.
#[derive(Default)]
pub struct Book {
    pub seats: Vec<(Name, Vec<Name>, Terms)>,
    pub notes: Vec<Written>,
    pub tallies: Vec<(Name, Tally)>,
    pub steps: Vec<Step>,
}
pub fn seat(name: Name, sitting: &[Name], most: Terms) -> Book {
    Book::default().and(name, sitting, most)
}
/// A seat held by the one it is named for.
pub fn own(name: Name, most: Terms) -> Book {
    seat(name, &[name], most)
}
impl Book {
    /// One more seat whose yes the thing needs.
    pub fn and(mut self, name: Name, sitting: &[Name], most: Terms) -> Self {
        self.seats.push((name, sitting.to_vec(), most));
        self
    }
    /// A first note from someone in a seat.
    pub fn note(self, by: Name, to: Name, terms: Terms) -> Self {
        let sits = self.seats.iter().find(|s| s.1.contains(&by));
        let seat = sits.expect("the signer sits somewhere").0;
        self.forged(seat, by, to, terms)
    }
    /// A first note claiming a seat, whoever wrote it.
    pub fn forged(mut self, seat: Name, by: Name, to: Name, terms: Terms) -> Self {
        let under = None;
        self.notes.push(Written {
            seat,
            by,
            to,
            under,
            terms,
        });
        self
    }
    /// The holder of note `above` passes it on.
    pub fn pass(mut self, above: usize, to: Name, terms: Terms) -> Self {
        let (seat, by) = (self.notes[above].seat, self.notes[above].to);
        let under = Some(above);
        self.notes.push(Written {
            seat,
            by,
            to,
            under,
            terms,
        });
        self
    }
    pub fn tally(mut self, what: Name, whose: Tally) -> Self {
        self.tallies.push((what, whose));
        self
    }
    fn then(mut self, step: Step) -> Self {
        self.steps.push(step);
        self
    }
    pub fn on(self, day: i64) -> Self {
        self.then(Step::On(day))
    }
    pub fn opens(self, ask: Ask, with: &[usize]) -> Self {
        self.then(Step::Try(ask, with.to_vec(), Said::Opens))
    }
    pub fn refused(self, ask: Ask, with: &[usize]) -> Self {
        self.then(Step::Try(ask, with.to_vec(), Said::Refused))
    }
    pub fn waits(self, ask: Ask, with: &[usize]) -> Self {
        self.then(Step::Try(ask, with.to_vec(), Said::NotYet))
    }
    pub fn withdraw(self, note: usize) -> Self {
        self.then(Step::Withdraw(note))
    }
    pub fn knows(self, who: Name, thing: Name, what: Name, amount: i64) -> Self {
        self.then(Step::Knows(who, thing, what, amount))
    }
    pub fn ends(self, who: Name, thing: Name, what: Name, amount: i64) -> Self {
        self.then(Step::Ends(who, thing, what, amount))
    }
}

type Entry = (&'static str, &'static str, Told);
type Table = fn() -> Vec<Entry>;
fn alone(words: &'static str, url: &'static str, book: Book) -> Entry {
    (words, url, Told::NoteAlone(book))
}
fn helped(supplies: &'static str, words: &'static str, url: &'static str, book: Book) -> Entry {
    (words, url, Told::WithTheThing(supplies, book))
}
fn cannot(why: Why, words: &'static str, url: &'static str) -> Entry {
    (words, url, Told::Cannot(why))
}

/// Every rule, by the kind of group it comes from.
pub fn rules() -> Vec<Outside> {
    let kinds: [(Kind, Table); 9] = [
        (Kind::Homes, homes),
        (Kind::Workshops, workshops),
        (Kind::Clusters, clusters),
        (Kind::Labs, labs),
        (Kind::Money, money),
        (Kind::Lending, lending),
        (Kind::Projects, projects),
        (Kind::Bots, bots),
        (Kind::Meetings, meetings),
    ];
    let told = kinds.into_iter().flat_map(|(kind, entries)| {
        let outside = move |(words, url, told)| Outside {
            kind,
            words,
            url,
            told,
        };
        entries().into_iter().map(outside)
    });
    told.collect()
}

fn homes() -> Vec<Entry> {
    vec![
        helped(
            "the nights this guest has already stayed at the unit in the contract period",
            "No one may be an overnight guest at a unit for more than a total of 7 days falling within one contract period unless given permission by unit council.",
            "https://policy.bsc.coop/index.php/XI:_Guests",
            {
                let stay =
                    |nights| ask("guest", "stay overnight", "unit").stating("nights", nights);
                let may = || terms(&["unit"], &["stay overnight"]);
                // A member's word reaches seven nights; past that the council writes its own.
                own("unit council", may().passes(1))
                    .note("unit council", "member", may().under("nights", 7).passes(1))
                    .pass(0, "guest", may().under("nights", 7))
                    .note("unit council", "guest", may())
                    .tally("nights", Tally::Each)
                    .opens(stay(7), &[1])
                    .refused(stay(1), &[1])
                    .opens(stay(1), &[2])
            },
        ),
        helped(
            "the nights this guest has already stayed at the unit in the contract period",
            "No one may be an overnight guest at a unit for more than a total of 14 days per contract period.",
            "https://policy.bsc.coop/index.php/XI:_Guests",
            {
                let stay =
                    |nights| ask("guest", "stay overnight", "unit").stating("nights", nights);
                let may = || terms(&["unit"], &["stay overnight"]).under("nights", 14);
                own("the co-op", may().passes(1))
                    .note("the co-op", "member", may().passes(1))
                    .pass(0, "guest", may())
                    .tally("nights", Tally::Each)
                    .opens(stay(14), &[1])
                    .refused(stay(1), &[1])
            },
        ),
        cannot(
            SilenceIsYes,
            "A member may not have a guest in their room if a roommate of the member objects to the guest's presence.",
            "https://policy.bsc.coop/index.php/XI:_Guests",
        ),
        helped(
            "whether the co-op ended this person's contract",
            "No former member whose contract was terminated by the BSC may be an overnight guest or a Northside non-member roommate.",
            "https://policy.bsc.coop/index.php/XI:_Guests",
            {
                let stay = |who| ask(who, "stay overnight", "unit");
                let ended = "contracts the co-op ended";
                let may = || terms(&["unit"], &["stay overnight"]).under(ended, 0);
                own("the co-op", may().passes(1))
                    .note("the co-op", "member", may().passes(1))
                    .pass(0, "guest", may())
                    .pass(0, "former member", may())
                    .knows("guest", "unit", ended, 0)
                    .knows("former member", "unit", ended, 1)
                    .opens(stay("guest"), &[1])
                    .refused(stay("former member"), &[2])
            },
        ),
        helped(
            "the nights this resident's guests have stayed in a row this week, and in all this month",
            "Residents are allowed to have guests for up to three consecutive nights in any given week and no more than 9 nights in any calendar month.",
            "https://sidpac.mit.edu/policies/guests",
            {
                let (row, month) = ("nights in a row this week", "nights this month");
                let host = |nights| {
                    let asked = ask("resident", "host a guest overnight", "room");
                    asked.stating(row, nights).stating(month, nights)
                };
                let may = terms(&["room"], &["host a guest overnight"]);
                let may = may.under(row, 3).under(month, 9);
                let next_week = |book: Book| book.ends("resident", "room", row, 3);
                let book = own("the house", may.clone())
                    .note("the house", "resident", may)
                    .tally(row, Tally::Each)
                    .tally(month, Tally::Each)
                    .opens(host(3), &[0])
                    .refused(host(1), &[0]);
                let book = next_week(book).opens(host(3), &[0]);
                let book = next_week(book).opens(host(3), &[0]);
                next_week(book).refused(host(1), &[0])
            },
        ),
        alone(
            "Overnight guests in accommodations with shared sleeping spaces, (Sidney-Pacific Quads), must have the permission of all roommates and suitemates.",
            "https://sidpac.mit.edu/policies/guests",
            {
                let host = || ask("resident", "host a guest overnight", "quad");
                let may = || terms(&["quad"], &["host a guest overnight"]);
                own("roommate", may())
                    .and("suitemate", &["suitemate"], may())
                    .note("roommate", "resident", may())
                    .note("suitemate", "resident", may())
                    .opens(host(), &[0, 1])
                    .waits(host(), &[0])
                    .refused(host().told_no_by("suitemate"), &[0])
            },
        ),
        alone(
            "Sleeping overnight in the public areas (e.g., lounges) is prohibited.",
            "https://sidpac.mit.edu/policies/guests",
            {
                let may = terms(&["lounge"], &["sit", "meet"]);
                own("the house", may.clone())
                    .note("the house", "resident", may)
                    .opens(ask("resident", "sit", "lounge"), &[0])
                    .refused(ask("resident", "sleep overnight", "lounge"), &[0])
            },
        ),
        alone(
            "A resident is required to gain the permission of the housemaster or house manager anytime the guest stay is longer than 3 days, for a maximum of 7 additional days.",
            "https://sidpac.mit.edu/policies/guests",
            {
                let host =
                    |nights| ask("resident", "host a guest", "room").stating("nights", nights);
                let may = |nights| terms(&["room"], &["host a guest"]).under("nights", nights);
                // Every resident's standing word is three nights; a longer stay is asked for.
                seat("house staff", &["housemaster", "house manager"], may(10))
                    .note("housemaster", "resident", may(3))
                    .note("house manager", "resident", may(10))
                    .opens(host(3), &[0])
                    .refused(host(4), &[0])
                    .opens(host(10), &[1])
                    .refused(host(11), &[1])
            },
        ),
        alone(
            "Permission needs to be requested more than 48 hours in advance of the first night of the additional stay.",
            "https://sidpac.mit.edu/policies/guests",
            {
                // A ceiling only caps, so the least notice is a cap on the notice negated.
                let notice = "hours of notice, negated";
                let request = |hours: i64| {
                    let asked = ask("resident", "ask for a longer stay", "housemaster's desk");
                    asked.stating(notice, -hours)
                };
                let may =
                    terms(&["housemaster's desk"], &["ask for a longer stay"]).under(notice, -49);
                own("housemaster", may.clone())
                    .note("housemaster", "resident", may)
                    .opens(request(49), &[0])
                    .refused(request(48), &[0])
            },
        ),
        helped(
            "the pets already kept in the unit",
            "Up to 4 pets will be allowed in each unit.",
            "https://docs.google.com/document/d/1HpvGeYNfIx0BDTqe-xLTb7xm_UIaYTRTPVWjcuKN4ss/export?format=txt",
            {
                let keep = |who, pets| ask(who, "keep a pet", "unit").stating("pets", pets);
                let may = terms(&["unit"], &["keep a pet"]).under("pets", 4);
                own("the community", may.clone())
                    .note("the community", "owner", may.clone())
                    .note("the community", "housemate", may)
                    .tally("pets", Tally::Together)
                    .opens(keep("owner", 3), &[0])
                    .opens(keep("housemate", 1), &[1])
                    .refused(keep("owner", 1), &[0])
                    .ends("housemate", "unit", "pets", 1)
                    .opens(keep("owner", 1), &[0])
            },
        ),
        alone(
            "Pets will not be allowed in indoor common spaces.",
            "https://docs.google.com/document/d/1HpvGeYNfIx0BDTqe-xLTb7xm_UIaYTRTPVWjcuKN4ss/export?format=txt",
            {
                let may = terms(&["common house"], &["come in"]);
                own("the community", may.clone())
                    .note("the community", "member", may)
                    .opens(ask("member", "come in", "common house"), &[0])
                    .refused(ask("member", "bring a pet in", "common house"), &[0])
            },
        ),
        cannot(
            BesideTheUse,
            "Members and guests who wish to use the common areas may include alcohol in their personal gatherings and indicate that alcohol will be served at any personal gatherings where community members are invited.",
            "https://docs.google.com/document/d/1HpvGeYNfIx0BDTqe-xLTb7xm_UIaYTRTPVWjcuKN4ss/export?format=txt",
        ),
        helped(
            "the days this car has been on site",
            "We have a temporary car parking policy (agreed in 2015) stating that a private car may be kept on site for up 8 weeks, without having gone through an application process to apply for a parking space. After the 8 weeks the car needs to be removed from the site. Exceptionally a further 8 week period could be agreed by TST or equivalent.",
            "https://docs.google.com/document/d/1KEhwT9_hFoZ40N6o2IvOUTU-J3oEKauBbynbw_Ge0oA/export?format=txt",
            {
                let park = || ask("member", "keep a car on site", "car park");
                let may = |days| {
                    terms(&["car park"], &["keep a car on site"]).under("days on site", days)
                };
                let on_site =
                    |book: Book, days| book.knows("member", "car park", "days on site", days);
                // Eight weeks by standing word; the team may write a further eight.
                let book = own("site team", may(112))
                    .note("site team", "member", may(56))
                    .note("site team", "member", may(112));
                let book = on_site(book, 56).opens(park(), &[0]);
                let book = on_site(book, 57).refused(park(), &[0]).opens(park(), &[1]);
                on_site(book, 113).refused(park(), &[1])
            },
        ),
        helped(
            "the house officers present and the members living in the house, each negated",
            "During Winter Break, a co-op may be approved to remain open if a House Officer is present and at least three co-op members occupy the house during the break period.",
            "https://scl.cornell.edu/residential-life/housing/housing-details/community-rules-standards/cooperative-housing-community-living-standards-2025-2026",
            {
                let (officers, members) =
                    ("officers present, negated", "members in the house, negated");
                let open = |o: i64, m: i64| {
                    let asked = ask("co-op", "stay open", "house");
                    asked.stating(officers, -o).stating(members, -m)
                };
                let (winter_break, term) = (10, 40);
                let may = terms(&["house"], &["stay open"])
                    .from(winter_break)
                    .until(term);
                let may = may.under(officers, -1).under(members, -3);
                own("housing office", may.clone())
                    .note("housing office", "co-op", may)
                    .on(winter_break)
                    .opens(open(1, 3), &[0])
                    .refused(open(1, 2), &[0])
                    .refused(open(0, 5), &[0])
                    .on(term)
                    .refused(open(1, 3), &[0])
            },
        ),
        helped(
            "whether the housing office has been told, negated",
            "Students must not change rooms until a room change has been approved by by the co-op President or their designee and Housing & Residence Life has been notified.",
            "https://scl.cornell.edu/residential-life/housing/housing-details/community-rules-standards/cooperative-housing-community-living-standards-2025-2026",
            {
                let told = "notices to the housing office, negated";
                let move_in =
                    |notices: i64| ask("student", "move into", "room 4").stating(told, -notices);
                let may = || terms(&["room 4"], &["move into"]).under(told, -1);
                // The president's yes, or the same yes handed on by a designee.
                own("co-op president", may().passes(1))
                    .note("co-op president", "designee", may().passes(1))
                    .pass(0, "student", may())
                    .note("co-op president", "student", may())
                    .opens(move_in(1), &[1])
                    .opens(move_in(1), &[2])
                    .refused(move_in(0), &[1])
                    .waits(move_in(1), &[])
            },
        ),
    ]
}

fn workshops() -> Vec<Entry> {
    vec![
        alone(
            "Consumables such as stock, drill/mill bits, adhesives,etc are NOT a right of membership.",
            "https://wiki.heatsynclabs.org/wiki/Rules",
            {
                own("the space", terms(&["machines", "consumables"], &["use"]))
                    .note("the space", "member", terms(&["machines"], &["use"]))
                    .opens(ask("member", "use", "machines"), &[0])
                    .refused(ask("member", "use", "consumables"), &[0])
            },
        ),
        alone(
            "A member shall be considered in good standing if they are current on their dues or on a current board-approved scholarship.",
            "https://wiki.heatsynclabs.org/wiki/Rules",
            {
                let come = |who| ask(who, "use as a member", "the space");
                let may = || terms(&["the space"], &["use as a member"]);
                let dues_run_out = 30;
                // Either way of standing: dues paid up to a day, or the board's scholarship.
                seat("good standing", &["treasurer", "the board"], may())
                    .note("treasurer", "member", may().until(dues_run_out))
                    .note("the board", "scholar", may())
                    .opens(come("member"), &[0])
                    .opens(come("scholar"), &[1])
                    .on(dues_run_out)
                    .refused(come("member"), &[0])
                    .opens(come("scholar"), &[1])
            },
        ),
        alone(
            "Member may not transfer their membership or any right arising therefrom.",
            "https://wiki.heatsynclabs.org/wiki/Rules",
            {
                let may = || terms(&["the space"], &["use"]);
                own("the hackerspace", may())
                    .note("the hackerspace", "member", may())
                    .pass(0, "friend", may())
                    .opens(ask("member", "use", "the space"), &[0])
                    .refused(ask("friend", "use", "the space"), &[1])
            },
        ),
        helped(
            "whether this person has been shown the machine",
            "Do not use a machine if you have not been shown how to operate it safely.",
            "https://wiki.heatsynclabs.org/wiki/Rules",
            {
                let owed = "showings still owed";
                let run = |who| ask(who, "run", "mill");
                let may = terms(&["mill"], &["run"]).under(owed, 0);
                own("the hackerspace", may.clone())
                    .note("the hackerspace", "old hand", may.clone())
                    .note("the hackerspace", "newcomer", may)
                    .knows("old hand", "mill", owed, 0)
                    .knows("newcomer", "mill", owed, 1)
                    .opens(run("old hand"), &[0])
                    .refused(run("newcomer"), &[1])
            },
        ),
        helped(
            "the tools already running on the bench",
            "When multiple tools are in being utilized on a single workbench, only one tool should be in operation at a time.",
            "https://wiki.heatsynclabs.org/wiki/Rules",
            {
                let run = |who| ask(who, "run a tool", "workbench").stating("tools running", 1);
                let may = terms(&["workbench"], &["run a tool"]).under("tools running", 1);
                own("the hackerspace", may.clone())
                    .note("the hackerspace", "one member", may.clone())
                    .note("the hackerspace", "another member", may)
                    .tally("tools running", Tally::Together)
                    .opens(run("one member"), &[0])
                    .refused(run("another member"), &[1])
                    .ends("one member", "workbench", "tools running", 1)
                    .opens(run("another member"), &[1])
            },
        ),
        alone(
            "Guests cannot use tools that require an induction, such as the laser cutter, Myford and Warco lathes, Bridgeport milling machine, planer/thicknesser, table saw, resin printer, and embroidery machine.",
            "https://rules.nottinghack.org.uk/en/latest/guests-and-visitors.html",
            {
                let hand = || terms(&["hand tools"], &["use"]);
                let laser = || terms(&["laser cutter"], &["use"]);
                let on = |who, thing| ask(who, "use", thing);
                // A member's own induction is theirs alone; what they may share is the rest.
                own("the hackspace", hand().also("laser cutter").passes(1))
                    .note("the hackspace", "member", hand().passes(1))
                    .note("the hackspace", "member", laser())
                    .pass(0, "guest", hand())
                    .pass(1, "guest", laser())
                    .pass(0, "guest", hand().also("laser cutter"))
                    .opens(on("guest", "hand tools"), &[2])
                    .opens(on("member", "laser cutter"), &[1])
                    .refused(on("guest", "laser cutter"), &[3])
                    .refused(on("guest", "laser cutter"), &[4])
            },
        ),
        alone(
            "Tools should not be removed (or borrowed) from the Hackspace at any time.",
            "https://rules.nottinghack.org.uk/en/latest/respect-the-hackspace.html",
            {
                let may = terms(&["tools"], &["use"]);
                own("the hackspace", may.clone())
                    .note("the hackspace", "member", may)
                    .opens(ask("member", "use", "tools"), &[0])
                    .refused(ask("member", "take away", "tools"), &[0])
            },
        ),
        alone(
            "you can of course leave your project to dry for up to 24 hours",
            "https://rules.nottinghack.org.uk/en/latest/storage-in-the-hackspace.html",
            {
                let leave = |hours| {
                    let asked = ask("member", "leave a project to dry", "drying racks");
                    asked.stating("hours", hours)
                };
                let may = terms(&["drying racks"], &["leave a project to dry"]).under("hours", 24);
                own("the hackspace", may.clone())
                    .note("the hackspace", "member", may)
                    .opens(leave(24), &[0])
                    .refused(leave(25), &[0])
            },
        ),
        alone(
            "The Member shall not permit the use of items checked out to him or her by any other person unless by the express permission of the Library.",
            "https://taconytoollibrary.myturn.com/library/createUser/index",
            {
                let on = |who| ask(who, "use", "borrowed drill");
                let may = || terms(&["borrowed drill"], &["use"]);
                own("the library", may())
                    .note("the library", "member", may())
                    .pass(0, "neighbor", may())
                    .note("the library", "neighbor", may())
                    .opens(on("member"), &[0])
                    .refused(on("neighbor"), &[1])
                    .opens(on("neighbor"), &[2])
            },
        ),
        helped(
            "the fines this member still owes",
            "Fines must be paid in full before borrowing additional items.",
            "https://taconytoollibrary.myturn.com/library/createUser/index",
            {
                let owed = "cents of fines owed";
                let borrow = || ask("member", "borrow", "tools");
                let may = terms(&["tools"], &["borrow"]).under(owed, 0);
                own("the library", may.clone())
                    .note("the library", "member", may)
                    .knows("member", "tools", owed, 0)
                    .opens(borrow(), &[0])
                    .knows("member", "tools", owed, 50)
                    .refused(borrow(), &[0])
            },
        ),
        helped(
            "whether another member has reserved the tool",
            "Other tools may be renewed if (a) the Member contacts the Library prior to the date the tool is due, and (b) no other Member has reserved the tool.",
            "https://taconytoollibrary.myturn.com/library/createUser/index",
            {
                let reserved = "reservations by other members";
                let renew =
                    |others| ask("member", "renew", "borrowed saw").stating(reserved, others);
                let due = 14;
                let may = terms(&["borrowed saw"], &["renew"])
                    .until(due)
                    .under(reserved, 0);
                own("the library", may.clone())
                    .note("the library", "member", may)
                    .on(due - 1)
                    .opens(renew(0), &[0])
                    .refused(renew(1), &[0])
                    .on(due)
                    .refused(renew(0), &[0])
            },
        ),
        alone(
            "The Member shall not permit the use of items checked out to him or her by any other person.",
            "https://hnltoollibrary.myturn.com",
            {
                let on = |who| ask(who, "use", "borrowed ladder");
                let may = || terms(&["borrowed ladder"], &["use"]);
                own("the library", may())
                    .note("the library", "member", may())
                    .pass(0, "neighbor", may())
                    .opens(on("member"), &[0])
                    .refused(on("neighbor"), &[1])
                    .refused(on("neighbor"), &[0])
            },
        ),
        helped(
            "how many times this member has renewed this tool",
            "Members may ask to renew each tool once if they contact HNLTL prior to the due date; however, HNLTL reserves the right to refuse or limit renewals and will do so based on demand.",
            "https://hnltoollibrary.myturn.com",
            {
                let renew = || ask("member", "renew", "borrowed saw").stating("renewals", 1);
                let due = 14;
                let may = terms(&["borrowed saw"], &["renew"])
                    .until(due)
                    .under("renewals", 1);
                // The library may refuse: the note is its yes to this renewal, written when asked.
                own("the library", may.clone())
                    .note("the library", "member", may)
                    .tally("renewals", Tally::Each)
                    .waits(renew(), &[])
                    .opens(renew(), &[0])
                    .refused(renew(), &[0])
            },
        ),
        helped(
            "how many of the four sign-up steps this member has not done",
            "Prior to borrowing tools, all Members must (a) create an account; (b) sign the Waiver and Indemnification Form; (c) have their residence confirmed by an HNLTL volunteer or staff member; (d)provide a credit/debit card to use as payment method.",
            "https://hnltoollibrary.myturn.com",
            {
                let left = "sign-up steps not done";
                let borrow = || ask("member", "borrow", "tools");
                let may = terms(&["tools"], &["borrow"]).under(left, 0);
                own("the library", may.clone())
                    .note("the library", "member", may)
                    .knows("member", "tools", left, 1)
                    .refused(borrow(), &[0])
                    .knows("member", "tools", left, 0)
                    .opens(borrow(), &[0])
            },
        ),
        alone(
            "The darkroom is only available for OUPS members.",
            "https://users.ox.ac.uk/~photo/darkroom.shtml",
            {
                let enter = |who| ask(who, "use", "darkroom");
                let may = terms(&["darkroom"], &["use"]);
                own("the society", may.clone())
                    .note("the society", "member", may)
                    .opens(enter("member"), &[0])
                    .waits(enter("visitor"), &[])
                    .refused(enter("visitor"), &[0])
            },
        ),
        alone(
            "Only students enrolled as Photography majors in the BFA program, the Photography MFA or Photography Post-Bac programs are allowed to borrow equipment that is other than for printing in the darkroom (ex: cameras, tripods, lighting, etc) from the cage.",
            "https://massart.edu/sites/default/files/PhotoLabRules.pdf",
            {
                let borrow = |who, thing| ask(who, "borrow", thing);
                let all = || terms(&["cameras", "darkroom printing kit"], &["borrow"]);
                own("the department", all())
                    .note("the department", "photography major", all())
                    .note(
                        "the department",
                        "other student",
                        terms(&["darkroom printing kit"], &["borrow"]),
                    )
                    .opens(borrow("photography major", "cameras"), &[0])
                    .opens(borrow("other student", "darkroom printing kit"), &[1])
                    .refused(borrow("other student", "cameras"), &[1])
            },
        ),
        helped(
            "the slots this student has signed up for this week",
            "You are also allowed 2 slots per week for which you may sign up at the beginning of each week.",
            "https://massart.edu/sites/default/files/PhotoLabRules.pdf",
            {
                let sign_up =
                    || ask("student", "sign up for a slot", "lab").stating("slots this week", 1);
                let may = terms(&["lab"], &["sign up for a slot"]).under("slots this week", 2);
                own("the photo lab", may.clone())
                    .note("the photo lab", "student", may)
                    .tally("slots this week", Tally::Each)
                    .opens(sign_up(), &[0])
                    .opens(sign_up(), &[0])
                    .refused(sign_up(), &[0])
            },
        ),
        alone(
            "Mandatory Sign-Off Class: To gain access to and use the darkroom, all members must attend a mandatory orientation and sign-off class.",
            "https://source.dallasmakerspace.org/x/BADzD",
            {
                let enter = |who| ask(who, "use", "darkroom");
                let may = terms(&["darkroom"], &["use"]);
                // The sign-off is a note: the class's teacher writes it when the class is done.
                own("darkroom committee", may.clone())
                    .note("darkroom committee", "signed-off member", may)
                    .opens(enter("signed-off member"), &[0])
                    .waits(enter("new member"), &[])
                    .refused(enter("new member"), &[0])
            },
        ),
        cannot(
            Judgment,
            "As a shared space always knock when entering when the 'In use' sign is on.",
            "https://source.dallasmakerspace.org/x/BADzD",
        ),
        helped(
            "the hours this member has used since their billing date",
            "Plan hours reset every month on your billing date and don't carry over.",
            "https://docs.google.com/document/d/1cFbOK8fdHeZXl7TkWNs1E_1wRQZNmuAe/export?format=txt",
            {
                let cook = |hours| ask("member", "cook", "kitchen").stating("plan hours", hours);
                // Twenty stands for whatever the member's plan gives; the words name no number.
                let may = terms(&["kitchen"], &["cook"]).under("plan hours", 20);
                own("the kitchen", may.clone())
                    .note("the kitchen", "member", may)
                    .tally("plan hours", Tally::Each)
                    .opens(cook(15), &[0])
                    // The billing date: the count starts again, and the five unused are gone.
                    .ends("member", "kitchen", "plan hours", 15)
                    .refused(cook(21), &[0])
                    .opens(cook(20), &[0])
            },
        ),
        alone(
            "You must stop using the license number on your last day of membership.",
            "https://docs.google.com/document/d/1cFbOK8fdHeZXl7TkWNs1E_1wRQZNmuAe/export?format=txt",
            {
                let trade = || ask("member", "trade under", "kitchen license number");
                let last_day = 30;
                let may = || terms(&["kitchen license number"], &["trade under"]);
                own("the kitchen", may())
                    .note("the kitchen", "member", may().until(last_day + 1))
                    .on(last_day)
                    .opens(trade(), &[0])
                    .on(last_day + 1)
                    .refused(trade(), &[0])
            },
        ),
    ]
}

fn clusters() -> Vec<Entry> {
    vec![
        cannot(
            OrderAmongWaiting,
            "Overrun QOS jobs must be submitted with the --time-min flag and are subject to preemption after 2 hours by higher priority workloads under certain circumstances.",
            "https://docs.nersc.gov/policies/resource-usage/",
        ),
        cannot(
            OrderAmongWaiting,
            "Every lab has a base Share of the community-wide system, which is governed by the Gratis Share purchased by the Faculty of Arts and Science and distributed equally to all labs.",
            "https://docs.rc.fas.harvard.edu/kb/fairshare/",
        ),
        cannot(
            OrderAmongWaiting,
            "Fairshare allows those users who have not fully used their resource grant to get higher priority for their jobs on the cluster, while making sure that those groups that have used more than their resource grant do not overuse the cluster.",
            "https://docs.rc.fas.harvard.edu/kb/fairshare/",
        ),
        helped(
            "this job's nodes as a share of the cluster's general nodes",
            "There is a maximum number of nodes allowed per job set at approximately 1/2 of the general nodes on each cluster.",
            "https://www.chpc.utah.edu/documentation/policies/2.1GeneralHPCClusterPolicies.php",
            {
                let share = "percent of the general nodes";
                let run = |percent| ask("user", "run a job", "cluster").stating(share, percent);
                let may = terms(&["cluster"], &["run a job"]).under(share, 50);
                own("the center", may.clone())
                    .note("the center", "user", may)
                    .opens(run(50), &[0])
                    .refused(run(51), &[0])
            },
        ),
        helped(
            "the nodes already running in this class",
            "There is a limit of two nodes running with this qos at any given time.",
            "https://www.chpc.utah.edu/documentation/policies/2.1GeneralHPCClusterPolicies.php",
            {
                let run =
                    |who, nodes| ask(who, "run", "long job class").stating("nodes running", nodes);
                let may = terms(&["long job class"], &["run"]).under("nodes running", 2);
                own("the center", may.clone())
                    .note("the center", "one user", may.clone())
                    .note("the center", "another user", may)
                    .tally("nodes running", Tally::Together)
                    .opens(run("one user", 1), &[0])
                    .refused(run("another user", 2), &[1])
                    .opens(run("another user", 1), &[1])
                    .refused(run("one user", 1), &[0])
            },
        ),
        helped(
            "the share of the general nodes already reserved",
            "Reservations will be for a maximum window of two weeks and a maximum of 50% of the general nodes on the cluster will be allowed to be reserved at any given time.",
            "https://www.chpc.utah.edu/documentation/policies/2.1GeneralHPCClusterPolicies.php",
            {
                let share = "percent of the general nodes reserved";
                let reserve = |who, days, percent| {
                    let asked = ask(who, "reserve nodes", "cluster");
                    asked.stating("days", days).stating(share, percent)
                };
                let may = terms(&["cluster"], &["reserve nodes"])
                    .under("days", 14)
                    .under(share, 50);
                own("the center", may.clone())
                    .note("the center", "one lab", may.clone())
                    .note("the center", "another lab", may)
                    .tally(share, Tally::Together)
                    .opens(reserve("one lab", 14, 30), &[0])
                    .refused(reserve("another lab", 15, 10), &[1])
                    .refused(reserve("another lab", 7, 21), &[1])
                    .opens(reserve("another lab", 7, 20), &[1])
            },
        ),
        alone(
            "The service can be scaled back or withdrawn at any time with no notice",
            "https://www.picopeer.net/PPA-en.shtml",
            {
                let cross = || ask("peer", "send traffic across", "node");
                let may = terms(&["node"], &["send traffic across"]);
                own("node owner", may.clone())
                    .note("node owner", "peer", may)
                    .on(1)
                    .opens(cross(), &[0])
                    .on(2)
                    .withdraw(0)
                    .refused(cross(), &[0])
            },
        ),
        cannot(
            BesideTheUse,
            "As a rule of thumb, inform all users if you are going to use more than 2 GPUs for more than 4 hours (with your Estimated Time to Completion).",
            "https://www.cse.iitd.ac.in/~soumen/vision-lab/instructions.html",
        ),
        helped(
            "the share of the server's GPUs already busy",
            "Don't launch a GPU job without checking there is available resources.",
            "https://gist.githubusercontent.com/davegreenwood/194d379e827ec39c7be6278c4d022cb7/raw",
            {
                let busy = "percent of the GPUs busy";
                let launch =
                    |who, percent| ask(who, "launch a job", "GPU server").stating(busy, percent);
                let may = terms(&["GPU server"], &["launch a job"]).under(busy, 100);
                own("the group", may.clone())
                    .note("the group", "one student", may.clone())
                    .note("the group", "another student", may)
                    .tally(busy, Tally::Together)
                    .opens(launch("one student", 75), &[0])
                    .refused(launch("another student", 50), &[1])
                    .opens(launch("another student", 25), &[1])
            },
        ),
        helped(
            "the GPUs this user already holds across the four partitions",
            "Each **user** may hold at most **16 GPUs** at once, summed across these four partitions.",
            "https://handbook.eng.kempnerinstitute.harvard.edu/_sources/s1_high_performance_computing/kempner_cluster/kempner_policies_for_responsible_use.md",
            {
                let hold = |gpus| {
                    ask("user", "hold GPUs", "the four partitions").stating("GPUs held", gpus)
                };
                let may = terms(&["the four partitions"], &["hold GPUs"]).under("GPUs held", 16);
                own("the institute", may.clone())
                    .note("the institute", "user", may)
                    .tally("GPUs held", Tally::Each)
                    .opens(hold(16), &[0])
                    .refused(hold(1), &[0])
                    .ends("user", "the four partitions", "GPUs held", 4)
                    .opens(hold(4), &[0])
            },
        ),
        helped(
            "the GPUs the lab's account already holds across the four partitions",
            "Each **account** (for example, `kempner_<lab>_lab`) may hold at most **96 GPUs** at once, summed across these four partitions.",
            "https://handbook.eng.kempnerinstitute.harvard.edu/_sources/s1_high_performance_computing/kempner_cluster/kempner_policies_for_responsible_use.md",
            {
                let hold = |who, gpus| {
                    let asked = ask(who, "hold GPUs", "the lab's account");
                    asked.stating("GPUs held", gpus)
                };
                let may = terms(&["the lab's account"], &["hold GPUs"]).under("GPUs held", 96);
                own("the institute", may.clone())
                    .note("the institute", "one labmate", may.clone())
                    .note("the institute", "another labmate", may)
                    .tally("GPUs held", Tally::Together)
                    .opens(hold("one labmate", 90), &[0])
                    .refused(hold("another labmate", 7), &[1])
                    .opens(hold("another labmate", 6), &[1])
            },
        ),
    ]
}

fn labs() -> Vec<Entry> {
    vec![
        alone(
            "All users MUST be trained by MSL staff before they can use any microscope.",
            "https://med.unc.edu/microscopy/new-users/msl-policies-for-core-facility-usage",
            {
                let on = |who| ask(who, "use", "microscope");
                let may = || terms(&["microscope"], &["use"]);
                // Being trained is a note from the staff; nobody else's hand writes one.
                own("facility staff", may())
                    .note("facility staff", "trained user", may())
                    .forged("facility staff", "trained user", "labmate", may())
                    .opens(on("trained user"), &[0])
                    .waits(on("labmate"), &[])
                    .refused(on("labmate"), &[1])
            },
        ),
        alone(
            "Training is individual, personal, and non-transferable; a user cannot train another user, no matter how experienced.",
            "https://med.unc.edu/microscopy/new-users/msl-policies-for-core-facility-usage",
            {
                let on = |who| ask(who, "use", "microscope");
                let may = || terms(&["microscope"], &["use"]);
                own("facility staff", may())
                    .note("facility staff", "trained user", may())
                    .pass(0, "labmate", may())
                    .opens(on("trained user"), &[0])
                    .refused(on("labmate"), &[1])
                    .refused(on("labmate"), &[0])
            },
        ),
        helped(
            "the long sessions this user has already booked this week",
            "Users have the privilege to book up to two sessions exceeding 4 hours each per week, more than 24 hours in advance.",
            "https://med.uth.edu/ibp/cam/policies/",
            {
                let (long, ahead) = ("long sessions this week", "hours ahead, negated");
                let book = |hours: i64| {
                    let asked = ask("user", "book a session over four hours", "microscope");
                    asked.stating(long, 1).stating(ahead, -hours)
                };
                let may = terms(&["microscope"], &["book a session over four hours"]);
                let may = may.under(long, 2).under(ahead, -25);
                own("the facility", may.clone())
                    .note("the facility", "user", may)
                    .tally(long, Tally::Each)
                    .refused(book(24), &[0])
                    .opens(book(25), &[0])
                    .opens(book(48), &[0])
                    .refused(book(48), &[0])
            },
        ),
        helped(
            "how many Level 1 users from this lab have used the instrument today",
            "No more than two Level 1 users from the same lab may use the same instrument on the same day.",
            "https://www.mcgill.ca/femr/user-access/idea-elan-infinity-x-core-facility-management-system/cfms-booking-policy",
            {
                let today = "Level 1 users from the lab today";
                let on = |who| ask(who, "use", "instrument").stating(today, 1);
                let may = || terms(&["instrument"], &["use"]).under(today, 2);
                own("the facility", may())
                    .note("the facility", "first labmate", may())
                    .note("the facility", "second labmate", may())
                    .note("the facility", "third labmate", may())
                    .tally(today, Tally::Together)
                    .opens(on("first labmate"), &[0])
                    .opens(on("second labmate"), &[1])
                    .refused(on("third labmate"), &[2])
            },
        ),
        alone(
            "Reservations may not be made more than 30 days in advance.",
            "https://www.mcgill.ca/femr/user-access/idea-elan-infinity-x-core-facility-management-system/cfms-booking-policy",
            {
                let reserve =
                    |days| ask("user", "reserve", "instrument").stating("days ahead", days);
                let may = terms(&["instrument"], &["reserve"]).under("days ahead", 30);
                own("the facility", may.clone())
                    .note("the facility", "user", may)
                    .opens(reserve(30), &[0])
                    .refused(reserve(31), &[0])
            },
        ),
        alone(
            "The person who makes the reservation must be the person who operates the instrument during that session.",
            "https://utsouthwestern.edu/research/core-facilities/emcf/policies/sign-up-and-cancellation.html",
            {
                let operate = |who| ask(who, "operate", "instrument");
                let (starts, ends) = (10, 11);
                let may = || terms(&["instrument"], &["operate"]);
                // The reservation is a note for the session, to the one who made it.
                own("the facility", may())
                    .note("the facility", "booker", may().from(starts).until(ends))
                    .pass(0, "labmate", may().from(starts).until(ends))
                    .on(starts)
                    .opens(operate("booker"), &[0])
                    .refused(operate("labmate"), &[0])
                    .refused(operate("labmate"), &[1])
            },
        ),
        cannot(
            BesideTheUse,
            "Due to heavy use of EMCF equipment, reservations must be cancelled at least 24 hours before the scheduled start time. Failure to cancel within this period will result in the user or PI being billed for the entire scheduled duration.",
            "https://utsouthwestern.edu/research/core-facilities/emcf/policies/sign-up-and-cancellation.html",
        ),
    ]
}

fn money() -> Vec<Entry> {
    vec![
        cannot(
            ShareOfAGroup,
            "No money shall be spent unless it is an approved budget item or voted on by members at the regular club meeting.",
            "https://ccfruitandnuts.ucanr.edu/sites/default/files/2017-07/266217.pdf",
        ),
        cannot(
            ShareOfAGroup,
            "All checks must have two signatures. No two signatures should be from the same family.",
            "https://ccfruitandnuts.ucanr.edu/sites/default/files/2017-07/266217.pdf",
        ),
        cannot(
            WhoTheyAreToEachOther,
            "A signer should not sign on a check made out to himself or herself.",
            "https://ccfruitandnuts.ucanr.edu/sites/default/files/2017-07/266217.pdf",
        ),
        cannot(
            ShareOfAGroup,
            "This means 2 of the signatories must go to the bank together to withdraw club money or even just to ask about the account.",
            "https://rusu.rmit.edu.au/wp-content/uploads/2025/03/1_RUSU-CLUBS-GUIDE-TO-CLUB-BANK-ACCOUNTS.pdf",
        ),
        helped(
            "what would be left in the account after this withdrawal, negated",
            "MINIMUM BALANCE: There must be at least $50 in you Club account all times.",
            "https://rusu.rmit.edu.au/wp-content/uploads/2025/03/1_RUSU-CLUBS-GUIDE-TO-CLUB-BANK-ACCOUNTS.pdf",
            {
                let left = "dollars left in the account, negated";
                let draw = |after: i64| {
                    ask("treasurer", "withdraw from", "club account").stating(left, -after)
                };
                let may = terms(&["club account"], &["withdraw from"]).under(left, -50);
                own("the student union", may.clone())
                    .note("the student union", "treasurer", may)
                    .opens(draw(50), &[0])
                    .refused(draw(49), &[0])
            },
        ),
        cannot(
            ShareOfAGroup,
            "APPROVALS: All spending of clubs’ funds must be approved at a Club Executive meeting BEFORE the money is spent. This approval must be recorded in the Minutes (written record) of the meeting.",
            "https://rusu.rmit.edu.au/wp-content/uploads/2025/03/1_RUSU-CLUBS-GUIDE-TO-CLUB-BANK-ACCOUNTS.pdf",
        ),
        cannot(
            ShareOfAGroup,
            "A minimum of two signatures is required to conduct any financial transaction.",
            "https://msumcmaster.ca/app/uploads/2025/01/Services-OP-Clubs-Ops-Clubs-Financial-Procedures-revised-24G.pdf",
        ),
        alone(
            "Signing authority cannot be transferred to another individual unless expressly authorized by appropriate MSU staff;",
            "https://msumcmaster.ca/app/uploads/2025/01/Services-OP-Clubs-Ops-Clubs-Financial-Procedures-revised-24G.pdf",
            {
                let sign = |who| ask(who, "sign for", "club account");
                let may = || terms(&["club account"], &["sign for"]);
                own("union staff", may())
                    .note("union staff", "treasurer", may())
                    .pass(0, "friend", may())
                    .note("union staff", "new treasurer", may())
                    .opens(sign("treasurer"), &[0])
                    .refused(sign("friend"), &[1])
                    .opens(sign("new treasurer"), &[2])
            },
        ),
        helped(
            "what the club has already spent on appreciation, per member",
            "Of Club revenues (excluding any MSU Clubs funding), a maximum of $15 per person may be spent on member appreciation;",
            "https://msumcmaster.ca/app/uploads/2025/01/Services-OP-Clubs-Ops-Clubs-Financial-Procedures-revised-24G.pdf",
            {
                let each = "dollars per member";
                let treat = |dollars| {
                    let asked = ask("club", "spend on member appreciation", "club revenues");
                    asked.stating(each, dollars)
                };
                let may =
                    terms(&["club revenues"], &["spend on member appreciation"]).under(each, 15);
                own("the student union", may.clone())
                    .note("the student union", "club", may)
                    .tally(each, Tally::Each)
                    .opens(treat(10), &[0])
                    .opens(treat(5), &[0])
                    .refused(treat(1), &[0])
            },
        ),
        alone(
            "Authority to approve any expenditure up to $500 is granted to the Treasurer, President, and Vice President.",
            "https://d3n8a8pro7vhmx.cloudfront.net/chicagocooperative/pages/2420/attachments/original/1603679493/Chicago_Market_cost_control_proceedures_09.2018.pdf",
            {
                let approve = |who, dollars| {
                    let asked = ask(who, "approve an expenditure", "co-op funds");
                    asked.stating("dollars", dollars)
                };
                let may = || terms(&["co-op funds"], &["approve an expenditure"]);
                own("the board", may())
                    .note("the board", "treasurer", may().under("dollars", 500))
                    .note("the board", "president", may().under("dollars", 500))
                    .note("the board", "vice president", may().under("dollars", 500))
                    .opens(approve("treasurer", 500), &[0])
                    .opens(approve("vice president", 1), &[2])
                    .refused(approve("president", 501), &[1])
                    .waits(approve("committee chair", 20), &[])
            },
        ),
        cannot(
            Judgment,
            "Each committee must provide, at a minimum, two (2) estimates—though 3 is preferred—for any expenditure in excess of $500 prior to seeking approval and whenever possible.",
            "https://d3n8a8pro7vhmx.cloudfront.net/chicagocooperative/pages/2420/attachments/original/1603679493/Chicago_Market_cost_control_proceedures_09.2018.pdf",
        ),
        helped(
            "what the board has spent from operating funds this fiscal year",
            "During each fiscal year, the board of directors has the authority to spend the operating funds of the co-op up to the amount of the total operating budget.",
            "https://oldgracehousingcoop.ca/wp-content/uploads/2024/06/2024.05.21-Financial-Management-Policy-Approved.pdf",
            {
                let spend = |dollars| {
                    ask("the board", "spend", "operating funds").stating("dollars", dollars)
                };
                let fiscal_year_ends = 365;
                // 100,000 stands for the operating budget the members approved.
                let may = terms(&["operating funds"], &["spend"]).until(fiscal_year_ends);
                let may = may.under("dollars", 100_000);
                own("the members", may.clone())
                    .note("the members", "the board", may)
                    .tally("dollars", Tally::Each)
                    .opens(spend(99_000), &[0])
                    .refused(spend(1_001), &[0])
                    .opens(spend(1_000), &[0])
                    .on(fiscal_year_ends)
                    .refused(spend(0), &[0])
            },
        ),
        cannot(
            BesideTheUse,
            "The board must present a revised budget to members if it projects that the previously approved maximum will be exceeded by 10% or more.",
            "https://oldgracehousingcoop.ca/wp-content/uploads/2024/06/2024.05.21-Financial-Management-Policy-Approved.pdf",
        ),
        alone(
            "The board of directors must directly approve contracts and other documents that commit the co-op to spend Replacement Reserve Funds in excess of $5,000.",
            "https://oldgracehousingcoop.ca/wp-content/uploads/2024/06/2024.05.21-Financial-Management-Policy-Approved.pdf",
            {
                let commit = |dollars| {
                    let asked = ask("manager", "commit", "replacement reserve funds");
                    asked.stating("dollars", dollars)
                };
                let may = || terms(&["replacement reserve funds"], &["commit"]);
                // Up to 5,000 by standing word; past it, the board's own yes to that contract.
                own("the board", may())
                    .note("the board", "manager", may().under("dollars", 5_000))
                    .note("the board", "manager", may())
                    .opens(commit(5_000), &[0])
                    .refused(commit(5_001), &[0])
                    .opens(commit(5_001), &[1])
            },
        ),
        cannot(
            ShareOfAGroup,
            "A board member, at their discretion, for purchases under $50 in value. A board member, with the approval of a majority of the board, for purchases over $50.",
            "https://wiki.heatsynclabs.org/wiki/Finances",
        ),
        alone(
            "All reimbursement requests must include a receipt for the expense without exception or payment will not occur.",
            "https://dallasmakerspace.org/wiki/Reimbursement_Policies",
            {
                // A ceiling only caps, so the least of one receipt is a cap on the count negated.
                let receipts = "receipts attached, negated";
                let claim = |attached: i64| {
                    ask("member", "be repaid", "an expense").stating(receipts, -attached)
                };
                let may = terms(&["an expense"], &["be repaid"]).under(receipts, -1);
                own("the treasurer", may.clone())
                    .note("the treasurer", "member", may)
                    .opens(claim(1), &[0])
                    .refused(claim(0), &[0])
            },
        ),
        alone(
            "Do not spend money expecting reimbursement unless the Lead Maintainers approve the expense before it is incurred.",
            "https://docs.brew.sh/Expense-and-Reimbursement-Policy",
            {
                let spend = || ask("maintainer", "spend to be repaid", "an expense");
                let approved = 5;
                let may = || terms(&["an expense"], &["spend to be repaid"]);
                own("lead maintainers", may())
                    .note("lead maintainers", "maintainer", may().from(approved))
                    .on(approved - 1)
                    .waits(spend(), &[])
                    .refused(spend(), &[0])
                    .on(approved)
                    .opens(spend(), &[0])
            },
        ),
        alone(
            "The approval should record what Homebrew is paying for and the maximum amount or budget.",
            "https://docs.brew.sh/Expense-and-Reimbursement-Policy",
            {
                let pay =
                    |thing, dollars| ask("maintainer", "charge", thing).stating("dollars", dollars);
                let may = |things: &[Name]| terms(things, &["charge"]);
                // The approval names what is paid for and the most it may cost.
                own(
                    "lead maintainers",
                    may(&["conference travel", "a new laptop"]),
                )
                .note(
                    "lead maintainers",
                    "maintainer",
                    may(&["conference travel"]).under("dollars", 800),
                )
                .opens(pay("conference travel", 800), &[0])
                .refused(pay("conference travel", 801), &[0])
                .refused(pay("a new laptop", 800), &[0])
            },
        ),
        helped(
            "what the extra costs so far come to, in euros and as a share of the project's budget",
            "If unexpected additional costs come up in big projects, the project manager has the right to approve expenses for 5% of the project budget, and up to a maximum of 500€.",
            "https://docs.postmarketos.org/policies-and-processes/governance/finances/expenditures.html",
            {
                let share = "hundredths of a percent of the budget";
                let extra = |project, euros, points| {
                    let asked = ask("project manager", "approve extra costs", project);
                    asked.stating("euros", euros).stating(share, points)
                };
                // One project budgeted at 4,000 euros, one at 20,000.
                let may = terms(&["small project", "big project"], &["approve extra costs"]);
                let may = may.under("euros", 500).under(share, 500);
                own("the team", may.clone())
                    .note("the team", "project manager", may)
                    .tally("euros", Tally::Each)
                    .tally(share, Tally::Each)
                    .opens(extra("small project", 200, 500), &[0])
                    .refused(extra("small project", 4, 10), &[0])
                    .opens(extra("big project", 500, 250), &[0])
                    .refused(extra("big project", 2, 1), &[0])
            },
        ),
        alone(
            "Some Core Team members are admins on Open Collective and could in theory approve expenses, but they must not do it. Approving expenses must only be done by the finance team.",
            "https://docs.postmarketos.org/policies-and-processes/governance/finances/expenditures.html",
            {
                let paid = || ask("contributor", "be paid", "an expense");
                let may = || terms(&["an expense"], &["be paid"]);
                // An admin on the payment site can press approve; that hand is not in the seat.
                own("finance team", may())
                    .note("finance team", "contributor", may())
                    .forged("finance team", "core team admin", "contributor", may())
                    .opens(paid(), &[0])
                    .refused(paid(), &[1])
            },
        ),
    ]
}

fn lending() -> Vec<Entry> {
    vec![
        helped(
            "the people already on this member's account",
            "Up to five (5) people can be assigned to a Member’s account, including the Member and four (4) Additional Drivers.",
            "https://www.pegcitycarcoop.ca/wp-content/uploads/2024/02/Member-Manual-Effective-March-15-2024.pdf",
            {
                let people = "people on the account";
                let add = |count| {
                    ask("member", "add a driver", "member's account").stating(people, count)
                };
                let may = terms(&["member's account"], &["add a driver"]).under(people, 5);
                own("the co-op", may.clone())
                    .note("the co-op", "member", may)
                    .tally(people, Tally::Together)
                    .opens(add(5), &[0])
                    .refused(add(1), &[0])
                    .ends("member", "member's account", people, 1)
                    .opens(add(1), &[0])
            },
        ),
        cannot(
            BesideTheUse,
            "If the gas level is at or below ¼ tank during a Trip, we ask that Members fuel up.",
            "https://www.pegcitycarcoop.ca/wp-content/uploads/2024/02/Member-Manual-Effective-March-15-2024.pdf",
        ),
        alone(
            "Any irregular non-fuel expenses (e.g. engine oil) must be approved by Peg City Car Co-op Staff.",
            "https://www.pegcitycarcoop.ca/wp-content/uploads/2024/02/Member-Manual-Effective-March-15-2024.pdf",
            {
                let charge = |thing| ask("member", "charge to the co-op", thing);
                let may = |things: &[Name]| terms(things, &["charge to the co-op"]);
                own("co-op staff", may(&["fuel", "engine oil"]))
                    .note("co-op staff", "member", may(&["fuel"]))
                    .note("co-op staff", "member", may(&["engine oil"]))
                    .opens(charge("fuel"), &[0])
                    .refused(charge("engine oil"), &[0])
                    .opens(charge("engine oil"), &[1])
            },
        ),
        cannot(
            NothingToOpen,
            "The current rates and fees for using the Co-op Vehicles are set out in the Rate Sheet (Appendix A) and on the website and may change from time to time without notice.",
            "https://www.pegcitycarcoop.ca/wp-content/uploads/2024/02/Member-Manual-Effective-March-15-2024.pdf",
        ),
        alone(
            "Only approved HOURCAR members can drive a vehicle",
            "https://handbook.hourcar.org/Membership/fees/",
            {
                let drive = |who| ask(who, "drive", "shared car");
                let may = || terms(&["shared car"], &["drive"]);
                own("the car share", may())
                    .note("the car share", "member", may())
                    .pass(0, "friend", may())
                    .opens(drive("member"), &[0])
                    .refused(drive("friend"), &[0])
                    .refused(drive("friend"), &[1])
            },
        ),
        alone(
            "Hut Booking Procedure (Only members who are hut key holders may book huts)",
            "https://www.mcsacapetown.co.za/access-properties/rules-bookings/",
            {
                let at_hut = |who, op| ask(who, op, "hut");
                own("the club", terms(&["hut"], &["stay", "book"]))
                    .note("the club", "key holder", terms(&["hut"], &["stay", "book"]))
                    .note("the club", "member", terms(&["hut"], &["stay"]))
                    .opens(at_hut("key holder", "book"), &[0])
                    .opens(at_hut("member", "stay"), &[1])
                    .refused(at_hut("member", "book"), &[1])
            },
        ),
        alone(
            "The huts can be booked up to two months in advance.",
            "https://www.mcsacapetown.co.za/access-properties/rules-bookings/",
            {
                let book =
                    |months| ask("key holder", "book", "hut").stating("months ahead", months);
                let may = terms(&["hut"], &["book"]).under("months ahead", 2);
                own("the club", may.clone())
                    .note("the club", "key holder", may)
                    .opens(book(2), &[0])
                    .refused(book(3), &[0])
            },
        ),
        alone(
            "NB: Hut keys, and their associated booking privileges – earned by meeting a number of specific requirements – are NOT transferable between members.",
            "https://www.mcsacapetown.co.za/access-properties/rules-bookings/",
            {
                let book = |who| ask(who, "book", "hut");
                let may = || terms(&["hut"], &["book"]);
                own("the club", may())
                    .note("the club", "key holder", may())
                    .pass(0, "member", may())
                    .opens(book("key holder"), &[0])
                    .refused(book("member"), &[1])
                    .refused(book("member"), &[0])
            },
        ),
        alone(
            "If the leader is unable to attend, the booking must be cancelled, or transferred to another key-holding member only.",
            "https://www.mcsacapetown.co.za/access-properties/rules-bookings/",
            {
                let stay = |who| ask(who, "stay", "hut on the booked weekend");
                let trip = || terms(&["hut on the booked weekend"], &["stay"]);
                // The booking may change hands once; a key is each holder's own.
                own("bookings", trip().passes(1))
                    .and("hut keys", &["the club"], trip())
                    .note("bookings", "leader", trip().passes(1))
                    .note("the club", "leader", trip())
                    .note("the club", "key holder", trip())
                    .pass(0, "key holder", trip())
                    .pass(0, "friend", trip())
                    .opens(stay("leader"), &[0, 1])
                    .opens(stay("key holder"), &[3, 2])
                    .waits(stay("friend"), &[4])
            },
        ),
        alone(
            "New Members who joined from December 2023 onwards and who are not yet “hut eligible”, will pay the guest fee and cannot take guests.",
            "https://www.mcsacapetown.co.za/access-properties/rules-bookings/",
            {
                let stay = |who| ask(who, "stay", "hut");
                let may = || terms(&["hut"], &["stay"]);
                // The fee is the treasurer's. The door's part: a new member's note goes no further.
                own("the club", may().passes(1))
                    .note("the club", "eligible member", may().passes(1))
                    .note("the club", "new member", may())
                    .pass(0, "guest", may())
                    .pass(1, "guest", may())
                    .opens(stay("guest"), &[2])
                    .opens(stay("new member"), &[1])
                    .refused(stay("guest"), &[3])
            },
        ),
        alone(
            "Only clubs and individual members affiliated to the British Mountaineering Council or Mountaineering Scotland may use the hut.",
            "https://www.thebmc.co.uk/alex-macintyre-memorial-hut",
            {
                let stay = |who| ask(who, "stay", "hut");
                let may = || terms(&["hut"], &["stay"]);
                seat(
                    "the hut",
                    &["the BMC", "Mountaineering Scotland"],
                    may().passes(1),
                )
                .note("the BMC", "climber", may())
                .note("Mountaineering Scotland", "club", may().passes(1))
                .pass(1, "club member", may())
                .forged("the hut", "another federation", "visitor", may())
                .opens(stay("climber"), &[0])
                .opens(stay("club member"), &[2])
                .refused(stay("visitor"), &[3])
            },
        ),
        helped(
            "the guests this member has with them",
            "Each club or individual member is allowed to bring one guest only.",
            "https://www.thebmc.co.uk/alex-macintyre-memorial-hut",
            {
                let bring = || ask("member", "bring a guest", "hut").stating("guests", 1);
                let may = terms(&["hut"], &["bring a guest"]).under("guests", 1);
                // Passes bound how far a note travels, not how many it reaches: the hut counts.
                own("the hut", may.clone())
                    .note("the hut", "member", may)
                    .tally("guests", Tally::Each)
                    .opens(bring(), &[0])
                    .refused(bring(), &[0])
                    .ends("member", "hut", "guests", 1)
                    .opens(bring(), &[0])
            },
        ),
        cannot(
            BesideTheUse,
            "In the event that a club or group reserves the whole hut and has prepaid but still has vacant spaces, then those places should be given up to any member (individual or of other clubs) wanting accommodation on the day.",
            "https://www.thebmc.co.uk/alex-macintyre-memorial-hut",
        ),
        helped(
            "the packets this member has borrowed this season, in all and of each variety",
            "Limit: Members may borrow up to 10 seed packets per growing season and no more than two packets of any one variety.",
            "https://libguides.umflint.edu/c.php?g=1422568",
            {
                let (season, variety) = ("packets this season", "packets of this variety");
                let borrow = |seeds, packets| {
                    let asked = ask("member", "borrow", seeds);
                    asked.stating(season, packets).stating(variety, packets)
                };
                let kinds = ["tomato", "bean", "pea", "kale", "corn", "squash"];
                let may = terms(&kinds, &["borrow"])
                    .under(season, 10)
                    .under(variety, 2);
                let book = own("seed library", may.clone())
                    .note("seed library", "member", may)
                    .tally(season, Tally::Across)
                    .tally(variety, Tally::Each)
                    .opens(borrow("tomato", 2), &[0])
                    .refused(borrow("tomato", 1), &[0]);
                let book = (kinds[1..5].iter())
                    .fold(book, |book, seeds| book.opens(borrow(seeds, 2), &[0]));
                book.refused(borrow("squash", 1), &[0])
            },
        ),
        alone(
            "Tasks which have not been approved by CTB will not be insured and these tasks must not be completed.",
            "https://tol2.timebanking.org/downloads/ChesterfieldTB_T&Cs.pdf",
            {
                let carry_out = || ask("member", "carry out", "garden tidy for a neighbor");
                let may = terms(&["garden tidy for a neighbor"], &["carry out"]);
                own("the timebank", may.clone())
                    .note("the timebank", "member", may)
                    .waits(carry_out(), &[])
                    .opens(carry_out(), &[0])
            },
        ),
        alone(
            "You may choose not to accept any task at any time.",
            "https://tol2.timebanking.org/downloads/ChesterfieldTB_T&Cs.pdf",
            {
                let give = || ask("the timebank", "give a task to", "member's time");
                let may = terms(&["member's time"], &["give a task to"]);
                // The member's own yes each time; without it nothing is theirs to do.
                own("member", may.clone())
                    .note("member", "the timebank", may)
                    .opens(give(), &[0])
                    .waits(give(), &[])
                    .refused(give().told_no_by("member"), &[])
            },
        ),
        alone(
            "Not to bring friends or relatives to a Member’s home or venue at time of exchange;",
            "https://tol2.timebanking.org/downloads/ChesterfieldTB_T&Cs.pdf",
            {
                let come = |who| ask(who, "come to", "member's home");
                let may = || terms(&["member's home"], &["come to"]);
                own("member at home", may())
                    .note("member at home", "helper", may())
                    .pass(0, "helper's friend", may())
                    .opens(come("helper"), &[0])
                    .refused(come("helper's friend"), &[1])
                    .refused(come("helper's friend"), &[0])
            },
        ),
        helped(
            "how many adults are supervising, negated",
            "Individuals under the age of 18 may only be involved in exchanges with consent of their parent or legal guardian and with adult supervision.",
            "https://hourexchangeportland.org/pdf/HXPHandbook.pdf",
            {
                let adults = "adults supervising, negated";
                let join = |watching: i64| {
                    ask("young member", "take part in", "exchange").stating(adults, -watching)
                };
                let may = terms(&["exchange"], &["take part in"]).under(adults, -1);
                own("guardian", may.clone())
                    .note("guardian", "young member", may)
                    .opens(join(1), &[0])
                    .refused(join(0), &[0])
                    .waits(join(1), &[])
            },
        ),
        alone(
            "No Member or their Invitee may use the Car if the Member is not at the part time or dedicated desk level or above.",
            "https://docs.google.com/document/d/1Vmel0IcbBerBexOMTu_esoDMZQtobcyrCi_BIdriYaI/export?format=txt",
            {
                let on = |who, thing| ask(who, "use", thing);
                let may = |things: &[Name]| terms(things, &["use"]);
                own("the community", may(&["desk", "car"]).passes(1))
                    .note(
                        "the community",
                        "desk member",
                        may(&["desk", "car"]).passes(1),
                    )
                    .note("the community", "drop-in member", may(&["desk"]).passes(1))
                    .pass(0, "invitee", may(&["car"]))
                    .pass(1, "another invitee", may(&["desk", "car"]))
                    .opens(on("desk member", "car"), &[0])
                    .opens(on("invitee", "car"), &[2])
                    .refused(on("drop-in member", "car"), &[1])
                    .refused(on("another invitee", "car"), &[3])
            },
        ),
        helped(
            "the plots this household already holds",
            "Each household is limited to one raised bed or plot.",
            "https://rutgersgardens.rutgers.edu/community-garden-rules",
            {
                let take = || ask("household", "take a plot", "garden").stating("plots held", 1);
                let may = terms(&["garden"], &["take a plot"]).under("plots held", 1);
                own("the garden", may.clone())
                    .note("the garden", "household", may)
                    .tally("plots held", Tally::Each)
                    .opens(take(), &[0])
                    .refused(take(), &[0])
                    .ends("household", "garden", "plots held", 1)
                    .opens(take(), &[0])
            },
        ),
        alone(
            "Entering another plot, even if it contains rotting produce or weeds, is strictly prohibited without explicit permission from the plot owner.",
            "https://rutgersgardens.rutgers.edu/community-garden-rules",
            {
                let enter = || ask("neighbor", "enter", "plot");
                let may = terms(&["plot"], &["enter"]);
                own("plot owner", may.clone())
                    .note("plot owner", "neighbor", may)
                    .waits(enter(), &[])
                    .opens(enter(), &[0])
                    .refused(enter().told_no_by("plot owner"), &[])
            },
        ),
        alone(
            "Gardeners are not permitted to transfer or pass their plots to others.",
            "https://rutgersgardens.rutgers.edu/community-garden-rules",
            {
                let tend = |who| ask(who, "tend", "plot");
                let may = || terms(&["plot"], &["tend"]);
                own("the garden", may())
                    .note("the garden", "gardener", may())
                    .pass(0, "friend", may())
                    .opens(tend("gardener"), &[0])
                    .refused(tend("friend"), &[1])
                    .refused(tend("friend"), &[0])
            },
        ),
        helped(
            "whether this gardener has signed the application and release form",
            "Gardening families and groups may have multiple gardeners tending their plot so long as each additional family or group member has signed the application and release form as a secondary gardener.",
            "https://sites.google.com/view/proctor-community-garden/rules",
            {
                let unsigned = "forms not yet signed";
                let tend = |who| ask(who, "tend", "plot");
                let may = || terms(&["plot"], &["tend"]).under(unsigned, 0);
                own("the garden", may().passes(1))
                    .note("the garden", "plot holder", may().passes(1))
                    .pass(0, "sister", may())
                    .knows("plot holder", "plot", unsigned, 0)
                    .knows("sister", "plot", unsigned, 1)
                    .opens(tend("plot holder"), &[0])
                    .refused(tend("sister"), &[1])
                    .knows("sister", "plot", unsigned, 0)
                    .opens(tend("sister"), &[1])
            },
        ),
        helped(
            "the plots this gardener already holds",
            "All gardeners are limited to a maximum of two plots in the garden.",
            "https://sites.google.com/view/proctor-community-garden/rules",
            {
                let take = || ask("gardener", "take a plot", "garden").stating("plots held", 1);
                let may = terms(&["garden"], &["take a plot"]).under("plots held", 2);
                own("the garden", may.clone())
                    .note("the garden", "gardener", may)
                    .tally("plots held", Tally::Each)
                    .opens(take(), &[0])
                    .opens(take(), &[0])
                    .refused(take(), &[0])
            },
        ),
    ]
}

fn projects() -> Vec<Entry> {
    vec![
        alone(
            "Sponsors must be reviewers or approvers in at least one OWNERS file within one of the [Kubernetes GitHub organizations]*.",
            "https://raw.githubusercontent.com/kubernetes/community/master/community-membership.md",
            {
                let join = || ask("applicant", "join", "the organization");
                let may = || terms(&["the organization"], &["join"]);
                // Whose sponsorship counts: only a hand that reviews or approves somewhere.
                own("sponsors", may())
                    .note("sponsors", "applicant", may())
                    .forged("sponsors", "member who reviews nothing", "applicant", may())
                    .opens(join(), &[0])
                    .refused(join(), &[1])
            },
        ),
        cannot(
            WhoTheyAreToEachOther,
            "Sponsors must be from multiple member companies to demonstrate integration across community.",
            "https://raw.githubusercontent.com/kubernetes/community/master/community-membership.md",
        ),
        alone(
            "**Note:** Acceptance of code contributions requires at least one approver in addition to the assigned reviewers.",
            "https://raw.githubusercontent.com/kubernetes/community/master/community-membership.md",
            {
                let merge = || ask("author", "merge", "change");
                let may = || terms(&["change"], &["merge"]);
                own("assigned reviewer", may())
                    .and("approvers", &["one approver", "another approver"], may())
                    .note("assigned reviewer", "author", may())
                    .note("another approver", "author", may())
                    .opens(merge(), &[0, 1])
                    .waits(merge(), &[0])
            },
        ),
        alone(
            "Push access to <https://github.com/django/django/> SHALL be removed from all persons not designated as Mergers.",
            "https://raw.githubusercontent.com/django/deps/main/final/0010-new-governance.rst",
            {
                let push = |who| ask(who, "push to", "repository");
                let may = || terms(&["repository"], &["push to"]);
                own("steering council", may())
                    .note("steering council", "merger", may())
                    .note("steering council", "former committer", may())
                    .on(1)
                    .withdraw(1)
                    .opens(push("merger"), &[0])
                    .refused(push("former committer"), &[1])
            },
        ),
        cannot(
            Judgment,
            "Administrator permissions are granted indefinitely, and are removed only upon request, under circumstances involving high-level intervention (see § Grievances below), or due to inactivity.",
            "https://en.wikipedia.org/wiki/Wikipedia:Administrators",
        ),
        cannot(
            BehindTheKey,
            "Only humans can legally certify the Developer Certificate of Origin (DCO).",
            "https://raw.githubusercontent.com/torvalds/linux/master/Documentation/process/coding-assistants.rst",
        ),
        cannot(
            BesideTheUse,
            "AI usage must be disclosed (in the PR description for AI-assisted PRs, or next to AI-assisted text).",
            "https://llvm.org/docs/AIToolPolicy.html",
        ),
        cannot(
            BehindTheKey,
            "AI tools must not be used to fix GitHub issues labelled good first issue.",
            "https://llvm.org/docs/AIToolPolicy.html",
        ),
        cannot(
            WhoTheyAreToEachOther,
            "A person may hold several posts, except that the Project Leader, Project Secretary and the Chair of the Technical Committee must be distinct, and that the Leader cannot appoint themselves as their own Delegate.",
            "https://www.debian.org/devel/constitution",
        ),
        alone(
            "Once a particular decision has been delegated and made the Project Leader may not withdraw that delegation; however, they may withdraw an ongoing delegation of particular area of responsibility.",
            "https://www.debian.org/devel/constitution",
            {
                let decide = || ask("delegate", "decide", "release matters");
                let may = terms(&["release matters"], &["decide"]);
                // What was decided stays decided: its receipt still replays after the withdrawal.
                own("project leader", may.clone())
                    .note("project leader", "delegate", may)
                    .on(1)
                    .opens(decide(), &[0])
                    .on(2)
                    .withdraw(0)
                    .refused(decide(), &[0])
            },
        ),
    ]
}

fn bots() -> Vec<Entry> {
    vec![
        alone(
            "The operation of unapproved bots, or use of approved bots in ways outside their approved conditions of operation, is prohibited and may in some cases lead to blocking of the user account and possible sanctions for the operator.",
            "https://en.wikipedia.org/wiki/Wikipedia:Bot_policy",
            {
                let run = |who, task| ask(who, task, "articles");
                own(
                    "approvals group",
                    terms(&["articles"], &["fix dead links", "rename pages"]),
                )
                .note(
                    "approvals group",
                    "approved bot",
                    terms(&["articles"], &["fix dead links"]),
                )
                .opens(run("approved bot", "fix dead links"), &[0])
                .refused(run("approved bot", "rename pages"), &[0])
                .waits(run("unapproved bot", "fix dead links"), &[])
            },
        ),
        helped(
            "the edits this bot has made in the current minute",
            "The generally-accepted norm has been that a bot's maximum edit rate should not exceed twenty edits per minute without explicit approval.",
            "https://en.wikipedia.org/wiki/Wikipedia:Bot_policy",
            {
                let rate = "edits this minute";
                let edit = |edits| ask("bot", "edit", "pages").stating(rate, edits);
                let may = |edits| terms(&["pages"], &["edit"]).under(rate, edits);
                // Sixty stands for whatever higher rate an explicit approval names.
                own("approvals group", may(60))
                    .note("approvals group", "bot", may(20))
                    .note("approvals group", "bot", may(60))
                    .tally(rate, Tally::Each)
                    .opens(edit(20), &[0])
                    .refused(edit(1), &[0])
                    .opens(edit(1), &[1])
            },
        ),
        alone(
            "All bots that make any logged actions (such as editing pages, uploading files or creating accounts) must be approved for each of these tasks before they may operate.",
            "https://en.wikipedia.org/wiki/Wikipedia:Bot_policy",
            {
                let run = |task| ask("bot", task, "pages");
                let may = |tasks: &[Name]| terms(&["pages"], tasks);
                own(
                    "approvals group",
                    may(&["archive talk pages", "create accounts"]),
                )
                .note("approvals group", "bot", may(&["archive talk pages"]))
                .note("approvals group", "bot", may(&["create accounts"]))
                .opens(run("archive talk pages"), &[0])
                .refused(run("create accounts"), &[0])
                .opens(run("create accounts"), &[1])
            },
        ),
        cannot(
            BesideTheUse,
            "However, there must be a permanent record of a community discussion and decision on the Community forum or this Wiki because we have no control over how long these platforms will exist or how long they will keep information available.",
            "https://wiki.openstreetmap.org/wiki/Automated_Edits_code_of_conduct",
        ),
        alone(
            "Contributors must create a separate account in order to operate a bot.",
            "https://www.wikidata.org/wiki/Wikidata:Bots",
            {
                let run = |who, how| ask(who, how, "items");
                own(
                    "the community",
                    terms(&["items"], &["edit by hand", "edit by bot"]),
                )
                .note(
                    "the community",
                    "contributor",
                    terms(&["items"], &["edit by hand"]),
                )
                .note(
                    "the community",
                    "contributor's bot account",
                    terms(&["items"], &["edit by bot"]),
                )
                .opens(run("contributor's bot account", "edit by bot"), &[1])
                .refused(run("contributor", "edit by bot"), &[0])
                .refused(run("contributor", "edit by bot"), &[1])
            },
        ),
        helped(
            "the test edits this bot has made",
            "The bot operator should do a test run of between 50 and 250 edits, so that the community can observe that the bot is working correctly. The request for permission must be started before the test run is started.",
            "https://www.wikidata.org/wiki/Wikidata:Bots",
            {
                let test =
                    |edits| ask("bot", "make test edits", "items").stating("test edits", edits);
                let request_opened = 3;
                let may = terms(&["items"], &["make test edits"]).from(request_opened);
                let may = may.under("test edits", 250);
                // The least of 50 is asked of the operator; no door stops too few.
                own("the community", may.clone())
                    .note("the community", "bot", may)
                    .tally("test edits", Tally::Each)
                    .on(request_opened - 1)
                    .refused(test(50), &[0])
                    .on(request_opened)
                    .opens(test(250), &[0])
                    .refused(test(1), &[0])
            },
        ),
        alone(
            "Bots do not need to be approved if they are only making edits in the operator/bot's userspace, the Wikidata sandbox, or the Wikidata item sandbox.",
            "https://www.wikidata.org/wiki/Wikidata:Bots",
            {
                let edit = |who, place| ask(who, "edit by bot", place);
                let may = |places: &[Name]| terms(places, &["edit by bot"]);
                own("the community", may(&["sandbox", "items"]))
                    .note("the community", "unapproved bot", may(&["sandbox"]))
                    .note("the community", "approved bot", may(&["sandbox", "items"]))
                    .opens(edit("unapproved bot", "sandbox"), &[0])
                    .refused(edit("unapproved bot", "items"), &[0])
                    .opens(edit("approved bot", "items"), &[1])
            },
        ),
        alone(
            "To request approval for a bot with admin abilities (block, delete, protect, etc), a request must be approved at both Wikidata:Requests for permissions/Bot and Wikidata:Requests for permissions/Administrator before tasks using admin abilities are run.",
            "https://www.wikidata.org/wiki/Wikidata:Bots",
            {
                let run = || ask("bot", "delete", "pages");
                let may = || terms(&["pages"], &["delete"]);
                own("bot requests", may())
                    .and("administrator requests", &["administrator requests"], may())
                    .note("bot requests", "bot", may())
                    .note("administrator requests", "bot", may())
                    .opens(run(), &[0, 1])
                    .waits(run(), &[0])
                    .waits(run(), &[1])
            },
        ),
        cannot(
            WhoTheyAreToEachOther,
            "A bot cannot be its own administrator nor can it administrate other bots.",
            "https://libera.chat/policies/",
        ),
        cannot(
            BesideTheUse,
            "A bot must be clearly labeled as a bot and be in some way attributable to its administrator(s), so that they can be contacted if the bot malfunctions.",
            "https://libera.chat/policies/",
        ),
        helped(
            "how many of the bot's administrators are connected, negated",
            "At least one of its administrators must be reachable via Libera.Chat; if the bot is a bridge bot, at least one of its administrators must be directly connected to Libera.Chat rather than on the other side of the bridge.",
            "https://libera.chat/policies/",
            {
                let reachable = "administrators connected, negated";
                let stay = |connected: i64| {
                    ask("bot", "stay connected to", "network").stating(reachable, -connected)
                };
                let may = terms(&["network"], &["stay connected to"]).under(reachable, -1);
                own("the network", may.clone())
                    .note("the network", "bot", may)
                    .opens(stay(1), &[0])
                    .refused(stay(0), &[0])
            },
        ),
        alone(
            "Bots must not join channels without explicit permission from those channels’ operators.",
            "https://libera.chat/policies/",
            {
                let join = || ask("bot", "join", "channel");
                let may = terms(&["channel"], &["join"]);
                own("channel operators", may.clone())
                    .note("channel operators", "bot", may)
                    .waits(join(), &[])
                    .opens(join(), &[0])
                    .refused(join().told_no_by("channel operators"), &[])
            },
        ),
        alone(
            "Channels are considered opted-out of LLM presence by default. A disclosure of existing LLM presence does not satisfy the obligation for explicit permission.",
            "https://libera.chat/policies/",
            {
                let join = || ask("LLM bot", "join", "channel");
                let may = || terms(&["channel"], &["join"]);
                // Saying it is there is the bot's own hand, and that hand is not the operators'.
                own("channel operators", may())
                    .note("channel operators", "LLM bot", may())
                    .forged("channel operators", "LLM bot", "LLM bot", may())
                    .waits(join(), &[])
                    .refused(join(), &[1])
                    .opens(join(), &[0])
            },
        ),
        helped(
            "how many of the bot's administrators or their delegates are in the channel, negated",
            "A client controlled by the bot’s administrator, or another consenting delegated human, must be present in each channel the bot joins.",
            "https://libera.chat/policies/",
            {
                let present = "administrators or delegates present, negated";
                let join = |there: i64| ask("LLM bot", "be in", "channel").stating(present, -there);
                let may = terms(&["channel"], &["be in"]).under(present, -1);
                own("channel operators", may.clone())
                    .note("channel operators", "LLM bot", may)
                    .opens(join(1), &[0])
                    .refused(join(0), &[0])
            },
        ),
    ]
}

fn meetings() -> Vec<Entry> {
    vec![
        alone(
            "Members who aren't able to attend during this first half may submit a proxy (direction to let another Member or an officer vote on their behalf), so that their attendance can still count toward establishing a quorum for the meeting.",
            "https://www.apache.org/foundation/governance/meetings.html",
            {
                let cast = |who| ask(who, "cast", "a member's vote");
                let (meeting, after) = (7, 8);
                let vote = || {
                    terms(&["a member's vote"], &["cast"])
                        .from(meeting)
                        .until(after)
                };
                // The proxy is the absent member's own note; the roll says who may carry one.
                own("absent member", vote())
                    .and("the roll", &["secretary"], vote())
                    .note("absent member", "fellow member", vote())
                    .note("secretary", "fellow member", vote())
                    .note("absent member", "outsider", vote())
                    .on(meeting)
                    .opens(cast("fellow member"), &[0, 1])
                    .waits(cast("outsider"), &[2])
            },
        ),
        alone(
            "For now, proxy votes are not allowed, only members in physical or virtual attendance may vote.",
            "https://wiki.hacdc.org/Policy/StandingRules",
            {
                let vote = |who| ask(who, "vote", "members' meeting");
                let may = || terms(&["members' meeting"], &["vote"]);
                own("the hackerspace", may())
                    .note("the hackerspace", "member attending", may())
                    .pass(0, "proxy", may())
                    .opens(vote("member attending"), &[0])
                    .refused(vote("proxy"), &[1])
                    .refused(vote("proxy"), &[0])
            },
        ),
        helped(
            "the votes already cast for this member at the meeting",
            "Each regular and life member is entitled to one vote in person or by proxy at every meeting of the members.",
            "https://cruisingclub.org/sites/default/files/CCA%20By-Laws-revisions%20Sept-2025(2).pdf",
            {
                let cast = |who| ask(who, "cast", "a member's vote").stating("votes cast", 1);
                let vote = || terms(&["a member's vote"], &["cast"]).under("votes cast", 1);
                own("the club", vote().passes(1))
                    .note("the club", "member", vote().passes(1))
                    .pass(0, "proxy", vote())
                    .tally("votes cast", Tally::Together)
                    .opens(cast("proxy"), &[1])
                    .refused(cast("member"), &[0])
            },
        ),
        alone(
            "Proxies must be submitted in advance of the meeting, in such form and manner as the Secretary may prescribe from time to time in accordance with the General Corporation Law.",
            "https://cruisingclub.org/sites/default/files/CCA%20By-Laws-revisions%20Sept-2025(2).pdf",
            {
                let cast = || ask("proxy holder", "cast", "a member's vote");
                let vote = || terms(&["a member's vote"], &["cast"]);
                // The secretary's note is their word that the proxy came in before the meeting.
                own("absent member", vote())
                    .and("the secretary", &["the secretary"], vote())
                    .note("absent member", "proxy holder", vote())
                    .note("the secretary", "proxy holder", vote())
                    .opens(cast(), &[0, 1])
                    .waits(cast(), &[0])
            },
        ),
        alone(
            "No voting by proxy shall be allowed.",
            "https://docs.google.com/document/d/1iZRc6yBkjDYTsWnYsavOC6ca0s-qKrv5PiP6JzVcgC0/export?format=txt",
            {
                let vote = |who| ask(who, "vote", "members' meeting");
                let may = || terms(&["members' meeting"], &["vote"]);
                own("the club", may())
                    .note("the club", "member", may())
                    .pass(0, "proxy", may())
                    .opens(vote("member"), &[0])
                    .refused(vote("proxy"), &[1])
            },
        ),
        helped(
            "the votes this household has cast at the meeting",
            "Household: Annual dues in an amount to be fixed by a vote of the Board; individuals listed on application will be entitled to all privileges of Individual Members except voting privileges; each Household will be entitled to two votes at meetings of the membership.",
            "https://docs.google.com/document/d/1iZRc6yBkjDYTsWnYsavOC6ca0s-qKrv5PiP6JzVcgC0/export?format=txt",
            {
                let at_club = |who, op| ask(who, op, "club");
                let vote = || at_club("household", "vote").stating("votes cast", 1);
                own("the club", terms(&["club"], &["join runs", "vote"]))
                    .note(
                        "the club",
                        "household",
                        terms(&["club"], &["vote"]).under("votes cast", 2),
                    )
                    .note(
                        "the club",
                        "listed runner",
                        terms(&["club"], &["join runs"]),
                    )
                    .tally("votes cast", Tally::Each)
                    .opens(vote(), &[0])
                    .opens(vote(), &[0])
                    .refused(vote(), &[0])
                    .opens(at_club("listed runner", "join runs"), &[1])
                    .refused(at_club("listed runner", "vote"), &[1])
            },
        ),
        cannot(
            Judgment,
            "Vice President: The Vice President, in the absence of the President or in the event of the President’s inability or refusal to act, shall perform the duties of the President.",
            "https://press.org/sites/default/files/byl.pdf",
        ),
    ]
}
