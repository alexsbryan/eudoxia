# Eudoxia — explicit authority, owned execution

The reusable library is pure synchronous Rust, `no_std + alloc`. Explicit
authenticated evidence, configured root meaning and observation time enter;
source-linked judgments and a sealed resource execution path leave. There is no
ambient I/O, clock, identity lookup, private key, authority server or app registry.
`PROOFS.md` states the conditional construction laws; `THREAT_MODEL.md` names the TCB.

Domain policy — a group constitution, a native platform's operation set, its
recovery rules — is a profile contract supplied by the embedding, not a
general-purpose service hidden inside this library.

## One construction path

```text
explicit trusted profile + immutable held sources + explicit observation
  -> Basis (shared immutable policies/facts, checked interpretation deadline)
  -> standing approval OR parsed original statement -> verification -> projection
  -> root/attenuation -> every required owner's Approval -> Agreement
  -> Justification(exact owned Effect)
  -> real resource preparation Witness -> Ready
  -> fresh context check -> Authorized -> resource commit
  -> completed result OR owned linear Lease
```

Only `derivation.rs` constructs authority; only `scaffold.rs` constructs the
operational proof/witness transitions. Reports/traces are observational data and
have no edge back into this graph. A serialized Permitted record is not a permit.
All native carriers, reference fixtures, public/session and key contexts use
that same evaluator. There is no built-in Eudoxia grant format or second chain
evaluator. Earlier prototype types and formats survive only in test migration adapters.

## Ownership

| What | Owner and update law |
|---|---|
| Original statements, native IDs, native signing bytes | The concrete carrier/content store. Eudoxia verifies original bytes; it does not reissue certificates or serialize another system's signed meaning. |
| Root legitimacy, membership/consent/role/source meaning | Eudoxia's compiled installed authority profile; deterministic interpretation of authenticated original meaning. Native adapters own format/authentication correspondence, not a second authority engine. `Basis::interpreted` checks structure, not truth. |
| Policies, source facts, dependency identity | One immutable `Basis` allocation. No mutable global keeper and no union-only permission cache. A fork/cut can retract authority. |
| Observation time and next interpretation boundary | Explicit `Basis::observed_at`; backward time fails, crossing `Recheck::Before` returns Reinterpret. Time is not automatically a new source identity. |
| Original proof bytes and their fingerprint | Immutable shared `Evidence`, captured once. Omission is unknown; only explicit resolved absence is a refusal. |
| Credentials, handles, counters, consumption, sockets and effects | The concrete resource. Its acquired guard supplies current coherent facts, real opaque witnesses, final generation checks and actual commit/continuation. |

An I/O owner does neutral acquisition outside the generative callback, then
derives afresh before protected work. No branded proof survives an await. If
opening a connection itself is protected, authorize that stage before opening.
Resource-specific state machines keep Start/Check/Closed and the original owned
use, not a resent request or second reservation during rechecks.

## Profile and carrier boundary

`Policy`/`Scope` is the one production representation. It binds person/app,
structural resource coverage, operations, interval, onward budget, named
ceilings, independent owner, source dependencies, allowed carrier versions and
mandatory conditions. Factories reject empty/duplicate owners and malformed
source structures.

A scope's `bounds` are named ceilings: inclusive `i64` limits whose key names
the quantity and its unit (`hotend.celsius`); the kernel never scales one. A
child restates every ceiling its parent names, at or below it. Leaving one out
is unbounded, so wider, and nothing is inherited by absence; a child may add
keys. The scope of a chain's last step therefore holds the lowest ceiling any
step named, and approval judges that scope. The resource measures what the body
it will commit commands per named quantity and builds its ingress with those
amounts (`Ingress::measured`); the request built from that ingress states them,
and derive and refresh compare them with the guard's ingress as they do the
operation and target. An amount over a ceiling is refused with
`Reason::Exceeds { key, limit }`, an unstated one is an Undetermined need
naming the key, and an amount no ceiling names is ignored. A key-only
`Exercise` states none, so a bounded scope never permits one. The kernel refuses
and reports the limit; lowering a request to fit is the caller's, by asking
again. A ceiling bounds each request: a running total is consumption, which the
resource owns. Laws: `tests/bounds.rs`.

