// アプリのエントリポイント。Tauri command の登録とプラグイン・状態の初期化を行う。
// 評価ロジック本体は eval/ data/ model/ に分離し、ここは配線のみに保つ。
mod commands;
mod data;
mod eval;
mod export;
mod import;
mod model;

use std::sync::{Arc, Mutex};

use tauri::Manager;

use crate::commands::SharedProvider;
use crate::data::{CachedProvider, PriceCache, YahooProvider};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // 価格キャッシュ・予想・結果の永続化(仕様 §12, フロント側から利用)。
        .plugin(tauri_plugin_sql::Builder::default().build())
        // CSV 取り込み/エクスポートのファイル選択ダイアログ。
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // 価格キャッシュ(Rust 側 rusqlite)をアプリデータディレクトリに用意する。
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let cache_path = dir.join("price-cache.sqlite");

            let provider = YahooProvider::new()?;
            let cache = PriceCache::open(&cache_path)?;
            let shared: SharedProvider = Arc::new(Mutex::new(CachedProvider::new(provider, cache)));
            app.manage(shared);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::ping,
            commands::import_predictions_csv,
            commands::add_prediction,
            commands::fetch_prices,
            commands::evaluate,
            commands::aggregate,
            commands::export_results,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
