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
    let (r, resp) = ui.allocate_exact_size(vec2(head_size(ui), head_size(ui)), if enabled { Sense::click() } else { Sense::hover() });
    let k = r.width() / BUTTON;
    // In der Leiste oben: Symbole so groß wie im Schreibmodus von Text.
    let in_head = ui.ctx().data(|d| d.get_temp::<f32>(egui::Id::unique("feder-head-button"))).is_some();
    let ic = if in_head { 28.0 } else { 22.0 };
    let disc = Rect::from_center_size(r.center(), vec2(38.0, 38.0) * k);
    if on {
        ui.painter().rect_filled(disc, 19.0 * k, on_fill);
    } else if enabled && resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(disc, 19.0 * k, pressed);
    }
    icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(ic, ic) * k), icon, ink, !enabled);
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

/// Was unter dem Namen steht: ob die Präsentation gespeichert ist.
fn save_state(app: &SlideApp) -> &'static str {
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

/// Die Leiste oben: Zurück, Name mit Speicherstand, Rückgängig, Wiederholen, Vorführen, ⋮.
pub fn top_bar(app: &mut SlideApp, ui: &mut Ui) {
    let z = css_per_point(ui.ctx());
    let top_h = 56.0 / z;
    let bs = 46.0 / z;
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("feder-head-button"), bs));
    egui::Panel::top("phone_top").exact_size(top_h).frame(egui::Frame::NONE).show(ui, |ui| {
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
            ui.add_space(6.0 / z);
            let title_w = (ui.available_width() - 4.0 * bs - 4.0).max(40.0);
            let title = app.session.active().map(|d| d.title()).unwrap_or_default();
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
            let g1 = line(title, theme::bold(19.0 / z), white);
            let g2 = line(state.to_string(), theme::font(13.0 / z), dim);
            let y = name_rect.center().y - (g1.size().y + 1.0 / z + g2.size().y) / 2.0;
            let h1 = g1.size().y;
            ui.painter().galley(egui::pos2(name_rect.left(), y), g1, white);
            ui.painter().galley(egui::pos2(name_rect.left(), y + h1 + 1.0 / z), g2, dim);
            if ui.interact(name_rect, egui::Id::new("phone_title"), Sense::click()).clicked() {
                app.phone_file = true;
                app.phone_sheet = false;
            }
            // Speichern: eine neue Präsentation fragt einmal nach dem Ort, danach speichert sie von selbst.
            if button(ui, Icon::Save, "Speichern", app.session.active().is_some(), false, white, pressed, pressed) {
                if let Some(hint) = &app.phone_save {
                    hint();
                }
                app.save();
            }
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
        });
    });
    ui.ctx().data_mut(|d| d.remove_temp::<f32>(egui::Id::unique("feder-head-button")));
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

