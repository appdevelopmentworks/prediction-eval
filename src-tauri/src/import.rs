// CSV 取り込み(FR-1.1 / §6.1)。英語ヘッダに加え日本語ヘッダ別名も受理する。
// パースは純関数 `parse_predictions_csv` に集約し、command 層はファイル読み込みのみを担う。
use std::collections::HashMap;

use chrono::NaiveDate;

use crate::model::{AppError, Direction, Market, Prediction};

/// ヘッダ名を正規化し、内部の正準キーへ写像する。未知のヘッダは `None`。
fn canonical_header(raw: &str) -> Option<&'static str> {
    match raw.trim() {
        "code" | "コード" | "銘柄コード" => Some("code"),
        "name" | "銘柄名" | "名称" => Some("name"),
        "predicted_date" | "予想日" | "日付" => Some("predicted_date"),
        "direction" | "方向" | "予想" => Some("direction"),
        "market" | "市場" => Some("market"),
        "target_price" | "目標株価" => Some("target_price"),
        "confidence" | "確信度" => Some("confidence"),
        "score" | "スコア" => Some("score"),
        _ => None,
    }
}

fn parse_direction(s: &str) -> Result<Direction, AppError> {
    match s.trim().to_lowercase().as_str() {
        "up" | "u" | "上昇" | "買い" => Ok(Direction::Up),
        "down" | "d" | "下落" | "売り" => Ok(Direction::Down),
        other => Err(AppError::InvalidInput(format!(
            "direction が不正です: '{other}'(up/down で指定)"
        ))),
    }
}

fn parse_market(s: &str) -> Option<Market> {
    match s.trim().to_uppercase().as_str() {
        "JP" | "日本" | "東証" => Some(Market::Jp),
        "US" | "米国" | "米株" => Some(Market::Us),
        _ => None,
    }
}

fn parse_opt_f64(s: &str) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() {
        None
    } else {
        t.parse::<f64>().ok()
    }
}

/// CSV のバイト列を文字コードを判定してデコードする。
/// 優先順: BOM(UTF-8/UTF-16)→ UTF-8 厳密 → Shift_JIS(CP932)フォールバック。
/// Windows の Excel は CSV を既定で SJIS 保存するため、これに対応する。
pub fn decode_csv_bytes(bytes: &[u8]) -> String {
    // 1) BOM があればそれに従う(UTF-8 / UTF-16 LE / UTF-16 BE)。
    if let Some((enc, _)) = encoding_rs::Encoding::for_bom(bytes) {
        return enc.decode(bytes).0.into_owned();
    }
    // 2) 妥当な UTF-8 ならそのまま。
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.to_string();
    }
    // 3) それ以外は Shift_JIS(CP932)とみなす。
    encoding_rs::SHIFT_JIS.decode(bytes).0.into_owned()
}

/// CSV のバイト列を文字コード自動判定で取り込む(FR-1.1)。command 層はこれを使う。
pub fn parse_predictions_csv_bytes(bytes: &[u8]) -> Result<Vec<Prediction>, AppError> {
    parse_predictions_csv(&decode_csv_bytes(bytes))
}

