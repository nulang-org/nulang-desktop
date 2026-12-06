//! Exact upstream golden ingress fixtures; no Desktop-owned wire semantics.
use nulang_ui_protocol::{decode_runtime_message, Revision, RuntimeToHostMessage};

macro_rules! fixture {
    ($name:literal) => {
        include_str!(concat!("fixtures/core-ui-v1/", $name, ".json"))
    };
}

#[test]
fn upstream_golden_snapshot_and_patch_replay_losslessly() {
    let RuntimeToHostMessage::Snapshot { mut document, .. } =
        decode_runtime_message(fixture!("snapshot_valid")).unwrap()
    else {
        panic!("snapshot")
    };
    assert_eq!(document.revision, Revision(u64::MAX - 2));
    let RuntimeToHostMessage::Patch { patch, .. } =
        decode_runtime_message(fixture!("patch_valid")).unwrap()
    else {
        panic!("patch")
    };
    document.apply_patch(&patch).unwrap();
    assert_eq!(document.revision, Revision(u64::MAX - 1));
    let before = document.clone();
    assert!(document.apply_patch(&patch).is_err());
    assert_eq!(document, before);
}

#[test]
fn upstream_golden_invalid_ingress_is_rejected_by_canonical_decoder() {
    for (name, wire) in [
        ("duplicate_event", fixture!("snapshot_duplicate_event")),
        ("null_actions", fixture!("snapshot_null_actions")),
        ("negative_zero", fixture!("snapshot_negative_zero")),
        ("nonincreasing", fixture!("patch_nonincreasing")),
        ("duplicate_key", fixture!("snapshot_duplicate_key")),
        (
            "duplicate_nested_object",
            fixture!("snapshot_duplicate_nested_object"),
        ),
        ("invalid_float", fixture!("snapshot_invalid_float")),
    ] {
        assert!(
            decode_runtime_message(wire).is_err(),
            "accepted invalid upstream fixture: {name}"
        );
    }
}
