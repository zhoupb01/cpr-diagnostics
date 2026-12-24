use cpr_diagnostics::proxy::{
    model::{
        CloudflareTrace, IpApiRecord, IpInfoPrivacy, IpInfoRecord, ProxyCheckRecord, VerdictGrade,
    },
    parse::{
        build_proxy_url, classify_proxy_error_text, parse_cf_trace, parse_ip_api_item,
        parse_ipinfo_body, parse_proxycheck_body, validate_host,
    },
    verdict::evaluate_verdict,
};
use cpr_diagnostics::{manifest, plugin};
use serde_json::json;

#[test]
fn manifest_and_plugin_build_succeed() {
    let loaded = manifest().expect("manifest should parse");
    assert_eq!(loaded.name, "diagnostics");
    assert_eq!(loaded.publisher, "zhoupb");
    plugin(loaded, || 0).expect("plugin should compose cleanly");
}

#[test]
fn build_proxy_url_handles_ipv4_ipv6_and_special_passwords() {
    let url = build_proxy_url(
        "socks5h",
        "82.22.89.109",
        7815,
        Some("user"),
        Some("p@ss:w#rd%1"),
    )
    .expect("url should build");
    assert_eq!(url, "socks5h://user:p%40ss%3Aw%23rd%251@82.22.89.109:7815");

    let no_auth = build_proxy_url("http", "92.112.94.18", 7492, None, None).expect("no-auth url");
    assert_eq!(no_auth, "http://92.112.94.18:7492/");

    let ipv6 =
        build_proxy_url("socks5h", "2001:db8::1", 1080, Some("u"), Some("p")).expect("ipv6 url");
    assert_eq!(ipv6, "socks5h://u:p@[2001:db8::1]:1080");

    assert!(validate_host("82.22.89.109/bad").is_err());
    assert!(validate_host("user@host").is_err());
    assert!(build_proxy_url("socks5h", "82.22.89.109", 0, None, None).is_err());
}

#[test]
fn parse_cf_trace_extracts_fields() {
    let body = "fl=21f312\nh=www.cloudflare.com\nip=82.22.89.109\nloc=GB\ncolo=LHR\nwarp=off\n";
    let (ip, loc, colo, warp) = parse_cf_trace(body);
    assert_eq!(ip.as_deref(), Some("82.22.89.109"));
    assert_eq!(loc.as_deref(), Some("GB"));
    assert_eq!(colo.as_deref(), Some("LHR"));
    assert_eq!(warp.as_deref(), Some("off"));
}

#[test]
fn parse_ip_sources_handles_real_shapes() {
    let api = parse_ip_api_item(&json!({
        "query": "82.22.89.109",
        "status": "success",
        "countryCode": "GB",
        "city": "London",
        "isp": "Packethub S.A.",
        "org": "Packethub",
        "as": "AS147049 Packethub S.A.",
        "mobile": false,
        "proxy": false,
        "hosting": false
    }));
    assert!(api.ok);
    assert_eq!(api.country_code.as_deref(), Some("GB"));
    assert_eq!(api.hosting, Some(false));

    let info = parse_ipinfo_body(&json!({
        "data": {
            "ip": "82.22.89.109",
            "country": "GB",
            "city": "London",
            "company": { "name": "ISP Co", "type": "isp" },
            "asn": { "asn": "AS12345", "name": "ISP ASN", "type": "isp" },
            "privacy": {
                "vpn": false,
                "proxy": false,
                "tor": false,
                "relay": false,
                "hosting": false,
                "service": ""
            }
        }
    }));
    assert!(info.ok);
    assert_eq!(info.company_type.as_deref(), Some("isp"));
    assert_eq!(info.asn_type.as_deref(), Some("isp"));
    assert!(!info.privacy.as_ref().expect("privacy").any_flagged());

    let pc = parse_proxycheck_body(
        "92.112.94.18",
        &json!({
            "status": "ok",
            "92.112.94.18": {
                "proxy": "yes",
                "type": "VPN",
                "risk": 66,
                "provider": "Example Net",
                "country": "United States",
                "isocode": "US"
            }
        }),
    );
    assert!(pc.ok);
    assert_eq!(pc.proxy, Some(true));
    assert_eq!(pc.risk, Some(66));
    assert_eq!(pc.kind.as_deref(), Some("VPN"));
}