/// Das Eingabefeld unten wie im Chat (Lias Entwurf „Präsentation Variante 1“): „Titel“ schreibt
/// den Titel der Folie, „Punkt“ hängt einen Aufzählungspunkt an, „+ Neue Folie“ legt eine an.
pub fn entry(app: &mut SlideApp, ui: &mut Ui) {
    if app.session.active().is_none() {
        return;
    }
    const CHIP_H: f32 = 34.0;
    const FIELD_H: f32 = 40.0;
    let accent = Color32::from_rgb(0xa8, 0x32, 0x4f);
    let line = Color32::from_rgb(0xd5, 0xdf, 0xdf);
    let ink = Color32::from_rgb(0x1c, 0x2a, 0x2c);
    egui::Panel::bottom("phone_entry")
        // Luft zum Rand: oben und unten je 12, seitlich 14, zwischen den Reihen 8 (der Pfeil ist 42 hoch).
        .exact_size(CHIP_H + 8.0 + 42.0 + 24.0 + 4.0)
        .frame(egui::Frame::NONE.fill(Color32::WHITE).stroke(egui::Stroke::new(1.0, line)).inner_margin(egui::Margin { left: 14, right: 14, top: 12, bottom: 12 }))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let mut chip = |ui: &mut Ui, label: &str, on: bool| -> bool {
                    let font = theme::font(13.5);
                    let w = ui.fonts_mut(|f| f.layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE).size().x) + 22.0;
                    let (r, resp) = ui.allocate_exact_size(vec2(w, CHIP_H), Sense::click());
                    let p = ui.painter();
                    if on {
                        p.rect_filled(r, CHIP_H / 2.0, accent);
                    } else {
                        p.rect_filled(r, CHIP_H / 2.0, if resp.is_pointer_button_down_on() { Color32::from_rgb(0xe6, 0xec, 0xec) } else { Color32::WHITE });
                        p.rect_stroke(r, CHIP_H / 2.0, egui::Stroke::new(1.0, line), egui::StrokeKind::Inside);
                    }
                    p.text(r.center(), egui::Align2::CENTER_CENTER, label, font, if on { Color32::WHITE } else { ink });
                    let l = label.to_string();
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, on, l.clone()));
                    resp.clicked()
                };
                if chip(ui, "Titel", app.phone_title) {
                    app.phone_title = true;
                }
                if chip(ui, "Punkt", !app.phone_title) {
                    app.phone_title = false;
                }
                if chip(ui, "+ Neue Folie", false) {
                    let at = app.session.active().map_or(0, |d| d.selection.slide + 1);
                    let _ = app.run("slide.new", json!({"layout": "titleAndContent", "at": at}));
                    let _ = app.run("slide.go", json!({"index": at}));
                    app.phone_title = true;
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let w = (ui.available_width() - 54.0).max(80.0);
                let (field, _) = ui.allocate_exact_size(vec2(w, FIELD_H), Sense::hover());
                ui.painter().rect_filled(field, FIELD_H / 2.0, Color32::from_rgb(0xf2, 0xf5, 0xf5));
                ui.painter().rect_stroke(field, FIELD_H / 2.0, egui::Stroke::new(1.0, line), egui::StrokeKind::Inside);
                let inner = field.shrink2(vec2(16.0, 10.0));
                let id = egui::Id::unique("feder-phone-entry");
                let hint = if app.phone_title { "Titel der Folie …" } else { "Neuer Punkt …" };
                // Eigenes Kind-UI: das Feld schiebt den Pfeil daneben nicht weiter nach rechts.
                let mut field_ui = ui.new_child(egui::UiBuilder::new().max_rect(inner));
                let resp = field_ui
                    .add_sized(
                        inner.size(),
                        egui::TextEdit::singleline(&mut app.phone_draft)
                            .id(id)
                            .frame(egui::Frame::NONE)
                            .hint_text(hint)
                            .font(theme::font(15.0))
                            .text_color(ink)
                            .desired_width(inner.width()),
                    )
                    .accessible_name("Text für die Folie");
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                let (r, send) = ui.allocate_exact_size(vec2(42.0, 42.0), Sense::click());
                let p = ui.painter();
                p.circle_filled(r.center(), 20.0, if send.is_pointer_button_down_on() { accent.gamma_multiply(0.8) } else { accent });
                let c = r.center();
                let st = egui::Stroke::new(2.4, Color32::WHITE);
                p.line_segment([c + vec2(0.0, 7.0), c + vec2(0.0, -7.0)], st);
                p.line_segment([c + vec2(-6.0, -1.0), c + vec2(0.0, -7.0)], st);
                p.line_segment([c + vec2(6.0, -1.0), c + vec2(0.0, -7.0)], st);
                send.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Auf die Folie"));
                if enter || send.clicked() {
                    entry_send(app);
                    // Weiterschreiben: das Feld behält die Tastatur.
                    ui.memory_mut(|m| m.request_focus(id));
                }
            });
        });
}

