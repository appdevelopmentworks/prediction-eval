"use client";

import { useCallback, useEffect, useMemo, useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { getCurrentWebview } from "@tauri-apps/api/webview";

import {
  aggregate,
  evaluate,
  exportResults,
  importPredictionsCsv,
  type AggregateResult,
  type BenchmarkSpec,
  type EvaluationConfig,
  type EvaluationResult,
  type HitRule,
  type Prediction,
} from "@/lib/invoke";
import { horizonLabel, num, pct, pval, signClass } from "@/lib/format";
import { ReturnCurve } from "@/components/ReturnCurve";

const HORIZON_PRESETS = [7, 30, 90, 180];

export default function Home() {
  const [predictions, setPredictions] = useState<Prediction[]>([]);
  const [horizons, setHorizons] = useState<number[]>([7, 30, 90]);
  const [endDate, setEndDate] = useState<string>("");
  const [benchmark, setBenchmark] = useState<BenchmarkSpec>("auto");
  const [hitRule, setHitRule] = useState<HitRule>("bySign");

  const [results, setResults] = useState<EvaluationResult[]>([]);
  const [agg, setAgg] = useState<AggregateResult[]>([]);
  // 選択行は (code, horizon) の安定キーで保持(ソートで並びが変わっても追従)。
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [sortKey, setSortKey] = useState<SortKey>("returnPct");
  const [sortDir, setSortDir] = useState<SortDir>("desc");

  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [dragOver, setDragOver] = useState(false);

  function toggleHorizon(h: number) {
    setHorizons((prev) =>
      prev.includes(h) ? prev.filter((x) => x !== h) : [...prev, h].sort((a, b) => a - b),
    );
  }

  // 取り込み本体(ダイアログ/ドロップ共通)。
  const doImport = useCallback(async (path: string) => {
    setError(null);
    try {
      const preds = await importPredictionsCsv(path);
      setPredictions(preds);
      setResults([]);
      setAgg([]);
      setSelectedKey(null);
    } catch (e) {
      setError(String(e));
    }
  }, []);

  // クリックでファイル選択ダイアログ。
  async function onBrowse() {
    try {
      const path = await open({
        multiple: false,
        filters: [{ name: "CSV", extensions: ["csv"] }],
      });
      if (typeof path === "string") await doImport(path);
    } catch (e) {
      setError(String(e));
    }
  }

  // Tauri のネイティブ D&D を購読(HTML5 drop は Tauri が抑止するため必須)。
  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | undefined;
    try {
      getCurrentWebview()
        .onDragDropEvent((event) => {
          const p = event.payload;
          if (p.type === "drop") {
            setDragOver(false);
            const csv = p.paths.find((x) => x.toLowerCase().endsWith(".csv")) ?? p.paths[0];
            if (csv) void doImport(csv);
          } else if (p.type === "leave") {
            setDragOver(false);
          } else {
            // 'enter' / 'over'
            setDragOver(true);
          }
        })
        .then((fn) => {
          if (active) unlisten = fn;
          else fn();
        })
        .catch(() => {
          /* 購読失敗時はクリック選択にフォールバック。 */
        });
    } catch {
      /* Tauri 外(ブラウザ)では D&D 不可。クリック選択で代替。 */
    }
    return () => {
      active = false;
      unlisten?.();
    };
  }, [doImport]);

  async function onEvaluate() {
    setError(null);
    if (predictions.length === 0) {
      setError("先に CSV を取り込んでください。");
      return;
    }
    if (horizons.length === 0 && !endDate) {
      setError("ホライズンを 1 つ以上選ぶか、終了日を指定してください。");
      return;
    }
    setBusy(true);
    try {
      const config: EvaluationConfig = {
        endDate: endDate || null,
        horizons,
        benchmark,
        hitRule,
        entryRule: "closeOfPredictedDay",
      };
      const res = await evaluate(predictions, config);
      const a = await aggregate(res);
      setResults(res);
      setAgg(a);
      setSelectedKey(res.length > 0 ? rowKey(res[0]) : null);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  async function onExport(format: "csv" | "json" | "jsonl") {
    setError(null);
    try {
      const path = await save({
        defaultPath: `evaluation.${format}`,
        filters: [{ name: format.toUpperCase(), extensions: [format] }],
      });
      if (typeof path !== "string") return;
      await exportResults(results, format, path);
    } catch (e) {
      setError(String(e));
    }
  }

  // 列ヘッダクリックでソート。同じ列なら昇順/降順をトグル、別列なら既定方向で開始。
  function onSort(key: SortKey) {
    if (key === sortKey) {
      setSortDir((d) => (d === "asc" ? "desc" : "asc"));
    } else {
      setSortKey(key);
      setSortDir(key === "code" ? "asc" : "desc");
    }
  }

  const sortedResults = useMemo(() => {
    const arr = [...results];
    const mul = sortDir === "asc" ? 1 : -1;
    arr.sort((a, b) => {
      if (sortKey === "code") {
        return mul * a.code.localeCompare(b.code, "ja");
      }
      const av = sortValue(a, sortKey);
      const bv = sortValue(b, sortKey);
      // 欠損値(超過なし等)は方向によらず末尾へ。
      if (av === null && bv === null) return 0;
      if (av === null) return 1;
      if (bv === null) return -1;
      return mul * (av - bv);
    });
    return arr;
  }, [results, sortKey, sortDir]);

  const selectedResult =
    selectedKey !== null
      ? results.find((r) => rowKey(r) === selectedKey) ?? null
      : null;

  return (
    <main className="mx-auto w-full max-w-[1400px] px-8 py-10">
      <header className="mb-8 flex items-center gap-3">
        {/* eslint-disable-next-line @next/next/no-img-element */}
        <img
          src="/app-icon.png"
          alt="prediction-eval"
          width={44}
          height={44}
          className="shrink-0"
        />
        <div>
          <h1 className="text-2xl font-semibold tracking-tight">prediction-eval</h1>
          <p className="mt-1 text-sm text-muted">
            株価方向予想の評価エンジン v1 — 予想日終値を起点にリターン・的中・超過・MFE/MAE を算出
          </p>
        </div>
      </header>

      {error && (
        <div className="mb-6 rounded-md border border-down/50 bg-down/10 px-4 py-3 text-sm text-down">
          {error}
        </div>
      )}

      {/* 入力 + 設定 */}
      <section className="mb-8 grid gap-4 md:grid-cols-2">
        <Panel title="1. 入力">
          <div
            onClick={onBrowse}
            role="button"
            tabIndex={0}
            className={`flex cursor-pointer flex-col items-center justify-center rounded-lg border-2 border-dashed px-4 py-8 text-center transition-colors ${
              dragOver ? "border-up bg-up/10" : "border-border hover:border-up/60"
            }`}
          >
            <svg
              width="28"
              height="28"
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              strokeWidth="1.6"
              className={dragOver ? "text-up" : "text-muted"}
            >
              <path d="M12 16V4M12 4l-4 4M12 4l4 4" strokeLinecap="round" strokeLinejoin="round" />
              <path d="M4 16v2a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2" strokeLinecap="round" />
            </svg>
            <p className="mt-2 text-sm">
              {dragOver ? "ここにドロップ" : "CSV をここにドラッグ&ドロップ"}
            </p>
            <p className="mt-1 text-xs text-muted">
              またはクリックして選択(UTF-8 / SJIS 自動判定)
            </p>
          </div>
          <p className="mt-3 text-sm text-muted">
            取り込み済み:{" "}
            <span className="font-mono text-base text-[#e6e9ef]">{predictions.length}</span> 件
          </p>
          {predictions.length > 0 && (
            <div className="mt-3 max-h-32 overflow-auto rounded border border-border text-xs">
              <table className="w-full">
                <tbody>
                  {predictions.slice(0, 50).map((p, i) => (
                    <tr key={i} className="border-b border-border/50">
                      <td className="px-2 py-1 font-mono">{p.code}</td>
                      <td className="px-2 py-1">{p.name}</td>
                      <td className="px-2 py-1 text-muted">{p.predictedDate}</td>
                      <td className={`px-2 py-1 ${p.direction === "up" ? "text-up" : "text-down"}`}>
                        {p.direction}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </Panel>

        <Panel title="2. 設定">
          <div className="mb-3">
            <label className="label">ホライズン</label>
            <div className="flex flex-wrap gap-2">
              {HORIZON_PRESETS.map((h) => (
                <button
                  key={h}
                  onClick={() => toggleHorizon(h)}
                  className={`chip ${horizons.includes(h) ? "chip-on" : ""}`}
                >
                  {horizonLabel(h)}
                </button>
              ))}
            </div>
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div>
              <label className="label">終了日(任意)</label>
              <input
                type="date"
                value={endDate}
                onChange={(e) => setEndDate(e.target.value)}
                className="input"
              />
            </div>
            <div>
              <label className="label">ベンチマーク</label>
              <select
                value={benchmark}
                onChange={(e) => setBenchmark(e.target.value as BenchmarkSpec)}
                className="input"
              >
                <option value="auto">自動(JP=日経 / US=S&P500)</option>
                <option value="nikkei225">日経225</option>
                <option value="topix">TOPIX</option>
                <option value="sp500">S&P500</option>
                <option value="off">なし</option>
              </select>
            </div>
            <div>
              <label className="label">的中ルール</label>
              <select
                value={hitRule}
                onChange={(e) => setHitRule(e.target.value as HitRule)}
                className="input"
              >
                <option value="bySign">リターン符号</option>
                <option value="byExcess">ベンチマーク超過</option>
              </select>
            </div>
            <div className="flex items-end">
              <button onClick={onEvaluate} disabled={busy} className="btn btn-primary w-full">
                {busy ? "評価中…" : "評価を実行"}
              </button>
            </div>
          </div>
        </Panel>
      </section>

      {/* 集計ビュー */}
      {agg.length > 0 && (
        <Panel title="3. 集計(ホライズン別)" className="mb-8">
          <div className="overflow-auto">
            <table className="w-full text-sm">
              <thead className="text-left text-muted">
                <tr className="border-b border-border">
                  <th className="th">ホライズン</th>
                  <th className="th">n</th>
                  <th className="th">的中率</th>
                  <th className="th">二項検定 p</th>
                  <th className="th">平均リターン</th>
                  <th className="th">平均超過</th>
                  <th className="th">t 値</th>
                  <th className="th">t 検定 p</th>
                  <th className="th">勝/負</th>
                </tr>
              </thead>
              <tbody>
                {agg.map((a) => (
                  <tr key={a.horizon} className="border-b border-border/50">
                    <td className="td">{horizonLabel(a.horizon)}</td>
                    <td className="td font-mono">{a.n}</td>
                    <td className="td font-mono">{(a.hitRate * 100).toFixed(1)}%</td>
                    <td className="td font-mono">{pval(a.binomialPValue)}</td>
                    <td className={`td font-mono ${signClass(a.meanReturnPct)}`}>
                      {pct(a.meanReturnPct)}
                    </td>
                    <td className={`td font-mono ${signClass(a.meanExcessReturnPct)}`}>
                      {pct(a.meanExcessReturnPct)}
                    </td>
                    <td className="td font-mono">{num(a.tStat)}</td>
                    <td className="td font-mono">{pval(a.tPValue)}</td>
                    <td className="td font-mono text-muted">
                      {a.winCount}/{a.lossCount}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <p className="mt-3 text-xs text-muted">
            ※ 複数のホライズン・期間・銘柄群を試すと偶然良い結果が出やすい(データスヌーピング)。
            的中率や平均だけでなく n と p 値を併せて判断してください(§7.6)。
          </p>
          <div className="mt-4 flex gap-2">
            <span className="text-sm text-muted">エクスポート:</span>
            <button onClick={() => onExport("csv")} className="chip">CSV</button>
            <button onClick={() => onExport("json")} className="chip">JSON</button>
            <button onClick={() => onExport("jsonl")} className="chip">JSONL</button>
          </div>
        </Panel>
      )}

      {/* 銘柄別ビュー */}
      {results.length > 0 && (
        <section className="grid gap-4 lg:grid-cols-[1fr_1.2fr]">
          <Panel title={`4. 銘柄別結果(${results.length})`}>
            <div className="max-h-[420px] overflow-auto">
              <table className="w-full text-sm">
                <thead className="sticky top-0 bg-panel text-left text-muted">
                  <tr className="border-b border-border">
                    <SortTh label="コード" col="code" sortKey={sortKey} sortDir={sortDir} onSort={onSort} />
                    <SortTh label="H" col="horizon" sortKey={sortKey} sortDir={sortDir} onSort={onSort} />
                    <SortTh label="リターン" col="returnPct" sortKey={sortKey} sortDir={sortDir} onSort={onSort} />
                    <SortTh label="超過" col="excessReturnPct" sortKey={sortKey} sortDir={sortDir} onSort={onSort} />
                    <SortTh
                      label="最大DD"
                      col="maePct"
                      sortKey={sortKey}
                      sortDir={sortDir}
                      onSort={onSort}
                      title="起点(エントリー)から期間中の最大ドローダウン(MAE)"
                    />
                    <SortTh label="的中" col="directionHit" sortKey={sortKey} sortDir={sortDir} onSort={onSort} />
                  </tr>
                </thead>
                <tbody>
                  {sortedResults.map((r) => {
                    const k = rowKey(r);
                    return (
                    <tr
                      key={k}
                      onClick={() => setSelectedKey(k)}
                      className={`cursor-pointer border-b border-border/40 hover:bg-bg ${
                        selectedKey === k ? "bg-bg" : ""
                      }`}
                    >
                      <td className="td">
                        <span className="font-mono">{r.code}</span>{" "}
                        <span className="text-muted">{r.name}</span>
                      </td>
                      <td className="td font-mono">{horizonLabel(r.horizon)}</td>
                      <td className={`td font-mono ${signClass(r.returnPct)}`}>
                        {pct(r.returnPct)}
                      </td>
                      <td className={`td font-mono ${signClass(r.excessReturnPct)}`}>
                        {pct(r.excessReturnPct)}
                      </td>
                      <td className="td font-mono text-down">{pct(r.maePct)}</td>
                      <td className="td">
                        {r.directionHit ? (
                          <span className="text-up">○</span>
                        ) : (
                          <span className="text-down">×</span>
                        )}
                      </td>
                    </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          </Panel>

          <Panel title="5. リターン曲線 / 明細">
            {selectedResult ? (
              <div>
                <div className="mb-3 flex items-baseline justify-between">
                  <div>
                    <span className="font-mono text-lg">{selectedResult.code}</span>{" "}
                    <span className="text-muted">{selectedResult.name}</span>
                  </div>
                  <span className="text-sm text-muted">
                    {selectedResult.entryDate} → {selectedResult.exitDate}(
                    {horizonLabel(selectedResult.horizon)})
                  </span>
                </div>
                <ReturnCurve curve={selectedResult.returnCurve} />
                <dl className="mt-4 grid grid-cols-2 gap-x-6 gap-y-2 text-sm sm:grid-cols-3">
                  <Metric label="リターン" cls={signClass(selectedResult.returnPct)}>
                    {pct(selectedResult.returnPct)}
                  </Metric>
                  <Metric label="1株損益" cls={signClass(selectedResult.pnlPerShare)}>
                    {num(selectedResult.pnlPerShare)}
                  </Metric>
                  <Metric label="超過リターン" cls={signClass(selectedResult.excessReturnPct)}>
                    {pct(selectedResult.excessReturnPct)}
                  </Metric>
                  <Metric label="MFE" cls="text-up">
                    {pct(selectedResult.mfePct)}
                  </Metric>
                  <Metric label="MAE" cls="text-down">
                    {pct(selectedResult.maePct)}
                  </Metric>
                  <Metric label="エントリー価格">{num(selectedResult.entryPrice)}</Metric>
                </dl>
              </div>
            ) : (
              <p className="text-sm text-muted">左の表から銘柄を選択してください。</p>
            )}
          </Panel>
        </section>
      )}
    </main>
  );
}

function Panel({
  title,
  children,
  className = "",
}: {
  title: string;
  children: React.ReactNode;
  className?: string;
}) {
  return (
    <div className={`rounded-lg border border-border bg-panel p-5 ${className}`}>
      <h2 className="mb-4 text-sm font-semibold uppercase tracking-wide text-muted">{title}</h2>
      {children}
    </div>
  );
}

function Metric({
  label,
  children,
  cls = "",
}: {
  label: string;
  children: React.ReactNode;
  cls?: string;
}) {
  return (
    <div>
      <dt className="text-xs text-muted">{label}</dt>
      <dd className={`font-mono text-base ${cls}`}>{children}</dd>
    </div>
  );
}

// ---- 銘柄別結果テーブルのソート ------------------------------------------

type SortKey =
  | "code"
  | "horizon"
  | "returnPct"
  | "excessReturnPct"
  | "maePct"
  | "directionHit";
type SortDir = "asc" | "desc";

/** 行の安定キー(code × horizon は評価結果で一意)。 */
function rowKey(r: EvaluationResult): string {
  return `${r.code}-${r.horizon}`;
}

/** 数値ソート用の値抽出。欠損(超過なし等)は null で末尾送り。'code' は localeCompare で別処理。 */
function sortValue(r: EvaluationResult, key: SortKey): number | null {
  switch (key) {
    case "horizon":
      return r.horizon;
    case "returnPct":
      return r.returnPct;
    case "excessReturnPct":
      return r.excessReturnPct ?? null;
    case "maePct":
      return r.maePct;
    case "directionHit":
      return r.directionHit ? 1 : 0;
    default:
      return null;
  }
}

function SortTh({
  label,
  col,
  sortKey,
  sortDir,
  onSort,
  title,
}: {
  label: string;
  col: SortKey;
  sortKey: SortKey;
  sortDir: SortDir;
  onSort: (key: SortKey) => void;
  title?: string;
}) {
  const active = sortKey === col;
  return (
    <th
      className={`th cursor-pointer select-none hover:text-[#e6e9ef] ${
        active ? "text-[#e6e9ef]" : ""
      }`}
      onClick={() => onSort(col)}
      title={title}
      aria-sort={active ? (sortDir === "asc" ? "ascending" : "descending") : "none"}
    >
      {label}
      <span className="ml-1 text-[10px] text-up">
        {active ? (sortDir === "asc" ? "▲" : "▼") : ""}
      </span>
    </th>
  );
}
