//! canon's own group reader over a record, as someone holding its download reads it: canon-institution's `interpret`,
//! the code behind its command line, once per room, from the starting agreement its `adopted` builds, over the record
//! less the acts the fold sets aside. Each proposal it reads otherwise than the fold must differ for a reason in
//! [`Apart`], checked on the record, or the cross-check fails.
use canon_core::{Act, ActId, ActKind, Log, Scope, Status};
use canon_institution::{AdmissionState, Adopted, Arrangements, Institution};
use eudoxia_community::group::{self, Caution, Learned, Proposal, Record, Setting, State, Why};
use std::collections::{BTreeMap, BTreeSet};

/// Why canon's group reader and the fold may part on a proposal: a closed list, each checked on the record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Apart {
    /// canon gap: canon-institution refuses a writer's revert of their own answer as an object it can't classify, and
    /// reads on with the answer still counted. The fold counts it for nothing.
    TakenBackYes,
    /// canon gap: `adopted` finds a room's start with canon's older fold, where an answer taken back after a vote on a
    /// way of deciding settled reopens it. The fold, like canon-institution, never reopens a settled vote. What that
    /// room decides after differs with it.
    Reopened,
    /// canon gap: `adopted` names no proposal pending at a room's start, so one written before the start that the fold
    /// decides after it is never read: a setting placed in the room after its start, or a way of deciding for the room
    /// that carries after it. What that room decides after the way carries differs with it.
    PendingAtStart,
    /// The readers differ on whose a proposal that no longer waits is (turned down, or never counting):
    /// canon-institution lets its author withdraw it alone, the fold puts that to its room, since only a waiting
    /// proposal is its author's. Out of force either way.
    NotWaitingWithdrawn,
    /// canon-institution can't read a record that undoes an act it doesn't hold, and the fold set that act aside (a
    /// take-back of an answer dated before its proposal, say): that room's whole reading is could-not-judge.
    UndoesSetAside,
    /// canon-institution can't place an old-format setting, its room in its words alone with no `scoped` placement:
    /// it refuses it ("jurisdiction has no established electorate"). The fold reads it by its words.
    Unplaced,
}

impl Apart {
    pub const ALL: [Apart; 6] = [
        Apart::TakenBackYes,
        Apart::Reopened,
        Apart::PendingAtStart,
        Apart::NotWaitingWithdrawn,
        Apart::UndoesSetAside,
        Apart::Unplaced,
    ];
}

/// What a room's reading needs to begin, and the acts it reads: the starting agreement (the CLI's `--arrangements`),
/// and who stood when, then every act the fold hands canon, as one log (the CLI's `--log`).
pub struct Download {
    /// Each room a procedure was ever put for, with its starting agreement, none where it isn't adopted by then, or
    /// canon-institution's refusal to read it.
    pub rooms: BTreeMap<String, Result<Option<Arrangements>, String>>,
    /// The log canon-institution reads: the house's grants and withdrawals of a say, then each act not set aside.
    pub log: Log,
    /// Each act the fold set aside before canon, and why.
    pub aside: BTreeMap<String, group::Aside>,
}

/// The record at `at` as canon-institution would be handed it, or none where some entry reads more than one way.
pub fn download(record: &Record, at: i64) -> Result<Option<Download>, String> {
    let read = group::read_entries(record, &Scope::new("house").unwrap());
    if !read.slice.unsure.is_empty() {
        return Ok(None);
    }
    let state = group::fold(record, at, &Learned::default(), Caution::Light).0;
    let aside = (state.entries.iter())
        .filter_map(|e| match &e.reading {
            group::Reading::SetAside { act, why } => Some((act.id.to_string(), *why)),
            _ => None,
        })
        .collect::<BTreeMap<_, _>>();
    let handed = group::handed(&read.slice, at).remove(0);
    let kept: Vec<Act> = (read.slice.acts.iter())
        .filter(|a| handed.contains(a.id.as_str()))
        .cloned()
        .collect();
    let members = read.slice.members.clone();
    let mut rooms = BTreeMap::new();
    for a in &kept {
        if let ActKind::Ratification { scope: Some(s), .. } = &a.kind {
            let start = match canon_institution::adopted(&kept, &members, s, at) {
                Ok(Adopted::Not { .. }) => Ok(None),
                Ok(Adopted::Read(arrangements, _)) => Ok(Some(arrangements)),
                Err(e) => Err(e),
            };
            rooms.insert(s.as_str().to_string(), start);
        }
    }
    let log = Log::from_acts([members, kept].concat());
    Ok(Some(Download { rooms, log, aside }))
}

