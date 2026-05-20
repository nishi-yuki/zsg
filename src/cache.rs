use std::collections::HashMap;
use std::fs::File;
use std::hash::{Hash, Hasher};
use std::io;
use std::path::PathBuf;
use std::time::Duration;
use tempfile::TempDir;

#[derive(Clone, Debug)]
pub struct StageCache {
    pub stdout_path: PathBuf,
    pub duration: Duration,
}

pub struct CacheManager {
    _temp_dir: TempDir,
    base_path: PathBuf,
    // キー: 累積ステージコマンドのハッシュ値 (u64)
    // 値: キャッシュファイル情報
    caches: HashMap<u64, StageCache>,
    // デバッグ・追跡用の履歴レコード
    stages_history: HashMap<u64, Vec<String>>,
}

impl CacheManager {
    /// 新しいキャッシュマネージャーを作成し、固有の一時ディレクトリを初期化します。
    pub fn new() -> io::Result<Self> {
        let temp_dir = TempDir::new()?;
        let base_path = temp_dir.path().to_path_buf();
        Ok(Self {
            _temp_dir: temp_dir,
            base_path,
            caches: HashMap::new(),
            stages_history: HashMap::new(),
        })
    }

    /// 累積ステージ配列のハッシュキーを算出します。
    fn calculate_key(accum_stages: &[String]) -> u64 {
        let mut s = std::collections::hash_map::DefaultHasher::new();
        accum_stages.hash(&mut s);
        s.finish()
    }

    /// キャッシュが存在するか確認し、存在する場合はメタデータを返します。
    pub fn get(&self, accum_stages: &[String]) -> Option<&StageCache> {
        let key = Self::calculate_key(accum_stages);
        self.caches.get(&key)
    }

    /// 新たなステージのキャッシュ書き込み用ファイルを作成します。
    pub fn create_cache_file(&self, accum_stages: &[String]) -> io::Result<(File, PathBuf)> {
        let key = Self::calculate_key(accum_stages);
        let file_name = format!("cache_{:016x}.tmp", key);
        let path = self.base_path.join(file_name);
        
        // ファイルを作成して書き込み用に開く
        let file = File::create(&path)?;
        Ok((file, path))
    }

    /// ステージの実行が成功した後、キャッシュをコミットして登録します。
    pub fn commit_cache(&mut self, accum_stages: Vec<String>, stdout_path: PathBuf, duration: Duration) {
        let key = Self::calculate_key(&accum_stages);
        let cache = StageCache {
            stdout_path,
            duration,
        };
        self.caches.insert(key, cache);
        self.stages_history.insert(key, accum_stages);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn test_cache_lifecycle() -> io::Result<()> {
        let mut manager = CacheManager::new()?;
        let stages = vec!["cat input.txt".to_string(), "grep foo".to_string()];
        
        // 存在しないキャッシュ
        assert!(manager.get(&stages).is_none());
        
        // キャッシュファイル作成と書き込み
        let (mut file, path) = manager.create_cache_file(&stages)?;
        file.write_all(b"cached stdout data")?;
        
        // キャッシュの登録
        manager.commit_cache(stages.clone(), path.clone(), Duration::from_millis(150));
        
        // キャッシュヒットの確認
        let hit = manager.get(&stages);
        assert!(hit.is_some());
        let hit_cache = hit.unwrap();
        assert_eq!(hit_cache.stdout_path, path);
        assert_eq!(hit_cache.duration, Duration::from_millis(150));
        
        Ok(())
    }
}
