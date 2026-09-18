use std::{fs, path::PathBuf};

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(std::path::Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn backend_dir() -> PathBuf {
    let path = exe_dir().join("backend");
    let _ = fs::create_dir_all(&path);
    path
}

pub fn backend_file(name: &str) -> PathBuf {
    let destination = backend_dir().join(name);
    let legacy = exe_dir().join(name);
    if !destination.exists() && legacy.exists() {
        if fs::rename(&legacy, &destination).is_err() {
            let _ = fs::copy(legacy, &destination);
        }
    }
    destination
}
