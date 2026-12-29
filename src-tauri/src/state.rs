use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, RwLock};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub struct AppState {
    default_data_dir: PathBuf,
    data_dir: RwLock<PathBuf>,
    last_save_dir: Mutex<Option<PathBuf>>,
    api_base_url: RwLock<String>,
    current_zoom: Mutex<f64>,
}

impl AppState {
    pub fn new(default_data_dir: PathBuf) -> Self {
        Self {
            data_dir: RwLock::new(default_data_dir.clone()),
            last_save_dir: Mutex::new(None),
            default_data_dir,
            api_base_url: RwLock::new(String::new()),
            current_zoom: Mutex::new(1.0),
        }
    }

    pub fn default_data_dir(&self) -> &PathBuf {
        &self.default_data_dir
    }

    pub fn get_data_dir(&self) -> PathBuf {
        self.data_dir
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|_| self.default_data_dir.clone())
    }

    pub fn set_data_dir(&self, dir: PathBuf) {
        if let Ok(mut guard) = self.data_dir.write() {
            *guard = dir;
        }
    }

    pub fn reset_data_dir(&self) -> PathBuf {
        let def = self.default_data_dir.clone();
        self.set_data_dir(def.clone());
        def
    }

    pub fn get_api_base_url(&self) -> String {
        self.api_base_url
            .read()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn set_api_base_url(&self, url: String) {
        if let Ok(mut guard) = self.api_base_url.write() {
            *guard = url;
        }
    }

    pub fn get_zoom(&self) -> f64 {
        self.current_zoom.lock().map(|g| *g).unwrap_or(1.0)
    }

    pub fn set_zoom(&self, factor: f64) -> f64 {
        let clamped = (factor.clamp(0.5, 2.5) * 100.0).round() / 100.0;
        if let Ok(mut guard) = self.current_zoom.lock() {
            *guard = clamped;
        }
        clamped
    }

    pub fn adjust_zoom(&self, delta: f64) -> f64 {
        let next = self.get_zoom() + delta;
        self.set_zoom(next)
    }

    pub fn get_last_save_dir(&self) -> Option<PathBuf> {
        self.last_save_dir
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .or_else(|| Some(self.get_data_dir()))
    }

    pub fn set_last_save_dir(&self, dir: PathBuf) {
        if let Ok(mut guard) = self.last_save_dir.lock() {
            *guard = Some(dir);
        }
    }
}

/// Atomic file write (temp file in same folder -> rename) to prevent corruption on crash.
pub fn write_file_atomic_sync(target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    static TMP_SEQ: AtomicU64 = AtomicU64::new(0);
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("data");
    let tmp_path = target.with_file_name(format!(".{file_name}.tmp.{}.{}", std::process::id(), seq));
    fs::write(&tmp_path, bytes)?;
    if let Err(e) = fs::rename(&tmp_path, target) {
        let _ = fs::remove_file(target);
        if let Err(e2) = fs::rename(&tmp_path, target) {
            let _ = fs::remove_file(&tmp_path);
            return Err(if e2.kind() != std::io::ErrorKind::Other {
                e2
            } else {
                e
            });
        }
    }
    Ok(())
}

pub async fn write_file_atomic_async(target: &Path, bytes: Vec<u8>) -> std::io::Result<()> {
    let target = target.to_path_buf();
    tokio::task::spawn_blocking(move || write_file_atomic_sync(&target, &bytes))
        .await
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?
}
