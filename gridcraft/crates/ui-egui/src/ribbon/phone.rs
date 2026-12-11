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
    let (r, resp) = ui.allocate_exact_size(vec2(head_size(ui), head_size(ui)), if enabled { Sense::click() } else { Sense::hover() });
    let k = r.width() / BUTTON;
    // In der Leiste oben: Symbole so groß wie im Schreibmodus von Text.
    let in_head = ui.ctx().data(|d| d.get_temp::<f32>(egui::Id::unique("feder-head-button"))).is_some();
    let (ic, il) = if in_head { (28.0, 27.0) } else { (22.0, 24.0) };
    let disc = Rect::from_center_size(r.center(), vec2(38.0, 38.0) * k);
    if on {
        ui.painter().rect_filled(disc, 19.0 * k, on_fill);
    } else if enabled && resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(disc, 19.0 * k, pressed);
    }
    let c = if enabled { ink } else { t.text_disabled };
    match face {
        Face::Icon(icon) => icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(ic, ic) * k), icon, c),
        Face::Line(name) => crate::phone_kit::line_icon(ui.painter(), Rect::from_center_size(r.center(), vec2(il, il) * k), name, c),
        Face::Text(text) => {
            let galley =
                egui::WidgetText::from(text.color(c)).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button);
            ui.painter().galley(r.center() - galley.size() / 2.0, galley, c);
        }
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, tip));
    enabled && resp.clicked()
}

/// Feder auf dem Handy: Größe der Knöpfe; in der Leiste oben so groß wie im Schreibmodus von Text
/// (46 CSS-Pixel), sonst [`BUTTON`].
fn head_size(ui: &Ui) -> f32 {
    ui.ctx().data(|d| d.get_temp::<f32>(egui::Id::unique("feder-head-button"))).unwrap_or(BUTTON)
}

/// Feder auf dem Handy: CSS-Pixel je Punkt (die Leiste oben misst sich in CSS-Pixeln wie im
/// Schreibmodus von Text: 56 hoch, Name 19, Stand 13, Knöpfe 46).
fn css_per_point(ctx: &egui::Context) -> f32 {
    (ctx.pixels_per_point() / ctx.native_pixels_per_point().unwrap_or(1.0)).max(0.1)
}

enum Face {
    Icon(Icon),
    Text(RichText),
    /// Ein Strich-Symbol wie in Feder Text (Rückgängig, Wiederholen).
    Line(&'static str),
}

/// Was unter dem Namen steht: ob die Mappe gespeichert ist.
fn save_state(app: &SheetApp) -> &'static str {
    let dirty = app.session.active().is_some_and(|d| d.is_dirty());
    // Auf dem Handy speichert die App von selbst, sobald das Dokument einen Ort hat.
    if app.session.active().is_some_and(|d| d.path.is_none()) {
        "Noch nicht gespeichert"
    } else if app.phone {
        if dirty { "Wird gespeichert …" } else { "Automatisch gespeichert" }
    } else if app.ui.autosave {
        if dirty { "Wird gespeichert …" } else { "Automatisch gespeichert" }
    } else if dirty {
        "Nicht gespeicherte Änderungen"
    } else {
        "Gespeichert"
    }
}

