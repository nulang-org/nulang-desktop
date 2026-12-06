//! Minimal, fixed-source desktop VM embedding. No external code admission.
use nulang::bytecode::CodeModule;
use nulang::lexer::Lexer;
use nulang::parser::Parser;
use nulang::typechecker::TypeChecker;
use nulang::web::action_dispatch::invoke_zero_arg_action;
use nulang_desktop_proof::{serve, Session};
use nulang_ui_protocol::{HostToRuntimeMessage, RuntimeToHostMessage, UiDocument};
use std::io::{Read, Write};

// Two deliberately unregistered targets exercise the separation between
// compiler metadata and host-granted authority. No user source is accepted.
const FIXTURE: &str = r#"
fn compute() -> Int { 40 + 2 }
fn hidden() -> Int { 999 }
fn needs_arg(value: Int) -> Int { value }
"#;

fn compile_fixture() -> Result<CodeModule, String> {
    let tokens = Lexer::new(FIXTURE).lex().map_err(|e| e.to_string())?;
    let ast = Parser::new(tokens)
        .parse_module()
        .map_err(|e| e.to_string())?;
    let mut types = TypeChecker::new();
    types.check_module(&ast).map_err(|e| e.to_string())?;
    let hir = nulang::hir_lower::lower_module(&ast, &types.inferred_decl_types);
    let mut mir = nulang::mir_lower::lower_module(&hir).map_err(|e| e.to_string())?;
    let module = nulang::mir_codegen::compile_mir(&mut mir, "desktop-fixed-fixture")
        .map_err(|e| e.to_string())?;
    if !module.effect_sites.is_empty() {
        return Err("fixed fixture unexpectedly contains external effect metadata".into());
    }
    Ok(module)
}

fn invoke(module: &CodeModule, message: &HostToRuntimeMessage) -> Result<i64, String> {
    // The upstream resolver checks compiler-owned function metadata/arity and
    // calls the actual VM. The enclosing local Session checks authority first.
    invoke_zero_arg_action(module, message)
        .map_err(|e| e.to_string())?
        .as_int()
        .ok_or_else(|| "compiled action did not return Int".into())
}

pub struct EmbeddedSession {
    session: Session,
    module: CodeModule,
}
impl EmbeddedSession {
    pub fn new(document_id: &str, grant: bool) -> Result<Self, String> {
        Ok(Self {
            session: Session::new(document_id, grant)?,
            module: compile_fixture()?,
        })
    }
    pub fn document(&self) -> &UiDocument {
        self.session.document()
    }
    pub fn dispatch(&mut self, input: &str) -> Result<RuntimeToHostMessage, String> {
        let module = &self.module;
        self.session
            .dispatch_bound(input, |message| invoke(module, message))
    }
    pub fn serve(self, reader: impl Read, writer: impl Write) -> Result<(), String> {
        serve(self.session, reader, writer, |message| {
            invoke(&self.module, message)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nulang::web::action_dispatch::{resolve_zero_arg_action, UiActionDispatchError};
    use nulang_ui_protocol::{ActionPlacement, ActionRequest, Revision, WireValue};

    fn request(id: &str) -> HostToRuntimeMessage {
        HostToRuntimeMessage::invoke_action(ActionRequest {
            document_id: "test".into(),
            revision: Revision(1),
            action_id: id.into(),
            placement: ActionPlacement::Server,
            correlation_id: "c".into(),
            idempotency_key: "k".into(),
            payload: WireValue::Null,
        })
    }

    #[test]
    fn compiler_can_resolve_hidden_function_but_not_parameterized_target() {
        let module = compile_fixture().unwrap();
        assert!(resolve_zero_arg_action(&module, &request("hidden")).is_ok());
        assert!(matches!(
            resolve_zero_arg_action(&module, &request("needs_arg")),
            Err(UiActionDispatchError::RequiresBindingPlan {
                parameter_count: 1,
                ..
            })
        ));
    }
}