/// Den Text aus dem Eingabefeld auf die aktuelle Folie bringen.
fn entry_send(app: &mut SlideApp) {
    let text = app.phone_draft.trim().to_string();
    if text.is_empty() {
        return;
    }
    let shapes = |app: &mut SlideApp| app.run("slide.inspect", json!({})).ok().and_then(|v| v.get("shapes").and_then(|s| s.as_array().cloned())).unwrap_or_default();
    let find = |list: &[serde_json::Value], kinds: &[&str]| {
        list.iter().find(|s| s.get("placeholder").and_then(|p| p.as_str()).is_some_and(|p| kinds.contains(&p))).and_then(|s| s.get("id").and_then(|i| i.as_u64()))
    };
    let mut list = shapes(app);
    if app.phone_title {
        if let Some(id) = find(&list, &["title", "ctrTitle"]) {
            let _ = app.run("text.set", json!({"id": id, "text": text}));
        }
        // Nach dem Titel kommen meist die Punkte.
        app.phone_title = false;
    } else if let Some(id) = find(&list, &["title", "ctrTitle"]).filter(|&id| {
        app.run("text.get", json!({"id": id})).ok().and_then(|v| v.get("text").and_then(|t| t.as_str()).map(|t| t.trim().is_empty())).unwrap_or(false)
    }) {
        // Die Folie hat noch keinen Titel: die erste Zeile wird der Titel.
        let _ = app.run("text.set", json!({"id": id, "text": text}));
    } else {
        let mut body = find(&list, &["obj", "body", "subTitle"]);
        if body.is_none() {
            let _ = app.run("slide.layout", json!({"layout": "titleAndContent"}));
            list = shapes(app);
            body = find(&list, &["obj", "body", "subTitle"]);
        }
        if let Some(id) = body {
            let old = app.run("text.get", json!({"id": id})).ok().and_then(|v| v.get("text").and_then(|t| t.as_str()).map(str::to_string)).unwrap_or_default();
            let new = if old.trim().is_empty() { text } else { format!("{}\n{}", old.trim_end_matches('\n'), text) };
            let _ = app.run("text.set", json!({"id": id, "text": new}));
        }
    }
    app.phone_draft.clear();
}

