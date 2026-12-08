//! Small rotating diagnostic log. Never receives credentials: callers pass
//! only endpoints, state transitions and error descriptions.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::Mutex;

use crate::util::{format_stamp, local_now};

const MAX_BYTES: u64 = 256 * 1024;

pub struct Logger {
    path: PathBuf,
    file: Mutex<Option<File>>,
}

impl Logger {
    pub fn new(path: PathBuf) -> Self {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        Self {
            path,
            file: Mutex::new(None),
        }
    }

    pub fn path(&self) -> &PathBuf {
        &self.path
    }

    fn open(&self) -> Option<File> {
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .ok()
    }

    pub fn write(&self, level: &str, message: &str) {
        let stamp = format_stamp(local_now());
        let line = format!(
            "{stamp} [{level}] {}\r\n",
            message.replace(['\r', '\n'], " ")
        );
        let mut guard = match self.file.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        let mut rotated = false;
        if let Ok(meta) = fs::metadata(&self.path) {
            if meta.len() + line.len() as u64 > MAX_BYTES {
                rotated = true;
            }
        }
        if rotated {
            *guard = None;
            let old = self.path.with_extension("log.old");
            let _ = fs::remove_file(&old);
            let _ = fs::rename(&self.path, &old);
        }
        if guard.is_none() {
            *guard = self.open();
        }
        if let Some(file) = guard.as_mut() {
            let _ = file.write_all(line.as_bytes());
            let _ = file.flush();
        }
    }

    pub fn info(&self, message: &str) {
        self.write("INFO", message);
    }

    pub fn warn(&self, message: &str) {
        self.write("WARN", message);
    }

    pub fn error(&self, message: &str) {
        self.write("ERROR", message);
    }

    pub fn clear(&self) {
        let mut guard = match self.file.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        *guard = None;
        let _ = fs::write(&self.path, b"");
        *guard = self.open();
    }

    /// Reads up to "max_bytes" from the end of the log.
    pub fn tail(&self, max_bytes: u64) -> String {
        let mut file = match File::open(&self.path) {
            Ok(file) => file,
            Err(_) => return String::new(),
        };
        let len = file.metadata().map(|m| m.len()).unwrap_or(0);
        let start = len.saturating_sub(max_bytes);
        if file.seek(SeekFrom::Start(start)).is_err() {
            return String::new();
        }
        let mut bytes = Vec::new();
        if file.read_to_end(&mut bytes).is_err() {
            return String::new();
        }
        let mut text = String::from_utf8_lossy(&bytes).into_owned();
        if start > 0 {
            if let Some(pos) = text.find('\n') {
                text = text[pos + 1..].to_string();
            }
        }
        text
    }
}
