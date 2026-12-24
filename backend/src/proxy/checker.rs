use std::{
    collections::{BTreeMap, BTreeSet},
    time::{Duration, Instant},
};

use reqwest::StatusCode;
use serde_json::{Value, json};

use super::{
    model::{
        CheckProxyRequest, CheckProxyResponse, CloudflareTrace, IpApiRecord, IpInfoRecord,
        ProxyCheckRecord, ProxyScheme,
    },
    parse::{
        build_proxy_url, classify_proxy_error_text, parse_cf_trace, parse_ip_api_item,
        parse_ipinfo_body, parse_proxycheck_body, str_field, validate_host,
    },
    verdict::evaluate_verdict,
};

const USER_AGENT: &str = concat!("cpr-diagnostics/", env!("CARGO_PKG_VERSION"));
const CF_TRACE_URL: &str = "https://www.cloudflare.com/cdn-cgi/trace";
const IP_API_BATCH_URL: &str = "http://ip-api.com/batch";
const IP_API_FIELDS: &str =
    "query,status,message,countryCode,city,isp,org,as,reverse,mobile,proxy,hosting";
const MAX_BATCH_IPS: usize = 100;
const PROXY_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const PROXY_REQUEST_TIMEOUT: Duration = Duration::from_secs(6);
const ENRICH_TIMEOUT: Duration = Duration::from_secs(6);

pub struct ProxyChecker {
    direct_client: reqwest::Client,
}

impl Default for ProxyChecker {
    fn default() -> Self {
        Self::new()
    }
}

impl ProxyChecker {
    #[must_use]
    pub fn new() -> Self {
        let direct_client = reqwest::Client::builder()
            .no_proxy()
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(8))
            .user_agent(USER_AGENT)
            .build()
            .expect("direct reqwest client should initialize");
        Self { direct_client }
    }

    pub async fn batch_ip_api(
        &self,
        raw_ips: &[String],
    ) -> Result<BTreeMap<String, IpApiRecord>, String> {
        let mut unique = BTreeSet::new();
        for item in raw_ips {
            let trimmed = item.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(valid) = validate_host(trimmed) {
                unique.insert(valid);
                if unique.len() >= MAX_BATCH_IPS {
                    break;
                }
            }
        }
        if unique.is_empty() {
            return Ok(BTreeMap::new());
        }

        let payload: Vec<Value> = unique
            .iter()
            .map(|ip| json!({ "query": ip, "fields": IP_API_FIELDS }))
            .collect();

        let response = self
            .direct_client
            .post(IP_API_BATCH_URL)
            .json(&payload)
            .send()
            .await
            .map_err(|err| format!("请求 ip-api 批量接口失败：{}", classify_direct_error(&err)))?;

        if !response.status().is_success() {
            return Err(format!("ip-api 返回 HTTP {}", response.status().as_u16()));
        }

        let items: Vec<Value> = response
            .json()
            .await
            .map_err(|_| "解析 ip-api 批量响应失败".to_string())?;

        let mut results = BTreeMap::new();
        for item in items {
            if let Some(query) = str_field(&item, "query") {
                results.insert(query, parse_ip_api_item(&item));
            }
        }
        Ok(results)
    }

    pub async fn check_proxy(&self, req: CheckProxyRequest) -> Result<CheckProxyResponse, String> {
        let host = validate_host(&req.host)?;
        if req.port == 0 {
            return Err("代理端口必须在 1 到 65535 之间".into());
        }

        let username = normalize_credential(req.username.as_deref());
        let password = normalize_credential(req.password.as_deref());

        let (cloudflare, proxy_client) =
            probe_cloudflare(&host, req.port, username, password, req.scheme).await;
        let exit_ip = cloudflare.exit_ip.clone();
        let used_scheme = cloudflare.used_scheme.clone();

        let (ip_api, ipinfo, proxycheck) = if let Some(ip) = exit_ip.as_deref() {
            let need_ip_api = req
                .prefetched_ip_api
                .as_ref()
                .is_none_or(|cached| !cached.ok || !ip.eq_ignore_ascii_case(&host));

            let (fetched_ip_api, fetched_ipinfo, fetched_proxycheck) = tokio::join!(
                async {
                    if need_ip_api {
                        Some(fetch_single_ip_api(&self.direct_client, ip).await)
                    } else {
                        None
                    }
                },
                fetch_ipinfo_with_fallback(proxy_client.as_ref(), &self.direct_client, ip),
                fetch_proxycheck(&self.direct_client, ip),
            );
            (
                fetched_ip_api.or(req.prefetched_ip_api),
                Some(fetched_ipinfo),
                Some(fetched_proxycheck),
            )
        } else {
            (req.prefetched_ip_api, None, None)
        };

        let verdict = evaluate_verdict(
            &host,
            &cloudflare,
            ip_api.as_ref(),
            ipinfo.as_ref(),
            proxycheck.as_ref(),
        );

        Ok(CheckProxyResponse {
            host,
            port: req.port,
            used_scheme,
            exit_ip,
            cloudflare,
            ip_api,
            ipinfo,
            proxycheck,
            verdict,
        })
    }
}