/// Die Leiste oben: Zurück, Name der Mappe mit Speicherstand, Rückgängig, Wiederholen, ⋮.
pub fn top_bar(app: &mut SheetApp, ui: &mut Ui) {
    let z = css_per_point(ui.ctx());
    let top_h = 56.0 / z;
    let bs = 46.0 / z;
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("feder-head-button"), bs));
    egui::Panel::top("phone_top").exact_size(top_h).frame(egui::Frame::NONE).show(ui, |ui| {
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
            ui.add_space(6.0 / z);
            let title_w = (ui.available_width() - 3.0 * bs - 4.0).max(40.0);
            let title = app.session.active().map(|d| d.display_title()).unwrap_or_default();
            let title = title.rsplit_once('.').map_or(title.as_str(), |(stem, _)| stem).to_string();
            let state = save_state(app);
            // Name und Speicherstand; Antippen öffnet die Datei-Seite.
            // Name und Stand senkrecht mittig in der Leiste, wie im Schreibmodus von Text.
            let (name_rect, _) = ui.allocate_exact_size(vec2(title_w, top_h), Sense::hover());
            let line = |text: String, font: egui::FontId, color: egui::Color32| {
                let mut job = egui::text::LayoutJob::simple_singleline(text, font, color);
                job.wrap = egui::text::TextWrapping::truncate_at_width(title_w);
                ui.painter().layout_job(job)
            };
            let g1 = line(title, theme::ui_bold(19.0 / z), white);
            let g2 = line(state.to_string(), theme::ui_font(13.0 / z), dim);
            let y = name_rect.center().y - (g1.size().y + 1.0 / z + g2.size().y) / 2.0;
            let h1 = g1.size().y;
            ui.painter().galley(egui::pos2(name_rect.left(), y), g1, white);
            ui.painter().galley(egui::pos2(name_rect.left(), y + h1 + 1.0 / z), g2, dim);
            if ui.interact(name_rect, egui::Id::new("phone_title"), Sense::click()).clicked() {
                app.phone_file = true;
                app.phone_sheet = false;
            }
            // Speichern: eine neue Mappe fragt einmal nach dem Ort, danach speichert sie von selbst.
            if button(ui, Face::Icon(Icon::Save), "Speichern", true, false, white, pressed, pressed) && app.commit_edit(0, 0, false, false) {
                if let Some(hint) = &app.phone_save {
                    hint();
                }
                app.run_or_alert("file.save", json!({}));
            }
            let can_undo = gridcraft_engine::cmd::can_undo(&app.session).is_ok();
            let can_redo = gridcraft_engine::cmd::can_redo(&app.session).is_ok();
            let undo_ink = if can_undo { white } else { off };
            if button(ui, Face::Line("undo"), "Rückgängig", can_undo, false, undo_ink, pressed, pressed) && app.commit_edit(0, 0, false, false)
            {
                app.run_or_alert("edit.undo", json!({}));
            }
            let redo_ink = if can_redo { white } else { off };
            if button(ui, Face::Line("redo"), "Wiederholen", can_redo, false, redo_ink, pressed, pressed) && app.commit_edit(0, 0, false, false) {
                app.run_or_alert("edit.redo", json!({}));
            }
        });
    });
    ui.ctx().data_mut(|d| d.remove_temp::<f32>(egui::Id::unique("feder-head-button")));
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