/// Das Fenster von unten (▲) mit den Funktionen fürs Handy: Reiter Folie, Schrift, Absatz, Einfügen, Vorführen,
/// darunter wenige große Knöpfe (Lias Auswahl, Entwurf „Funktionen auf dem Handy“).
pub fn sheet(app: &mut SlideApp, ui: &mut Ui) {
    use crate::phone_kit::{self as kit, Btn};
    use serde_json::Value;
    if !app.phone_sheet {
        return;
    }
    let k = kit::Kit::new(Color32::from_rgb(0xa8, 0x32, 0x4f), Color32::from_rgb(0xf7, 0xe3, 0xe8));
    let h = (ui.ctx().content_rect().height() * 0.46).clamp(250.0, 340.0);
    egui::Panel::bottom("phone_sheet").exact_size(h).frame(k.under_sheet()).show(ui, |ui| kit::sheet(ui, &k, |ui| {
        kit::swipe(ui, "deck", ui.max_rect());
        kit::begin(ui);
        if kit::grab(ui, &k) {
            app.phone_sheet = false;
        }
        let tab = kit::chips(ui, &k, "deck", &["Folie", "Schrift", "Absatz", "Einfügen", "Vorführen"]);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let ic = |icon: Icon| move |p: &egui::Painter, r: Rect, c: Color32| icons::paint(p, r, icon, c, false);
            let st = super::fmt_state(app);
            let flag = |key: &str| st.get(key).and_then(Value::as_bool).unwrap_or(false);
            match tab {
                0 => {
                    let (new, dup, layout, del) = (ic(Icon::NewSlide), ic(Icon::DuplicateSlide), ic(Icon::Layout), ic(Icon::DeleteSlide));
                    let hit = kit::tiles(ui, &k, "slide", &[(&new, "Neue Folie", true), (&dup, "Duplizieren", true), (&layout, "Layout", true), (&del, "Löschen", true)]);
                    if let Some((i, resp)) = hit {
                        match i {
                            0 => drop(app.run("slide.new", json!({}))),
                            1 => drop(app.run("slide.duplicate", json!({}))),
                            2 => kit::remember(ui, "layout", Some(resp.rect)),
                            _ => drop(app.run("slide.delete", json!({}))),
                        }
                    }
                    kit::popup(ui, "layout", |ui| super::home::layout_menu(app, ui, "slide.layout"));
                    kit::label(ui, &k, "Design");
                    let current = app.session.active().and_then(|d| d.doc.masters.first().map(|m| m.theme.name.clone())).unwrap_or_default();
                    let themes: Vec<String> = deckcraft_model::theme::builtin_themes().iter().map(|t| t.name.clone()).collect();
                    let cards: Vec<(String, String, bool, Option<Color32>)> = themes.iter().map(|n| (super::design::theme_label(n), String::new(), *n == current, None)).collect();
                    if let Some(i) = kit::cards(ui, &k, "themes", &cards) {
                        let _ = app.run("design.theme", json!({"name": themes[i]}));
                    }
                }
                1 => {
                    kit::label(ui, &k, "Schrift");
                    let font = st.get("font").and_then(Value::as_str).unwrap_or("").to_string();
                    let size = st.get("size").and_then(Value::as_f64).map(|s| crate::widgets::fmt_num(s, "")).unwrap_or_default();
                    if let Some((i, resp)) = kit::fields(ui, &k, "font", &[(font.as_str(), 3.0), (size.as_str(), 1.0)]) {
                        kit::remember(ui, if i == 0 { "font" } else { "fontsize" }, Some(resp.rect));
                    }
                    kit::popup(ui, "font", |ui| {
                        for f in super::home::font_families(app) {
                            if ui.button(&f).clicked() {
                                let _ = app.run("format.font", json!({"family": f}));
                                ui.close();
                            }
                        }
                    });
                    kit::popup(ui, "fontsize", |ui| {
                        for s in deckcraft_engine::cmd::format::SIZES.iter() {
                            if ui.button(crate::widgets::fmt_num(*s, "")).clicked() {
                                let _ = app.run("format.size", json!({"size": s}));
                                ui.close();
                            }
                        }
                    });
                    let (hl, color) = (ic(Icon::Highlight), ic(Icon::FontColor));
                    let hit = kit::buttons(
                        ui,
                        &k,
                        "font",
                        5,
                        &[
                            Btn::text("F", 20.0, "Fett", flag("bold")),
                            Btn::text("K", 20.0, "Kursiv", flag("italic")),
                            Btn::text("U", 20.0, "Unterstrichen", flag("underline")),
                            Btn::icon(&hl, "Markieren", false),
                            Btn::icon(&color, "Schriftfarbe", false),
                        ],
                    );
                    if let Some((i, resp)) = hit {
                        match i {
                            0 => drop(app.run("format.bold", json!({}))),
                            1 => drop(app.run("format.italic", json!({}))),
                            2 => drop(app.run("format.underline", json!({}))),
                            3 => kit::remember(ui, "highlight", Some(resp.rect)),
                            _ => kit::remember(ui, "fontcolor", Some(resp.rect)),
                        }
                    }
                    let sc = super::scheme(app);
                    kit::popup(ui, "highlight", |ui| {
                        if let Some(c) = crate::widgets::color_grid(ui, &sc, Some("Ohne Farbe")) {
                            let _ = app.run("format.highlight", json!({"color": c.map(|c| super::galleries::cref_param(&c))}));
                            ui.close();
                        }
                    });
                    kit::popup(ui, "fontcolor", |ui| {
                        if let Some(Some(c)) = crate::widgets::color_grid(ui, &sc, None) {
                            let _ = app.run("format.color", json!({"color": super::galleries::cref_param(&c)}));
                            ui.close();
                        }
                    });
                }
                2 => {
                    let al = st.get("align").and_then(Value::as_str).unwrap_or("").to_string();
                    kit::label(ui, &k, "Ausrichtung");
                    let (l, c, r, j) = (ic(Icon::AlignLeft), ic(Icon::AlignCenter), ic(Icon::AlignRight), ic(Icon::Justify));
                    let hit = kit::buttons(
                        ui,
                        &k,
                        "align",
                        4,
                        &[
                            Btn::icon(&l, "Linksbündig", al == "l"),
                            Btn::icon(&c, "Zentriert", al == "ctr"),
                            Btn::icon(&r, "Rechtsbündig", al == "r"),
                            Btn::icon(&j, "Blocksatz", al == "just"),
                        ],
                    );
                    if let Some((i, _)) = hit {
                        let _ = app.run(["format.alignLeft", "format.alignCenter", "format.alignRight", "format.justify"][i], json!({}));
                    }
                    kit::label(ui, &k, "Listen");
                    let (b, n) = (ic(Icon::Bullets), ic(Icon::Numbering));
                    let hit = kit::buttons(ui, &k, "lists", 4, &[Btn::icon(&b, "Aufzählung", flag("bullets")), Btn::icon(&n, "Nummerierung", flag("numbering"))]);
                    if let Some((i, _)) = hit {
                        let _ = app.run(["format.bullets", "format.numbering"][i], json!({}));
                    }
                }
                3 => {
                    let (tb, pic, shape, table) = (ic(Icon::TextBox), ic(Icon::Picture), ic(Icon::Shapes), ic(Icon::Table));
                    let hit = kit::tiles(ui, &k, "insert", &[(&tb, "Textfeld", true), (&pic, "Bild", true), (&shape, "Form", true), (&table, "Tabelle", true)]);
                    if let Some((i, resp)) = hit {
                        match i {
                            0 => drop(app.run("insert.textBox", json!({}))),
                            1 => drop(app.run("app.insertPictureDialog", json!({}))),
                            2 => kit::remember(ui, "shape", Some(resp.rect)),
                            _ => kit::remember(ui, "table", Some(resp.rect)),
                        }
                    }
                    kit::popup(ui, "shape", |ui| {
                        if let Some(p) = super::galleries::shapes_gallery(ui) {
                            app.session.set_tool(deckcraft_engine::ToolKind::Shape { preset: p.to_string() });
                            app.phone_sheet = false;
                            ui.close();
                        }
                    });
                    kit::popup(ui, "table", |ui| {
                        for (rows, cols) in [(2, 2), (3, 3), (4, 3), (5, 4)] {
                            if ui.button(format!("{rows} Zeilen × {cols} Spalten")).clicked() {
                                let _ = app.run("insert.table", json!({"rows": rows, "cols": cols}));
                                ui.close();
                            }
                        }
                    });
                }
                _ => {
                    let (start, here) = (ic(Icon::PlayFromStart), ic(Icon::PlayFromCurrent));
                    let hit = kit::tiles(ui, &k, "show", &[(&start, "Von Anfang", true), (&here, "Ab dieser Folie", true)]);
                    if let Some((i, _)) = hit {
                        let from = if i == 0 { 0 } else { app.session.active().map(|d| d.selection.slide).unwrap_or(0) };
                        app.phone_sheet = false;
                        app.start_show(from, false);
                    }
                    kit::label(ui, &k, "Übergang");
                    let kind = app
                        .session
                        .active()
                        .and_then(|d| d.doc.slides.get(d.selection.slide))
                        .and_then(|s| s.transition.as_ref().map(|t| t.kind.clone()))
                        .unwrap_or_else(|| "none".into());
                    let hit = kit::buttons(
                        ui,
                        &k,
                        "trans",
                        3,
                        &[
                            Btn::text("Keiner", 14.5, "Kein Übergang", kind == "none"),
                            Btn::text("Verblassen", 14.5, "Verblassen", kind == "fade"),
                            Btn::text("Schieben", 14.5, "Schieben", kind == "push"),
                        ],
                    );
                    if let Some((i, _)) = hit {
                        let _ = app.run("transition.set", json!({"kind": (["none", "fade", "push"][i])}));
                    }
                }
            }
        });
    }));
}

