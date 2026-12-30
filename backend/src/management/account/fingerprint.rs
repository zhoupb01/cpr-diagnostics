//! 对固定账号串行执行数字指纹采样并用离线 lmfpd 指纹库判别是否降智

use super::probe::{DEADLINE_SECS, execute_once};
use crate::account::{
    fingerprint::{self, Verdict},
    health::Health,
    host_calls,
    marker::TopPSignal,
};
use gateway_plugin_sdk::{
    call::host::{ModelExecuteRequest, ModelOperation},
    client::HostClient,
};
use lmfpd::Output as FingerprintOutput;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::time::{Duration, Instant};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct FingerprintRequest {
    client_key_id: String,
    account_id: String,
    model: String,
    rounds: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SampleRow {
    round: usize,
    expected_count: u64,
    parsed_count: usize,
    minimum_count: usize,
    accepted: bool,
    first_token_ms: Option<u128>,
    total_ms: u128,
    output: String,
    raw_response: Option<Value>,
    error: Option<String>,
}

pub(super) async fn run(
    host: &HostClient,
    health: &Health,
    request: FingerprintRequest,
) -> Result<Value, super::ApiError> {
    let FingerprintRequest {
        client_key_id,
        account_id,
        model,
        rounds,
    } = request;
    if client_key_id.is_empty() || account_id.is_empty() || model.is_empty() {
        return Err((400, "Key、账号和模型不能为空".into()));
    }
    if !matches!(rounds, 1 | 3) {
        return Err((400, "采样轮数只能是 1 或 3".into()));
    }
    fingerprint::detector().map_err(|error| (500, format!("指纹库加载失败：{error}")))?;
    let challenges = fingerprint::challenges(rounds).map_err(|error| (500, error))?;

    let start = Instant::now();
    let deadline = start + Duration::from_secs(DEADLINE_SECS);
    let mut sent = false;
    let mut observed_top_p: Option<f64> = None;
    let mut observed_signal: Option<(&'static str, f64, TopPSignal)> = None;
    let mut samples = Vec::with_capacity(rounds);
    let mut outputs = Vec::with_capacity(rounds);
    let mut accepted_rounds = 0_usize;
    let mut first_error: Option<String> = None;

    for (index, challenge) in challenges.into_iter().enumerate() {
        let round = index + 1;
        let minimum_count = fingerprint::minimum_numbers(challenge.expected_count);
        if Instant::now() >= deadline {
            let message = "超过 170 秒没有结束".to_owned();
            if first_error.is_none() {
                first_error = Some(message.clone());
            }
            samples.push(SampleRow {
                round,
                expected_count: challenge.expected_count,
                parsed_count: 0,
                minimum_count,
                accepted: false,
                first_token_ms: None,
                total_ms: 0,
                output: String::new(),
                raw_response: None,
                error: Some(message),
            });
            break;
        }
        let body = json!({
            "model": model,
            "input": challenge.prompt,
            "reasoning": { "effort": "low" },
            "stream": true,
        })
        .to_string()
        .into_bytes();
        let execute = ModelExecuteRequest {
            client_key_id: Some(client_key_id.clone()),
            account_id: Some(account_id.clone()),
            model: model.clone(),
            protocol: host_calls::PROTOCOL.into(),
            operation: ModelOperation::Generate,
            provider: None,
            previous_response_id: None,
        };
        let execution = execute_once(host, execute, body, deadline).await;
        sent |= execution.sent;
        if observed_top_p.is_none() {
            observed_top_p = execution.signal.top_p();
        }
        if observed_signal.is_none() {
            observed_signal = execution.signal.signal();
        }
        let clean = if execution.error.is_some() {
            execution
                .text
                .trim_end_matches(|ch: char| ch.is_ascii_digit())
        } else {
            execution.text.as_str()
        };
        let parsed_count = fingerprint::parse_count(clean);
        let accepted = parsed_count >= minimum_count;
        if accepted {
            accepted_rounds += 1;
        }
        let failed = execution.error.is_some();
        if first_error.is_none() {
            first_error.clone_from(&execution.error);
        }
        outputs.push(FingerprintOutput {
            text: clean.to_owned(),
            expected_count: challenge.expected_count,
        });
        samples.push(SampleRow {
            round,
            expected_count: challenge.expected_count,
            parsed_count,
            minimum_count,
            accepted,
            first_token_ms: execution.first_token_ms,
            total_ms: execution.total_ms,
            output: execution.text,
            raw_response: execution.raw_response,
            error: execution.error,
        });
        if failed && !accepted {
            break;
        }
    }

    let total_ms = start.elapsed().as_millis();
    if sent {
        health.used_now(&account_id);
    }
    let top_p_signal = observed_signal.map(|(watched, top_p, signal)| {
        health.record_top_p(&account_id, watched, top_p, signal);
        signal
    });

    if accepted_rounds == 0 {
        let verdict = if first_error.is_some() {
            "failed"
        } else {
            "inconclusive"
        };
        return Ok(json!({
            "accountId": account_id,
            "verdict": verdict,
            "prediction": Value::Null,
            "probability": Value::Null,
            "validRounds": 0,
            "requestedRounds": rounds,
            "totalMs": total_ms,
            "topP": observed_top_p,
            "topPSignal": top_p_signal,
            "candidates": [],
            "samples": samples,
            "error": first_error,
        }));
    }

    let evaluation = fingerprint::evaluate(&model, &outputs).map_err(|error| (500, error))?;
    if let Some(prediction) = evaluation.prediction.as_deref() {
        match evaluation.verdict {
            Verdict::Degraded => health.record_fingerprint(&account_id, prediction, true),
            Verdict::Normal => health.record_fingerprint(&account_id, prediction, false),
            Verdict::Inconclusive => (),
        }
    }
    Ok(json!({
        "accountId": account_id,
        "verdict": evaluation.verdict,
        "prediction": evaluation.prediction,
        "probability": evaluation.probability,
        "validRounds": evaluation.valid_rounds,
        "requestedRounds": rounds,
        "totalMs": total_ms,
        "topP": observed_top_p,
        "topPSignal": top_p_signal,
        "candidates": evaluation.candidates,
        "samples": samples,
        "error": Value::Null,
    }))
}
