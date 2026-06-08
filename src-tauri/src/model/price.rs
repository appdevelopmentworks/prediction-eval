use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// 日足の 1 本(§9 model/price.rs)。
///
/// 価格系列の使い分け(§7.1, 重要):
/// - `adj_close`: 配当・分割を反映したトータルリターン調整系列(Yahoo `adjclose`)。
///   → リターン・超過リターン・MFE/MAE に使う。
/// - `split_adj_close`: 分割のみ調整した株価(Yahoo chart の `quote.close`)。
///   → 1 株あたり金額 `pnl_per_share`(円/$ の意味を保つ)に使う。
///
/// `open` / `high` / `low` / `close` は Yahoo chart の `quote`(=分割調整済・配当未調整)。
/// MFE/MAE で調整済 high/low が要る場合は `adj_close / close` 比率で当日内をスケールする。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PriceBar {
    pub date: NaiveDate,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub adj_close: f64,
    pub split_adj_close: f64,
    pub volume: u64,
}
