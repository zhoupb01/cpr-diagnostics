//! 按宿主顺序收集可选的 Key、账号和账号分组

use gateway_plugin_sdk::{
    ErrorCode, PluginFault,
    call::{
        data::{AccountFactsQuery, ClientKeyFactsQuery},
        host::KeyListRequest,
        middleware::http::Version,
    },
    client::{HostClient, HttpBody, HttpFrame, HttpRequest},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const MAX_GROUP_BODY_BYTES: usize = 1024 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GroupOptionsEnvelope {
    data: GroupOptionsPage,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GroupOptionsPage {
    items: Vec<AccountGroupOption>,
    page: GroupPageMeta,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GroupPageMeta {
    total_pages: u32,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct AccountGroupOption {
    id: String,
    name: String,
    color: String,
    enabled: bool,
}

pub(super) async fn list(host: &HostClient) -> Result<Value, PluginFault> {
    let mut keys = Vec::new();
    let mut cursor = None;
    loop {
        let page = host
            .list_keys(KeyListRequest { cursor, limit: 200 })
            .await?;
        for key in page.keys {
            let facts = match host
                .key_facts(ClientKeyFactsQuery {
                    client_key_id: key.id.clone(),
                })
                .await
            {
                Ok(facts) => facts,
                // 并发删除的 Key 跳过，不阻断整页读取
                Err(fault) if fault.code == ErrorCode::Rejected => continue,
                Err(fault) => return Err(fault),
            };
            keys.push(json!({
                "id": key.id,
                "name": key.name,
                "enabled": key.enabled,
                "groupIds": facts.group_ids,
            }));
        }
        cursor = page.next_cursor;
        if cursor.is_none() {
            break;
        }
    }
    let mut accounts = Vec::new();
    let mut cursor = None;
    loop {
        let page = host
            .account_facts(AccountFactsQuery {
                provider_id: None,
                cursor,
                limit: 200,
            })
            .await?;
        for account in page.accounts {
            accounts.push(json!({
                "id": account.account_id,
                "name": account.name,
                "email": account.email,
                "provider": account.provider_id,
                "enabled": account.enabled,
                "groupIds": account.group_ids,
            }));
        }
        cursor = page.next_cursor;
        if cursor.is_none() {
            break;
        }
    }
    let groups = list_groups(host).await?;
    Ok(json!({"keys": keys, "accounts": accounts, "groups": groups}))
}

async fn list_groups(host: &HostClient) -> Result<Vec<AccountGroupOption>, PluginFault> {
    let mut groups = Vec::new();
    let mut page = 1_u32;
    loop {
        let mut response = host
            .dispatch_http(HttpRequest {
                settings: Value::Null,
                method: "GET".into(),
                uri: format!("/api/admin/account-groups/options?page={page}&pageSize=200"),
                version: Version::Http11,
                headers: vec![],
                timeout_ms: None,
                body: HttpBody::empty(),
            })
            .await?;
        let body = read_http_body(&mut response.body).await?;
        if response.status != 200 {
            let message = serde_json::from_slice::<Value>(&body)
                .ok()
                .and_then(|value| value["message"].as_str().map(str::to_owned))
                .filter(|message| !message.is_empty())
                .unwrap_or_else(|| "读取账号分组失败".into());
            return Err(PluginFault::new(ErrorCode::Upstream, message));
        }
        let envelope: GroupOptionsEnvelope = serde_json::from_slice(&body)
            .map_err(|_| PluginFault::new(ErrorCode::Fault, "账号分组格式有误"))?;
        groups.extend(envelope.data.items);
        if page >= envelope.data.page.total_pages {
            break;
        }
        page += 1;
    }
    Ok(groups)
}

async fn read_http_body(body: &mut HttpBody) -> Result<Vec<u8>, PluginFault> {
    let mut bytes = Vec::new();
    while let Some(frame) = body.read().await? {
        if let HttpFrame::Data(chunk) = frame {
            if bytes.len().saturating_add(chunk.len()) > MAX_GROUP_BODY_BYTES {
                let _ = body.close().await;
                return Err(PluginFault::new(ErrorCode::Fault, "账号分组响应过大"));
            }
            bytes.extend_from_slice(&chunk);
        }
    }
    Ok(bytes)
}
