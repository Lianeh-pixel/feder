//! Feder auf dem Handy (`?phone` in der Android-App): statt Titelleiste, Menüband und Statusleiste
//! eine schmale Leiste oben (Zurück, Name, Rückgängig, Wiederholen, ⋮), die wichtigsten Knöpfe
//! unten und, mit ▲ oder ⋮, ein Fenster von unten mit allen Funktionen (das Menüband mit seinen
//! Reitern).

use egui::{Color32, Rect, RichText, Sense, Ui, vec2};
use gridcraft_engine::model::HAlign;
use serde_json::json;

use super::controls::active_style;
use crate::SheetApp;
use crate::icons::{self, Icon};
use crate::theme::{self, Tokens};

/// Höhe der Leiste oben und der Knopfleiste unten, in Punkten.
const TOP_H: f32 = 52.0;
const BOTTOM_H: f32 = 50.0;
/// Größe eines Knopfs (für den Finger).
const BUTTON: f32 = 44.0;

/// Ein runder Knopf mit Symbol oder Buchstabe; gibt zurück, ob er angetippt wurde.
fn button(ui: &mut Ui, face: Face, tip: &str, enabled: bool, on: bool, ink: Color32, on_fill: Color32, pressed: Color32) -> bool {
    let t = Tokens::get(ui.ctx());
    let (r, resp) = ui.allocate_exact_size(vec2(BUTTON, BUTTON), if enabled { Sense::click() } else { Sense::hover() });
    let disc = Rect::from_center_size(r.center(), vec2(38.0, 38.0));
    if on {
        ui.painter().rect_filled(disc, 19.0, on_fill);
    } else if enabled && resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(disc, 19.0, pressed);
    }
    let c = if enabled { ink } else { t.text_disabled };
    match face {
        Face::Icon(icon) => icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(22.0, 22.0)), icon, c),
        Face::Text(text) => {
            let galley =
                egui::WidgetText::from(text.color(c)).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button);
            ui.painter().galley(r.center() - galley.size() / 2.0, galley, c);
        }
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, tip));
    enabled && resp.clicked()
}

enum Face {
    Icon(Icon),
    Text(RichText),
}

/// Was unter dem Namen steht: ob die Mappe gespeichert ist.
fn save_state(app: &SheetApp) -> &'static str {
    let dirty = app.session.active().is_some_and(|d| d.is_dirty());
    if app.ui.autosave {
        if dirty { "Wird gespeichert …" } else { "Automatisch gespeichert" }
    } else if dirty {
        "Nicht gespeicherte Änderungen"
    } else {
        "Gespeichert"
    }
}

/// Die Leiste oben: Zurück, Name der Mappe mit Speicherstand, Rückgängig, Wiederholen, ⋮.
pub fn top_bar(app: &mut SheetApp, ui: &mut Ui) {
    egui::Panel::top("phone_top").exact_size(TOP_H).frame(egui::Frame::NONE).show(ui, |ui| {
        let full = ui.max_rect();
        theme::paint_band(ui.painter(), full, 0.0, 1.0);
        let white = Color32::WHITE;
        let dim = Color32::from_white_alpha(0xD8);
        let off = Color32::from_white_alpha(0x70);
        let pressed = Color32::from_white_alpha(46);
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            ui.add_space(2.0);
            if button(ui, Face::Icon(Icon::Left), "Zurück", true, false, white, pressed, pressed) {
                if let Some(back) = &app.phone_back {
                    back();
                }
            }
            ui.add_space(4.0);
            let title_w = (ui.available_width() - 3.0 * BUTTON - 4.0).max(40.0);
            let title = app.session.active().map(|d| d.display_title()).unwrap_or_default();
            let title = title.rsplit_once('.').map_or(title.as_str(), |(stem, _)| stem).to_string();
            let state = save_state(app);
            ui.allocate_ui_with_layout(vec2(title_w, TOP_H), egui::Layout::top_down(egui::Align::Min).with_main_align(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 1.0);
                ui.add(egui::Label::new(RichText::new(title).font(theme::ui_bold(16.5)).color(white)).truncate());
                ui.add(egui::Label::new(RichText::new(state).font(theme::ui_font(11.5)).color(dim)).truncate());
            });
            let can_undo = gridcraft_engine::cmd::can_undo(&app.session).is_ok();
            let can_redo = gridcraft_engine::cmd::can_redo(&app.session).is_ok();
            let undo_ink = if can_undo { white } else { off };
            if button(ui, Face::Icon(Icon::Undo), "Rückgängig", can_undo, false, undo_ink, pressed, pressed) && app.commit_edit(0, 0, false, false)
            {
                app.run_or_alert("edit.undo", json!({}));
            }
            let redo_ink = if can_redo { white } else { off };
            if button(ui, Face::Icon(Icon::Redo), "Wiederholen", can_redo, false, redo_ink, pressed, pressed) && app.commit_edit(0, 0, false, false) {
                app.run_or_alert("edit.redo", json!({}));
            }
            if button(ui, Face::Icon(Icon::More), "Alle Funktionen", true, app.phone_sheet, white, pressed, pressed) {
                app.phone_sheet = !app.phone_sheet;
            }
        });
    });
}

