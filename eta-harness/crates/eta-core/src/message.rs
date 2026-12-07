use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "role", rename_all = "snake_case")]
pub enum Message {
    User {
        content: String,
    },
    Assistant {
        content: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reasoning: Option<String>,
        #[serde(default)]
        tool_calls: Vec<ToolCall>,
    },
    QueryToUser {
        content: String,
    }, // might be needed for the permission system to query the user for decisions
    ToolResult {
        call_id: String,
        content: String,
        is_error: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
}

impl Usage {
    pub fn add(&mut self, other: Usage) {
        if self.input_tokens.is_none() && other.input_tokens.is_none() {
            self.input_tokens = None;
        } else {
            self.input_tokens =
                Some(self.input_tokens.unwrap_or(0) + other.input_tokens.unwrap_or(0));
        }

        if self.output_tokens.is_none() && other.output_tokens.is_none() {
            self.output_tokens = None;
        } else {
            self.output_tokens =
                Some(self.output_tokens.unwrap_or(0) + other.output_tokens.unwrap_or(0));
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FinishReason {
    Stop,
    ToolCalls,
    Length,
    Other(String),
}

// TESTS
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn messages_serialize_with_a_role_tag() {
        let m = Message::Assistant {
            content: "hi".into(),
            reasoning: None,
            tool_calls: vec![ToolCall {
                id: "c1".into(),
                name: "bash".into(),
                arguments: "{}".into(),
            }],
        };
        assert_eq!(
            serde_json::to_value(&m).unwrap(),
            json!({"role": "assistant", "content": "hi",
                   "tool_calls": [{"id": "c1", "name": "bash", "arguments": "{}"}]})
        );
        let r = Message::ToolResult {
            call_id: "c1".into(),
            content: "ok".into(),
            is_error: false,
        };
        assert_eq!(
            serde_json::to_value(&r).unwrap(),
            json!({"role": "tool_result", "call_id": "c1", "content": "ok", "is_error": false})
        );
    }

    #[test]
    fn messages_round_trip_through_json() {
        let all = [
            Message::User {
                content: "hi".into(),
            },
            Message::Assistant {
                content: "t".into(),
                reasoning: Some("r".into()),
                tool_calls: vec![],
            },
            Message::ToolResult {
                call_id: "c".into(),
                content: "x".into(),
                is_error: true,
            },
        ];
        for m in all {
            let s = serde_json::to_string(&m).unwrap();
            assert_eq!(serde_json::from_str::<Message>(&s).unwrap(), m);
        }
    }

    #[test]
    fn usage_add_sums_known_values() {
        let mut u = Usage {
            input_tokens: Some(10),
            output_tokens: Some(5),
        };
        u.add(Usage {
            input_tokens: Some(20),
            output_tokens: None,
        });
        assert_eq!(
            u,
            Usage {
                input_tokens: Some(30),
                output_tokens: Some(5)
            }
        );

        let mut empty = Usage::default();
        empty.add(Usage::default());
        assert_eq!(empty, Usage::default());
    }
}
