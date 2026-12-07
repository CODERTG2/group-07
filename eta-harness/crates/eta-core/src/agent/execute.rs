use super::Agent;
use crate::approval::{ApprovalRequest, ApprovalSystem, Decision, Requirement};
use crate::event::AgentEvent;
use crate::message::{FinishReason, ToolCall};
use crate::text::truncate_middle;
use crate::tool::{ToolContext, ToolError, ToolKind};
use serde_json::Value;
use std::sync::Arc;
use tokio::sync::mpsc::UnboundedSender;
use tokio_util::sync::CancellationToken;

pub(super) enum CallResult {
    Done {
        content: String,
        is_error: bool,
        display: Option<String>,
    },
    Fatal {
        err: String,
        content: String,
    },
}

pub fn tool_error(err: ToolError) -> CallResult {
    match err {
        ToolError::Cancelled { output } => CallResult::Done {
            content: output,
            is_error: true,
            display: None,
        },
        ToolError::Invalid(f) => CallResult::Done {
            content: f,
            is_error: true,
            display: None,
        },
        ToolError::Fatal(f) => CallResult::Fatal {
            err: f.clone(),
            content: format!("Tool failed: {}", f),
        },
    }
}

impl Agent {
    pub(super) async fn execute_call(
        &mut self,
        call: &ToolCall,
        finish_reason: &FinishReason,
        events: &UnboundedSender<AgentEvent>,
        approver: &dyn ApprovalSystem,
        cancel: &CancellationToken,
    ) -> CallResult {
        let _tool_call = events.send(AgentEvent::ToolCallReady {
            id: call.id.clone(),
            name: call.name.clone(),
            arguments: call.arguments.clone(),
        });

        let registry = &self.specs.tools;
        let (tool, _) = match registry.get(&call.name) {
            Some(t) => t,
            None => {
                return CallResult::Done {
                    content: format!(
                        "Unknown tool `{}`. Available tools: {}.",
                        call.name,
                        registry.names().join(", ")
                    ),
                    is_error: true,
                    display: None,
                };
            }
        };
        let tool = Arc::clone(tool);

        // parse call.arguments into a serde_json::Value and validate against the tool's schema
        let raw = if call.arguments.trim().is_empty() {
            "{}"
        } else {
            call.arguments.as_str()
        };
        let args: Value = match serde_json::from_str(raw) {
            Ok(v) => v,
            Err(e) => {
                let mut content = format!("Could not parse tool arguments as JSON: {}", e);

                if *finish_reason == FinishReason::Length {
                    content.push_str("\nYour response was cut off by the max_tokens limit.");
                }

                return CallResult::Done {
                    content,
                    is_error: true,
                    display: None,
                };
            }
        };

        if let Err(errors) = registry.validate(&call.name, &args.clone()) {
            return CallResult::Done {
                content: format!(
                    "Invalid arguments for `{}`:\n- {}",
                    call.name,
                    errors.join("\n- ")
                ),
                is_error: true,
                display: None,
            };
        }

        let workspace = self.specs.workspace.clone();
        let executor = self.specs.executor.clone();
        let cancel = cancel.clone();
        let max_output_bytes = self.specs.settings.max_tool_output_bytes;
        let context = ToolContext {
            workspace,
            executor,
            cancel,
            call_id: call.id.clone(),
            max_output_bytes,
        };

        let mut preview = None;

        if tool.kind() == ToolKind::Edit {
            match tool.preview(&args, &context).await {
                Ok(p) => {
                    preview = p;
                }
                Err(err) => {
                    return tool_error(err);
                }
            }
        }

        if self
            .specs
            .policy
            .requirement(tool.as_ref(), &self.session_allow)
            == Requirement::Ask
        {
            let request = ApprovalRequest {
                call_id: call.id.clone(),
                tool: tool.name().into(),
                kind: tool.kind(),
                origin: tool.origin(),
                args: args.clone(),
                summary: tool.describe_call(&args),
                preview,
            };

            // get the decision from the approver and act accordingly
            match approver.decide(&request).await {
                Decision::Allow => {}
                Decision::AlwaysAllow => {
                    self.session_allow.insert(call.name.clone());
                }
                Decision::Deny { reason } => {
                    let mut content = String::from("User denied this tool call.");

                    if let Some(reason) = reason {
                        content.push_str(&format!(" Reason: {}", reason));
                    }

                    return CallResult::Done {
                        content,
                        is_error: true,
                        display: None,
                    };
                }
            }
        }

        let cur_call = (call.name.clone(), args.clone());

        if Some(&cur_call) == self.last_call.as_ref() {
            self.repeats += 1;
        } else {
            self.last_call = Some(cur_call);
            self.repeats = 1;
        }

        let mut result: CallResult = match tool.call(args, &context).await {
            Ok(out) => CallResult::Done {
                content: truncate_middle(&out.output, max_output_bytes),
                is_error: out.is_error,
                display: out.display,
            },
            Err(e) => tool_error(e),
        };

        if self.repeats >= 3
            && let CallResult::Done {
                content,
                is_error: _,
                display: _,
            } = &mut result
        {
            content.push_str(
                "\n\nNote: this exact call has now been made 3 times in a row. \
                                    If it isn't working, try a different approach.",
            );
        }

        result
    }
}
