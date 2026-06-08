# 株価予想評価アプリ — 要求定義書 兼 技術仕様書 (v0)

| 項目 | 内容 |
|---|---|
| バージョン | v0 (Claude Code 開発の入力用ドラフト) |
| 作成日 | 2026-06-08 |
| 対象市場 | 日本株 + 米株 |
| 技術スタック | Tauri 2 + Rust + Next.js 16 (static export) |
| ドキュメント方針 | 説明は日本語、コード・型・コマンド・パス等の識別子は英語 |

---

## 1. 目的

自分が「この銘柄は今後上昇/下落する」と予想した結果、および会社四季報の業績予想が、実際に当たったかどうかを定量評価するデスクトップアプリを作る。

- **本丸 (v1)**: 予想日の終値を起点に、指定期間でどれだけ上昇/下落したかを評価する。**四季報データの入力が無くても単体で完全に動く**こと。
- **拡張 (v1.1 以降)**: 四季報の予想数値(手入力)と実績を照合する業績予想評価モジュールを後付けできること。

---

## 2. スコープと開発フェーズ

### v1 — 株価方向予想の評価エンジン（四季報なしで完結）
入力(CSV または単発コード)→ Yahoo Finance から株価取得 → リターン・的中・超過リターン・MFE/MAE を算出 → 複数銘柄の集計と統計的有意性 → ダッシュボード表示・エクスポート。**この段階で四季報は一切不要。**

### v1.1 — 四季報 業績予想評価モジュール（オプション）
四季報の予想数値(売上/営業益/EPS + 対象決算期)を**手入力**し、実績を取得してサプライズ率を算出。v1 とは独立した追加機能として、有効/無効を切り替え可能にする。

### v2 — 拡張候補
確信度/スコア列によるキャリブレーション・Rank IC、β調整済み超過リターン、同業種ベンチマーク、J-Quants プロバイダ追加、エントリー価格ルールの追加(翌日始値/VWAP)。

> 設計原則: v1 の段階から「四季報モジュール」「確信度/スコア」「データプロバイダ差し替え」の**拡張点(後述 §14)を確保**しておき、後から機能を足しても本体に手を入れずに済むようにする。

---

## 3. 用語

| 用語 | 定義 |
|---|---|
| 予想日 (predicted_date) | 上昇/下落を予想した日。この日の**終値**をエントリー価格とする(既定) |
| ホライズン (horizon) | 予想日からの評価期間(例: 1週/1ヶ月/3ヶ月/6ヶ月、または任意日数) |
| 終了日 (end_date) | 評価の終点。指定があればその日、無ければ「今日」 |
| 超過リターン (excess return) | 銘柄リターン − ベンチマーク指数リターン |
| MFE / MAE | 評価期間中の最大含み益 / 最大含み損(ドローダウン) |
| サプライズ率 | (実績 − 予想) / |予想|。四季報モジュールで使用 |

---

## 4. 機能要件 (FR)

### FR-1 入力
- **FR-1.1** CSV ファイルの取り込み。文字コードは UTF-8(BOM 有無両対応)。
- **FR-1.2** 単発入力(1銘柄をフォームから直接登録)。
- **FR-1.3** 入力スキーマ(必須/任意)は §6.1 の通り。最低限 `code, name, predicted_date, direction` があれば動く。
- **FR-1.4** 同一 `code` × `predicted_date` の重複行は警告し、後勝ち or スキップを選べる。

### FR-2 株価取得
- **FR-2.1** Yahoo Finance から日本株・米株の日足を取得(§11)。
- **FR-2.2** **配当・分割を考慮した調整済み終値**を使う(リターン計算の公平性)。
- **FR-2.3** 取得結果はローカルにキャッシュし、同一期間の再取得を避ける(§12)。
- **FR-2.4** 取得失敗(銘柄不明・通信エラー)は当該銘柄をスキップし、理由をレポートに残す(全体は止めない)。

