use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AnnotationSpan {
    pub paragraph: usize,
    pub start: usize,
    pub end: usize,
}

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
    /// 跨段落批注时，除主区间（paragraph/start/end）外的其余段落区间。
    /// 旧数据没有该字段时为空，退化为单段落批注。
    pub spans: Vec<AnnotationSpan>,
}

impl Annotation {
    /// 批注覆盖的所有段落区间：主区间 + 额外跨段区间。
    pub fn spans(&self) -> impl Iterator<Item = (usize, usize, usize)> + '_ {
        std::iter::once((self.paragraph, self.start, self.end)).chain(
            self.spans
                .iter()
                .map(|span| (span.paragraph, span.start, span.end)),
        )
    }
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
        Self {
            schema_version: 1,
            annotations: Vec::new(),
            bookmarks: Vec::new(),
        }
    }
}

impl NotesStore {
    pub fn load() -> Self {
        read_store(&data_path())
            .or_else(|| read_store(&backup_path()))
            .unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let path = data_path();
            let temporary = path.with_extension("json.tmp");
            if fs::write(&temporary, text).is_ok() {
                if path.exists() {
                    let _ = fs::copy(&path, backup_path());
                }
                if fs::rename(&temporary, &path).is_err() {
                    let _ = fs::copy(&temporary, &path);
                    let _ = fs::remove_file(temporary);
                }
            }
        }
    }
}

fn read_store(path: &std::path::Path) -> Option<NotesStore> {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
}

fn data_path() -> PathBuf {
    crate::storage::backend_file("moread-library.json")
}

fn backup_path() -> PathBuf {
    crate::storage::backend_file("moread-library.json.bak")
}
