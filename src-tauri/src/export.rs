// 結果のエクスポート(FR-6.2)。CSV / JSON / JSONL を文字列として生成する純関数群。
// command 層はこれをファイルに書き出すだけ。return_curve は CSV では省く(ネストのため)。
use crate::model::{AppError, EvaluationResult};

fn fmt_opt(v: Option<f64>) -> String {
    v.map(|x| x.to_string()).unwrap_or_default()
}

/// フラットな列の CSV を生成する。
pub fn to_csv(results: &[EvaluationResult]) -> Result<String, AppError> {
    let mut wtr = csv::Writer::from_writer(vec![]);
    wtr.write_record([
        "code",
        "name",
        "horizon",
        "entry_date",
        "exit_date",
        "entry_price",
        "exit_price",
        "return_pct",
        "pnl_per_share",
        "direction_hit",
        "benchmark_return_pct",
        "excess_return_pct",
        "mfe_pct",
        "mae_pct",
    ])
    .map_err(|e| AppError::Csv(e.to_string()))?;

    for r in results {
        wtr.write_record([
            r.code.clone(),
            r.name.clone(),
            r.horizon.to_string(),
            r.entry_date.to_string(),
            r.exit_date.to_string(),
            r.entry_price.to_string(),
            r.exit_price.to_string(),
            r.return_pct.to_string(),
            r.pnl_per_share.to_string(),
            r.direction_hit.to_string(),
            fmt_opt(r.benchmark_return_pct),
            fmt_opt(r.excess_return_pct),
            r.mfe_pct.to_string(),
            r.mae_pct.to_string(),
        ])
        .map_err(|e| AppError::Csv(e.to_string()))?;
    }
    let bytes = wtr.into_inner().map_err(|e| AppError::Csv(e.to_string()))?;
    String::from_utf8(bytes).map_err(|e| AppError::Csv(e.to_string()))
}

/// 整形済み JSON 配列。
pub fn to_json(results: &[EvaluationResult]) -> Result<String, AppError> {
    serde_json::to_string_pretty(results).map_err(|e| AppError::Parse(e.to_string()))
}

/// JSONL(1 行 1 オブジェクト)。
pub fn to_jsonl(results: &[EvaluationResult]) -> Result<String, AppError> {
    let mut s = String::new();
    for r in results {
        s.push_str(&serde_json::to_string(r).map_err(|e| AppError::Parse(e.to_string()))?);
        s.push('\n');
    }
    Ok(s)
}

/// `format`("csv" | "json" | "jsonl")に応じた文字列を返す。
pub fn render(results: &[EvaluationResult], format: &str) -> Result<String, AppError> {
    match format.to_lowercase().as_str() {
        "csv" => to_csv(results),
        "json" => to_json(results),
        "jsonl" => to_jsonl(results),
        other => Err(AppError::InvalidInput(format!(
            "未知のエクスポート形式: '{other}'(csv|json|jsonl)"
        ))),
    }
}

/// 出力先 OS に応じてバイト列へエンコードする。
/// Windows かつ CSV のときだけ Shift_JIS(CP932)。Excel の既定文字コードに合わせる。
/// JSON / JSONL は相互運用性のため常に UTF-8。
pub fn encode_for_target(content: &str, format: &str, is_windows: bool) -> Vec<u8> {
    if is_windows && format.eq_ignore_ascii_case("csv") {
        encoding_rs::SHIFT_JIS.encode(content).0.into_owned()
    } else {
        content.as_bytes().to_vec()
    }
}

/// 実行中の OS を判定して、書き出すバイト列を生成する。
pub fn render_bytes(results: &[EvaluationResult], format: &str) -> Result<Vec<u8>, AppError> {
    let content = render(results, format)?;
    Ok(encode_for_target(&content, format, cfg!(target_os = "windows")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn sample() -> Vec<EvaluationResult> {
        vec![EvaluationResult {
            code: "7203".into(),
            name: "トヨタ".into(),
            horizon: 7,
            entry_date: NaiveDate::from_ymd_opt(2026, 1, 15).unwrap(),
            exit_date: NaiveDate::from_ymd_opt(2026, 1, 22).unwrap(),
            entry_price: 100.0,
            exit_price: 110.0,
            return_pct: 10.0,
            pnl_per_share: 100.0,
            direction_hit: true,
            benchmark_return_pct: Some(3.0),
            excess_return_pct: Some(7.0),
            mfe_pct: 12.0,
            mae_pct: -1.0,
            return_curve: vec![(NaiveDate::from_ymd_opt(2026, 1, 15).unwrap(), 0.0)],
        }]
    }

    #[test]
    fn csv_has_header_and_row() {
        let csv = to_csv(&sample()).unwrap();
        assert!(csv.contains("code,name,horizon"));
        assert!(csv.contains("7203,トヨタ,7"));
    }

    #[test]
    fn jsonl_one_line_per_result() {
        let jsonl = to_jsonl(&sample()).unwrap();
        assert_eq!(jsonl.lines().count(), 1);
        assert!(jsonl.contains("\"returnPct\":10")); // camelCase 直列化
    }

    #[test]
    fn render_rejects_unknown_format() {
        assert!(render(&sample(), "xml").is_err());
    }

    #[test]
    fn windows_csv_is_shift_jis() {
        let content = "code,name\n6506,安川電\n";
        let bytes = encode_for_target(content, "csv", true);
        // SJIS は日本語を含むと UTF-8 として不正。
        assert!(std::str::from_utf8(&bytes).is_err());
        // SJIS としてデコードすると元に戻る。
        let (decoded, _, had_err) = encoding_rs::SHIFT_JIS.decode(&bytes);
        assert!(!had_err);
        assert_eq!(decoded, content);
    }

    #[test]
    fn non_windows_csv_is_utf8() {
        let content = "code,name\n6506,安川電\n";
        let bytes = encode_for_target(content, "csv", false);
        assert_eq!(std::str::from_utf8(&bytes).unwrap(), content);
    }

    #[test]
    fn json_stays_utf8_even_on_windows() {
        // JSON/JSONL は Windows でも UTF-8 のまま(SJIS 化しない)。
        let content = "{\"name\":\"安川電\"}";
        let bytes = encode_for_target(content, "json", true);
        assert_eq!(std::str::from_utf8(&bytes).unwrap(), content);
        let jsonl = encode_for_target(content, "jsonl", true);
        assert_eq!(std::str::from_utf8(&jsonl).unwrap(), content);
    }
}
