use serde::{Deserialize, Serialize};
use std::{
    collections::hash_map::DefaultHasher,
    fs,
    hash::{Hash, Hasher},
    path::Path,
};

#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    key: String,
    heights: Vec<f32>,
    updated: u64,
}

#[derive(Default, Serialize, Deserialize)]
struct CacheFile {
    entries: Vec<Entry>,
}

fn path() -> std::path::PathBuf {
    crate::storage::backend_dir().join("layout-cache.json")
}

pub fn key(book: &Path, signature: &str) -> String {
    let mut hasher = DefaultHasher::new();
    book.to_string_lossy().hash(&mut hasher);
    if let Ok(metadata) = fs::metadata(book) {
        metadata.len().hash(&mut hasher);
        metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|time| time.as_secs())
            .hash(&mut hasher);
    }
    signature.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

pub fn load(key: &str, count: usize) -> Option<Vec<f32>> {
    let cache: CacheFile = serde_json::from_str(&fs::read_to_string(path()).ok()?).ok()?;
    cache
        .entries
        .into_iter()
        .find(|entry| entry.key == key && entry.heights.len() == count)
        .map(|entry| entry.heights)
}

pub fn save(key: String, heights: Vec<f32>) {
    let destination = path();
    let mut cache: CacheFile = fs::read_to_string(&destination)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    cache.entries.retain(|entry| entry.key != key);
    cache.entries.push(Entry {
        key,
        heights,
        updated: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|value| value.as_secs())
            .unwrap_or(0),
    });
    cache
        .entries
        .sort_by_key(|entry| std::cmp::Reverse(entry.updated));
    cache.entries.truncate(12);
    if let Ok(text) = serde_json::to_string(&cache) {
        let temporary = destination.with_extension("json.tmp");
        if fs::write(&temporary, text).is_ok() {
            if fs::rename(&temporary, &destination).is_err() {
                let _ = fs::copy(&temporary, &destination);
                let _ = fs::remove_file(temporary);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_key_changes_with_layout_signature() {
        let book = Path::new("example.epub");
        assert_eq!(
            key(book, "font=16;width=600"),
            key(book, "font=16;width=600")
        );
        assert_ne!(
            key(book, "font=16;width=600"),
            key(book, "font=18;width=600")
        );
        assert_ne!(
            key(book, "font=16;width=600"),
            key(book, "font=16;width=700")
        );
    }
}
