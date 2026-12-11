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
    let (r, resp) = ui.allocate_exact_size(vec2(head_size(ui), head_size(ui)), if enabled { Sense::click() } else { Sense::hover() });
    let k = r.width() / BUTTON;
    // In der Leiste oben: Symbole so groß wie im Schreibmodus von Text.
    let in_head = ui.ctx().data(|d| d.get_temp::<f32>(egui::Id::unique("feder-head-button"))).is_some();
    let ic = if in_head { 20.0 } else { 22.0 };
    let face = Rect::from_center_size(r.center(), vec2(38.0, 38.0) * k);
    if on {
        ui.painter().rect_filled(face, 19.0 * k, on_fill);
    } else if enabled && resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(face, 19.0 * k, t.pressed);
    }
    let c = if enabled { ink } else { t.text_disabled };
    icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(ic, ic) * k), icon, c, c);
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
    if app.session.path.is_none() {
        return "Noch nicht gespeichert";
    }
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

/// Der Seite sagen, dass sich das Dokument von hier aus geändert hat (Rückgängig, Funktionen), damit
/// der Schreibmodus seine Felder neu füllt.
fn changed(app: &WordApp) {
    if let Some(ev) = &app.services.phone_event {
        ev("feder:changed", "");
    }
}

/// Jedes Bild: der Seite sagen, ob der Schreibmodus gerade zu sehen sein soll, wo er oben beginnt
/// (in CSS-Pixeln) und welches Dokument offen ist; nur wenn sich etwas geändert hat.
pub fn write_state(app: &mut WordApp, ctx: &egui::Context) {
    let Some(ev) = &app.services.phone_event else { return };
    let show = app.phone_write && !app.phone_sheet && !app.phone_file && app.has_document();
    let css = ctx.pixels_per_point() / ctx.native_pixels_per_point().unwrap_or(1.0).max(0.1);
    let undo = crate::chrome::qat_enabled(app, "edit.undo");
    let redo = crate::chrome::qat_enabled(app, "edit.redo");
    let state = json!({
        "write": show,
        "top": (TOP_H * css).round(),
        "title": app.title_stem(),
        "saved": save_state(app),
        "undo": undo,
        "redo": redo,
        "doc": format!("{}|{}", app.session.path.as_deref().map(|p| p.display().to_string()).unwrap_or_default(), app.title_stem()),
    })
    .to_string();
    if state != app.phone_write_sent {
        // Das Fenster mit allen Funktionen wurde geschlossen: es kann etwas geändert haben.
        let was_covered = app.phone_write_sent.contains("\"write\":false");
        ev("feder:write", &state);
        if show && was_covered {
            ev("feder:changed", "");
        }
        app.phone_write_sent = state;
    }
}

/// Die Leiste oben: Zurück, Name des Dokuments mit Speicherstand, Speichern, Rückgängig, Wiederholen, ⋮.
pub fn top_bar(app: &mut WordApp, ui: &mut Ui) {
    let z = css_per_point(ui.ctx());
    let top_h = 56.0 / z;
    let bs = 46.0 / z;
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique("feder-head-button"), bs));
    egui::Panel::top("phone_top").exact_size(top_h).frame(egui::Frame::NONE).show(ui, |ui| {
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
            ui.add_space(6.0 / z);
            let title_w = (ui.available_width() - 4.0 * bs - 4.0).max(40.0);
            let title = app.title_stem();
            let state = save_state(app);
            // Name und Speicherstand; Antippen öffnet die Datei-Seite.
            // Name und Stand senkrecht mittig in der Leiste, wie im Schreibmodus von Text.
            let (name_rect, _) = ui.allocate_exact_size(vec2(title_w, top_h), Sense::hover());
            let line = |text: String, font: egui::FontId, color: egui::Color32| {
                let mut job = egui::text::LayoutJob::simple_singleline(text, font, color);
                job.wrap = egui::text::TextWrapping::truncate_at_width(title_w);
                ui.painter().layout_job(job)
            };
            let g1 = line(title, crate::theme::semibold(19.0 / z), t.text);
            let g2 = line(state.to_string(), egui::FontId::proportional(13.0 / z), t.text_dim);
            let y = name_rect.center().y - (g1.size().y + 1.0 / z + g2.size().y) / 2.0;
            let h1 = g1.size().y;
            ui.painter().galley(egui::pos2(name_rect.left(), y), g1, t.text);
            ui.painter().galley(egui::pos2(name_rect.left(), y + h1 + 1.0 / z), g2, t.text_dim);
            if ui.interact(name_rect, egui::Id::new("phone_title"), Sense::click()).clicked() {
                app.phone_file = true;
                app.phone_sheet = false;
            }
            // Schreiben ↔ Lesen: im Schreibmodus legt die Seite ihre Eingabefelder über das Dokument.
            let (icon, tip) = if app.phone_write { ("readMode", "Lesen") } else { ("pencil", "Schreiben") };
            if icon_button(ui, icon, tip, app.has_document(), false, t.icon, pressed) {
                app.phone_write = !app.phone_write;
            }
            // Speichern: ein neues Dokument fragt einmal nach dem Ort, danach speichert es von selbst.
            if icon_button(ui, crate::widgets::command_icon("file.save"), "Speichern", app.has_document(), false, t.icon, pressed) {
                if let Some(hint) = &app.services.phone_save {
                    hint();
                }
                let _ = app.run("file.save", json!({}));
            }
            let undo = crate::chrome::qat_enabled(app, "edit.undo");
            if icon_button(ui, "undo", "Rückgängig", undo, false, t.icon, pressed) {
                let _ = app.run("edit.undo", json!({}));
                changed(app);
            }
            let redo = crate::chrome::qat_enabled(app, "edit.redo");
            if icon_button(ui, "redo", "Wiederholen", redo, false, t.icon, pressed) {
                let _ = app.run("edit.redo", json!({}));
                changed(app);
            }
        });
    });
    ui.ctx().data_mut(|d| d.remove_temp::<f32>(egui::Id::unique("feder-head-button")));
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

