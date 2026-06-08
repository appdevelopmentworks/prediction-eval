use crate::model::{Direction, PriceBar};

/// 期間中の最大含み益(MFE)/最大含み損(MAE)を % で返す(§7.3)。
///
/// 戻り値は `(mfe_pct, mae_pct)`。MFE ≥ 0(最良の含み益)、MAE ≤ 0(最悪の含み損)が基本。
/// 調整済み high/low は当日の `adj_close / close` 比率で日中値をスケールして得る
/// (Yahoo は調整済みの high/low を直接返さないため)。
///
/// - up 予想: 上昇が利益。`mfe = max((adj_high-entry)/entry)`、`mae = min((adj_low-entry)/entry)`
/// - down 予想: 下落が利益。high/low と符号を反転し
///   `mfe = max((entry-adj_low)/entry)`、`mae = min((entry-adj_high)/entry)`
pub fn excursion(direction: Direction, entry_adj: f64, window: &[PriceBar]) -> (f64, f64) {
    let mut mfe = f64::NEG_INFINITY;
    let mut mae = f64::INFINITY;

    for b in window {
        let factor = if b.close > 0.0 {
            b.adj_close / b.close
        } else {
            1.0
        };
        let adj_high = b.high * factor;
        let adj_low = b.low * factor;

        let (fav, adv) = match direction {
            Direction::Up => (
                (adj_high - entry_adj) / entry_adj,
                (adj_low - entry_adj) / entry_adj,
            ),
            Direction::Down => (
                (entry_adj - adj_low) / entry_adj,
                (entry_adj - adj_high) / entry_adj,
            ),
        };
        if fav > mfe {
            mfe = fav;
        }
        if adv < mae {
            mae = adv;
        }
    }

    if window.is_empty() {
        (0.0, 0.0)
    } else {
        (mfe * 100.0, mae * 100.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn bar(d: &str, high: f64, low: f64, close: f64) -> PriceBar {
        PriceBar {
            date: NaiveDate::parse_from_str(d, "%Y-%m-%d").unwrap(),
            open: close,
            high,
            low,
            close,
            adj_close: close, // factor = 1(調整なし)で手計算しやすく
            split_adj_close: close,
            volume: 0,
        }
    }

    fn window() -> Vec<PriceBar> {
        vec![
            bar("2026-01-15", 100.0, 100.0, 100.0), // entry 日
            bar("2026-01-16", 108.0, 98.0, 105.0),
            bar("2026-01-19", 112.0, 104.0, 110.0),
        ]
    }

    #[test]
    fn up_excursion() {
        let (mfe, mae) = excursion(Direction::Up, 100.0, &window());
        assert!((mfe - 12.0).abs() < 1e-9, "mfe={mfe}"); // (112-100)/100
        assert!((mae - (-2.0)).abs() < 1e-9, "mae={mae}"); // (98-100)/100
    }

    #[test]
    fn down_excursion() {
        let (mfe, mae) = excursion(Direction::Down, 100.0, &window());
        assert!((mfe - 2.0).abs() < 1e-9, "mfe={mfe}"); // (100-98)/100
        assert!((mae - (-12.0)).abs() < 1e-9, "mae={mae}"); // (100-112)/100
    }

    #[test]
    fn adj_factor_scales_high_low() {
        // close=200, adj_close=100 → factor 0.5。high=220 → adj_high=110。
        let w = vec![PriceBar {
            date: NaiveDate::from_ymd_opt(2026, 1, 15).unwrap(),
            open: 200.0,
            high: 220.0,
            low: 180.0,
            close: 200.0,
            adj_close: 100.0,
            split_adj_close: 200.0,
            volume: 0,
        }];
        let (mfe, mae) = excursion(Direction::Up, 100.0, &w);
        assert!((mfe - 10.0).abs() < 1e-9, "mfe={mfe}"); // (110-100)/100
        assert!((mae - (-10.0)).abs() < 1e-9, "mae={mae}"); // (90-100)/100
    }
}
