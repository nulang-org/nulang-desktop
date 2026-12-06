//! Experimental single-window, one-shot desktop proof. Not a generic action router.
use nulang_ui_protocol::{
    decode_host_message, ActionBinding, ActionPlacement, HostToRuntimeMessage, PatchOperation,
    Revision, RuntimeToHostMessage, UiDocument, UiNode, UiPatch, WireValue,
};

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
        let HostToRuntimeMessage::InvokeAction { request, .. } = envelope;
        if !self.compute_granted
            || self.consumed
            || request.document_id != self.document.document_id
            || request.revision != self.document.revision
            || request.action_id.as_str() != "compute"
            || request.placement != ActionPlacement::Server
            || request.payload != WireValue::Null
            || !identifier(request.correlation_id.as_str())
            || !identifier(request.idempotency_key.as_str())
        {
            return Err("action not authorized".into());
        }
        self.consumed = true;
        let result = run()?;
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
