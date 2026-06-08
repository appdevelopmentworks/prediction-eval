use std::collections::BTreeMap;

use super::stats;
use crate::model::{AggregateResult, EvaluationResult};

/// 銘柄別結果をホライズン別に集計する(§7.4 / FR-4)。
/// ホライズン昇順で返す。超過リターン統計はベンチマークがある結果のみで算出。
pub fn aggregate(results: &[EvaluationResult]) -> Vec<AggregateResult> {
    // ホライズンごとにグループ化(BTreeMap で昇順)。
    let mut groups: BTreeMap<u32, Vec<&EvaluationResult>> = BTreeMap::new();
    for r in results {
        groups.entry(r.horizon).or_default().push(r);
    }

    let mut out = Vec::with_capacity(groups.len());
    for (horizon, group) in groups {
        let n = group.len();
        let returns: Vec<f64> = group.iter().map(|r| r.return_pct).collect();
        let hit_count = group.iter().filter(|r| r.direction_hit).count();
        let win_count = returns.iter().filter(|&&x| x > 0.0).count();
        let loss_count = returns.iter().filter(|&&x| x < 0.0).count();

        // 超過リターン(ベンチマークがある結果のみ)。
        let excess: Vec<f64> = group.iter().filter_map(|r| r.excess_return_pct).collect();
        let (mean_excess, t_stat, t_p) = if excess.len() >= 2 {
            let m = stats::mean(&excess);
            let t = stats::t_statistic(&excess);
            let p = t.map(|t| stats::t_test_two_sided_p(t, (excess.len() - 1) as f64));
            (Some(m), t, p)
        } else if excess.len() == 1 {
            (Some(excess[0]), None, None)
        } else {
            (None, None, None)
        };

        out.push(AggregateResult {
            horizon,
            n,
            hit_count,
            hit_rate: if n > 0 { hit_count as f64 / n as f64 } else { 0.0 },
            binomial_p_value: stats::binomial_sf_inclusive(hit_count, n),
            mean_return_pct: stats::mean(&returns),
            median_return_pct: stats::median(&returns),
            win_count,
            loss_count,
            max_return_pct: returns.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
            min_return_pct: returns.iter().cloned().fold(f64::INFINITY, f64::min),
            mean_excess_return_pct: mean_excess,
            t_stat,
            t_p_value: t_p,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn result(horizon: u32, return_pct: f64, hit: bool, excess: Option<f64>) -> EvaluationResult {
        EvaluationResult {
            code: "X".into(),
            name: "x".into(),
            horizon,
            entry_date: NaiveDate::from_ymd_opt(2026, 1, 15).unwrap(),
            exit_date: NaiveDate::from_ymd_opt(2026, 1, 22).unwrap(),
            entry_price: 100.0,
            exit_price: 100.0 + return_pct,
            return_pct,
            pnl_per_share: return_pct,
            direction_hit: hit,
            benchmark_return_pct: excess.map(|_| 0.0),
            excess_return_pct: excess,
            mfe_pct: 0.0,
            mae_pct: 0.0,
            return_curve: vec![],
        }
    }

    #[test]
    fn groups_by_horizon_and_counts() {
        let results = vec![
            result(7, 5.0, true, Some(3.0)),
            result(7, -2.0, false, Some(-1.0)),
            result(7, 8.0, true, Some(4.0)),
            result(30, 1.0, true, None),
        ];
        let agg = aggregate(&results);
        assert_eq!(agg.len(), 2);

        let h7 = &agg[0];
        assert_eq!(h7.horizon, 7);
        assert_eq!(h7.n, 3);
        assert_eq!(h7.hit_count, 2);
        assert!((h7.hit_rate - 2.0 / 3.0).abs() < 1e-9);
        assert_eq!(h7.win_count, 2);
        assert_eq!(h7.loss_count, 1);
        assert!((h7.mean_return_pct - 11.0 / 3.0).abs() < 1e-9);
        assert!((h7.max_return_pct - 8.0).abs() < 1e-9);
        assert!((h7.min_return_pct - (-2.0)).abs() < 1e-9);
        // 超過 [3,-1,4]: mean = 2.0
        assert!((h7.mean_excess_return_pct.unwrap() - 2.0).abs() < 1e-9);
        assert!(h7.t_stat.is_some());

        let h30 = &agg[1];
        assert_eq!(h30.horizon, 30);
        assert_eq!(h30.n, 1);
        // ベンチマーク無し → 超過統計は None
        assert!(h30.mean_excess_return_pct.is_none());
    }

    #[test]
    fn binomial_in_aggregate() {
        // 10 件中 8 的中 → p = 56/1024
        let results: Vec<EvaluationResult> = (0..10)
            .map(|i| result(7, 1.0, i < 8, None))
            .collect();
        let agg = aggregate(&results);
        assert!((agg[0].binomial_p_value - 56.0 / 1024.0).abs() < 1e-12);
    }
}
