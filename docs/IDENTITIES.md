# Authority identity v1

These are closed definitions in a profile's `Vocabulary`, hashed by the kernel;
not a new encoding of a native pass/act. Their SHA-256 domains and bytes are
independent of prototype record/frame 3. Original native group IDs and public
keys enter as their exact 32 bytes.

## The kernel's grammar

The kernel's `Encoder` starts each digest with the vocabulary's domain, takes
only bytes, 32-byte values and length-prefixed names from the vocabulary, and
finishes the digest itself; a profile cannot skip a field or supply a digest.

```text
application: APPLICATION_DOMAIN || realm (the vocabulary's encoding)
             || name UTF-8 byte length[u64 BE] || name UTF-8 || class tag[1]
resource:    RESOURCE_DOMAIN || definition (the vocabulary's encoding)
```

SHA-256 of those bytes is the full AuthorityId. The browser origin label is `a`
followed by the full digest in RFC4648 base32, lowercase, unpadded (53
characters). It carries no recoverable routing key/truncated-name suffix;
routing is a separate authenticated binding. A code version or location is not
part of this stable authority identity. A different class/realm/name is a
different authority identity. A wire-supplied cached digest is never
authoritative. Names use the existing validated Id rules (1–256 UTF-8 bytes, no
controls or leading/trailing whitespace); no extra normalization.

Two vocabularies must use different domains; the kernel cannot force it.

## The community vocabulary (`community/src/vocabulary.rs`)

Descriptor: version 1, realm, validated logical name, immutable Record/Connector
class. Group realm uses the native full BLAKE3 group ID; Computer realm uses the
actual Ed25519 public key.

```text
"eudoxia/application-identity/v1\0"
|| realm tag [00 Group / 01 Computer] || realm bytes[32]
|| name UTF-8 byte length[u64 BE] || name UTF-8
|| class tag [00 Record / 01 Connector]

"eudoxia/resource-identity/v1\0" || kind tag || fields
00 RecordPart   : group bytes[32] || application AuthorityId[32]
01 Lend         : owner public key[32] || name length[u64 BE] || name UTF-8
02 AppEndpoint  : application AuthorityId[32]
03 NativeBroker : realm tag || realm bytes[32] || name length[u64 BE] || name UTF-8
```

Its operations are ReadRecord, AppendRecord, CorrectRecord, ReadExternal,
SendExternal, UseOwnEndpoint, ReadBrokerStatus, ReadPublicOutput and UseLend.
Group record operations act on their RecordPart, external operations and lend
use on a Lend, own use on that application's AppEndpoint, broker status on a
Broker. Record rejects ReadExternal/SendExternal; Connector rejects
AppendRecord/CorrectRecord. Own-record and own-endpoint operations must bind
the same application AuthorityId; group-scoped record operations must use that
group, and Computer-scoped record apps still require the actual target group's
owner authority. An identity/ID alone grants no entitlement.

## Classified operation/context contract

The kernel applies the vocabulary's table where a typed request is built and
again before each owner's approval, even when every supplied grant or standing
policy would independently permit the operation. The authenticated resource
guard binds the actual operation; a client cannot rename one operation to
another to defeat the class constraint.

Legacy string Application/Resource/Operation values retain their prototype
encoding and meaning as a distinct representation. Classified values are held
erased to their vocabulary and identity (an operation to `{"<vocabulary>":
"<name>"}`), which compares but never decides. Mixing a classified value with
legacy meaning, or naming one in a key-only exercise, produces an explicit
unsupported-context need and no authority. A legacy string that happens to
equal a classified label is not promoted to it. The name wrappers do not
implement Into<String>: passing a refined Application, Resource or Operation to
a legacy string constructor cannot silently discard its meaning. `as_str` is
presentation; deliberately rebuilding a legacy value from that string still
does not grant classified authority.

Wire representations distinguish classified objects from legacy strings;
descriptor version is exactly 1; unknown versions/fields and invalid names are
rejected on parse. Derived identity/cache fields are private and recomputed
from the parsed descriptor. This is serialization of an untrusted claim, not
authentication.

## Independent vectors and compatibility

`scripts/identity_vectors.py` is an independent Python hashlib/base32 producer,
not a call back into the Rust serializer. Its community-vocabulary results are
frozen in `community/tests/vocabulary.rs`, its test-vocabulary results in
`tests/identities.rs`.

Reports are v7 and typed Requests v2. This identity grammar does not change
original native signatures, historical frame-3 vectors, or any native wire or
authority policy.
