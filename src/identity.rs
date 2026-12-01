//! Class/realm identities are immutable untrusted definitions, not permissions.
//! docs/IDENTITIES.md is their byte contract, independent of report encoding.
use crate::vocabulary::{Encoder, Vocabulary};
use crate::{Exercise, Id, Invalid, Principal};
use alloc::{boxed::Box, collections::BTreeMap, string::String};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AuthorityId(#[serde(serialize_with = "crate::encoding::raw")] [u8; 32]);
impl AuthorityId {
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }
    /// An issuer/profile-bound session name. This identifies original bytes; it
    /// does not authenticate possession or promote a label into a signing key.
    pub fn session(issuer: Principal, namespace: &Id, original: &[u8]) -> Self {
        let mut h = Sha256::new();
        h.update(b"eudoxia/session/v1\0");
        h.update(issuer.bytes());
        name(&mut h, namespace);
        h.update((original.len() as u64).to_be_bytes());
        h.update(original);
        finished(h)
    }
    pub fn bytes(&self) -> &[u8; 32] {
        &self.0
    }
    pub fn hex(&self) -> String {
        self.0
            .iter()
            .flat_map(|b| {
                [
                    char::from(b"0123456789abcdef"[(b >> 4) as usize]),
                    char::from(b"0123456789abcdef"[(b & 15) as usize]),
                ]
            })
            .collect()
    }
    pub fn origin_label(&self) -> String {
        const ALPHABET: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
        let mut out = String::from("a");
        let (mut bits, mut acc) = (0_u32, 0_u32);
        for b in self.0 {
            acc = (acc << 8) | u32::from(b);
            bits += 8;
            while bits >= 5 {
                bits -= 5;
                out.push(char::from(ALPHABET[((acc >> bits) & 31) as usize]));
            }
        }
        if bits > 0 {
            out.push(char::from(ALPHABET[((acc << (5 - bits)) & 31) as usize]));
        }
        out
    }
}

fn name(h: &mut Sha256, value: &Id) {
    h.update((value.as_str().len() as u64).to_be_bytes());
    h.update(value.as_str().as_bytes());
}
fn finished(h: Sha256) -> AuthorityId {
    AuthorityId(h.finalize().into())
}

/// An application's authority: its realm, name and class, the class hashed
/// into its identity. The fields are private and parsing recomputes the
/// digest, so another class is another identity with no inherited grants.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ApplicationAuthority<V: Vocabulary> {
    realm: V::Realm,
    name: Id,
    class: V::Class,
    identity: AuthorityId,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, bound = "")]
struct ApplicationDefinition<V: Vocabulary> {
    version: u8,
    realm: V::Realm,
    name: Id,
    class: V::Class,
}
impl<V: Vocabulary> ApplicationAuthority<V> {
    pub fn new(realm: V::Realm, name: Id, class: V::Class) -> Self {
        let mut e = Encoder::new(V::APPLICATION_DOMAIN);
        V::encode_realm(&realm, &mut e);
        e.name(&name);
        e.byte(V::class_tag(class));
        Self {
            realm,
            name,
            class,
            identity: e.finish(),
        }
    }
    pub fn realm(&self) -> V::Realm {
        self.realm
    }
    pub fn name(&self) -> &Id {
        &self.name
    }
    pub fn class(&self) -> V::Class {
        self.class
    }
    pub fn identity(&self) -> AuthorityId {
        self.identity
    }
    pub fn origin_label(&self) -> String {
        self.identity.origin_label()
    }
}
impl<V: Vocabulary> Serialize for ApplicationAuthority<V> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        ApplicationDefinition::<V> {
            version: 1,
            realm: self.realm,
            name: self.name.clone(),
            class: self.class,
        }
        .serialize(s)
    }
}
impl<'de, V: Vocabulary> Deserialize<'de> for ApplicationAuthority<V> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let d = ApplicationDefinition::<V>::deserialize(d)?;
        if d.version != 1 {
            return Err(serde::de::Error::custom(Invalid::Version));
        }
        Ok(Self::new(d.realm, d.name, d.class))
    }
}

/// A resource's identity: the kernel's hash of the profile's definition.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ResourceIdentity<V: Vocabulary> {
    definition: V::Resource,
    identity: AuthorityId,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, bound = "")]
