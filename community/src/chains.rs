//! Where each held line sits on the chains the `prev` links make, from one
//! walk of the held set. Whether the chain behind a line is held back to its
//! first line (G2), and which of two lines comes first, are then one look
//! each, whatever the chain's length. The same pass lists each key's Admits
//! and each author's Invites in the held set's order, so a proof reads the
//! lines it needs and no others.
use super::*;

type Line<'a, C> = (&'a Id<C>, &'a Statement<C>);
/// The lines that name each line as their `prev`.
type Next<'a, C> = BTreeMap<&'a Id<C>, Vec<&'a Id<C>>>;

/// A line's place in the walk. Its span holds the span of every line after
/// it on its chain, and of no other line.
#[derive(Clone, Copy)]
struct Span {
    enter: usize,
    leave: usize,
    /// Which of [`Chains::ends`] the chain behind this line comes to.
    end: usize,
}

pub(super) struct Chains<'a, C: Vocabulary> {
    spans: BTreeMap<&'a Id<C>, Span>,
    /// How each chain ends, followed back: at a first line, at a line not
    /// held (the failure to get it), or in a loop.
    ends: Vec<Judged<C, ()>>,
    admits: BTreeMap<&'a str, Vec<&'a Id<C>>>,
    invites: BTreeMap<&'a str, Vec<Line<'a, C>>>,
    /// The keys each author's held Invites stand as, each once.
    invite_keys: BTreeMap<&'a str, Vec<&'a str>>,
}

impl<'a, C: Vocabulary> Chains<'a, C> {
    /// Whether the chain from `id` back is held to its first line; none for
    /// an id no held line is or names.
    pub(super) fn end(&self, id: &Id<C>) -> Option<&Judged<C, ()>> {
        self.spans.get(id).map(|span| &self.ends[span.end])
    }
    /// Whether `ancestor` is `from` or behind it on its chain.
    pub(super) fn reaches(&self, from: &Id<C>, ancestor: &Id<C>) -> bool {
        match (self.spans.get(ancestor), self.spans.get(from)) {
            (Some(behind), Some(from)) => behind.enter <= from.enter && from.leave <= behind.leave,
            _ => from == ancestor,
        }
    }
    /// The held Admits of `key`, in the held set's order.
    pub(super) fn admits(&self, key: &str) -> &[&'a Id<C>] {
        self.admits.get(key).map_or(&[], Vec::as_slice)
    }
    /// The held Invites `author` wrote, in the held set's order.
    pub(super) fn invites(&self, author: &str) -> &[Line<'a, C>] {
        self.invites.get(author).map_or(&[], Vec::as_slice)
    }
    /// The keys `author`'s held Invites stand as, each once.
    pub(super) fn invite_keys(&self, author: &str) -> impl Iterator<Item = &'a str> + '_ {
        self.invite_keys.get(author).into_iter().flatten().copied()
    }
    /// The lines after `tops` on their chain, each given its span; `tops`
    /// are a chain's end: one line, or the lines of a loop, which share one
    /// span, each of them behind every other.
    fn span(&mut self, next: &Next<'a, C>, tops: &[&'a Id<C>], clock: &mut usize) {
        let end = self.ends.len() - 1;
        let enter = *clock;
        *clock += 1;
        for top in tops {
            link();
            let leave = enter;
            self.spans.insert(top, Span { enter, leave, end });
        }
        let after = |id: &'a Id<C>| next.get(id).into_iter().flatten().copied();
        let mut walk: Vec<(&'a Id<C>, bool)> = (tops.iter().copied())
            .flat_map(after)
            .filter(|id| !self.spans.contains_key(id))
            .map(|id| (id, false))
            .collect();
        while let Some((id, walked)) = walk.pop() {
            let leave = *clock;
            if walked {
                self.spans.entry(id).and_modify(|span| span.leave = leave);
                continue;
            }
            link();
            let enter = *clock;
            *clock += 1;
            self.spans.insert(id, Span { enter, leave, end });
            walk.push((id, true));
            walk.extend(after(id).map(|id| (id, false)));
        }
        for top in tops {
            let leave = *clock;
            self.spans.entry(top).and_modify(|span| span.leave = leave);
        }
    }
}