/// Das Fenster von unten (▲) mit den Funktionen fürs Handy: Reiter Schrift, Absatz, Einfügen, Seite, Prüfen,
/// darunter wenige große Knöpfe (Lias Auswahl, Entwurf „Funktionen auf dem Handy“).
pub fn sheet(app: &mut WordApp, ui: &mut Ui) {
    use crate::phone_kit::{self as kit, Btn};
    if !app.phone_sheet {
        return;
    }
    let k = kit::Kit::new(crate::theme::APP_COLOR, egui::Color32::from_rgb(0xdc, 0xec, 0xec));
    let h = (ui.ctx().content_rect().height() * 0.46).clamp(250.0, 340.0);
    egui::Panel::bottom("phone_sheet")
        .exact_size(h)
        .frame(k.under_sheet())
        .show(ui, |ui| kit::sheet(ui, &k, |ui| {
            kit::swipe(ui, "text", ui.max_rect());
            kit::begin(ui);
            if kit::grab(ui, &k) {
                app.phone_sheet = false;
            }
            let tab = kit::chips(ui, &k, "text", &["Schrift", "Absatz", "Einfügen", "Seite", "Prüfen"]);
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                let ic = |name: &'static str| move |p: &egui::Painter, r: Rect, c: egui::Color32| icons::paint(p, r, name, c, c);
                let st = app.session.run("format.state", &json!({})).unwrap_or_default();
                let flag = |key: &str| st.get(key).and_then(Value::as_bool).unwrap_or(false);
                match tab {
                    0 => {
                        kit::label(ui, &k, "Schrift");
                        let font = st.get("font").and_then(Value::as_str).unwrap_or("").to_string();
                        let font = app.previews.font_shown(&font);
                        let size = st.get("size").and_then(Value::as_f64).map(|s| if s.fract() == 0.0 { format!("{s:.0}") } else { format!("{s}") }).unwrap_or_default();
                        let fields = kit::fields(ui, &k, "font", &[(font.as_str(), 3.0), (size.as_str(), 1.0)]);
                        if let Some((i, resp)) = fields {
                            ui.data_mut(|d| d.insert_temp(egui::Id::new("feder-phone-font-field"), (i, resp.rect)));
                        }
                        // Die Listen öffnen sich unter dem angetippten Feld.
                        font_lists(app, ui);
                        let (hl, color) = (ic("highlight"), ic("fontcolor"));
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
                        let mut menu = None;
                        if let Some((i, resp)) = hit {
                            match i {
                                0 => drop(app.run("format.bold", json!({}))),
                                1 => drop(app.run("format.italic", json!({}))),
                                2 => drop(app.run("format.underline", json!({}))),
                                _ => menu = Some((i, resp)),
                            }
                        }
                        color_menus(app, ui, menu);
                        kit::label(ui, &k, "Formatvorlagen");
                        let current = st.get("style").and_then(Value::as_str).unwrap_or("Normal").to_string();
                        let styles: Vec<(String, String)> =
                            app.session.doc.styles.gallery().iter().take(8).map(|s| (s.id.clone(), crate::i18n::style_name(s))).collect();
                        let cards: Vec<(String, String, bool, Option<egui::Color32>)> =
                            styles.iter().map(|(id, name)| (name.clone(), String::new(), *id == current, None)).collect();
                        if let Some(i) = kit::cards(ui, &k, "styles", &cards) {
                            let _ = app.run("para.style", json!({"style": styles[i].0}));
                        }
                    }
                    1 => {
                        let rp = app.session.doc.para_at(&app.session.sel.focus).map(|_| wordcraft_engine::cmd::para::selection_para(&app.session));
                        let lists = wordcraft_engine::cmd::para::list_buttons(&app.session.doc, rp.as_ref().and_then(|r| r.numbering));
                        use wordcraft_doc::Align as A;
                        let align = rp.as_ref().map(|r| r.align.visual(r.bidi)).unwrap_or_default();
                        kit::label(ui, &k, "Ausrichtung");
                        let (l, c, r, j) = (ic("alignLeft"), ic("alignCenter"), ic("alignRight"), ic("justify"));
                        let hit = kit::buttons(
                            ui,
                            &k,
                            "align",
                            4,
                            &[
                                Btn::icon(&l, "Linksbündig", align == A::Left),
                                Btn::icon(&c, "Zentriert", align == A::Center),
                                Btn::icon(&r, "Rechtsbündig", align == A::Right),
                                Btn::icon(&j, "Blocksatz", matches!(align, A::Justify | A::Distribute)),
                            ],
                        );
                        if let Some((i, _)) = hit {
                            let _ = app.run(["para.alignLeft", "para.alignCenter", "para.alignRight", "para.justify"][i], json!({}));
                        }
                        kit::label(ui, &k, "Listen und Einzug");
                        let (b, n, o, ind, sp) = (ic("bullets"), ic("numbering"), ic("outdent"), ic("indent"), ic("lineSpacing"));
                        let hit = kit::buttons(
                            ui,
                            &k,
                            "lists",
                            5,
                            &[
                                Btn::icon(&b, "Aufzählung", lists.bullets),
                                Btn::icon(&n, "Nummerierung", lists.numbering),
                                Btn::icon(&o, "Einzug verkleinern", false),
                                Btn::icon(&ind, "Einzug vergrößern", false),
                                Btn::icon(&sp, "Zeilenabstand", false),
                            ],
                        );
                        let mut spacing = None;
                        if let Some((i, resp)) = hit {
                            match i {
                                0 => drop(app.run("para.bullets", json!({}))),
                                1 => drop(app.run("para.numbering", json!({}))),
                                2 => drop(app.run("para.outdent", json!({}))),
                                3 => drop(app.run("para.indent", json!({}))),
                                _ => spacing = Some(resp),
                            }
                        }
                        crate::phone_kit::remember(ui, "spacing", spacing.map(|r| r.rect));
                        crate::phone_kit::popup(ui, "spacing", |ui| {
                            for v in [1.0, 1.15, 1.5, 2.0, 2.5, 3.0] {
                                if ui.button(format!("{v}")).clicked() {
                                    let _ = app.run("para.lineSpacing", json!({"value": v}));
                                    ui.close();
                                }
                            }
                        });
                    }
                    2 => {
                        let (pic, table, brk) = (ic("picture"), ic("table"), ic("pageBreak"));
                        let hit = kit::tiles(ui, &k, "insert", &[(&pic, "Bild", true), (&table, "Tabelle", true), (&brk, "Seitenumbruch", true)]);
                        let mut table_at = None;
                        if let Some((i, resp)) = hit {
                            match i {
                                0 => drop(app.run("insert.picture", json!({}))),
                                1 => table_at = Some(resp.rect),
                                _ => drop(app.run("insert.pageBreak", json!({}))),
                            }
                        }
                        crate::phone_kit::remember(ui, "table", table_at);
                        crate::phone_kit::popup(ui, "table", |ui| {
                            for (rows, cols) in [(2, 2), (3, 3), (4, 3), (5, 4), (8, 5)] {
                                if ui.button(format!("{rows} Zeilen × {cols} Spalten")).clicked() {
                                    let _ = app.run("insert.table", json!({"rows": rows, "cols": cols}));
                                    ui.close();
                                }
                            }
                        });
                    }
                    3 => {
                        let (m, o, s) = (ic("margins"), ic("orientation"), ic("size"));
                        let hit = kit::tiles(ui, &k, "page", &[(&m, "Seitenränder", true), (&o, "Hoch / Quer", true), (&s, "Papiergröße", true)]);
                        if let Some((i, resp)) = hit {
                            crate::phone_kit::remember(ui, ["margins", "orientation", "size"][i], Some(resp.rect));
                        }
                        crate::phone_kit::popup(ui, "margins", |ui| crate::ribbon::phone_margins(ui, app));
                        crate::phone_kit::popup(ui, "orientation", |ui| crate::ribbon::phone_orientation(ui, app));
                        crate::phone_kit::popup(ui, "size", |ui| crate::ribbon::phone_size(ui, app));
                    }
                    _ => {
                        let (sp, wc, f, r) = (ic("spelling"), ic("wordCount"), ic("find"), ic("replace"));
                        let hit = kit::tiles(
                            ui,
                            &k,
                            "review",
                            &[(&sp, "Rechtschreibung", true), (&wc, "Wörter zählen", true), (&f, "Suchen", true), (&r, "Ersetzen", true)],
                        );
                        if let Some((i, _)) = hit {
                            app.phone_sheet = false;
                            let _ = match i {
                                0 => app.run("review.spelling", json!({})),
                                1 => app.run("ui.dialog", json!({"name": "wordCount"})),
                                2 => app.run("edit.find", json!({})),
                                _ => app.run("ui.dialog", json!({"name": "replace"})),
                            };
                        }
                    }
                }
            });
        }));
}

