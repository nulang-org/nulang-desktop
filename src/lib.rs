//! Experimental single-window, one-shot desktop proof. Not a generic action router.
use nulang_ui_protocol::{
    decode_host_message, encode_runtime_message, ActionBinding, ActionPlacement,
    HostToRuntimeMessage, PatchOperation, Revision, RuntimeToHostMessage, UiDocument, UiNode,
    UiPatch, WireValue,
};

use std::io::{Read, Write};

pub const MAX_REQUEST: usize = 4096;

pub struct Session {
    document: UiDocument,
    compute_granted: bool,
    consumed: bool,
}

fn identifier(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

impl Session {
    pub fn new(document_id: &str, compute_granted: bool) -> Result<Self, String> {
        if !identifier(document_id) {
            return Err("invalid document identity".into());
        }
        let mut root = UiNode::new("root", "stack");
        root.children = vec!["value".into(), "button".into()];
        let mut value = UiNode::new("value", "text");
        value.properties.insert("text".into(), WireValue::from("0"));
        let mut button = UiNode::new("button", "button");
        button
            .properties
            .insert("text".into(), WireValue::from("Compute"));
        button
            .properties
            .insert("disabled".into(), WireValue::from(!compute_granted));
        if compute_granted {
            button.actions.push(ActionBinding {
                event: "click".into(),
                action_id: "compute".into(),
                placement: ActionPlacement::Server,
            });
        }
        let document = UiDocument::new(document_id, Revision(1), "root", vec![root, value, button]);
        document.validate().map_err(|e| e.to_string())?;
        Ok(Self {
            document,
            compute_granted,
            consumed: false,
        })
    }

    pub fn document(&self) -> &UiDocument {
        &self.document
    }

    pub fn snapshot(&self) -> RuntimeToHostMessage {
        RuntimeToHostMessage::snapshot(self.document.clone())
    }

    /// Admit only the fixed, locally registered, payload-free compute action.
    /// A failed invocation consumes the grant: there is no automatic retry.
    pub fn dispatch(
        &mut self,
        input: &str,
        run: impl FnOnce() -> Result<i64, String>,
    ) -> Result<RuntimeToHostMessage, String> {
        self.dispatch_bound(input, |_| run())
    }

    /// The canonical message crosses into the compiler-owned resolver only
    /// after the local authoritative document and capability checks succeed.
    pub fn dispatch_bound(
        &mut self,
        input: &str,
        run: impl FnOnce(&HostToRuntimeMessage) -> Result<i64, String>,
    ) -> Result<RuntimeToHostMessage, String> {
        if input.len() > MAX_REQUEST {
            return Err("oversized action".into());
        }
        let envelope = decode_host_message(input).map_err(|e| e.to_string())?;
        envelope.validate().map_err(|e| e.to_string())?;
        // The canonical decoder may allow unknown fields. This proof does not.
        let actual: serde_json::Value = serde_json::from_str(input).map_err(|e| e.to_string())?;
        let canonical = serde_json::to_value(&envelope).map_err(|e| e.to_string())?;
        if actual != canonical {
            return Err("noncanonical action fields".into());
        }
        let HostToRuntimeMessage::InvokeAction { request, .. } = &envelope;
        if !self.compute_granted
            || self.consumed
            || request.document_id != self.document.document_id
            || request.revision != self.document.revision
            || !self.document.nodes.iter().any(|node| {
                node.actions.iter().any(|action| {
                    action.action_id == request.action_id && action.placement == request.placement
                })
            })
            || request.action_id.as_str() != "compute"
            || request.placement != ActionPlacement::Server
            || request.payload != WireValue::Null
            || !identifier(request.correlation_id.as_str())
            || !identifier(request.idempotency_key.as_str())
        {
            return Err("action not authorized".into());
        }
        self.consumed = true;
        let result = run(&envelope)?;
        let patch = UiPatch::new(
            self.document.document_id.clone(),
            self.document.revision,
            Revision(2),
            vec![
                PatchOperation::SetProperty {
                    node_id: "value".into(),
                    name: "text".into(),
                    value: WireValue::from(result.to_string()),
                },
                PatchOperation::SetProperty {
                    node_id: "button".into(),
                    name: "disabled".into(),
                    value: WireValue::from(true),
                },
                PatchOperation::ReplaceActions {
                    node_id: "button".into(),
                    actions: vec![],
                },
            ],
        );
        self.document
            .apply_patch(&patch)
            .map_err(|e| e.to_string())?;
        Ok(RuntimeToHostMessage::patch(patch))
    }
}

/// Shared one-shot transport contract: snapshot, one EOF-terminated action
/// frame, then one patch. The supervisor owns the read/execution deadline.
pub fn serve(
    mut session: Session,
    reader: impl Read,
    mut writer: impl Write,
    run: impl FnOnce(&HostToRuntimeMessage) -> Result<i64, String>,
) -> Result<(), String> {
    writeln!(
        writer,
        "{}",
        encode_runtime_message(&session.snapshot()).map_err(|e| e.to_string())?
    )
    .and_then(|_| writer.flush())
    .map_err(|e| e.to_string())?;
    let mut line = Vec::new();
    reader
        .take((MAX_REQUEST + 2) as u64)
        .read_to_end(&mut line)
        .map_err(|e| e.to_string())?;
    if line.pop() != Some(b'\n')
        || line.len() > MAX_REQUEST
        || line.contains(&b'\n')
        || line.contains(&b'\r')
    {
        return Err("invalid action framing".into());
    }
    let input = std::str::from_utf8(&line).map_err(|e| e.to_string())?;
    let patch = session.dispatch_bound(input, run)?;
    writeln!(
        writer,
        "{}",
        encode_runtime_message(&patch).map_err(|e| e.to_string())?
    )
    .and_then(|_| writer.flush())
    .map_err(|e| e.to_string())
}

/// A read-only semantic replica for compiler-produced transcripts. The upstream
/// protocol owns validation and patch application; no action is executed here.
/// Until the live-session lineages converge, unknown fields are rejected
/// instead of dropping acknowledgement or other state-bearing metadata.
pub struct DesktopReplica {
    document: UiDocument,
}

impl DesktopReplica {
    fn decode_exact(input: &str) -> Result<RuntimeToHostMessage, String> {
        if input.len() > 16_384 {
            return Err("oversized runtime message".into());
        }
        let message =
            nulang_ui_protocol::decode_runtime_message(input).map_err(|e| e.to_string())?;
        let original: serde_json::Value = serde_json::from_str(input).map_err(|e| e.to_string())?;
        let canonical = serde_json::to_value(&message).map_err(|e| e.to_string())?;
        if original != canonical {
            return Err("unsupported or noncanonical runtime fields".into());
        }
        Ok(message)
    }

    pub fn open(input: &str) -> Result<Self, String> {
        let RuntimeToHostMessage::Snapshot { document, .. } = Self::decode_exact(input)? else {
            return Err("initial snapshot required".into());
        };
        Ok(Self { document })
    }

    pub fn document(&self) -> &UiDocument {
        &self.document
    }

    pub fn apply(&mut self, input: &str) -> Result<(), String> {
        let RuntimeToHostMessage::Patch { patch, .. } = Self::decode_exact(input)? else {
            return Err("patch required after initial snapshot".into());
        };
        self.document.apply_patch(&patch).map_err(|e| e.to_string())
    }
}
