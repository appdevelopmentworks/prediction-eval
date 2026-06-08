use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use super::prediction::Market;

/// エントリー価格ルール(§14-4)。v1 は `CloseOfPredictedDay` のみ実装。
/// 他の variant は将来の拡張点として型だけ用意しておく。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum EntryRule {
    /// 予想日の調整済み終値をエントリーとする(既定)。
    CloseOfPredictedDay,
    /// 翌営業日の始値(v2)。
    OpenNextDay,
    /// VWAP(v2)。
    Vwap,
}

impl Default for EntryRule {
    fn default() -> Self {
        EntryRule::CloseOfPredictedDay
    }
}

/// 方向的中の判定ルール(§7.3 / FR-3.3)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HitRule {
    /// リターン符号で判定(既定)。
    BySign,
    /// ベンチマーク超過で判定。
    ByExcess,
}

impl Default for HitRule {
    fn default() -> Self {
        HitRule::BySign
    }
}

/// ベンチマーク指数の指定(§11.3)。`Auto` は市場から自動選択。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BenchmarkSpec {
    /// JP → 日経225 / US → S&P500 を自動選択。
    Auto,
    Nikkei225,
    Topix,
    Sp500,
    /// ベンチマークなし(超過リターンを算出しない)。
    Off,
}

impl Default for BenchmarkSpec {
    fn default() -> Self {
        BenchmarkSpec::Auto
    }
}

impl BenchmarkSpec {
    /// 対象市場に応じた Yahoo の指数シンボルを返す。`Off` の場合は `None`。
    ///
    /// TOPIX(`^TOPX`)は不安定な場合があるため、運用で問題が出れば
    /// 連動 ETF `1306.T` を代理に切り替える余地を残す(§11.3)。
    pub fn resolve_symbol(&self, market: Market) -> Option<&'static str> {
        match self {
            BenchmarkSpec::Off => None,
            BenchmarkSpec::Nikkei225 => Some("^N225"),
            BenchmarkSpec::Topix => Some("^TOPX"),
            BenchmarkSpec::Sp500 => Some("^GSPC"),
            BenchmarkSpec::Auto => Some(match market {
                Market::Jp => "^N225",
                Market::Us => "^GSPC",
            }),
        }
    }
}

/// 評価設定(§9 model/result.rs)。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluationConfig {
    /// 評価の終点。`None` なら「今日」。指定があればその日基準の評価も併せて出す。
    #[serde(default)]
    pub end_date: Option<NaiveDate>,
    /// ホライズン(日数)。例: `[7, 30, 90, 180]`。
    pub horizons: Vec<u32>,
    /// ベンチマーク指定。
    #[serde(default)]
    pub benchmark: BenchmarkSpec,
    /// 的中判定ルール。
    #[serde(default)]
    pub hit_rule: HitRule,
    /// エントリー価格ルール(v1 は CloseOfPredictedDay のみ)。
    #[serde(default)]
    pub entry_rule: EntryRule,
}

/// 銘柄 × ホライズン 単位の評価結果(§9)。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvaluationResult {
    pub code: String,
    pub name: String,
    pub horizon: u32,
    pub entry_date: NaiveDate,
    pub exit_date: NaiveDate,
    pub entry_price: f64,
    pub exit_price: f64,
    pub return_pct: f64,
    pub pnl_per_share: f64,
    pub direction_hit: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub benchmark_return_pct: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excess_return_pct: Option<f64>,
    pub mfe_pct: f64,
    pub mae_pct: f64,
    /// 日次累積リターン(%)。エントリー基準。UI のリターン曲線描画用(FR-3.6)。
    pub return_curve: Vec<(NaiveDate, f64)>,
}

/// 銘柄群 × ホライズン 単位の集計結果(§9)。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AggregateResult {
    pub horizon: u32,
    pub n: usize,
    pub hit_count: usize,
    pub hit_rate: f64,
    pub binomial_p_value: f64,
    pub mean_return_pct: f64,
    pub median_return_pct: f64,
    pub win_count: usize,
    pub loss_count: usize,
    pub max_return_pct: f64,
    pub min_return_pct: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mean_excess_return_pct: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub t_stat: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub t_p_value: Option<f64>,
}
