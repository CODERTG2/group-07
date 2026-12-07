use crate::convert::{message_to_json, tool_to_json};
use eta_core::{
    message::{FinishReason, ToolCall, Usage},
    provider::{CompletionRequest, EventStream, Provider, ProviderError, StreamEvent},
};
use futures::{StreamExt, stream::BoxStream};
use serde_json::{Value, json};
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;
use std::time::Duration;
use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
};

pub struct ChatCompletionProvider {
    pub client: reqwest::Client,
    pub base_url: String,
    pub api_key: Option<String>,
    pub next_id: Arc<AtomicU64>,
}

struct SSEState {
    body: BoxStream<'static, reqwest::Result<bytes::Bytes>>,
    buf: Vec<u8>,
    queue: VecDeque<Result<StreamEvent, ProviderError>>,
    done: bool,
    usage: Option<Usage>,
    finish_reason: Option<FinishReason>,
    calls: BTreeMap<u64, (String, String)>,
    next_id: Arc<AtomicU64>,
}

// fitted to the openai chat completions API
// CITATION: https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create
pub fn openai_req_body(req: &CompletionRequest) -> Value {
    let mut messages: Vec<Value> = vec![json!({"role": "system", "content": req.system})];
    let mut tools: Vec<Value> = vec![];

    for m in &req.messages {
        if let Some(me) = message_to_json(m) {
            messages.push(me);
        }
    }

    for t in &req.tools {
        tools.push(tool_to_json(t));
    }

    let mut body = json!({
        "model": req.model,
        "stream": true,
        "stream_options": {"include_usage": true},
        "messages": messages,
    });

    if !tools.is_empty() {
        body["tools"] = json!(tools);
    }

    if let Some(mt) = req.max_tokens {
        body["max_tokens"] = json!(mt);
    }

    for ex in &req.extra {
        body[ex.0] = json!(ex.1);
    }

    body
}

fn check_context_overflow(msg: &str) -> bool {
    let msg_tlc = msg.to_ascii_lowercase();

    msg_tlc.contains("context")
        && ["length", "window", "exceed"]
            .iter()
            .any(|s| msg_tlc.contains(s))
}

fn classify_error(status: u16, retry_after: Option<u64>, body: &str) -> ProviderError {
    let msg = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v["error"]["message"].as_str().map(str::to_owned))
        .unwrap_or_else(|| body.to_string());

    match status {
        400 if check_context_overflow(&msg) => ProviderError::ContextOverflow(msg),
        401 => ProviderError::Auth(msg),
        403 => ProviderError::Auth(msg),
        429 => ProviderError::RateLimited {
            retry_after: retry_after.map(Duration::from_secs),
        },
        500..=599 => ProviderError::Server(msg),
        400..=499 => ProviderError::InvalidRequest(msg),
        _ => ProviderError::BadResponse(msg),
    }
}

fn next_line(buf: &mut Vec<u8>) -> Option<String> {
    let pos = buf.iter().position(|&b| b == b'\n')?;
    let mut line: Vec<u8> = buf.drain(..=pos).collect();
    line.pop();

    if line.last() == Some(&b'\r') {
        line.pop();
    }

    Some(String::from_utf8_lossy(&line).into_owned())
}

fn flush(st: &mut SSEState) {
    for (_, (name, arguments)) in std::mem::take(&mut st.calls) {
        let i = st.next_id.fetch_add(1, Ordering::Relaxed);
        st.queue.push_back(Ok(StreamEvent::ToolCall(ToolCall {
            id: format!("call_{i}"),
            name,
            arguments,
        })));
    }

    st.queue.push_back(Ok(StreamEvent::Finish {
        usage: st.usage,
        finish_reason: st.finish_reason.take().unwrap_or(FinishReason::Stop),
    }));

    st.done = true;
}

#[async_trait::async_trait]
impl Provider for ChatCompletionProvider {
    fn name(&self) -> &str {
        "chat_completion"
    }

