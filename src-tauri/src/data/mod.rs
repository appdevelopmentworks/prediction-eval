// データ層(§11)。外部 API は本層で吸収し、上位には `PriceProvider` だけを見せる。
pub mod cache;
pub mod provider;
pub mod symbol;
pub mod yahoo;

pub use cache::{CachedProvider, PriceCache};
pub use symbol::to_yahoo_symbol;
pub use yahoo::YahooProvider;
// `PriceProvider` trait は `data::provider::PriceProvider` で公開(将来の差し替え点 §14-1)。