/// Die Knopfleiste unten: Fett, Kursiv, AutoSumme, Euro, Ausrichtung und ▲ für alle Funktionen.
pub fn bottom_bar(app: &mut SheetApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let on_fill = theme::BAND_TOP.gamma_multiply(0.18);
    egui::Panel::bottom("phone_bottom")
        .exact_size(BOTTOM_H)
        .frame(egui::Frame::NONE.fill(t.window).stroke(egui::Stroke::new(1.0, t.separator)))
        .show(ui, |ui| {
            let st = active_style(app);
            let ink = t.text;
            let accent = theme::BAND_BOTTOM;
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                let n = 6.0;
                let gap = ((ui.available_width() - n * BUTTON) / (n + 1.0)).max(0.0);
                ui.add_space(gap);
                if button(ui, Face::Text(RichText::new("F").font(theme::ui_bold(19.0))), "Fett", true, st.font.bold, ink, on_fill, t.pressed) {
                    app.run_or_alert("home.bold", json!({}));
                }
                ui.add_space(gap);
                if button(
                    ui,
                    Face::Text(RichText::new("K").font(theme::ui_font(19.0)).italics()),
                    "Kursiv",
                    true,
                    st.font.italic,
                    ink,
                    on_fill,
                    t.pressed,
                ) {
                    app.run_or_alert("home.italic", json!({}));
                }
                ui.add_space(gap);
                if button(ui, Face::Text(RichText::new("Σ").font(theme::ui_font(21.0))), "AutoSumme", true, false, accent, on_fill, t.pressed)
                    && app.commit_edit(0, 0, false, false)
                {
                    app.run_or_alert("formulas.autoSum", json!({}));
                }
                ui.add_space(gap);
                if button(ui, Face::Text(RichText::new("€").font(theme::ui_font(20.0))), "Euro", true, false, accent, on_fill, t.pressed) {
                    app.run_or_alert("home.accounting", json!({}));
                }
                ui.add_space(gap);
                // Ausrichtung: jedes Antippen die nächste (links, zentriert, rechts).
                let (icon, next) = match st.align.h {
                    HAlign::Left => (Icon::AlignLeft, "home.alignCenter"),
                    HAlign::Center => (Icon::AlignCenter, "home.alignRight"),
                    HAlign::Right => (Icon::AlignRight, "home.alignLeft"),
                    _ => (Icon::AlignLeft, "home.alignLeft"),
                };
                if button(ui, Face::Icon(icon), "Ausrichtung", true, false, ink, on_fill, t.pressed) {
                    app.run_or_alert(next, json!({}));
                }
                ui.add_space(gap);
                let up = if app.phone_sheet { Icon::Chevron } else { Icon::ChevronUp };
                if button(ui, Face::Icon(up), "Alle Funktionen", true, app.phone_sheet, ink, on_fill, t.pressed) {
                    app.phone_sheet = !app.phone_sheet;
                }
            });
        });
}

/// Das Fenster von unten mit allen Funktionen: das Menüband mit seinen Reitern.
pub fn sheet(app: &mut SheetApp, ui: &mut Ui) {
    if !app.phone_sheet {
        return;
    }
    let t = Tokens::get(ui.ctx());
    // So hoch wie das Menüband mit Griff: der Rest bleibt für die Tabelle.
    let h = 18.0 + 34.0 + 108.0 + 8.0;
    egui::Panel::bottom("phone_sheet").exact_size(h).frame(egui::Frame::NONE.fill(t.window).stroke(egui::Stroke::new(1.0, t.separator))).show(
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
