/// パイプライン全体を、シングルクォーテーション、ダブルクォーテーション、および
/// バックスラッシュエスケープを考慮して、パイプ（`|`）で各ステージに分割します。
pub fn parse_pipeline(input: &str) -> Vec<String> {
    let mut stages = Vec::new();
    let mut current_stage = String::new();
    let mut in_single_quote = false;
    let mut in_double_quote = false;
    let mut chars = input.chars().peekable();

    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                // エスケープ文字の処理。エスケープ文字自体と、その次の文字をそのまま現在のステージに追加
                current_stage.push(c);
                if let Some(next_c) = chars.next() {
                    current_stage.push(next_c);
                }
            }
            '\'' if !in_double_quote => {
                // シングルクォートのトグル
                in_single_quote = !in_single_quote;
                current_stage.push(c);
            }
            '"' if !in_single_quote => {
                // ダブルクォートのトグル
                in_double_quote = !in_double_quote;
                current_stage.push(c);
            }
            '|' if !in_single_quote && !in_double_quote => {
                // クォート外のパイプで分割
                stages.push(current_stage.trim().to_string());
                current_stage = String::new();
            }
            _ => {
                current_stage.push(c);
            }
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
}
