//! Sealed request meanings; authentication is supplied independently by the owner.
use crate::identity::classified;
use crate::vocabulary::{ResourceOwner, Unclassified, Vocabulary};
use crate::*;
use alloc::{
    collections::{BTreeMap, BTreeSet},
    format,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

mod sealed {
    pub trait Sealed {}
}

/// A closed kernel context, not an extension point for permission callbacks.
pub trait AuthorityContext:
    sealed::Sealed + Clone + core::fmt::Debug + Eq + Serialize + DeserializeOwned
{
    type Actor: Copy + Eq;
    type Ingress;
    fn actor(&self) -> Self::Actor;
    fn key(&self) -> Option<Principal>;
    fn credential(&self) -> Actor;
    fn person(&self) -> Option<Principal>;
    fn application(&self) -> Option<&Application>;
    fn operation(&self) -> &Operation;
    fn resource(&self) -> &Resource;
    /// What the effect commands, per named quantity, as the resource measured it.
    fn amounts(&self) -> &BTreeMap<Id, i64>;
    fn check(&self) -> Result<(), ContextFailure>;
    fn matches_ingress(&self, ingress: &Self::Ingress) -> Result<(), IngressMismatch>;
    fn required_owners(&self) -> Option<BTreeSet<Owner>>;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IngressMismatch {
    Actor,
    Action,
    Context,
}
#[derive(Clone)]
pub struct KeyIngress {
    pub actor: Principal,
    pub operation: Operation,
}
impl sealed::Sealed for Exercise {}
impl AuthorityContext for Exercise {
    type Actor = Principal;
    type Ingress = KeyIngress;
    fn actor(&self) -> Principal {
        self.actor
    }
    fn key(&self) -> Option<Principal> {
        Some(self.actor)
    }
    fn credential(&self) -> Actor {
        Actor::Key { key: self.actor }
    }
    fn person(&self) -> Option<Principal> {
        Some(self.person)
    }
    fn application(&self) -> Option<&Application> {
        Some(&self.application)
    }
    fn operation(&self) -> &Operation {
        &self.operation
    }
    fn resource(&self) -> &Resource {
        &self.resource
    }
    /// A key-only descriptor states none, so a scope with ceilings never permits it.
    fn amounts(&self) -> &BTreeMap<Id, i64> {
        static NONE: BTreeMap<Id, i64> = BTreeMap::new();
        &NONE
    }
    fn check(&self) -> Result<(), ContextFailure> {
        crate::identity::check_context(self)
    }
    fn matches_ingress(&self, i: &KeyIngress) -> Result<(), IngressMismatch> {
        if self.actor != i.actor {
            Err(IngressMismatch::Actor)
        } else if self.operation != i.operation {
            Err(IngressMismatch::Action)
        } else {
            Ok(())
        }
    }
    fn required_owners(&self) -> Option<BTreeSet<Owner>> {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Actor {
    Key { key: Principal },
    Session { issuer: Principal, id: AuthorityId },
    Bearer { issuer: Principal, id: AuthorityId },
    Anonymous,
}
impl Actor {
    pub fn key(self) -> Option<Principal> {
        match self {
            Self::Key { key } => Some(key),
            _ => None,
        }
    }
}
impl From<Principal> for Actor {
    fn from(key: Principal) -> Self {
        Self::Key { key }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Subject {
    None,
    /// Personal authority under this key, before any group's identity lookup.
    /// Profile-owned operations only; never classified group/resource authority.
    Principal {
        principal: Principal,
    },
    Person {
        group: AuthorityId,
        person: Principal,
    },
}
impl Subject {
    pub fn group(self) -> Option<AuthorityId> {
        match self {
            Self::Person { group, .. } => Some(group),
            Self::None | Self::Principal { .. } => None,
        }
    }
    pub fn person(self) -> Option<Principal> {
        match self {
            Self::Person { person, .. } => Some(person),
            Self::Principal { principal } => Some(principal),
            _ => None,
        }
    }
    fn owner(self) -> Option<Owner> {
        match self {
            Self::Person { group, person } => Some(owner(format!(
                "person:{}:{}",
                group.hex(),
                AuthorityId::from_bytes(*person.bytes()).hex()
            ))),
            Self::Principal { principal } => Some(owner(format!(
                "principal:{}",
                AuthorityId::from_bytes(*principal.bytes()).hex()
            ))),
            Self::None => None,
        }
    }
}
/// How a subject acts: personally, through an application, or publicly. A
/// typed request names its application's authority (`A` =
/// [`ApplicationAuthority`]); everything compared holds it erased.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "application",
    rename_all = "kebab-case",
    deny_unknown_fields
)]
pub enum AuthorityUse<A = Application> {
    Personal,
    Application(A),
    Public,
}
impl<A> AuthorityUse<A> {
    fn application(&self) -> Option<&A> {
        match self {
            Self::Application(a) => Some(a),
            Self::Personal | Self::Public => None,
        }
    }
    fn map<'a, B>(&'a self, f: impl FnOnce(&'a A) -> B) -> AuthorityUse<B> {
        match self {
            Self::Personal => AuthorityUse::Personal,
            Self::Application(a) => AuthorityUse::Application(f(a)),
            Self::Public => AuthorityUse::Public,
        }
    }
}

/// A classified request's typed meaning, in its vocabulary.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Typed<V: Vocabulary> {
    authority: AuthorityUse<ApplicationAuthority<V>>,
    operation: V::Operation,
    resource: ResourceIdentity<V>,
}

/// What a request and its ingress both say: compared erased, decided typed.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Meaning<V: Vocabulary> {
    actor: Actor,
    subject: Subject,
    authority: AuthorityUse,
    operation: Operation,
    resource: Resource,
    typed: Option<Typed<V>>,
    amounts: BTreeMap<Id, i64>,
}
impl<V: Vocabulary> Meaning<V> {
    fn profile(
        actor: Actor,
        subject: Subject,
        authority: AuthorityUse,
        operation: Operation,
        resource: Resource,
    ) -> Self {
        Self {
            actor,
            subject,
            authority,
            operation,
            resource,
            typed: None,
            amounts: BTreeMap::new(),
        }
    }
    fn classified(
        actor: Actor,
        subject: Subject,
        authority: AuthorityUse<ApplicationAuthority<V>>,
        operation: V::Operation,
        resource: ResourceIdentity<V>,
    ) -> Self {
        Self {
            actor,
            subject,
            authority: authority.map(Application::classified),
            operation: Operation::classified::<V>(operation),
            resource: Resource::identified(&resource),
            typed: Some(Typed {
                authority,
                operation,
                resource,
            }),
            amounts: BTreeMap::new(),
        }
    }
    fn validate(&self) -> Result<(), Invalid> {
        let Some(typed) = &self.typed else {
            // Profile meaning cannot carry an erased classified value: only its
            // vocabulary's typed request decides one.
            if self.operation.is_classified() || self.resource.is_classified() {
                return Err(Invalid::Context);
            }
            return match (&self.authority, self.subject, self.actor) {
                (
                    AuthorityUse::Personal,
                    Subject::Person { .. } | Subject::Principal { .. },
                    Actor::Key { .. } | Actor::Session { .. },
                ) => Ok(()),
                (AuthorityUse::Public, Subject::None, _) => Ok(()),
                _ => Err(Invalid::Context),
            };
        };
        member(
            self.actor,
            self.subject,
            &self.authority,
            typed.authority.application(),
            typed.operation,
            &typed.resource,
        )
    }
}

#[derive(Serialize)]
struct RequestOut<'a, A, O, R> {
    version: u8,
    request: &'a Id,
    actor: &'a Actor,
    subject: &'a Subject,
    authority: AuthorityUse<A>,
    operation: O,
    resource: R,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    amounts: &'a BTreeMap<Id, i64>,
}
/// A typed operation on the wire: `{"<vocabulary>": "<operation>"}`.
struct OperationOut<V: Vocabulary>(V::Operation);
impl<V: Vocabulary> Serialize for OperationOut<V> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = s.serialize_map(Some(1))?;
        map.serialize_entry(V::NAME, &self.0)?;
        map.end()
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, bound = "")]
struct RequestIn<V: Vocabulary> {
    version: u8,
    request: Id,
    actor: Actor,
    subject: Subject,
    authority: AuthorityUse<Named<ApplicationAuthority<V>>>,
    operation: Named<BTreeMap<alloc::string::String, V::Operation>>,
    resource: Named<ResourceIdentity<V>>,
    #[serde(default)]
    amounts: BTreeMap<Id, i64>,
}
/// A legacy name, or its typed value.
#[derive(Deserialize)]
#[serde(untagged, bound = "T: Deserialize<'de>")]
enum Named<T> {
    Legacy(Id),
    Typed(T),
}