`Rules` are a profile's request rules as data (`src/rules.rs`): each permits or
forbids operations when a closed `Condition` holds over the request's time,
owner, resource and named facts. No free variables, no named escape hatch.
`Rules::basis` decides them into a per-request `Basis`: one exact-scope standing
`Policy` per owner, sourced from that owner's ruling (established on permit,
refused naming the first deciding forbid, `NoGrant` on default deny, Missing
when a rule reads an absent fact). The derivation is unchanged and decides. A
classified request's owners are the kernel's `required_owners` (its subject and
the owner its vocabulary names for the resource), and `Basis::interpreted`
refuses a classified-operation policy for such an owner, so that authority is
built only through rules. Laws: `tests/rules.rs`. A profile refuses with
closed reasons, enums with no `Display`: the embedding words what a person reads.

`Codec` is installed by the resource profile, never supplied as executable code
in a network request. Parsing returns one owned `ParsedStatement`. Its concrete
`NativeStatement` supplies issuer, signature and native signing message from that
same immutable value. Private verification produces `VerifiedStatement`; only
then is that value consumed to project a Claim under the explicit profile binding
source. This permits source-rooted normalization for formats that do not sign an
Eudoxia-specific source field; the carrier must prove its projection no wider
than the native statement under that binding. A trait cannot prove semantics.

The kernel checks signatures, issuer/holder continuity, source validity,
attenuation, time, final actor and complete ownership. Genuine relevant conflicts
remain Frozen/Missing, not absence or a restored root. The concrete interpreter
defines constitutional/recovery/guest rules; the kernel has no per-domain bypass.

The optional canon adapter calls canon's pinned interpreter. It receives held
original Acts before lossy short-ID Log construction, validates their native IDs,
rejects conflicting content/signature variants and preserves canon-produced full
canonical SHA-256 pins. Explicit operational mappings and authenticated identities
select allowed carriers; canon is not recreated as a second ratifier here.

`group` (community feature `canon`) is the one answer about a group's settings
for every surface: the lending computer's door, the Group rules page and an app
the group lets ask. Pure functions. `fold` reads a group's raw `Record`
(the group, the `app` a Group rules entry carries, its entries past admission as
svrngs hands an app, who stood when as spans, and the gaps a carrier knows) once,
at a clock, with what the reader `Learned` before (each writer's newest entry,
who wrote rules, each fork seen with its lines whole, so a copy dropping one
branch is read with it put back and the fork told again), into a `GroupState`
and what to learn next; `walk` answers a request for every authority a lend
needs; `check` answers one `Use` by the same walk; `layers` says the owner's
layer and the group's for a thing.
`fold_kept` folds and keeps what it read (`Folded`); `advance` reads a record
on from it where only entries of other apps were appended since (none
correcting, none by an actor a gap names, none a lost newest entry back) and
the clock is before its recheck, hashing only the new entries into the same
evidence digest, and answers exactly as `fold` of the whole record would
(`tests/group.rs`, every vector with entries appended); it declines the rest.
The recheck is the first moment anything read could change with nothing more
written: an act dated ahead, a proposal's or a room grant's wait ending, a
value's own `until`, and the second after a term of a place or a room, so a
fold kept before a room lapses is never gone on from past it.

`read_entries` turns the record into canon's acts by first key: membership
becomes the group's grants; an entry speaks for its writer's first key, or, in
older records, the one person of that name joined by its time; an act naming
another by the id a page before keys made from names names the one thing it
can, and two make it unsure under each reading; a correction is its writer's
undoing at its time; a fork told whole is two readings, any other makes each act
from it on maybe absent (`tests/conformance/record.json`: 142 records svrngs's
own door tests handed its door at 052c72d04, with each part the door said).

