# Context and ingress v2

`Exercise` is a key-authenticated profile descriptor; it never decides a
classified value. `Request` supports explicit
Actor (key, issuer-bound local session, issuer-bound bearer identity, anonymous),
Subject (none, unscoped principal, group-bound person) and AuthorityUse
(Personal, Application, Public). These are untrusted claims. A resource supplies
an independently authenticated full actor/subject/use/operation/resource Ingress
at derive and refresh. Parsing never authenticates it. Absence of an application
does not become personal authority, and a session is not its issuer's key.

Session/bearer IDs are non-secret 256-bit commitments/owner-generated identities,
not credentials. Authentication and replay state remain with the admitting owner.
A signature delegation can end only at Actor::Key, not an invented session key.

## Classified meanings

A classified request has one form, which the kernel checks: a group-bound
person, under a key or session (never anonymous or a bearer), personally or
through an app its class allows, of that app's group. Its owner set comes from
its exact context and target: the person, and the owner its vocabulary names
for the resource (a realm's group, or the resource itself).

In the community vocabulary, an app appends or corrects its own part of a
group's record; the owners are the person and the target group. Connector
cannot append/correct. Actual resource family, own-app ID and group must match.
A matching human/display name is no identity conversion. Missing owner policies
yield an explicit need; extra policies cannot replace them. A compiled profile
still proves actual source/owner legitimacy, eligible-group bindings and real
operation classification, including that the class it states is the app's: an
app that reads what others lend is a Connector.

## Profile-owned meanings

`Request::profile` accepts unclassified operation/resource IDs for explicit
personal (person + key/session) or public (no subject) use. The acquired resource's
Basis fixes the nonempty required-owner list; the request's proof subset cannot.
Its independent `Ingress::profile` fixes the full tuple, so caller relabelling
does not authorize another action/target or borrow another session/person.

Classified application use and classified resource definitions cannot enter
this path. Unknown app meaning cannot default to an unconstrained personal operation.
Further group/file/control/visitor rules belong to the actual profile and use
the same kernel, rather than a speculative generic platform operation enum or
an unchecked proof constructor.

Both contexts use one generic derivation/scaffold and streaming frame 4. Request
wire version is exactly 2; unknown fields/versions fail. Reports use v7.
A resource that measures its body builds its ingress with `Ingress::measured`:
what the body commands per named quantity, judged against scope ceilings. The
request built from that ingress carries the same `amounts`, and they are part of
the tuple compared at derive and refresh. A descriptor stating amounts the guard
did not measure, or different ones, does not derive. A request stating none
writes no field, so its bytes are unchanged.
Earlier frame-3 vectors have a test-only reader, never a runtime fallback.
Native carrier integration is the embedding's responsibility.
