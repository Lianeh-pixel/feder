//! Feder auf dem Handy (`?phone` in der Android-App): statt Titelleiste, Menüband und Statusleiste
//! eine schmale Leiste oben (Zurück, Name, Rückgängig, Wiederholen, ⋮), die wichtigsten Knöpfe
//! unten und, mit ▲ oder ⋮, ein Fenster von unten mit allen Funktionen (das Menüband mit seinen
//! Reitern).

use egui::{Rect, RichText, Sense, Ui, vec2};
use serde_json::{Value, json};

use crate::theme::Tokens;
use crate::{WordApp, icons};

/// Höhe der Leiste oben und der Knopfleiste unten, in Punkten.
const TOP_H: f32 = 52.0;
const BOTTOM_H: f32 = 50.0;
/// Größe eines Knopfs (für den Finger).
const BUTTON: f32 = 44.0;

/// Ein runder Knopf mit Symbol; gibt zurück, ob er angetippt wurde.
fn icon_button(ui: &mut Ui, icon: &str, tip: &str, enabled: bool, on: bool, ink: egui::Color32, on_fill: egui::Color32) -> bool {
    let t = Tokens::of(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(BUTTON, BUTTON), if enabled { Sense::click() } else { Sense::hover() });
    let face = Rect::from_center_size(r.center(), vec2(38.0, 38.0));
    if on {
        ui.painter().rect_filled(face, 19.0, on_fill);
    } else if enabled && resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(face, 19.0, t.pressed);
    }
    let c = if enabled { ink } else { t.text_disabled };
    icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(22.0, 22.0)), icon, c, c);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, tip));
    enabled && resp.clicked()
}

/// Ein Knopf mit einem Buchstaben (F, K, U), wie in den Handy-Programmen üblich.
fn letter_button(ui: &mut Ui, letter: RichText, tip: &str, on: bool, on_fill: egui::Color32) -> bool {
    let t = Tokens::of(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(BUTTON, BUTTON), Sense::click());
    let face = Rect::from_center_size(r.center(), vec2(38.0, 38.0));
    if on {
        ui.painter().rect_filled(face, 19.0, on_fill);
    } else if resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(face, 19.0, t.pressed);
    }
    let galley = egui::WidgetText::from(letter).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button);
    ui.painter().galley(r.center() - galley.size() / 2.0, galley, t.icon);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    resp.clicked()
}

/// Was unter dem Namen steht: ob das Dokument gespeichert ist.
fn save_state(app: &WordApp) -> &'static str {
    if app.autosaves() {
        if app.session.dirty { "Wird gespeichert …" } else { "Automatisch gespeichert" }
    } else if app.session.path.is_none() {
        "Noch nicht gespeichert"
    } else if app.session.dirty {
        "Nicht gespeicherte Änderungen"
    } else {
        "Gespeichert"
    }
}

/// Die Leiste oben: Zurück, Name des Dokuments mit Speicherstand, Rückgängig, Wiederholen, ⋮.
pub fn top_bar(app: &mut WordApp, ui: &mut Ui) {
    egui::Panel::top("phone_top").exact_size(TOP_H).frame(egui::Frame::NONE).show(ui, |ui| {
        let full = ui.max_rect();
        crate::theme::paint_band(ui.painter(), full, 0.0, 1.0);
        crate::theme::band_ui(ui);
        let t = Tokens::of(ui);
        let pressed = egui::Color32::from_white_alpha(46);
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            ui.add_space(2.0);
            if icon_button(ui, "chevronLeft", "Zurück", true, false, t.icon, pressed) {
                if let Some(back) = &app.services.phone_back {
                    back();
                } else {
                    app.ui.backstage = true;
                }
            }
            ui.add_space(4.0);
            let title_w = (ui.available_width() - 3.0 * BUTTON - 4.0).max(40.0);
            let title = app.title_stem();
            let state = save_state(app);
            ui.allocate_ui_with_layout(vec2(title_w, TOP_H), egui::Layout::top_down(egui::Align::Min).with_main_align(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 1.0);
                ui.add(egui::Label::new(RichText::new(title).size(16.5).strong().color(t.text)).truncate());
                ui.add(egui::Label::new(RichText::new(state).size(11.5).color(t.text_dim)).truncate());
            });
            let undo = crate::chrome::qat_enabled(app, "edit.undo");
            if icon_button(ui, "undo", "Rückgängig", undo, false, t.icon, pressed) {
                let _ = app.run("edit.undo", json!({}));
            }
            let redo = crate::chrome::qat_enabled(app, "edit.redo");
            if icon_button(ui, "redo", "Wiederholen", redo, false, t.icon, pressed) {
                let _ = app.run("edit.redo", json!({}));
            }
            if icon_button(ui, "more", "Alle Funktionen", true, app.phone_sheet, t.icon, pressed) {
                app.phone_sheet = !app.phone_sheet;
            }
        });
    });
}

