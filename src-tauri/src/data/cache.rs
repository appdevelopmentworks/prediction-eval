use std::path::Path;

use chrono::NaiveDate;
use rusqlite::Connection;

use super::provider::PriceProvider;
use crate::model::{AppError, PriceBar};

/// 価格バーのローカルキャッシュ(§12)。同一期間の再取得を避ける(FR-2.3)。
/// rusqlite(同期)を使い、blocking provider と同じスレッドで完結する。
pub struct PriceCache {
    conn: Connection,
}

fn db_err<E: std::fmt::Display>(e: E) -> AppError {
    AppError::Db(e.to_string())
}

impl PriceCache {
    /// 指定パスに SQLite を開き(無ければ作成)、スキーマを用意する。
    pub fn open(path: &Path) -> Result<Self, AppError> {
        let conn = Connection::open(path).map_err(db_err)?;
        Self::init(&conn)?;
        Ok(Self { conn })
    }

    /// テスト用のインメモリキャッシュ。
    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, AppError> {
        let conn = Connection::open_in_memory().map_err(db_err)?;
        Self::init(&conn)?;
        Ok(Self { conn })
    }

    fn init(conn: &Connection) -> Result<(), AppError> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS price_bars (
                symbol          TEXT NOT NULL,
                date            TEXT NOT NULL,
                open            REAL NOT NULL,
                high            REAL NOT NULL,
                low             REAL NOT NULL,
                close           REAL NOT NULL,
                adj_close       REAL NOT NULL,
                split_adj_close REAL NOT NULL,
                volume          INTEGER NOT NULL,
                PRIMARY KEY(symbol, date)
            );
            CREATE TABLE IF NOT EXISTS coverage (
                symbol TEXT PRIMARY KEY,
                start  TEXT NOT NULL,
                end    TEXT NOT NULL
            );",
        )
        .map_err(db_err)
    }

    /// 取得済み範囲 `[start, end]`。未取得なら `None`。
    pub fn coverage(&self, symbol: &str) -> Result<Option<(NaiveDate, NaiveDate)>, AppError> {
        let mut stmt = self
            .conn
            .prepare("SELECT start, end FROM coverage WHERE symbol = ?1")
            .map_err(db_err)?;
        let row = stmt
            .query_row([symbol], |r| {
                let s: String = r.get(0)?;
                let e: String = r.get(1)?;
                Ok((s, e))
            })
            .ok();
        match row {
            None => Ok(None),
            Some((s, e)) => {
                let s = parse_date(&s)?;
                let e = parse_date(&e)?;
                Ok(Some((s, e)))
            }
        }
    }

    fn set_coverage(&self, symbol: &str, start: NaiveDate, end: NaiveDate) -> Result<(), AppError> {
        self.conn
            .execute(
                "INSERT INTO coverage(symbol, start, end) VALUES (?1, ?2, ?3)
                 ON CONFLICT(symbol) DO UPDATE SET start=excluded.start, end=excluded.end",
                rusqlite::params![symbol, start.to_string(), end.to_string()],
            )
            .map_err(db_err)?;
        Ok(())
    }

    fn upsert(&mut self, symbol: &str, bars: &[PriceBar]) -> Result<(), AppError> {
        let tx = self.conn.transaction().map_err(db_err)?;
        {
            let mut stmt = tx
                .prepare(
                    "INSERT INTO price_bars
                       (symbol, date, open, high, low, close, adj_close, split_adj_close, volume)
                     VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)
                     ON CONFLICT(symbol, date) DO UPDATE SET
                       open=excluded.open, high=excluded.high, low=excluded.low,
                       close=excluded.close, adj_close=excluded.adj_close,
                       split_adj_close=excluded.split_adj_close, volume=excluded.volume",
                )
                .map_err(db_err)?;
            for b in bars {
                stmt.execute(rusqlite::params![
                    symbol,
                    b.date.to_string(),
                    b.open,
                    b.high,
                    b.low,
                    b.close,
                    b.adj_close,
                    b.split_adj_close,
                    b.volume as i64,
                ])
                .map_err(db_err)?;
            }
        }
        tx.commit().map_err(db_err)?;
        Ok(())
    }

    /// キャッシュから `[start, end]` のバーを日付昇順で読む。
    pub fn read_range(
        &self,
        symbol: &str,
        start: NaiveDate,
        end: NaiveDate,
    ) -> Result<Vec<PriceBar>, AppError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT date, open, high, low, close, adj_close, split_adj_close, volume
                 FROM price_bars
                 WHERE symbol = ?1 AND date >= ?2 AND date <= ?3
                 ORDER BY date ASC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(
                rusqlite::params![symbol, start.to_string(), end.to_string()],
                |r| {
                    let date: String = r.get(0)?;
                    Ok((
                        date,
                        r.get::<_, f64>(1)?,
                        r.get::<_, f64>(2)?,
                        r.get::<_, f64>(3)?,
                        r.get::<_, f64>(4)?,
                        r.get::<_, f64>(5)?,
                        r.get::<_, f64>(6)?,
                        r.get::<_, i64>(7)?,
                    ))
                },
            )
            .map_err(db_err)?;

        let mut bars = Vec::new();
        for row in rows {
            let (date, open, high, low, close, adj_close, split_adj_close, volume) =
                row.map_err(db_err)?;
            bars.push(PriceBar {
                date: parse_date(&date)?,
                open,
                high,
                low,
                close,
                adj_close,
                split_adj_close,
                volume: volume as u64,
            });
        }
        Ok(bars)
    }
}

