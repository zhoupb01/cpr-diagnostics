use super::support::Peer;
use gateway_plugin_sdk::{ErrorCode, Frame, Message, PluginFault, Stage};
use serde_json::{Value, json};

const ASTRA: &str = "gpt-6.3-astra";
const ASTRA_PREV: &str = "gpt-6.2-astra";
const SOL: &str = "gpt-6.2-sol";

async fn begin_attempt(peer: &mut Peer, head: Value, body: Vec<u8>) -> u64 {
    let mut params = json!({
        "mount":"attempt","attempt_index":1,"provider":"openai","model":ASTRA,"account_id":"acct_x",
        "body_omitted":false,"settings_sources":null,"request_id":"request","client_key_id":"k",
        "account_group_ids":[],"operation":"generate","protocol":"openai",
        "endpoint":"/v1/responses","transport":"http_sse","account_relation":"unknown"
    });
    params
        .as_object_mut()
        .unwrap()
        .extend(head.as_object().unwrap().clone());
    peer.start_call("middleware.handle", Stage::Attempt, params, body)
        .await;
    let (id, next_params, payload) = peer.callback("host.middleware.next").await;
    assert_eq!(next_params, json!({"body":"preserve","header_mutations":[]}));
    assert!(payload.is_empty());
    id
}

async fn pass_through(peer: &mut Peer, next: u64, metadata: Value, status: u16) {
    let body = json!({"handle":"opaque","framing":"sse_event"});
    let mut response = json!({
        "response":"original","protocol":"openai","status":status,"headers":[],"body":body
    });
    if !metadata.is_null() {
        response["metadata"] = metadata;
    }
    peer.answer(next, response, vec![]).await;
    let Message::Result { result, .. } = peer.receive().await.message else {
        unreachable!()
    };
    assert_eq!(
        result,
        json!({"response":"original","header_mutations":[],
        "body":{"kind":"pass_through","body":body}})
    );
    assert!(matches!(
        peer.receive().await.message,
        Message::End { error: None, .. }
    ));
}

async fn inspect_attempt(
    peer: &mut Peer,
    request_id: &str,
    index: u32,
    model: &str,
    frames: Vec<Vec<u8>>,
) {
    let next = begin_attempt(
        peer,
        json!({"request_id":request_id,"attempt_index":index,"model":model}),
        br#"{"model":"gpt-6.3-astra","input":"hi"}"#.to_vec(),
    )
    .await;
    let metadata = json!({
        "provider":"openai","provider_account_id":"acct_x","transport":"http_sse","upstream_model":model
    });
    peer.answer(
        next,
        json!({
            "response":"original","protocol":"openai","status":200,"headers":[],
            "body":{"handle":"opaque","framing":"sse_event"},
            "metadata":metadata
        }),
        vec![],
    )
    .await;
    let Message::Result { result, .. } = peer.receive().await.message else {
        unreachable!()
    };
    assert_eq!(
        result,
        json!({"response":"original","header_mutations":[],
        "body":{"kind":"stream","framing":"sse_event"}})
    );
    let total = frames.len();
    for (i, payload) in frames.into_iter().enumerate() {
        let (read_id, read_params, _) = peer.callback("host.middleware.body_read").await;
        assert_eq!(read_params["handle"], "opaque");
        let source_id = (i + 1) as u64;
        let terminal = i + 1 == total;
        peer.answer(
            read_id,
            json!({"framing":"sse_event","eof":false,"terminal":terminal,"source_id":source_id}),
            payload,
        )
        .await;
        let chunk = peer.receive().await;
        assert!(matches!(chunk.message, Message::Stream { .. }));
    }
    let (eof_id, _, _) = peer.callback("host.middleware.body_read").await;
    peer.answer(
        eof_id,
        json!({"framing":"sse_event","eof":true,"terminal":false,"source_id":0}),
        vec![],
    )
    .await;
    assert!(matches!(
        peer.receive().await.message,
        Message::End { error: None, .. }
    ));
}

async fn completed(
    peer: &mut Peer,
    request_id: &str,
    provider: &str,
    outcome: &str,
    send_state: &str,
    at: u64,
) {
    let params = json!({
        "event":"request_completed","data":{
            "event_id":"e","request_id":request_id,"config_revision":1,"operation":"generate",
            "account_id":"acct_x","provider":provider,"upstream_model":ASTRA,"completed_at_ms":at,
            "terminal":{"outcome":outcome,"send_state":send_state,"attempt_count":1,"client_status_code":200},
            "usage":{}
        }
    });
    peer.start_call("observer.observe", Stage::Observation, params, vec![])
        .await;
}

