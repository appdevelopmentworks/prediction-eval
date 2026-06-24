// 評価エンジン(§7)。各サブモジュールは純関数で、手計算と一致するユニットテストを持つ。
pub mod aggregate;
pub mod evaluate;
pub mod excursion;
pub mod returns;
pub mod series;
pub mod stats;

pub use aggregate::aggregate;
pub use evaluate::{evaluate_one, evaluate_to_exit, END_DATE_HORIZON};