async fn probe_cloudflare(
    host: &str,
    port: u16,
    username: Option<&str>,
    password: Option<&str>,
    scheme: ProxyScheme,
) -> (CloudflareTrace, Option<reqwest::Client>) {
    match scheme {
        ProxyScheme::Socks5h => {
            let (trace, client, _) = probe_once("socks5h", host, port, username, password).await;
            (trace, client)
        }
        ProxyScheme::Http => {
            let (trace, client, _) = probe_once("http", host, port, username, password).await;
            (trace, client)
        }
        ProxyScheme::Auto => {
            let (first, first_client, timed_out) =
                probe_once("socks5h", host, port, username, password).await;
            if first.ok || timed_out {
                return (first, first_client);
            }
            let (second, second_client, _) =
                probe_once("http", host, port, username, password).await;
            if second.ok {
                (second, second_client)
            } else {
                (first, None)
            }
        }
    }
}

async fn probe_once(
    scheme: &str,
    host: &str,
    port: u16,
    username: Option<&str>,
    password: Option<&str>,
) -> (CloudflareTrace, Option<reqwest::Client>, bool) {
    let proxy_url = match build_proxy_url(scheme, host, port, username, password) {
        Ok(url) => url,
        Err(message) => return (cf_error(message), None, false),
    };
    let Ok(proxy) = reqwest::Proxy::all(&proxy_url) else {
        return (cf_error("代理地址无法解析".into()), None, false);
    };
    let Ok(client) = reqwest::Client::builder()
        .proxy(proxy)
        .connect_timeout(PROXY_CONNECT_TIMEOUT)
        .timeout(PROXY_REQUEST_TIMEOUT)
        .user_agent(USER_AGENT)
        .build()
    else {
        return (cf_error("代理客户端初始化失败".into()), None, false);
    };

    let started = Instant::now();
    let response = match client.get(CF_TRACE_URL).send().await {
        Ok(resp) => resp,
        Err(err) => {
            let timed_out = err.is_timeout() || started.elapsed() >= Duration::from_millis(4_500);
            return (
                cf_error(summarize_proxy_error(&err, host, timed_out)),
                None,
                timed_out,
            );
        }
    };

    let status = response.status();
    if !status.is_success() {
        let message = if status == StatusCode::PROXY_AUTHENTICATION_REQUIRED {
            "代理认证失败（HTTP 407）".into()
        } else {
            format!("Cloudflare 返回 HTTP {}", status.as_u16())
        };
        return (cf_error(message), None, false);
    }

    let body = match response.text().await {
        Ok(text) => text,
        Err(err) => {
            let timed_out = err.is_timeout();
            return (
                cf_error(summarize_proxy_error(&err, host, timed_out)),
                None,
                timed_out,
            );
        }
    };

    let latency_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let (exit_ip, loc, colo, warp) = parse_cf_trace(&body);
    if exit_ip.is_none() {
        return (
            cf_error("Cloudflare trace 响应缺少出口 IP".into()),
            None,
            false,
        );
    }

    (
        CloudflareTrace {
            ok: true,
            used_scheme: Some(scheme.to_string()),
            latency_ms: Some(latency_ms),
            exit_ip,
            loc,
            colo,
            warp,
            error: None,
        },
        Some(client),
        false,
    )
}