/// Die Listen der Schriftarten und Größen unter ihren Feldern.
fn font_lists(app: &mut WordApp, ui: &mut Ui) {
    let key = egui::Id::new("feder-phone-font-field");
    if let Some((i, rect)) = ui.data(|d| d.get_temp::<(usize, Rect)>(key)) {
        ui.data_mut(|d| d.remove::<(usize, Rect)>(key));
        crate::phone_kit::remember(ui, if i == 0 { "font" } else { "fontsize" }, Some(rect));
    }
    crate::phone_kit::popup(ui, "font", |ui| {
        for f in app.previews.families() {
            if ui.button(&f).clicked() {
                let f = app.previews.font_stored(&f);
                let _ = app.run("format.font", json!({"name": f}));
                ui.close();
            }
        }
    });
    crate::phone_kit::popup(ui, "fontsize", |ui| {
        for s in wordcraft_engine::cmd::format::SIZES {
            let label = if s.fract() == 0.0 { format!("{s:.0}") } else { s.to_string() };
            if ui.button(label).clicked() {
                let _ = app.run("format.size", json!({"size": s}));
                ui.close();
            }
        }
    });
}

/// Markieren- und Schriftfarbe: die Farbfelder unter ihrem Knopf.
fn color_menus(app: &mut WordApp, ui: &mut Ui, hit: Option<(usize, egui::Response)>) {
    if let Some((i, resp)) = hit {
        crate::phone_kit::remember(ui, if i == 3 { "highlight" } else { "fontcolor" }, Some(resp.rect));
    }
    crate::phone_kit::popup(ui, "highlight", |ui| crate::mini_toolbar::highlight_menu(ui, app));
    crate::phone_kit::popup(ui, "fontcolor", |ui| {
        if ui.button("Automatisch").clicked() {
            let _ = app.run("format.color", json!({"color": "auto"}));
            ui.close();
        }
        let theme = app.session.doc.settings.theme_colors.clone();
        crate::colors::menu(ui, app, &theme, crate::colors::Target::cmd("format.color").remember(crate::colors::Remember::FontColor));
    });
}

