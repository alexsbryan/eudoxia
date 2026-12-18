use eudoxia::*;
#[path = "historical/frame3.rs"]
mod historical;
use sha2::{Digest, Sha256};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
#[test]
fn every_current_context_uses_independent_streaming_effect_vectors() {
    let e = Exercise {
        request: Id::new("vector").unwrap(),
        actor: Principal::new([0; 32]).unwrap(),
        person: Principal::new([0; 32]).unwrap(),
        application: Application::new("app").unwrap(),
        operation: Operation::new("read").unwrap(),
        resource: Resource::new("box/file").unwrap(),
    };
    for (body, expected) in [
        (
            b"".as_slice(),
            "91909bb5a6fe451813ce72b03e8babe5c5b515c63e89efe803220132943888c3",
        ),
        (
            b"{\"n\":1.00,\"s\":\"\\u0061\"}\n\xff".as_slice(),
            "efcf2a03fc50e57d98ef629f7cbe03f1924f45926955ff283baf400f673d3eed",
        ),
        (
            "\u{2603}".as_bytes(),
            "3641ba0e4ed151ee6b07e68be7ce2159f1d85ae56b3328679e5959c1c489a7e4",
        ),
    ] {
        assert_eq!(
            hex(&Effect::<()>::from_bytes(e.clone(), body.to_vec())
                .fingerprint()
                .0),
            expected
        );
    }
}
#[test]
fn independently_produced_frame3_effect_vectors() {
    let e = Exercise {
        request: Id::new("vector").unwrap(),
        actor: Principal::new([0; 32]).unwrap(),
        person: Principal::new([0; 32]).unwrap(),
        application: Application::new("app").unwrap(),
        operation: Operation::new("read").unwrap(),
        resource: Resource::new("box/file").unwrap(),
    };
    for (body, expected) in [
        (
            b"".as_slice(),
            "f01e4b6c8bd2563c52f856e963b45313aae538c59853103c362f208f826fb907",
        ),
        (
            b"{\"n\":1.00,\"s\":\"\\u0061\"}\n\xff".as_slice(),
            "200427a079ee32763815e8acbad75ca4dcc6e0811fa96eef4800b52e740231eb",
        ),
        (
            "\u{2603}".as_bytes(),
            "210d01fc2f981f0289f327a106cb5ae28ad2701bddf13e5a6de386002cd3c05a",
        ),
    ] {
        assert_eq!(
            {
                let domain = b"eudoxia/effect/v3";
                let mut h = Sha256::new();
                h.update(b"eudoxia/frame/3\0");
                h.update((domain.len() as u64).to_be_bytes());
                h.update(domain);
                h.update(historical::bytes(&(&e, body.to_vec())));
                hex(&h.finalize())
            },
            expected
        );
    }
}
fn zero() -> Principal {
    Principal::new([0; 32]).unwrap()
}
fn vector_basis(bounds: &[(&str, i64)]) -> String {
    let source = SourceRef {
        namespace: Id::new("vector").unwrap(),
        algorithm: Id::new("sha256").unwrap(),
        digest: vec![1; 32],
    };
    let scope = Scope {
        person: Some(zero()),
        application: None,
        coverage: Coverage::Exact(Resource::new("printer/1").unwrap()),
        operations: [Operation::new("print").unwrap()].into(),
        interval: Interval::new(0, 80).unwrap(),
        redelegations: 1,
        bounds: named(bounds),
    };
    let policy = Policy::standing(Owner::new("printer").unwrap(), source, scope, None);
    let profile = Id::new("vector").unwrap();
    let basis = Basis::single(profile, 30, policy, FactState::Established).unwrap();
    hex(&basis.fingerprint().0)
}
fn vector_request(amounts: &[(&str, i64)]) -> String {
    let ingress: Ingress = Ingress::profile(
        Actor::Key { key: zero() },
        Subject::Principal { principal: zero() },
        AuthorityUse::Personal,
        Operation::new("print").unwrap(),
        Resource::new("printer/1").unwrap(),
    );
    let effect = (ingress.measured(named(amounts)))
        .effect::<()>(Id::new("vector").unwrap(), vec![])
        .unwrap();
    hex(&effect.fingerprint().0)
}
/// Inserted in the order given; the map owns its order.
fn named(pairs: &[(&str, i64)]) -> Bounds {
    let mut map = Bounds::new();
    for (key, value) in pairs {
        map.insert(Id::new(*key).unwrap(), *value);
    }
    map
}
/// Empty ceilings write no field: this basis is the one pinned before scopes had them.
#[test]
fn a_basis_with_and_without_ceilings_matches_the_independent_producer() {
    assert_eq!(
        vector_basis(&[]),
        "cf23e7dfea104600464f2c6fe492e798dfe558c10746b0bcaa05c119e5c06d6e"
    );
    assert_eq!(
        vector_basis(&[("stage.x.um", -3)]),
        "8ff185e84ea0f4e967cc5d221314507c4ad286949e1f2504472631eea7a68cf9"
    );
    assert_eq!(
        vector_basis(&[("stage.x.um", i64::MIN)]),
        "ac6e359c8d69d2dcd65c38b82b830bf3c83fc169fc4b616dd15f68ee95b5e81e"
    );
    for two in [
        [("hotend.celsius", 260), ("bed.celsius", 90)],
        [("bed.celsius", 90), ("hotend.celsius", 260)],
    ] {
        assert_eq!(
            vector_basis(&two),
            "9f65de5dc0b61903415198543da5e7b405640fca01255607e568b1dccb710272"
        );
    }
}
/// Empty amounts write no field: this effect is the one pinned before requests had them.
#[test]
fn a_request_effect_with_and_without_amounts_matches_the_independent_producer() {
    let unmeasured = Ingress::<Unclassified>::profile(
        Actor::Key { key: zero() },
        Subject::Principal { principal: zero() },
        AuthorityUse::Personal,
        Operation::new("print").unwrap(),
        Resource::new("printer/1").unwrap(),
    )
    .effect::<()>(Id::new("vector").unwrap(), vec![])
    .unwrap();
    let empty = "2f230a9cdac1caf7301c9f2d8284baa6f93a3f853b0fd4acff671218b2e80120";
    assert_eq!(hex(&unmeasured.fingerprint().0), empty);
    assert_eq!(vector_request(&[]), empty);
    assert_eq!(
        vector_request(&[("stage.x.um", -3), ("stage.z.um", i64::MIN)]),
        "376031bb9b6139f9c155e3439cb1462800a4074e9ba1b1243bc91499a48e1740"
    );
    for two in [
        [("hotend.celsius", 250), ("bed.celsius", 60)],
        [("bed.celsius", 60), ("hotend.celsius", 250)],
    ] {
        assert_eq!(
            vector_request(&two),
            "db288cdc7cdb7ee13a8bc0ddbf917f3434164a42e176344775a642f560273762"
        );
    }
}