fn parse_date(s: &str) -> Result<NaiveDate, AppError> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|e| AppError::Db(format!("date '{s}': {e}")))
}

/// `PriceProvider` をキャッシュで包む(§14-1 を壊さない)。
/// 要求範囲がキャッシュ済みなら取得をスキップし、未取得分のみ取りに行く。
pub struct CachedProvider<P: PriceProvider> {
    inner: P,
    cache: PriceCache,
}

impl<P: PriceProvider> CachedProvider<P> {
    pub fn new(inner: P, cache: PriceCache) -> Self {
        Self { inner, cache }
    }

    /// `[start, end]` のバーを返す。キャッシュ優先、不足分は provider から補う。
    pub fn fetch(
        &mut self,
        symbol: &str,
        start: NaiveDate,
        end: NaiveDate,
    ) -> Result<Vec<PriceBar>, AppError> {
        if let Some((cs, ce)) = self.cache.coverage(symbol)? {
            if cs <= start && end <= ce {
                return self.cache.read_range(symbol, start, end);
            }
            // 隙間を作らないよう既存被覆との和集合を取得する。
            let fs = start.min(cs);
            let fe = end.max(ce);
            let bars = self.inner.fetch_prices(symbol, fs, fe)?;
            self.cache.upsert(symbol, &bars)?;
            self.cache.set_coverage(symbol, fs, fe)?;
            return self.cache.read_range(symbol, start, end);
        }
        let bars = self.inner.fetch_prices(symbol, start, end)?;
        self.cache.upsert(symbol, &bars)?;
        self.cache.set_coverage(symbol, start, end)?;
        self.cache.read_range(symbol, start, end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn bar(d: &str, close: f64) -> PriceBar {
        PriceBar {
            date: NaiveDate::parse_from_str(d, "%Y-%m-%d").unwrap(),
            open: close,
            high: close,
            low: close,
            close,
            adj_close: close,
            split_adj_close: close,
            volume: 100,
        }
    }

    /// 呼び出し回数を数えるダミー provider。
    struct CountingProvider {
        bars: Vec<PriceBar>,
        calls: RefCell<usize>,
    }
    impl PriceProvider for CountingProvider {
        fn fetch_prices(
            &self,
            _symbol: &str,
            start: NaiveDate,
            end: NaiveDate,
        ) -> Result<Vec<PriceBar>, AppError> {
            *self.calls.borrow_mut() += 1;
            Ok(self
                .bars
                .iter()
                .filter(|b| b.date >= start && b.date <= end)
                .cloned()
                .collect())
        }
    }

    #[test]
    fn second_request_hits_cache() {
        let provider = CountingProvider {
            bars: vec![
                bar("2026-01-05", 10.0),
                bar("2026-01-06", 11.0),
                bar("2026-01-07", 12.0),
            ],
            calls: RefCell::new(0),
        };
        let cache = PriceCache::open_in_memory().unwrap();
        let mut cp = CachedProvider::new(provider, cache);

        let s = NaiveDate::from_ymd_opt(2026, 1, 5).unwrap();
        let e = NaiveDate::from_ymd_opt(2026, 1, 7).unwrap();

        let first = cp.fetch("X", s, e).unwrap();
        assert_eq!(first.len(), 3);
        // 同一範囲の再取得はネットワークを叩かない。
        let second = cp.fetch("X", s, e).unwrap();
        assert_eq!(second.len(), 3);
        assert_eq!(*cp.inner.calls.borrow(), 1);
    }
}
