use super::{Peer, next_read, open_stream, used_result};
use gateway_plugin_sdk::call::{
    host::ModelEventBatch,
    model::{CanonicalEvent, ExecutionEvent, WireEvent, WirePayload},
};
use serde_json::{Value, json};

fn started(model: &str) -> ExecutionEvent {
    ExecutionEvent::canonical(CanonicalEvent::Started {
        id: "r".into(),
        model: Some(model.into()),
    })
}

fn wire(payload: WirePayload) -> ExecutionEvent {
    ExecutionEvent::wire(WireEvent {
        protocol: "openai".into(),
        payload,
    })
}

fn http(data: Value) -> ExecutionEvent {
    wire(WirePayload::Json {
        event: None,
        data,
        id: None,
        retry: None,
        raw_sse: None,
    })
}

fn websocket(data: Value) -> ExecutionEvent {
    wire(WirePayload::WebSocket {
        event: data["type"].as_str().map(str::to_owned),
        message: serde_json::to_vec(&data).unwrap(),
        data: Some(data),
    })
}

async fn finish(peer: &mut Peer, events: Vec<ExecutionEvent>) {
    let id = next_read(peer).await;
    peer.answer(
        id,
        json!({"events":events.len(),"end":true}),
        ModelEventBatch { events }.encode().unwrap(),
    )
    .await;
}

fn model_like_numbers(seed: u64, count: usize) -> String {
    let mut state = seed;
    let mut items = Vec::with_capacity(count);
    for index in 0..count {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let offset = (state >> 33) % 120;
        let value = if index % 2 == 0 {
            1 + offset
        } else {
            235 + offset
        };
        items.push(value.to_string());
    }
    items.join(", ")
}

#[tokio::test]
async fn probe_captures_astra_top_p_on_both_http_and_websocket_and_ignores_non_astra() {
    for (event, expected_top_p, expected_signal, records_health) in [
        (
            http(json!({"type":"response.completed","response":{"model":"gpt-6.3-astra","top_p":0.98}})),
            json!(0.98),
            json!("abnormal"),
            true,
        ),
        (
            websocket(json!({"type":"response.created","response":{"model":"gpt-6.2-astra","top_p":1.0}})),
            json!(1.0),
            json!("normal"),
            true,
        ),
        (
            http(json!({"type":"response.completed","response":{"model":"gpt-6.2-sol","top_p":0.98}})),
            json!(0.98),
            Value::Null,
            false,
        ),
    ] {
        let mut peer = Peer::start().await;
        open_stream(&mut peer).await;
        finish(&mut peer, vec![event]).await;
        if records_health {
            peer.save_state(Value::Null, 1).await;
        }
        let body = used_result(&mut peer).await.1;
        assert_eq!(body["topP"], expected_top_p);
        assert_eq!(body["topPSignal"], expected_signal);
        peer.api("GET", "api/health", None).await;
        let health = peer.api_result().await.1;
        assert_eq!(
            health["accounts"].as_array().unwrap().len(),
            usize::from(records_health)
        );
    }
}

#[tokio::test]
async fn fingerprint_runs_three_rounds_scores_offline_and_persists_health() {
    let mut peer = Peer::start().await;
    peer.api(
        "POST",
        "api/fingerprint",
        Some(json!({
            "clientKeyId": "key2",
            "accountId": "acct8",
            "model": "gpt-6.3-astra",
            "rounds": 3,
        })),
    )
    .await;

    for round in 1..=3_u64 {
        let (exec_id, params, payload) = peer.callback("host.model.execute_stream").await;
        assert_eq!(
            params,
            json!({"client_key_id":"key2","account_id":"acct8","model":"gpt-6.3-astra","protocol":"openai","operation":"generate"})
        );
        let body: Value = serde_json::from_slice(&payload).unwrap();
        assert_eq!(body["reasoning"], json!({"effort":"low"}));
        assert_eq!(body["stream"], json!(true));
        peer.answer(exec_id, json!({"request_id":format!("r{round}"),"stream":"s8"}), vec![])
            .await;
        let numbers = model_like_numbers(round * 97 + 13, 332);
        finish(
            &mut peer,
            vec![
                started("gpt-6.3-astra"),
                http(json!({"type":"response.created","response":{"model":"gpt-6.3-astra","top_p":1.0}})),
                http(json!({"type":"response.output_text.delta","delta":numbers})),
                http(json!({"type":"response.completed","response":{"model":"gpt-6.3-astra","top_p":1.0}})),
            ],
        )
        .await;
    }

    let saved = peer.save_state(Value::Null, 1).await;
    let (status, body) = used_result(&mut peer).await;
    assert_eq!(status, 200);
    assert_eq!(body["accountId"], "acct8");
    assert_eq!(body["requestedRounds"], 3);
    assert_eq!(body["validRounds"], 3);
    assert_eq!(body["topP"], 1.0);
    assert_eq!(body["topPSignal"], "normal");
    assert_eq!(body["samples"].as_array().unwrap().len(), 3);
    assert!(body["samples"].as_array().unwrap().iter().all(|s| s["accepted"] == true));
    assert_eq!(body["candidates"].as_array().unwrap().len(), 5);
    assert!(body["prediction"].as_str().is_some_and(|s| !s.is_empty()));
    assert!(body["probability"].as_f64().is_some());
    assert!(matches!(
        body["verdict"].as_str(),
        Some("normal" | "degraded" | "inconclusive")
    ));
    assert_eq!(saved["value"]["acct8"]["lastTopP"], 1.0);
}

