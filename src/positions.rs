use serde::{Deserialize, Serialize};
use std::{
    collections::hash_map::DefaultHasher,
    fs,
    hash::{Hash, Hasher},
    io::{Read, Seek, SeekFrom},
    path::Path,
};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ReadingPosition {
    pub path: String,
    pub identity: String,
    pub paragraph: usize,
    pub utf16_offset: usize,
    pub fraction: f32,
    pub context: String,
    pub context_lead_utf16: usize,
    pub updated_at: u64,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PositionStore {
    pub schema_version: u32,
    pub items: Vec<ReadingPosition>,
}

impl PositionStore {
    pub fn load() -> Self {
        fs::read_to_string(data_path())
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_else(|| Self {
                schema_version: 1,
                items: Vec::new(),
            })
    }

    pub fn find(&self, path: &Path, identity: &str) -> Option<&ReadingPosition> {
        let path = path.to_string_lossy();
        self.items
            .iter()
            .filter(|item| item.identity == identity || item.path == path)
            .max_by_key(|item| (item.identity == identity, item.updated_at))
    }

    pub fn record(&mut self, position: ReadingPosition) {
        self.items
            .retain(|item| item.identity != position.identity && item.path != position.path);
        self.items.push(position);
        self.items
            .sort_by_key(|item| std::cmp::Reverse(item.updated_at));
        self.items.truncate(200);
        self.save();
    }

    fn save(&self) {
        let Ok(text) = serde_json::to_string_pretty(self) else {
            return;
        };
        let destination = data_path();
        let temporary = destination.with_extension("json.tmp");
        if fs::write(&temporary, text).is_ok() {
            if destination.exists() {
                let _ = fs::copy(&destination, backup_path());
            }
            if fs::rename(&temporary, &destination).is_err() {
                let _ = fs::copy(&temporary, &destination);
                let _ = fs::remove_file(temporary);
            }
        }
    }
}

pub fn file_identity(path: &Path) -> String {
    let mut hasher = DefaultHasher::new();
    let Ok(mut file) = fs::File::open(path) else {
        path.to_string_lossy().hash(&mut hasher);
        return format!("{:016x}", hasher.finish());
    };
    let length = file.metadata().map(|value| value.len()).unwrap_or(0);
    length.hash(&mut hasher);
    let mut buffer = vec![0u8; 64 * 1024];
    if let Ok(read) = file.read(&mut buffer) {
        buffer[..read].hash(&mut hasher);
    }
    if length > buffer.len() as u64 {
        let _ = file.seek(SeekFrom::End(-(buffer.len() as i64)));
        if let Ok(read) = file.read(&mut buffer) {
            buffer[..read].hash(&mut hasher);
        }
    }
    format!("{:016x}", hasher.finish())
}

fn data_path() -> std::path::PathBuf {
    crate::storage::backend_file("reading-positions.json")
}
fn backup_path() -> std::path::PathBuf {
    crate::storage::backend_file("reading-positions.json.bak")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_prefers_matching_content_identity_after_a_move() {
        let mut store = PositionStore::default();
        store.items.push(ReadingPosition {
            path: "old/book.epub".into(),
            identity: "same".into(),
            paragraph: 8,
            updated_at: 2,
            ..Default::default()
        });
        assert_eq!(
            store
                .find(Path::new("new/book.epub"), "same")
                .map(|item| item.paragraph),
            Some(8)
        );
    }
}