struct ResourceWire<V: Vocabulary> {
    version: u8,
    definition: V::Resource,
}
impl<V: Vocabulary> ResourceIdentity<V> {
    pub fn new(definition: V::Resource) -> Self {
        let mut e = Encoder::new(V::RESOURCE_DOMAIN);
        V::encode_resource(&definition, &mut e);
        Self {
            definition,
            identity: e.finish(),
        }
    }
    pub fn identity(&self) -> AuthorityId {
        self.identity
    }
    pub fn definition(&self) -> &V::Resource {
        &self.definition
    }
}
impl<V: Vocabulary> Serialize for ResourceIdentity<V> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        ResourceWire::<V> {
            version: 1,
            definition: self.definition.clone(),
        }
        .serialize(s)
    }
}
impl<'de, V: Vocabulary> Deserialize<'de> for ResourceIdentity<V> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let w = ResourceWire::<V>::deserialize(d)?;
        if w.version != 1 {
            return Err(serde::de::Error::custom(Invalid::Version));
        }
        Ok(Self::new(w.definition))
    }
}

// Legacy string is an explicitly different wire form, never a shorthand for a
// classified identity. Derived labels are cached presentation, not equality.
// A classified value is erased to what compares, its vocabulary and identity:
// it is decided only by its vocabulary's typed request, never from this form.
// Keep it behind one owned pointer, rather than increasing every legacy
// Scope/Claim by its inline size.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Classified {
    vocabulary: Id,
    identity: AuthorityId,
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Named {
    Legacy(Id),
    Classified(Box<(Classified, String)>),
}
pub(crate) fn vocabulary<V: Vocabulary>() -> Id {
    Id::new(V::NAME).expect("a vocabulary's name is an Id")
}
macro_rules! refined_name {
    ($ty:ident,$wire:ident,$wire_name:literal,$typed:ident,$ctor:ident,$prefix:literal) => {
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(from=$wire_name,into=$wire_name)]
        pub struct $ty {
            value: Named,
        }
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(untagged)]
        enum $wire {
            Legacy(Id),
            Classified(Classified),
        }
        impl $ty {
            pub fn new(value: impl Into<String>) -> Result<Self, Invalid> {
                Ok(Self::from($wire::Legacy(Id::new(value)?)))
            }
            /// Erased to its vocabulary and identity: it compares, never decides.
            pub fn $ctor<V: Vocabulary>(value: &$typed<V>) -> Self {
                Self::from($wire::Classified(Classified {
                    vocabulary: vocabulary::<V>(),
                    identity: value.identity(),
                }))
            }
            pub fn is_classified(&self) -> bool {
                matches!(self.value, Named::Classified(_))
            }
            pub fn as_str(&self) -> &str {
                match &self.value {
                    Named::Legacy(n) => n.as_str(),
                    Named::Classified(n) => &n.1,
                }
            }
        }
        impl From<$wire> for $ty {
            fn from(value: $wire) -> Self {
                let value = match value {
                    $wire::Legacy(n) => Named::Legacy(n),
                    $wire::Classified(n) => {
                        let label = alloc::format!("{}:{}", $prefix, n.identity.hex());
                        Named::Classified(Box::new((n, label)))
                    }
                };
                Self { value }
            }
        }
        impl From<$ty> for $wire {
            fn from(value: $ty) -> Self {
                match value.value {
                    Named::Legacy(n) => Self::Legacy(n),
                    Named::Classified(n) => Self::Classified(n.0),
                }
            }
        }
        impl TryFrom<String> for $ty {
            type Error = Invalid;
            fn try_from(s: String) -> Result<Self, Invalid> {
                Self::new(s)
            }
        }
    };
}
// serde conversion attributes require type-name literals rather than macro ids.
refined_name!(
    Application,
    ApplicationValue,
    "ApplicationValue",
    ApplicationAuthority,
    classified,
    "app"
);
refined_name!(
    Resource,
    ResourceValue,
    "ResourceValue",
    ResourceIdentity,
    identified,
    "resource"
);

