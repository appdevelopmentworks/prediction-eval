// Tauri command(invoke API, §10)。フロントは必ずこの層を経由して backend を呼ぶ。
// 株価取得・計算は Rust 側で行う(CORS 回避 / UI ブロック回避のため重い処理は spawn_blocking)。
use std::sync::{Arc, Mutex};

use chrono::{Duration, Local, NaiveDate};
use tauri::State;

use crate::data::{to_yahoo_symbol, CachedProvider, YahooProvider};
use crate::eval;
use crate::export;
use crate::import;
use crate::model::{
    AggregateResult, AppError, EvaluationConfig, EvaluationResult, PriceBar, Prediction,
};

/// 価格プロバイダ(キャッシュ付き)の共有ハンドル。Tauri の managed state として保持する。
pub type SharedProvider = Arc<Mutex<CachedProvider<YahooProvider>>>;

/// エントリーの非取引日フォールバック用に、予想日より前へ確保する余裕日数。
const ENTRY_LOOKBACK_DAYS: i64 = 10;

/// 基盤 scaffold の疎通確認用。
#[tauri::command]
pub fn ping(name: String) -> String {
    format!("pong: {name}")
}

/// CSV ファイルを取り込んで予想列に変換する(FR-1.1)。
#[tauri::command]
pub fn import_predictions_csv(path: String) -> Result<Vec<Prediction>, AppError> {
    let bytes = std::fs::read(&path).map_err(|e| AppError::Io(format!("{path}: {e}")))?;
    // 文字コード自動判定(UTF-8 / BOM / SJIS=CP932)。
    import::parse_predictions_csv_bytes(&bytes)
}

/// 単発の予想を受け取り検証して返す(FR-1.2)。v1 では保持はフロント側で行う。
#[tauri::command]
pub fn add_prediction(prediction: Prediction) -> Result<Prediction, AppError> {
    if prediction.code.trim().is_empty() {
        return Err(AppError::InvalidInput("code が空です".into()));
    }
    Ok(prediction)
}

/// 指定シンボルの日足を取得する(キャッシュ優先)。`symbol` は Yahoo 形式。
#[tauri::command]
pub async fn fetch_prices(
    provider: State<'_, SharedProvider>,
    symbol: String,
    start: NaiveDate,
    end: NaiveDate,
) -> Result<Vec<PriceBar>, AppError> {
    let provider = provider.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut guard = provider.lock().map_err(|e| AppError::Db(e.to_string()))?;
        guard.fetch(&symbol, start, end)
    })
    .await
    .map_err(|e| AppError::Io(e.to_string()))?
}

/// 予想群を評価して銘柄 × ホライズン別の結果を返す(§7 / FR-3)。
#[tauri::command]
pub async fn evaluate(
    provider: State<'_, SharedProvider>,
    predictions: Vec<Prediction>,
    config: EvaluationConfig,
) -> Result<Vec<EvaluationResult>, AppError> {
    let provider = provider.inner().clone();
    tauri::async_runtime::spawn_blocking(move || run_evaluation(&provider, predictions, config))
        .await
        .map_err(|e| AppError::Io(e.to_string()))?
}

/// 評価本体(同期)。取得失敗銘柄はスキップして継続する(FR-2.4)。
fn run_evaluation(
    provider: &SharedProvider,
    predictions: Vec<Prediction>,
    config: EvaluationConfig,
) -> Result<Vec<EvaluationResult>, AppError> {
    let today = Local::now().date_naive();
    let data_end = config.end_date.unwrap_or(today);

    let mut guard = provider.lock().map_err(|e| AppError::Db(e.to_string()))?;
    let mut results = Vec::new();

    for pred in &predictions {
        let start = pred.predicted_date - Duration::days(ENTRY_LOOKBACK_DAYS);
        if start > data_end {
            continue; // 予想日が評価終点より後 → 評価不能
        }

        // 銘柄の日足。取得失敗(銘柄不明・通信エラー)はスキップ(全体は止めない)。
        let symbol = to_yahoo_symbol(&pred.code, pred.market);
        let bars = match guard.fetch(&symbol, start, data_end) {
            Ok(b) => b,
            Err(_) => continue,
        };

        // ベンチマーク指数(任意)。失敗時は超過なしで継続。
        let bench_bars = match config.benchmark.resolve_symbol(pred.market) {
            Some(sym) => guard.fetch(sym, start, data_end).ok(),
            None => None,
        };

        for &horizon in &config.horizons {
            // ホライズンが評価終点を超える(まだ経過していない)ものは出さない。
            if pred.predicted_date + Duration::days(horizon as i64) > data_end {
                continue;
            }
            if let Ok(r) =
                eval::evaluate_one(pred, horizon, &bars, bench_bars.as_deref(), &config)
            {
                results.push(r);
            }
        }

        // 終了日が指定されていれば、その日を終点とする結果も併せて出す(§7.2)。
        if let Some(end) = config.end_date {
            if end >= pred.predicted_date {
                if let Ok(r) = eval::evaluate_to_exit(
                    pred,
                    eval::END_DATE_HORIZON,
                    end,
                    &bars,
                    bench_bars.as_deref(),
                    &config,
                ) {
                    results.push(r);
                }
            }
        }
    }

    Ok(results)
}