/// A proposal's state in the fold, in the words both readers share.
pub fn ours(s: &State) -> &'static str {
    match s {
        State::Agreed | State::Unfollowable => "agreed",
        State::Proposed => "proposed",
        State::NotInEffect(Why::Refused) => "refused",
        State::NotInEffect(Why::Superseded) => "superseded",
        State::NotInEffect(Why::Withdrawn) => "withdrawn",
        State::NotInEffect(Why::NoProcedure) => "never counts",
        // Unsure and the fold's own layer (words, a repeat filing) aren't compared: the plain model checks those.
        _ => "",
    }
}

/// What a proposal is, for which reader reads it: a way of deciding, for its room (none: the group's main way); a
/// setting or its removal, put in its room; or words the fold reports as canon's fold holds them.
pub enum Put {
    Way(Option<String>),
    Setting(Option<String>),
    Prose,
}

/// What `p` is, among `all` the fold reports: a removal is put in the room of what it removes.
pub fn put(p: &Proposal, all: &[Proposal]) -> Put {
    if let Some(a) = &p.adopts {
        return Put::Way(a.scope.clone());
    }
    if let Some(t) = &p.removes {
        return all
            .iter()
            .find(|q| q.act == *t)
            .map_or(Put::Prose, |q| put(q, all));
    }
    if let Some(s) = &p.setting {
        return Put::Setting(s.scope.clone());
    }
    // A setting this build can't read whole is still put in its room; a command the fold didn't put is words.
    match p.text.as_deref().and_then(Setting::read) {
        Some(Err(u)) => Put::Setting(u.scope),
        _ => Put::Prose,
    }
}

/// canon's reading of `p`, mapped to the shared words. A way of deciding put for the group's main way, or before its
/// room adopted canon-institution, is read by canon's fold, as `adopted` reads how a room comes to be; words are too.
/// A setting is canon-institution's, in its room: admitted is agreed, or withdrawn or superseded where its projection
/// says so; a room not adopted, or a proposal filed by its start, never counts.
pub fn theirs(
    rooms: &BTreeMap<String, Option<Arrangements>>,
    read: &BTreeMap<String, Institution>,
    fold: &canon_core::Canon,
    (p, put): (&Proposal, &Put),
) -> String {
    let id = ActId::from_raw(&p.act);
    let status = |c: &canon_core::Commitment| match c.status() {
        Status::Active => "agreed",
        Status::Proposed { .. } => "proposed",
        Status::Refused { .. } => "refused",
        Status::Superseded { .. } => "superseded",
        Status::Retracted { .. } => "withdrawn",
    };
    let (room, way) = match put {
        Put::Prose => return fold.get(&id).map_or("absent", status).into(),
        Put::Way(None) => (None, true),
        Put::Way(Some(r)) => (Some(r), true),
        Put::Setting(r) => (r.as_ref(), false),
    };
    let start = room.and_then(|r| rooms.get(r)?.as_ref());
    let before = start.is_none_or(|s| p.filed <= s.boundary);
    if way && before {
        let r = fold.ratifications().iter().find(|r| r.act == id);
        return match r.map(|r| &r.verdict) {
            Some(canon_core::Verdict::Ratified { .. }) => "agreed",
            Some(canon_core::Verdict::Proposed { .. }) => "proposed",
            Some(canon_core::Verdict::Refused { .. }) => "refused",
            None => "absent",
        }
        .into();
    }
    let (Some(start), Some(read)) = (start, room.and_then(|r| read.get(r))) else {
        return "never counts".into();
    };
    let live = read
        .projection()
        .commitments()
        .iter()
        .find(|c| *c.id() == id);
    // A proposal never admitted stands as canon's own output lists it under `pending`: withdrawn there, say.
    let json = read.to_json();
    let pending =
        (json["pending"].as_array().into_iter().flatten()).find(|x| x["id"] == p.act.as_str());
    let pending = pending.map(|x| x["status"]["status"].as_str().unwrap_or_default());
    match read.decisions().iter().find(|d| *d.source() == id) {
        Some(d) => match (d.status(), pending) {
            (AdmissionState::Admitted, _) => live.map_or("agreed", status).into(),
            (_, Some("retracted")) => "withdrawn".into(),
            (AdmissionState::Proposed, _) => "proposed".into(),
            (AdmissionState::Refused, _) => match d.unsupported() {
                Some(why) => format!("refused: {why}"),
                None => "refused".into(),
            },
        },
        None if start.effects.iter().any(|e| e.source == id) => "agreed".into(),
        None if before => "never counts".into(),
        None => "absent".into(),
    }
}

/// Each revert in `log`, with each act it reverts.
fn reverts(log: &Log) -> Vec<(&Act, &ActId)> {
    (log.acts().iter())
        .flat_map(|a| match &a.kind {
            ActKind::Revert { targets, .. } => targets.iter().map(|t| (a, t)).collect(),
            _ => vec![],
        })
        .collect()
}

