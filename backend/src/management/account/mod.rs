mod cache;
mod fingerprint;
mod options;
mod probe;

use super::{ApiError, decode};
use crate::account::{health::Health, host_calls};
use gateway_plugin_sdk::{PluginFault, call::management::ManagementRequest, client::TypedCall};
use serde::Deserialize;
use serde_json::{Value, json};

const MODELS: (&str, &str) = ("POST", "api/models");
const OPTIONS: (&str, &str) = ("GET", "api/options");
const HEALTH: (&str, &str) = ("GET", "api/health");
const CACHE: (&str, &str) = ("POST", "api/cache");
const PROBE: (&str, &str) = ("POST", "api/probe");
const FINGERPRINT: (&str, &str) = ("POST", "api/fingerprint");
pub(super) const ROUTES: [(&str, &str); 6] = [OPTIONS, HEALTH, CACHE, MODELS, PROBE, FINGERPRINT];

fn catalog_error(fault: PluginFault) -> ApiError {
    (502, format!("读取宿主目录失败：{}", fault.message))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ModelsRequest {
    client_key_id: String,
}

pub(super) async fn route(
    health: &Health,
    call: &TypedCall<ManagementRequest>,
) -> Result<Value, ApiError> {
    match (call.request.method.as_str(), call.request.path.as_str()) {
        PROBE => probe::run(&call.host, health, decode(call)?).await,
        FINGERPRINT => fingerprint::run(&call.host, health, decode(call)?).await,
        HEALTH => Ok(health.report()),
        CACHE => cache::read(&call.host, health.now(), decode(call)?).await,
        OPTIONS => {
            if !call.payload.is_empty() {
                return Err((400, "此接口不接受请求正文".into()));
            }
            options::list(&call.host).await.map_err(catalog_error)
        }
        MODELS => {
            let request: ModelsRequest = decode(call)?;
            if request.client_key_id.is_empty() {
                return Err((400, "请选择 Key".into()));
            }
            Ok(json!(
                host_calls::list_models(&call.host, request.client_key_id)
                    .await
                    .map_err(catalog_error)?
            ))
        }
        _ => unreachable!(),
    }
}
