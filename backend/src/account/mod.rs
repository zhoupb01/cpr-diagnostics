pub(crate) mod fingerprint;
pub(crate) mod health;
pub(crate) mod host_calls;
pub(crate) mod listener;
pub(crate) mod marker;
mod store;

use gateway_plugin_sdk::{
    ErrorCode, PluginFault,
    call::host::{StateMigrationChange, StateMigrationRequest, StateMigrationResult},
    client::{TypedCall, TypedReply},
};

const HEALTH_NAMESPACE: &str = "marker_health";

pub(crate) fn migrate(
    call: TypedCall<StateMigrationRequest>,
) -> Result<TypedReply<StateMigrationResult>, PluginFault> {
    if call.request.namespace != HEALTH_NAMESPACE
        || call.request.from_schema_version != 1
        || call.request.to_schema_version != 2
    {
        return Err(PluginFault::new(
            ErrorCode::InvalidInput,
            "不支持的状态迁移版本",
        ));
    }
    let changes = call
        .request
        .records
        .into_iter()
        .map(|record| StateMigrationChange::Delete { key: record.key })
        .collect();
    Ok(TypedReply::new(StateMigrationResult { changes }))
}
