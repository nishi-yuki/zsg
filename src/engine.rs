use crate::cache::CacheManager;
use std::fs::File;
use std::io::{self, Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct StageStatus {
    pub command: String,
    pub cached: bool,
    pub duration: Duration,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PipelineResult {
    pub stages: Vec<StageStatus>,
    pub _success: bool,
}

/// パイプライン全体を実行します。
/// キャッシュが存在するステージはスキップし、新規または変更されたステージのみをサブプロセス起動します。
pub fn execute_pipeline(
    stages: &[String],
    cache_manager: &mut CacheManager,
) -> io::Result<PipelineResult> {
    let mut stage_statuses = Vec::new();
    let mut success = true;
    let mut first_miss_idx = None;

    // 1. まず各ステージのキャッシュヒット・ミスを確認
    for (idx, stage) in stages.iter().enumerate() {
        let accum_stages = &stages[0..=idx];
        if let Some(cache) = cache_manager.get(accum_stages) {
            stage_statuses.push(StageStatus {
                command: stage.clone(),
                cached: true,
                duration: cache.duration,
                error: None,
            });
        } else {
            first_miss_idx = Some(idx);
            break;
        }
    }

    // すべてキャッシュヒットした場合
    if first_miss_idx.is_none() && !stages.is_empty() {
        // 最終ステージのキャッシュ出力を再出力する
        let final_accum = stages.to_vec();
        if let Some(cache) = cache_manager.get(&final_accum) {
            let mut file = File::open(&cache.stdout_path)?;
            let mut buffer = [0u8; 4096];
            let mut stdout = io::stdout();
            loop {
                let bytes_read = file.read(&mut buffer)?;
                if bytes_read == 0 {
                    break;
                }
                stdout.write_all(&buffer[..bytes_read])?;
            }
            stdout.flush()?;
        }
        return Ok(PipelineResult {
            stages: stage_statuses,
            _success: true,
        });
    }

    let start_idx = first_miss_idx.unwrap();

    // ミスした最初のステージから順次実行
    for idx in start_idx..stages.iter().len() {
        let stage = &stages[idx];
        let accum_stages = stages[0..=idx].to_vec();
        
        // 前段の入力（stdin）の設定
        let stdin_source = if idx == 0 {
            Stdio::null()
        } else {
            // 前段は必ずキャッシュされている（直前の反復でキャッシュ化されたか、元からヒットしたか）
            let prev_accum = &stages[0..idx];
            let prev_cache = cache_manager.get(prev_accum).ok_or_else(|| {
                io::Error::new(io::ErrorKind::NotFound, "Previous stage cache not found")
            })?;
            Stdio::from(File::open(&prev_cache.stdout_path)?)
        };

        // 最終ステージ判定
        let is_final = idx == stages.len() - 1;

        if !is_final {
            // 中間ステージ: 出力は画面に出さず一時ファイルへ直接パイプ
            let (file, path) = cache_manager.create_cache_file(&accum_stages)?;
            let stdout_dest = Stdio::from(file);
            
            let start_time = Instant::now();
            let child = Command::new("sh")
                .arg("-c")
                .arg(stage)
                .stdin(stdin_source)
                .stdout(stdout_dest)
                .stderr(Stdio::inherit()) // stderrは画面に直通
                .spawn();

            match child {
                Ok(mut c) => {
                    let status = c.wait()?;
                    let duration = start_time.elapsed();
                    
                    if status.success() {
                        cache_manager.commit_cache(accum_stages, path, duration);
                        stage_statuses.push(StageStatus {
                            command: stage.clone(),
                            cached: false,
                            duration,
                            error: None,
                        });
                    } else {
                        success = false;
                        stage_statuses.push(StageStatus {
                            command: stage.clone(),
                            cached: false,
                            duration,
                            error: Some(format!("Exit code: {:?}", status.code())),
                        });
                        break;
                    }
                }
                Err(e) => {
                    success = false;
                    stage_statuses.push(StageStatus {
                        command: stage.clone(),
                        cached: false,
                        duration: Duration::ZERO,
                        error: Some(e.to_string()),
                    });
                    break;
                }
            }
        } else {
            // 最終ステージ: 画面出力をストリーミングしつつ一時ファイルにも保存
            let (mut cache_file, path) = cache_manager.create_cache_file(&accum_stages)?;
            
            let start_time = Instant::now();
            let child = Command::new("sh")
                .arg("-c")
                .arg(stage)
                .stdin(stdin_source)
                .stdout(Stdio::piped())
                .stderr(Stdio::inherit())
                .spawn();

            match child {
                Ok(mut c) => {
                    let mut child_stdout = c.stdout.take().ok_or_else(|| {
                        io::Error::new(io::ErrorKind::Other, "Failed to capture child stdout")
                    })?;
                    
                    let mut buffer = [0u8; 4096];
                    let mut stdout = io::stdout();
                    
                    loop {
                        let bytes_read = child_stdout.read(&mut buffer)?;
                        if bytes_read == 0 {
                            break;
                        }
                        stdout.write_all(&buffer[..bytes_read])?;
                        stdout.flush()?;
                        cache_file.write_all(&buffer[..bytes_read])?;
                    }
                    
                    let status = c.wait()?;
                    let duration = start_time.elapsed();
                    
                    if status.success() {
                        cache_manager.commit_cache(accum_stages, path, duration);
                        stage_statuses.push(StageStatus {
                            command: stage.clone(),
                            cached: false,
                            duration,
                            error: None,
                        });
                    } else {
                        success = false;
                        stage_statuses.push(StageStatus {
                            command: stage.clone(),
                            cached: false,
                            duration,
                            error: Some(format!("Exit code: {:?}", status.code())),
                        });
                        break;
                    }
                }
                Err(e) => {
                    success = false;
                    stage_statuses.push(StageStatus {
                        command: stage.clone(),
                        cached: false,
                        duration: Duration::ZERO,
                        error: Some(e.to_string()),
                    });
                    break;
                }
            }
        }
    }

    Ok(PipelineResult {
        stages: stage_statuses,
        _success: success,
    })
}
