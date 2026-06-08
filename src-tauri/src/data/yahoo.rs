use std::time::Duration;

use chrono::{DateTime, NaiveDate, NaiveTime};
use serde::Deserialize;

use super::provider::PriceProvider;
use crate::model::{AppError, PriceBar};

const CHART_BASE: &str = "https://query1.finance.yahoo.com/v8/finance/chart/";
// 非公式 API のため、ブラウザ相当の UA を付ける(既定 UA だと弾かれることがある)。
const USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36";

/// Yahoo Finance v8 chart エンドポイントを使う `PriceProvider` 実装(§11.2)。
/// 非公式 API なのでリトライ/バックオフを内蔵する(NFR-3)。
pub struct YahooProvider {
    client: reqwest::blocking::Client,
    max_retries: u32,
    base_url: String,
}

impl YahooProvider {
    pub fn new() -> Result<Self, AppError> {
        let client = reqwest::blocking::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|e| AppError::Network(e.to_string()))?;
        Ok(Self {
            client,
            max_retries: 3,
            base_url: CHART_BASE.to_string(),
        })
    }

    fn fetch_body(&self, symbol: &str, period1: i64, period2: i64) -> Result<String, AppError> {
        let url = format!("{}{}", self.base_url, symbol);
        let mut last_err = AppError::Network("unknown".into());

        for attempt in 0..=self.max_retries {
            let resp = self
                .client
                .get(&url)
                .query(&[
                    ("period1", period1.to_string()),
                    ("period2", period2.to_string()),
                    ("interval", "1d".to_string()),
                    ("events", "div,splits".to_string()),
                ])
                .send();

            match resp {
                Ok(r) => {
                    let status = r.status();
                    // 404 は銘柄不明として即時に返す(リトライ不要)。
                    if status.as_u16() == 404 {
                        return Err(AppError::SymbolNotFound(symbol.to_string()));
                    }
                    // 429 / 5xx は一時的とみなしてバックオフ。
                    if status.as_u16() == 429 || status.is_server_error() {
                        last_err = AppError::Network(format!("{symbol}: HTTP {status}"));
                    } else {
                        return r.text().map_err(|e| AppError::Network(e.to_string()));
                    }
                }
                Err(e) => {
                    last_err = AppError::Network(format!("{symbol}: {e}"));
                }
            }

            if attempt < self.max_retries {
                // 指数バックオフ: 400ms, 800ms, 1600ms ...
                let backoff = 400u64 * (1u64 << attempt);
                std::thread::sleep(Duration::from_millis(backoff));
            }
        }
        Err(last_err)
    }
}

impl PriceProvider for YahooProvider {
    fn fetch_prices(
        &self,
        symbol: &str,
        start: NaiveDate,
        end: NaiveDate,
    ) -> Result<Vec<PriceBar>, AppError> {
        // period1=start 00:00 UTC、period2=end+1日(終了日を含めるため)。
        let p1 = start
            .and_time(NaiveTime::MIN)
            .and_utc()
            .timestamp();
        let p2 = (end + chrono::Duration::days(1))
            .and_time(NaiveTime::MIN)
            .and_utc()
            .timestamp();
        let body = self.fetch_body(symbol, p1, p2)?;
        parse_chart_json(&body, symbol)
    }
}

// ---- レスポンス JSON 型(§11.2) -------------------------------------------

#[derive(Deserialize)]
struct ChartResponse {
    chart: Chart,
}

#[derive(Deserialize)]
struct Chart {
    result: Option<Vec<ChartResult>>,
    error: Option<YahooError>,
}

#[derive(Deserialize)]
struct YahooError {
    #[allow(dead_code)]
    code: String,
    description: String,
}

#[derive(Deserialize)]
struct ChartResult {
    meta: Meta,
    timestamp: Option<Vec<i64>>,
    indicators: Indicators,
}

#[derive(Deserialize)]
struct Meta {
    /// 取引所ローカル時刻への UTC オフセット(秒)。日付の確定に使う。
    #[serde(default)]
    gmtoffset: i64,
}

#[derive(Deserialize)]
struct Indicators {
    quote: Vec<Quote>,
    #[serde(default)]
    adjclose: Option<Vec<AdjClose>>,
}

#[derive(Deserialize, Default)]
struct Quote {
    #[serde(default)]
    open: Vec<Option<f64>>,
    #[serde(default)]
    high: Vec<Option<f64>>,
    #[serde(default)]
    low: Vec<Option<f64>>,
    #[serde(default)]
    close: Vec<Option<f64>>,
    #[serde(default)]
    volume: Vec<Option<u64>>,
}

#[derive(Deserialize)]
struct AdjClose {
    #[serde(default)]
    adjclose: Vec<Option<f64>>,
}