#[tokio::test]
async fn state_migration_clears_v1_marker_health_and_rejects_unsupported_versions() {
    let mut peer = Peer::cold().await;
    let payload = serde_json::to_vec(&json!({
        "namespace": "marker_health",
        "from_schema_version": 1,
        "to_schema_version": 2,
        "records": [{"key": "accounts", "value": {"acct_x": {"missStreak": 2}}, "version": 5}]
    }))
    .unwrap();
    let frame = peer
        .call(
            "plugin.state.migrate",
            Stage::Configuration,
            json!({}),
            payload,
        )
        .await;
    let result: Value = serde_json::from_slice(&frame.payload).unwrap();
    assert_eq!(result, json!({"changes":[{"action":"delete","key":"accounts"}]}));

    let bad = serde_json::to_vec(&json!({
        "namespace": "last_used",
        "from_schema_version": 1,
        "to_schema_version": 2,
        "records": []
    }))
    .unwrap();
    peer.start_call("plugin.state.migrate", Stage::Configuration, json!({}), bad)
        .await;
    let Message::Error { error, .. } = peer.receive().await.message else {
        panic!("预期迁移版本拒绝")
    };
    assert_eq!(error.code, ErrorCode::InvalidInput);
}

#[tokio::test]
async fn passive_top_p_tracks_suspect_abnormal_and_recovery_across_sse_and_json() {
    let mut peer = Peer::start().await;
    inspect_attempt(
        &mut peer,
        "req-1",
        1,
        ASTRA,
        vec![
            b"event: response.created\ndata: {\"response\":{\"top_p\":1.0}}\n\n".to_vec(),
            b"event: response.output_text.delta\ndata: {\"delta\":\"ok\"}\n\n".to_vec(),
        ],
    )
    .await;
    completed(&mut peer, "req-1", "openai", "succeeded", "sent", 100).await;
    peer.save_state(Value::Null, 1).await;
    peer.save_to("last_used", Value::Null, 1).await;
    peer.result().await;

    peer.api("GET", "api/health", None).await;
    let row = &peer.api_result().await.1["accounts"][0];
    assert_eq!(row["accountId"], "acct_x");
    assert_eq!(row["status"], "ok");
    assert_eq!(row["lastTopP"], 1.0);
    assert_eq!(row["abnormalStreak"], 0);

    // 连续 3 次 0.98 依次进入 suspect -> suspect -> abnormal
    for step in 1..=3_u32 {
        let req = format!("req-ab-{step}");
        inspect_attempt(
            &mut peer,
            &req,
            1,
            ASTRA_PREV,
            vec![br#"{"type":"response.completed","response":{"top_p":0.9808}}"#.to_vec()],
        )
        .await;
        completed(
            &mut peer,
            &req,
            "openai",
            "succeeded",
            "sent",
            100 + u64::from(step),
        )
        .await;
        if step == 1 {
            peer.save_state(json!(1), 2).await;
        } else if step == 3 {
            peer.save_state(json!(2), 3).await;
        }
        peer.result().await;
    }

    peer.api("GET", "api/health", None).await;
    let row = &peer.api_result().await.1["accounts"][0];
    assert_eq!(row["status"], "abnormal");
    assert_eq!(row["abnormalStreak"], 3);
    assert_eq!(row["lastTopP"], 0.9808);
    assert_eq!(row["lastModel"], ASTRA_PREV);
}

#[tokio::test]
async fn non_astra_explicit_top_p_internal_and_failed_requests_are_ignored() {
    let mut peer = Peer::start().await;
    // 非 Astra 模型、其他厂商、显式传 top_p、内部调用、非 generate 都直接透传
    for (head, body, upstream) in [
        (
            json!({"model":SOL}),
            br#"{"model":"gpt-6.2-sol","input":"hi"}"#.to_vec(),
            SOL,
        ),
        (
            json!({"provider":"xai","model":ASTRA}),
            br#"{"model":"gpt-6.3-astra","input":"hi"}"#.to_vec(),
            ASTRA,
        ),
        (
            json!({"operation":"search","model":ASTRA}),
            br#"{"model":"gpt-6.3-astra","input":"hi"}"#.to_vec(),
            ASTRA,
        ),
        (
            json!({"transport":"internal","model":ASTRA}),
            br#"{"model":"gpt-6.3-astra","input":"hi"}"#.to_vec(),
            ASTRA,
        ),
        (
            json!({"model":ASTRA}),
            br#"{"model":"gpt-6.3-astra","top_p":0.98,"input":"hi"}"#.to_vec(),
            ASTRA,
        ),
        (
            json!({"model":ASTRA,"body_omitted":true}),
            vec![],
            ASTRA,
        ),
    ] {
        let next = begin_attempt(&mut peer, head, body).await;
        let metadata = json!({
            "provider":"openai","provider_account_id":"acct_x","transport":"http_sse","upstream_model":upstream
        });
        pass_through(&mut peer, next, metadata, 200).await;
    }

    // 采集到 top_p=0.98 但最终 RequestCompleted 失败，不入账
    inspect_attempt(
        &mut peer,
        "req-fail",
        1,
        ASTRA,
        vec![br#"{"type":"response.created","response":{"top_p":0.98}}"#.to_vec()],
    )
    .await;
    completed(&mut peer, "req-fail", "openai", "failed", "sent", 50).await;
    peer.save_to("last_used", Value::Null, 1).await;
    peer.result().await;

    peer.api("GET", "api/health", None).await;
    assert_eq!(
        peer.api_result().await.1,
        json!({"accounts":[],"lastUsedMs":{"acct_x":50}})
    );
}

#[tokio::test]
async fn restart_restores_saved_accounts_and_handles_save_conflicts() {
    let mut peer = Peer::cold().await;
    inspect_attempt(
        &mut peer,
        "req-r",
        1,
        ASTRA,
        vec![br#"{"type":"response.created","response":{"top_p":0.98}}"#.to_vec()],
    )
    .await;
    completed(&mut peer, "req-r", "openai", "succeeded", "sent", 80).await;
    peer.load_state(Value::Null).await;
    let saved_health = peer.save_state(Value::Null, 1).await;
    let saved_used = peer.save_to("last_used", Value::Null, 1).await;
    peer.result().await;

    let mut restarted = Peer::cold().await;
    restarted.api("GET", "api/health", None).await;
    restarted.load_from("marker_health", saved_health).await;
    restarted.load_from("last_used", saved_used).await;
    let body = restarted.api_result().await.1;
    assert_eq!(body["accounts"][0]["status"], "suspect");
    assert_eq!(body["accounts"][0]["lastTopP"], 0.98);
    assert_eq!(body["lastUsedMs"], json!({"acct_x":80}));

    // 冲突后重新加载版本号并成功落盘
    inspect_attempt(
        &mut restarted,
        "req-c1",
        1,
        ASTRA,
        vec![br#"{"type":"response.created","response":{"top_p":1.0}}"#.to_vec()],
    )
    .await;
    completed(&mut restarted, "req-c1", "openai", "succeeded", "sent", 90).await;
    let (id, _, _) = restarted.callback("host.state.put").await;
    restarted
        .send(Frame::control(Message::Error {
            id,
            error: PluginFault::new(ErrorCode::Conflict, "version"),
        }))
        .await;
    restarted
        .load_from("marker_health", json!({"version":7,"schema_version":2,"value":{}}))
        .await;
    restarted.save_to("last_used", json!(1), 2).await;
    restarted.result().await;
}

#[tokio::test]
async fn next_fault_is_returned_with_all_details() {
    use gateway_plugin_sdk::SendState;
    let mut peer = Peer::cold().await;
    let id = begin_attempt(&mut peer, json!({"model":SOL}), vec![]).await;
    let fault = PluginFault {
        code: ErrorCode::Upstream,
        message: "busy".into(),
        send_state: SendState::Sent,
        http_status: Some(503),
        details: Some(json!({"code":"server_is_overloaded"})),
        response: None,
    };
    peer.send(Frame::control(Message::Error {
        id,
        error: fault.clone(),
    }))
    .await;
    let Message::Error { error, .. } = peer.receive().await.message else {
        panic!("预期上游错误")
    };
    assert_eq!(error, fault);
}

#[tokio::test]
async fn any_sent_openai_request_updates_last_used_and_ignores_websocket_events() {
    let mut peer = Peer::start().await;
    completed(&mut peer, "r1", "openai", "failed", "not_sent", 50).await;
    peer.result().await;
    completed(&mut peer, "r2", "xai", "failed", "sent", 60).await;
    peer.result().await;
    completed(&mut peer, "r3", "openai", "failed", "sent", 80).await;
    let saved = peer.save_to("last_used", Value::Null, 1).await;
    peer.result().await;
    assert_eq!(saved["value"], json!({"acct_x":80}));

    // WebSocketResponse 观察事件保持幂等无副作用
    peer.start_call(
        "observer.observe",
        Stage::Observation,
        json!({
            "event":"websocket_response","data":{
                "event_id":"e","request_id":"r","config_revision":1,"operation":"generate",
                "protocol":"openai","provider":"openai","attempt_index":1,"sequence":1,
                "payload_included":true,"requested_model":ASTRA,"account_id":"acct_x",
                "event_type":"codex.response.metadata"
            }
        }),
        b"{}".to_vec(),
    )
    .await;
    peer.result().await;
}
