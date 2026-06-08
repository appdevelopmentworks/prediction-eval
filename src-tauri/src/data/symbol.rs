use crate::model::Market;

/// 銘柄コード + 市場から Yahoo Finance のシンボルを作る(§11.3)。
/// - 日本株: `{code}.T`(新コード体系 `155A` も `155A.T`)
/// - 米株: ティッカーそのまま(`AAPL`)
pub fn to_yahoo_symbol(code: &str, market: Market) -> String {
    let code = code.trim();
    match market {
        Market::Jp => format!("{code}.T"),
        Market::Us => code.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jp_code_gets_t_suffix() {
        assert_eq!(to_yahoo_symbol("7203", Market::Jp), "7203.T");
        // 新コード体系(英数字混在)
        assert_eq!(to_yahoo_symbol("155A", Market::Jp), "155A.T");
    }

    #[test]
    fn us_code_is_passthrough() {
        assert_eq!(to_yahoo_symbol("AAPL", Market::Us), "AAPL");
    }

    #[test]
    fn whitespace_is_trimmed() {
        assert_eq!(to_yahoo_symbol(" 6506 ", Market::Jp), "6506.T");
    }
}
