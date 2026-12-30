mod probe;
pub(crate) use probe::{ProbeSignal, event_type};
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub(crate) const PROVIDER: &str = "openai";
const MODELS: [&str; 2] = ["gpt-6.3-astra", "gpt-6.2-astra"];
const HOUR_MS: u64 = 3_600_000;
const TOP_P_TOLERANCE: f64 = 0.002;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum TopPSignal {
    Normal,
    Abnormal,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Account {
    abnormal_streak: u64,
    last_normal_ms: Option<u64>,
    last_abnormal_ms: Option<u64>,
    abnormal_since_ms: Option<u64>,
    last_top_p: Option<f64>,
    last_model: String,
    last_checked_ms: u64,
    fingerprint_model: Option<String>,
    fingerprint_degraded: Option<bool>,
    fingerprint_at_ms: Option<u64>,
}

impl Account {
    fn recent_abnormal(&self, now: u64) -> bool {
        self.last_abnormal_ms
            .is_some_and(|last| now <= last + HOUR_MS)
    }

    pub(crate) fn status(&self, now: u64) -> &'static str {
        if self.fingerprint_degraded == Some(true) {
            "degraded"
        } else if self.abnormal_streak >= 3 {
            "abnormal"
        } else if self.recent_abnormal(now) {
            "suspect"
        } else {
            "ok"
        }
    }

    pub(crate) fn record_top_p(&mut self, model: &str, top_p: f64, signal: TopPSignal, now: u64) {
        self.last_checked_ms = now;
        model.clone_into(&mut self.last_model);
        self.last_top_p = Some(round_top_p(top_p));
        match signal {
            TopPSignal::Normal => {
                self.abnormal_streak = 0;
                self.last_normal_ms = Some(now);
            }
            TopPSignal::Abnormal => {
                if !self.recent_abnormal(now) {
                    self.abnormal_since_ms = Some(now);
                }
                self.abnormal_streak += 1;
                self.last_abnormal_ms = Some(now);
            }
        }
    }

    pub(crate) fn record_fingerprint(&mut self, predicted_model: &str, degraded: bool, now: u64) {
        self.fingerprint_model = Some(predicted_model.to_owned());
        self.fingerprint_degraded = Some(degraded);
        self.fingerprint_at_ms = Some(now);
        if !degraded {
            self.abnormal_streak = 0;
            self.last_abnormal_ms = None;
            self.abnormal_since_ms = None;
        }
    }
}

pub(crate) fn normalize_model(model: &str) -> &str {
    let model = model.trim().split(':').next().unwrap_or_default();
    let model = match model.split_at_checked("openai/".len()) {
        Some((prefix, rest)) if prefix.eq_ignore_ascii_case("openai/") => rest,
        _ => model,
    };
    match model.split_at_checked(model.len().saturating_sub("-fast".len())) {
        Some((rest, suffix)) if suffix.eq_ignore_ascii_case("-fast") => rest,
        _ => model,
    }
}

pub(crate) fn watched(model: Option<&str>) -> Option<&'static str> {
    let id = normalize_model(model?);
    MODELS
        .into_iter()
        .find(|name| name.eq_ignore_ascii_case(id))
}

pub(crate) fn round_top_p(value: f64) -> f64 {
    (value * 10_000.0).round() / 10_000.0
}

pub(crate) fn classify_top_p(value: f64) -> Option<TopPSignal> {
    if !value.is_finite() {
        return None;
    }
    if (value - 0.98).abs() < TOP_P_TOLERANCE {
        Some(TopPSignal::Abnormal)
    } else if (value - 1.0).abs() < TOP_P_TOLERANCE {
        Some(TopPSignal::Normal)
    } else {
        None
    }
}

#[derive(Default, Deserialize)]
struct NestedTopP {
    #[serde(default)]
    top_p: Option<Value>,
}

#[derive(Deserialize)]
struct RequestTopP {
    #[serde(default)]
    top_p: Option<Value>,
    #[serde(default)]
    response: Option<NestedTopP>,
}

pub(crate) fn explicit_top_p(body: &[u8]) -> bool {
    if !body.windows(5).any(|window| window == b"top_p") {
        return false;
    }
    match serde_json::from_slice::<RequestTopP>(body) {
        Ok(params) => {
            params.top_p.is_some_and(|value| !value.is_null())
                || params
                    .response
                    .and_then(|response| response.top_p)
                    .is_some_and(|value| !value.is_null())
        }
        Err(_) => true,
    }
}

pub(crate) fn extract_top_p(name: Option<&str>, data: &Value) -> Option<f64> {
    let kind = data.get("type").and_then(Value::as_str).or(name);
    if !matches!(
        kind,
        None | Some(
            "response"
                | "response.created"
                | "response.in_progress"
                | "response.completed"
                | "response.done"
        )
    ) {
        return None;
    }
    let response = match (kind, data.get("response")) {
        (_, Some(response)) => response,
        (None | Some("response"), None) => data,
        _ => return None,
    };
    response
        .get("top_p")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite())
}

pub(crate) fn extract_top_p_bytes(raw: &[u8]) -> Option<f64> {
    if !raw.windows(5).any(|window| window == b"top_p") {
        return None;
    }
    let text = std::str::from_utf8(raw).ok()?.trim();
    if text.starts_with('{') {
        let data: Value = serde_json::from_str(text).ok()?;
        return extract_top_p(None, &data);
    }
    let event = text
        .lines()
        .find_map(|line| line.strip_prefix("event:").map(str::trim));
    let mut json_lines = String::new();
    for line in text.lines() {
        if let Some(payload) = line.strip_prefix("data:") {
            if !json_lines.is_empty() {
                json_lines.push('\n');
            }
            json_lines.push_str(payload.trim_start());
        }
    }
    if json_lines.is_empty() {
        return None;
    }
    let data: Value = serde_json::from_str(&json_lines).ok()?;
    extract_top_p(event, &data)
}
