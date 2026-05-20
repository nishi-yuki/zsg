use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyModifiers},
    terminal::{self, ClearType},
    QueueableCommand,
};
use std::io::{self, stdout, Write};
use crate::cache::CacheManager;
use crate::engine::{execute_pipeline, PipelineResult};
use crate::parser::parse_pipeline;

pub struct History {
    items: Vec<String>,
    current_idx: Option<usize>,
    temp_buffer: String,
}

impl History {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            current_idx: None,
            temp_buffer: String::new(),
        }
    }

    pub fn add(&mut self, item: String) {
        let trimmed = item.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        if self.items.last() != Some(&trimmed) {
            self.items.push(trimmed);
        }
        self.current_idx = None;
    }

    pub fn move_up(&mut self, current_buf: &str) -> Option<String> {
        if self.items.is_empty() {
            return None;
        }
        let idx = match self.current_idx {
            None => {
                self.temp_buffer = current_buf.to_string();
                self.items.len() - 1
            }
            Some(i) if i > 0 => i - 1,
            Some(i) => i,
        };
        self.current_idx = Some(idx);
        Some(self.items[idx].clone())
    }

    pub fn move_down(&mut self) -> Option<String> {
        let idx = match self.current_idx {
            None => return None,
            Some(i) if i + 1 < self.items.len() => i + 1,
            Some(_) => {
                self.current_idx = None;
                return Some(self.temp_buffer.clone());
            }
        };
        self.current_idx = Some(idx);
        Some(self.items[idx].clone())
    }
}

/// TUIセッションの対話処理を行います。
/// 確定したコマンド文字列（標準出力に出力するもの）またはキャンセルの場合はNoneを返します。
pub fn run_interactive_session() -> io::Result<Option<String>> {
    let mut cache_manager = CacheManager::new()?;
    let mut history = History::new();
    
    let mut buffer = String::new();
    let mut cursor_pos = 0;
    
    let prompt = "cmpsh> ";
    
    println!("cmpsh - パイプラインキャッシュ・ワンライナー構築アシスタント");
    println!("  [Enter] 実行・評価  |  [Ctrl-Enter] / [Ctrl-D] 確定終了  |  [Ctrl-C] 中止");
    println!("----------------------------------------------------------------------");
    
    render_line(prompt, &buffer, cursor_pos)?;

    loop {
        // キーボード入力待ちのための生モード移行
        terminal::enable_raw_mode()?;
        
        let event = event::read()?;
        
        if let Event::Key(key) = event {
            // アボート (Ctrl-C)
            if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
                terminal::disable_raw_mode()?;
                println!("\n中止されました。");
                return Ok(None);
            }
            
            // 確定して終了 (Ctrl-Enter または Ctrl-D / Ctrl-J)
            let is_ctrl_enter = key.code == KeyCode::Enter && key.modifiers.contains(KeyModifiers::CONTROL);
            let is_ctrl_d = key.code == KeyCode::Char('d') && key.modifiers.contains(KeyModifiers::CONTROL);
            let is_ctrl_j = key.code == KeyCode::Char('j') && key.modifiers.contains(KeyModifiers::CONTROL);
            
            if is_ctrl_enter || is_ctrl_d || is_ctrl_j {
                terminal::disable_raw_mode()?;
                let final_cmd = buffer.trim().to_string();
                if final_cmd.is_empty() {
                    println!("\nコマンドが空のため、終了します。");
                    return Ok(None);
                }
                println!();
                return Ok(Some(final_cmd));
            }
            
            match key.code {
                KeyCode::Char('l') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    // 画面クリア
                    terminal::disable_raw_mode()?;
                    print!("\x1B[2J\x1B[1;1H");
                    io::stdout().flush()?;
                    println!("cmpsh - パイプラインキャッシュ・ワンライナー構築アシスタント");
                    println!("  [Enter] 実行・評価  |  [Ctrl-Enter] / [Ctrl-D] 確定終了  |  [Ctrl-C] 中止");
                    println!("----------------------------------------------------------------------");
                    render_line(prompt, &buffer, cursor_pos)?;
                }
                KeyCode::Char(c) => {
                    // 通常の文字入力
                    let char_idx = buffer.chars().take(cursor_pos).map(|ch| ch.len_utf8()).sum::<usize>();
                    buffer.insert(char_idx, c);
                    cursor_pos += 1;
                    render_line(prompt, &buffer, cursor_pos)?;
                }
                KeyCode::Backspace => {
                    if cursor_pos > 0 {
                        cursor_pos -= 1;
                        let char_idx = buffer.chars().take(cursor_pos).map(|ch| ch.len_utf8()).sum::<usize>();
                        buffer.remove(char_idx);
                        render_line(prompt, &buffer, cursor_pos)?;
                    }
                }
                KeyCode::Delete => {
                    if cursor_pos < buffer.chars().count() {
                        let char_idx = buffer.chars().take(cursor_pos).map(|ch| ch.len_utf8()).sum::<usize>();
                        buffer.remove(char_idx);
                        render_line(prompt, &buffer, cursor_pos)?;
                    }
                }
                KeyCode::Left => {
                    if cursor_pos > 0 {
                        cursor_pos -= 1;
                        render_line(prompt, &buffer, cursor_pos)?;
                    }
                }
                KeyCode::Right => {
                    if cursor_pos < buffer.chars().count() {
                        cursor_pos += 1;
                        render_line(prompt, &buffer, cursor_pos)?;
                    }
                }
                KeyCode::Home => {
                    cursor_pos = 0;
                    render_line(prompt, &buffer, cursor_pos)?;
                }
                KeyCode::End => {
                    cursor_pos = buffer.chars().count();
                    render_line(prompt, &buffer, cursor_pos)?;
                }
                KeyCode::Up => {
                    if let Some(prev) = history.move_up(&buffer) {
                        buffer = prev;
                        cursor_pos = buffer.chars().count();
                        render_line(prompt, &buffer, cursor_pos)?;
                    }
                }
                KeyCode::Down => {
                    if let Some(next) = history.move_down() {
                        buffer = next;
                        cursor_pos = buffer.chars().count();
                        render_line(prompt, &buffer, cursor_pos)?;
                    }
                }

                KeyCode::Enter => {
                    // パイプラインの実行・評価
                    terminal::disable_raw_mode()?;
                    println!();
                    
                    let stages = parse_pipeline(&buffer);
                    if stages.is_empty() || (stages.len() == 1 && stages[0].is_empty()) {
                        println!("実行可能なコマンドがありません。");
                        render_line(prompt, &buffer, cursor_pos)?;
                        continue;
                    }
                    
                    // コマンドを実行
                    match execute_pipeline(&stages, &mut cache_manager) {
                        Ok(result) => {
                            history.add(buffer.clone());
                            print_status_line(&result);
                        }
                        Err(e) => {
                            // 実行エラー表示
                            eprintln!("\x1b[31m実行エラー: {}\x1b[0m", e);
                        }
                    }
                    
                    render_line(prompt, &buffer, cursor_pos)?;
                }
                _ => {}
            }
        }
    }
}

