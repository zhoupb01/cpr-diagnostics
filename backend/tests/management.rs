//! 验证宿主看到的管理接口和页面资源

mod cache;
mod health;
mod probe;
mod support;

use gateway_plugin_sdk::Stage;
use serde_json::{Value, json};
use support::Peer;

#[tokio::test]
async fn models_are_listed_for_the_selected_key_and_protocol() {
    let mut peer = Peer::start().await;
    peer.api("POST", "api/models", Some(json!({"clientKeyId":"key-2"})))
        .await;
    let (id, params, payload) = peer.callback("host.models.list").await;
    assert_eq!(
        params,
        json!({"client_key_id":"key-2", "protocol":"openai", "client_version":concat!("cpr-diagnostics/", env!("CARGO_PKG_VERSION"))})
    );
    assert!(payload.is_empty());
    peer.answer(id, json!({"models":["m2","m1"]}), vec![]).await;
    assert_eq!(
        peer.api_result().await,
        (200, json!({"models":["m2","m1"]}))
    );
}

#[tokio::test]
async fn catalog_failures_return_the_host_message() {
    let mut peer = Peer::start().await;
    for (method, path, body, callback) in [
        ("GET", "api/options", None, "host.keys.list"),
        (
            "POST",
            "api/models",
            Some(json!({"clientKeyId":"k"})),
            "host.models.list",
        ),
    ] {
        peer.api(method, path, body).await;
        let (id, _, _) = peer.callback(callback).await;
        peer.reject(id, "access denied").await;
        assert_eq!(
            peer.api_result().await,
            (502, json!({"error":"读取宿主目录失败：access denied"}))
        );
    }
}

async fn answer_http_json(peer: &mut Peer, uri: &str, status: u16, handle: &str, body: Value) {
    let (id, params, payload) = peer.callback("host.http.dispatch").await;
    assert_eq!(params["method"], "GET");
    assert_eq!(params["uri"], uri);
    assert!(payload.is_empty());
    peer.answer(
        id,
        json!({
            "status": status,
            "version": "HTTP/1.1",
            "headers": [],
            "body": {"kind": "handle", "handle": handle},
            "response": null,
            "session": false,
        }),
        vec![],
    )
    .await;
    let (read_id, read_params, _) = peer.callback("host.http.body_read").await;
    assert_eq!(read_params["handle"], handle);
    peer.answer(
        read_id,
        json!({"eof": false, "trailers": null}),
        serde_json::to_vec(&body).unwrap(),
    )
    .await;
    let (eof_id, eof_params, _) = peer.callback("host.http.body_read").await;
    assert_eq!(eof_params["handle"], handle);
    peer.answer(eof_id, json!({"eof": true, "trailers": null}), vec![])
        .await;
}