impl<'a, C: Vocabulary> Community<'a, C> {
    pub(super) fn chains(&self) -> &Chains<'a, C> {
        self.memo.chains.get_or_init(|| self.walk_chains())
    }
    /// One pass over the held set to link each line to those that follow it;
    /// then one walk of each chain from its end.
    fn walk_chains(&self) -> Chains<'a, C> {
        let mut chains = Chains {
            spans: BTreeMap::new(),
            ends: Vec::new(),
            admits: BTreeMap::new(),
            invites: BTreeMap::new(),
            invite_keys: BTreeMap::new(),
        };
        let mut next: Next<'a, C> = BTreeMap::new();
        let mut firsts = Vec::new();
        for (id, op) in self.held() {
            match &op.prev {
                Some(prev) => next.entry(prev).or_default().push(id),
                None => firsts.push(id),
            }
            match &op.act {
                Act::Admit { key, .. } => chains.admits.entry(key).or_default().push(id),
                Act::Invite { .. } => {
                    let invites = chains.invites.entry(&op.author).or_default();
                    invites.push((id, op));
                    let keys = chains.invite_keys.entry(&op.author).or_default();
                    if !keys.contains(&op.stands_as.as_str()) {
                        keys.push(&op.stands_as);
                    }
                }
                _ => {}
            }
        }
        let mut clock = 0;
        for first in firsts {
            chains.ends.push(Ok(()));
            chains.span(&next, &[first], &mut clock);
        }
        let named: Vec<&'a Id<C>> = next.keys().copied().collect();
        for id in named {
            if let Err(failure) = self.get(id) {
                chains.ends.push(Err(failure));
                chains.span(&next, &[id], &mut clock);
            }
        }
        // A held line no walk reached has a loop behind it: every line of
        // the loop is behind every line that leads to it.
        let behind = |id: &'a Id<C>| self.lookup(id).and_then(|op| op.prev.as_ref());
        for (id, _) in self.held() {
            if chains.spans.contains_key(id) {
                continue;
            }
            let mut seen = BTreeSet::new();
            let mut on = id;
            while let Some(prev) = behind(on).filter(|_| seen.insert(on)) {
                link();
                on = prev;
            }
            let mut ring = vec![on];
            let mut at = behind(on);
            while let Some(prev) = at.filter(|prev| *prev != on) {
                link();
                ring.push(prev);
                at = behind(prev);
            }
            chains.ends.push(refused(SourceFault::Cycle));
            chains.span(&next, &ring, &mut clock);
        }
        chains
    }
    /// Whether a proof of `key`'s binding can come to ask for that binding
    /// again. Every other key's binding is one answer whatever proof asks.
    pub(super) fn tangled(&self, key: &str) -> bool {
        let tangled = self.memo.tangled.get_or_init(|| self.knots());
        tangled.contains(key)
    }
    /// A key's binding rests on the key each Admit of it stands as, and on
    /// the key the line that Admit redeems stands as: the bindings its proof
    /// asks for. The roots' keys rest on none.
    fn knots(&self) -> BTreeSet<&'a str> {
        let mut knots = Knots {
            rests: BTreeMap::new(),
            low: BTreeMap::new(),
            open: Vec::new(),
            tangled: BTreeSet::new(),
        };
        for (key, admits) in &self.chains().admits {
            if self.roots.members.contains_key(*key) {
                continue;
            }
            let on = knots.rests.entry(key).or_default();
            for admit in admits {
                let Some(op) = self.lookup(admit) else {
                    continue;
                };
                on.push(op.stands_as.as_str());
                if let Act::Admit {
                    redemption: Some(r),
                    ..
                } = &op.act
                    && let Some(redeemed) = self.lookup(&r.invite)
                {
                    on.push(redeemed.stands_as.as_str());
                }
            }
        }
        let keys: Vec<&'a str> = knots.rests.keys().copied().collect();
        for key in keys {
            if !knots.low.contains_key(key) {
                knots.visit(key);
            }
        }
        knots.tangled
    }
}

