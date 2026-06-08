use chrono::NaiveDate;

use crate::model::{AppError, PriceBar};

/// 価格データプロバイダの抽象(§11.1 / §14-1)。
/// Yahoo 以外(J-Quants 等)は本 trait を実装して差し替える。
pub trait PriceProvider: Send {
    /// `[start, end]`(両端含む)の日足を取得する。
    /// `symbol` は各プロバイダのネイティブ形式(Yahoo なら `"7203.T"` / `"AAPL"` / `"^N225"`)。
    fn fetch_prices(
        &self,
        symbol: &str,
        start: NaiveDate,
        end: NaiveDate,
    ) -> Result<Vec<PriceBar>, AppError>;
}