/// 銘柄別結果をホライズン別に集計する(§7.4 / FR-4)。
#[tauri::command]
pub fn aggregate(results: Vec<EvaluationResult>) -> Vec<AggregateResult> {
    eval::aggregate(&results)
}

/// 結果を CSV / JSON / JSONL でファイルに書き出す(FR-6.2)。
#[tauri::command]
pub fn export_results(
    results: Vec<EvaluationResult>,
    format: String,
    path: String,
) -> Result<(), AppError> {
    // Windows では CSV を SJIS(CP932)で書き出す(Excel 既定文字コード対策)。
    // JSON/JSONL は常に UTF-8(export::render_bytes 内で判定)。
    let bytes = export::render_bytes(&results, &format)?;
    std::fs::write(&path, bytes).map_err(|e| AppError::Io(format!("{path}: {e}")))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::PriceCache;
    use crate::model::{BenchmarkSpec, EntryRule, HitRule};

    // 添付サンプル CSV(50 銘柄)で import → 取得 → 評価 → 集計を端から端まで通す(§16-8)。
    // ネットワーク必須。`cargo test --lib commands::tests::e2e -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn e2e_sample_predictions() {
        let csv_path = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/sample-predictions.csv");
        let bytes = std::fs::read(csv_path).expect("サンプル CSV を読めること");
        let content = String::from_utf8_lossy(&bytes);
        let predictions = import::parse_predictions_csv(&content).expect("CSV をパースできること");
        assert_eq!(predictions.len(), 50);

        let provider: SharedProvider = Arc::new(Mutex::new(CachedProvider::new(
            YahooProvider::new().unwrap(),
            PriceCache::open_in_memory().unwrap(),
        )));

        let config = EvaluationConfig {
            // 予想日 2026-01-15 から 7/30/90 日が確実に経過した固定終点。
            end_date: Some(NaiveDate::from_ymd_opt(2026, 5, 29).unwrap()),
            horizons: vec![7, 30, 90],
            benchmark: BenchmarkSpec::Auto,
            hit_rule: HitRule::BySign,
            entry_rule: EntryRule::CloseOfPredictedDay,
        };

        let results = run_evaluation(&provider, predictions, config).expect("評価が走ること");
        assert!(!results.is_empty(), "少なくとも一部の銘柄が評価されること");

        // 全結果が妥当(超過リターン=リターン-ベンチが整合)。
        for r in &results {
            if let (Some(b), Some(x)) = (r.benchmark_return_pct, r.excess_return_pct) {
                assert!((x - (r.return_pct - b)).abs() < 1e-6);
            }
            assert!(r.return_curve.len() >= 1);
        }

        let agg = eval::aggregate(&results);
        println!("\n=== E2E 集計({} 結果) ===", results.len());
        for a in &agg {
            println!(
                "H={:>3}日 n={:>2} hit={:.1}% binom_p={:.4} meanRet={:+.2}% meanExcess={} t_p={}",
                a.horizon,
                a.n,
                a.hit_rate * 100.0,
                a.binomial_p_value,
                a.mean_return_pct,
                a.mean_excess_return_pct
                    .map(|v| format!("{v:+.2}%"))
                    .unwrap_or_else(|| "—".into()),
                a.t_p_value.map(|v| format!("{v:.4}")).unwrap_or_else(|| "—".into()),
            );
            assert!(a.hit_rate >= 0.0 && a.hit_rate <= 1.0);
            assert!(a.binomial_p_value >= 0.0 && a.binomial_p_value <= 1.0);
        }
    }
}