/// An operation: a legacy name, or a vocabulary's operation erased to its
/// vocabulary and name, written `{"<vocabulary>": "<name>"}`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "OperationWire", into = "OperationWire")]
pub struct Operation {
    value: OperationValue,
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum OperationValue {
    Legacy(Id),
    Classified(Box<(Id, Id, String)>),
}
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum OperationWire {
    Legacy(Id),
    Classified(BTreeMap<Id, Id>),
}
impl Operation {
    pub fn new(value: impl Into<String>) -> Result<Self, Invalid> {
        Ok(Self {
            value: OperationValue::Legacy(Id::new(value)?),
        })
    }
    /// Erased to its vocabulary and the name it serializes as.
    pub fn classified<V: Vocabulary>(operation: V::Operation) -> Self {
        Self::erased(vocabulary::<V>(), operation_name::<V>(operation))
    }
    fn erased(vocabulary: Id, name: Id) -> Self {
        let label = alloc::format!("{}/{}", vocabulary.as_str(), name.as_str());
        Self {
            value: OperationValue::Classified(Box::new((vocabulary, name, label))),
        }
    }
    pub fn is_classified(&self) -> bool {
        matches!(self.value, OperationValue::Classified(_))
    }
    pub fn as_str(&self) -> &str {
        match &self.value {
            OperationValue::Legacy(id) => id.as_str(),
            OperationValue::Classified(n) => &n.2,
        }
    }
}
/// A closed operation serializes as its name (a fieldless variant).
pub(crate) fn operation_name<V: Vocabulary>(operation: V::Operation) -> Id {
    match serde_json::to_value(operation) {
        Ok(serde_json::Value::String(name)) => Id::new(name).ok(),
        _ => None,
    }
    .expect("a closed operation serializes as its name")
}
impl TryFrom<OperationWire> for Operation {
    type Error = Invalid;
    fn try_from(wire: OperationWire) -> Result<Self, Invalid> {
        match wire {
            OperationWire::Legacy(id) => Ok(Self {
                value: OperationValue::Legacy(id),
            }),
            OperationWire::Classified(map) => {
                let mut one = map.into_iter();
                match (one.next(), one.next()) {
                    (Some((vocabulary, name)), None) => Ok(Self::erased(vocabulary, name)),
                    _ => Err(Invalid::Context),
                }
            }
        }
    }
}
impl From<Operation> for OperationWire {
    fn from(o: Operation) -> Self {
        match o.value {
            OperationValue::Legacy(id) => Self::Legacy(id),
            OperationValue::Classified(n) => {
                let (vocabulary, name, _) = *n;
                Self::Classified([(vocabulary, name)].into())
            }
        }
    }
}
impl TryFrom<String> for Operation {
    type Error = Invalid;
    fn try_from(s: String) -> Result<Self, Invalid> {
        Self::new(s)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ContextNeed {
    ApplicationIdentity,
    ResourceIdentity,
    OperationMeaning,
    ExecutionContext,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContextFailure {
    Missing(ContextNeed),
    ClassDenied,
    ResourceMismatch,
}
pub(crate) fn check_context(e: &Exercise) -> Result<(), ContextFailure> {
    let (app, resource, operation) = (
        e.application.is_classified(),
        e.resource.is_classified(),
        e.operation.is_classified(),
    );
    if !app && !resource && !operation {
        return Ok(());
    }
    if !app {
        return Err(ContextFailure::Missing(ContextNeed::ApplicationIdentity));
    }
    if !resource {
        return Err(ContextFailure::Missing(ContextNeed::ResourceIdentity));
    }
    if !operation {
        return Err(ContextFailure::Missing(ContextNeed::OperationMeaning));
    }
    // A key alone carries no vocabulary to decide a class by: a classified use
    // is decided only through its vocabulary's typed request.
    Err(ContextFailure::Missing(ContextNeed::ExecutionContext))
}

/// The class check, before any owner's approval counts: the app's class must
/// allow the operation, on a resource bound to no other application. Run where
/// a typed request is built (`context::shaped`, which also binds the family,
/// the subject and the realms) and again where each approval is derived.
pub(crate) fn classified<V: Vocabulary>(
    app: &ApplicationAuthority<V>,
    operation: V::Operation,
    resource: &ResourceIdentity<V>,
) -> Result<(), ContextFailure> {
    if !V::allows(app.class(), operation) {
        return Err(ContextFailure::ClassDenied);
    }
    let binding = V::binding(resource.definition());
    if binding.application.is_some_and(|id| id != app.identity()) {
        return Err(ContextFailure::ResourceMismatch);
    }
    Ok(())
}
