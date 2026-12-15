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

`canon::values` reads the same record for typed values a house wrote with its
rules: an annotation of the caller's kind about a commitment, held while canon's
institution reader holds that commitment active. A commitment names the one value
it carries by `canon::pin` in its own content, in the field the House rules
page writes it to (an assert's `source`, a supersession's `rationale`), compared
exactly: a pin quoted in a rule's words names nothing. A yes to the commitment is a yes
to exactly that value; anything else about it is recorded, not enforced, with its
`Unheld` reason. Acts canon's signature check does not count are left out of the
reading, as canon's projection leaves them out. Missing evidence never reads as
a rule that sets nothing: a commitment in force whose pin field holds a pin of
the kind read, with no value of that pin held (not delivered, or its signature
does not count), is `CanonError::Missing`, and the reading closes.
`Values::evidence` fingerprints the exact record read, every counted act's id,
canon digest and signature in no order, with the arrangements, so readings of
two different records never share it. `Values::recheck` is the earliest moment
the answer can change with nothing new written: an act dated ahead, a stated
fact due, a seat's horizon, or a consent wait ending (canon's
`Institution::next`). The community profile's `lend::house` parses a value with
a closed shape and only narrows a lender's offer with it; `narrow` cites, for
each field, every value that holds it at its setting, so the citation is the
same in whatever order the values arrive. `community/tests/chain.rs` drives the chain from signed and
unsigned records, with agents acting, and sweeps every act and pair of acts an
outsider can append.

`canon::agreed` is the same reading for a group whose carrier, not its record,
says who belongs (svrngs's spans). The carrier's joins and leaves are canon acts it
states. When the group adopted canon's institution reader for the room its
values are kept in, and what it reads from then, is canon's to say
(`canon_institution::adopted`): until then nothing is in force; from then the
adoption is the starting agreement, each membership statement takes effect at
its time with nobody's assent asked, and canon decides the rest, how the
adoption can be undone included (nobody opts a group back out alone).
Eudoxia only checks the record's acts are well formed and unambiguous and
reads the values from canon's reading. Before the group opts in, `agreed` answers
`Agreed::NotYet { recheck }`: when the same record can first say otherwise
(an act dated ahead, or the end of a consent wait on the opt-in), so a cached
"not yet" is read again then.
`community/tests/members.rs` drives it with people joining and leaving, and sweeps
every act, and pair of acts, one member and their own agent can write.

`lend::house::decide` (community feature `canon`) is the one judgment of a
house's lend rules for every surface: the lender's door, the House rules page
and an app the house lets ask. The verified slice (the carrier's membership
acts, the House rules acts, whether every chain arrived whole), the room, the
reader's clock and one question (a lend, by name and, where its surface knows
it, by identity, `Thing`: its owner's first key and the id its owner gave it;
its lender's offer; a member by first key, a guest or the lender; a count, for
a count question) go in. A value naming a `Thing` (`Terms::thing`) sets that
thing alone under any name, so a rename keeps it and a new thing put in its
place under its name doesn't; a value written by name keeps its name-wide
scope. Asked without an identity where such a value is in force, the answer is
`Unknown(Unidentified)`, never a match by name. Out
come a verdict (`Permitted`, `Refused` or `Unknown` with one closed `Reason`,
`Inapplicable` for the lender's own use), judged in `Reason`'s order: the
record (a holed chain, a missing value, canon's refusal), a value this build
can't read for this lend or every lend, a value naming a thing the question
doesn't identify, then guests, members and the count.
An entry the carrier couldn't tell (an older page's reference two acts share)
arrives as the act it is under each reading; every combination of readings is
judged, none dropped or picked by arrival, and a question all of them answer
alike (verdict and offer) is answered, any other is `Unknown(Unsure)`, with
each lend rule they hold differently in the state `Unsure`. A reading that
could be the house's adoption can reach every lend; one about other lends
reaches none of this one's.
With it come the narrowed offer, each narrowed field's rules, the request and
evidence fingerprints (hex; the request leaves out the clock, so unchanged
fingerprints never extend an answer), canon's recheck, the earliest wait's
end, and each lend rule's state as a closed set (`Proposed`, `Agreed`,
`NotInEffect` with a `Why`), its filing time, electorate and who hasn't
answered, by first key, from canon's `Decision::filed`, `waits` and the
projection's holders. Nothing in it is meant to be shown as is: surfaces
render names and words. A question may name an `Operation` an app declares governed on the lend
(name, an integer `Amount` with its unit, or none where the offer declares the
operation with no amount, `Offer::no_amount`; whether it lets a lower amount run),
and the roles the request is made under (`Active`: by role alone, the change
itself saying "as curator", which decide stands on the appointment the asker
holds the role by when asked, so it can't be stale; or as taken up earlier in a
session, naming the exact appointment and, where it takes effect on acceptance,
the acceptance that made it effective. Either is the surface's fact, never
confirmed here, so a permission says it stands on it, appointment named, in
`Given::Standing`). It is judged only where a lend rule in force keeps it for a
role (`Terms::office`: the role, its operations, the house's choice of when an
appointment takes effect, on its decision or on the appointee's acceptance, and
of how a holder takes it up, `takes_up`: `with_each_change`, the default when
absent, where a request not naming the role is `NotActivated`, or `holding`,
where holding exactly one effective appointment to it is enough); any other is
`Unknown(Unsupported)`. An office written to grant alone (`Office::grant`,
`alone`) is an alternative: any one such role taken up that keeps the
operation is enough (Core RBAC's CheckAccess; `community/tests/core_rbac.rs`
compares decide with an independent reference on every state of two users,
roles, operations and resources). An office written without it, as every
office was before, keeps its meaning: the offices keeping an operation are one
joint grant, every one taken up (`written_before.json` replays 6a69daa's own
records and answers). A house wanting several roles at once says so apart
(`Terms::together`: the operation and the roles, every one held and taken up
by the one asking). Every
role a request is made under must be one the asker holds now, judged whole
before any grant. Offices,
appointments (`Terms::appoint`, bound to the office's commitment, the procedure
revision it was made under) and the house's ceilings (`Terms::ceiling`) are
ordinary lend rules, decided by the room's procedure through canon's
institution reader; withdrawal is a removal, reappointment a fresh rule. An
acceptance is the appointee's own entry (`ACCEPTS`) naming that exact
appointment, made once the house agreed it; a vote, an acceptance of an earlier
appointment or one after withdrawal counts for nothing. A role nobody holds lets
nobody ask. Refusals are closed (`NotActivated`, `StaleActivation`,
`MixedRevisions`, `AwaitingAcceptance`, `Withdrawn`, `NobodyHolds`,
`NotAppointed`, `OverHouse`, `OverLender`): a role taken up under anything but
what the person holds it by now (an earlier appointment, or this one before it
was accepted) is `StaleActivation`, and an appointment under an office since
replaced is `MixedRevisions`; neither joins with the newer revision. Amounts are exact: over the lower of the house's
and the lender's ceilings (`Offer::operations`) nothing is permitted and the
most that would be is `Answer::instead`. `Answer::roles` gives each role's
office, how it is taken up, who holds it and whom the house waits on to accept, by first key and
appointment, and its ceilings. Inputs deny
unknown fields; an `Answer` reader ignores fields it doesn't know.
`decide_json` is the same over JSON and refuses
anything not exactly that input as `Malformed` before any rule is read (a
`NaN` count arrives as `null`). `community/tests/conformance/*.json` are the
vectors every surface reproduces: the reviewer's 13 House rules page inputs,
the door's reasons in order, the Airlock cases a house decision answers, and
the curator run's steps for both lifecycles (`curator.json`), and its five steps
with the role named on each change, and a house where holding it is enough
(`taking_up.json`), and the access model's hard cases: alternative and joint
roles, an operation with no amount, the roles of a request judged whole, and a
shared thing by identity (`access_model.json`).

