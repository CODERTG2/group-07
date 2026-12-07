use crate::message::{Message, Usage};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AgentEvent {
    TurnStart,
    Text {
        content: String,
    },
    Reasoning {
        content: String,
    },
    ToolCallReady {
        id: String,
        name: String,
        arguments: String,
    },
    ToolResult {
        id: String,
        name: String,
        result: String,
        is_error: bool,
        time_elapsed: u64,
        display: Option<String>,
    },
    MessageAppended {
        message: Message,
    },
    Reattempt {
        attempt: u32,
        max: u32,
        reason: String,
    },
    Notice {
        message: String,
    },
    TurnEnd {
        outcome: TurnOutcome,
        usage: Usage,
        context_tokens: Option<u64>,
        steps: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum TurnOutcome {
    Success,
    Failure { kind: String, message: String },
    Cancelled,
    StepLimit,
}

// TESTS
#[cfg(test)]
mod tests {
    use super::*;
    use crate::message::{Message, Usage};
    use serde_json::json;

    #[test]
    fn events_serialize_with_a_type_tag() {
        assert_eq!(
            serde_json::to_value(&AgentEvent::TurnStart).unwrap(),
            json!({"type": "turn_start"})
        );

        let end = AgentEvent::TurnEnd {
            outcome: TurnOutcome::Failure {
                kind: "auth".into(),
                message: "bad key".into(),
            },
            usage: Usage::default(),
            context_tokens: None,
            steps: 1,
        };
        assert_eq!(
            serde_json::to_value(&end).unwrap(),
            json!({"type": "turn_end",
                   "outcome": {"status": "failure", "kind": "auth", "message": "bad key"},
                   "usage": {"input_tokens": null, "output_tokens": null},
                   "context_tokens": null, "steps": 1})
        );

        let appended = AgentEvent::MessageAppended {
            message: Message::User {
                content: "hi".into(),
            },
        };
        assert_eq!(
            serde_json::to_value(&appended).unwrap(),
            json!({"type": "message_appended", "message": {"role": "user", "content": "hi"}})
        );
    }
}
