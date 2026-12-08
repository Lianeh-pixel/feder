use super::files::task;
use super::{Backstage, Icon, Outcome, Page, RichText, Sense, SlideApp, Tokens, Ui, Value, dim, heading, json, theme, vec2};

/// Save As and Change File Type: (id for [`SlideApp::export_as`], label, detail).
pub const SAVE_TYPES: [(&str, &str, &str); 9] = [
    ("pptx", "PowerPoint Presentation (*.pptx)", "Opens in PowerPoint and other presentation apps"),
    ("deckcraft", "Feder Folie Presentation (*.deckcraft)", "Feder Folie's own format: everything is kept"),
    ("pdf", "PDF (*.pdf)", "A fixed copy that keeps its layout on any device"),
    ("outline", "Outline (*.txt)", "The slide titles and bullet text as plain text"),
    ("rtf", "Outline/RTF (*.rtf)", "The slide titles and bullet text for word processors"),
    ("png", "PNG Picture (*.png)", "The current slide as a picture"),
    ("jpeg", "JPEG Picture (*.jpg)", "The current slide as a compressed picture"),
    ("pngAll", "PNG Pictures, all slides (*.png)", "Every slide as its own picture"),
    ("jpegAll", "JPEG Pictures, all slides (*.jpg)", "Every slide as its own compressed picture"),
];

/// Info page properties: (`file.properties` key, label, hint).
pub(super) const PROPERTIES: [(&str, &str, &str); 7] = [
    ("title", "Title", "Add a title"),
    ("subject", "Subject", "Specify the subject"),
    ("keywords", "Tags", "Add a tag"),
    ("category", "Categories", "Add a category"),
    ("company", "Company", "Specify the company"),
    ("comments", "Comments", "Add comments"),
    ("author", "Author", "Add an author"),
];

/// Info: the presentation's name and location, Inspect and Manage on the left, its properties
/// (editable, through `file.properties`) on the right.
pub(super) fn info(app: &mut SlideApp, ui: &mut Ui, bs: &mut Backstage) {
    let t = Tokens::of(ui);
    let Ok(v) = app.session.execute("file.info", &json!({})) else {
        dim(ui, "Keine Präsentation geöffnet.");
        return;
    };
    let path = v.get("path").and_then(Value::as_str).map(str::to_string);
    let title = v.get("title").and_then(Value::as_str).unwrap_or("").to_string();
    let dirty = v.get("dirty").and_then(Value::as_bool).unwrap_or(false);
    ui.label(RichText::new(&title).font(theme::font(24.0)).color(t.accent));
    match &path {
        Some(p) => dim(ui, p),
        None => dim(ui, "Not saved yet"),
    }
    if let Some(p) = &path {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.button("Pfad kopieren").clicked() {
                ui.ctx().copy_text(p.clone());
                app.set_status("Pfad kopiert");
            }
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(dir) = std::path::Path::new(p).parent().and_then(std::path::Path::to_str)
                && ui.button("Dateispeicherort öffnen").clicked()
            {
                app.open_url(&format!("file:///{}", dir.replace('\\', "/").trim_start_matches('/')));
            }
        });
    }
    ui.add_space(20.0);
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(440.0);
            if task(
                ui,
                Icon::Accessibility,
                "Auf Probleme überprüfen",
                "Präsentation prüfen",
                "Vor dem Weitergeben die Präsentation auf Inhalte prüfen, die Menschen mit Behinderungen schwer lesen können.",
                true,
            ) {
                let _ = app.run("app.dialog", json!({"id": "accessibility"}));
            }
            let (detail, can_revert) = match (dirty, path.is_some()) {
                (false, _) => ("Es gibt keine ungespeicherten Änderungen.", false),
                (true, true) => ("Diese Präsentation hat ungespeicherte Änderungen. Zurücksetzen kehrt zur gespeicherten Datei zurück.", true),
                (true, false) => ("Diese Präsentation wurde noch nie gespeichert.", false),
            };
            if task(ui, Icon::ResetSlide, "Zurücksetzen", "Präsentation verwalten", detail, can_revert) {
                let _ = app.run("file.revert", json!({}));
            }
        });
        ui.add_space(30.0);
        ui.vertical(|ui| {
            heading(ui, "Eigenschaften");
            let props = v.get("properties").cloned().unwrap_or_default();
            let size = v.get("bytes").and_then(Value::as_u64).map(format_bytes);
            egui::Grid::new("backstage_props").num_columns(2).spacing(vec2(18.0, 7.0)).show(ui, |ui| {
                let row = |ui: &mut Ui, k: &str, val: String| {
                    ui.label(RichText::new(k).color(t.text_dim));
                    ui.label(val);
                    ui.end_row();
                };
                if let Some(s) = size {
                    row(ui, "Größe", s);
                }
                row(ui, "Folien", v.get("slides").and_then(Value::as_u64).unwrap_or(0).to_string());
                row(ui, "Ausgeblendete Folien", v.get("hiddenSlides").and_then(Value::as_u64).unwrap_or(0).to_string());
                for (i, (key, label, hint)) in PROPERTIES.iter().enumerate() {
                    let saved = props.get(*key).and_then(Value::as_str).unwrap_or("").to_string();
                    let Some(draft) = bs.props.get_mut(i) else { continue };
                    let l = ui.label(RichText::new(*label).color(t.text_dim));
                    let id = ui.make_persistent_id(("backstage_prop", *key));
                    let resp = ui.add(egui::TextEdit::singleline(draft).id(id).hint_text(*hint).desired_width(300.0)).labelled_by(l.id);
                    if resp.lost_focus() && *draft != saved {
                        // Commit first: a click on another field takes the focus before this one is drawn.
                        let mut p = serde_json::Map::new();
                        p.insert((*key).to_string(), json!(draft.clone()));
                        let _ = app.run("file.properties", Value::Object(p));
                    } else if !resp.has_focus() && *draft != saved {
                        // Show the presentation's value unless the field is being edited (undo...).
                        draft.clone_from(&saved);
                        ui.ctx().request_repaint();
                    }
                    ui.end_row();
                }
                row(ui, "Ort", path.clone().unwrap_or_else(|| "Not saved yet".into()));
            });
        });
    });
}

