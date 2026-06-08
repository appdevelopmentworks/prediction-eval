// serde データモデル(§9)。frontend とは JSON(camelCase)で型を共有する。
pub mod error;
pub mod forecast;
pub mod prediction;
pub mod price;
pub mod result;

pub use error::AppError;
pub use prediction::{Direction, Market, Prediction};
pub use price::PriceBar;
// 一部は v1 では Rust 側から名前参照されない(フロントへ serde 公開する公開 API)。
#[allow(unused_imports)]
pub use result::{
    AggregateResult, BenchmarkSpec, EntryRule, EvaluationConfig, EvaluationResult, HitRule,
};
