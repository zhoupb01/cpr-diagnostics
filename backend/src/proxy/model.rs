use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ProxyScheme {
    #[default]
    Auto,
    Socks5h,
    Http,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchIpApiRequest {
    pub ips: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchIpApiResponse {
    pub results: BTreeMap<String, IpApiRecord>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IpApiRecord {
    pub ok: bool,
    pub country_code: Option<String>,
    pub city: Option<String>,
    pub isp: Option<String>,
    pub org: Option<String>,
    pub asn: Option<String>,
    pub reverse: Option<String>,
    pub mobile: Option<bool>,
    pub proxy: Option<bool>,
    pub hosting: Option<bool>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckProxyRequest {
    pub host: String,
    pub port: u16,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub scheme: ProxyScheme,
    #[serde(default)]
    pub prefetched_ip_api: Option<IpApiRecord>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudflareTrace {
    pub ok: bool,
    pub used_scheme: Option<String>,
    pub latency_ms: Option<u64>,
    pub exit_ip: Option<String>,
    pub loc: Option<String>,
    pub colo: Option<String>,
    pub warp: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IpInfoPrivacy {
    pub vpn: bool,
    pub proxy: bool,
    pub tor: bool,
    pub relay: bool,
    pub hosting: bool,
    pub service: Option<String>,
}

impl IpInfoPrivacy {
    #[must_use]
    pub fn any_flagged(&self) -> bool {
        self.vpn || self.proxy || self.tor || self.relay || self.hosting
    }

    #[must_use]
    pub fn active_labels(&self) -> Vec<&'static str> {
        let mut labels = Vec::new();
        if self.vpn {
            labels.push("VPN");
        }
        if self.proxy {
            labels.push("Proxy");
        }
        if self.tor {
            labels.push("Tor");
        }
        if self.relay {
            labels.push("Relay");
        }
        if self.hosting {
            labels.push("Hosting");
        }
        labels
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IpInfoRecord {
    pub ok: bool,
    pub rate_limited: bool,
    pub country: Option<String>,
    pub city: Option<String>,
    pub org: Option<String>,
    pub company_name: Option<String>,
    pub company_type: Option<String>,
    pub asn: Option<String>,
    pub asn_name: Option<String>,
    pub asn_type: Option<String>,
    pub privacy: Option<IpInfoPrivacy>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyCheckRecord {
    pub ok: bool,
    pub proxy: Option<bool>,
    pub risk: Option<u8>,
    pub kind: Option<String>,
    pub provider: Option<String>,
    pub country: Option<String>,
    pub iso_code: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum VerdictGrade {
    Recommended,
    Usable,
    Caution,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Verdict {
    pub grade: VerdictGrade,
    pub label: String,
    pub tags: Vec<String>,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckProxyResponse {
    pub host: String,
    pub port: u16,
    pub used_scheme: Option<String>,
    pub exit_ip: Option<String>,
    pub cloudflare: CloudflareTrace,
    pub ip_api: Option<IpApiRecord>,
    pub ipinfo: Option<IpInfoRecord>,
    pub proxycheck: Option<ProxyCheckRecord>,
    pub verdict: Verdict,
}