/// Commits what the Info page's property fields hold and the presentation does not: a side-menu
/// action such as Save runs before the field that is being left is drawn again (#422).
pub(super) fn commit_props(app: &mut SlideApp, bs: &Backstage) {
    if bs.page != Page::Info {
        return;
    }
    let Ok(v) = app.session.execute("file.info", &json!({})) else { return };
    let mut p = serde_json::Map::new();
    for ((key, _, _), draft) in PROPERTIES.iter().zip(&bs.props) {
        if v["properties"].get(*key).and_then(Value::as_str).unwrap_or("") != *draft {
            p.insert((*key).to_string(), json!(draft));
        }
    }
    if !p.is_empty() {
        let _ = app.run("file.properties", Value::Object(p));
    }
}

/// `1234567` → `1.2 MB`.
pub fn format_bytes(b: u64) -> String {
    match b {
        0..1024 => format!("{b} bytes"),
        1024..1_048_576 => format!("{:.1} KB", b as f64 / 1024.0),
        _ => format!("{:.1} MB", b as f64 / 1_048_576.0),
    }
}

/// Save As: the file type, then the system Save dialog (desktop) or a download (web). A
/// presentation saved as .pptx or .deckcraft takes the new file; the other types are copies.
pub(super) fn save_as(app: &mut SlideApp, ui: &mut Ui, bs: &mut Backstage, out: &mut Outcome) {
    // Feder: where the presentation is now, then large tiles: choose a place and name, or save a
    // copy in another format.
    let t = Tokens::of(ui);
    let path = app.session.active().and_then(|d| d.path.clone());
    let line = match path {
        Some(p) => format!("Gespeichert unter: {p}"),
        None => "Diese Präsentation wurde noch nicht gespeichert.".to_string(),
    };
    ui.label(RichText::new(line).font(theme::font(13.0)).color(t.text_dim));
    ui.add_space(16.0);
    // A page that keeps the files (`host_save`) saves; plain web downloads.
    let web = app.services.pick_save.is_none() && app.services.host_save.is_none();
    let mut run = |app: &mut SlideApp, fmt: &'static str| -> bool {
        bs.file_type = fmt;
        if matches!(fmt, "pptx" | "deckcraft") {
            // A save bumps the revision, also one under the same name that leaves the path
            // and the dirty flag as they were; a cancelled dialog or a failed save doesn't.
            let snapshot = |app: &SlideApp| app.session.active().map(|d| (d.path.clone(), d.is_dirty(), d.revision));
            let before = snapshot(app);
            app.save_as_dialog(fmt);
            web || snapshot(app) != before
        } else if fmt == "handouts" {
            app.export_as("pdf", json!({"layout": "handouts", "perPage": 3}))
        } else {
            app.export_as(fmt, json!({}))
        }
    };
    save_section(ui, "Speicherort wählen");
    let mut done = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
        if app.session.active().is_some_and(|d| d.path.is_some())
            && save_tile(ui, Icon::Save, egui::Color32::from_rgb(0x2F, 0x6F, 0xD0), "Speichern", "Änderungen in die geöffnete Datei").clicked()
        {
            app.save();
            done |= app.session.active().is_some_and(|d| !d.is_dirty());
        }
        let (title, note) = if web { ("Herunterladen", "Als .pptx-Datei") } else { ("Speichern unter…", "Ordner und Dateinamen wählen") };
        if save_tile(ui, Icon::OpenFolder, egui::Color32::from_rgb(0xE0, 0x9A, 0x1E), title, note).clicked() {
            done |= run(app, "pptx");
        }
        if save_tile(ui, Icon::Slide, egui::Color32::from_rgb(0x8A, 0x5C, 0xD8), "Feder-Folie-Format", "Eigenes Format, alles bleibt erhalten")
            .clicked()
        {
            done |= run(app, "deckcraft");
        }
    });
    ui.add_space(20.0);
    save_section(ui, "Kopie in einem anderen Format speichern");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(12.0, 12.0);
        for (fmt, icon, rgb, title, note) in [
            ("pdf", Icon::Export, (0xD6, 0x45, 0x45), "PDF", "Zum Weitergeben und Drucken"),
            ("pngAll", Icon::Picture, (0x2E, 0x9A, 0x5A), "Bilder", "Jede Folie als PNG-Bild"),
            ("png", Icon::Picture, (0x2F, 0x6F, 0xD0), "Aktuelle Folie", "Als PNG-Bild"),
            ("rtf", Icon::TextBox, (0x17, 0x79, 0x7E), "Gliederung", "Titel und Text als .rtf"),
            ("handouts", Icon::Notes, (0xE0, 0x9A, 0x1E), "Handzettel", "Drei Folien pro PDF-Seite, mit Notizlinien"),
        ] {
            if save_tile(ui, icon, egui::Color32::from_rgb(rgb.0, rgb.1, rgb.2), title, note).clicked() {
                done |= run(app, fmt);
            }
        }
    });
    if done {
        out.close = true;
    }
}