### FR-3 評価(単一銘柄)
予想日の終値を起点に、各ホライズン(および任意の指定終了日)で以下を算出する。
- **FR-3.1** リターン `return_pct`(上昇率/下落率, %)。
- **FR-3.2** 1株あたり金額変化 `pnl_per_share`(日本株は円、米株はドル)。必要に応じて単元(100株)換算も表示。
- **FR-3.3** 方向的中 `direction_hit`(○/×)。既定はリターン符号で判定。ベンチマーク超過で判定するモードも選べる。
- **FR-3.4** 超過リターン `excess_return_pct`(対 TOPIX/日経225/S&P500、§11.3)。
- **FR-3.5** MFE / MAE(期間中の最大含み益・最大含み損, %)。
- **FR-3.6** 保有期間リターン曲線(日次の累積リターン系列)をUI描画用に返す。

### FR-4 評価(複数銘柄の集計)
- **FR-4.1** ホライズン別の**的中率** `hit_rate` と母数 `n`。
- **FR-4.2** 的中率が偶然(50%)より有意かを**二項検定**で評価(p値)。
- **FR-4.3** **平均超過リターン**と、それが 0 と有意に異なるかの **t検定**(t値・p値)。
- **FR-4.4** 平均リターン、勝ち/負け数、中央値、最大/最小などの記述統計。

### FR-5 四季報 業績予想評価（v1.1, オプション）
- **FR-5.1** 四季報の予想数値を手入力(`forecast_revenue / forecast_operating_income / forecast_eps` + `fiscal_period`)。
- **FR-5.2** 対象決算期の**実績**を取得し、メトリクスごとに**サプライズ率**を算出。
- **FR-5.3** このモジュールは v1 本体と独立。未入力でも v1 は完全に動作する。

### FR-6 出力・エクスポート
- **FR-6.1** 銘柄別の明細ビューと、全体集計ビュー。
- **FR-6.2** 結果を CSV / JSON でエクスポート(JSONL 形式も可)。
- **FR-6.3** リターン曲線・的中率などのチャート表示(§13)。

---

## 5. 非機能要件 (NFR)

- **NFR-1 性能**: 数百銘柄 × 複数ホライズンの評価を体感即時(目安: キャッシュ済みデータで全体 < 1 秒)。重い計算は Rust 側で実行し UI をブロックしない。
- **NFR-2 拡張性**: データプロバイダ・評価指標・四季報モジュールを疎結合にする(§14)。
- **NFR-3 堅牢性**: 外部 API は非公式・不安定前提。リトライ/バックオフ・タイムアウト・部分失敗の継続処理を備える。
- **NFR-4 データ整合性**: 取引日・祝日・タイムゾーン(JST/EST)を考慮し、指定日が非取引日なら**直近の取引日**にフォールバック。
- **NFR-5 オフライン耐性**: キャッシュ済みデータのみでも再評価できる。
- **NFR-6 クロスプラットフォーム**: macOS / Windows 両方でビルド・動作(開発機が両方のため)。

---

## 6. データ仕様

### 6.1 入力 CSV スキーマ

| 列名 | 必須 | 型 | 説明 |
|---|---|---|---|
| `code` | ✅ | string | 銘柄コード。日本株は `7203` / `155A` 等、米株は `AAPL` 等 |
| `name` | ✅ | string | 銘柄名(表示用) |
| `predicted_date` | ✅ | date (YYYY-MM-DD) | 予想日。この日の終値が起点 |
| `direction` | ✅ | enum | `up` / `down`(上昇/下落) |
| `market` | ▲任意 | enum | `JP` / `US`。省略時はコード書式から推定 |
| `target_price` | 任意 | float | 目標株価(将来の到達分析用) |
| `confidence` | 任意 | float(0–1) | 確信度(将来のキャリブレーション用) |
| `score` | 任意 | float | 強弱スコア(将来の Rank IC 用) |

> 既存の添付CSV(`コード, 銘柄名` の2列)からの移行: `コード→code`, `銘柄名→name` にマッピングし、`predicted_date` と `direction` を付与する。日本語ヘッダも別名として受理できるとなお良い。

### 6.2 四季報 予想スキーマ（v1.1, 手入力 or CSV）

