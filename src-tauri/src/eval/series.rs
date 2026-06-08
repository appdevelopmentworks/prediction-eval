use chrono::NaiveDate;

use crate::model::PriceBar;

/// 指定日「以前で最も近い」取引日のバーを返す(非取引日フォールバック、NFR-4)。
/// `bars` は日付昇順であること。該当が無ければ `None`。
pub fn bar_on_or_before(bars: &[PriceBar], date: NaiveDate) -> Option<&PriceBar> {
    // date より後の最初の位置 = date 以下の本数。その直前が答え。
    let idx = bars.partition_point(|b| b.date <= date);
    if idx == 0 {
        None
    } else {
        Some(&bars[idx - 1])
    }
}

/// `[start, end]`(両端含む)に入るバーの部分スライスを返す。`bars` は日付昇順。
pub fn window<'a>(bars: &'a [PriceBar], start: NaiveDate, end: NaiveDate) -> &'a [PriceBar] {
    let lo = bars.partition_point(|b| b.date < start);
    let hi = bars.partition_point(|b| b.date <= end);
    if lo >= hi {
        &[]
    } else {
        &bars[lo..hi]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(d: &str) -> PriceBar {
        let v = 1.0;
        PriceBar {
            date: NaiveDate::parse_from_str(d, "%Y-%m-%d").unwrap(),
            open: v,
            high: v,
            low: v,
            close: v,
            adj_close: v,
            split_adj_close: v,
            volume: 0,
        }
    }

    fn series() -> Vec<PriceBar> {
        // 2026-01-13(火)〜16(金)。1/17,18 は週末で非取引日。
        vec![
            bar("2026-01-13"),
            bar("2026-01-14"),
            bar("2026-01-15"),
            bar("2026-01-16"),
        ]
    }

    #[test]
    fn exact_trading_day() {
        let s = series();
        let b = bar_on_or_before(&s, NaiveDate::from_ymd_opt(2026, 1, 15).unwrap()).unwrap();
        assert_eq!(b.date, NaiveDate::from_ymd_opt(2026, 1, 15).unwrap());
    }

    #[test]
    fn non_trading_day_falls_back_to_prior() {
        let s = series();
        // 日曜 1/18 → 直近取引日 金 1/16
        let b = bar_on_or_before(&s, NaiveDate::from_ymd_opt(2026, 1, 18).unwrap()).unwrap();
        assert_eq!(b.date, NaiveDate::from_ymd_opt(2026, 1, 16).unwrap());
    }

    #[test]
    fn before_all_data_is_none() {
        let s = series();
        assert!(bar_on_or_before(&s, NaiveDate::from_ymd_opt(2026, 1, 1).unwrap()).is_none());
    }

    #[test]
    fn window_is_inclusive() {
        let s = series();
        let w = window(
            &s,
            NaiveDate::from_ymd_opt(2026, 1, 14).unwrap(),
            NaiveDate::from_ymd_opt(2026, 1, 15).unwrap(),
        );
        assert_eq!(w.len(), 2);
        assert_eq!(w[0].date, NaiveDate::from_ymd_opt(2026, 1, 14).unwrap());
        assert_eq!(w[1].date, NaiveDate::from_ymd_opt(2026, 1, 15).unwrap());
    }
}
