use super::{ApiError, decode};
use crate::proxy::{
    checker::ProxyChecker,
    model::{BatchIpApiRequest, BatchIpApiResponse},
};
use gateway_plugin_sdk::{call::management::ManagementRequest, client::TypedCall};
use serde_json::Value;

pub(super) async fn batch(
    checker: &ProxyChecker,
    call: &TypedCall<ManagementRequest>,
) -> Result<Value, ApiError> {
    let input: BatchIpApiRequest = decode(call)?;
    let results = checker
        .batch_ip_api(&input.ips)
        .await
        .map_err(|err| (502, err))?;
    serde_json::to_value(BatchIpApiResponse { results })
        .map_err(|_| (500, "序列化批量查询结果失败".into()))
}

pub(super) async fn check(
    checker: &ProxyChecker,
    call: &TypedCall<ManagementRequest>,
) -> Result<Value, ApiError> {
    let result = checker
        .check_proxy(decode(call)?)
        .await
        .map_err(|err| (400, err))?;
    serde_json::to_value(result).map_err(|_| (500, "序列化代理体检结果失败".into()))
}