#[tokio::test]
async fn options_follow_both_cursors_and_return_only_page_fields_in_host_order() {
    let mut peer = Peer::start().await;
    peer.api("GET", "api/options", None).await;
    for (cursor, next, key, enabled, group_ids) in [
        (None, Some("keys2"), "k2", false, vec!["g1"]),
        (Some("keys2"), None, "k1", true, vec![]),
    ] {
        let (id, params, _) = peer.callback("host.keys.list").await;
        assert_eq!(params["cursor"], json!(cursor));
        peer.answer(
            id,
            json!({"keys":[{"id":key,"name":"Key","enabled":enabled}],"next_cursor":next}),
            vec![],
        )
        .await;
        let (facts_id, facts_params, facts_payload) = peer.callback("host.data.keys.get").await;
        assert_eq!(facts_params, json!({}));
        assert_eq!(
            serde_json::from_slice::<Value>(&facts_payload).unwrap(),
            json!({"client_key_id": key})
        );
        peer.answer(
            facts_id,
            json!({}),
            serde_json::to_vec(&json!({
                "schema_version": 1,
                "client_key_id": key,
                "enabled": enabled,
                "group_ids": group_ids,
            }))
            .unwrap(),
        )
        .await;
    }
    for (cursor, next, account, mail, group_ids) in [
        (None, Some("accounts2"), "a2", None, vec!["g1", "g2"]),
        (Some("accounts2"), None, "a1", Some("demo@example.org"), vec![]),
    ] {
        let (id, _, payload) = peer.callback("host.data.accounts.list").await;
        let params: Value = serde_json::from_slice(&payload).unwrap();
        assert_eq!(
            params,
            json!({"cursor":cursor,"provider_id":null,"limit":200})
        );
        let page = json!({
            "schema_version": 1,
            "accounts": [{"account_id": account, "provider_id": "openai", "name": "账号", "email": mail,
                "group_ids": group_ids, "enabled": false, "updated_at_ms": 0}],
            "next_cursor": next,
        });
        peer.answer(id, json!({}), serde_json::to_vec(&page).unwrap())
            .await;
    }
    answer_http_json(
        &mut peer,
        "/api/admin/account-groups/options?page=1&pageSize=200",
        200,
        "g-page-1",
        json!({
            "code": 200,
            "message": "OK",
            "data": {
                "items": [{"id": "g1", "name": "主力池", "color": "#2563EBFF", "enabled": true}],
                "page": {"page": 1, "pageSize": 200, "total": 2, "totalPages": 2},
                "configRevision": 1,
            }
        }),
    )
    .await;
    answer_http_json(
        &mut peer,
        "/api/admin/account-groups/options?page=2&pageSize=200",
        200,
        "g-page-2",
        json!({
            "code": 200,
            "message": "OK",
            "data": {
                "items": [{"id": "g2", "name": "备用池", "color": "#D97706FF", "enabled": false}],
                "page": {"page": 2, "pageSize": 200, "total": 2, "totalPages": 2},
                "configRevision": 1,
            }
        }),
    )
    .await;
    assert_eq!(
        peer.api_result().await,
        (
            200,
            json!({
                "keys": [
                    {"id":"k2","name":"Key","enabled":false,"groupIds":["g1"]},
                    {"id":"k1","name":"Key","enabled":true,"groupIds":[]}
                ],
                "accounts": [
                    {"id":"a2","provider":"openai","name":"账号","email":null,"enabled":false,"groupIds":["g1","g2"]},
                    {"id":"a1","provider":"openai","name":"账号","email":"demo@example.org","enabled":false,"groupIds":[]}
                ],
                "groups": [
                    {"id":"g1","name":"主力池","color":"#2563EBFF","enabled":true},
                    {"id":"g2","name":"备用池","color":"#D97706FF","enabled":false}
                ]
            })
        )
    );
}

