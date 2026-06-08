// 四季報 業績予想評価モジュール(v1.1, FR-5)の型のみを先置きする。
// v1 本体からは完全に独立しており、未使用でも v1 は動作する(§14-2)。
// 評価ロジック・command は将来のステップで別モジュールとして追加する。
use serde::{Deserialize, Serialize};

/// 四季報の予想数値(§6.2 / §9 model/forecast.rs)。手入力 or CSV 取り込み。
/// v1 では未使用(v1.1 で評価ロジックを別モジュールとして追加する)。
#[allow(dead_code)]
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuarterlyForecast {
    pub code: String,
    /// 対象決算期。例 `"2026/03"`。
    pub fiscal_period: String,
    pub forecast_revenue: f64,
    pub forecast_operating_income: f64,
    pub forecast_eps: f64,
    /// `"Shikiho"` 固定(将来 `Analyst` / `Company` に拡張可)。
    pub source: String,
}