| 列名 | 型 | 説明 |
|---|---|---|
| `code` | string | 銘柄コード |
| `fiscal_period` | string | 対象決算期(例 `2026/03`) |
| `forecast_revenue` | float | 四季報予想 売上 |
| `forecast_operating_income` | float | 四季報予想 営業利益 |
| `forecast_eps` | float | 四季報予想 EPS |
| `source` | string | `Shikiho` 固定(将来 `Analyst`/`Company` 拡張可) |

---

## 7. 評価ロジック仕様（計算式）

### 7.1 価格系列の使い分け（重要）
- **リターン・超過リターン**: 配当・分割を反映した**トータルリターン調整系列**(Yahoo の `adjclose`)を使用。
- **1株あたり金額 `pnl_per_share`**: **分割のみ調整した株価**を使い、単位が円/ドルとして意味を保つようにする(配当は既定で含めない。将来オプションで受取配当を加算可)。

### 7.2 エントリー/イグジット
- `entry_price` = `predicted_date` の調整済み終値(既定ルール `CloseOfPredictedDay`)。
- ホライズン `h` の `exit_price` = `predicted_date + h` 以下で最も近い取引日の調整済み終値。
- 指定 `end_date` がある場合は、それを終点とする評価も併せて出す。

### 7.3 単一銘柄メトリクス
```
return_pct        = (exit_price - entry_price) / entry_price * 100
pnl_per_share     = exit_price_split_adj - entry_price_split_adj
direction_hit     = (direction == up)   ? (return_pct > 0)
                  = (direction == down) ? (return_pct < 0)
benchmark_ret_pct = ベンチマーク指数の同一期間トータルリターン(%)
excess_return_pct = return_pct - benchmark_ret_pct

# 期間中 [entry, exit] の日次 high/low(調整済み)から
MFE_pct (upの場合) = max( (high_t - entry_price) / entry_price ) * 100
MAE_pct (upの場合) = min( (low_t  - entry_price) / entry_price ) * 100
# down予想では符号・high/lowを反転して定義
```

### 7.4 集計メトリクス（ホライズン別）
```
hit_rate          = hit_count / n
binomial_p_value  = P(X >= hit_count | n, p=0.5)   # 片側、両側も選択可
mean_excess_ret   = mean(excess_return_pct_i)
t_stat            = mean_excess_ret / (sd(excess_return_pct) / sqrt(n))
t_p_value         = 両側t検定のp値(自由度 n-1)
```

### 7.5 四季報 サプライズ（v1.1）
```
surprise_pct(metric) = (actual(metric) - forecast(metric)) / abs(forecast(metric)) * 100
# revenue / operating_income / eps それぞれで算出
```

### 7.6 統計利用上の注意（アプリ内に注記として表示）
複数のホライズン・期間・銘柄群を試すと、偶然良い結果が出やすい(データスヌーピング)。集計には必ず有意性(p値・n)を併記し、単一の良い数字だけで判断しないようUI上で促す。

---

## 8. 技術スタックとアーキテクチャ

### 8.1 スタック
- **Frontend**: Next.js 16(**static export `output: 'export'`**)、React、Tailwind CSS。チャートは `lightweight-charts`(価格/リターン曲線)＋必要に応じ `Recharts`(集計バー等)。
- **Backend**: Rust(Tauri 2 commands)。HTTP は `reqwest`、日付は `chrono`、直列化は `serde`。
- **永続化**: SQLite(`tauri-plugin-sql`)。エクスポートで JSONL も対応。
- **理由**: 株価取得をフロント(webview)から直接行うと CORS で弾かれるため、取得・計算は Rust 側に置く。Tauri は静的フロントを配信するので Next.js のサーバ機能はほぼ使わず、データ取得と計算は **Tauri command(`invoke`)経由**にする。

### 8.2 レイヤ構成
```
+----------------------------------------------------+
| Frontend (Next.js, static export)                  |
|  - 入力(CSV/単発), ダッシュボード, チャート, 結果表 |
|        │  invoke(command, args)                    │
+--------┼-------------------------------------------+
         ▼
+----------------------------------------------------+
| Rust Backend (Tauri commands)                      |
|  commands.rs   … API ハンドラ                      |
|  eval/         … 評価エンジン(§7 の計算)            |
|  data/         … PriceProvider / FundamentalsProvider|
|  model/        … serde 型(§9)                       |
|  store/        … SQLite キャッシュ・結果保存         |
+--------┼-------------------------------------------+
         ▼
   Yahoo Finance (price/benchmark)  ※将来 J-Quants 等を追加
```

