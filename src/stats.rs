use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, time::Instant};
use windows::Win32::System::SystemInformation::GetLocalTime;

#[derive(Serialize, Deserialize)]
pub struct ReadingSession {
    pub started_at: String,
    pub book: String,
    pub seconds: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct ReadingData {
    schema_version: u32,
    daily_by_book: BTreeMap<String, BTreeMap<String, u64>>,
    sessions: Vec<ReadingSession>,
}

impl Default for ReadingData {
    fn default() -> Self {
        Self {
            schema_version: 1,
            daily_by_book: BTreeMap::new(),
            sessions: Vec::new(),
        }
    }
}

pub struct ReadingStats {
    data: ReadingData,
    pub session_seconds: u64,
    dirty: bool,
    active_session: Option<usize>,
    last_tick: Option<Instant>,
}

impl ReadingStats {
    pub fn daily_by_book(&self) -> &BTreeMap<String, BTreeMap<String, u64>> {
        &self.data.daily_by_book
    }

    pub fn load() -> Self {
        let mut data: ReadingData = read_data(&data_path())
            .or_else(|| read_data(&backup_path()))
            .unwrap_or_default();
        if data.daily_by_book.is_empty() {
            if let Ok(text) = fs::read_to_string(legacy_path()) {
                for line in text.lines() {
                    if let Some((day, seconds)) = line.split_once(',')
                        && valid_day(day)
                        && let Ok(seconds) = seconds.parse::<u64>()
                    {
                        data.daily_by_book
                            .entry(day.to_owned())
                            .or_default()
                            .insert("旧版未分类统计".into(), seconds);
                    }
                }
            }
        }
        Self {
            data,
            session_seconds: 0,
            dirty: false,
            active_session: None,
            last_tick: None,
        }
    }

    pub fn add_second(&mut self, book: &str) {
        let day = today();
        *self
            .data
            .daily_by_book
            .entry(day)
            .or_default()
            .entry(book.to_owned())
            .or_default() += 1;
        let continues = self
            .last_tick
            .map(|tick| tick.elapsed().as_secs() <= 5)
            .unwrap_or(false)
            && self
                .active_session
                .and_then(|index| self.data.sessions.get(index))
                .map(|session| session.book == book)
                .unwrap_or(false);
        if !continues {
            self.data.sessions.push(ReadingSession {
                started_at: timestamp(),
                book: book.to_owned(),
                seconds: 0,
            });
            self.active_session = Some(self.data.sessions.len() - 1);
        }
        if let Some(index) = self.active_session {
            self.data.sessions[index].seconds += 1;
        }
        self.last_tick = Some(Instant::now());
        self.session_seconds += 1;
        self.dirty = true;
    }

    pub fn save(&mut self) {
        if !self.dirty {
            return;
        }
        if let Ok(text) = serde_json::to_string_pretty(&self.data) {
            let path = data_path();
            if path.exists() {
                let _ = fs::copy(&path, backup_path());
            }
            if fs::write(path, text).is_ok() {
                self.dirty = false;
            }
        }
    }

    pub fn summary(&self, current_book: Option<&str>) -> String {
        let day = today();
        let month = &day[..7];
        let year = &day[..4];
        let sum = |prefix: &str| {
            self.data
                .daily_by_book
                .iter()
                .filter(|(key, _)| key.starts_with(prefix))
                .flat_map(|(_, books)| books.values())
                .sum::<u64>()
        };
        let today_ordinal = date_ordinal(&day).unwrap_or(0);
        let weekday = unsafe { GetLocalTime() }.wDayOfWeek as i64;
        let monday = today_ordinal - (weekday + 6) % 7;
        let week_seconds = self
            .data
            .daily_by_book
            .iter()
            .filter_map(|(date, books)| {
                let ordinal = date_ordinal(date)?;
                (ordinal >= monday && ordinal <= today_ordinal).then(|| books.values().sum::<u64>())
            })
            .sum::<u64>();
        let book_seconds = current_book
            .map(|book| {
                self.data
                    .daily_by_book
                    .values()
                    .filter_map(|books| books.get(book))
                    .sum::<u64>()
            })
            .unwrap_or(0);
        format!(
            "本次专注阅读：{}\n今日阅读：{}\n本周阅读：{}\n本月阅读：{}\n本年阅读：{}\n当前书本：{}",
            format_duration(self.session_seconds),
            format_duration(sum(&day)),
            format_duration(week_seconds),
            format_duration(sum(month)),
            format_duration(sum(year)),
            format_duration(book_seconds),
        )
    }
}

fn format_duration(seconds: u64) -> String {
    let hours = seconds / 3600;
    let minutes = seconds % 3600 / 60;
    let seconds = seconds % 60;
    if hours > 0 {
        format!("{hours} 小时 {minutes} 分 {seconds} 秒")
    } else if minutes > 0 {
        format!("{minutes} 分 {seconds} 秒")
    } else {
        format!("{seconds} 秒")
    }
}

fn valid_day(value: &str) -> bool {
    value.len() == 10 && value.as_bytes()[4] == b'-' && value.as_bytes()[7] == b'-'
}

fn date_ordinal(value: &str) -> Option<i64> {
    if !valid_day(value) {
        return None;
    }
    let year = value[0..4].parse::<i64>().ok()?;
    let month = value[5..7].parse::<i64>().ok()?;
    let day = value[8..10].parse::<i64>().ok()?;
    let adjusted_year = year - i64::from(month <= 2);
    let era = adjusted_year.div_euclid(400);
    let year_of_era = adjusted_year - era * 400;
    let shifted_month = month + if month > 2 { -3 } else { 9 };
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    Some(era * 146097 + year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year)
}

fn today() -> String {
    let time = unsafe { GetLocalTime() };
    format!("{:04}-{:02}-{:02}", time.wYear, time.wMonth, time.wDay)
}

fn timestamp() -> String {
    let time = unsafe { GetLocalTime() };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        time.wYear, time.wMonth, time.wDay, time.wHour, time.wMinute, time.wSecond,
    )
}

fn data_path() -> std::path::PathBuf {
    crate::storage::backend_file("moread-reading.json")
}
fn backup_path() -> std::path::PathBuf {
    crate::storage::backend_file("moread-reading.json.bak")
}
fn legacy_path() -> std::path::PathBuf {
    crate::storage::backend_file("moread-stats.csv")
}

fn read_data(path: &std::path::Path) -> Option<ReadingData> {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
}
