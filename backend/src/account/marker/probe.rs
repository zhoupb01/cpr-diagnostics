//! 主动探针流里采集模型名与首个有效 top_p

use super::{TopPSignal, classify_top_p, extract_top_p, round_top_p, watched};
use gateway_plugin_sdk::call::model::{CanonicalEvent, ExecutionEvent, WirePayload};
use serde_json::Value;

pub(crate) fn event_type<'a>(name: Option<&'a str>, data: &'a Value) -> Option<&'a str> {
    data["type"].as_str().or(name)
}

#[derive(Default)]
pub(crate) struct ProbeSignal {
    requested_model: Option<String>,
    model: Option<String>,
    response_model: Option<String>,
    top_p: Option<f64>,
}

impl ProbeSignal {
    pub(crate) fn new(requested_model: impl Into<String>) -> Self {
        Self {
            requested_model: Some(requested_model.into()),
            ..Self::default()
        }
    }

    pub(crate) fn observe(&mut self, event: &ExecutionEvent) {
        for fact in &event.facts {
            if let CanonicalEvent::Started {
                model: Some(model), ..
            }
            | CanonicalEvent::Completed {
                model: Some(model), ..
            } = fact
            {
                self.model = Some(model.clone());
            }
        }
        if let Some(WirePayload::WebSocket {
            data: None,
            message,
            event,
        }) = event.wire.as_ref().map(|wire| &wire.payload)
            && let Ok(data) = serde_json::from_slice::<Value>(message)
        {
            self.wire(event_type(event.as_deref(), &data), &data);
        }
    }

    pub(crate) fn wire(&mut self, name: Option<&str>, data: &Value) {
        if let Some(model) = data["response"]["model"]
            .as_str()
            .or_else(|| data["model"].as_str())
        {
            self.response_model = Some(model.to_owned());
        }
        if self.top_p.is_none()
            && let Some(value) = extract_top_p(name, data)
        {
            self.top_p = Some(value);
        }
    }

    pub(crate) fn top_p(&self) -> Option<f64> {
        self.top_p.map(round_top_p)
    }

    pub(crate) fn signal(&self) -> Option<(&'static str, f64, TopPSignal)> {
        let model = self
            .model
            .as_deref()
            .and_then(|value| watched(Some(value)))
            .or_else(|| {
                self.response_model
                    .as_deref()
                    .and_then(|value| watched(Some(value)))
            })
            .or_else(|| {
                self.requested_model
                    .as_deref()
                    .and_then(|value| watched(Some(value)))
            })?;
        let top_p = self.top_p?;
        let signal = classify_top_p(top_p)?;
        Some((model, round_top_p(top_p), signal))
    }
}