/// Each answer about `about` in `log`, by id, with its writer.
fn answers<'a>(log: &'a Log, about: &str) -> BTreeMap<&'a ActId, &'a Act> {
    (log.acts().iter())
        .filter(|a| matches!(&a.kind, ActKind::Position { about: x, .. } if x.as_str() == about))
        .map(|a| (&a.id, a))
        .collect()
}

/// [`Apart::TakenBackYes`] for `act`: an answer to it is reverted by its writer, and canon-institution refused that
/// revert as one it can't classify.
fn taken_back(log: &Log, read: Option<&Institution>, act: &str) -> bool {
    let answers = answers(log, act);
    let unclassified = |id: &ActId| {
        (read.into_iter().flat_map(|r| r.decisions()))
            .any(|d| d.source() == id && d.unsupported().is_some())
    };
    (reverts(log).into_iter())
        .any(|(r, t)| answers.get(t).is_some_and(|a| a.actor == r.actor) && unclassified(&r.id))
}

/// [`Apart::Reopened`] for way `w`: an answer to it is reverted by its writer after the fold settled it, and canon's
/// fold reads it otherwise.
fn reopened(log: &Log, w: &Proposal, fold_says: &str) -> bool {
    let settled = match w.state {
        State::Agreed => w.since,
        State::NotInEffect(Why::Refused) => w.refused.as_ref().map(|r| r.at),
        _ => None,
    };
    let answers = answers(log, &w.act);
    let after = |r: &Act, t: &ActId| {
        answers.get(t).is_some_and(|a| a.actor == r.actor)
            && settled.is_some_and(|s| s <= r.ts_unix)
    };
    fold_says != ours(&w.state) && reverts(log).into_iter().any(|(r, t)| after(r, t))
}

/// When `p`'s act is dated in `log`.
fn written(log: &Log, p: &Proposal) -> Option<i64> {
    log.acts()
        .iter()
        .find(|a| a.id.as_str() == p.act)
        .map(|a| a.ts_unix)
}

/// [`Apart::PendingAtStart`] for `p`: its act is dated by its room's start, and the fold filed it after the start, or
/// (a way of deciding) agreed it after.
fn pending_at_start(log: &Log, start: Option<&Arrangements>, p: &Proposal) -> bool {
    let after = if p.adopts.is_some() {
        p.since
    } else {
        Some(p.filed)
    };
    let Some(s) = start else { return false };
    written(log, p).is_some_and(|w| w <= s.boundary) && after.is_some_and(|t| s.boundary < t)
}

/// `record` in the old format: every setting's room in its words alone, its placement (canon's `scoped`, any but a
/// command's) gone, each writer's entries numbered again in order.
pub fn unplaced(record: &Record) -> Record {
    let placing = |e: &group::Entry| {
        let act = e.payload.as_ref().map(|p| &p["act"]);
        act.is_some_and(|a| a["op"] == "scoped" && a["scope"] != group::COMMANDS)
    };
    let mut seq: BTreeMap<String, u64> = BTreeMap::new();
    let entries = (record.entries.iter().filter(|e| !placing(e)))
        .map(|e| {
            let n = seq.entry(e.actor.clone()).or_default();
            *n += 1;
            group::Entry {
                seq: *n,
                ..e.clone()
            }
        })
        .collect();
    Record {
        entries,
        ..record.clone()
    }
}

/// [`Apart::Unplaced`] for setting `p`, or the setting it removes: no act in `log` places it.
fn unplaced_setting(log: &Log, p: &Proposal) -> bool {
    let act = p.removes.as_deref().unwrap_or(&p.act);
    !(log.acts().iter()).any(
        |a| matches!(&a.kind, ActKind::Scoped { commitment, .. } if commitment.as_str() == act),
    )
}

/// [`Apart::NotWaitingWithdrawn`] for `t` and its removal `r`: by its author, of a proposal the fold turned down or
/// never counts, that canon-institution never admitted.
fn not_waiting(read: Option<&Institution>, t: &Proposal, r: &Proposal) -> bool {
    let admitted = (read.into_iter().flat_map(|i| i.decisions()))
        .any(|d| d.source().as_str() == t.act && d.status() == AdmissionState::Admitted);
    let done = matches!(t.state, State::NotInEffect(Why::Refused | Why::NoProcedure));
    !admitted && done && r.removes.as_ref() == Some(&t.act) && r.by == t.by
}