#[tokio::test]
async fn fingerprint_supports_single_round_and_stops_early_on_upstream_error() {
    // 单轮模式只发 1 次请求，返回排名（无 calibrated probability）
    let mut peer = Peer::start().await;
    peer.api(
        "POST",
        "api/fingerprint",
        Some(json!({
            "clientKeyId": "k",
            "accountId": "acct8",
            "model": "gpt-6.2-sol",
            "rounds": 1,
        })),
    )
    .await;
    let (exec_id, _, _) = peer.callback("host.model.execute_stream").await;
    peer.answer(exec_id, json!({"request_id":"r1","stream":"s8"}), vec![])
        .await;
    finish(
        &mut peer,
        vec![http(json!({"type":"response.output_text.delta","delta":model_like_numbers(7, 332)}))],
    )
    .await;
    peer.save_state(Value::Null, 1).await;
    let (status, body) = used_result(&mut peer).await;
    assert_eq!(status, 200);
    assert_eq!(body["validRounds"], 1);
    assert!(body["probability"].is_null());
    assert!(matches!(body["verdict"].as_str(), Some("normal" | "degraded")));

    // 第 1 轮报错时立刻停止，不再发第 2、3 轮
    let mut failed_peer = Peer::start().await;
    failed_peer
        .api(
            "POST",
            "api/fingerprint",
            Some(json!({
                "clientKeyId": "k",
                "accountId": "acct8",
                "model": "gpt-6.3-astra",
                "rounds": 3,
            })),
        )
        .await;
    let (exec_id, _, _) = failed_peer.callback("host.model.execute_stream").await;
    failed_peer
        .answer(exec_id, json!({"request_id":"r1","stream":"s8"}), vec![])
        .await;
    let read_id = next_read(&mut failed_peer).await;
    let err = json!({"type":"error","error":{"message":"Our servers are currently overloaded.","code":"server_is_overloaded"}});
    failed_peer
        .answer(
            read_id,
            json!({"events":1,"end":false}),
            ModelEventBatch {
                events: vec![http(err)],
            }
            .encode()
            .unwrap(),
        )
        .await;
    let (close_id, _, _) = failed_peer.callback("host.model.stream_close").await;
    failed_peer.answer(close_id, json!({}), vec![]).await;
    let (status, body) = used_result(&mut failed_peer).await;
    assert_eq!(status, 200);
    assert_eq!(body["verdict"], "failed");
    assert_eq!(body["samples"].as_array().unwrap().len(), 1);
    assert_eq!(body["error"], "Our servers are currently overloaded.");
}

#[tokio::test]
async fn fingerprint_returns_inconclusive_on_short_reply_without_mutating_health() {
    let mut peer = Peer::start().await;
    peer.api(
        "POST",
        "api/fingerprint",
        Some(json!({
            "clientKeyId": "k",
            "accountId": "acct8",
            "model": "gpt-6.2-sol",
            "rounds": 1,
        })),
    )
    .await;
    let (exec_id, _, _) = peer.callback("host.model.execute_stream").await;
    peer.answer(exec_id, json!({"request_id":"r1","stream":"s8"}), vec![])
        .await;
    finish(
        &mut peer,
        vec![http(json!({"type":"response.output_text.delta","delta":"1, 2, 3"}))],
    )
    .await;
    let (status, body) = used_result(&mut peer).await;
    assert_eq!(status, 200);
    assert_eq!(body["verdict"], "inconclusive");
    assert_eq!(body["validRounds"], 0);
    assert_eq!(body["samples"][0]["accepted"], false);
    peer.api("GET", "api/health", None).await;
    assert_eq!(peer.api_result().await.1["accounts"], json!([]));
}