#[test]
fn proxy_error_classifier_redacts_secrets_and_detects_tencent_blackhole() {
    let secret = "superSecretPwd123!";
    let raw =
        format!("error sending request for socks5h://alice:{secret}@9.249.22.64:6098: timed out");
    let msg = classify_proxy_error_text(&raw.to_ascii_lowercase(), "9.249.22.64", true);
    assert!(msg.contains("9.x"));
    assert!(!msg.contains(secret));

    let auth_raw = format!("socks5h://alice:{secret}@1.2.3.4:1080 username/password auth failed");
    let auth_msg = classify_proxy_error_text(&auth_raw.to_ascii_lowercase(), "1.2.3.4", false);
    assert!(auth_msg.contains("认证失败"));
    assert!(!auth_msg.contains(secret));
}

#[test]
fn verdict_grades_all_four_tiers() {
    let ok_cf = CloudflareTrace {
        ok: true,
        used_scheme: Some("socks5h".into()),
        latency_ms: Some(420),
        exit_ip: Some("82.22.89.109".into()),
        loc: Some("GB".into()),
        colo: Some("LHR".into()),
        warp: Some("off".into()),
        error: None,
    };
    let clean_api = IpApiRecord {
        ok: true,
        hosting: Some(false),
        proxy: Some(false),
        ..IpApiRecord::default()
    };
    let dual_isp_info = IpInfoRecord {
        ok: true,
        company_type: Some("isp".into()),
        asn_type: Some("isp".into()),
        privacy: Some(IpInfoPrivacy::default()),
        ..IpInfoRecord::default()
    };
    let clean_pc = ProxyCheckRecord {
        ok: true,
        proxy: Some(false),
        risk: Some(0),
        kind: Some("Residential".into()),
        ..ProxyCheckRecord::default()
    };

    let rec = evaluate_verdict(
        "82.22.89.109",
        &ok_cf,
        Some(&clean_api),
        Some(&dual_isp_info),
        Some(&clean_pc),
    );
    assert_eq!(rec.grade, VerdictGrade::Recommended);
    assert!(rec.tags.contains(&"双 ISP".to_string()));

    let commercial_api = IpApiRecord {
        ok: true,
        hosting: Some(false),
        proxy: Some(true),
        ..IpApiRecord::default()
    };
    let usable = evaluate_verdict(
        "82.22.89.109",
        &ok_cf,
        Some(&commercial_api),
        Some(&dual_isp_info),
        Some(&clean_pc),
    );
    assert_eq!(usable.grade, VerdictGrade::Usable);

    let hosting_api = IpApiRecord {
        ok: true,
        hosting: Some(true),
        proxy: Some(false),
        ..IpApiRecord::default()
    };
    let caution_dc = evaluate_verdict(
        "82.22.89.109",
        &ok_cf,
        Some(&hosting_api),
        Some(&dual_isp_info),
        Some(&clean_pc),
    );
    assert_eq!(caution_dc.grade, VerdictGrade::Caution);

    let vpn_pc = ProxyCheckRecord {
        ok: true,
        proxy: Some(true),
        risk: Some(66),
        kind: Some("VPN".into()),
        ..ProxyCheckRecord::default()
    };
    let caution_vpn = evaluate_verdict(
        "82.22.89.109",
        &ok_cf,
        Some(&clean_api),
        Some(&dual_isp_info),
        Some(&vpn_pc),
    );
    assert_eq!(caution_vpn.grade, VerdictGrade::Caution);

    let rate_limited_info = IpInfoRecord {
        ok: false,
        rate_limited: true,
        error: Some("HTTP 429".into()),
        ..IpInfoRecord::default()
    };
    let rec_with_429 = evaluate_verdict(
        "82.22.89.109",
        &ok_cf,
        Some(&clean_api),
        Some(&rate_limited_info),
        Some(&clean_pc),
    );
    assert_eq!(rec_with_429.grade, VerdictGrade::Recommended);
    assert!(rec_with_429.tags.contains(&"IPinfo 限速".to_string()));

    let failed_cf = CloudflareTrace {
        ok: false,
        error: Some("连接超时（疑似腾讯云 9.x 内网黑洞）".into()),
        ..CloudflareTrace::default()
    };
    let failed = evaluate_verdict("9.249.22.64", &failed_cf, None, None, None);
    assert_eq!(failed.grade, VerdictGrade::Failed);
    assert!(failed.tags.contains(&"腾讯云 9.x 黑洞".to_string()));
}
