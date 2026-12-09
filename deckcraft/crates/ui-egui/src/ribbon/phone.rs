//! Feder auf dem Handy (`?phone` in der Android-App): statt Titelleiste, Menüband und Statusleiste
//! eine schmale Leiste oben (Zurück, Name, Rückgängig, Wiederholen, Vorführen, ⋮), unten die
//! wichtigsten Knöpfe mit Blättern zwischen den Folien und, mit ▲ oder ⋮, ein Fenster von unten
//! mit allen Funktionen (das Menüband mit seinen Reitern).

use egui::{Color32, Rect, RichText, Sense, Ui, vec2};
use serde_json::json;

use crate::SlideApp;
use crate::icons::{self, Icon};
use crate::theme::{self, Tokens};

/// Höhe der Leiste oben und der Knopfleiste unten, in Punkten.
const TOP_H: f32 = 52.0;
const BOTTOM_H: f32 = 50.0;
/// Größe eines Knopfs (für den Finger).
const BUTTON: f32 = 44.0;

/// Ein runder Knopf mit Symbol; gibt zurück, ob er angetippt wurde.
fn button(ui: &mut Ui, icon: Icon, tip: &str, enabled: bool, on: bool, ink: Color32, on_fill: Color32, pressed: Color32) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(BUTTON, BUTTON), if enabled { Sense::click() } else { Sense::hover() });
    let disc = Rect::from_center_size(r.center(), vec2(38.0, 38.0));
    if on {
        ui.painter().rect_filled(disc, 19.0, on_fill);
    } else if enabled && resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(disc, 19.0, pressed);
    }
    icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(22.0, 22.0)), icon, ink, !enabled);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, tip));
    enabled && resp.clicked()
}

/// Was unter dem Namen steht: ob die Präsentation gespeichert ist.
fn save_state(app: &SlideApp) -> &'static str {
    let dirty = app.session.active().is_some_and(|d| d.is_dirty());
    if app.ui.autosave {
        if dirty { "Wird gespeichert …" } else { "Automatisch gespeichert" }
    } else if dirty {
        "Nicht gespeicherte Änderungen"
    } else {
        "Gespeichert"
    }
}

/// Die Leiste oben: Zurück, Name mit Speicherstand, Rückgängig, Wiederholen, Vorführen, ⋮.
pub fn top_bar(app: &mut SlideApp, ui: &mut Ui) {
    egui::Panel::top("phone_top").exact_size(TOP_H).frame(egui::Frame::NONE).show(ui, |ui| {
        let full = ui.max_rect();
        theme::paint_band(ui.painter(), full, 0.0, 1.0);
        let white = Color32::WHITE;
        let dim = Color32::from_white_alpha(0xD8);
        let pressed = Color32::from_white_alpha(46);
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            ui.add_space(2.0);
            if button(ui, Icon::ChevronLeft, "Zurück", true, false, white, pressed, pressed)
                && let Some(back) = &app.phone_back
            {
                back();
            }
            ui.add_space(4.0);
            let title_w = (ui.available_width() - 4.0 * BUTTON - 4.0).max(40.0);
            let title = app.session.active().map(|d| d.title()).unwrap_or_default();
            let title = title.rsplit_once('.').map_or(title.as_str(), |(stem, _)| stem).to_string();
            let state = save_state(app);
            ui.allocate_ui_with_layout(vec2(title_w, TOP_H), egui::Layout::top_down(egui::Align::Min).with_main_align(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 1.0);
                ui.add(egui::Label::new(RichText::new(title).font(theme::bold(16.5)).color(white)).truncate());
                ui.add(egui::Label::new(RichText::new(state).font(theme::font(11.5)).color(dim)).truncate());
            });
            let can_undo = super::enabled(app, "edit.undo");
            if button(ui, Icon::Undo, "Rückgängig", can_undo, false, white, pressed, pressed) {
                let _ = app.run("edit.undo", json!({}));
            }
            let can_redo = super::enabled(app, "edit.redo");
            if button(ui, Icon::Redo, "Wiederholen", can_redo, false, white, pressed, pressed) {
                let _ = app.run("edit.redo", json!({}));
            }
            if button(ui, Icon::Play, "Vorführen", app.session.active().is_some(), false, white, pressed, pressed) {
                let from = app.session.active().map(|d| d.selection.slide).unwrap_or(0);
                app.start_show(from, false);
            }
            if button(ui, Icon::More, "Alle Funktionen", true, app.phone_sheet, white, pressed, pressed) {
                app.phone_sheet = !app.phone_sheet;
            }
        });
    });
}

