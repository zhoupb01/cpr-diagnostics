//! 对固定账号执行一次模型请求并测量文本返回时间与 top_p

use crate::account::{
    health::Health,
    host_calls,
    marker::{ProbeSignal, event_type},
};
use gateway_plugin_sdk::{
    PluginFault, SendState,
    call::{
        host::{ModelExecuteRequest, ModelOperation},
        model::{ExecutionEvent, WirePayload},
    },
    client::HostClient,
};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::time::{Duration, Instant, sleep_until, timeout};

pub(super) const DEADLINE_SECS: u64 = 170;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ProbeRequest {
    client_key_id: String,
    account_id: String,
    model: String,
    prompt: String,
    #[serde(default)]
    reasoning_effort: Option<String>,
}

pub(super) struct ExecutionOutput {
    pub(super) sent: bool,
    pub(super) signal: ProbeSignal,
    pub(super) text: String,
    pub(super) first_token_ms: Option<u128>,
    pub(super) total_ms: u128,
    pub(super) raw_response: Option<Value>,
    pub(super) error: Option<String>,
}

struct Output {
    sent: bool,
    signal: ProbeSignal,
    text: String,
    first_token_ms: Option<u128>,
    raw_response: Option<Value>,
}

impl Output {
    fn new(requested_model: String) -> Self {
        Self {
            sent: false,
            signal: ProbeSignal::new(requested_model),
            text: String::new(),
            first_token_ms: None,
            raw_response: None,
        }
    }

    fn fault(&mut self, fault: PluginFault) -> String {
        self.sent |= fault.send_state != SendState::NotSent;
        fault.message
    }

    fn record(&mut self, event: ExecutionEvent, start: Instant) -> Result<(), String> {
        self.sent = true;
        self.signal.observe(&event);
        let Some(wire) = event.wire else {
            return Ok(());
        };
        let (name, data) = match wire.payload {
            WirePayload::Json { event, data, .. }
            | WirePayload::WebSocket {
                event,
                data: Some(data),
                ..
            } => (event, data),
            _ => return Ok(()),
        };
        let name = event_type(name.as_deref(), &data);
        self.signal.wire(name, &data);
        match name {
            Some("response.output_text.delta") => {
                if let Some(delta) = data["delta"].as_str().filter(|s| !s.is_empty()) {
                    self.first_token_ms
                        .get_or_insert_with(|| start.elapsed().as_millis());
                    self.text.push_str(delta);
                }
            }
            Some("response.completed") | Some("response.incomplete") => {
                self.raw_response = Some(data);
            }
            Some("error") => {
                let message = data["message"]
                    .as_str()
                    .or_else(|| data["error"]["message"].as_str())
                    .unwrap_or("模型返回错误")
                    .to_owned();
                self.raw_response = Some(data);
                return Err(message);
            }
            Some("response.failed") => {
                let message = data["response"]["error"]["message"]
                    .as_str()
                    .unwrap_or("模型请求失败")
                    .to_owned();
                self.raw_response = Some(data);
                return Err(message);
            }
            _ => (),
        }
        Ok(())
    }
}

pub(super) async fn execute_once(
    host: &HostClient,
    execute: ModelExecuteRequest,
    body: Vec<u8>,
    deadline: Instant,
) -> ExecutionOutput {
    let mut output = Output::new(execute.model.clone());
    let mut stream = None;
    let start = Instant::now();
    let reading = async {
        let opened = host_calls::execute(host, execute, body)
            .await
            .map_err(|fault| output.fault(fault))?;
        let handle = stream.insert(opened.stream);
        loop {
            let (batch, end) = host_calls::read(host, handle)
                .await
                .map_err(|fault| output.fault(fault))?;
            for event in batch.events {
                output.record(event, start)?;
            }
            if end {
                return Ok::<(), String>(());
            }
        }
    };
    let result = tokio::select! {
        biased;
        _ = sleep_until(deadline) => Err("超过 170 秒没有结束".into()),
        result = reading => result,
    };
    let total_ms = start.elapsed().as_millis();
    if result.is_err()
        && let Some(handle) = stream
    {
        // 为管理页留出回包时间，父调用结束时宿主也会回收句柄
        let _ = timeout(Duration::from_secs(1), host_calls::close(host, handle)).await;
    }
    ExecutionOutput {
        sent: output.sent,
        signal: output.signal,
        text: output.text,
        first_token_ms: output.first_token_ms,
        total_ms,
        raw_response: output.raw_response,
        error: result.err(),
    }
}

pub(super) async fn run(
    host: &HostClient,
    health: &Health,
    request: ProbeRequest,
) -> Result<Value, super::ApiError> {
    let ProbeRequest {
        client_key_id,
        account_id,
        model,
        prompt,
        reasoning_effort,
    } = request;
    if client_key_id.is_empty() || account_id.is_empty() || model.is_empty() || prompt.is_empty() {
        return Err((400, "Key、账号、模型和题目不能为空".into()));
    }
    if reasoning_effort.as_deref() == Some("") {
        return Err((400, "请求正文或字段有误".into()));
    }
    let mut body = json!({"model":model,"input":prompt,"stream":true});
    if let Some(effort) = reasoning_effort {
        body["reasoning"] = json!({"effort": effort});
    }
    let execute = ModelExecuteRequest {
        client_key_id: Some(client_key_id),
        account_id: Some(account_id.clone()),
        model,
        protocol: host_calls::PROTOCOL.into(),
        operation: ModelOperation::Generate,
        provider: None,
        previous_response_id: None,
    };
    let deadline = Instant::now() + Duration::from_secs(DEADLINE_SECS);
    let output = execute_once(host, execute, body.to_string().into_bytes(), deadline).await;
    if output.sent {
        health.used_now(&account_id);
    }
    let top_p_signal = output.signal.signal().map(|(watched, top_p, signal)| {
        health.record_top_p(&account_id, watched, top_p, signal);
        signal
    });
    Ok(json!({
        "accountId": account_id,
        "firstTokenMs": output.first_token_ms,
        "totalMs": output.total_ms,
        "output": output.text,
        "rawResponse": output.raw_response,
        "error": output.error,
        "topP": output.signal.top_p(),
        "topPSignal": top_p_signal,
    }))
}