#[tokio::test]
async fn options_skip_deleted_keys_and_surface_group_http_errors() {
    let mut peer = Peer::start().await;
    peer.api("GET", "api/options", None).await;
    let (keys_id, _, _) = peer.callback("host.keys.list").await;
    peer.answer(
        keys_id,
        json!({"keys":[
            {"id":"gone","name":"已删 Key","enabled":true},
            {"id":"live","name":"正常 Key","enabled":true}
        ],"next_cursor":null}),
        vec![],
    )
    .await;
    let (gone_id, _, _) = peer.callback("host.data.keys.get").await;
    peer.reject(gone_id, "missing key").await;
    let (live_id, _, _) = peer.callback("host.data.keys.get").await;
    peer.answer(
        live_id,
        json!({}),
        serde_json::to_vec(&json!({
            "schema_version": 1,
            "client_key_id": "live",
            "enabled": true,
            "group_ids": [],
        }))
        .unwrap(),
    )
    .await;
    let (accounts_id, _, _) = peer.callback("host.data.accounts.list").await;
    peer.answer(
        accounts_id,
        json!({}),
        serde_json::to_vec(&json!({"schema_version": 1, "accounts": [], "next_cursor": null}))
            .unwrap(),
    )
    .await;
    answer_http_json(
        &mut peer,
        "/api/admin/account-groups/options?page=1&pageSize=200",
        200,
        "empty-groups",
        json!({
            "code": 200,
            "message": "OK",
            "data": {
                "items": [],
                "page": {"page": 1, "pageSize": 200, "total": 0, "totalPages": 0},
                "configRevision": 1,
            }
        }),
    )
    .await;
    assert_eq!(
        peer.api_result().await,
        (
            200,
            json!({
                "keys": [{"id":"live","name":"正常 Key","enabled":true,"groupIds":[]}],
                "accounts": [],
                "groups": []
            })
        )
    );

    peer.api("GET", "api/options", None).await;
    let (keys_id, _, _) = peer.callback("host.keys.list").await;
    peer.answer(keys_id, json!({"keys":[],"next_cursor":null}), vec![])
        .await;
    let (accounts_id, _, _) = peer.callback("host.data.accounts.list").await;
    peer.answer(
        accounts_id,
        json!({}),
        serde_json::to_vec(&json!({"schema_version": 1, "accounts": [], "next_cursor": null}))
            .unwrap(),
    )
    .await;
    answer_http_json(
        &mut peer,
        "/api/admin/account-groups/options?page=1&pageSize=200",
        503,
        "group-err",
        json!({"code": 503, "message": "分组服务暂不可用"}),
    )
    .await;
    assert_eq!(
        peer.api_result().await,
        (502, json!({"error": "读取宿主目录失败：分组服务暂不可用"}))
    );
}

#[tokio::test]
async fn invalid_requests_return_json_errors_before_any_host_call() {
    let mut peer = Peer::start().await;
    let valid = json!({"clientKeyId":"k","accountId":"a","model":"m","prompt":"p"});
    let mut cases = vec![
        ("POST", "api/models", Some(json!(["k"])), 400),
        ("POST", "api/models", Some(json!({"clientKeyId":""})), 400),
        (
            "POST",
            "api/models",
            Some(json!({"clientKeyId":"k","other":1})),
            400,
        ),
        ("POST", "api/models", None, 400),
        ("POST", "api/cache", Some(json!({"days":1})), 400),
        (
            "POST",
            "api/cache",
            Some(json!({"accountIds":["a"],"days":"1"})),
            400,
        ),
        ("GET", "api/options", Some(json!({})), 400),
        ("POST", "api/other", None, 404),
        ("GET", "api/probe", None, 404),
    ];
    for field in ["clientKeyId", "accountId", "model", "prompt"] {
        let mut empty = valid.clone();
        empty[field] = json!("");
        let mut missing = valid.clone();
        missing.as_object_mut().unwrap().remove(field);
        for bad in [empty, missing] {
            cases.push(("POST", "api/probe", Some(bad), 400));
        }
    }
    for effort in [json!(""), json!(3)] {
        let mut invalid = valid.clone();
        invalid["reasoningEffort"] = effort;
        cases.push(("POST", "api/probe", Some(invalid), 400));
    }
    let mut extra = valid;
    extra["other"] = json!(1);
    cases.push(("POST", "api/probe", Some(extra), 400));
    let fp_valid = json!({"clientKeyId":"k","accountId":"a","model":"m","rounds":3});
    for field in ["clientKeyId", "accountId", "model"] {
        let mut empty = fp_valid.clone();
        empty[field] = json!("");
        let mut missing = fp_valid.clone();
        missing.as_object_mut().unwrap().remove(field);
        for bad in [empty, missing] {
            cases.push(("POST", "api/fingerprint", Some(bad), 400));
        }
    }
    for bad_rounds in [json!(0), json!(2), json!(4), json!("3")] {
        let mut bad = fp_valid.clone();
        bad["rounds"] = bad_rounds;
        cases.push(("POST", "api/fingerprint", Some(bad), 400));
    }
    let mut fp_extra = fp_valid;
    fp_extra["other"] = json!(1);
    cases.push(("POST", "api/fingerprint", Some(fp_extra), 400));
    cases.push(("GET", "api/fingerprint", None, 404));
    for (method, path, body, expected) in cases {
        peer.api(method, path, body).await;
        let (status, error) = peer.api_result().await;
        assert_eq!(status, expected);
        assert_eq!(error.as_object().unwrap().len(), 1);
        assert!(
            error["error"]
                .as_str()
                .is_some_and(|s| !s.is_empty() && !s.ends_with('。'))
        );
    }
    peer.start_call(
        "management.handle",
        Stage::Management,
        json!({"method":"POST","path":"api/probe","query":"","content_type":"application/json"}),
        b"{".to_vec(),
    )
    .await;
    assert_eq!(peer.api_result().await.0, 400);
}