/// Die Knopfleiste unten: Neue Folie, Textfeld, Bild, vorige Folie, „2 / 5“, nächste Folie, ▲.
pub fn bottom_bar(app: &mut SlideApp, ui: &mut Ui) {
    let t = Tokens::of(ui);
    let on_fill = theme::BAND_TOP.gamma_multiply(0.18);
    egui::Panel::bottom("phone_bottom")
        .exact_size(BOTTOM_H)
        .frame(egui::Frame::NONE.fill(t.chrome).stroke(egui::Stroke::new(1.0, t.separator)))
        .show(ui, |ui| {
            let (cur, count) = app.session.active().map_or((0, 0), |d| (d.selection.slide, d.doc.slides.len()));
            let ink = t.text;
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                let counter_w = 52.0;
                let n = 6.0;
                let gap = ((ui.available_width() - n * BUTTON - counter_w) / (n + 2.0)).max(0.0);
                ui.add_space(gap);
                if button(ui, Icon::NewSlide, "Neue Folie", super::enabled(app, "slide.new"), false, ink, on_fill, t.pressed) {
                    let _ = app.run("slide.new", json!({}));
                }
                ui.add_space(gap);
                if button(ui, Icon::TextBox, "Textfeld", super::enabled(app, "insert.textBox"), false, ink, on_fill, t.pressed) {
                    let _ = app.run("insert.textBox", json!({}));
                }
                ui.add_space(gap);
                if button(ui, Icon::Picture, "Bild", true, false, ink, on_fill, t.pressed) {
                    let _ = app.run("app.insertPictureDialog", json!({}));
                }
                ui.add_space(gap);
                if button(ui, Icon::ChevronLeft, "Vorige Folie", cur > 0, false, ink, on_fill, t.pressed) {
                    let _ = app.run("slide.go", json!({"index": cur.saturating_sub(1)}));
                }
                let (r, _) = ui.allocate_exact_size(vec2(counter_w, BUTTON), Sense::hover());
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, format!("{} / {}", cur + 1, count.max(1)), theme::font(14.0), t.text_dim);
                if button(ui, Icon::ChevronRight, "Nächste Folie", cur + 1 < count, false, ink, on_fill, t.pressed) {
                    let _ = app.run("slide.go", json!({"index": cur + 1}));
                }
                ui.add_space(gap);
                let up = if app.phone_sheet { Icon::ChevronDown } else { Icon::ChevronUp };
                if button(ui, up, "Alle Funktionen", true, app.phone_sheet, ink, on_fill, t.pressed) {
                    app.phone_sheet = !app.phone_sheet;
                }
            });
        });
}

/// Das Fenster von unten mit allen Funktionen: das Menüband mit seinen Reitern.
pub fn sheet(app: &mut SlideApp, ui: &mut Ui) {
    if !app.phone_sheet {
        return;
    }
    let t = Tokens::of(ui);
    // So hoch wie Griff und Menüband: der Rest bleibt für die Folie.
    let h = 18.0 + 28.0 + super::RIBBON_H + 20.0 + crate::widgets::GROUP_TITLE_H + 6.0;
    egui::Panel::bottom("phone_sheet").exact_size(h).frame(egui::Frame::NONE.fill(t.chrome).stroke(egui::Stroke::new(1.0, t.separator))).show(
        ui,
        |ui| {
            // Griff zum Schließen.
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::click());
            ui.painter().rect_filled(Rect::from_center_size(r.center(), vec2(40.0, 4.0)), 2.0, t.separator);
            if resp.clicked() {
                app.phone_sheet = false;
            }
            egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
                super::show(app, ui);
            });
        },
    );
}
