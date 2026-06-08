use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// 対象市場。CSV で省略された場合はコード書式から推定する(§6.1)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Market {
    Jp,
    Us,
}

impl Market {
    /// コード書式から市場を推定する。
    /// 先頭が数字なら日本株(例 `7203` / `155A`)、英字始まりなら米株(例 `AAPL`)。
    pub fn infer_from_code(code: &str) -> Market {
        match code.trim().chars().next() {
            Some(c) if c.is_ascii_digit() => Market::Jp,
            _ => Market::Us,
        }
    }
}

/// 予想方向(§6.1)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Up,
    Down,
}

/// 1 件の方向予想(§9 model/prediction.rs)。
/// `confidence` / `score` / `target_price` は将来の拡張(§14-3)用の任意列。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Prediction {
    pub code: String,
    pub name: String,
    pub market: Market,
    pub predicted_date: NaiveDate,
    pub direction: Direction,

    // 拡張用(任意)。列が存在するときだけ該当メトリクスを有効化する。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_price: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>, // 0..1 → 将来キャリブレーション
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<f64>, // 将来 Rank IC
}