/// Das Fenster von unten (▲) mit den Funktionen fürs Handy: Reiter Schrift, Zellen, Einfügen, Daten, darunter
/// wenige große Knöpfe (Lias Auswahl, Entwurf „Funktionen auf dem Handy“).
pub fn sheet(app: &mut SheetApp, ui: &mut Ui) {
    use crate::phone_kit::{self as kit, Btn};
    use super::controls::{act, theme_colors};
    if !app.phone_sheet {
        return;
    }
    let k = kit::Kit::new(Color32::from_rgb(0x1d, 0x7a, 0x5f), Color32::from_rgb(0xdc, 0xee, 0xe8));
    let h = (ui.ctx().content_rect().height() * 0.46).clamp(250.0, 340.0);
    egui::Panel::bottom("phone_sheet").exact_size(h).frame(k.under_sheet()).show(ui, |ui| kit::sheet(ui, &k, |ui| {
        kit::swipe(ui, "grid", ui.max_rect());
        kit::begin(ui);
        if kit::grab(ui, &k) {
            app.phone_sheet = false;
        }
        let tab = kit::chips(ui, &k, "grid", &["Schrift", "Zellen", "Einfügen", "Daten"]);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let ic = |icon: Icon| move |p: &egui::Painter, r: Rect, c: Color32| icons::paint(p, r, icon, c);
            let st = active_style(app);
            match tab {
                0 => {
                    kit::label(ui, &k, "Schrift");
                    let size = if st.font.size.fract() == 0.0 { format!("{}", st.font.size as i32) } else { format!("{}", st.font.size) };
                    if let Some((i, resp)) = kit::fields(ui, &k, "font", &[(st.font.name.as_str(), 3.0), (size.as_str(), 1.0)]) {
                        kit::remember(ui, if i == 0 { "font" } else { "fontsize" }, Some(resp.rect));
                    }
                    kit::popup(ui, "font", |ui| {
                        for f in super::home::FONTS {
                            if ui.button(*f).clicked() {
                                act(app, "home.fontName", json!({"name": f}));
                                ui.close();
                            }
                        }
                    });
                    kit::popup(ui, "fontsize", |ui| {
                        for s in [8, 9, 10, 11, 12, 14, 16, 18, 20, 24, 28, 36, 48, 72] {
                            if ui.button(s.to_string()).clicked() {
                                act(app, "home.fontSize", json!({"size": s}));
                                ui.close();
                            }
                        }
                    });
                    let (fill, color, border) = (ic(Icon::Fill), ic(Icon::FontColor), ic(Icon::Borders));
                    let hit = kit::buttons(
                        ui,
                        &k,
                        "font",
                        3,
                        &[Btn::text("F", 20.0, "Fett", st.font.bold), Btn::text("K", 20.0, "Kursiv", st.font.italic), Btn::text("U", 20.0, "Unterstrichen", st.font.underline != gridcraft_engine::model::Underline::None)],
                    );
                    if let Some((i, _)) = hit {
                        act(app, ["home.bold", "home.italic", "home.underline"][i], json!({}));
                    }
                    let hit = kit::buttons(ui, &k, "colors", 3, &[Btn::icon(&fill, "Füllfarbe", false), Btn::icon(&color, "Schriftfarbe", false), Btn::icon(&border, "Rahmen", false)]);
                    if let Some((i, resp)) = hit {
                        kit::remember(ui, ["fill", "fontcolor", "borders"][i], Some(resp.rect));
                    }
                    let colors = theme_colors(app);
                    kit::popup(ui, "fill", |ui| {
                        if let Some(c) = crate::widgets::color_palette(ui, &colors, "Keine Füllung") {
                            if c != "none" {
                                app.grid.last_fill = c.clone();
                            }
                            act(app, "home.fillColor", json!({"color": c}));
                            ui.close();
                        }
                    });
                    kit::popup(ui, "fontcolor", |ui| {
                        if let Some(c) = crate::widgets::color_palette(ui, &colors, "Automatisch") {
                            if c != "none" {
                                app.grid.last_font_color = c.clone();
                            }
                            act(app, "home.fontColor", json!({"color": if c == "none" { "auto".to_string() } else { c }}));
                            ui.close();
                        }
                    });
                    kit::popup(ui, "borders", |ui| {
                        for (label, preset) in [
                            ("Alle Rahmenlinien", "all"),
                            ("Außenrahmen", "outside"),
                            ("Dicke Rahmenlinie außen", "thickOutside"),
                            ("Untere Rahmenlinie", "bottom"),
                            ("Rahmenlinie unten doppelt", "doubleBottom"),
                            ("Keine Rahmenlinie", "none"),
                        ] {
                            if ui.button(label).clicked() {
                                app.grid.last_border = preset.to_string();
                                act(app, "home.borders", json!({"preset": preset}));
                                ui.close();
                            }
                        }
                    });
                }
                1 => {
                    kit::label(ui, &k, "Ausrichtung");
                    let (l, c, r, w, m) = (ic(Icon::AlignLeft), ic(Icon::AlignCenter), ic(Icon::AlignRight), ic(Icon::Wrap), ic(Icon::Merge));
                    let hit = kit::buttons(
                        ui,
                        &k,
                        "align",
                        5,
                        &[
                            Btn::icon(&l, "Linksbündig", st.align.h == HAlign::Left),
                            Btn::icon(&c, "Zentriert", st.align.h == HAlign::Center),
                            Btn::icon(&r, "Rechtsbündig", st.align.h == HAlign::Right),
                            Btn::icon(&w, "Zeilenumbruch", st.align.wrap),
                            Btn::icon(&m, "Verbinden und zentrieren", false),
                        ],
                    );
                    if let Some((i, _)) = hit {
                        act(app, ["home.alignLeft", "home.alignCenter", "home.alignRight", "home.wrapText", "home.mergeCenter"][i], json!({}));
                    }
                    kit::label(ui, &k, "Zahlenformat");
                    let hit = kit::buttons(
                        ui,
                        &k,
                        "number",
                        4,
                        &[Btn::text("Standard", 14.0, "Standard", false), Btn::text("€", 19.0, "Euro", false), Btn::text("%", 19.0, "Prozent", false), Btn::text("Datum", 14.0, "Datum", false)],
                    );
                    if let Some((i, _)) = hit {
                        match i {
                            0 => act(app, "home.numberFormat", json!({"format": "General"})),
                            1 => act(app, "home.numberFormat", json!({"code": "#,##0.00 \"€\""})),
                            2 => act(app, "home.numberFormat", json!({"format": "Percentage"})),
                            _ => act(app, "home.numberFormat", json!({"format": "Short Date"})),
                        }
                    }
                    kit::label(ui, &k, "Zeilen und Spalten");
                    let (row, col, del, width) = (ic(Icon::Insert), ic(Icon::Plus), ic(Icon::Delete), ic(Icon::TextColumns));
                    let hit = kit::tiles(ui, &k, "rows", &[(&row, "Zeile +", true), (&col, "Spalte +", true), (&del, "Löschen", true), (&width, "Breite", true)]);
                    if let Some((i, resp)) = hit {
                        match i {
                            0 => act(app, "home.insertRows", json!({})),
                            1 => act(app, "home.insertColumns", json!({})),
                            2 => kit::remember(ui, "delete", Some(resp.rect)),
                            _ => {
                                app.phone_sheet = false;
                                app.open_dialog("columnWidth", json!({}));
                            }
                        }
                    }
                    kit::popup(ui, "delete", |ui| {
                        for (label, id) in [("Zeilen löschen", "home.deleteRows"), ("Spalten löschen", "home.deleteColumns")] {
                            if ui.button(label).clicked() {
                                act(app, id, json!({}));
                                ui.close();
                            }
                        }
                    });
                }
                2 => {
                    let (chart, pic) = (ic(Icon::Chart), ic(Icon::Picture));
                    let hit = kit::tiles(ui, &k, "insert", &[(&chart, "Diagramm", true), (&pic, "Bild", true)]);
                    if let Some((i, resp)) = hit {
                        if i == 0 {
                            kit::remember(ui, "chart", Some(resp.rect));
                        } else {
                            app.phone_sheet = false;
                            app.open_dialog("insertPicture", json!({"placement": "overCells"}));
                        }
                    }
                    kit::popup(ui, "chart", |ui| {
                        for (label, kind) in [("Säulen", "column"), ("Balken", "bar"), ("Linie", "line"), ("Kreis", "pie")] {
                            if ui.button(label).clicked() {
                                act(app, "insert.chart", json!({"type": kind, "subtype": ""}));
                                ui.close();
                            }
                        }
                    });
                }
                _ => {
                    let (asc, desc, filter, sum) = (ic(Icon::SortAsc), ic(Icon::SortDesc), ic(Icon::Filter), ic(Icon::Sum));
                    let hit = kit::tiles(ui, &k, "data", &[(&asc, "A bis Z", true), (&desc, "Z bis A", true), (&filter, "Filter", true), (&sum, "Summe", true)]);
                    if let Some((i, _)) = hit {
                        act(app, ["data.sortAscending", "data.sortDescending", "data.filter", "formulas.autoSum"][i], json!({}));
                    }
                }
            }
        });
    }));
}

