use eta_core::{message::Message, provider::ToolSpec};
use serde_json::{Value, json};
// all the to_json converters below are formatted for the openai api

pub fn message_to_json(m: &Message) -> Option<Value> {
    match m {
        Message::User { content } => Some(json!({"role": "user", "content": content})),
        Message::Assistant {
            content,
            reasoning: _,
            tool_calls,
        } => {
            let content = if content.is_empty() {
                Value::Null
            } else {
                json!(content)
            };
            let mut res = json!({"role": "assistant", "content": content});

            if !tool_calls.is_empty() {
                let mut tcs = vec![];

                for tc in tool_calls {
                    let args = if tc.arguments.trim().is_empty() {
                        "{}"
                    } else {
                        tc.arguments.as_str()
                    };

                    tcs.push(json!({"id": tc.id, "type": "function", "function": {"name": tc.name, "arguments": args}}));
                }

                res["tool_calls"] = json!(tcs);
            }

            Some(res)
        }
        Message::ToolResult {
            call_id,
            content,
            is_error: _,
        } => Some(json!({"role": "tool", "content": content, "tool_call_id": call_id})),
        Message::QueryToUser { .. } => None,
    }
}

pub fn tool_to_json(t: &ToolSpec) -> Value {
    json!({"type" : "function", "function" : {"name": t.name, "description": t.desc, "parameters": t.parameters}})
}