/// CSV 本文(UTF-8、BOM 有無両対応)を `Prediction` 列へ変換する。
pub fn parse_predictions_csv(content: &str) -> Result<Vec<Prediction>, AppError> {
    // UTF-8 BOM を除去。
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);

    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(content.as_bytes());

    let headers = rdr
        .headers()
        .map_err(|e| AppError::Csv(e.to_string()))?
        .clone();

    // 正準キー → 列インデックス。
    let mut idx: HashMap<&'static str, usize> = HashMap::new();
    for (i, h) in headers.iter().enumerate() {
        if let Some(key) = canonical_header(h) {
            idx.entry(key).or_insert(i);
        }
    }

    for required in ["code", "name", "predicted_date", "direction"] {
        if !idx.contains_key(required) {
            return Err(AppError::InvalidInput(format!(
                "必須列 '{required}' がありません(最低限 code,name,predicted_date,direction が必要)"
            )));
        }
    }

    let get = |rec: &csv::StringRecord, key: &str| -> String {
        idx.get(key)
            .and_then(|&i| rec.get(i))
            .unwrap_or("")
            .to_string()
    };

    let mut out = Vec::new();
    for (row, record) in rdr.records().enumerate() {
        let rec = record.map_err(|e| AppError::Csv(format!("行 {}: {e}", row + 2)))?;

        let code = get(&rec, "code");
        let name = get(&rec, "name");
        let date_str = get(&rec, "predicted_date");
        let dir_str = get(&rec, "direction");

        // 完全な空行はスキップ。
        if code.is_empty() && name.is_empty() && date_str.is_empty() {
            continue;
        }
        if code.is_empty() {
            return Err(AppError::InvalidInput(format!("行 {}: code が空です", row + 2)));
        }

        let predicted_date = NaiveDate::parse_from_str(date_str.trim(), "%Y-%m-%d")
            .map_err(|_| AppError::InvalidInput(format!(
                "行 {}: predicted_date が不正です: '{date_str}'(YYYY-MM-DD)",
                row + 2
            )))?;
        let direction = parse_direction(&dir_str)
            .map_err(|e| AppError::InvalidInput(format!("行 {}: {e}", row + 2)))?;

        // market は明示があれば優先、無ければコード書式から推定(§6.1)。
        let market = parse_market(&get(&rec, "market"))
            .unwrap_or_else(|| Market::infer_from_code(&code));

        out.push(Prediction {
            code,
            name,
            market,
            predicted_date,
            direction,
            target_price: parse_opt_f64(&get(&rec, "target_price")),
            confidence: parse_opt_f64(&get(&rec, "confidence")),
            score: parse_opt_f64(&get(&rec, "score")),
        });
    }

    if out.is_empty() {
        return Err(AppError::InvalidInput("有効な予想行がありません".into()));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_english_header() {
        let csv = "code,name,predicted_date,direction,market\n\
                   7203,トヨタ自動車,2026-01-15,up,JP\n\
                   AAPL,Apple,2026-01-15,down,US\n";
        let preds = parse_predictions_csv(csv).unwrap();
        assert_eq!(preds.len(), 2);
        assert_eq!(preds[0].code, "7203");
        assert_eq!(preds[0].market, Market::Jp);
        assert_eq!(preds[0].direction, Direction::Up);
        assert_eq!(preds[1].market, Market::Us);
        assert_eq!(preds[1].direction, Direction::Down);
    }

    #[test]
    fn infers_market_when_absent() {
        let csv = "code,name,predicted_date,direction\n\
                   155A,情報戦略T,2026-01-15,up\n\
                   MSFT,Microsoft,2026-01-15,up\n";
        let preds = parse_predictions_csv(csv).unwrap();
        assert_eq!(preds[0].market, Market::Jp); // 数字始まり
        assert_eq!(preds[1].market, Market::Us); // 英字始まり
    }

    #[test]
    fn handles_bom_and_japanese_headers() {
        let csv = "\u{feff}コード,銘柄名,予想日,方向\n\
                   6506,安川電,2026-02-03,下落\n";
        let preds = parse_predictions_csv(csv).unwrap();
        assert_eq!(preds.len(), 1);
        assert_eq!(preds[0].code, "6506");
        assert_eq!(preds[0].name, "安川電");
        assert_eq!(preds[0].direction, Direction::Down);
    }

    #[test]
    fn optional_columns_parsed() {
        let csv = "code,name,predicted_date,direction,confidence,score,target_price\n\
                   7203,トヨタ,2026-01-15,up,0.7,1.2,3500\n";
        let p = &parse_predictions_csv(csv).unwrap()[0];
        assert_eq!(p.confidence, Some(0.7));
        assert_eq!(p.score, Some(1.2));
        assert_eq!(p.target_price, Some(3500.0));
    }

    #[test]
    fn missing_required_column_errors() {
        let csv = "code,name\n7203,トヨタ\n";
        assert!(parse_predictions_csv(csv).is_err());
    }

    #[test]
    fn bad_date_errors_with_row() {
        let csv = "code,name,predicted_date,direction\n7203,トヨタ,2026/01/15,up\n";
        let err = parse_predictions_csv(csv).unwrap_err();
        assert!(matches!(err, AppError::InvalidInput(_)));
    }

    #[test]
    fn parses_shift_jis_with_japanese_headers() {
        // Windows Excel 既定の SJIS(CP932)で保存された CSV を想定。
        let utf8 = "コード,銘柄名,予想日,方向\n6506,安川電,2026-02-03,下落\n8095,アステナH,2026-01-15,上昇\n";
        let (sjis, _, had_errors) = encoding_rs::SHIFT_JIS.encode(utf8);
        assert!(!had_errors, "SJIS にエンコードできること");
        // バイト列が UTF-8 として不正(=SJIS と判定される)であることを確認。
        assert!(std::str::from_utf8(&sjis).is_err());

        let preds = parse_predictions_csv_bytes(&sjis).unwrap();
        assert_eq!(preds.len(), 2);
        assert_eq!(preds[0].code, "6506");
        assert_eq!(preds[0].name, "安川電");
        assert_eq!(preds[0].direction, Direction::Down);
        assert_eq!(preds[1].name, "アステナH");
        assert_eq!(preds[1].direction, Direction::Up);
    }

    #[test]
    fn bytes_path_handles_utf8_and_bom() {
        // BOM 付き UTF-8
        let with_bom = "\u{feff}code,name,predicted_date,direction\n7203,トヨタ,2026-01-15,up\n";
        let preds = parse_predictions_csv_bytes(with_bom.as_bytes()).unwrap();
        assert_eq!(preds[0].name, "トヨタ");

        // BOM なし UTF-8
        let plain = "code,name,predicted_date,direction\nAAPL,Apple,2026-01-15,up\n";
        let preds = parse_predictions_csv_bytes(plain.as_bytes()).unwrap();
        assert_eq!(preds[0].code, "AAPL");
    }

    #[test]
    fn decode_detects_encodings() {
        // 純 ASCII は UTF-8 経路。
        assert_eq!(decode_csv_bytes(b"code,name\n"), "code,name\n");
        // SJIS 日本語は SJIS 経路で復元。
        let (sjis, _, _) = encoding_rs::SHIFT_JIS.encode("安川電");
        assert_eq!(decode_csv_bytes(&sjis), "安川電");
    }
}