async fn fetch_single_ip_api(client: &reqwest::Client, ip: &str) -> IpApiRecord {
    let url = format!("http://ip-api.com/json/{ip}?fields={IP_API_FIELDS}");
    match client.get(url).timeout(ENRICH_TIMEOUT).send().await {
        Ok(resp) if resp.status().is_success() => match resp.json::<Value>().await {
            Ok(body) => parse_ip_api_item(&body),
            Err(_) => IpApiRecord {
                ok: false,
                error: Some("ip-api 响应解析失败".into()),
                ..IpApiRecord::default()
            },
        },
        Ok(resp) => IpApiRecord {
            ok: false,
            error: Some(format!("HTTP {}", resp.status().as_u16())),
            ..IpApiRecord::default()
        },
        Err(err) => IpApiRecord {
            ok: false,
            error: Some(classify_direct_error(&err)),
            ..IpApiRecord::default()
        },
    }
}

/// 优先经由当前代理自身 IP 查询 IPinfo，分散单 IP 限速配额；失败时再回退本机直连
async fn fetch_ipinfo_with_fallback(
    proxy_client: Option<&reqwest::Client>,
    direct_client: &reqwest::Client,
    ip: &str,
) -> IpInfoRecord {
    if let Some(client) = proxy_client {
        let via_proxy = fetch_ipinfo(client, ip).await;
        if via_proxy.ok {
            return via_proxy;
        }
        let via_direct = fetch_ipinfo(direct_client, ip).await;
        if via_direct.ok || via_direct.rate_limited || !via_proxy.rate_limited {
            return via_direct;
        }
        return via_proxy;
    }
    fetch_ipinfo(direct_client, ip).await
}

async fn fetch_ipinfo(client: &reqwest::Client, ip: &str) -> IpInfoRecord {
    let url = format!("https://ipinfo.io/widget/demo/{ip}");
    let response = client
        .get(url)
        .header("Accept", "application/json")
        .timeout(ENRICH_TIMEOUT)
        .send()
        .await;

    match response {
        Ok(resp) if resp.status() == StatusCode::TOO_MANY_REQUESTS => IpInfoRecord {
            ok: false,
            rate_limited: true,
            error: Some("IPinfo 免费接口限速（HTTP 429）".into()),
            ..IpInfoRecord::default()
        },
        Ok(resp) if resp.status().is_success() => match resp.json::<Value>().await {
            Ok(body) => parse_ipinfo_body(&body),
            Err(_) => IpInfoRecord {
                ok: false,
                error: Some("IPinfo 响应解析失败".into()),
                ..IpInfoRecord::default()
            },
        },
        Ok(resp) => IpInfoRecord {
            ok: false,
            error: Some(format!("HTTP {}", resp.status().as_u16())),
            ..IpInfoRecord::default()
        },
        Err(err) => IpInfoRecord {
            ok: false,
            error: Some(classify_direct_error(&err)),
            ..IpInfoRecord::default()
        },
    }
}

async fn fetch_proxycheck(client: &reqwest::Client, ip: &str) -> ProxyCheckRecord {
    let url = format!("https://proxycheck.io/v2/{ip}?vpn=1&asn=1&risk=1");
    match client.get(url).timeout(ENRICH_TIMEOUT).send().await {
        Ok(resp) if resp.status().is_success() => match resp.json::<Value>().await {
            Ok(body) => parse_proxycheck_body(ip, &body),
            Err(_) => ProxyCheckRecord {
                ok: false,
                error: Some("ProxyCheck 响应解析失败".into()),
                ..ProxyCheckRecord::default()
            },
        },
        Ok(resp) => ProxyCheckRecord {
            ok: false,
            error: Some(format!("HTTP {}", resp.status().as_u16())),
            ..ProxyCheckRecord::default()
        },
        Err(err) => ProxyCheckRecord {
            ok: false,
            error: Some(classify_direct_error(&err)),
            ..ProxyCheckRecord::default()
        },
    }
}

fn cf_error(message: String) -> CloudflareTrace {
    CloudflareTrace {
        ok: false,
        error: Some(message),
        ..CloudflareTrace::default()
    }
}

fn summarize_proxy_error(err: &reqwest::Error, host: &str, timed_out: bool) -> String {
    let mut chain = String::new();
    let mut current: Option<&(dyn std::error::Error + 'static)> = Some(err);
    while let Some(source) = current {
        chain.push(' ');
        chain.push_str(&source.to_string().to_ascii_lowercase());
        current = source.source();
    }
    classify_proxy_error_text(&chain, host, timed_out || err.is_timeout())
}

fn classify_direct_error(err: &reqwest::Error) -> String {
    if err.is_timeout() {
        "请求超时".into()
    } else if err.is_connect() {
        "网络连接失败".into()
    } else {
        "查询失败".into()
    }
}

fn normalize_credential(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|s| !s.is_empty())
}
