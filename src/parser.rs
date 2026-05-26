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
    fn test_simple_split() {
        let input = "cat file.txt | grep error | awk '{print $2}'";
        let expected = vec![
            "cat file.txt".to_string(),
            "grep error".to_string(),
            "awk '{print $2}'".to_string(),
        ];
        assert_eq!(parse_pipeline(input), expected);
    }

    #[test]
    fn test_pipe_in_quotes() {
        let input = "echo \"hello | world\" | grep '|' | echo 'a | b'";
        let expected = vec![
            "echo \"hello | world\"".to_string(),
            "grep '|'".to_string(),
            "echo 'a | b'".to_string(),
        ];
        assert_eq!(parse_pipeline(input), expected);
    }

    #[test]
    fn test_escaped_pipe() {
        let input = "echo hello \\| world | grep foo";
        let expected = vec![
            "echo hello \\| world".to_string(),
            "grep foo".to_string(),
        ];
        assert_eq!(parse_pipeline(input), expected);
    }

    #[test]
    fn test_empty_stages() {
        let input = "ls | | grep foo";
        let expected = vec![
            "ls".to_string(),
            "".to_string(),
            "grep foo".to_string(),
        ];
        assert_eq!(parse_pipeline(input), expected);
    }

    #[test]
    fn test_single_quote_backslash() {
        let input = "echo 'a\\b' | grep '\\'";
        let expected = vec![
            "echo 'a\\b'".to_string(),
            "grep '\\'".to_string(),
        ];
        assert_eq!(parse_pipeline(input), expected);
    }
}
