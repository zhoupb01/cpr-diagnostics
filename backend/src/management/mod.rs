//! 解析页面发来的 JSON 并分派管理请求

mod account;
mod proxy;
mod registration;
pub(crate) use registration::registration;

use crate::{account::health::Health, proxy::checker::ProxyChecker};
use gateway_plugin_sdk::{
    PluginFault,
    call::management::{ManagementRequest, ManagementResponse},
    client::{TypedCall, TypedReply},
};
use serde::de::DeserializeOwned;
use serde_json::json;

const JSON: &str = "application/json";
type ApiError = (u16, String);
const BATCH_IP_API: (&str, &str) = ("POST", "api/batch-ip-api");
const CHECK_PROXY: (&str, &str) = ("POST", "api/check-proxy");

pub(crate) async fn handle(
    health: &Health,
    checker: &ProxyChecker,
    call: TypedCall<ManagementRequest>,
) -> Result<TypedReply<ManagementResponse>, PluginFault> {
    let result = match (call.request.method.as_str(), call.request.path.as_str()) {
        BATCH_IP_API => proxy::batch(checker, &call).await,
        CHECK_PROXY => proxy::check(checker, &call).await,
        route if account::ROUTES.contains(&route) => {
            health.load(&call.host).await;
            let result = account::route(health, &call).await;
            // 测试请求不经过本插件的 observer，在这里存下来
            health.save(&call.host).await;
            result
        }
        _ => Err((404, "未找到管理接口".into())),
    };
    let (status, body) = match result {
        Ok(body) => (200, body),
        Err((status, message)) => (status, json!({"error":message})),
    };
    Ok(TypedReply::new(ManagementResponse {
        status,
        content_type: JSON.into(),
        headers: vec![],
    })
    .with_payload(body.to_string().into_bytes()))
}

fn decode<T: DeserializeOwned>(call: &TypedCall<ManagementRequest>) -> Result<T, ApiError> {
    if !call
        .request
        .content_type
        .as_deref()
        .and_then(|value| value.split(';').next())
        .is_some_and(|mime| mime.trim().eq_ignore_ascii_case(JSON))
    {
        return Err((400, "请求正文需要 JSON 格式".into()));
    }
    // serde 的结构体也接受按字段顺序排列的数组，而管理接口只接受对象
    if !call.payload.trim_ascii_start().starts_with(b"{") {
        return Err((400, "请求正文需要 JSON 对象".into()));
    }
    serde_json::from_slice(&call.payload).map_err(|_| (400, "请求正文或字段有误".into()))
}
