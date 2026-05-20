mod parser;
mod cache;
mod engine;
mod editor;

use std::io;

fn main() -> io::Result<()> {
    match editor::run_interactive_session()? {
        Some(command) => {
            // 確定したワンライナーを標準出力に出力
            println!("{}", command);
        }
        None => {
            // キャンセルの場合は何も出力しない
        }
    }
    Ok(())
}
