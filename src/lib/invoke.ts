// Tauri command の型付きラッパ(§10)。フロントから外部 API を直接叩かず、
// すべてこの層を経由して Rust backend(invoke)を呼ぶ。
// 型は Rust の serde モデル(camelCase 直列化)に対応させる。
import { invoke } from "@tauri-apps/api/core";

// ---- モデル型(model/*.rs と対応) ----------------------------------------

export type Market = "JP" | "US";
export type Direction = "up" | "down";
export type HitRule = "bySign" | "byExcess";
export type EntryRule = "closeOfPredictedDay" | "openNextDay" | "vwap";
export type BenchmarkSpec = "auto" | "nikkei225" | "topix" | "sp500" | "off";

export interface Prediction {
  code: string;
  name: string;
  market: Market;
  predictedDate: string; // YYYY-MM-DD
  direction: Direction;
  targetPrice?: number;
  confidence?: number;
  score?: number;
}

export interface PriceBar {
  date: string;
  open: number;
  high: number;
  low: number;
  close: number;
  adjClose: number;
  splitAdjClose: number;
  volume: number;
}

export interface EvaluationConfig {
  endDate?: string | null;
  horizons: number[];
  benchmark: BenchmarkSpec;
  hitRule: HitRule;
  entryRule: EntryRule;
}

export interface EvaluationResult {
  code: string;
  name: string;
  horizon: number;
  entryDate: string;
  exitDate: string;
  entryPrice: number;
  exitPrice: number;
  returnPct: number;
  pnlPerShare: number;
  directionHit: boolean;
  benchmarkReturnPct?: number;
  excessReturnPct?: number;
  mfePct: number;
  maePct: number;
  returnCurve: [string, number][];
}

export interface AggregateResult {
  horizon: number;
  n: number;
  hitCount: number;
  hitRate: number;
  binomialPValue: number;
  meanReturnPct: number;
  medianReturnPct: number;
  winCount: number;
  lossCount: number;
  maxReturnPct: number;
  minReturnPct: number;
  meanExcessReturnPct?: number;
  tStat?: number;
  tPValue?: number;
}

// ---- command ラッパ -------------------------------------------------------

export function ping(name: string): Promise<string> {
  return invoke<string>("ping", { name });
}

export function importPredictionsCsv(path: string): Promise<Prediction[]> {
  return invoke<Prediction[]>("import_predictions_csv", { path });
}

export function addPrediction(prediction: Prediction): Promise<Prediction> {
  return invoke<Prediction>("add_prediction", { prediction });
}

export function fetchPrices(
  symbol: string,
  start: string,
  end: string,
): Promise<PriceBar[]> {
  return invoke<PriceBar[]>("fetch_prices", { symbol, start, end });
}

export function evaluate(
  predictions: Prediction[],
  config: EvaluationConfig,
): Promise<EvaluationResult[]> {
  return invoke<EvaluationResult[]>("evaluate", { predictions, config });
}

export function aggregate(
  results: EvaluationResult[],
): Promise<AggregateResult[]> {
  return invoke<AggregateResult[]>("aggregate", { results });
}

export function exportResults(
  results: EvaluationResult[],
  format: "csv" | "json" | "jsonl",
  path: string,
): Promise<void> {
  return invoke<void>("export_results", { results, format, path });
}
