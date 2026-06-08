use serde::{Serialize, Serializer};

/// アプリ全体のエラー型。Tauri command は `Result<T, AppError>` を返し、
/// フロントへは文字列メッセージとして JSON 直列化する(§10)。
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("通信エラー: {0}")]
    Network(String),

    #[error("レスポンス解析エラー: {0}")]
    Parse(String),

    #[error("銘柄が見つかりません: {0}")]
    SymbolNotFound(String),

    #[error("価格データがありません: {0}")]
    NoData(String),

    #[error("入力データが不正です: {0}")]
    InvalidInput(String),

    #[error("CSV 解析エラー: {0}")]
    Csv(String),

    #[error("入出力エラー: {0}")]
    Io(String),

    #[error("DB エラー: {0}")]
    Db(String),
}

// Tauri command の戻り値にするため Serialize が必要。
// 表示用メッセージ(Display)をそのまま文字列として返す。
impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        AppError::Io(e.to_string())
    }
}
