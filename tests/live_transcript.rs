//! Replay actual compiler-produced donor transcripts; never infer unknown semantics.
use nulang_desktop_proof::DesktopReplica;
use nulang_ui_protocol::{Revision, WireValue};

fn fixture() -> serde_json::Value {
    serde_json::from_str(include_str!("fixtures/core-live-session.json")).unwrap()
}

#[test]
fn compiler_generated_keyed_transcript_replays_without_host_constructed_document() {
    let fixture = fixture();
    let snapshot = fixture["keyed"][0].to_string();
    let patch = fixture["keyed"][1].to_string();
    let mut replica = DesktopReplica::open(&snapshot).unwrap();
    replica.apply(&patch).unwrap();
    let doc = replica.document();
    assert_eq!(doc.revision, Revision(2));
    let root = doc.nodes.iter().find(|n| n.id.as_str() == "root").unwrap();
    assert_eq!(
        root.children.iter().map(|n| n.as_str()).collect::<Vec<_>>(),
        ["root/k62", "root/k61", "root/k63"]
    );
    let node = doc
        .nodes
        .iter()
        .find(|n| n.id.as_str() == "root/k63")
        .unwrap();
    assert_eq!(node.properties.get("text"), Some(&WireValue::from("c")));
    let before = doc.clone();
    assert!(replica.apply(&patch).is_err());
    assert_eq!(replica.document(), &before);
}

#[test]
fn unsupported_form_acknowledgement_cannot_be_silently_discarded() {
    let fixture = fixture();
    let mut replica = DesktopReplica::open(&fixture["form"][0].to_string()).unwrap();
    let before = replica.document().clone();
    assert!(replica.apply(&fixture["form"][1].to_string()).is_err());
    assert_eq!(replica.document(), &before);
}
