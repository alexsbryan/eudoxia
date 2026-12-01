//! The one boundary a profile implements: its closed vocabulary of application
//! classes, realms, operations and resources. A profile names them and decides,
//! in compiled `match`es, which class may use which operation on which resource.
//! The kernel hashes the definitions, binds them, and checks a class before any
//! owner's approval counts; nothing a caller passes at run time changes a table.
use crate::{AuthorityId, Id, Principal};
use core::fmt::Debug;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};

/// A profile's closed set: a fieldless or plain-data enum, never a table value.
/// Implemented explicitly, so a type is declared closed where it is defined.
pub trait Closed: Copy + Ord + Debug + Serialize + DeserializeOwned {}

/// Implemented on a type with no values (`enum V {}`): every item is a type or a
/// pure function of its arguments, so no caller hands the kernel another table.
pub trait Vocabulary: Copy + Ord + Debug + 'static {
    /// The wire key a classified operation is written under.
    const NAME: &'static str;
    /// Hashed first into every application identity. Two profiles must not
    /// share one: the kernel cannot force them apart.
    const APPLICATION_DOMAIN: &'static [u8];
    /// Hashed first into every resource identity, likewise the profile's own.
    const RESOURCE_DOMAIN: &'static [u8];
    type Class: Closed;
    type Realm: Closed;
    type Operation: Closed;
    /// A resource's immutable definition; its identity is the kernel's hash of it.
    type Resource: Clone + Ord + Debug + Serialize + DeserializeOwned;
    /// The class's byte in its application identity.
    fn class_tag(class: Self::Class) -> u8;
    fn encode_realm(realm: &Self::Realm, into: &mut Encoder);
    fn encode_resource(resource: &Self::Resource, into: &mut Encoder);
    /// Exhaustive: the profile's `match` names every class and operation pair.
    fn allows(class: Self::Class, operation: Self::Operation) -> bool;
    /// Whether `operation` acts on a resource of this one's family.
    fn targets(operation: Self::Operation, resource: &Self::Resource) -> bool;
    /// The application and realm a resource is bound to, where it is bound.
    fn binding(resource: &Self::Resource) -> Binding<Self::Realm>;
    /// Who, besides the subject, must agree to any use of the resource.
    fn owner(resource: &Self::Resource) -> ResourceOwner;
    /// The request form the kernel checks for `operation`.
    fn shape(operation: Self::Operation) -> Shape;
    /// The group a realm is, whose people alone act in it; none for a realm
    /// no group's subject stands in.
    fn group(realm: &Self::Realm) -> Option<AuthorityId>;
}

/// What a resource is bound to: an application's own, and a realm's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binding<R> {
    pub application: Option<AuthorityId>,
    pub realm: Option<R>,
}

/// The owner a classified request must have the agreement of, beside its
/// subject. The kernel forms the owner's name; a profile cannot spell one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceOwner {
    /// The group a realm is.
    Realm(AuthorityId),
    /// The holder of a key.
    Key(Principal),
    /// The resource itself.
    Itself,
}

/// The request forms the kernel knows how to check. A profile picks one per
/// operation; it cannot invent a form, so the checks of anonymity, bearer
/// credentials and personal use stay the kernel's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A person of the resource's realm, personally or through an app; never
    /// by a bearer credential.
    Member,
    /// A person, personally (never by a bearer credential) or through an app.
    Person,
    /// Through an app only, by a person or a visitor of the resource's key owner.
    Reach,
    /// Personally only, by a person or a visitor of the resource's key owner;
    /// it needs its full request context.
    Visit,
    /// Anyone, publicly, with no subject.
    Public,
}
impl Shape {
    pub(crate) fn personal(self) -> bool {
        matches!(self, Self::Member | Self::Person | Self::Visit)
    }
    pub(crate) fn applied(self) -> bool {
        matches!(self, Self::Member | Self::Person | Self::Reach)
    }
    pub(crate) fn visited(self) -> bool {
        matches!(self, Self::Reach | Self::Visit)
    }
}

/// The hash state of one identity. The kernel writes the domain first and
/// finishes it, so a profile cannot skip the class or supply a digest.
pub struct Encoder(Sha256);
impl Encoder {
    pub(crate) fn new(domain: &[u8]) -> Self {
        let mut h = Sha256::new();
        h.update(domain);
        Self(h)
    }
    pub fn byte(&mut self, byte: u8) {
        self.0.update([byte]);
    }
    pub fn bytes32(&mut self, bytes: &[u8; 32]) {
        self.0.update(bytes);
    }
    /// Length-prefixed, so adjacent names cannot run together.
    pub fn name(&mut self, name: &Id) {
        self.0.update((name.as_str().len() as u64).to_be_bytes());
        self.0.update(name.as_str().as_bytes());
    }
    pub(crate) fn finish(self) -> AuthorityId {
        AuthorityId::from_bytes(self.0.finalize().into())
    }
}

/// The vocabulary of a profile with no classified operations: its requests
/// name only its own operations and resources (`Request::profile`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unclassified {}
/// No value: nothing of [`Unclassified`] can be named.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Nothing {}
impl Closed for Nothing {}
impl Vocabulary for Unclassified {
    const NAME: &'static str = "unclassified";
    const APPLICATION_DOMAIN: &'static [u8] = b"eudoxia/unclassified/application/v1\0";
    const RESOURCE_DOMAIN: &'static [u8] = b"eudoxia/unclassified/resource/v1\0";
    type Class = Nothing;
    type Realm = Nothing;
    type Operation = Nothing;
    type Resource = Nothing;
    fn class_tag(class: Nothing) -> u8 {
        match class {}
    }
    fn encode_realm(realm: &Nothing, _: &mut Encoder) {
        match *realm {}
    }
    fn encode_resource(resource: &Nothing, _: &mut Encoder) {
        match *resource {}
    }
    fn allows(class: Nothing, _: Nothing) -> bool {
        match class {}
    }
    fn targets(operation: Nothing, _: &Nothing) -> bool {
        match operation {}
    }
    fn binding(resource: &Nothing) -> Binding<Nothing> {
        match *resource {}
    }
    fn owner(resource: &Nothing) -> ResourceOwner {
        match *resource {}
    }
    fn shape(operation: Nothing) -> Shape {
        match operation {}
    }
    fn group(realm: &Nothing) -> Option<AuthorityId> {
        match *realm {}
    }
}
