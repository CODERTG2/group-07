use crate::tool::{Tool, ToolKind, ToolOrigin};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolPermissions {
    #[default]
    Ask,
    AutoEdit,
    Yolo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolApproval {
    Always,
    Never,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Requirement {
    Auto,
    Ask,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApprovalPolicy {
    pub mode: ToolPermissions,
}

impl ApprovalPolicy {
    pub fn requirement(&self, tool: &dyn Tool, session_allow: &HashSet<String>) -> Requirement {
        if session_allow.contains(tool.name()) {
            return Requirement::Auto;
        }

        if tool.origin() == ToolOrigin::UntrustedProject {
            return Requirement::Ask;
        }

        if tool.approval_override() == Some(ToolApproval::Never) {
            return Requirement::Auto;
        } else if tool.approval_override() == Some(ToolApproval::Always) {
            return Requirement::Ask;
        }

        match (self.mode, tool.kind()) {
            (ToolPermissions::Ask, ToolKind::Read) => Requirement::Auto,
            (ToolPermissions::Ask, ToolKind::Edit | ToolKind::Execute) => Requirement::Ask,
            (ToolPermissions::AutoEdit, ToolKind::Read | ToolKind::Edit) => Requirement::Auto,
            (ToolPermissions::AutoEdit, ToolKind::Execute) => Requirement::Ask,
            (ToolPermissions::Yolo, _) => Requirement::Auto,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ApprovalRequest {
    pub call_id: String,
    pub tool: String,
    pub kind: ToolKind,
    pub origin: ToolOrigin,
    pub args: serde_json::Value,
    pub summary: Option<String>,
    pub preview: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Allow,
    AlwaysAllow,
    Deny { reason: Option<String> },
}

#[async_trait::async_trait]
pub trait ApprovalSystem: Send + Sync {
    async fn decide(&self, _request: &ApprovalRequest) -> Decision {
        // ask user for decision and go from there
        // also must be cancel safe aaaaaaaAAAAAAAAAAAAAAAAAAAAAAAAAAAA

        Decision::Deny {
            reason: Some("no!!!".to_string()),
        }
    }
}

// TESTS
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tool::{Tool, ToolContext, ToolError, ToolKind, ToolOrigin, ToolOutput};
    use serde_json::{Value, json};
    use std::collections::HashSet;

    struct T {
        kind: ToolKind,
        origin: ToolOrigin,
        approval: Option<ToolApproval>,
        schema: Value,
    }

    fn t(kind: ToolKind, origin: ToolOrigin, approval: Option<ToolApproval>) -> T {
        T {
            kind,
            origin,
            approval,
            schema: json!({"type": "object"}),
        }
    }

    #[async_trait::async_trait]
    impl Tool for T {
        fn name(&self) -> &str {
            "x"
        }
        fn desc(&self) -> &str {
            ""
        }
        fn parameters(&self) -> &Value {
            &self.schema
        }
        fn kind(&self) -> ToolKind {
            self.kind
        }
        fn origin(&self) -> ToolOrigin {
            self.origin
        }
        fn approval_override(&self) -> Option<ToolApproval> {
            self.approval
        }
        async fn call(&self, _args: Value, _ctx: &ToolContext) -> Result<ToolOutput, ToolError> {
            unreachable!()
        }
    }

    use Requirement::{Ask, Auto};
    use ToolKind::{Edit, Execute, Read};

    #[test]
    fn mode_table_matches_spec() {
        let none = HashSet::new();
        let cases = [
            (ToolPermissions::Ask, Read, Auto),
            (ToolPermissions::Ask, Edit, Ask),
            (ToolPermissions::Ask, Execute, Ask),
            (ToolPermissions::AutoEdit, Read, Auto),
            (ToolPermissions::AutoEdit, Edit, Auto),
            (ToolPermissions::AutoEdit, Execute, Ask),
            (ToolPermissions::Yolo, Read, Auto),
            (ToolPermissions::Yolo, Edit, Auto),
            (ToolPermissions::Yolo, Execute, Auto),
        ];
        for (mode, kind, expected) in cases {
            let tool = t(kind, ToolOrigin::BuiltIn, None);
            assert_eq!(
                ApprovalPolicy { mode }.requirement(&tool, &none),
                expected,
                "{mode:?} {kind:?}"
            );
        }
    }

    #[test]
    fn session_allow_beats_everything() {
        let tool = t(
            Execute,
            ToolOrigin::UntrustedProject,
            Some(ToolApproval::Always),
        );
        let allow: HashSet<String> = ["x".to_string()].into();
        assert_eq!(
            ApprovalPolicy {
                mode: ToolPermissions::Ask
            }
            .requirement(&tool, &allow),
            Auto
        );
    }

    #[test]
    fn untrusted_project_tools_always_ask() {
        let none = HashSet::new();
        for kind in [Read, Edit, Execute] {
            let tool = t(
                kind,
                ToolOrigin::UntrustedProject,
                Some(ToolApproval::Never),
            );
            assert_eq!(
                ApprovalPolicy {
                    mode: ToolPermissions::Yolo
                }
                .requirement(&tool, &none),
                Ask
            );
        }
    }

    #[test]
    fn per_tool_override_beats_the_mode() {
        let none = HashSet::new();
        let never = t(Execute, ToolOrigin::GlobalConfig, Some(ToolApproval::Never));
        assert_eq!(
            ApprovalPolicy {
                mode: ToolPermissions::Ask
            }
            .requirement(&never, &none),
            Auto
        );
        let always = t(Read, ToolOrigin::GlobalConfig, Some(ToolApproval::Always));
        assert_eq!(
            ApprovalPolicy {
                mode: ToolPermissions::Yolo
            }
            .requirement(&always, &none),
            Ask
        );
    }
}