/// Die Datei-Seite (Tippen auf den Namen oben): Speichern unter, Umbenennen, Als PDF, Teilen, Drucken, Schließen.
pub fn file_page(app: &mut WordApp, ui: &mut Ui) {
    use crate::phone_kit::{self as kit, FileAction};
    let k = kit::Kit::new(crate::theme::APP_COLOR, egui::Color32::from_rgb(0xdc, 0xec, 0xec));
    let host = |app: &WordApp, m: &str| app.services.phone_host.as_ref().map(|h| h(m)).unwrap_or_default();
    let place = host(app, "fileInfo");
    let name = app.session.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| app.title_stem());
    let saved = if app.session.path.is_none() { None } else { Some(!app.session.dirty) };
    let mut action = None;
    egui::CentralPanel::default().frame(egui::Frame::NONE).show(ui, |ui| {
        let band = |p: &egui::Painter, r: Rect| crate::theme::paint_band(p, r, 0.0, 1.0);
        action = kit::file_page(ui, &k, &band, TOP_H, &name, &place, saved, true);
    });
    let Some(action) = action else { return };
    match action {
        FileAction::Back => app.phone_file = false,
        FileAction::SaveAs => {
            host(app, "saveAsNext");
            let _ = app.run("file.save", json!({}));
            app.phone_file = false;
        }
        FileAction::Rename => {
            if app.session.dirty {
                let _ = app.run("file.save", json!({}));
            }
            host(app, "rename");
        }
        FileAction::Pdf => drop(app.run("file.exportPdf", json!({}))),
        FileAction::Share => {
            if app.session.dirty {
                let _ = app.run("file.save", json!({}));
            }
            host(app, "share");
        }
        FileAction::Print => drop(app.run("file.printPdf", json!({}))),
        FileAction::Close => {
            app.phone_file = false;
            if let Some(back) = &app.services.phone_back {
                back();
            }
        }
    }
}

