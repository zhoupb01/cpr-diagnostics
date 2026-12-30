//! 离线加载内置 lmfpd 指纹库并对模型回答做降智归因判定

use super::marker::normalize_model;
use lmfpd::{Challenge, Decision, Detector, LoadOptions, Output};
use ruzstd::decoding::StreamingDecoder;
use serde::Serialize;
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};

const BUNDLE_JSON: &[u8] = include_bytes!("../../data/bundle.json");
const DETECTOR_ZST: &[u8] = include_bytes!("../../data/shared_detector.bin.zst");
const CACHE_FILE: &str = "cpr-diagnostics-lmfpd-20261227.bin";
pub(crate) const DEGRADED_MODEL: &str = "gpt-5.6-luna";

const DEGRADED_CONFIRM_PROB: f64 = 0.60;
const DEGRADED_SUSPECT_PROB: f64 = 0.25;
const MIN_TOP_PROB: f64 = 0.20;
const TOP_CANDIDATES: usize = 5;

static DETECTOR: OnceLock<Result<Detector, String>> = OnceLock::new();

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Verdict {
    Degraded,
    Normal,
    Inconclusive,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Candidate {
    pub(crate) model: String,
    pub(crate) family: String,
    pub(crate) probability: Option<f64>,
    pub(crate) score: f64,
}

#[derive(Clone, Debug)]
pub(crate) struct Evaluation {
    pub(crate) verdict: Verdict,
    pub(crate) prediction: Option<String>,
    pub(crate) probability: Option<f64>,
    pub(crate) valid_rounds: usize,
    pub(crate) candidates: Vec<Candidate>,
}

fn cache_path() -> PathBuf {
    std::env::temp_dir().join(CACHE_FILE)
}

fn materialize_cache(path: &Path) -> Result<(), String> {
    let mut decoder = StreamingDecoder::new(DETECTOR_ZST)
        .map_err(|error| format!("指纹库解压初始化失败：{error}"))?;
    let mut detector_bytes = Vec::with_capacity(14 * 1024 * 1024);
    decoder
        .read_to_end(&mut detector_bytes)
        .map_err(|error| format!("指纹库解压失败：{error}"))?;
    let bundle_len = u32::try_from(BUNDLE_JSON.len())
        .map_err(|_| "指纹库元数据长度超限".to_owned())?;
    let mut cache_bytes = Vec::with_capacity(4 + BUNDLE_JSON.len() + detector_bytes.len());
    cache_bytes.extend_from_slice(&bundle_len.to_le_bytes());
    cache_bytes.extend_from_slice(BUNDLE_JSON);
    cache_bytes.extend_from_slice(&detector_bytes);

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let temp = path.with_extension(format!("tmp-{}-{stamp}", std::process::id()));
    fs::write(&temp, &cache_bytes).map_err(|error| format!("写入指纹库缓存失败：{error}"))?;
    if let Err(error) = fs::rename(&temp, path) {
        let _ = fs::remove_file(&temp);
        if !path.exists() {
            return Err(format!("替换指纹库缓存失败：{error}"));
        }
    }
    Ok(())
}

fn load_from_cache(path: PathBuf) -> Result<Detector, String> {
    let options = LoadOptions {
        sources: Vec::new(),
        cache: path,
        ttl: f64::INFINITY,
    };
    Detector::load(&options).map_err(|error| error.to_string())
}

pub(crate) fn detector() -> Result<&'static Detector, String> {
    let result = DETECTOR.get_or_init(|| {
        let path = cache_path();
        if path.exists()
            && let Ok(loaded) = load_from_cache(path.clone())
        {
            return Ok(loaded);
        }
        materialize_cache(&path)?;
        load_from_cache(path)
    });
    result.as_ref().map_err(Clone::clone)
}

pub(crate) fn challenges(rounds: usize) -> Result<Vec<Challenge>, String> {
    lmfpd::generate_challenges(rounds).map_err(|error| format!("生成指纹题目失败：{error}"))
}

pub(crate) fn minimum_numbers(expected_count: u64) -> usize {
    80_u64.max((expected_count * 55).div_ceil(100)) as usize
}

pub(crate) fn parse_count(text: &str) -> usize {
    lmfpd::parse_numbers(text).len()
}

pub(crate) fn evaluate(requested_model: &str, outputs: &[Output]) -> Result<Evaluation, String> {
    let analysis = detector()?
        .analyze(outputs, false)
        .map_err(|error| format!("指纹评分失败：{error}"))?;
    let candidates = analysis
        .results
        .iter()
        .take(TOP_CANDIDATES)
        .map(|item| Candidate {
            model: item.model.clone(),
            family: item.family.clone(),
            probability: item.probability,
            score: item.score,
        })
        .collect();
    let requested_degraded = normalize_model(requested_model).eq_ignore_ascii_case(DEGRADED_MODEL);
    let prediction = (!analysis.prediction.is_empty()).then(|| analysis.prediction.clone());
    let verdict = match analysis.decision {
        Decision::Scored => {
            let degraded_prob = analysis
                .results
                .iter()
                .find(|item| item.model == DEGRADED_MODEL)
                .and_then(|item| item.probability)
                .unwrap_or(0.0);
            let top_prob = analysis.probability.unwrap_or(0.0);
            if !requested_degraded
                && analysis.prediction == DEGRADED_MODEL
                && degraded_prob >= DEGRADED_CONFIRM_PROB
            {
                Verdict::Degraded
            } else if (!requested_degraded
                && (analysis.prediction == DEGRADED_MODEL || degraded_prob >= DEGRADED_SUSPECT_PROB))
                || top_prob < MIN_TOP_PROB
            {
                Verdict::Inconclusive
            } else {
                Verdict::Normal
            }
        }
        Decision::Partial => {
            if !requested_degraded && analysis.prediction == DEGRADED_MODEL {
                Verdict::Degraded
            } else {
                Verdict::Normal
            }
        }
        Decision::Unscorable | Decision::NotModel => Verdict::Inconclusive,
    };
    Ok(Evaluation {
        verdict,
        prediction,
        probability: analysis.probability,
        valid_rounds: analysis.used_outputs,
        candidates,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_bank_loads_offline_and_scores_minimum_numbers() {
        let loaded = detector().expect("embedded bank should load offline");
        assert!(!loaded.built_at().is_empty());
        assert_eq!(minimum_numbers(300), 165);
        assert_eq!(minimum_numbers(100), 80);
        let list = challenges(3).expect("should generate 3 challenges");
        assert_eq!(list.len(), 3);
    }
}
