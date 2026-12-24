use std::path::PathBuf;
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
