//! Class/realm identities are immutable untrusted definitions, not permissions.
//! docs/IDENTITIES.md is their byte contract, independent of report encoding.
use crate::native::{Native, NativeOperation};
use crate::vocabulary::{Encoder, Vocabulary};
use crate::{Exercise, Id, Invalid, Principal};
use alloc::{boxed::Box, string::String};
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
pub struct ApplicationAuthority<V: Vocabulary = Native> {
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
    pub(crate) fn define(realm: V::Realm, name: Id, class: V::Class) -> Self {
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
        Ok(Self::define(d.realm, d.name, d.class))
    }
}

/// A resource's identity: the kernel's hash of the profile's definition.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ResourceIdentity<V: Vocabulary = Native> {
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
    pub(crate) fn define(definition: V::Resource) -> Self {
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
        Ok(Self::define(w.definition))
    }
}

// Legacy string is an explicitly different wire form, never a shorthand for a
// classified identity. Derived labels are cached presentation, not equality.
// Keep the larger native descriptor/cache behind one owned pointer, rather than
// increasing every legacy Scope/Claim by the largest descriptor's inline size.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Named<N> {
    Legacy(Id),
    Native(Box<(N, String)>),
}
macro_rules! refined_name {
    ($ty:ident,$wire:ident,$wire_name:literal,$native:ty,$ctor:ident,$getter:ident,$label:expr) => {
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(from=$wire_name,into=$wire_name)]
        pub struct $ty {
            value: Named<$native>,
        }
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(untagged)]
        enum $wire {
            Legacy(Id),
            Native($native),
        }
        impl $ty {
            pub fn new(value: impl Into<String>) -> Result<Self, Invalid> {
                Ok(Self::from($wire::Legacy(Id::new(value)?)))
            }
            pub fn $ctor(value: $native) -> Self {
                Self::from($wire::Native(value))
            }
            pub fn $getter(&self) -> Option<&$native> {
                match &self.value {
                    Named::Native(n) => Some(&n.0),
                    _ => None,
                }
            }
            pub fn as_str(&self) -> &str {
                match &self.value {
                    Named::Legacy(n) => n.as_str(),
                    Named::Native(n) => &n.1,
                }
            }
        }
        impl From<$wire> for $ty {
            fn from(value: $wire) -> Self {
                let value = match value {
                    $wire::Legacy(n) => Named::Legacy(n),
                    $wire::Native(n) => {
                        let label = ($label)(&n);
                        Named::Native(Box::new((n, label)))
                    }
                };
                Self { value }
            }
        }
        impl From<$ty> for $wire {
            fn from(value: $ty) -> Self {
                match value.value {
                    Named::Legacy(n) => Self::Legacy(n),
                    Named::Native(n) => Self::Native(n.0),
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
    authority,
    |a: &ApplicationAuthority| alloc::format!("app:{}", a.identity().hex())
);
refined_name!(
    Resource,
    ResourceValue,
    "ResourceValue",
    ResourceIdentity,
    identified,
    identity,
    |r: &ResourceIdentity| alloc::format!("resource:{}", r.identity().hex())
);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(from = "OperationValue", into = "OperationValue")]
pub struct Operation {
    value: OperationValue,
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum OperationValue {
    Legacy(Id),
    Native { native: NativeOperation },
}
impl Operation {
    pub fn new(value: impl Into<String>) -> Result<Self, Invalid> {
        Ok(Self::from(OperationValue::Legacy(Id::new(value)?)))
    }
    pub fn native(value: NativeOperation) -> Self {
        Self::from(OperationValue::Native { native: value })
    }
    pub fn native_kind(&self) -> Option<NativeOperation> {
        match self.value {
            OperationValue::Native { native } => Some(native),
            _ => None,
        }
    }
    pub fn as_str(&self) -> &str {
        match &self.value {
            OperationValue::Legacy(id) => id.as_str(),
            OperationValue::Native { native } => native.as_str(),
        }
    }
}
impl From<OperationValue> for Operation {
    fn from(value: OperationValue) -> Self {
        Self { value }
    }
}
impl From<Operation> for OperationValue {
    fn from(o: Operation) -> Self {
        o.value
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
        e.application.authority(),
        e.resource.identity(),
        e.operation.native_kind(),
    );
    if app.is_none() && resource.is_none() && operation.is_none() {
        return Ok(());
    }
    let app = app.ok_or(ContextFailure::Missing(ContextNeed::ApplicationIdentity))?;
    let resource = resource.ok_or(ContextFailure::Missing(ContextNeed::ResourceIdentity))?;
    let operation = operation.ok_or(ContextFailure::Missing(ContextNeed::OperationMeaning))?;
    classified::<Native>(app, operation, resource)
}

/// The class check, before any owner's approval counts: the class must allow
/// the operation, which must act on its resource's family, bound to this
/// application and to its realm where either is bound.
pub(crate) fn classified<V: Vocabulary>(
    app: &ApplicationAuthority<V>,
    operation: V::Operation,
    resource: &ResourceIdentity<V>,
) -> Result<(), ContextFailure> {
    if !V::shape(operation).keyed() {
        return Err(ContextFailure::Missing(ContextNeed::ExecutionContext));
    }
    if !V::allows(app.class(), operation) {
        return Err(ContextFailure::ClassDenied);
    }
    let binding = V::binding(resource.definition());
    if !V::targets(operation, resource.definition())
        || binding.application.is_some_and(|id| id != app.identity())
    {
        return Err(ContextFailure::ResourceMismatch);
    }
    if let (Some(expected), Some(group)) = (
        V::group(&app.realm()),
        binding.realm.as_ref().and_then(V::group),
    ) && expected != group
    {
        return Err(ContextFailure::ResourceMismatch);
    }
    Ok(())
}