/// Die Datei-Seite (Tippen auf den Namen oben): Speichern unter, Umbenennen, Als PDF, Teilen, Drucken, Schließen.
pub fn file_page(app: &mut SheetApp, ui: &mut Ui) {
    use crate::phone_kit::{self as kit, FileAction};
    let k = kit::Kit::new(Color32::from_rgb(0x1d, 0x7a, 0x5f), Color32::from_rgb(0xdc, 0xee, 0xe8));
    let host = |app: &SheetApp, m: &str| app.phone_host.as_ref().map(|h| h(m)).unwrap_or_default();
    let place = host(app, "fileInfo");
    let (name, saved) = match app.session.active() {
        Some(d) => (d.display_title(), if d.path.is_none() { None } else { Some(!d.is_dirty()) }),
        None => (String::new(), None),
    };
    let dirty = saved != Some(true);
    let mut action = None;
    egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
        let band = |p: &egui::Painter, r: Rect| theme::paint_band(p, r, 0.0, 1.0);
        action = kit::file_page(ui, &k, &band, TOP_H, &name, &place, saved, true);
    });
    let Some(action) = action else { return };
    match action {
        FileAction::Back => app.phone_file = false,
        FileAction::SaveAs => {
            host(app, "saveAsNext");
            app.run_or_alert("file.save", json!({}));
            app.phone_file = false;
        }
        FileAction::Rename => {
            if dirty {
                app.run_or_alert("file.save", json!({}));
            }
            host(app, "rename");
        }
        FileAction::Pdf => app.run_or_alert("file.exportPdf", json!({})),
        FileAction::Share => {
            if dirty {
                app.run_or_alert("file.save", json!({}));
            }
            host(app, "share");
        }
        FileAction::Print => app.run_or_alert("file.print", json!({})),
        FileAction::Close => {
            app.phone_file = false;
            if let Some(back) = &app.phone_back {
                back();
            }
        }
    }
}
