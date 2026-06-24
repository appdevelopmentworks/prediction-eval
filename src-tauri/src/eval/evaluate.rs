use chrono::{Duration, NaiveDate};

use super::{excursion, returns, series};
use crate::model::{
    AppError, EvaluationConfig, EvaluationResult, HitRule, PriceBar, Prediction,
};

/// 終了日基準の結果を表す区分値(`EvaluationResult.horizon`)。固定ホライズン(日数)とは
/// 衝突しないよう 0 を予約する。UI 側は 0 を「終了日」と表示する。
pub const END_DATE_HORIZON: u32 = 0;

/// 1 銘柄 × 1 ホライズンを評価する(§7.2/§7.3)。イグジットは `predicted_date + horizon`。
pub fn evaluate_one(
    pred: &Prediction,
    horizon: u32,
    bars: &[PriceBar],
    bench_bars: Option<&[PriceBar]>,
    config: &EvaluationConfig,
) -> Result<EvaluationResult, AppError> {
    let target = pred.predicted_date + Duration::days(horizon as i64);
    evaluate_to_exit(pred, horizon, target, bars, bench_bars, config)
}

/// 1 銘柄を、指定した終点日 `exit_target` までで評価して `EvaluationResult` を組み立てる。
/// `horizon` は結果に格納する区分ラベル(固定ホライズンなら日数、終了日指定なら `END_DATE_HORIZON`)。
///
/// - `bars`: 当該銘柄の日足(predicted_date 以前を含み exit までを覆う)。日付昇順。
/// - `bench_bars`: ベンチマーク指数の日足(任意)。`None` なら超過リターンは出さない。
///
/// 各価格系列は §7.1 に従い使い分ける(リターン=adj_close、金額=split_adj_close)。
pub fn evaluate_to_exit(
    pred: &Prediction,
    horizon: u32,
    exit_target: NaiveDate,
    bars: &[PriceBar],
    bench_bars: Option<&[PriceBar]>,
    config: &EvaluationConfig,
) -> Result<EvaluationResult, AppError> {
    // エントリー: 予想日以前で最も近い取引日(既定ルール CloseOfPredictedDay)。
    let entry = series::bar_on_or_before(bars, pred.predicted_date)
        .ok_or_else(|| AppError::NoData(format!("{}: エントリー日に価格なし", pred.code)))?;

    // イグジット: 終点日以前で最も近い取引日。
    let exit = series::bar_on_or_before(bars, exit_target)
        .ok_or_else(|| AppError::NoData(format!("{}: イグジット日に価格なし", pred.code)))?;

    let return_pct = returns::return_pct(entry.adj_close, exit.adj_close);
    let pnl_per_share = returns::pnl_per_share(entry.split_adj_close, exit.split_adj_close);

    // ベンチマーク: 同一カレンダー日を各指数の直近取引日へ対応させる(JP/US 祝日差吸収)。
    let (benchmark_return_pct, excess_return_pct) = match bench_bars {
        Some(bb) => match (
            series::bar_on_or_before(bb, entry.date),
            series::bar_on_or_before(bb, exit.date),
        ) {
            (Some(be), Some(bx)) => {
                let br = returns::return_pct(be.adj_close, bx.adj_close);
                (Some(br), Some(returns::excess_return_pct(return_pct, br)))
            }
            _ => (None, None),
        },
        None => (None, None),
    };

    // 的中判定: ByExcess かつ超過が取れるときは超過の符号、それ以外はリターンの符号。
    let hit_value = match (config.hit_rule, excess_return_pct) {
        (HitRule::ByExcess, Some(x)) => x,
        _ => return_pct,
    };
    let direction_hit = returns::direction_hit(pred.direction, hit_value);

    // MFE/MAE と日次累積リターン曲線(エントリー基準, FR-3.6)。
    let win = series::window(bars, entry.date, exit.date);
    let (mfe_pct, mae_pct) = excursion::excursion(pred.direction, entry.adj_close, win);
    let return_curve = win
        .iter()
        .map(|b| (b.date, returns::return_pct(entry.adj_close, b.adj_close)))
        .collect();

    Ok(EvaluationResult {
        code: pred.code.clone(),
        name: pred.name.clone(),
        horizon,
        entry_date: entry.date,
        exit_date: exit.date,
        entry_price: entry.adj_close,
        exit_price: exit.adj_close,
        return_pct,
        pnl_per_share,
        direction_hit,
        benchmark_return_pct,
        excess_return_pct,
        mfe_pct,
        mae_pct,
        return_curve,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{BenchmarkSpec, Direction, EntryRule, HitRule, Market};
    use chrono::NaiveDate;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    fn bar(date: &str, h: f64, l: f64, c: f64, adj: f64, split_adj: f64) -> PriceBar {
        PriceBar {
            date: d(date),
            open: c,
            high: h,
            low: l,
            close: c,
            adj_close: adj,
            split_adj_close: split_adj,
            volume: 0,
        }
    }

    fn config(hit_rule: HitRule) -> EvaluationConfig {
        EvaluationConfig {
            end_date: None,
            horizons: vec![7],
            benchmark: BenchmarkSpec::Auto,
            hit_rule,
            entry_rule: EntryRule::CloseOfPredictedDay,
        }
    }

    fn pred(direction: Direction) -> Prediction {
        Prediction {
            code: "7203".into(),
            name: "トヨタ".into(),
            market: Market::Jp,
            predicted_date: d("2026-01-15"),
            direction,
            target_price: None,
            confidence: None,
            score: None,
        }
    }

    fn stock_bars() -> Vec<PriceBar> {
        vec![
            bar("2026-01-15", 100.0, 100.0, 100.0, 100.0, 1000.0), // entry
            bar("2026-01-16", 104.0, 99.0, 103.0, 103.0, 1030.0),
            bar("2026-01-21", 109.0, 101.0, 105.0, 105.0, 1050.0),
            bar("2026-01-22", 112.0, 108.0, 110.0, 110.0, 1100.0), // exit(=entry+7)
        ]
    }

    fn bench_bars() -> Vec<PriceBar> {
        vec![
            bar("2026-01-15", 200.0, 200.0, 200.0, 200.0, 200.0),
            bar("2026-01-22", 206.0, 206.0, 206.0, 206.0, 206.0),
        ]
    }

    #[test]
    fn up_full_metrics_match_hand_calc() {
        let r = evaluate_one(
            &pred(Direction::Up),
            7,
            &stock_bars(),
            Some(&bench_bars()),
            &config(HitRule::BySign),
        )
        .unwrap();

        assert_eq!(r.entry_date, d("2026-01-15"));
        assert_eq!(r.exit_date, d("2026-01-22"));
        assert!((r.return_pct - 10.0).abs() < 1e-9); // (110-100)/100
        assert!((r.pnl_per_share - 100.0).abs() < 1e-9); // 1100-1000
        assert!(r.direction_hit);
        // ベンチ +3% → 超過 +7%
        assert!((r.benchmark_return_pct.unwrap() - 3.0).abs() < 1e-9);
        assert!((r.excess_return_pct.unwrap() - 7.0).abs() < 1e-9);
        // MFE=12(22日高112), MAE=-1(16日安99)
        assert!((r.mfe_pct - 12.0).abs() < 1e-9, "mfe={}", r.mfe_pct);
        assert!((r.mae_pct - (-1.0)).abs() < 1e-9, "mae={}", r.mae_pct);
        // 曲線: 4 点、末尾 10%
        assert_eq!(r.return_curve.len(), 4);
        assert!((r.return_curve.last().unwrap().1 - 10.0).abs() < 1e-9);
    }

    #[test]
    fn non_trading_predicted_date_falls_back() {
        // 予想日を日曜 1/18 にしても、直近取引日 1/16 をエントリーにする。
        let mut p = pred(Direction::Up);
        p.predicted_date = d("2026-01-18");
        let r = evaluate_one(&p, 7, &stock_bars(), None, &config(HitRule::BySign)).unwrap();
        assert_eq!(r.entry_date, d("2026-01-16"));
    }

    #[test]
    fn by_excess_hit_rule_uses_excess_sign() {
        // 銘柄リターンは +10% だが、ベンチが +12% なら超過は負 → up は不的中。
        let bench = vec![
            bar("2026-01-15", 200.0, 200.0, 200.0, 200.0, 200.0),
            bar("2026-01-22", 224.0, 224.0, 224.0, 224.0, 224.0), // +12%
        ];
        let r = evaluate_one(
            &pred(Direction::Up),
            7,
            &stock_bars(),
            Some(&bench),
            &config(HitRule::ByExcess),
        )
        .unwrap();
        assert!(r.excess_return_pct.unwrap() < 0.0);
        assert!(!r.direction_hit);
    }

    #[test]
    fn evaluate_to_exit_uses_specified_end_date() {
        // 終点を 2026-01-21(ホライズンではない任意日)にすると、その直近取引日 21 で評価。
        let r = evaluate_to_exit(
            &pred(Direction::Up),
            END_DATE_HORIZON,
            d("2026-01-21"),
            &stock_bars(),
            None,
            &config(HitRule::BySign),
        )
        .unwrap();
        assert_eq!(r.horizon, END_DATE_HORIZON);
        assert_eq!(r.exit_date, d("2026-01-21"));
        assert!((r.return_pct - 5.0).abs() < 1e-9); // (105-100)/100
    }

    #[test]
    fn evaluate_to_exit_non_trading_end_date_falls_back() {
        // 終点を日曜 2026-01-25 にしても、直近取引日 22 で評価。
        let r = evaluate_to_exit(
            &pred(Direction::Up),
            END_DATE_HORIZON,
            d("2026-01-25"),
            &stock_bars(),
            None,
            &config(HitRule::BySign),
        )
        .unwrap();
        assert_eq!(r.exit_date, d("2026-01-22"));
    }
}
