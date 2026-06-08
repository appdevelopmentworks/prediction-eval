use crate::model::Direction;

/// 単純リターン(%)。配当・分割調整済(adj_close)で計算する(§7.1)。
pub fn return_pct(entry_adj: f64, exit_adj: f64) -> f64 {
    (exit_adj - entry_adj) / entry_adj * 100.0
}

/// 1 株あたり金額変化。分割のみ調整した株価で計算し、円/$ の意味を保つ(§7.1)。
pub fn pnl_per_share(entry_split_adj: f64, exit_split_adj: f64) -> f64 {
    exit_split_adj - entry_split_adj
}

/// 超過リターン(%)= 銘柄リターン − ベンチマークリターン(§7.3)。
pub fn excess_return_pct(stock_return_pct: f64, benchmark_return_pct: f64) -> f64 {
    stock_return_pct - benchmark_return_pct
}

/// 方向的中の判定。`value` は判定に使う量(符号判定ならリターン、超過判定なら超過リターン)。
/// up は value > 0、down は value < 0 で的中(§7.3)。
pub fn direction_hit(direction: Direction, value: f64) -> bool {
    match direction {
        Direction::Up => value > 0.0,
        Direction::Down => value < 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn return_and_pnl() {
        assert!((return_pct(100.0, 110.0) - 10.0).abs() < 1e-9);
        assert!((return_pct(100.0, 90.0) + 10.0).abs() < 1e-9);
        assert!((pnl_per_share(1000.0, 1100.0) - 100.0).abs() < 1e-9);
    }

    #[test]
    fn excess() {
        assert!((excess_return_pct(8.0, 3.0) - 5.0).abs() < 1e-9);
    }

    #[test]
    fn hit_rules() {
        assert!(direction_hit(Direction::Up, 5.0));
        assert!(!direction_hit(Direction::Up, -1.0));
        assert!(direction_hit(Direction::Down, -2.0));
        assert!(!direction_hit(Direction::Down, 0.5));
        // ちょうど 0 はどちらも不的中
        assert!(!direction_hit(Direction::Up, 0.0));
        assert!(!direction_hit(Direction::Down, 0.0));
    }
}
