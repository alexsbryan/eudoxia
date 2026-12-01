// SPDX-License-Identifier: AGPL-3.0-or-later
//! This profile's closed vocabulary, behind the kernel's
//! [`eudoxia::Vocabulary`] boundary: the classes of app (one writes the
//! group's record, one reads what others lend), their realms, operations and
//! resources. The kernel hashes these definitions, binds them, and checks a
//! class before any owner's approval counts; this file only names them and
//! decides, in compiled `match`es, which class may do what.
use eudoxia::{
    ApplicationAuthority, AuthorityId, Binding, Closed, Encoder, Id, Principal, ResourceIdentity,
    ResourceOwner, Shape, Vocabulary,
};
use serde::{Deserialize, Serialize, Serializer};

/// The vocabulary. It has no values: every item is a type or a pure function.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Native {}

/// An app's authority in this vocabulary.
pub type App = ApplicationAuthority<Native>;
/// A resource's identity in this vocabulary.
pub type Identity = ResourceIdentity<Native>;

/// The 32 bytes as one byte string, as the kernel writes its own.
fn raw<S: Serializer>(value: &[u8], serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_bytes(value)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "id",
    rename_all = "kebab-case",
    deny_unknown_fields
)]
pub enum Realm {
    Group(#[serde(serialize_with = "raw")] [u8; 32]),
    Computer(Principal),
}
impl Closed for Realm {}

/// An app's class: whether it writes the record, or reads what others lend.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Class {
    Record,
    Connector,
}
impl Closed for Class {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Family {
    RecordPart,
    Lend,
    AppEndpoint,
    NativeBroker,
}
/// A resource's immutable definition.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Resource {
    RecordPart {
        #[serde(serialize_with = "raw")]
        group: [u8; 32],
        application: AuthorityId,
    },
    Lend {
        owner: Principal,
        name: Id,
    },
    AppEndpoint {
        application: AuthorityId,
    },
    NativeBroker {
        realm: Realm,
        name: Id,
    },
}
impl Resource {
    fn family(&self) -> Family {
        match self {
            Self::RecordPart { .. } => Family::RecordPart,
            Self::Lend { .. } => Family::Lend,
            Self::AppEndpoint { .. } => Family::AppEndpoint,
            Self::NativeBroker { .. } => Family::NativeBroker,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Operation {
    ReadRecord,
    AppendRecord,
    CorrectRecord,
    ReadExternal,
    SendExternal,
    UseOwnEndpoint,
    ReadBrokerStatus,
    ReadPublicOutput,
    UseLend,
}
impl Closed for Operation {}
impl Operation {
    fn family(self) -> Family {
        match self {
            Self::ReadRecord | Self::AppendRecord | Self::CorrectRecord => Family::RecordPart,
            Self::ReadExternal | Self::SendExternal | Self::ReadPublicOutput | Self::UseLend => {
                Family::Lend
            }
            Self::UseOwnEndpoint => Family::AppEndpoint,
            Self::ReadBrokerStatus => Family::NativeBroker,
        }
    }
}

impl Vocabulary for Native {
    const NAME: &'static str = "native";
    const APPLICATION_DOMAIN: &'static [u8] = b"eudoxia/application-identity/v1\0";
    const RESOURCE_DOMAIN: &'static [u8] = b"eudoxia/resource-identity/v1\0";
    type Class = Class;
    type Realm = Realm;
    type Operation = Operation;
    type Resource = Resource;
    fn class_tag(class: Class) -> u8 {
        match class {
            Class::Record => 0,
            Class::Connector => 1,
        }
    }
    fn encode_realm(realm: &Realm, into: &mut Encoder) {
        match realm {
            Realm::Group(id) => {
                into.byte(0);
                into.bytes32(id);
            }
            Realm::Computer(key) => {
                into.byte(1);
                into.bytes32(key.bytes());
            }
        }
    }
    fn encode_resource(resource: &Resource, into: &mut Encoder) {
        match resource {
            Resource::RecordPart { group, application } => {
                into.byte(0);
                into.bytes32(group);
                into.bytes32(application.bytes());
            }
            Resource::Lend { owner, name } => {
                into.byte(1);
                into.bytes32(owner.bytes());
                into.name(name);
            }
            Resource::AppEndpoint { application } => {
                into.byte(2);
                into.bytes32(application.bytes());
            }
            Resource::NativeBroker { realm, name } => {
                into.byte(3);
                Self::encode_realm(realm, into);
                into.name(name);
            }
        }
    }
    /// A reader never writes the group's record; a writer never reads or
    /// sends what others lend.
    fn allows(class: Class, operation: Operation) -> bool {
        use Operation::*;
        match (class, operation) {
            (Class::Record, ReadExternal | SendExternal) => false,
            (Class::Connector, AppendRecord | CorrectRecord) => false,
            (
                Class::Record,
                ReadRecord | AppendRecord | CorrectRecord | UseOwnEndpoint | ReadBrokerStatus
                | ReadPublicOutput | UseLend,
            ) => true,
            (
                Class::Connector,
                ReadRecord | ReadExternal | SendExternal | UseOwnEndpoint | ReadBrokerStatus
                | ReadPublicOutput | UseLend,
            ) => true,
        }
    }
    fn targets(operation: Operation, resource: &Resource) -> bool {
        resource.family() == operation.family()
    }
    fn binding(resource: &Resource) -> Binding<Realm> {
        match *resource {
            Resource::RecordPart { group, application } => Binding {
                application: Some(application),
                realm: Some(Realm::Group(group)),
            },
            Resource::AppEndpoint { application } => Binding {
                application: Some(application),
                realm: None,
            },
            // A broker's realm names it; it binds no subject to that realm.
            Resource::Lend { .. } | Resource::NativeBroker { .. } => Binding {
                application: None,
                realm: None,
            },
        }
    }
    fn owner(resource: &Resource) -> ResourceOwner {
        match *resource {
            Resource::RecordPart { group, .. } => {
                ResourceOwner::Realm(AuthorityId::from_bytes(group))
            }
            Resource::Lend { owner, .. } => ResourceOwner::Key(owner),
            Resource::AppEndpoint { .. } | Resource::NativeBroker { .. } => ResourceOwner::Itself,
        }
    }
    fn shape(operation: Operation) -> Shape {
        use Operation::*;
        match operation {
            ReadRecord | AppendRecord | CorrectRecord => Shape::Member,
            UseOwnEndpoint | ReadBrokerStatus => Shape::Person,
            ReadExternal | SendExternal => Shape::Reach,
            UseLend => Shape::Visit,
            ReadPublicOutput => Shape::Public,
        }
    }
    fn group(realm: &Realm) -> Option<AuthorityId> {
        match *realm {
            Realm::Group(id) => Some(AuthorityId::from_bytes(id)),
            Realm::Computer(_) => None,
        }
    }
}

/// The part of `group`'s record that is `application`'s own.
pub fn record_part(group: [u8; 32], application: &App) -> Identity {
    Identity::new(Resource::RecordPart {
        group,
        application: application.identity(),
    })
}
pub fn lend(owner: Principal, name: Id) -> Identity {
    Identity::new(Resource::Lend { owner, name })
}
pub fn app_endpoint(application: &App) -> Identity {
    Identity::new(Resource::AppEndpoint {
        application: application.identity(),
    })
}
pub fn native_broker(realm: Realm, name: Id) -> Identity {
    Identity::new(Resource::NativeBroker { realm, name })
}
