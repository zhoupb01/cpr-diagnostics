//! 从同一份作者清单组装监听和管理接口

mod account;
mod management;
pub mod proxy;

use account::listener::Listener;
use gateway_plugin_sdk::{
    Manifest, ManifestError,
    client::{AuthorError, ComposedPlugin, PluginBuilder, methods},
};
use proxy::checker::ProxyChecker;
use std::sync::Arc;

pub fn manifest() -> Result<Manifest, ManifestError> {
    Manifest::from_author_slice(include_bytes!("../../plugin.json"))
}

pub fn plugin(manifest: Manifest, now: fn() -> u64) -> Result<ComposedPlugin, AuthorError> {
    let registration = management::registration(&manifest);
    let listener = Arc::new(Listener::new(now));
    let checker = Arc::new(ProxyChecker::new());
    let observer = Arc::clone(&listener);
    let requests = Arc::clone(&listener);
    PluginBuilder::from_manifest(manifest)?
        .on(methods::STATE_MIGRATE, |call| async move {
            account::migrate(call)
        })?
        .middleware(move |call| Arc::clone(&requests).middleware(call))?
        .on(methods::OBSERVE, move |call| {
            Arc::clone(&observer).observe(call)
        })?
        .management(registration, move |call| {
            let listener = Arc::clone(&listener);
            let checker = Arc::clone(&checker);
            async move { management::handle(&listener.health, &checker, call).await }
        })?
        .build()
}
