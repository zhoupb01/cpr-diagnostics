//! 每个账号的降智预警状态、指纹识别结果和最后使用时间

use super::{
    marker::{Account, TopPSignal},
    store::Store,
};
use gateway_plugin_sdk::client::HostClient;
use serde_json::{Value, json};

pub(crate) struct Health {
    markers: Store<Account>,
    last_used: Store<u64>,
    now: fn() -> u64,
}

impl Health {
    pub(crate) fn new(now: fn() -> u64) -> Self {
        Self {
            markers: Store::new("marker_health"),
            last_used: Store::new("last_used"),
            now,
        }
    }

    pub(crate) fn now(&self) -> u64 {
        (self.now)()
    }

    pub(crate) fn record_top_p(&self, id: &str, model: &str, top_p: f64, signal: TopPSignal) {
        let now = (self.now)();
        self.markers.update(id, |account| {
            let before = account.status(now);
            account.record_top_p(model, top_p, signal, now);
            account.status(now) != before
        });
    }

    pub(crate) fn record_fingerprint(&self, id: &str, predicted_model: &str, degraded: bool) {
        let now = (self.now)();
        self.markers.update(id, |account| {
            account.record_fingerprint(predicted_model, degraded, now);
            true
        });
    }

    // 完成事件不保证按顺序到
    pub(crate) fn used(&self, id: &str, at: u64) {
        self.last_used.update(id, |last| {
            *last = at.max(*last);
            false
        });
    }

    pub(crate) fn used_now(&self, id: &str) {
        self.used(id, (self.now)());
    }

    pub(crate) fn report(&self) -> Value {
        let now = (self.now)();
        let rows: Vec<_> = self
            .markers
            .ledger()
            .accounts
            .iter()
            .map(|(id, account)| {
                let mut row = json!(account);
                row["accountId"] = json!(id);
                row["status"] = json!(account.status(now));
                row
            })
            .collect();
        json!({"accounts":rows, "lastUsedMs":self.last_used.ledger().accounts})
    }

    pub(crate) async fn load(&self, host: &HostClient) {
        self.markers.load(host).await;
        self.last_used.load(host).await;
    }

    pub(crate) async fn save(&self, host: &HostClient) {
        let now = (self.now)();
        self.markers.save(host, now).await;
        self.last_used.save(host, now).await;
    }
}