/// プロンプトと現在入力中のバッファ、およびカーソル位置を描画します。
fn render_line(prompt: &str, buffer: &str, cursor_pos: usize) -> io::Result<()> {
    let mut stdout = stdout();
    stdout.queue(cursor::MoveToColumn(0))?;
    stdout.queue(terminal::Clear(ClearType::CurrentLine))?;
    
    write!(stdout, "{}{}", prompt, buffer)?;
    
    // UTF-8のマルチバイトを考慮したカーソルカラム位置計算
    let col = (prompt.chars().count() + buffer.chars().take(cursor_pos).count()) as u16;
    stdout.queue(cursor::MoveToColumn(col))?;
    
    stdout.flush()?;
    Ok(())
}

/// パイプラインの各段の実行状態を美しく着色して1行で出力します。
fn print_status_line(result: &PipelineResult) {
    print!("  └─ ");
    for (idx, stage) in result.stages.iter().enumerate() {
        if idx > 0 {
            print!(" ──▶ ");
        }
        
        let status_bullet = if let Some(_) = &stage.error {
            "\x1b[31m●\x1b[0m" // 赤丸 (エラー)
        } else if stage.cached {
            "\x1b[32m●\x1b[0m" // 緑丸 (キャッシュヒット)
        } else {
            "\x1b[36m●\x1b[0m" // シアン丸 (新規実行成功)
        };
        
        let duration_str = format!("{:.2?}", stage.duration);
        let tag = if let Some(err) = &stage.error {
            format!("error: {}", err)
        } else if stage.cached {
            format!("cached, {}", duration_str)
        } else {
            duration_str
        };
        
        // テキスト色制御
        if let Some(_) = &stage.error {
            print!("{} \x1b[31m[{}] ({})\x1b[0m", status_bullet, stage.command, tag);
        } else if stage.cached {
            print!("{} \x1b[2m[{}] ({})\x1b[0m", status_bullet, stage.command, tag);
        } else {
            print!("{} \x1b[1m[{}]\x1b[0m ({})", status_bullet, stage.command, tag);
        }
    }
    println!("\n");
}