    async fn stream(&self, req: CompletionRequest) -> Result<EventStream, ProviderError> {
        let mut http = self
            .client
            .post(format!("{}/chat/completions", self.base_url))
            .json(&openai_req_body(&req));

        if let Some(key) = &self.api_key {
            http = http.bearer_auth(key);
        }

        let response = match http.send().await {
            Ok(r) => r,
            Err(e) => return Err(ProviderError::Network(e.to_string())),
        };

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let retry_after = response
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.trim().parse::<u64>().ok());
            let body = response
                .text()
                .await
                .map_err(|e| ProviderError::Network(e.to_string()))?;

            return Err(classify_error(status, retry_after, &body));
        }

        let state = SSEState {
            body: response.bytes_stream().boxed(),
            buf: vec![],
            queue: VecDeque::new(),
            done: false,
            usage: None,
            finish_reason: None,
            calls: BTreeMap::new(),
            next_id: self.next_id.clone(),
        };

        Ok(futures::stream::unfold(state, |mut st| async move {
            loop {
                if let Some(event) = st.queue.pop_front() {
                    return Some((event, st));
                }
                if st.done {
                    return None;
                }
                if let Some(line) = next_line(&mut st.buf) {
                    let Some(data) = line.strip_prefix("data:") else {
                        continue;
                    };
                    let data = data.trim();

                    if data == "[DONE]" {
                        flush(&mut st);
                        continue;
                    }

                    match serde_json::from_str::<Value>(data) {
                        Ok(chunk) => {
                            if chunk["usage"].is_object() {
                                st.usage = Some(Usage {
                                    input_tokens: chunk["usage"]["prompt_tokens"].as_u64(),
                                    output_tokens: chunk["usage"]["completion_tokens"].as_u64(),
                                });
                            }

                            let delta = &chunk["choices"][0]["delta"];

                            if let Some(tcs) = delta["tool_calls"].as_array() {
                                for tc in tcs {
                                    let ind = tc["index"].as_u64().unwrap_or(0);
                                    let entry = st.calls.entry(ind).or_default();

                                    if let Some(name) = tc["function"]["name"].as_str() {
                                        entry.0 = name.to_string();
                                    }

                                    if let Some(args) = tc["function"]["arguments"].as_str() {
                                        entry.1.push_str(args);
                                    }
                                }
                            }

                            if let Some(r) = chunk["choices"][0]["finish_reason"].as_str() {
                                st.finish_reason = Some(match r {
                                    "stop" => FinishReason::Stop,
                                    "tool_calls" => FinishReason::ToolCalls,
                                    "length" => FinishReason::Length,
                                    other => FinishReason::Other(other.to_string()),
                                });
                            }

                            if let Some(t) = delta["content"].as_str().filter(|t| !t.is_empty()) {
                                st.queue.push_back(Ok(StreamEvent::Text(t.into())));
                            }

                            if let Some(t) = delta["reasoning_content"].as_str() {
                                st.queue.push_back(Ok(StreamEvent::Reasoning(t.into())));
                            } else if let Some(t) = delta["reasoning"].as_str() {
                                st.queue.push_back(Ok(StreamEvent::Reasoning(t.into())));
                            }
                        }
                        Err(e) => {
                            st.queue
                                .push_back(Err(ProviderError::BadResponse(e.to_string())));
                            st.done = true;
                        }
                    }
                    continue;
                }

                match st.body.next().await {
                    Some(Ok(chunk)) => st.buf.extend(chunk),
                    Some(Err(e)) => {
                        st.queue
                            .push_back(Err(ProviderError::Network(e.to_string())));
                        st.done = true;
                    }
                    None => {
                        if st.finish_reason.is_some() {
                            flush(&mut st);
                        } else {
                            st.done = true;
                        }
                    }
                }
            }
        })
        .boxed())
    }
}
