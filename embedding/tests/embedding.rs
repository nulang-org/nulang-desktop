use nulang_desktop_embedding::EmbeddedSession;
use nulang_ui_protocol::{
    encode_host_message, ActionPlacement, ActionRequest, HostToRuntimeMessage, Revision,
    RuntimeToHostMessage, WireValue,
};

fn request(s: &EmbeddedSession) -> ActionRequest {
    ActionRequest {
        document_id: s.document().document_id.clone(),
        revision: s.document().revision,
        action_id: "compute".into(),
        placement: ActionPlacement::Server,
        correlation_id: "c".into(),
        idempotency_key: "k".into(),
        payload: WireValue::Null,
    }
}

fn send(s: &mut EmbeddedSession, r: ActionRequest) -> Result<RuntimeToHostMessage, String> {
    s.dispatch(&encode_host_message(&HostToRuntimeMessage::invoke_action(r)).unwrap())
}

#[test]
fn actual_compiler_and_vm_apply_authorized_patch() {
    let mut session = EmbeddedSession::new("local-a", true).unwrap();
    let mut replica = session.document().clone();
    let r = request(&session);
    let RuntimeToHostMessage::Patch { patch, .. } = send(&mut session, r.clone()).unwrap() else {
        panic!("expected patch")
    };
    replica.apply_patch(&patch).unwrap();
    assert_eq!(&replica, session.document());
    assert_eq!(replica.revision, Revision(2));
    let label = replica
        .nodes
        .iter()
        .find(|n| n.id.as_str() == "value")
        .unwrap();
    assert_eq!(label.properties.get("text"), Some(&WireValue::from("42")));
    assert!(send(&mut session, r).is_err());
}

#[test]
fn compiled_but_unregistered_function_is_not_authorized() {
    let mut s = EmbeddedSession::new("local-a", true).unwrap();
    let mut r = request(&s);
    r.action_id = "hidden".into();
    let before = s.document().clone();
    assert!(send(&mut s, r).is_err());
    assert_eq!(&before, s.document());
    let r = request(&s);
    assert!(send(&mut s, r).is_ok());
}

#[test]
fn missing_grant_denies_compiled_action() {
    let mut s = EmbeddedSession::new("local-a", false).unwrap();
    let r = request(&s);
    let before = s.document().clone();
    assert!(send(&mut s, r).is_err());
    assert_eq!(&before, s.document());
}

#[test]
fn foreign_document_wrong_revision_client_placement_and_payload_denied() {
    let mut s = EmbeddedSession::new("local-a", true).unwrap();
    let before = s.document().clone();
    let mut r = request(&s);
    r.document_id = "local-b".into();
    assert!(send(&mut s, r).is_err());
    let mut r = request(&s);
    r.revision = Revision(0);
    assert!(send(&mut s, r).is_err());
    let mut r = request(&s);
    r.placement = ActionPlacement::Client;
    assert!(send(&mut s, r).is_err());
    let mut r = request(&s);
    r.payload = WireValue::from("untrusted");
    assert!(send(&mut s, r).is_err());
    assert_eq!(&before, s.document());
}