/// The keys that rest on themselves, by a walk that closes each knot of
/// keys resting on one another as it leaves the knot's first key.
struct Knots<'k> {
    rests: BTreeMap<&'k str, Vec<&'k str>>,
    /// The earliest key still open that each visited key reaches; past
    /// every key once its knot is closed.
    low: BTreeMap<&'k str, usize>,
    open: Vec<&'k str>,
    tangled: BTreeSet<&'k str>,
}
impl<'k> Knots<'k> {
    /// Visits `start` and every key it rests on not yet visited, by a walk
    /// with its own stack, so its depth is not the length of a line of keys.
    fn visit(&mut self, start: &'k str) {
        let mut frames = vec![self.enter(start)];
        while let Some(frame) = frames.last_mut() {
            let rests = self.rests.get(frame.key).map_or(&[][..], Vec::as_slice);
            if let Some(&on) = rests.get(frame.next) {
                frame.next += 1;
                match self.low.get(on) {
                    Some(low) => frame.low = frame.low.min(*low),
                    None => {
                        let entered = self.enter(on);
                        frames.push(entered);
                    }
                }
                continue;
            }
            let Some(done) = frames.pop() else { break };
            let reached = self.leave(&done);
            if let Some(parent) = frames.last_mut() {
                parent.low = parent.low.min(reached);
            }
        }
    }
    fn enter(&mut self, key: &'k str) -> Frame<'k> {
        let index = self.low.len();
        self.low.insert(key, index);
        self.open.push(key);
        Frame {
            key,
            index,
            low: index,
            next: 0,
        }
    }
    /// The earliest key still open that `frame`'s key reaches; past every
    /// key once its knot is closed here.
    fn leave(&mut self, frame: &Frame<'k>) -> usize {
        let Frame {
            key, index, low, ..
        } = *frame;
        if low < index {
            self.low.insert(key, low);
            return low;
        }
        let from = self.open.iter().rposition(|open| *open == key);
        let knot = self.open.split_off(from.unwrap_or(0));
        let alone = knot.len() == 1 && !self.rests.get(key).is_some_and(|on| on.contains(&key));
        for key in knot {
            self.low.insert(key, usize::MAX);
            if !alone {
                self.tangled.insert(key);
            }
        }
        usize::MAX
    }
}
/// A key being visited: its place in the walk, the earliest open key it
/// reaches so far, and the next of the keys it rests on to look at.
#[derive(Clone, Copy)]
struct Frame<'k> {
    key: &'k str,
    index: usize,
    low: usize,
    next: usize,
}

#[cfg(test)]
extern crate std;
#[cfg(test)]
std::thread_local! {
    /// Lines the chain walks have stepped to, and Admits proved, on this
    /// thread.
    static LINKS: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
    static PROOFS: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
}
/// One step of a chain walk, counted in this crate's tests: the walks' work
/// measured without a clock.
fn link() {
    #[cfg(test)]
    LINKS.with(|links| links.set(links.get() + 1));
}
/// One proof of an Admit begun, counted likewise.
pub(super) fn proof() {
    #[cfg(test)]
    PROOFS.with(|proofs| proofs.set(proofs.get() + 1));
}

#[cfg(test)]
mod tests {
    //! A fold's work, counted: it steps along chains no more than the lines
    //! it holds, and proves each Admit once, whoever let whom in and
    //! whatever else an issuer wrote.
    use super::*;
    use alloc::format;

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

    /// Who lets each new person in: the founder, or the person before.
    #[derive(Debug, Clone, Copy)]
    enum Inviting {
        Founder,
        Previous,
    }
    use Inviting::{Founder, Previous};

    /// How a fold's ids and keys sort against the order lines were written.
    #[derive(Debug, Clone, Copy)]
    enum Sorted {
        /// Each id and key after every earlier one's.
        AsWritten,
        /// Each line's id before every earlier line's: the held set's order
        /// meets each Admit before the Admit of the key that let it in, as
        /// hashed ids may.
        NewestIds,
        /// Each person's key, too, before every earlier person's, as hashed
        /// keys may.
        NewestIdsAndKeys,
    }
    use Sorted::{AsWritten, NewestIds, NewestIdsAndKeys};

    fn key(person: u32) -> String {
        format!("p{person}")
    }

