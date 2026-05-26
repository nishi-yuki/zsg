#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ParserState {
    Normal,
    SingleQuote,
    DoubleQuote,
}

/// パイプライン全体を、シングルクォーテーション、ダブルクォーテーション、および
/// バックスラッシュエスケープを考慮して、パイプ（`|`）で各ステージに分割します。
pub fn parse_pipeline(input: &str) -> Vec<String> {
    let mut stages = Vec::new();
    let mut current_stage = String::new();
    let mut state = ParserState::Normal;
    let mut chars = input.chars().peekable();

    while let Some(c) = chars.next() {
        match state {
            // 【通常状態（クォート外）】
            ParserState::Normal => match c {
                '\\' => {
                    // クォート外のバックスラッシュは、次の文字を無条件にエスケープする
                    current_stage.push(c);
                    if let Some(next_c) = chars.next() {
                        current_stage.push(next_c);
                    }
                }
                '\'' => {
                    state = ParserState::SingleQuote;
                    current_stage.push(c);
                }
                '"' => {
                    state = ParserState::DoubleQuote;
                    current_stage.push(c);
                }
                '|' => {
                    // 通常状態でのパイプで分割
                    stages.push(current_stage.trim().to_string());
                    current_stage = String::new();
                }
                _ => {
                    current_stage.push(c);
                }
            },

            // 【シングルクォート内部】
            ParserState::SingleQuote => match c {
                '\'' => {
                    state = ParserState::Normal;
                    current_stage.push(c);
                }
                _ => {
                    // 全てそのまま無評価で文字として扱う
                    current_stage.push(c);
                }
            },

            // 【ダブルクォート内部】
            ParserState::DoubleQuote => match c {
                '"' => {
                    state = ParserState::Normal;
                    current_stage.push(c);
                }
                '\\' => {
                    // ダブルクォート内では、次の文字が '"' または '\\' の場合のみエスケープ
                    if let Some(&next_c) = chars.peek() {
                        if next_c == '"' || next_c == '\\' {
                            current_stage.push(c);
                            current_stage.push(chars.next().unwrap());
                        } else {
                            current_stage.push(c);
                        }
                    } else {
                        current_stage.push(c);
                    }
                }
                _ => {
                    current_stage.push(c);
                }
            },
        }
    }
    
    // 最後のステージを追加（空でなければ、または全体が空の場合でも追加）
    let last = current_stage.trim().to_string();
    if !last.is_empty() || stages.is_empty() {
        stages.push(last);
    }
    
    stages
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simple_pipeline_split() {
        // 通常のパイプによる単純な分割
        let input = r#"cat file.txt | grep error | awk '{print $2}'"#;
        let expected = vec![
            r#"cat file.txt"#.to_string(),
            r#"grep error"#.to_string(),
            r#"awk '{print $2}'"#.to_string(),
        ];
        assert_eq!(parse_pipeline(input), expected);
    }

    #[test]
    fn test_pipe_inside_double_quotes_ignored() {
        // ダブルクォート内のパイプ文字の無視
        let input = r#"echo "hello | world" | grep foo"#;
        let expected = vec![
            r#"echo "hello | world""#.to_string(),
            r#"grep foo"#.to_string(),
        ];
        assert_eq!(parse_pipeline(input), expected);
    }

    #[test]
    fn test_pipe_inside_single_quotes_ignored() {
        // シングルクォート内のパイプ文字の無視
        let input = r#"echo 'a | b' | grep foo"#;
        let expected = vec![
            r#"echo 'a | b'"#.to_string(),
            r#"grep foo"#.to_string(),
        ];
        assert_eq!(parse_pipeline(input), expected);
    }

    #[test]
    fn test_escaped_pipe_outside_quotes_ignored() {
        // クォート外のエスケープされたパイプ文字の無視
        let input = r#"echo hello \| world | grep foo"#;
        let expected = vec![
            r#"echo hello \| world"#.to_string(),
            r#"grep foo"#.to_string(),
        ];
        assert_eq!(parse_pipeline(input), expected);
    }

    #[test]
    fn test_empty_stages_preserved() {
        // 連続するパイプによる空ステージの維持
        let input = r#"ls | | grep foo"#;
        let expected = vec![
            r#"ls"#.to_string(),
            r#""#.to_string(),
            r#"grep foo"#.to_string(),
        ];
        assert_eq!(parse_pipeline(input), expected);
    }

    #[test]
    fn test_backslash_inside_single_quotes_treated_as_literal() {
        // シングルクォート内のバックスラッシュが閉じクォートをエスケープしないことの検証
        let input = r#"echo 'a\' | grep foo"#;
        let expected = vec![
            r#"echo 'a\'"#.to_string(),
            r#"grep foo"#.to_string(),
        ];
        assert_eq!(parse_pipeline(input), expected);
    }

    #[test]
    fn test_escaped_double_quote_inside_double_quotes_ignored() {
        // ダブルクォート内のエスケープされたダブルクォート (\") の検証
        let input = r#"grep "c\"d" | awk foo"#;
        let expected = vec![
            r#"grep "c\"d""#.to_string(),
            r#"awk foo"#.to_string(),
        ];
        assert_eq!(parse_pipeline(input), expected);
    }

    #[test]
    fn test_escaped_backslash_inside_double_quotes_ignored() {
        // ダブルクォート内のエスケープされたバックスラッシュ (\\) の検証
        let input = r#"echo "a\\b" | grep foo"#;
        let expected = vec![
            r#"echo "a\\b""#.to_string(),
            r#"grep foo"#.to_string(),
        ];
        assert_eq!(parse_pipeline(input), expected);
    }

    #[test]
    fn test_non_escape_backslash_inside_double_quotes_treated_as_literal() {
        // ダブルクォート内の非エスケープ対象バックスラッシュの検証
        let input = r#"awk "e\f" | grep foo"#;
        let expected = vec![
            r#"awk "e\f""#.to_string(),
            r#"grep foo"#.to_string(),
        ];
        assert_eq!(parse_pipeline(input), expected);
    }

    #[test]
    fn test_unbalanced_single_quote_handled_safely() {
        // 未クローズクォートの安全なハンドリング検証
        let input = r#"echo 'hello | grep world"#;
        let expected = vec![
            r#"echo 'hello | grep world"#.to_string(),
        ];
        assert_eq!(parse_pipeline(input), expected);
    }
}