/// chart レスポンス(JSON 文字列)を `PriceBar` 列へ変換する純関数。
/// 値が欠損(null)の日はスキップする。`adjclose` 欠損時は `close` で代替。
pub fn parse_chart_json(body: &str, symbol: &str) -> Result<Vec<PriceBar>, AppError> {
    let parsed: ChartResponse =
        serde_json::from_str(body).map_err(|e| AppError::Parse(format!("{symbol}: {e}")))?;

    if let Some(err) = parsed.chart.error {
        // Yahoo が code="Not Found" 等を返すケース。
        return Err(AppError::SymbolNotFound(format!(
            "{symbol}: {}",
            err.description
        )));
    }

    let result = parsed
        .chart
        .result
        .and_then(|mut v| if v.is_empty() { None } else { Some(v.remove(0)) })
        .ok_or_else(|| AppError::NoData(symbol.to_string()))?;

    let timestamps = result
        .timestamp
        .ok_or_else(|| AppError::NoData(symbol.to_string()))?;
    let quote = result
        .indicators
        .quote
        .into_iter()
        .next()
        .unwrap_or_default();
    let adjclose = result
        .indicators
        .adjclose
        .and_then(|v| v.into_iter().next())
        .map(|a| a.adjclose)
        .unwrap_or_default();

    let gmtoffset = result.meta.gmtoffset;
    let mut bars = Vec::with_capacity(timestamps.len());

    for (i, &ts) in timestamps.iter().enumerate() {
        // close 欠損の日は無効としてスキップ。
        let close = match quote.close.get(i).copied().flatten() {
            Some(c) => c,
            None => continue,
        };
        let open = quote.open.get(i).copied().flatten().unwrap_or(close);
        let high = quote.high.get(i).copied().flatten().unwrap_or(close);
        let low = quote.low.get(i).copied().flatten().unwrap_or(close);
        let volume = quote.volume.get(i).copied().flatten().unwrap_or(0);
        // adjclose 欠損時は close(=分割調整済)で代替。
        let adj_close = adjclose.get(i).copied().flatten().unwrap_or(close);

        // 取引所ローカル日付を確定(unix + gmtoffset を UTC 日付として読む)。
        let date = DateTime::from_timestamp(ts + gmtoffset, 0)
            .ok_or_else(|| AppError::Parse(format!("{symbol}: invalid timestamp {ts}")))?
            .date_naive();

        bars.push(PriceBar {
            date,
            open,
            high,
            low,
            close,
            adj_close,
            // §7.1: 1 株あたり金額用は分割のみ調整(= Yahoo quote.close)。
            split_adj_close: close,
            volume,
        });
    }

    if bars.is_empty() {
        return Err(AppError::NoData(symbol.to_string()));
    }
    Ok(bars)
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2 営業日分の最小フィクスチャ(JST: gmtoffset=32400)。
    const SAMPLE: &str = r#"{
      "chart": {
        "result": [
          {
            "meta": { "gmtoffset": 32400 },
            "timestamp": [1736899200, 1736985600],
            "indicators": {
              "quote": [
                {
                  "open":  [100.0, 102.0],
                  "high":  [105.0, 108.0],
                  "low":   [ 99.0, 101.0],
                  "close": [104.0, 107.0],
                  "volume":[1000,  1200]
                }
              ],
              "adjclose": [ { "adjclose": [103.5, 106.4] } ]
            }
          }
        ],
        "error": null
      }
    }"#;

    #[test]
    fn parses_two_bars() {
        let bars = parse_chart_json(SAMPLE, "TEST.T").unwrap();
        assert_eq!(bars.len(), 2);
        assert_eq!(bars[0].close, 104.0);
        assert_eq!(bars[0].split_adj_close, 104.0); // 分割のみ調整 = close
        assert_eq!(bars[0].adj_close, 103.5); // 配当・分割調整
        assert_eq!(bars[1].high, 108.0);
        assert_eq!(bars[1].volume, 1200);
        // 1736899200 + 32400(JST) = 2025-01-15
        assert_eq!(bars[0].date, NaiveDate::from_ymd_opt(2025, 1, 15).unwrap());
    }

    #[test]
    fn null_close_is_skipped() {
        let json = r#"{"chart":{"result":[{"meta":{"gmtoffset":0},
          "timestamp":[1736899200,1736985600],
          "indicators":{"quote":[{"close":[null,50.0]}],"adjclose":[{"adjclose":[null,49.0]}]}}],
          "error":null}}"#;
        let bars = parse_chart_json(json, "X").unwrap();
        assert_eq!(bars.len(), 1);
        assert_eq!(bars[0].close, 50.0);
    }

    // ライブ疎通確認(ネットワーク必要)。`cargo test -- --ignored` で実行。
    #[test]
    #[ignore]
    fn live_fetch_aapl() {
        let p = YahooProvider::new().unwrap();
        let bars = p
            .fetch_prices(
                "AAPL",
                NaiveDate::from_ymd_opt(2026, 1, 5).unwrap(),
                NaiveDate::from_ymd_opt(2026, 1, 16).unwrap(),
            )
            .unwrap();
        assert!(!bars.is_empty(), "AAPL のバーが取得できること");
        assert!(bars.iter().all(|b| b.close > 0.0));
    }

    #[test]
    #[ignore]
    fn live_fetch_jp_new_code() {
        // 新コード体系(155A)の Yahoo シンボル実在確認(§15)。
        let p = YahooProvider::new().unwrap();
        let bars = p.fetch_prices(
            "155A.T",
            NaiveDate::from_ymd_opt(2026, 1, 5).unwrap(),
            NaiveDate::from_ymd_opt(2026, 1, 16).unwrap(),
        );
        println!("155A.T -> {:?}", bars.as_ref().map(|b| b.len()));
        assert!(bars.is_ok(), "155A.T が取得できること: {bars:?}");
    }

    #[test]
    fn yahoo_error_maps_to_symbol_not_found() {
        let json = r#"{"chart":{"result":null,"error":{"code":"Not Found","description":"No data found, symbol may be delisted"}}}"#;
        let err = parse_chart_json(json, "BADSYM").unwrap_err();
        matches!(err, AppError::SymbolNotFound(_));
    }
}
