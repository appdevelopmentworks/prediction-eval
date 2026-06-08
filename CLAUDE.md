# CLAUDE.md — prediction-eval

株価の方向予想(自分の予想)と会社四季報の業績予想が「当たったか」を評価するデスクトップアプリ。

## 正典ドキュメント
- 要求定義・技術仕様: `docs/prediction-eval_requirements-and-spec_v0.md`
- 実装上の判断はこの仕様を最優先する。迷ったら必ずここを参照すること。

## 技術スタック
- Tauri 2 + Rust(backend)+ Next.js 16(**static export `output: 'export'`**)
- Rust: `reqwest` / `serde` / `chrono`、永続化は SQLite(`tauri-plugin-sql`)
- Frontend: React + Tailwind、チャートは `lightweight-charts`(価格/リターン曲線)＋ `Recharts`(集計)

## 開発方針（重要）
- **v1(四季報なしで完結する株価方向予想の評価)を最優先**で作る。四季報データが無くても単体で動くこと。
- 四季報の業績予想評価は **独立モジュール(オプション)** として後付けし、v1 本体には手を入れない。
- 仕様 §16 のタスク順で進める。新機能を足すときは §14 の拡張点を壊さない。

## 設計上の必須ルール
- 株価取得は **CORS 回避のため必ず Rust 側(Tauri command)** で行う。フロントから外部APIを直接 fetch しない。
- 価格系列の使い分け: **リターン・超過リターンは配当/分割調整済(`adj_close`)**、**1株あたり金額は分割のみ調整**(仕様 §7.1)。混同しない。
- Yahoo Finance は非公式APIで不安定。`PriceProvider` trait で抽象化し、リトライ/バックオフ＋ローカルキャッシュを実装。
- 指定日が非取引日なら直近の取引日にフォールバック(JST/EST の祝日差に注意)。
- v1 は API キー不要(Yahoo のみ)。J-Quants 等は将来 `PriceProvider` 追加で対応。

## コーディング規約
- 識別子(型/関数/変数/ファイル/コマンド)は英語。コメント/ドキュメント/UI文言は日本語。
- フォルダ・ファイル名は kebab-case(ASCII)。
- **eval エンジン(`returns` / `excursion`(MFE,MAE) / `stats`(binomial,t) / `aggregate`)は、既知系列での手計算と一致するユニットテストを必須**にする。

## ディレクトリ構成（予定）
仕様 §8.3 を参照。
```
src-tauri/src/{main.rs, commands.rs, model/, data/, eval/, store/}
src/                (Next.js: app/, components/, lib/invoke.ts)
docs/               (仕様・サンプルデータ)
```

## よく使うコマンド（雛形作成後に確定・追記）
- 開発: `pnpm tauri dev`
- ビルド: `pnpm tauri build`
- Rust テスト: `cd src-tauri && cargo test`
