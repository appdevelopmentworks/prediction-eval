# prediction-eval

自分の株価方向予想(と会社四季報の業績予想)が「当たったか」を定量評価するデスクトップアプリ(日本株・米株対応)。

## 概要
- 予想日の**終値を起点**に、指定期間でどれだけ上昇/下落したかを評価。
- リターン / 超過リターン(対 日経225・TOPIX・S&P500)/ MFE・最大ドローダウン(MAE)/ 方向的中率 / 統計的有意性(二項検定・t 検定)。
- 会社四季報の業績予想評価(予想 vs 実績のサプライズ率)は手入力ベースのオプション機能(v1.1, 型のみ先置き)。

## 技術スタック
Tauri 2 + Rust(backend)+ Next.js 16(static export)。価格取得は `reqwest`、価格キャッシュは **Rust 側 rusqlite(SQLite)**。ファイル選択は `tauri-plugin-dialog`。

> 株価取得は CORS 回避と UI ブロック回避のため**必ず Rust 側(Tauri command)**で行います。フロントから外部 API を直接叩きません。

## セットアップ
前提: Node.js + npm、Rust(MSVC ツールチェーン)、WebView2。**pnpm は使わず npm**(開発機に pnpm 未導入)。

```bash
npm install          # 依存インストール
npm run tauri dev    # 開発起動(Next dev + Tauri ウィンドウ)
npm run tauri build  # 配布ビルド(実行体 + インストーラ)
npm run build        # フロントのみ static export(out/)。.exe は作られない
```

Rust テスト:
```bash
cd src-tauri
cargo test                 # ユニットテスト(ネット不要)
cargo test -- --ignored    # ライブ Yahoo 取得 / 50 銘柄 E2E(ネット必須)
```

## 使い方
1. **CSV をドラッグ&ドロップ**(またはエリアをクリックして選択)。形式は
   `code,name,predicted_date,direction[,market]`。
   - 文字コードは **UTF-8 / SJIS / BOM 付き**を自動判定。**日本語ヘッダ**(`コード,銘柄名,予想日,方向`)も可。
   - 自分の入力 CSV は `data/` に置くと管理しやすい(git 追跡外、後述)。
2. **設定**: ホライズン(1週/1ヶ月/3ヶ月/6ヶ月)・終了日(任意)・ベンチマーク・的中ルール(符号/超過)を選んで「評価を実行」。
3. **集計ビュー**: ホライズン別の的中率・二項検定 p 値・平均超過・t 検定 p 値。データスヌーピング注意の注記つき。
4. **銘柄別ビュー**: 列ヘッダクリックで**ソート**(リターン/超過/最大DD/的中 等)。行選択でリターン曲線と明細を表示。
5. **エクスポート**: CSV / JSON / JSONL。**Windows では CSV のみ SJIS(CP932)**で書き出し(Excel 既定文字コード対策)、JSON/JSONL は常に UTF-8。

サンプル入力: [`docs/sample-predictions.csv`](docs/sample-predictions.csv)(50 銘柄)。

## ビルド成果物の出力先
- `npm run build` → 静的フロント: `out/`(実行ファイルなし)。
- `npm run tauri build` →
  - 実行体: `src-tauri/target/release/prediction-eval.exe`
  - NSIS インストーラ: `src-tauri/target/release/bundle/nsis/prediction-eval_<version>_x64-setup.exe`
  - MSI インストーラ: `src-tauri/target/release/bundle/msi/prediction-eval_<version>_x64_en-US.msi`
- 開発ビルド(`tauri dev`)の実行体: `src-tauri/target/debug/prediction-eval.exe`(dev サーバ前提・配布不可)。

## リリース(GitHub Releases)
`v*` タグを push すると、GitHub Actions が **Windows と macOS(ユニバーサル)** の成果物を自動ビルドし、Releases に下書きを作成します。手順は [`docs/release-guide.md`](docs/release-guide.md)。

- **macOS は対応可能**(macOS 版は macOS ランナーでビルド)。ただし**未署名のため、初回は検疫属性の除去が必要**です:
  ```sh
  xattr -cr /Applications/*.app
  ```
- Windows は未署名のため SmartScreen 警告が出る場合があります(「詳細情報」→「実行」)。

## ディレクトリ構成
```
src/                     Next.js(app/ components/ lib/invoke.ts 型付きラッパ)
src-tauri/src/
  ├─ model/              serde 型(prediction/price/result/forecast/error)
  ├─ data/               PriceProvider trait + YahooProvider + rusqlite キャッシュ
  ├─ eval/               returns / excursion(MFE,MAE)/ stats(binomial,t)/ aggregate / evaluate
  ├─ import.rs           CSV 取り込み(エンコーディング自動判定)
  ├─ export.rs           CSV/JSON/JSONL 出力(OS 別エンコーディング)
  └─ commands.rs         invoke API(§10)
docs/                    要求定義・技術仕様、サンプルCSV
data/                    利用者の入力データ置き場(中身は git 追跡外)
```

## ドキュメント
- 要求定義・技術仕様: [`docs/prediction-eval_requirements-and-spec_v0.md`](docs/prediction-eval_requirements-and-spec_v0.md)(実装の最優先正典)
- Claude Code 向け指針: [`CLAUDE.md`](CLAUDE.md)

## データの取り扱い
- `data/` 配下の CSV など**個人の入力データはコミットしません**(`.gitignore` 済み。`.gitkeep` と `data/README.md` のみ追跡)。
- 価格キャッシュ(SQLite)はアプリデータ領域に作成され、リポジトリには含まれません。

## 開発フェーズ
- **v1**: 株価方向予想の評価エンジン(四季報なしで完結) — ✅ 実装済み
- **v1.1**: 四季報 業績予想評価モジュール(手入力・オプション) — 型のみ先置き(`model/forecast.rs`)
- **v2**: 確信度/スコアによるキャリブレーション・Rank IC、β調整、同業種ベンチ、J-Quants 対応 ほか

## ステータス
v1 実装済み(評価エンジン・データ層・UI / Rust テスト 41 + ライブ・E2E)。
