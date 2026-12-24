//! Feder: one user name for Feder Text, Feder Tabelle and Feder Folie. It is kept in a small
//! file every app reads (`Feder/benutzername.txt` in the user's settings folder); when it is
//! missing, the desktop app asks for it once on first start.

use std::path::PathBuf;
use std::sync::Mutex;

/// Longest name kept, in characters.
const MAX_CHARS: usize = 256;

struct Prompt {
    open: bool,
    text: String,
}

static PROMPT: Mutex<Prompt> = Mutex::new(Prompt { open: false, text: String::new() });

/// The shared file, or `None` where there is no settings folder (web).
fn path() -> Option<PathBuf> {
    if cfg!(target_arch = "wasm32") {
        return None;
    }
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library").join("Application Support"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .filter(|d| !d.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    }?;
    Some(base.join(if cfg!(any(windows, target_os = "macos")) { "Feder" } else { "feder" }).join("benutzername.txt"))
}

fn clean(name: &str) -> Option<String> {
    let name: String = name.chars().filter(|c| !c.is_control()).take(MAX_CHARS).collect();
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// The shared name, if one was saved.
pub fn load() -> Option<String> {
    clean(&std::fs::read_to_string(path()?).ok()?)
}

/// Saves `name` as the shared name (ignored when blank or when it can't be written).
pub fn store(name: &str) {
    let (Some(path), Some(name)) = (path(), clean(name)) else { return };
    if load().as_deref() == Some(name.as_str()) {
        return;
    }
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(path, name);
}

/// At desktop start: the shared name, or `None` after arranging to ask for it.
pub fn start() -> Option<String> {
    let name = load();
    if name.is_none()
        && path().is_some()
        && let Ok(mut p) = PROMPT.lock()
    {
        // In the shared Feder app every document is a process of its own: one question is enough.
        p.open = feder_embed::first_time("name");
    }
    name
}

/// Shows the first-start question while it is open; returns the name once it is confirmed.
pub fn prompt(ctx: &egui::Context) -> Option<String> {
    let Ok(mut p) = PROMPT.lock() else { return None };
    if !p.open {
        return None;
    }
    let mut done: Option<Option<String>> = None;
    egui::Modal::new(egui::Id::unique("feder-benutzername")).show(ctx, |ui| {
        ui.set_width(380.0);
        ui.label(egui::RichText::new("Willkommen bei Feder").strong().size(18.0));
        ui.add_space(6.0);
        ui.label("Wie heißt du? Der Name steht bei Kommentaren und Änderungen und gilt für alle Feder-Apps.");
        ui.add_space(8.0);
        let edit = ui.add(egui::TextEdit::singleline(&mut p.text).hint_text("Dein Name").desired_width(f32::INFINITY));
        if !edit.has_focus() && !edit.lost_focus() {
            edit.request_focus();
        }
        ui.add_space(10.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.add_enabled(clean(&p.text).is_some(), egui::Button::new("OK").min_size(egui::vec2(80.0, 0.0))).clicked()
                || (enter && clean(&p.text).is_some())
            {
                done = Some(clean(&p.text));
            }
            if ui.button("Später").clicked() {
                done = Some(None);
            }
        });
    });
    let name = done?;
    p.open = false;
    if let Some(n) = &name {
        store(n);
    }
    name
}