/// A section title on the Save As page.
fn save_section(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).font(theme::bold(15.0)).color(Tokens::of(ui).text));
    ui.add_space(8.0);
}

/// A large Save As tile: a coloured icon, a title and a short note, as the ribbon's big buttons.
fn save_tile(ui: &mut Ui, icon: Icon, color: egui::Color32, title: &str, note: &str) -> egui::Response {
    let t = Tokens::of(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(196.0, 116.0), Sense::click());
    let hot = resp.hovered();
    let band = theme::BAND_BOTTOM;
    ui.painter().rect(
        r,
        8.0,
        // Feder: the same filled tiles as Feder Text and Feder Tabelle.
        if hot { band.gamma_multiply(0.10) } else { egui::Color32::from_rgb(0xF0, 0xF4, 0xF4) },
        egui::Stroke::new(1.0, if hot { band } else { egui::Color32::from_rgb(0xD5, 0xDF, 0xDF) }),
        egui::StrokeKind::Inside,
    );
    crate::icons::paint(ui.painter(), egui::Rect::from_center_size(egui::pos2(r.center().x, r.min.y + 32.0), vec2(30.0, 30.0)), icon, color, false);
    ui.painter().text(egui::pos2(r.center().x, r.min.y + 66.0), egui::Align2::CENTER_CENTER, title, theme::bold(13.5), t.text);
    let mut job = egui::text::LayoutJob::simple(note.to_string(), theme::font(11.0), t.text_dim, r.width() - 20.0);
    job.halign = egui::Align::Center;
    let g = ui.painter().layout_job(job);
    ui.painter().galley(egui::pos2(r.center().x, r.min.y + 80.0), g, t.text_dim);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Product information, project links, credits and appearance preferences.
pub(super) fn about(_app: &mut SlideApp, ui: &mut Ui) {
    let t = Tokens::of(ui);
    // Side by side needs 480 + 40 + 340 points; stack the columns when the page is narrower.
    let layout = if ui.available_width() >= 860.0 { egui::Layout::left_to_right(egui::Align::Min) } else { egui::Layout::top_down(egui::Align::Min) };
    ui.with_layout(layout, |ui| {
        ui.vertical(|ui| {
            ui.set_width(480.0);
            heading(ui, "Produktinformationen");
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                crate::dialogs::paint_logo(ui.painter(), r);
                ui.label(RichText::new("Feder Folie").font(theme::bold(24.0)).color(t.text));
            });
            dim(ui, &crate::dialogs::version_line());
            dim(ui, "Open Source unter MIT OR Apache-2.0. Nicht mit Microsoft verbunden.");
            ui.add_space(14.0);
            ui.hyperlink_to("Quellcode auf GitHub", deckcraft_engine::links::GITHUB);
        });
    });
}
