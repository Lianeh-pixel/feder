//! Feder: crash recovery. While a workbook has unsaved changes a copy of it is written to the
//! recovery folder every minute; a clean exit empties the folder. When the app starts and finds
//! copies there, the last session ended unexpectedly, so they are opened again.

use super::{SheetApp, json};

/// How often unsaved workbooks are copied to the recovery folder.
const RECOVERY_EVERY_MS: f64 = 60_000.0;
/// At most this many workbooks are kept (and reopened), so a damaged folder can't flood the app.
const RECOVERY_MAX: usize = 20;

impl SheetApp {
    /// Copies every workbook with unsaved changes to the recovery folder, once a minute.
    pub(super) fn recovery_tick(&mut self) {
        let Some(dir) = self.recovery_dir.clone() else { return };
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
        if let Some(dir) = &self.recovery_dir {
            clear_dir(dir);
        }
    }

    /// At start-up: reopens the copies the last session left behind, then empties the folder.
    pub fn recover_from_disk(&mut self) {
        let Some(dir) = self.recovery_dir.clone() else { return };
        let mut found = 0;
        for i in 0..RECOVERY_MAX {
            let Ok(bytes) = std::fs::read(dir.join(format!("{i}.xlsx"))) else { continue };
            let name = std::fs::read_to_string(dir.join(format!("{i}.name"))).unwrap_or_else(|_| "Wiederhergestellt.xlsx".into());
            let name = format!("{} (wiederhergestellt).xlsx", name.trim_end_matches(".xlsx"));
            let b64 = gridcraft_engine::io::base64_encode(&bytes);
            if let Ok(r) = self.run("file.open", json!({"name": name, "base64": b64})) {
                self.after_open(None, &r);
                found += 1;
            }
        }
        clear_dir(&dir);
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

/// Removes the recovery copies (only the files this module writes).
fn clear_dir(dir: &std::path::Path) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "xlsx" || x == "name") {
            let _ = std::fs::remove_file(p);
        }
    }
}