The slice is read here too, from the raw record, so the door and the page hold
no copy of the reading. `lend::house::read_entries` takes a `Record` (the group,
the `app` a House rules entry carries, its entries past admission as svrngs
hands an app, who stood when as spans, and the gaps a carrier knows: a hole, an
entry not following its writer's last, a fork, an entry held but refused) and
the room, and gives the slice, `Whose` record it waits on, each writer with a
gap between verified entries, and each House rules entry and correction as
read (`Counted`, `Unsure` with what it could name, `Forked`, or `Uncounted`
with a closed why). Membership becomes the house's grants by first key; an
entry speaks for its writer's first key, or, in older records, the one person
of that name joined by its time; an act naming another by the id a page before
keys made from names names the one thing it can, and two make it unsure under
each reading; a correction is its writer's undoing at its time; a fork told
whole is two readings, any other makes each act from it on maybe absent.
`decide_record` is the door's whole judgment of a use: what the carrier
`Remembered` (each writer's newest entry, who wrote House rules, what caution
did) makes a lost newest entry a gap, `decide` answers, and `Caution` holds a
gap between verified entries, under `Light` only for a house with a sign of
House rules (its adoption said, or a House rules writer's gap), as
`Unknown(Incomplete)`; it says what to remember next and leaves keeping it to
the carrier, and `forgotten` is the answer for a known house whose memory was
lost. `record_json` is both over JSON, `{"ok": …}` or `{"error": …}`.
`entries.json` holds 409 records: 404 svrngs's own door tests handed its door
(the gaps, refs, stories and curator tests at 052c72d04), with each part the
door said of them, and five read here alone.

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
