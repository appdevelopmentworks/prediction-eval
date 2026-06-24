// 表示用フォーマッタ。

export function pct(v: number | null | undefined, digits = 2): string {
  if (v === null || v === undefined || Number.isNaN(v)) return "—";
  const s = v.toFixed(digits);
  return `${v > 0 ? "+" : ""}${s}%`;
}

export function num(v: number | null | undefined, digits = 2): string {
  if (v === null || v === undefined || Number.isNaN(v)) return "—";
  return v.toFixed(digits);
}

/** p 値の表示。小さい値は指数表記。 */
export function pval(v: number | null | undefined): string {
  if (v === null || v === undefined || Number.isNaN(v)) return "—";
  if (v < 0.001) return v.toExponential(1);
  return v.toFixed(3);
}

/** 上昇=緑 / 下落=赤 / 0近傍=中立 の文字色クラス。 */
export function signClass(v: number | null | undefined): string {
  if (v === null || v === undefined || Number.isNaN(v)) return "text-muted";
  if (v > 0) return "text-up";
  if (v < 0) return "text-down";
  return "text-muted";
}

/** ホライズン(日数)を人間可読ラベルへ。0 は終了日指定の結果を表す。 */
export function horizonLabel(days: number): string {
  if (days === 0) return "終了日";
  const map: Record<number, string> = { 7: "1週", 30: "1ヶ月", 90: "3ヶ月", 180: "6ヶ月" };
  return map[days] ?? `${days}日`;
}