/// Feder auf dem Handy: über markiertem Text die Leiste Kopieren, Ausschneiden, Einfügen, Alles (wie in anderen
/// Handy-Apps). `sel` ist der sichtbare Teil der Markierung, `clip` die Fläche des Dokuments.
pub fn selection_bar(app: &mut WordApp, ctx: &egui::Context, sel: Rect, clip: Rect) {
    if app.phone_sheet || app.phone_file {
        return;
    }
    const H: f32 = 40.0;
    // Nur der sichtbare Teil zählt: die Fläche des Dokuments kann breiter sein als der Bildschirm.
    let clip = clip.intersect(ctx.content_rect());
    let items: [(&str, &str); 4] = [("Kopieren", "edit.copy"), ("Ausschneiden", "edit.cut"), ("Einfügen", "edit.paste"), ("Alles", "select.all")];
    let font = egui::FontId::proportional(13.0);
    let widths: Vec<f32> = items.iter().map(|(label, _)| ctx.fonts_mut(|f| f.layout_no_wrap(label.to_string(), font.clone(), egui::Color32::WHITE).size().x) + 16.0).collect();
    let w: f32 = widths.iter().sum::<f32>() + 8.0;
    let x = (sel.center().x - w / 2.0).clamp(clip.left() + 6.0, (clip.right() - w - 6.0).max(clip.left() + 6.0));
    let mut y = sel.top() - H - 10.0;
    if y < clip.top() + 4.0 {
        y = (sel.bottom() + 10.0).min(clip.bottom() - H - 4.0);
    }
    let rect = Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, H));
    let mut hit = None;
    egui::Area::new(egui::Id::unique("feder-phone-selection-bar")).order(egui::Order::Foreground).fixed_pos(rect.min).show(ctx, |ui| {
        let p = ui.painter();
        p.rect_filled(rect.translate(egui::vec2(0.0, 2.0)), 20.0, egui::Color32::from_black_alpha(40));
        p.rect_filled(rect, 20.0, egui::Color32::from_rgb(0x26, 0x33, 0x35));
        ui.allocate_rect(rect, egui::Sense::hover());
        let mut left = rect.left() + 4.0;
        for (i, ((label, id), w)) in items.iter().zip(&widths).enumerate() {
            let r = Rect::from_min_size(egui::pos2(left, rect.top()), egui::vec2(*w, H));
            left += w;
            let resp = ui.interact(r, egui::Id::unique(("feder-phone-selection-bar", i)), egui::Sense::click());
            if resp.is_pointer_button_down_on() {
                ui.painter().rect_filled(r.shrink(3.0), 16.0, egui::Color32::from_white_alpha(30));
            }
            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, *label, font.clone(), egui::Color32::WHITE);
            let label = *label;
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
            if resp.clicked() {
                hit = Some(*id);
            }
        }
    });
    let Some(id) = hit else { return };
    if id == "edit.paste" {
        // Den Text der Android-Zwischenablage holen (der Browser darf sie nicht lesen).
        let text = app.services.phone_host.as_ref().map(|h| h("clipboardText")).unwrap_or_default();
        let params = if text.is_empty() { json!({}) } else { json!({ "text": text }) };
        let _ = app.run(id, params);
    } else {
        let _ = app.run(id, json!({}));
    }
}
