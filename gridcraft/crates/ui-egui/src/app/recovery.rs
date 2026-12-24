//! Feder: crash recovery. While a workbook has unsaved changes a copy of it is written to the
//! recovery folder every minute; a clean exit removes it. When the app starts and finds copies
//! there, an earlier session ended unexpectedly, so they are opened again.
//!
//! Several instances can run at once (on Linux every open workbook is one), so each writes to a
//! numbered folder of its own and holds the lock on `sperre` in it. Copies in a folder whose lock
//! is free belong to nobody any more.

use std::fs::File;
use std::path::{Path, PathBuf};

use super::{SheetApp, json};

/// How often unsaved workbooks are copied to the recovery folder.
const RECOVERY_EVERY_MS: f64 = 60_000.0;
/// At most this many workbooks are kept (and reopened), so a damaged folder can't flood the app.
const RECOVERY_MAX: usize = 20;

impl SheetApp {
    /// Copies every workbook with unsaved changes to the recovery folder, once a minute.
    pub(super) fn recovery_tick(&mut self) {
        let Some(dir) = self.recovery_slot.as_ref().map(|s| s.dir.clone()) else { return };
        let now = crate::monotonic_ms();
        if now - self.last_recovery < RECOVERY_EVERY_MS {
            return;
        }
        self.last_recovery = now;
        clear_dir(&dir);
        let dirty: Vec<_> = self.session.documents().iter().filter(|d| d.is_dirty()).take(RECOVERY_MAX).collect();
        if dirty.is_empty() {
            return;
        }
        if std::fs::create_dir_all(&dir).is_err() {
            return;
        }
        for (i, d) in dirty.iter().enumerate() {
            let title = d.display_title();
            let name = format!("{}.xlsx", std::path::Path::new(&title).file_stem().and_then(|x| x.to_str()).unwrap_or("Mappe"));
            if let Ok(bytes) = gridcraft_engine::io::save_bytes(&d.wb, &name) {
                let _ = std::fs::write(dir.join(format!("{i}.xlsx")), bytes);
                let _ = std::fs::write(dir.join(format!("{i}.name")), name);
            }
        }
    }

    /// A clean exit: nothing needs recovering.
    pub fn clear_recovery(&mut self) {
        if let Some(slot) = &self.recovery_slot {
            clear_dir(&slot.dir);
        }
    }

    /// At start-up: takes a folder of its own and reopens the copies an ended session left.
    pub fn recover_from_disk(&mut self) {
        let Some(base) = self.recovery_dir.clone() else { return };
        let (own, mut lost) = take_slots(&base);
        // Inside the shared Feder app every workbook is an entry of its own.
        let one = feder_embed::startup() == Some(feder_embed::Startup::Recover);
        if one && lost.is_empty() {
            feder_embed::nothing_to_recover();
        }
        self.recovery_slot = own;
        if lost.is_empty() || feder_embed::recover_in_feder() {
            return;
        }
        if one && lost.len() > 1 {
            // Unlocked again for the next one.
            lost.truncate(1);
            feder_embed::recover_next();
        }
        let mut found = 0;
        for slot in &lost {
            for i in 0..RECOVERY_MAX {
                let Ok(bytes) = std::fs::read(slot.dir.join(format!("{i}.xlsx"))) else { continue };
                let name = std::fs::read_to_string(slot.dir.join(format!("{i}.name"))).unwrap_or_else(|_| "Mappe.xlsx".into());
                let name = name.trim_end_matches(".xlsx").trim_end_matches(" (wiederhergestellt)");
                let b64 = gridcraft_engine::io::base64_encode(&bytes);
                if let Ok(r) = self.run("file.open", json!({"name": format!("{name} (wiederhergestellt).xlsx"), "base64": b64})) {
                    self.after_open(None, &r);
                    // Unsaved until the person saves it, so closing it asks.
                    if let Some(d) = self.session.active_mut() {
                        d.saved = std::sync::Arc::new((*d.saved).clone());
                    }
                    found += 1;
                }
            }
            clear_dir(&slot.dir);
        }
        if found > 0 {
            let text = if found == 1 {
                "Feder Tabelle wurde unerwartet beendet. Eine Arbeitsmappe mit ungespeicherten Änderungen wurde wiederhergestellt. Bitte speichern Sie sie.".to_string()
            } else {
                format!(
                    "Feder Tabelle wurde unerwartet beendet. {found} Arbeitsmappen mit ungespeicherten Änderungen wurden wiederhergestellt. Bitte speichern Sie sie."
                )
            };
            self.message = Some(("Wiederherstellung".into(), text));
        }
        self.after_engine();
    }
}

/// One instance's folder, locked while this is held.
pub struct Slot {
    dir: PathBuf,
    _lock: File,
}

fn lock(dir: &Path) -> Option<Slot> {
    let file = File::options().create(true).append(true).open(dir.join("sperre")).ok()?;
    file.try_lock().ok()?;
    Some(Slot { dir: dir.to_path_buf(), _lock: file })
}

fn has_copies(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|d| d.flatten().any(|e| e.path().extension().is_some_and(|x| x == "xlsx")))
}

/// An empty folder for this instance, and the free ones with copies in them. `base` itself held
/// the copies before there were numbered folders.
fn take_slots(base: &Path) -> (Option<Slot>, Vec<Slot>) {
    let (mut own, mut lost) = (None, Vec::new());
    if has_copies(base) {
        lost.extend(lock(base));
    }
    for n in 0..200 {
        let dir = base.join(n.to_string());
        if !dir.is_dir() && (own.is_some() || std::fs::create_dir_all(&dir).is_err()) {
            break;
        }
        let Some(slot) = lock(&dir) else { continue };
        if has_copies(&dir) {
            lost.push(slot);
        } else if own.is_none() {
            own = Some(slot);
        }
    }
    (own, lost)
}

/// Removes the recovery copies (only the files this module writes).
fn clear_dir(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "xlsx" || x == "name") {
            let _ = std::fs::remove_file(p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_are_lost_only_once_their_instance_is_gone() {
        let base = std::env::temp_dir().join(format!("feder-tabelle-wiederherstellung-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (first, lost) = take_slots(&base);
        let first = first.unwrap();
        assert!(lost.is_empty());
        std::fs::write(first.dir.join("0.xlsx"), b"x").unwrap();
        // While the first runs, a second gets its own folder and leaves the copy alone.
        let (second, lost) = take_slots(&base);
        let second = second.unwrap();
        assert!(lost.is_empty() && second.dir != first.dir);
        let left = first.dir.clone();
        drop((first, second));
        let (own, lost) = take_slots(&base);
        assert_eq!(lost.iter().map(|s| s.dir.clone()).collect::<Vec<_>>(), [left.clone()]);
        assert!(own.is_some_and(|o| o.dir != left));
        let _ = std::fs::remove_dir_all(&base);
    }
}