One proposal carries one typed setting (a limit, a job, a seat, jobs that
grant only together, a command, a sanction, a repair or a ladder) in its own text, so a yes to its id is a yes to exactly
it. Its writer may also place it, in the same second, in the room its words
name (canon's `scoped`), so canon's own group reader, canon-institution, reads
it in that room; one placed elsewhere is set aside with its placement, so a
writer voids only their own setting, and an unplaced setting reads by its words,
as every record before placing did. A command counts only when its lender
first placed it in the commands room alone: placed in two rooms in that first
second, it is in no one room and is words. It is decided by canon under the procedure adopted for its own
scope before it was filed, as the record stood at each moment: settled once,
never reopened.
Who holds a room inside the house is canon-institution's reading of each grant
and withdrawal of it, handed every procedure in force and who belongs; canon
puts it to the room that made it (`Scope::given_by`: the room above, never the
room's own), so the group asks no second decider: one member holding the house
gives or takes back no room alone. A room taken back is decided by the deepest procedure covering
it until it adopts another, so a procedure its holders adopted never lets any
one member act alone there (`community/tests/rooms.rs`). Each reading's
`View::rooms` says every grant and withdrawal canon admitted, whose, from
when and, for a term, until when; each holder canon stopped counting when
they left the house; and each grant turned down, with who turned it down and
why, as a proposal's refusal says it (the nos that stood when it was refused,
never one said after); and each still waiting, with who could still stop it
under the procedure of the room that decides it, both ways (`Stops`: the nos
canon would refuse it on now, and the nos after which it can no longer pass
whatever the rest say; each how many more, each with a reason, and whose no
can be one), so a page names a room's holders from the state, never
asking canon itself. `canon_institution::asked` binds each proposal to its
filing time. `Decision::first_refusal` supplies the first refused requirement
in decision order. The group identifies the nos that stood at that instant.
Let back in, they hold the house again, not its rooms,
until a room is given again.
A grant of the house itself is a join: the house deciding by its own
procedure to let someone in. `View::rooms` says it the same way (asked with
its stops, given, or turned down with its nos), but the fold never counts it
toward who belongs: membership moves only by a member act, so a join given is
the house's answer for whoever carries a person in, never the carrying.
A sanction is a setting on one member for one adopted rule, on one thing: a
word, a lower most or a pause, every step past a word ending on its own
`until`. It states when the breach happened (`breach`), the group's decided
fact; one for a breach after it was put is words (`BreachLater`). A repair and
a ladder are settings too; the engine holds no ladder of its own. A sanction
agreed is held to the ladder in force before it was filed: canon's own `ladder`
counts that member's sanctions (conflicts) and repairs (support) on the cited
rule and every wording it replaced, of those in force strictly before the
breach. So the next rung answers a new breach after a sanction, never a second
decision on the same one. One harder or longer than the rung that count reaches
never comes into force (`Harsher`, with what it counted, the ladder and the rung
for a page); with no ladder in force it is said, never enforced
(`Standing::Said`). A setting past
its `until` has lapsed, and its end feeds `recheck`. A repair resets the count
and ends nothing. The door refuses with `Part::Sanction` only where the lend
gives the group `Kind::Sanction` or its owner said yes to the act, and `check`
refuses the same use with `Reason::Sanctioned` (`community/tests/sanctions.rs`).
Of the room a change is placed in and the room of what it ends, the higher
decides, as canon's `Scope::over` says. A removal its author places, in the
same second, in a room above its target's is decided there alone; the house's
own room, `house`, is the group's main one, above every other. One placed below
or beside what it ends is set aside with its placement, as canon refuses it. A
replacement put below a setting it replaces is decided by that setting's room,
so a room never ends the main room's rule on its own say; the main room has an
electorate here (who belongs), so it decides as canon-core does, where
canon-institution, lacking one, refuses. A limit may state its own `until`, a
ruling's, and lapses there as a sanction does (`community/tests/disputes.rs`).
Which answers count is canon's: the fold hands it every answer and takes its
count, none dated before its proposal and every one from its second (the state
shows only those, as canon keeps that rule private); a writer's same
proposal filed again while the first is open is one submission. The state holds
every proposal (each setting, each removal, each rule in prose, each change of
how the group decides, `Adopts`) in one shape: its words, its state, whom it
waits on and whose yes carries it (`needs`), and each answer canon counts with
its writer, reason and, where an entry was written on another's computer, whose
(`via`). Every reading of an unsure record is judged; a proposal they hold
differently is `Unsure`, and a use they answer differently is
`Unknown(Unsure)`, as is one they all let in on different terms (other
approvals, seats or limits): at the door and on the page alike, a reading in
doubt is never a yes. `GroupState::evidence` digests the record whole with what
was learned, so equal digests mean equal states at the same moment.

The walk (`community/src/group/walk.rs`) answers a request (who, the thing,
the action and its amount, the jobs it is made under) from the folded record,
for every authority the use needs: the owner, by its offer, and each group on
the lend's path. A use needs every one's yes; within one, any sufficient
permission will do, and none supplies another's. A group the lend requires lets
in only what an approval of the exact command or a seat in a job keeping the
action permits; a group the lend reaches starts from all and narrows. Which
questions a group decides is the lend's own statement (`Lend::gives`): by
default its door (guests) and its turns (the most one asking may ask; how many
guests at once). Anything else that shrinks what the owner offers the group's
own members (at once for members, only some members, a job's gate on an action,
a sanction) binds only where the lend gives that kind or the owner said yes to
that act in the record, and is otherwise said with its reason (`Unbound`),
never enforced; each part that binds is said with why (`Bound`: the group's
door, its turns, its jobs where the lend requires it, the lend's gift, or the
owner's yes), so a page can mark what binds by the owner's yes. A seat holds only while its member belongs: it ends when they leave, and their
return doesn't restore it (the group seats them again if it wants), while what
they did in it stands. One on
someone outside the house when it was put is said, never enforced
(`Unenforced::NotMember`), since who from outside comes in is the group's door
question. The walk's `Walk` is
plain data: each authority's answer, with the approvals, seats and limits it
stood on, or each refusal with the institution that holds the decision that
would change it (`Missing`), the owner or a group's room, and who decides
every part of the lend, rule in force or not (`Decides`, from `decides(lend)`):
the owner's offer, each group's door and turns, each kind and act the lend
gives, the rest the owner's, and a required group's approvals in its commands
room. A group hands questions it decides itself (its door and turns, or what
the lend gives it) about a thing to one of its rooms by its own procedure
(`Value::Delegates`, put above that room; the room is canon's `Scope`, and above
and inside are canon's `Scope::over` and `covers`): while it holds, a setting of those
kinds binds only from that room or one inside it (`Because::Delegated`), and
any other is said, never enforced (`Unenforced::OtherRoom`), as is a setting
of another kind put in that room once it was first handed a question; one put
there before binds as it did. Who decides names the room. Taken back, the
room's power ends and what it decided while it held it stands. The door builds one
kernel owner per authority from it, and `check` projects it in `Reason`'s
order, so the door and a page never answer a use differently
(`community/tests/access.rs`: the printer a member lends a makerspace, a
school's printer that needs both the school's and a robotics club's yes). A
`check` that names no lend reads every setting in force as binding, as every
check did before lends were stated; `check_lend` reads the lend's terms.
`check` judges the active set whole before any grant, names every seat a permit
stood on (its witness), and is Core RBAC's CheckAccess on every small state
(`community/tests/group_rbac.rs`). `group_json` is them over JSON;
`community/wasm` builds it for a page that may run no WebAssembly.
Beside the plain model, the sweep reads each room of every generated record and
playground story with canon-institution's `interpret`, from the starting
agreement its `adopted` builds, over the record less what the fold set aside,
and again with every setting's placement gone, as older records hold it;
where the two part it names a reason from a closed list, each checked on the
record (`community/tests/sweep/institution.rs`, `Apart`).
`tests/conformance/group.json` holds the vectors every surface reproduces: the
418 cases on which the lean engine and the judgment it replaced (removed after
26c802d) answered alike on frozen inputs, and, in its `provenance`, how many
agreed, which differ by design and why, and what could not be carried over.

## Context and identity

`Exercise` is a key-authenticated descriptor for profile-owned operation/resource
IDs. `KeyIngress` binds the actual key and action; the installed profile and real
witness establish represented identity, target and effect meaning.

`Request` adds explicit Actor (key/session/bearer/anonymous), Subject
(none/unscoped-principal/group-person) and AuthorityUse (personal/application/public). Its
resource supplies a complete independent `Ingress` tuple at derive and refresh.
No anonymous request needs an invented key/person, and absence of an app never
becomes personal authority. `Request::profile` supports resource-owned personal
or public operations without inventing generic platform operations. Its owner set
comes from the acquired resource's Basis, never the caller's proof subset.

An unscoped principal is personal authority under an original key before a
group's identity lookup; it is permitted only for profile-owned operations.
Every classified operation rejects that subject. Policy actor selection
binds the complete credential, including issuer-bound session identity, rather
than reducing a session to a key. `AuthorityId::session` names exact original bytes
under the issuer and profile namespace; it supplies no authentication by itself.

The fixed-observation `atomic`/`PersonalProfile` conveniences use the same sealed
derive/prepare/execute path. They construct no proofs from records, reject every
nonempty obligation set, and invoke an exclusively owned FnOnce commit only after
authorization. Personal source attenuation preserves the parent dependency and
uses the same Scope inclusion relation. The installed interpreter still proves
original authentication and protocol-specific issuer/alias meaning; source truth
is explicit, never defaulted. Mutable observations or I/O require their own owner.
An explicitly empty interval has no live instant and cannot attest a historical
admission window.

A profile's classified operations are its `Vocabulary` (`src/vocabulary.rs`):
closed associated types for app class, realm, operation and resource, and pure
functions saying which class allows which operation, which resource family an
operation acts on, what a resource is bound to, and who owns it. A classified
request has one form, which the kernel checks: a person of the resource's
group, under a key or session, personally or through an app. The trait is implemented on a type
with no values, so no caller hands the kernel another table at run time; a
different table is a different build. The kernel hashes the definitions (its
`Encoder` writes the vocabulary's domain first and finishes the digest), names
the required owners, and checks class, family, own-app binding and realm when a
typed `Request<V>` is built, and the class again before each owner's approval is
derived. Scopes, policies and records hold a classified value erased to its
vocabulary and identity: it compares, never decides. A key-only `Exercise` that
names one has an explicit execution-context need. Profile-defined/unclassified
operations cannot erase classification or reinterpret a classified resource as
a string. The community profile's vocabulary is `community/src/vocabulary.rs`;
the kernel proves the mechanism over a second, test vocabulary
(`tests/profiles/vocabulary.rs`).

`IDENTITIES.md` states the identity-v1 byte grammar and the community
vocabulary's frozen domains. Full 256-bit identities/origin labels differ from
presentation, hosting/routing and code selection. Class change makes a distinct
identity; an ID alone grants no entitlement. Two vocabularies must choose
different domains: the kernel cannot force two profiles apart.
Class/compartment/issuance enforcement at actual native ingress remains the
embedding's obligation, not a process-sandbox claim.

## Bytes, replay and continuation

Every current effect owns its original byte value. Hashing uses streaming
frame 4 (`ENCODING.md`), including raw byte/key/digest fields, without a JSON
value tree or second framed body buffer. JSON convenience capture is explicit;
opaque bytes are never parsed or normalized for replay. Original external content
IDs keep their producer; resolved streams/verified blob handles stay resource-
owned and are bound by actual preparation, not a fabricated in-core I/O trait.

Report schema is v7 (unpublished); typed request wire is v2. Earlier frame-3
vectors survive only behind a test-only historical reader; production has no old
hashing branch. Replay re-evaluates the original purpose, context, bytes, basis,
evidence and time, returns data only, and rejects changed schema/context/verdicts.

Proofs are scope/guard-invariant, non-Clone and non-Deserialize. Ready owns its
exact Effect and Witness. Commit can hand off one Lease; each protected unit
consumes it, checks the owner's sweep contract and rederives/prepares/commits.
Only the resource output carries a successor. This is not global exactly-once:
durable intent/idempotency and budget consumption belong to the resource.

## Verification and extension

The whole gate is `python3 scripts/check.py`. The original acceptance assertions
are frozen (`fixtures/contract/`); test-only adapters translate retired
construction syntax and original signatures into the real
carrier/profile/scaffold. Compiler controls cover live construction, privacy,
invariance, effect substitution and linear use. Fault plants must compile and
cause the named behavior to fail. Missing/zero-test runs are not evidence.

An extension names its invariant, original producer, legitimate root/owner set,
one state owner and actual effect boundary. It supplies a profile/carrier/witness,
not a callback returning permission or an unchecked proof constructor. Authority
models and interpretation belong to the library; a native platform contributes
small carrier and effect adapters, not a second authority engine. Reference
fixtures do not establish native activation or actual I/O enforcement.

Native acceptance tests have their own package, `integration/`, which depends on
a svrngs checkout. It retains native failures without making another project's
migration the library's default test status; see `integration/README.md`.