#[tokio::test]
async fn registration_matches_page_routes_and_manifest_resources() {
    let mut peer = Peer::start().await;
    let frame = peer
        .call(
            "management.register",
            Stage::Registration,
            json!({}),
            vec![],
        )
        .await;
    let registration: Value = serde_json::from_slice(&frame.payload).unwrap();
    let manifest: Value = serde_json::from_slice(include_bytes!("../../plugin.json")).unwrap();
    let resources: Vec<_> = registration["resources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            assert_ne!(r["public"], true);
            r["path"].as_str().unwrap()
        })
        .collect();
    assert_eq!(
        resources.len(),
        manifest["resources"].as_object().unwrap().len()
    );
    for path in manifest["resources"].as_object().unwrap().keys() {
        assert!(resources.contains(&path.as_str()));
    }
    let routes = registration["routes"].as_array().unwrap();
    assert_eq!(routes.len(), 8);
    for (method, path) in [
        ("GET", "api/options"),
        ("GET", "api/health"),
        ("POST", "api/cache"),
        ("POST", "api/models"),
        ("POST", "api/probe"),
        ("POST", "api/fingerprint"),
        ("POST", "api/batch-ip-api"),
        ("POST", "api/check-proxy"),
    ] {
        let route = routes.iter().find(|r| r["path"] == path).unwrap();
        assert_eq!(route["method"], method);
        assert_eq!(route["response_content_types"], json!(["application/json"]));
        if method == "POST" {
            assert_eq!(route["request_content_types"], json!(["application/json"]));
        }
    }
    let pages = registration["pages"].as_array().unwrap();
    assert_eq!(pages.len(), 2);
    for (page, (id, title, description)) in pages.iter().zip([
        (
            "account-probe",
            "账号测试",
            "看每个账号的降智预警、指纹识别结果和缓存命中率，按账号测指纹或发题",
        ),
        (
            "proxy-checker",
            "代理 IP 体检",
            "批量检测代理连通性与多源 IP 纯净度（Cloudflare、IPinfo、ip-api、ProxyCheck）",
        ),
    ]) {
        assert_eq!(page["id"], id);
        assert_eq!(page["title"], title);
        assert_eq!(page["description"], description);
        assert_eq!(page["entry"], "web/index.html");
        assert!(page["icon"].is_null());
    }
}

#[tokio::test]
async fn proxy_routes_reply_without_account_state_callbacks() {
    let mut peer = Peer::cold().await;
    peer.api("POST", "api/batch-ip-api", Some(json!({"ips":[]})))
        .await;
    assert_eq!(peer.api_result().await, (200, json!({"results":{}})));

    peer.start_call(
        "management.handle",
        Stage::Management,
        json!({"method":"POST","path":"api/check-proxy","query":"","content_type":"application/json"}),
        b"{".to_vec(),
    )
    .await;
    assert_eq!(
        peer.api_result().await,
        (400, json!({"error":"请求正文或字段有误"}))
    );
}
