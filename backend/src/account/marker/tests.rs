use super::{
    Account, TopPSignal, classify_top_p, explicit_top_p, extract_top_p_bytes, watched,
};

#[test]
fn abnormal_top_p_turns_red_after_three_and_stays_suspect_for_one_hour() {
    let mut account = Account::default();
    let model = "gpt-6.3-astra";
    account.record_top_p(model, 1.0, TopPSignal::Normal, 1);
    assert_eq!(account.status(1), "ok");
    for now in [2, 3] {
        account.record_top_p(model, 0.98, TopPSignal::Abnormal, now);
        assert_eq!(account.status(now), "suspect");
    }
    account.record_top_p(model, 0.98, TopPSignal::Abnormal, 4);
    assert_eq!(account.status(4), "abnormal");
    assert_eq!(account.status(3_600_005), "abnormal");
    account.record_top_p(model, 1.0, TopPSignal::Normal, 5);
    assert_eq!(account.status(3_600_004), "suspect");
    assert_eq!(account.status(3_600_005), "ok");
}

#[test]
fn normal_top_p_resets_streak_and_only_an_hour_gap_restarts_abnormal_since() {
    let mut account = Account::default();
    let model = "gpt-6.2-astra";
    account.record_top_p(model, 0.98, TopPSignal::Abnormal, 10);
    account.record_top_p(model, 1.0, TopPSignal::Normal, 20);
    account.record_top_p(model, 0.98, TopPSignal::Abnormal, 3_600_010);
    assert_eq!(account.abnormal_streak, 1);
    assert_eq!(account.abnormal_since_ms, Some(10));
    account.record_top_p(model, 0.98, TopPSignal::Abnormal, 7_200_011);
    assert_eq!(account.abnormal_since_ms, Some(7_200_011));
}

#[test]
fn fingerprint_degraded_takes_priority_and_normal_clears_passive_alarm() {
    let mut account = Account::default();
    let model = "gpt-6.3-astra";
    for now in [1, 2, 3] {
        account.record_top_p(model, 0.98, TopPSignal::Abnormal, now);
    }
    assert_eq!(account.status(3), "abnormal");

    account.record_fingerprint("gpt-5.6-luna", true, 10);
    assert_eq!(account.status(10), "degraded");
    account.record_top_p(model, 1.0, TopPSignal::Normal, 20);
    assert_eq!(account.status(20), "degraded");

    account.record_fingerprint("gpt-6.3-astra", false, 30);
    assert_eq!(account.status(30), "ok");
    assert_eq!(account.abnormal_streak, 0);
    assert_eq!(account.last_abnormal_ms, None);
    assert_eq!(account.abnormal_since_ms, None);

    account.record_top_p(model, 0.98, TopPSignal::Abnormal, 40);
    assert_eq!(account.status(40), "suspect");
}

#[test]
fn model_matching_explicit_top_p_and_frame_extraction_cover_edge_cases() {
    assert_eq!(watched(Some("gpt-6.3-astra")), Some("gpt-6.3-astra"));
    assert_eq!(
        watched(Some(" OpenAI/GPT-6.2-ASTRA-fast:high ")),
        Some("gpt-6.2-astra")
    );
    assert_eq!(watched(Some("gpt-6.2-sol")), None);

    assert!(!explicit_top_p(br#"{"model":"gpt-6.3-astra","input":"hi"}"#));
    assert!(!explicit_top_p(br#"{"input":[{"text":"top_p = 0.98"}]}"#));
    assert!(!explicit_top_p(br#"{"top_p":null}"#));
    assert!(explicit_top_p(br#"{"top_p":0.98}"#));
    assert!(explicit_top_p(br#"{"response":{"top_p":1}}"#));
    assert!(explicit_top_p(br#"{"top_p": "#));

    assert_eq!(
        extract_top_p_bytes(
            b"event: response.created\r\ndata: {\"response\":{\"top_p\":0.9808}}\r\n\r\n"
        ),
        Some(0.9808)
    );
    assert_eq!(
        extract_top_p_bytes(br#"{"type":"response.completed","response":{"top_p":1.0}}"#),
        Some(1.0)
    );
    assert_eq!(
        extract_top_p_bytes(br#"{"type":"response.failed","response":{"top_p":0.98}}"#),
        None
    );

    assert_eq!(classify_top_p(0.98), Some(TopPSignal::Abnormal));
    assert_eq!(classify_top_p(0.9808), Some(TopPSignal::Abnormal));
    assert_eq!(classify_top_p(1.0), Some(TopPSignal::Normal));
    assert_eq!(classify_top_p(0.9995), Some(TopPSignal::Normal));
    assert_eq!(classify_top_p(0.95), None);
}