### 8.3 推奨ディレクトリ構成
```
app/
├─ src-tauri/
│  ├─ src/
│  │  ├─ main.rs
│  │  ├─ commands.rs
│  │  ├─ model/        (prediction.rs, price.rs, result.rs, forecast.rs)
│  │  ├─ data/         (provider.rs[trait], yahoo.rs, symbol.rs)
│  │  ├─ eval/         (returns.rs, excursion.rs, stats.rs, aggregate.rs)
│  │  └─ store/        (db.rs, cache.rs)
│  └─ tauri.conf.json
├─ src/                (Next.js app)
│  ├─ app/
│  ├─ components/
│  └─ lib/invoke.ts    (Tauri command の型付きラッパ)
└─ AGENTS.md / CLAUDE.md  (Claude Code 用メモ)
```

---

## 9. データモデル（Rust / serde）

```rust
// model/prediction.rs
#[derive(Serialize, Deserialize, Clone)]
pub enum Market { JP, US }

#[derive(Serialize, Deserialize, Clone)]
pub enum Direction { Up, Down }

#[derive(Serialize, Deserialize, Clone)]
pub struct Prediction {
    pub code: String,
    pub name: String,
    pub market: Market,
    pub predicted_date: NaiveDate,
    pub direction: Direction,
    // 拡張用(任意)
    pub target_price: Option<f64>,
    pub confidence: Option<f64>, // 0..1 → 将来キャリブレーション
    pub score: Option<f64>,      // 将来 Rank IC
}

// model/price.rs
#[derive(Serialize, Deserialize, Clone)]
pub struct PriceBar {
    pub date: NaiveDate,
    pub open: f64, pub high: f64, pub low: f64, pub close: f64,
    pub adj_close: f64,     // 配当・分割調整済(リターン用)
    pub split_adj_close: f64, // 分割のみ調整(円/$金額用)
    pub volume: u64,
}

// model/result.rs
#[derive(Serialize, Deserialize, Clone)]
pub struct EvaluationConfig {
    pub end_date: Option<NaiveDate>,      // None なら今日
    pub horizons: Vec<u32>,               // 日数(例: 7,30,90,180)
    pub benchmark: BenchmarkSpec,         // §11.3
    pub hit_rule: HitRule,                // BySign | ByExcess
}

#[derive(Serialize, Deserialize, Clone)]
pub struct EvaluationResult {     // 銘柄 × ホライズン 単位
    pub code: String,
    pub horizon: u32,
    pub entry_price: f64,
    pub exit_price: f64,
    pub return_pct: f64,
    pub pnl_per_share: f64,
    pub direction_hit: bool,
    pub benchmark_return_pct: Option<f64>,
    pub excess_return_pct: Option<f64>,
    pub mfe_pct: f64,
    pub mae_pct: f64,
    pub return_curve: Vec<(NaiveDate, f64)>, // 日次累積リターン(%)
}

#[derive(Serialize, Deserialize, Clone)]
pub struct AggregateResult {      // 銘柄群 × ホライズン 単位
    pub horizon: u32,
    pub n: usize,
    pub hit_count: usize,
    pub hit_rate: f64,
    pub binomial_p_value: f64,
    pub mean_return_pct: f64,
    pub mean_excess_return_pct: Option<f64>,
    pub t_stat: Option<f64>,
    pub t_p_value: Option<f64>,
}

// model/forecast.rs (v1.1)
#[derive(Serialize, Deserialize, Clone)]
pub struct QuarterlyForecast {
    pub code: String,
    pub fiscal_period: String,   // "2026/03"
    pub forecast_revenue: f64,
    pub forecast_operating_income: f64,
    pub forecast_eps: f64,
    pub source: String,          // "Shikiho"
}
```

---

## 10. Tauri command（API）設計