    /// One fold of a group of `people`, the founder having written `before`
    /// other records ahead of its first Invite: the lines held, the steps
    /// the fold took along chains, and the proofs of an Admit it began.
    fn fold(people: u32, inviting: Inviting, before: u32, sorted: Sorted) -> (usize, usize, usize) {
        let key = |person: u32| match sorted {
            NewestIdsAndKeys => format!("p{}", u32::MAX - person),
            AsWritten | NewestIds => key(person),
        };
        let mut held = BTreeMap::new();
        let mut tips: BTreeMap<String, u32> = BTreeMap::new();
        let mut write = |by: String, act: Act<V>| {
            let written = held.len() as u32 + 1;
            let id = match sorted {
                AsWritten => written,
                NewestIds | NewestIdsAndKeys => u32::MAX - written,
            };
            let line = Statement {
                stands_as: by.clone(),
                prev: tips.insert(by.clone(), id),
                author: by,
                at: i64::from(written),
                readable: true,
                delegated: false,
                act,
            };
            held.insert(id, line);
            id
        };
        let record = || Act::Data {
            part: "notes".into(),
        };
        for _ in 0..before {
            write(key(0), record());
        }
        for person in 1..people {
            let by = match inviting {
                Founder => 0,
                Previous => person - 1,
            };
            let (until, device_of) = (i64::MAX, None);
            let invite = write(key(by), Act::Invite { until, device_of });
            let admit = Act::Admit {
                person: key(person),
                key: key(person),
                sound: true,
                redemption: Some(Redemption {
                    invite,
                    device: true,
                    consent: true,
                }),
            };
            write(key(by), admit);
        }
        for person in 0..people {
            write(key(person), record());
        }
        let founder = SourceMember::root(key(0), key(0), true);
        let roots = Roots::<V>::genesis([(key(0), founder)].into(), key(0)).unwrap();
        let forged = BTreeSet::new();
        let evidence = Evidence { held, forged };
        LINKS.with(|links| links.set(0));
        PROOFS.with(|proofs| proofs.set(0));
        let facts = Community::new(&roots, &evidence).facts();
        assert_eq!(facts.standing().len(), people as usize, "everyone stands");
        assert!(facts.verdicts().values().all(Result::is_ok));
        let work = [&LINKS, &PROOFS].map(|count| count.with(core::cell::Cell::get));
        (evidence.held.len(), work[0], work[1])
    }

    /// One inviter for 25, 50 and 100 people; 5,000 records on the inviter's
    /// chain before its first Invite; each of 21 and of 42 people let in by
    /// the one before. Whatever the shape, a fold steps to each held line
    /// once and proves each Admit once.
    /// Plants: the chain behind a line followed again for each question
    /// asked of it; a binding proved again for each proof that asks for it.
    #[test]
    fn a_fold_steps_to_each_line_and_proves_each_admit_once_whatever_the_shape() {
        let shapes = [
            (25, Founder, 0),
            (50, Founder, 0),
            (100, Founder, 0),
            (25, Founder, 5_000),
            (21, Previous, 0),
            (42, Previous, 0),
        ];
        for (people, inviting, before) in shapes {
            let (lines, steps, proofs) = fold(people, inviting, before, AsWritten);
            let shape = format!("{people} people, {inviting:?}, {before} records before");
            assert!(steps <= lines, "{shape}: {steps} steps for {lines} lines");
            let admits = people as usize - 1;
            assert!(
                proofs <= admits,
                "{shape}: {proofs} proofs of {admits} Admits"
            );
        }
    }

    /// A line of 2,000, then 10,000 people, each let in by the one before,
    /// the newest lines first in the held set's order, and the newest keys
    /// first or last, folds on a thread with a 2 MiB stack, the stack an
    /// embedding's worker thread is commonly given: how deep the fold
    /// recurses does not grow with how deep the line is.
    #[test]
    fn a_line_of_ten_thousand_people_each_let_in_by_the_one_before_folds_on_a_small_stack() {
        for sorted in [NewestIds, NewestIdsAndKeys] {
            for people in [2_000, 10_000] {
                let folded = std::thread::Builder::new()
                    .stack_size(2 << 20)
                    .spawn(move || fold(people, Previous, 0, sorted))
                    .unwrap()
                    .join();
                let (lines, steps, proofs) = folded.unwrap();
                let shape = format!("{people} deep, {sorted:?}");
                assert!(steps <= lines, "{shape}: {steps} steps for {lines} lines");
                assert!(proofs < people as usize, "{shape}: {proofs} proofs");
            }
        }
    }
}
