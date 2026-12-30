use super::{
    health::Health,
    marker::{
        PROVIDER, TopPSignal, classify_top_p, explicit_top_p, extract_top_p_bytes, watched,
    },
};
use gateway_plugin_sdk::{
    PluginFault, SendState,
    call::{
        middleware::{MiddlewareMount, MiddlewareTransport},
        observation::{Event, RequestCompleted, RequestOutcome},
    },
    client::{Empty, HostClient, MiddlewareResponse, RequestCall, TypedCall, TypedReply},
};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

struct PendingAttempt {
    request: String,
    index: u32,
    account_id: String,
    model: &'static str,
    top_p: f64,
    signal: TopPSignal,
}

pub(crate) struct Listener {
    pub(crate) health: Health,
    attempts: Mutex<VecDeque<PendingAttempt>>,
}

impl Listener {
    pub(crate) fn new(now: fn() -> u64) -> Self {
        Self {
            health: Health::new(now),
            attempts: Mutex::default(),
        }
    }

    pub(crate) async fn middleware(
        self: Arc<Self>,
        call: RequestCall,
    ) -> Result<MiddlewareResponse, PluginFault> {
        match call.request.head.mount {
            MiddlewareMount::Attempt => self.attempt(call).await,
            _ => call.next.run(call.request).await,
        }
    }

    async fn attempt(
        self: Arc<Self>,
        call: RequestCall,
    ) -> Result<MiddlewareResponse, PluginFault> {
        let head = &call.request.head;
        if head.provider.as_deref() != Some(PROVIDER)
            || head.operation != "generate"
            || head.transport == MiddlewareTransport::Internal
        {
            return call.next.run(call.request).await;
        }
        let (Some(index), Some(account_id)) = (head.attempt_index, head.account_id.clone()) else {
            return call.next.run(call.request).await;
        };
        let explicit = head.body_omitted || explicit_top_p(&call.request.body);
        let request_id = head.request_id.clone();
        let req_model = head.model.clone();
        let mut response = call.next.run(call.request).await?;
        let model = response
            .metadata
            .as_deref()
            .and_then(|meta| watched(meta.upstream_model.as_deref()))
            .or_else(|| watched(req_model.as_deref()));
        let Some(model) = model else {
            return Ok(response);
        };
        if explicit || !(200..300).contains(&response.status) {
            return Ok(response);
        }
        let listener = Arc::clone(&self);
        let mut captured = false;
        response.body = response.body.inspect_frames(move |frame| {
            if captured {
                return;
            }
            let Some(top_p) = extract_top_p_bytes(&frame.payload) else {
                return;
            };
            captured = true;
            if let Some(signal) = classify_top_p(top_p) {
                let mut attempts = listener.attempts.lock().unwrap();
                if attempts.len() == 4096 {
                    attempts.pop_front();
                }
                attempts.push_back(PendingAttempt {
                    request: request_id.clone(),
                    index,
                    account_id: account_id.clone(),
                    model,
                    top_p,
                    signal,
                });
            }
        })?;
        Ok(response)
    }

    pub(crate) async fn observe(
        self: Arc<Self>,
        call: TypedCall<Event>,
    ) -> Result<TypedReply<Empty>, PluginFault> {
        match call.request {
            Event::RequestCompleted(event) => self.completed(&call.host, *event).await,
            Event::WebSocketResponse(_) => (),
        }
        Ok(TypedReply::new(Empty {}))
    }

    async fn completed(&self, host: &HostClient, event: RequestCompleted) {
        let pending = self.take_attempt(&event.request_id, event.terminal.attempt_count);
        if event.provider.as_deref() != Some(PROVIDER)
            || event.terminal.send_state == SendState::NotSent
        {
            return;
        }
        let Some(id) = event.account_id else {
            return;
        };
        self.health.load(host).await;
        self.health.used(&id, event.completed_at_ms);
        if let Some(attempt) = pending
            && attempt.account_id == id
            && event.operation == "generate"
            && event.terminal.outcome == RequestOutcome::Succeeded
            && event
                .terminal
                .client_status_code
                .is_none_or(|code| (200..300).contains(&code))
        {
            self.health
                .record_top_p(&id, attempt.model, attempt.top_p, attempt.signal);
        }
        self.health.save(host).await;
    }

    fn take_attempt(&self, request_id: &str, index: u32) -> Option<PendingAttempt> {
        let mut attempts = self.attempts.lock().unwrap();
        let position = attempts
            .iter()
            .rposition(|item| item.request == request_id && item.index == index)?;
        attempts.remove(position)
    }
}
