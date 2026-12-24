use std::fmt::Write as _;

use serde_json::Value;
use url::Url;

use super::model::{IpApiRecord, IpInfoPrivacy, IpInfoRecord, ProxyCheckRecord};

pub fn validate_host(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_start_matches('[').trim_end_matches(']');
    if trimmed.is_empty() || trimmed.len() > 253 {
        return Err("代理主机地址无效".into());
    }
    if trimmed
        .chars()
        .any(|ch| ch.is_whitespace() || ch.is_control() || matches!(ch, '/' | '@' | '?' | '#'))
    {
        return Err("代理主机地址包含非法字符".into());
    }
    Ok(trimmed.to_string())
}

pub fn build_proxy_url(
    scheme: &str,
    host: &str,
    port: u16,
    username: Option<&str>,
    password: Option<&str>,
) -> Result<String, String> {
    let valid_host = validate_host(host)?;
    if port == 0 {
        return Err("代理端口必须在 1 到 65535 之间".into());
    }
    let formatted_host = if valid_host.contains(':') {
        format!("[{valid_host}]")
    } else {
        valid_host
    };
    let raw = match username {
        Some(user) => {
            let encoded_user = percent_encode_userinfo(user);
            match password {
                Some(pass) => {
                    let encoded_pass = percent_encode_userinfo(pass);
                    format!("{scheme}://{encoded_user}:{encoded_pass}@{formatted_host}:{port}")
                }
                None => format!("{scheme}://{encoded_user}@{formatted_host}:{port}"),
            }
        }
        None => format!("{scheme}://{formatted_host}:{port}"),
    };
    let url = Url::parse(&raw).map_err(|_| "构造代理地址失败".to_string())?;
    Ok(url.into())
}

fn percent_encode_userinfo(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

#[must_use]
pub fn parse_cf_trace(
    body: &str,
) -> (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
) {
    let mut ip = None;
    let mut loc = None;
    let mut colo = None;
    let mut warp = None;
    for line in body.lines() {
        if let Some((key, value)) = line.split_once('=') {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                continue;
            }
            match key.trim() {
                "ip" => ip = Some(trimmed.to_string()),
                "loc" => loc = Some(trimmed.to_string()),
                "colo" => colo = Some(trimmed.to_string()),
                "warp" => warp = Some(trimmed.to_string()),
                _ => {}
            }
        }
    }
    (ip, loc, colo, warp)
}

#[must_use]
pub fn parse_ip_api_item(item: &Value) -> IpApiRecord {
    if str_field(item, "status").as_deref() != Some("success") {
        return IpApiRecord {
            ok: false,
            error: str_field(item, "message").or_else(|| Some("查询失败".into())),
            ..IpApiRecord::default()
        };
    }
    IpApiRecord {
        ok: true,
        country_code: str_field(item, "countryCode"),
        city: str_field(item, "city"),
        isp: str_field(item, "isp"),
        org: str_field(item, "org"),
        asn: str_field(item, "as"),
        reverse: str_field(item, "reverse"),
        mobile: item.get("mobile").and_then(Value::as_bool),
        proxy: item.get("proxy").and_then(Value::as_bool),
        hosting: item.get("hosting").and_then(Value::as_bool),
        error: None,
    }
}

#[must_use]
pub fn parse_ipinfo_body(body: &Value) -> IpInfoRecord {
    let data = body.get("data").unwrap_or(body);
    if !data.is_object() || (data.get("ip").is_none() && data.get("org").is_none()) {
        return IpInfoRecord {
            ok: false,
            error: Some("IPinfo 未返回有效记录".into()),
            ..IpInfoRecord::default()
        };
    }

    let company = data.get("company");
    let asn = data.get("asn");
    let privacy = data.get("privacy").and_then(|p| {
        p.as_object().map(|_| IpInfoPrivacy {
            vpn: p.get("vpn").and_then(Value::as_bool).unwrap_or(false),
            proxy: p.get("proxy").and_then(Value::as_bool).unwrap_or(false),
            tor: p.get("tor").and_then(Value::as_bool).unwrap_or(false),
            relay: p.get("relay").and_then(Value::as_bool).unwrap_or(false),
            hosting: p.get("hosting").and_then(Value::as_bool).unwrap_or(false),
            service: str_field(p, "service"),
        })
    });

    IpInfoRecord {
        ok: true,
        rate_limited: false,
        country: str_field(data, "country"),
        city: str_field(data, "city"),
        org: str_field(data, "org"),
        company_name: company.and_then(|c| str_field(c, "name")),
        company_type: company.and_then(|c| str_field(c, "type")),
        asn: asn.and_then(|a| str_field(a, "asn")),
        asn_name: asn.and_then(|a| str_field(a, "name")),
        asn_type: asn.and_then(|a| str_field(a, "type")),
        privacy,
        error: None,
    }
}

#[must_use]
pub fn parse_proxycheck_body(ip: &str, body: &Value) -> ProxyCheckRecord {
    let status = str_field(body, "status");
    if matches!(status.as_deref(), Some("error" | "denied")) {
        return ProxyCheckRecord {
            ok: false,
            error: str_field(body, "message").or_else(|| Some("ProxyCheck 拒绝查询".into())),
            ..ProxyCheckRecord::default()
        };
    }
    let Some(entry) = body.get(ip) else {
        return ProxyCheckRecord {
            ok: false,
            error: Some("ProxyCheck 未返回该 IP 数据".into()),
            ..ProxyCheckRecord::default()
        };
    };

    let proxy = str_field(entry, "proxy").map(|v| v.eq_ignore_ascii_case("yes"));
    let risk = entry
        .get("risk")
        .and_then(Value::as_u64)
        .and_then(|v| u8::try_from(v).ok());

    ProxyCheckRecord {
        ok: true,
        proxy,
        risk,
        kind: str_field(entry, "type"),
        provider: str_field(entry, "provider"),
        country: str_field(entry, "country"),
        iso_code: str_field(entry, "isocode"),
        error: None,
    }
}

/// 统一脱敏代理错误信息，确保不会把用户名、密码或代理 URL 泄露到界面
#[must_use]
pub fn classify_proxy_error_text(raw_lower: &str, host: &str, timed_out: bool) -> String {
    if timed_out || raw_lower.contains("timed out") || raw_lower.contains("timeout") {
        if host.starts_with("9.") {
            return "连接超时（疑似腾讯云 9.x 内网黑洞）".into();
        }
        return "代理连接超时".into();
    }
    if raw_lower.contains("407")
        || raw_lower.contains("auth")
        || raw_lower.contains("username")
        || raw_lower.contains("password")
    {
        return "代理认证失败（账号或密码错误）".into();
    }
    if raw_lower.contains("connection refused") {
        return "代理端口拒绝连接".into();
    }
    if raw_lower.contains("socks") {
        return "SOCKS5 握手失败（请确认协议或账密）".into();
    }
    if raw_lower.contains("dns") || raw_lower.contains("failed to lookup") {
        return "代理主机域名解析失败".into();
    }
    if raw_lower.contains("tls") || raw_lower.contains("certificate") || raw_lower.contains("ssl") {
        return "代理 TLS 握手失败".into();
    }
    if raw_lower.contains("reset")
        || raw_lower.contains("unexpected eof")
        || raw_lower.contains("closed")
    {
        return "代理连接被重置或提前断开".into();
    }
    "代理连接失败".into()
}

pub(crate) fn str_field(value: &Value, key: &str) -> Option<String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}
