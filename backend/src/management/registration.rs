//! 从作者清单注册管理页及其私有资源

use gateway_plugin_sdk::{
    Manifest,
    call::management::{
        ManagementPage, ManagementRegistration, ManagementResource, ManagementRoute,
    },
};

pub(crate) fn registration(manifest: &Manifest) -> ManagementRegistration {
    let routes = super::account::ROUTES
        .into_iter()
        .chain([super::BATCH_IP_API, super::CHECK_PROXY])
        .map(|(method, path)| ManagementRoute {
            method: method.into(),
            path: path.into(),
            request_content_types: if method == "POST" {
                vec![super::JSON.into()]
            } else {
                vec![]
            },
            response_content_types: vec![super::JSON.into()],
        })
        .collect();
    ManagementRegistration {
        routes,
        resources: manifest
            .resources
            .keys()
            .map(|path| ManagementResource {
                path: path.clone(),
                public: false,
            })
            .collect(),
        pages: vec![
            ManagementPage {
                id: "account-probe".into(),
                title: "账号测试".into(),
                description: Some(
                    "看每个账号的降智预警、指纹识别结果和缓存命中率，按账号测指纹或发题".into(),
                ),
                entry: "web/index.html".into(),
                icon: None,
            },
            ManagementPage {
                id: "proxy-checker".into(),
                title: "代理 IP 体检".into(),
                description: Some(
                    "批量检测代理连通性与多源 IP 纯净度（Cloudflare、IPinfo、ip-api、ProxyCheck）"
                        .into(),
                ),
                entry: "web/index.html".into(),
                icon: None,
            },
        ],
        callbacks: vec![],
    }
}