/// Every proposal the fold reads at `at` that canon's group reader reads otherwise: `Ok` with each one's reason, or
/// `Err` with those no reason explains. Each room is read by `interpret` over the log rendered and parsed back.
pub fn apart(record: &Record, at: i64) -> Result<BTreeSet<(String, Apart)>, String> {
    let Some(d) = download(record, at)? else {
        return Ok(BTreeSet::new());
    };
    let log = Log::parse(&d.log.render()).map_err(|e| e.to_string())?;
    let mut out = BTreeSet::new();
    let mut read = BTreeMap::new();
    let mut starts = BTreeMap::new();
    let mut unjudged = BTreeSet::new();
    let names = |a: &Act| match &a.kind {
        ActKind::Revert { targets, .. } => targets.clone(),
        ActKind::Retract { target, .. } => vec![target.clone()],
        ActKind::Supersede { old, .. } => old.clone(),
        _ => vec![],
    };
    // An act undoing one set aside, and canon's refusal naming that one as a source it doesn't hold.
    let undone = |a: &Act| {
        names(a)
            .into_iter()
            .find(|t| d.aside.contains_key(t.as_str()))
    };
    let undoes = |e: &str| {
        (log.acts().iter())
            .find(|a| undone(a).is_some_and(|t| e.contains(&format!("UnknownSource({t:?})"))))
    };
    for (room, start) in &d.rooms {
        let read_from = |s: &Arrangements| canon_institution::interpret(&log, s, at);
        let got = start
            .clone()
            .and_then(|s| s.map(|s| read_from(&s).map(|r| (s, r))).transpose());
        match got.map_err(|e| (undoes(&e), e)) {
            Ok(None) => {
                starts.insert(room.clone(), None);
            }
            Ok(Some((s, r))) => {
                starts.insert(room.clone(), Some(s));
                read.insert(room.clone(), r);
            }
            Err((Some(a), _)) => {
                out.insert((a.id.to_string(), Apart::UndoesSetAside));
                unjudged.insert(room.clone());
            }
            Err((None, e)) => {
                return Err(format!("{room}: canon-institution could not judge: {e}"));
            }
        }
    }
    let fold = log.derive_at(at);
    let state = group::fold(record, at, &Learned::default(), Caution::Light).0;
    let all = &state.proposals;
    let puts: Vec<Put> = all.iter().map(|p| put(p, all)).collect();
    let said: Vec<String> = (all.iter().zip(&puts))
        .map(|(p, x)| theirs(&starts, &read, &fold, (p, x)))
        .collect();
    // Each room (none: the group's main way) a way of deciding moved for one reader and not the other, and why.
    let start_of = |r: &Option<String>| r.as_ref().and_then(|r| starts.get(r)?.as_ref());
    let mut moved: BTreeMap<Option<&str>, Apart> = BTreeMap::new();
    for ((p, x), says) in all.iter().zip(&puts).zip(&said) {
        if let Put::Way(r) = x {
            if reopened(&log, p, says) {
                moved.insert(r.as_deref(), Apart::Reopened);
            } else if pending_at_start(&log, start_of(r), p) {
                moved.entry(r.as_deref()).or_insert(Apart::PendingAtStart);
            }
        }
    }
    let mut unexplained = vec![];
    for ((p, x), theirs) in all.iter().zip(&puts).zip(&said) {
        let ours = ours(&p.state);
        if ours.is_empty() || *theirs == ours {
            continue;
        }
        let room = match x {
            Put::Way(Some(r)) | Put::Setting(Some(r)) => Some(r.as_str()),
            _ => None,
        };
        let (start, inst) = match room {
            Some(r) => (starts.get(r).and_then(Option::as_ref), read.get(r)),
            None => (None, None),
        };
        let removed = p
            .removes
            .as_ref()
            .and_then(|t| all.iter().find(|q| q.act == *t));
        let removal = all.iter().find(|r| not_waiting(inst, p, r));
        let why = match () {
            _ if room.is_some_and(|r| unjudged.contains(r)) => continue,
            _ if let Some(why) = moved.get(&None).or(moved.get(&room)) => *why,
            _ if matches!(x, Put::Setting(_)) && unplaced_setting(&log, p) => Apart::Unplaced,
            _ if taken_back(&log, inst, &p.act) => Apart::TakenBackYes,
            _ if [Some(p), removed]
                .into_iter()
                .flatten()
                .any(|q| pending_at_start(&log, start, q)) =>
            {
                Apart::PendingAtStart
            }
            _ if removal.is_some() || removed.is_some_and(|t| not_waiting(inst, t, p)) => {
                Apart::NotWaitingWithdrawn
            }
            _ => {
                let room = room.unwrap_or("the main way");
                unexplained.push(format!("{} in {room}: fold {ours}, canon {theirs}", p.act));
                continue;
            }
        };
        out.insert((p.act.clone(), why));
    }
    match unexplained.is_empty() {
        true => Ok(out),
        false => Err(unexplained.join("\n")),
    }
}
