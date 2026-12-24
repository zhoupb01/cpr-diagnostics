use super::model::{
    CloudflareTrace, IpApiRecord, IpInfoRecord, ProxyCheckRecord, Verdict, VerdictGrade,
};

#[must_use]
pub fn evaluate_verdict(
    host: &str,
    cf: &CloudflareTrace,
    ip_api: Option<&IpApiRecord>,
    ipinfo: Option<&IpInfoRecord>,
    proxycheck: Option<&ProxyCheckRecord>,
) -> Verdict {
    if !cf.ok {
        let mut tags = Vec::new();
        if host.starts_with("9.") && cf.error.as_deref().is_some_and(|err| err.contains("9.x")) {
            tags.push("腾讯云 9.x 黑洞".into());
        }
        return Verdict {
            grade: VerdictGrade::Failed,
            label: "不可用".into(),
            tags,
            summary: cf.error.clone().unwrap_or_else(|| "代理连接失败".into()),
        };
    }

    let mut hard_risks: Vec<String> = Vec::new();
    let mut soft_notes: Vec<String> = Vec::new();
    let mut tags: Vec<String> = Vec::new();

    if let Some(exit_ip) = cf.exit_ip.as_deref()
        && !exit_ip.eq_ignore_ascii_case(host)
    {
        tags.push("中转出口".into());
    }

    if let Some(api) = ip_api
        && api.ok
    {
        if api.hosting == Some(true) {
            hard_risks.push("ip-api 判定机房".into());
        } else if api.proxy == Some(true) {
            soft_notes.push("ip-api 标记商用代理".into());
        }
        if api.mobile == Some(true) {
            tags.push("移动网络".into());
        }
    }

    if let Some(info) = ipinfo {
        if info.rate_limited {
            tags.push("IPinfo 限速".into());
        } else if info.ok {
            if info
                .company_type
                .as_deref()
                .is_some_and(|value| value.eq_ignore_ascii_case("isp"))
                && info
                    .asn_type
                    .as_deref()
                    .is_some_and(|value| value.eq_ignore_ascii_case("isp"))
            {
                tags.push("双 ISP".into());
            }
            if let Some(privacy) = &info.privacy
                && privacy.any_flagged()
            {
                hard_risks.push(format!("IPinfo 标记 {}", privacy.active_labels().join("/")));
            }
        }
    }

    if let Some(pc) = proxycheck
        && pc.ok
    {
        let high_risk = pc.risk.is_some_and(|score| score >= 50);
        if high_risk || pc.proxy == Some(true) {
            let reason = match (pc.risk, pc.kind.as_deref()) {
                (Some(score), Some(kind)) => format!("ProxyCheck {score} 分（{kind}）"),
                (Some(score), None) => format!("ProxyCheck 风险 {score} 分"),
                (None, Some(kind)) => format!("ProxyCheck 标记 {kind}"),
                (None, None) => "ProxyCheck 标记代理".into(),
            };
            hard_risks.push(reason);
        }
    }

    if let Some(latency_ms) = cf.latency_ms {
        if latency_ms >= 2_000 {
            hard_risks.push(format!("延迟 {latency_ms}ms 过高"));
        } else if latency_ms >= 1_000 {
            soft_notes.push(format!("延迟 {latency_ms}ms 偏高"));
        }
    }

    let ipinfo_ok = ipinfo.is_some_and(|item| item.ok);
    let proxycheck_ok = proxycheck.is_some_and(|item| item.ok);
    if !ipinfo_ok && !proxycheck_ok {
        soft_notes.push("多源纯净度未完整返回".into());
    }

    if !hard_risks.is_empty() {
        return Verdict {
            grade: VerdictGrade::Caution,
            label: "慎用".into(),
            tags,
            summary: hard_risks.join("；"),
        };
    }

    if !soft_notes.is_empty() {
        return Verdict {
            grade: VerdictGrade::Usable,
            label: "可用".into(),
            tags,
            summary: soft_notes.join("；"),
        };
    }

    Verdict {
        grade: VerdictGrade::Recommended,
        label: "推荐".into(),
        tags,
        summary: "多源纯净、延迟稳定".into(),
    }
}