/// Die Datei-Seite (Tippen auf den Namen oben): Speichern unter, Umbenennen, Als PDF, Teilen, Drucken, Schließen.
pub fn file_page(app: &mut SlideApp, ui: &mut Ui) {
    use crate::phone_kit::{self as kit, FileAction};
    let k = kit::Kit::new(Color32::from_rgb(0xa8, 0x32, 0x4f), Color32::from_rgb(0xf7, 0xe3, 0xe8));
    let host = |app: &SlideApp, m: &str| app.phone_host.as_ref().map(|h| h(m)).unwrap_or_default();
    let place = host(app, "fileInfo");
    let (name, saved) = match app.session.active() {
        Some(d) => {
            let name = d.path.as_deref().and_then(|p| std::path::Path::new(p).file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| d.title());
            (name, if d.path.is_none() { None } else { Some(!d.is_dirty()) })
        }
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
            app.save();
            app.phone_file = false;
        }
        FileAction::Rename => {
            if dirty {
                app.save();
            }
            host(app, "rename");
        }
        FileAction::Pdf => {
            app.export_as("pdf", json!({}));
        }
        FileAction::Share => {
            if dirty {
                app.save();
            }
            host(app, "share");
        }
        FileAction::Print => {
            if let Some(doc) = app.session.active().map(|d| d.doc.clone())
                && let Some(print) = &app.phone_print
            {
                match deckcraft_engine::cmd::file::pdf_bytes(&doc, &json!({})) {
                    Ok(bytes) => print(&bytes),
                    Err(e) => app.set_status(e.to_string()),
                }
            }
        }
        FileAction::Close => {
            app.phone_file = false;
            if let Some(back) = &app.phone_back {
                back();
            }
        }
    }
}