/// Die Knopfleiste unten: Fett, Kursiv, Unterstrichen, Aufzählung, Nummerierung, Ausrichtung
/// und ▲ für alle Funktionen.
pub fn bottom_bar(app: &mut WordApp, ui: &mut Ui) {
    let t = Tokens::of(ui);
    let on_fill = crate::theme::APP_COLOR.gamma_multiply(0.16);
    egui::Panel::bottom("phone_bottom")
        .exact_size(BOTTOM_H)
        .frame(egui::Frame::NONE.fill(t.status_bar).stroke(egui::Stroke::new(1.0, t.border)))
        .show(ui, |ui| {
            let st = app.session.run("format.state", &json!({})).unwrap_or_default();
            let flag = |k: &str| st.get(k).and_then(Value::as_bool).unwrap_or(false);
            let rp = app.session.doc.para_at(&app.session.sel.focus).map(|_| wordcraft_engine::cmd::para::selection_para(&app.session));
            let lists = wordcraft_engine::cmd::para::list_buttons(&app.session.doc, rp.as_ref().and_then(|r| r.numbering));
            let align = rp.as_ref().map(|r| r.align.visual(r.bidi)).unwrap_or_default();
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                let n = 7.0;
                let gap = ((ui.available_width() - n * BUTTON) / (n + 1.0)).max(0.0);
                ui.add_space(gap);
                if letter_button(ui, RichText::new("F").size(19.0).strong(), "Fett", flag("bold"), on_fill) {
                    let _ = app.run("format.bold", json!({}));
                }
                ui.add_space(gap);
                if letter_button(ui, RichText::new("K").size(19.0).italics(), "Kursiv", flag("italic"), on_fill) {
                    let _ = app.run("format.italic", json!({}));
                }
                ui.add_space(gap);
                if letter_button(ui, RichText::new("U").size(19.0).underline(), "Unterstrichen", flag("underline"), on_fill) {
                    let _ = app.run("format.underline", json!({}));
                }
                ui.add_space(gap);
                if icon_button(ui, "bullets", "Aufzählung", true, lists.bullets, t.icon, on_fill) {
                    let _ = app.run("para.bullets", json!({}));
                }
                ui.add_space(gap);
                if icon_button(ui, "numbering", "Nummerierung", true, lists.numbering, t.icon, on_fill) {
                    let _ = app.run("para.numbering", json!({}));
                }
                ui.add_space(gap);
                // Ausrichtung: jedes Antippen die nächste (links, zentriert, rechts, Blocksatz).
                use wordcraft_doc::Align as A;
                let (icon, next) = match align {
                    A::Left => ("alignLeft", "para.alignCenter"),
                    A::Center => ("alignCenter", "para.alignRight"),
                    A::Right => ("alignRight", "para.justify"),
                    _ => ("justify", "para.alignLeft"),
                };
                if icon_button(ui, icon, "Ausrichtung", true, false, t.icon, on_fill) {
                    let _ = app.run(next, json!({}));
                }
                ui.add_space(gap);
                let up = if app.phone_sheet { "chevronDown" } else { "chevronUp" };
                if icon_button(ui, up, "Alle Funktionen", true, app.phone_sheet, t.icon, on_fill) {
                    app.phone_sheet = !app.phone_sheet;
                }
            });
        });
}

/// Das Fenster von unten mit allen Funktionen: das Menüband mit seinen Reitern.
pub fn sheet(app: &mut WordApp, ui: &mut Ui) {
    if !app.phone_sheet {
        return;
    }
    let t = Tokens::of(ui);
    // So hoch wie Griff, Reiter und Menüband: der Rest bleibt für das Dokument.
    let h = 18.0 + 30.0 + crate::widgets::CONTENT_H + crate::widgets::LABEL_H + 10.0 + 6.0;
    egui::Panel::bottom("phone_sheet").exact_size(h).frame(egui::Frame::NONE.fill(t.ribbon).stroke(egui::Stroke::new(1.0, t.border))).show(
        ui,
        |ui| {
            // Griff zum Schließen.
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 18.0), Sense::click());
            ui.painter().rect_filled(Rect::from_center_size(r.center(), vec2(40.0, 4.0)), 2.0, t.border_strong);
            if resp.clicked() {
                app.phone_sheet = false;
            }
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                crate::ribbon::show(app, ui);
            });
        },
    );
}
