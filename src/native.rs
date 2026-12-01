//! The native vocabulary: today's classes, realms, operations and resources,
//! behind the kernel's [`Vocabulary`] boundary.
use crate::vocabulary::{Binding, Closed, Encoder, ResourceOwner, Shape, Vocabulary};
use crate::{ApplicationAuthority, AuthorityId, Id, Principal, ResourceIdentity};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Native {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "id",
    rename_all = "kebab-case",
    deny_unknown_fields
)]
pub enum AuthorityRealm {
    Group(#[serde(serialize_with = "crate::encoding::raw")] [u8; 32]),
    Computer(Principal),
}
impl Closed for AuthorityRealm {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ApplicationClass {
    Record,
    Connector,
}
impl Closed for ApplicationClass {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ResourceKind {
    RecordPart,
    Lend,
    AppEndpoint,
    NativeBroker,
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ResourceDefinition {
    RecordPart {
        #[serde(serialize_with = "crate::encoding::raw")]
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
        realm: AuthorityRealm,
        name: Id,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NativeOperation {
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
impl Closed for NativeOperation {}
impl NativeOperation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ReadRecord => "native/read-record",
            Self::AppendRecord => "native/append-record",
            Self::CorrectRecord => "native/correct-record",
            Self::ReadExternal => "native/read-external",
            Self::SendExternal => "native/send-external",
            Self::UseOwnEndpoint => "native/use-own-endpoint",
            Self::ReadBrokerStatus => "native/read-broker-status",
            Self::ReadPublicOutput => "native/read-public-output",
            Self::UseLend => "native/use-lend",
        }
    }
    fn target_kind(self) -> ResourceKind {
        match self {
            Self::ReadRecord | Self::AppendRecord | Self::CorrectRecord => ResourceKind::RecordPart,
            Self::ReadExternal | Self::SendExternal | Self::ReadPublicOutput | Self::UseLend => {
                ResourceKind::Lend
            }
            Self::UseOwnEndpoint => ResourceKind::AppEndpoint,
            Self::ReadBrokerStatus => ResourceKind::NativeBroker,
        }
    }
}

impl Vocabulary for Native {
    const NAME: &'static str = "native";
    const APPLICATION_DOMAIN: &'static [u8] = b"eudoxia/application-identity/v1\0";
    const RESOURCE_DOMAIN: &'static [u8] = b"eudoxia/resource-identity/v1\0";
    type Class = ApplicationClass;
    type Realm = AuthorityRealm;
    type Operation = NativeOperation;
    type Resource = ResourceDefinition;
    fn class_tag(class: ApplicationClass) -> u8 {
        match class {
            ApplicationClass::Record => 0,
            ApplicationClass::Connector => 1,
        }
    }
    fn encode_realm(realm: &AuthorityRealm, into: &mut Encoder) {
        match realm {
            AuthorityRealm::Group(id) => {
                into.byte(0);
                into.bytes32(id);
            }
            AuthorityRealm::Computer(key) => {
                into.byte(1);
                into.bytes32(key.bytes());
            }
        }
    }
    fn encode_resource(resource: &ResourceDefinition, into: &mut Encoder) {
        match resource {
            ResourceDefinition::RecordPart { group, application } => {
                into.byte(0);
                into.bytes32(group);
                into.bytes32(application.bytes());
            }
            ResourceDefinition::Lend { owner, name } => {
                into.byte(1);
                into.bytes32(owner.bytes());
                into.name(name);
            }
            ResourceDefinition::AppEndpoint { application } => {
                into.byte(2);
                into.bytes32(application.bytes());
            }
            ResourceDefinition::NativeBroker { realm, name } => {
                into.byte(3);
                Self::encode_realm(realm, into);
                into.name(name);
            }
        }
    }
    fn allows(class: ApplicationClass, operation: NativeOperation) -> bool {
        use NativeOperation::*;
        match (class, operation) {
            (ApplicationClass::Record, ReadExternal | SendExternal) => false,
            (ApplicationClass::Connector, AppendRecord | CorrectRecord) => false,
            (
                ApplicationClass::Record,
                ReadRecord | AppendRecord | CorrectRecord | UseOwnEndpoint | ReadBrokerStatus
                | ReadPublicOutput | UseLend,
            ) => true,
            (
                ApplicationClass::Connector,
                ReadRecord | ReadExternal | SendExternal | UseOwnEndpoint | ReadBrokerStatus
                | ReadPublicOutput | UseLend,
            ) => true,
        }
    }
    fn targets(operation: NativeOperation, resource: &ResourceDefinition) -> bool {
        kind(resource) == operation.target_kind()
    }
    fn binding(resource: &ResourceDefinition) -> Binding<AuthorityRealm> {
        match *resource {
            ResourceDefinition::RecordPart { group, application } => Binding {
                application: Some(application),
                realm: Some(AuthorityRealm::Group(group)),
            },
            ResourceDefinition::AppEndpoint { application } => Binding {
                application: Some(application),
                realm: None,
            },
            // A broker's realm names it; it binds no subject to that realm.
            ResourceDefinition::Lend { .. } | ResourceDefinition::NativeBroker { .. } => Binding {
                application: None,
                realm: None,
            },
        }
    }
    fn owner(resource: &ResourceDefinition) -> ResourceOwner {
        match *resource {
            ResourceDefinition::RecordPart { group, .. } => {
                ResourceOwner::Realm(AuthorityId::from_bytes(group))
            }
            ResourceDefinition::Lend { owner, .. } => ResourceOwner::Key(owner),
            ResourceDefinition::AppEndpoint { .. } | ResourceDefinition::NativeBroker { .. } => {
                ResourceOwner::Itself
            }
        }
    }
    fn shape(operation: NativeOperation) -> Shape {
        use NativeOperation::*;
        match operation {
            ReadRecord | AppendRecord | CorrectRecord => Shape::Member,
            UseOwnEndpoint | ReadBrokerStatus => Shape::Person,
            ReadExternal | SendExternal => Shape::Reach,
            UseLend => Shape::Visit,
            ReadPublicOutput => Shape::Public,
        }
    }
    fn group(realm: &AuthorityRealm) -> Option<AuthorityId> {
        match *realm {
            AuthorityRealm::Group(id) => Some(AuthorityId::from_bytes(id)),
            AuthorityRealm::Computer(_) => None,
        }
    }
}

fn kind(resource: &ResourceDefinition) -> ResourceKind {
    match resource {
        ResourceDefinition::RecordPart { .. } => ResourceKind::RecordPart,
        ResourceDefinition::Lend { .. } => ResourceKind::Lend,
        ResourceDefinition::AppEndpoint { .. } => ResourceKind::AppEndpoint,
        ResourceDefinition::NativeBroker { .. } => ResourceKind::NativeBroker,
    }
}

impl ApplicationAuthority<Native> {
    pub fn new(realm: AuthorityRealm, name: Id, class: ApplicationClass) -> Self {
        Self::define(realm, name, class)
    }
}
impl ResourceIdentity<Native> {
    pub fn record_part(group: [u8; 32], application: &ApplicationAuthority<Native>) -> Self {
        Self::define(ResourceDefinition::RecordPart {
            group,
            application: application.identity(),
        })
    }
    pub fn lend(owner: Principal, name: Id) -> Self {
        Self::define(ResourceDefinition::Lend { owner, name })
    }
    pub fn app_endpoint(application: &ApplicationAuthority<Native>) -> Self {
        Self::define(ResourceDefinition::AppEndpoint {
            application: application.identity(),
        })
    }
    pub fn native_broker(realm: AuthorityRealm, name: Id) -> Self {
        Self::define(ResourceDefinition::NativeBroker { realm, name })
    }
    pub fn kind(&self) -> ResourceKind {
        kind(self.definition())
    }
}