/// A request's untrusted claim: actor, subject, authority use, operation and
/// resource. A classified one is typed in its vocabulary `V`; a profile's own
/// carries `Unclassified`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request<V: Vocabulary = Unclassified> {
    request: Id,
    meaning: Meaning<V>,
}
impl<V: Vocabulary> Request<V> {
    /// A profile-owned operation/resource with an explicit personal or public
    /// ingress. The acquired resource supplies the fixed owner set in Basis.
    /// Classified apps require their vocabulary's operation, never this escape.
    pub fn profile(
        request: Id,
        actor: Actor,
        subject: Subject,
        authority: AuthorityUse,
        operation: Operation,
        resource: Resource,
    ) -> Result<Self, Invalid> {
        Self::checked(
            request,
            Meaning::profile(actor, subject, authority, operation, resource),
        )
    }
    pub fn new(
        request: Id,
        actor: Actor,
        subject: Subject,
        authority: AuthorityUse<ApplicationAuthority<V>>,
        operation: V::Operation,
        resource: ResourceIdentity<V>,
    ) -> Result<Self, Invalid> {
        Self::checked(
            request,
            Meaning::classified(actor, subject, authority, operation, resource),
        )
    }
    fn checked(request: Id, meaning: Meaning<V>) -> Result<Self, Invalid> {
        meaning.validate()?;
        Ok(Self { request, meaning })
    }
    pub fn request(&self) -> &Id {
        &self.request
    }
    pub fn subject(&self) -> Subject {
        self.meaning.subject
    }
    pub fn authority(&self) -> &AuthorityUse {
        &self.meaning.authority
    }
}
/// A classified request: a person of the resource's group, under a key or a
/// session (never anonymous, never a bearer credential), personally or through
/// an app its class allows, of that app's realm.
fn member<V: Vocabulary>(
    actor: Actor,
    subject: Subject,
    authority: &AuthorityUse,
    app: Option<&ApplicationAuthority<V>>,
    operation: V::Operation,
    resource: &ResourceIdentity<V>,
) -> Result<(), Invalid> {
    let definition = resource.definition();
    if !V::targets(operation, definition) {
        return Err(Invalid::Context);
    }
    let Subject::Person { group, .. } = subject else {
        return Err(Invalid::Context);
    };
    if matches!(actor, Actor::Anonymous | Actor::Bearer { .. }) {
        return Err(Invalid::Context);
    }
    let binding = V::binding(definition);
    if binding
        .realm
        .as_ref()
        .and_then(V::group)
        .is_some_and(|realm| realm != group)
    {
        return Err(Invalid::Context);
    }
    match (authority, app) {
        (AuthorityUse::Personal, _) => Ok(()),
        (AuthorityUse::Application(_), Some(app)) => {
            classified(app, operation, resource).map_err(|_| Invalid::Context)?;
            if V::group(&app.realm()).is_some_and(|realm| realm != group) {
                return Err(Invalid::Context);
            }
            Ok(())
        }
        _ => Err(Invalid::Context),
    }
}
impl<V: Vocabulary> Serialize for Request<V> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let m = &self.meaning;
        let (version, request, actor, subject) = (2, &self.request, &m.actor, &m.subject);
        let amounts = &m.amounts;
        match &m.typed {
            Some(t) => RequestOut {
                version,
                request,
                actor,
                subject,
                authority: t.authority.map(|a| a),
                operation: OperationOut::<V>(t.operation),
                resource: &t.resource,
                amounts,
            }
            .serialize(s),
            None => RequestOut {
                version,
                request,
                actor,
                subject,
                authority: m.authority.map(|a| a),
                operation: &m.operation,
                resource: &m.resource,
                amounts,
            }
            .serialize(s),
        }
    }
}
impl<'de, V: Vocabulary> Deserialize<'de> for Request<V> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let w = RequestIn::<V>::deserialize(d)?;
        Self::from_wire(w).map_err(serde::de::Error::custom)
    }
}
impl<V: Vocabulary> Request<V> {
    fn from_wire(w: RequestIn<V>) -> Result<Self, Invalid> {
        if w.version != 2 {
            return Err(Invalid::Version);
        }
        let mut meaning = match (w.operation, w.resource) {
            (Named::Legacy(operation), Named::Legacy(resource)) => {
                let authority = match w.authority {
                    AuthorityUse::Application(Named::Typed(_)) => return Err(Invalid::Context),
                    AuthorityUse::Application(Named::Legacy(app)) => {
                        AuthorityUse::Application(Application::new(app.as_str())?)
                    }
                    AuthorityUse::Personal => AuthorityUse::Personal,
                    AuthorityUse::Public => AuthorityUse::Public,
                };
                Meaning::profile(
                    w.actor,
                    w.subject,
                    authority,
                    Operation::new(operation.as_str())?,
                    Resource::new(resource.as_str())?,
                )
            }
            (Named::Typed(operation), Named::Typed(resource)) => {
                let mut one = operation.into_iter();
                let operation = match (one.next(), one.next()) {
                    (Some((name, operation)), None) if name == V::NAME => operation,
                    _ => return Err(Invalid::Context),
                };
                let authority = match w.authority {
                    AuthorityUse::Application(Named::Typed(app)) => AuthorityUse::Application(app),
                    AuthorityUse::Application(Named::Legacy(_)) => return Err(Invalid::Context),
                    AuthorityUse::Personal => AuthorityUse::Personal,
                    AuthorityUse::Public => AuthorityUse::Public,
                };
                Meaning::classified(w.actor, w.subject, authority, operation, resource)
            }
            _ => return Err(Invalid::Context),
        };
        meaning.amounts = w.amounts;
        Self::checked(w.request, meaning)
    }
}

