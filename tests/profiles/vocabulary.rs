//! A second vocabulary, the kernel's own test of its boundary: two classes,
//! two operations, two resource families, and a realm no group's subject
//! stands in. The kernel's class mechanism is proved over it, so it holds for
//! a vocabulary that is not the community profile's.
use eudoxia::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Test {}
pub type App = ApplicationAuthority<Test>;
pub type Identity = ResourceIdentity<Test>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Class {
    Writer,
    Reader,
}
impl Closed for Class {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Realm {
    Group([u8; 32]),
    Device([u8; 32]),
}
impl Closed for Realm {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Op {
    Write,
    Read,
}
impl Closed for Op {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Thing {
    /// An app's own part of a group's record.
    Part {
        group: [u8; 32],
        application: AuthorityId,
    },
    /// What a key's holder shares.
    Shared { owner: Principal },
}

impl Vocabulary for Test {
    const NAME: &'static str = "test";
    const APPLICATION_DOMAIN: &'static [u8] = b"test/application/v1\0";
    const RESOURCE_DOMAIN: &'static [u8] = b"test/resource/v1\0";
    type Class = Class;
    type Realm = Realm;
    type Operation = Op;
    type Resource = Thing;
    fn class_tag(class: Class) -> u8 {
        match class {
            Class::Writer => 0,
            Class::Reader => 1,
        }
    }
    fn encode_realm(realm: &Realm, into: &mut Encoder) {
        let (tag, bytes) = match realm {
            Realm::Group(id) => (0, id),
            Realm::Device(id) => (1, id),
        };
        into.byte(tag);
        into.bytes32(bytes);
    }
    fn encode_resource(resource: &Thing, into: &mut Encoder) {
        match resource {
            Thing::Part { group, application } => {
                into.byte(0);
                into.bytes32(group);
                into.bytes32(application.bytes());
            }
            Thing::Shared { owner } => {
                into.byte(1);
                into.bytes32(owner.bytes());
            }
        }
    }
    fn allows(class: Class, operation: Op) -> bool {
        match (class, operation) {
            (Class::Writer, Op::Write) | (Class::Reader, Op::Read) => true,
            (Class::Writer, Op::Read) | (Class::Reader, Op::Write) => false,
        }
    }
    fn targets(operation: Op, resource: &Thing) -> bool {
        matches!(
            (operation, resource),
            (Op::Write, Thing::Part { .. }) | (Op::Read, Thing::Shared { .. })
        )
    }
    fn binding(resource: &Thing) -> Binding<Realm> {
        match *resource {
            Thing::Part { group, application } => Binding {
                application: Some(application),
                realm: Some(Realm::Group(group)),
            },
            Thing::Shared { .. } => Binding {
                application: None,
                realm: None,
            },
        }
    }
    fn owner(resource: &Thing) -> ResourceOwner {
        match *resource {
            Thing::Part { group, .. } => ResourceOwner::Realm(AuthorityId::from_bytes(group)),
            Thing::Shared { owner } => ResourceOwner::Key(owner),
        }
    }
    fn shape(_: Op) -> Shape {
        Shape::Member
    }
    fn group(realm: &Realm) -> Option<AuthorityId> {
        match *realm {
            Realm::Group(id) => Some(AuthorityId::from_bytes(id)),
            Realm::Device(_) => None,
        }
    }
}

pub fn app(group: u8, class: Class) -> App {
    App::new(Realm::Group([group; 32]), Id::new("notes").unwrap(), class)
}
pub fn part(group: u8, application: &App) -> Identity {
    Identity::new(Thing::Part {
        group: [group; 32],
        application: application.identity(),
    })
}
pub fn shared(owner: Principal) -> Identity {
    Identity::new(Thing::Shared { owner })
}
/// The resource `operation` acts on, for `application` in `group`.
pub fn target(group: u8, application: &App, operation: Op, owner: Principal) -> Identity {
    match operation {
        Op::Write => part(group, application),
        Op::Read => shared(owner),
    }
}
