// SPDX-License-Identifier: AGPL-3.0-or-later
//! This profile's closed vocabulary, behind the kernel's
//! [`eudoxia::Vocabulary`] boundary: the classes of app (one writes the
//! group's record, one reads what others lend), the group realm, and the two
//! writes an app makes in its own part of the record. The kernel hashes these definitions, binds them, and checks a
//! class before any owner's approval counts; this file only names them and
//! decides, in compiled `match`es, which class may do what.
use eudoxia::{
    ApplicationAuthority, AuthorityId, Binding, Closed, Encoder, ResourceIdentity, ResourceOwner,
    Vocabulary,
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

/// The realm an app is of: a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "id",
    rename_all = "kebab-case",
    deny_unknown_fields
)]
pub enum Realm {
    Group(#[serde(serialize_with = "raw")] [u8; 32]),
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

/// A resource's immutable definition: an app's own part of a group's record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Resource {
    RecordPart {
        #[serde(serialize_with = "raw")]
        group: [u8; 32],
        application: AuthorityId,
    },
}

/// What an app does in its part of the record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Operation {
    AppendRecord,
    CorrectRecord,
}
impl Closed for Operation {}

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
        }
    }
    fn encode_resource(resource: &Resource, into: &mut Encoder) {
        match resource {
            Resource::RecordPart { group, application } => {
                into.byte(0);
                into.bytes32(group);
                into.bytes32(application.bytes());
            }
        }
    }
    /// A reader never writes the group's record.
    fn allows(class: Class, operation: Operation) -> bool {
        use Operation::*;
        match (class, operation) {
            (Class::Record, AppendRecord | CorrectRecord) => true,
            (Class::Connector, AppendRecord | CorrectRecord) => false,
        }
    }
    fn targets(operation: Operation, resource: &Resource) -> bool {
        match (operation, resource) {
            (Operation::AppendRecord | Operation::CorrectRecord, Resource::RecordPart { .. }) => {
                true
            }
        }
    }
    fn binding(resource: &Resource) -> Binding<Realm> {
        match *resource {
            Resource::RecordPart { group, application } => Binding {
                application: Some(application),
                realm: Some(Realm::Group(group)),
            },
        }
    }
    fn owner(resource: &Resource) -> ResourceOwner {
        match *resource {
            Resource::RecordPart { group, .. } => {
                ResourceOwner::Realm(AuthorityId::from_bytes(group))
            }
        }
    }
    fn group(realm: &Realm) -> Option<AuthorityId> {
        match *realm {
            Realm::Group(id) => Some(AuthorityId::from_bytes(id)),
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
