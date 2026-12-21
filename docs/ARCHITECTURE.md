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

`group` is the one answer about a group's settings for every surface: the
lending computer's door, the Group rules page and an app the group lets ask.
Pure functions over plain facts (`Facts`): Eudoxia reads no record and depends
on no institution's crate. Whether an act stands (filed, agreed, refused,
withdrawn, who holds a room, who belongs and when they left) is the
institution's, and arrives decided: `filings::facts` takes each alternative
reading's `Filings`, as the institution decided them, and an `Institution`
answering only what it alone can (whether one room is within another, whether a
placement is above a room, which earlier sanctions and repairs count). What a
setting means about a thing is Eudoxia's: one limit replacing another of its
kind, a sanction held to its ladder, a seat as a gate and its acceptance, a
seat ending when its member leaves, a value lapsing at its own end
(`community/tests/filings.rs`). Every reading of an unsure record is judged; a
use they answer differently is `Unknown(Unsure)`, as is one they all let in under
different limits: a reading in doubt is never a yes (`community/tests/facts.rs`).
A yes names its warrant, held in every reading: where a lend requires the group,
an approval every reading lets it in on, by act, cited in the page's `by` and
the door's; readings that each hold a different one are `Unknown(Unsure)`. One
function (`walk::agreed`) gives that answer to the door and the page alike
(`community/tests/warrant.rs`).
octavia (github.com/alexsbryan/octavia) reads a canon record into these facts;
the canon profile, the record reader and the fold live there.

The walk (`community/src/group/walk.rs`) answers a request (who, the thing,
the action and its amount, the jobs it is made under) from the group's decided facts,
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
(`Value::Delegates`, put above that room; the room is a `Room`, and above and
inside are the institution's to say, `Institution::above` and `within`): while it holds, a setting of those
kinds binds only from that room or one inside it (`Because::Delegated`), and
any other is said, never enforced (`Unenforced::OtherRoom`), as is a setting
of another kind put in that room once it was first handed a question; one put
there before binds as it did. Who decides names the room. Taken back, the
room's power ends and what it decided while it held it stands. The door builds one
kernel owner per authority from it, and `check` projects it in `Reason`'s
order, so the door and a page never answer a use differently
(octavia's tests/access.rs: the printer a member lends a makerspace, a
school's printer that needs both the school's and a robotics club's yes). A
`check` that names no lend reads every setting in force as binding, as every
check did before lends were stated; `check_lend` reads the lend's terms.
`check` judges the active set whole before any grant, names every seat a permit
stood on (its witness), and is Core RBAC's CheckAccess on every small state
(octavia's tests/group_rbac.rs). `facts_json` is them over JSON;
`community/wasm` builds it for a page that may run no WebAssembly, held to
`community/tests/conformance/facts.json`.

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