/// Constructed by the resource after authentication/resolution, never decoded
/// from a client's descriptor. Comparing only stable person loses session scope.
#[derive(Clone)]
pub struct Ingress<V: Vocabulary = Unclassified> {
    meaning: Meaning<V>,
}
impl<V: Vocabulary> Ingress<V> {
    /// An owned effect described by this already acquired operation. It
    /// constructs data only; source derivation and preparation still follow.
    pub fn effect<A>(
        &self,
        request: Id,
        bytes: alloc::vec::Vec<u8>,
    ) -> Result<Effect<A, Request<V>>, Invalid> {
        self.measured_effect(request, bytes, BTreeMap::new())
    }
    /// The same, stating what `bytes` command per named quantity, as this
    /// resource measured them. Scope ceilings are judged against these amounts;
    /// that they are the ones the body commands is the resource's to prove.
    pub fn measured_effect<A>(
        &self,
        request: Id,
        bytes: alloc::vec::Vec<u8>,
        amounts: BTreeMap<Id, i64>,
    ) -> Result<Effect<A, Request<V>>, Invalid> {
        let mut meaning = self.meaning.clone();
        meaning.amounts = amounts;
        let value = Request::checked(request, meaning)?;
        Ok(Effect::from_bytes(value, bytes))
    }
    pub fn profile(
        actor: Actor,
        subject: Subject,
        authority: AuthorityUse,
        operation: Operation,
        resource: Resource,
    ) -> Self {
        Self {
            meaning: Meaning::profile(actor, subject, authority, operation, resource),
        }
    }
    pub fn new(
        actor: Actor,
        subject: Subject,
        authority: AuthorityUse<ApplicationAuthority<V>>,
        operation: V::Operation,
        resource: ResourceIdentity<V>,
    ) -> Self {
        Self {
            meaning: Meaning::classified(actor, subject, authority, operation, resource),
        }
    }
}
/// The owner the kernel names for a resource, from what its profile says owns it.
fn resource_owner<V: Vocabulary>(resource: &ResourceIdentity<V>) -> Owner {
    owner(match V::owner(resource.definition()) {
        ResourceOwner::Realm(group) => format!("group:{}", group.hex()),
        ResourceOwner::Itself => format!("resource:{}", resource.identity().hex()),
    })
}
fn owner(s: alloc::string::String) -> Owner {
    Owner::new(s).expect("bounded full classified identity")
}
/// The prefixes of the owner names `Subject::owner` and `required_owners` build.
const REQUIRED: [&str; 4] = ["person:", "principal:", "group:", "resource:"];
pub(crate) fn required_form(owner: &Owner) -> bool {
    REQUIRED.iter().any(|p| owner.as_str().starts_with(p))
}
impl<V: Vocabulary> sealed::Sealed for Request<V> {}
impl<V: Vocabulary> AuthorityContext for Request<V> {
    type Actor = Actor;
    type Ingress = Ingress<V>;
    fn actor(&self) -> Actor {
        self.meaning.actor
    }
    fn key(&self) -> Option<Principal> {
        self.meaning.actor.key()
    }
    fn credential(&self) -> Actor {
        self.meaning.actor
    }
    fn person(&self) -> Option<Principal> {
        self.meaning.subject.person()
    }
    fn application(&self) -> Option<&Application> {
        match &self.meaning.authority {
            AuthorityUse::Application(app) => Some(app),
            _ => None,
        }
    }
    fn operation(&self) -> &Operation {
        &self.meaning.operation
    }
    fn resource(&self) -> &Resource {
        &self.meaning.resource
    }
    fn amounts(&self) -> &BTreeMap<Id, i64> {
        &self.meaning.amounts
    }
    /// The class check, again where every owner's approval is derived.
    fn check(&self) -> Result<(), ContextFailure> {
        match &self.meaning.typed {
            Some(t) => match t.authority.application() {
                Some(app) => classified(app, t.operation, &t.resource),
                None => Ok(()),
            },
            None => Ok(()),
        }
    }
    fn matches_ingress(&self, i: &Ingress<V>) -> Result<(), IngressMismatch> {
        let (r, i) = (&self.meaning, &i.meaning);
        if r.actor != i.actor {
            return Err(IngressMismatch::Actor);
        }
        if r.operation != i.operation {
            return Err(IngressMismatch::Action);
        }
        if r.subject != i.subject || r.authority != i.authority || r.resource != i.resource {
            return Err(IngressMismatch::Context);
        }
        Ok(())
    }
    fn required_owners(&self) -> Option<BTreeSet<Owner>> {
        let typed = self.meaning.typed.as_ref()?;
        let mut required = BTreeSet::new();
        if let Some(subject) = self.meaning.subject.owner() {
            required.insert(subject);
        }
        required.insert(resource_owner(&typed.resource));
        Some(required)
    }
}
