use eta_core::approval::{ApprovalRequest, Decision, PermissionSystem};
use eta_core::event::{AgentEvent, TurnOutcome};
use eta_core::message::Usage;
use eta_core::tool::{ToolKind, ToolOrigin};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::sleep;

pub async fn run_mock_turn(
    prompt: &str,
    event_tx: mpsc::Sender<AgentEvent>,
    permission_system: &dyn PermissionSystem,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let _ = event_tx.send(AgentEvent::TurnStart).await;

    let _ = event_tx
        .send(AgentEvent::Reasoning {
            text: format!("User asked: \"{}\". Let me inspect the project files first.\n", prompt),
        })
        .await;
    sleep(Duration::from_millis(400)).await;

    let _ = event_tx
        .send(AgentEvent::Reasoning {
            text: "Checking file structure and testing compilation status...".into(),
        })
        .await;
    sleep(Duration::from_millis(500)).await;

    let approval_req = ApprovalRequest {
        call_id: "call_mock_1".into(),
        tool: "bash".into(),
        kind: ToolKind::Execute,
        origin: ToolOrigin::BuiltIn,
        args: serde_json::json!({
            "command": "cargo check"
        }),
        summary: Some("Run `cargo check` to verify workspace build".into()),
        preview: None,
    };

    let decision = permission_system.decide(&approval_req).await;

    match decision {
        Decision::Allow | Decision::AlwaysAllow => {
            let _ = event_tx
                .send(AgentEvent::ToolCallReady {
                    id: "call_mock_1".into(),
                    name: "bash".into(),
                    arguments: "{\"command\": \"cargo check\"}".into(),
                })
                .await;
            sleep(Duration::from_millis(600)).await;

            let _ = event_tx
                .send(AgentEvent::ToolResult {
                    id: "call_mock_1".into(),
                    name: "bash".into(),
                    result: "Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.49s\nAll 3 crates checked successfully.".into(),
                    is_error: false,
                    time_elapsed: 612,
                    display: None,
                })
                .await;
            sleep(Duration::from_millis(300)).await;

            let tokens = [
                "I ", "checked ", "the ", "project ", "build, ", "and ", "everything ", "compiled ",
                "cleanly! ", "Let ", "me ", "know ", "what ", "you'd ", "like ", "to ", "do ", "next.",
            ];
            for token in tokens {
                let _ = event_tx
                    .send(AgentEvent::Text {
                        text: token.to_string(),
                    })
                    .await;
                sleep(Duration::from_millis(60)).await;
            }

            let _ = event_tx
                .send(AgentEvent::TurnEnd {
                    outcome: TurnOutcome::Success,
                    usage: Usage {
                        input_tokens: Some(420),
                        output_tokens: Some(85),
                    },
                    context_tokens: Some(1850),
                    steps: 1,
                })
                .await;
        }
        Decision::Deny { reason } => {
            let deny_msg = reason.unwrap_or_else(|| "Denied by user".into());
            let _ = event_tx
                .send(AgentEvent::Notice {
                    message: format!("Tool execution cancelled: {}", deny_msg),
                })
                .await;

            let _ = event_tx
                .send(AgentEvent::Text {
                    text: format!(
                        "The tool execution was declined ({}). How else may I assist you?",
                        deny_msg
                    ),
                })
                .await;

            let _ = event_tx
                .send(AgentEvent::TurnEnd {
                    outcome: TurnOutcome::Cancelled,
                    usage: Usage {
                        input_tokens: Some(210),
                        output_tokens: Some(25),
                    },
                    context_tokens: Some(1200),
                    steps: 1,
                })
                .await;
        }
    }

    Ok(())
}