```rust
// すべて #[tauri::command]、結果は Result<T, AppError> を JSON で返す

import_predictions_csv(path: String) -> Vec<Prediction>
add_prediction(p: Prediction) -> Prediction

fetch_prices(symbol: String, start: NaiveDate, end: NaiveDate) -> Vec<PriceBar>

// 評価本体: 予想群 + 設定 → 銘柄別結果
evaluate(predictions: Vec<Prediction>, config: EvaluationConfig)
    -> Vec<EvaluationResult>

// 集計
aggregate(results: Vec<EvaluationResult>) -> Vec<AggregateResult>

export_results(results: Vec<EvaluationResult>, format: String /* csv|json|jsonl */, path: String) -> ()

// v1.1 四季報
add_forecast(f: QuarterlyForecast) -> QuarterlyForecast
evaluate_forecasts(forecasts: Vec<QuarterlyForecast>) -> Vec<ForecastEvaluation>
```

---

## 11. データ層 / 外部API仕様（Yahoo Finance）

### 11.1 プロバイダ抽象（差し替え可能に）
```rust
// data/provider.rs
pub trait PriceProvider {
    fn fetch_prices(&self, symbol: &str, start: NaiveDate, end: NaiveDate)
        -> Result<Vec<PriceBar>, AppError>;
}
// 実装: YahooProvider(v1)。将来 JQuantsProvider / StooqProvider を追加。
```

### 11.2 Yahoo 価格エンドポイント
- `GET https://query1.finance.yahoo.com/v8/finance/chart/{symbol}`
  - クエリ: `period1`, `period2`(UNIX秒), `interval=1d`, `events=div,splits`
  - レスポンス JSON の `timestamp` と `indicators.quote[0]`(open/high/low/close/volume)・`indicators.adjclose[0].adjclose` を `PriceBar` に変換。
- 一部の財務系エンドポイント(`quoteSummary` 等)は cookie/crumb が要る・仕様変更で壊れやすい。価格用の chart は比較的安定だが、**アダプタ層で吸収**しリトライ・バックオフを実装する。

### 11.3 シンボルマッピングとベンチマーク
- 日本株: `{code}.T`(例 `7203.T`)。新コード体系 `155A` 等も `155A.T` で試行し、失敗時はレポートに残す(実装時に実在確認すること)。
- 米株: ティッカーそのまま(例 `AAPL`)。
- ベンチマーク指数シンボル(`BenchmarkSpec`):
  - 日経225 = `^N225`
  - TOPIX = `^TOPX`(不安定な場合は TOPIX 連動 ETF `1306.T` を代理として使う)
  - S&P500 = `^GSPC`(または `SPY`)
- 既定の対応: `market == JP` の銘柄は日経225 or TOPIX、`market == US` は S&P500 を自動選択。UI から変更可。

### 11.4 取得上の注意
- 非公式APIのため、レート制限・一時ブロックに配慮(リクエスト間隔・キャッシュ優先)。
- 取引カレンダー差(JST/EST、祝日)に注意。指定日が非取引日なら直近取引日にフォールバック。

---

## 12. 永続化（SQLite）

- テーブル案: `price_bars(symbol, date, ...)` PK=(symbol,date)、`predictions`, `evaluation_results`, `quarterly_forecasts`。
- 価格は取得済み範囲を記録し、差分のみ追加取得。
- 結果は再現用に保存。エクスポートで CSV / JSON / JSONL 出力。

---

## 13. UI 要件

- **入力画面**: CSV ドロップ + 単発フォーム。取り込み結果のプレビューと検証(必須列・日付妥当性)。
- **設定**: ホライズン(プリセット 1週/1ヶ月/3ヶ月/6ヶ月 + カスタム日数)、終了日(任意)、ベンチマーク、的中ルール(符号/超過)。
- **銘柄別ビュー**: リターン曲線(エントリー基準の累積%)、ベンチマーク重ね描き、MFE/MAE のマーカー、各メトリクス表。
- **集計ビュー**: ホライズン別の的中率・平均超過リターン、二項検定/t検定の p値、勝敗分布。データスヌーピング注意の注記を表示。
- **四季報ビュー(v1.1)**: 予想 vs 実績、メトリクス別サプライズ率。
- デザインは Awwwards 水準を意識(暗系の金融ダッシュボード、視認性重視)。詳細UIは Claude Code 側で frontend-design を用いて作り込む。

