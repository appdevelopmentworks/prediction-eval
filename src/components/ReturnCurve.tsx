"use client";

// 依存を増やさない軽量 SVG リターン曲線(エントリー基準の累積 %)。
// 仕様 §13 の lightweight-charts への差し替えは UI 作り込み時に行う拡張点。
import { useMemo } from "react";

export function ReturnCurve({
  curve,
  width = 640,
  height = 200,
}: {
  curve: [string, number][];
  width?: number;
  height?: number;
}) {
  const geom = useMemo(() => {
    if (curve.length < 2) return null;
    const ys = curve.map((p) => p[1]);
    const min = Math.min(...ys, 0);
    const max = Math.max(...ys, 0);
    const pad = 12;
    const span = max - min || 1;
    const x = (i: number) =>
      pad + (i / (curve.length - 1)) * (width - pad * 2);
    const y = (v: number) =>
      pad + (1 - (v - min) / span) * (height - pad * 2);
    const path = curve
      .map((p, i) => `${i === 0 ? "M" : "L"} ${x(i).toFixed(1)} ${y(p[1]).toFixed(1)}`)
      .join(" ");
    const zeroY = y(0);
    const last = ys[ys.length - 1];
    return { path, zeroY, x, y, min, max, last };
  }, [curve, width, height]);

  if (!geom) {
    return <p className="text-sm text-muted">曲線を描くデータがありません。</p>;
  }

  const stroke = geom.last >= 0 ? "#22c55e" : "#ef4444";

  return (
    <svg
      width="100%"
      viewBox={`0 0 ${width} ${height}`}
      className="rounded-md border border-border bg-bg"
      role="img"
      aria-label="リターン曲線"
    >
      {/* ゼロライン */}
      <line
        x1={0}
        x2={width}
        y1={geom.zeroY}
        y2={geom.zeroY}
        stroke="#2a3346"
        strokeDasharray="4 4"
      />
      <path d={geom.path} fill="none" stroke={stroke} strokeWidth={2} />
      <text x={8} y={14} fill="#8b95a7" fontSize={11}>
        max {geom.max.toFixed(1)}%
      </text>
      <text x={8} y={height - 6} fill="#8b95a7" fontSize={11}>
        min {geom.min.toFixed(1)}%
      </text>
    </svg>
  );
}
