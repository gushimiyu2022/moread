use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Annotation {
    pub book: String,
    pub book_title: String,
    pub created_at_epoch: u64,
    pub paragraph: usize,
    pub start: usize,
    pub end: usize,
    pub text: String,
    pub note: String,
    pub chapter: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Bookmark {
    pub book: String,
    pub book_title: String,
    pub created_at_epoch: u64,
    pub paragraph: usize,
    pub offset: usize,
    pub label: String,
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct NotesStore {
    pub schema_version: u32,
    pub annotations: Vec<Annotation>,
    pub bookmarks: Vec<Bookmark>,
}

impl Default for NotesStore {
    fn default() -> Self {
        Self { schema_version: 1, annotations: Vec::new(), bookmarks: Vec::new() }
    }
}

impl NotesStore {
    pub fn load() -> Self {
        read_store(&data_path()).or_else(|| read_store(&backup_path()))
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let path = data_path();
            if path.exists() { let _ = fs::copy(&path, backup_path()); }
            let _ = fs::write(path, text);
        }
    }
}

fn read_store(path: &std::path::Path) -> Option<NotesStore> {
    fs::read_to_string(path).ok().and_then(|text| serde_json::from_str(&text).ok())
}

fn data_path() -> PathBuf {
    crate::storage::backend_file("moread-library.json")
}

fn backup_path() -> PathBuf { crate::storage::backend_file("moread-library.json.bak") }
