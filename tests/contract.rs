use nulang_desktop_proof::{Session, MAX_REQUEST};
use nulang_ui_protocol::{
    encode_host_message, ActionPlacement, ActionRequest, HostToRuntimeMessage, Revision,
    RuntimeToHostMessage, WireValue,
};
use std::cell::Cell;

fn request(session: &Session) -> ActionRequest {
    ActionRequest {
        document_id: session.document().document_id.clone(),
        revision: Revision(1),
        action_id: "compute".into(),
        placement: ActionPlacement::Server,
        correlation_id: "corr-1".into(),
        idempotency_key: "once-1".into(),
        payload: WireValue::Null,
    }
}
fn wire(r: ActionRequest) -> String {
    encode_host_message(&HostToRuntimeMessage::invoke_action(r)).unwrap()
}
fn deny(s: &mut Session, input: &str) {
    let before = s.document().clone();
    let invoked = Cell::new(false);
    assert!(s
        .dispatch(input, || {
            invoked.set(true);
            Ok(42)
        })
        .is_err());
    assert!(!invoked.get());
    assert_eq!(&before, s.document());
}
#[test]
fn canonical_snapshot_then_atomic_patch() {
    let mut s = Session::new("session-a", true).unwrap();
    let snapshot = s.snapshot();
    snapshot.validate().unwrap();
    let before = s.document().clone();
    let input = wire(request(&s));
    let patch = s.dispatch(&input, || Ok(42)).unwrap();
    patch.validate().unwrap();
    let RuntimeToHostMessage::Patch { patch, .. } = patch else {
        panic!("expected patch")
    };
    let mut replica = before;
    replica.apply_patch(&patch).unwrap();
    assert_eq!(&replica, s.document());
    assert_eq!(replica.revision, Revision(2));
    let label = replica
        .nodes
        .iter()
        .find(|n| n.id.as_str() == "value")
        .unwrap();
    assert_eq!(label.properties.get("text"), Some(&WireValue::from("42")));
    deny(&mut s, &input);
}
#[test]
fn no_capability_no_execution() {
    let mut s = Session::new("session-a", false).unwrap();
    let input = wire(request(&s));
    deny(&mut s, &input);
}
#[test]
fn foreign_document_stale_revision_unknown_action_and_wrong_placement_denied() {
    let mut s = Session::new("session-a", true).unwrap();
    let mut r = request(&s);
    r.document_id = "session-b".into();
    deny(&mut s, &wire(r));
    let mut r = request(&s);
    r.revision = Revision(0);
    deny(&mut s, &wire(r));
    let mut r = request(&s);
    r.action_id = "filesystem".into();
    deny(&mut s, &wire(r));
    let mut r = request(&s);
    r.placement = ActionPlacement::Client;
    deny(&mut s, &wire(r));
}
#[test]
fn arbitrary_payload_and_bad_identifiers_denied() {
    let mut s = Session::new("session-a", true).unwrap();
    let mut r = request(&s);
    r.payload = WireValue::from("evil");
    deny(&mut s, &wire(r));
    let mut r = request(&s);
    r.correlation_id = "x\ny".into();
    deny(&mut s, &wire(r));
    let mut r = request(&s);
    r.idempotency_key = "a".repeat(65).into();
    deny(&mut s, &wire(r));
}
#[test]
fn rejects_malformed_oversized_unknown_and_duplicate_fields() {
    let mut s = Session::new("session-a", true).unwrap();
    deny(&mut s, "{");
    deny(&mut s, &" ".repeat(MAX_REQUEST + 1));
    let input = wire(request(&s));
    let extra = input.replacen('{', "{\"unexpected\":true,", 1);
    deny(&mut s, &extra);
    let duplicate = input.replacen('{', "{\"protocol\":\"nulang-ui-msg/1\",", 1);
    deny(&mut s, &duplicate);
    deny(
        &mut s,
        &input.replace("nulang-ui-msg/1", "nulang-ui-msg/99"),
    );
}
#[test]
fn runtime_failure_does_not_commit_revision() {
    let mut s = Session::new("session-a", true).unwrap();
    let before = s.document().clone();
    let input = wire(request(&s));
    assert!(s
        .dispatch(&input, || Err("runtime failed".to_owned()))
        .is_err());
    assert_eq!(&before, s.document());
    deny(&mut s, &input); // ambiguous runtime failure consumes the one-shot grant
}

#[test]
fn validated_action_is_passed_to_compiler_binding_only_after_authority_check() {
    let mut s = Session::new("session-a", true).unwrap();
    let valid = request(&s);
    let mut invalid = valid.clone();
    invalid.action_id = "hidden".into();
    assert!(s
        .dispatch_bound(&wire(invalid), |_| panic!(
            "unregistered action reached compiler"
        ))
        .is_err());
    let expected = HostToRuntimeMessage::invoke_action(valid.clone());
    let patch = s
        .dispatch_bound(&wire(valid), |message| {
            assert_eq!(message, &expected);
            Ok(42)
        })
        .unwrap();
    patch.validate().unwrap();
}

#[test]
fn stdio_session_rejects_trailing_frame_without_execution() {
    let s = Session::new("session-a", true).unwrap();
    let input = format!("{}\n{{}}\n", wire(request(&s)));
    let mut out = Vec::new();
    assert!(
        nulang_desktop_proof::serve(s, input.as_bytes(), &mut out, |_| {
            panic!("trailing frame reached compiler")
        })
        .is_err()
    );
    assert_eq!(out.iter().filter(|&&b| b == b'\n').count(), 1);
}