---

## 14. 拡張ポイント（「拡張性を残す」要件の具体化）

v1 から以下を仕込み、後付け時に本体を壊さない。

1. **データプロバイダ**: `PriceProvider` / `FundamentalsProvider` trait 化。Yahoo 以外(J-Quants 等)を実装追加で差し替え可能。
2. **四季報モジュール**: v1 本体から完全に独立した有効/無効フラグ付き機能。未使用でも本体が動く(= ユーザー要件の (C) で完結)。
3. **予想レコードの任意列**: `confidence` → キャリブレーション/Brier、`score` → Rank IC、`target_price` → 目標到達分析。列が存在するときだけ該当メトリクスを有効化。
4. **エントリー価格ルール**: `EntryRule { CloseOfPredictedDay | OpenNextDay | Vwap }` を enum 化(v1 は終値のみ実装)。
5. **超過リターン**: 単純差分(v1)→ β調整残差(v2)を差し替え可能に。
6. **ベンチマーク**: 市場指数(v1)→ 同業種指数(v2)。

---

## 15. リスク・留意点

- **Yahoo 非公式API の不安定性**: 仕様変更・ブロックの可能性 → アダプタ層・キャッシュ・リトライで緩和。恒久運用するなら J-Quants 等への切替余地を残す。
- **配当・分割調整の正確性**: リターンは調整済み、円/$金額は分割のみ調整(§7.1)を取り違えない。
- **四季報予想は無料APIに無い**: 必ず手入力(または四季報オンライン等から手作業で転記)。実績のみ自動取得。
- **データスヌーピング**: 多数の期間/銘柄を試すと偶然の好成績が出る → 有意性を常に併記。
- **上場廃止・売買停止銘柄**: データ欠損時の扱い(スキップ + 理由記録)を定義済みだが要テスト。
- **新コード体系(英数字混在)**: Yahoo シンボルの実在を実装時に確認。
- **取引カレンダー**: JP/US の祝日差。非取引日フォールバックを必ず実装。

---

## 16. Claude Code 向け 実装メモ・推奨タスク順

1. **雛形作成**: Tauri 2 + Next.js 16(static export)プロジェクト初期化、`tauri-plugin-sql` 導入。
2. **model 定義**(§9)。`serde` で frontend と型共有(可能なら `ts-rs` 等で TS 型生成)。
3. **YahooProvider 実装**(§11)。chart エンドポイント取得 → `PriceBar` 変換。シンボルマッピングと非取引日フォールバック。
4. **eval エンジン**(§7): returns / excursion(MFE,MAE)/ stats(binomial,t)/ aggregate。**ユニットテスト必須**(既知の系列で手計算と一致を確認)。
5. **commands.rs**(§10)で invoke API を公開。`lib/invoke.ts` に型付きラッパ。
6. **UI**: 入力 → 設定 → 評価 → 銘柄別/集計ビュー → エクスポート。frontend-design で作り込む。
7. **v1.1 四季報モジュール**を独立追加(本体に触れない形で)。
8. テスト: 添付CSV(50銘柄)に `predicted_date`/`direction` を付けたデータで端から端まで通す。

### Claude Code への指示テンプレ（例）
> 上記 v0 仕様の §16 の順で実装する。まず v1(四季報なしで完結)を作る。データプロバイダは `PriceProvider` trait + `YahooProvider` 実装、評価計算は §7 の式どおり、Tauri command は §10、UI は §13。四季報(§FR-5)はこの段階では未実装でよいが、§14-2 の独立モジュールとして後付けできる構造にしておくこと。評価エンジンには手計算と照合するユニットテストを付ける。

---

## 付録A — サンプル入力 CSV

```csv
code,name,predicted_date,direction,market
7203,トヨタ自動車,2026-01-15,up,JP
155A,情報戦略T,2026-01-15,up,JP
AAPL,Apple,2026-01-15,up,US
6506,安川電,2026-02-03,down,JP
```

> 既存の `先取26-3.csv`(`コード, 銘柄名`)は、`predicted_date` と `direction` を追記すれば上記形式になる。
