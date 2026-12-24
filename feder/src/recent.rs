//! „Zuletzt geöffnet“ and the file search of the start page.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::kind::Kind;

const MAX: usize = 60;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Entry {
    pub path: PathBuf,
    /// Seconds since 1970.
    pub time: u64,
}

#[derive(Default)]
pub struct Recent {
    file: Option<PathBuf>,
    pub entries: Vec<Entry>,
}

pub fn config_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .map(|c| c.join("feder"))
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Writes beside the file first, so an interrupted write never leaves half of one.
pub fn write(file: &Path, value: &impl Serialize) {
    let write = || -> std::io::Result<()> {
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let new = file.with_extension("neu");
        std::fs::write(&new, serde_json::to_vec_pretty(value)?)?;
        std::fs::rename(new, file)
    };
    if let Err(e) = write() {
        log::warn!("{}: {e}", file.display());
    }
}

impl Recent {
    pub fn load(file: Option<PathBuf>) -> Self {
        let entries = file.as_deref().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Recent { file, entries }
    }

    pub fn add(&mut self, path: &Path) {
        self.entries.retain(|e| e.path != path);
        self.entries.insert(0, Entry { path: path.to_path_buf(), time: now() });
        self.entries.truncate(MAX);
        self.save();
    }

    pub fn remove(&mut self, path: &Path) {
        self.entries.retain(|e| e.path != path);
        self.save();
    }

    fn save(&self) {
        if let Some(f) = &self.file {
            write(f, &self.entries);
        }
    }
}

/// Every file Feder can open in the home folder, without hidden folders. Bounded, so a huge home
/// folder can't keep the search running.
pub fn find_files(home: &Path) -> Vec<PathBuf> {
    const DEPTH: usize = 7;
    const ENTRIES: usize = 200_000;
    let mut found = Vec::new();
    let mut seen = 0;
    let mut dirs = vec![(home.to_path_buf(), 0)];
    while let Some((dir, depth)) = dirs.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            seen += 1;
            if seen > ENTRIES {
                return found;
            }
            let name = e.file_name();
            if name.to_string_lossy().starts_with('.') {
                continue;
            }
            // Not following links, so a link to a parent folder is no endless loop.
            let Ok(t) = e.file_type() else { continue };
            if t.is_dir() {
                if depth < DEPTH {
                    dirs.push((e.path(), depth + 1));
                }
            } else if Kind::of(&e.path()).is_some() && !name.to_string_lossy().starts_with("~$") {
                found.push(e.path());
            }
        }
    }
    found
}

/// „Heute, 07:20“, „Gestern, 20:30“ or „21.12.2026“. `offset`: seconds east of UTC.
pub fn when(time: u64, now: u64, offset: i64) -> String {
    let local = |t: u64| i64::try_from(t).unwrap_or(0) + offset;
    let (t, n) = (local(time), local(now));
    let (day, today) = (t.div_euclid(86_400), n.div_euclid(86_400));
    let minutes = t.rem_euclid(86_400) / 60;
    let clock = format!("{:02}:{:02}", minutes / 60, minutes % 60);
    if day == today {
        return format!("Heute, {clock}");
    }
    if day == today - 1 {
        return format!("Gestern, {clock}");
    }
    // Days since 1970 to a date (Howard Hinnant's civil_from_days).
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{d}.{m}.{y}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_read_as_days() {
        // 24.12.2026, 09:29 UTC.
        let now = 1_798_104_540;
        assert_eq!(when(now, now, 3600), "Heute, 10:29");
        assert_eq!(when(now - 86_400, now, 3600), "Gestern, 10:29");
        assert_eq!(when(now - 3 * 86_400, now, 3600), "21.12.2026");
        assert_eq!(when(951_782_400, now, 0), "29.2.2000");
    }

    #[test]
    fn recent_files_are_kept_newest_first_and_once() {
        let dir = std::env::temp_dir().join(format!("feder-zuletzt-{}", std::process::id()));
        let file = dir.join("zuletzt.json");
        let mut r = Recent::load(Some(file.clone()));
        for p in ["/a.docx", "/b.xlsx", "/a.docx"] {
            r.add(Path::new(p));
        }
        let read = Recent::load(Some(file));
        assert_eq!(read.entries.iter().map(|e| e.path.to_str().unwrap()).collect::<Vec<_>>(), ["/a.docx", "/b.xlsx"]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
