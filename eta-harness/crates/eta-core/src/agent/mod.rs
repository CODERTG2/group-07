use crate::approval::{ApprovalPolicy, ApprovalSystem};
use crate::event::{AgentEvent, TurnOutcome};
use crate::exec::Executor;
use crate::exec::workspace::Workspace;
use crate::message::{FinishReason, Message, ToolCall};
use crate::provider::{CompletionRequest, Provider, ProviderError, StreamEvent};
use crate::tool::registry::ToolRegistry;
use execute::CallResult;
use futures::StreamExt;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;
mod execute;
mod stream;

#[derive(Debug, Clone, PartialEq)]
pub struct LoopSettings {
    pub model: String,
    pub max_steps: u32,               // default 50
    pub max_tokens: Option<u32>,      // default None
    pub max_tool_output_bytes: usize, // default 30k
    pub context_window: Option<u64>,  // default None
    pub extra: serde_json::Map<String, serde_json::Value>,
}

impl Default for LoopSettings {
    fn default() -> Self {
        Self {
            model: "gpt-4".to_string(),
            max_steps: 50,
            max_tokens: None,
            max_tool_output_bytes: 30_000,
            context_window: None,
            extra: serde_json::Map::new(),
        }
    }
}

pub struct AgentSpecs {
    pub provider: Arc<dyn Provider>,
    pub tools: ToolRegistry,
    pub policy: ApprovalPolicy,
    pub system_prompt: String,
    pub workspace: Arc<Workspace>,
    pub executor: Arc<dyn Executor>,
    pub settings: LoopSettings,
}

pub struct Agent {
    pub specs: AgentSpecs,
    pub history: Vec<Message>,
    pub session_allow: std::collections::HashSet<String>,
    pub last_call: Option<(String, serde_json::Value)>,
    pub repeats: u32,
}

impl Agent {
    pub fn new(specs: AgentSpecs) -> Self {
        Self {
            specs,
            history: Vec::new(),
            session_allow: std::collections::HashSet::new(),
            last_call: None,
            repeats: 0,
        }
    }

    pub fn history(&self) -> &[Message] {
        &self.history
    }

    pub fn settings(&self) -> &LoopSettings {
        &self.specs.settings
    }

    pub fn set_model(&mut self, model: String) {
        self.specs.settings.model = model;
    }

    pub fn clear(&mut self) {
        self.history.clear();
    }

    fn push(&mut self, msg: Message, events: &tokio::sync::mpsc::UnboundedSender<AgentEvent>) {
        self.history.push(msg.clone());
        let _ = events.send(AgentEvent::MessageAppended { message: msg });
    }

    fn end(
        &mut self,
        outcome: TurnOutcome,
        events: &tokio::sync::mpsc::UnboundedSender<AgentEvent>,
        steps: u32,
    ) -> TurnOutcome {
        let _ = events.send(AgentEvent::TurnEnd {
            outcome: outcome.clone(),
            usage: Default::default(),
            context_tokens: None,
            steps,
        });

        outcome
    }

    fn provider_failure(err: &ProviderError) -> TurnOutcome {
        TurnOutcome::Failure {
            kind: err.kind().into(),
            message: err.to_string(),
        }
    }

    pub async fn run_turn(
        &mut self,
        input: String,
        events: &tokio::sync::mpsc::UnboundedSender<AgentEvent>,
        approver: &dyn ApprovalSystem,
        cancel: CancellationToken,
    ) -> TurnOutcome {
        let _begin = events.send(AgentEvent::TurnStart);
        let mut steps = 0;
        self.last_call = None;
        self.repeats = 0;

        // push user input to event stream and history
        self.push(Message::User { content: input }, events);

        loop {
            steps += 1;
            let mut tool_calls: Vec<ToolCall> = vec![];
            let mut text = String::new();
            let mut reasoning = String::new();
            let mut finished = false;
            let mut finish = FinishReason::Stop;
            let req: CompletionRequest = CompletionRequest {
                model: self.specs.settings.model.clone(),
                system: self.specs.system_prompt.clone(),
                messages: self.history.clone(),
                tools: self.specs.tools.specs(),
                max_tokens: self.specs.settings.max_tokens,
                extra: self.specs.settings.extra.clone(),
            };

            let mut stream = match self.specs.provider.stream(req).await {
                Ok(s) => s,
                Err(err) => {
                    return self.end(Agent::provider_failure(&err), events, steps);
                }
            };

            while let Some(item) = stream.next().await {
                match item {
                    Ok(StreamEvent::Text(t)) => {
                        text += &t;
                        let _text = events.send(AgentEvent::Text { content: t });
                    }
                    Ok(StreamEvent::Reasoning(t)) => {
                        reasoning += &t;
                        let _reasoning = events.send(AgentEvent::Reasoning { content: t });
                    }
                    Ok(StreamEvent::ToolCall(tc)) => {
                        tool_calls.push(tc.clone());
                    }
                    Ok(StreamEvent::Finish {
                        usage: _,
                        finish_reason,
                    }) => {
                        finished = true;
                        finish = finish_reason;
                        break;
                    }
                    Err(err) => {
                        if !text.is_empty() {
                            let pong = Message::Assistant {
                                content: text,
                                reasoning: None,
                                tool_calls: vec![],
                            };
                            self.push(pong, events);
                        }
                        return self.end(Agent::provider_failure(&err), events, steps);
                    }
                }
            }

            if !finished {
                if !text.is_empty() {
                    self.push(
                        Message::Assistant {
                            content: text,
                            reasoning: None,
                            tool_calls: vec![],
                        },
                        events,
                    );
                }
                let err = ProviderError::BadResponse("stream ended unexpectedly".into());
                return self.end(Agent::provider_failure(&err), events, steps);
            }

            if text.is_empty() && tool_calls.is_empty() {
                let err = ProviderError::BadResponse("empty response".into());
                return self.end(Agent::provider_failure(&err), events, steps);
            }

            let pong = Message::Assistant {
                content: text,
                reasoning: if reasoning.is_empty() {
                    None
                } else {
                    Some(reasoning)
                },
                tool_calls: tool_calls.clone(),
            };

            self.push(pong, events);

            if tool_calls.is_empty() {
                return self.end(TurnOutcome::Success, events, steps);
            }

            let mut fatal: Option<String> = None;

            for call in &tool_calls {
                let start = std::time::Instant::now();

                let (content, is_error, display) = if fatal.is_some() {
                    (
                        "Not run: the turn ended because of an error.".to_string(),
                        true,
                        None,
                    )
                } else {
                    match self
                        .execute_call(call, &finish, events, approver, &cancel)
                        .await
                    {
                        CallResult::Done {
                            content,
                            is_error,
                            display,
                        } => (content, is_error, display),
                        CallResult::Fatal { err, content } => {
                            fatal = Some(err);
                            (content, true, None)
                        }
                    }
                };

                self.push(
                    Message::ToolResult {
                        call_id: call.id.clone(),
                        content: content.clone(),
                        is_error,
                    },
                    events,
                );
                let _ = events.send(AgentEvent::ToolResult {
                    id: call.id.clone(),
                    name: call.name.clone(),
                    result: content,
                    is_error,
                    time_elapsed: (start.elapsed().as_millis() as u64),
                    display,
                });
            }

            if let Some(message) = fatal {
                return self.end(
                    TurnOutcome::Failure {
                        kind: "tool".into(),
                        message,
                    },
                    events,
                    steps,
                );
            }
        }
    }
}
