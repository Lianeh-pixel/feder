use super::arrange::arrange_menu;
use super::galleries::{cref_param, effects_menu, outline_menu, quick_styles, shapes_gallery, smartart_gallery};
use super::{
    Color32, CornerRadius, Icon, Rect, Sense, SlideApp, Stroke, Tokens, Ui, Value, big, big_button, big_button_ex, color_split, dropdown, enabled,
    fmt_state, icon_toggle, json, pos2, rows, run, scheme, small, small_button, small_button_ex, small_button_named, toggle, vec2, widgets,
};

// ---------- Home ----------

fn clipboard_group(app: &mut SlideApp, ui: &mut Ui) {
    crate::widgets::group_t(ui, "Zwischenablage", |ui| {
        let (main, arrow) = big_button_ex(ui, Icon::Paste, "Einfügen", enabled(app, "edit.paste"), true, false);
        if main.on_hover_text("Einfügen (⌘V)").clicked() {
            run(app, "edit.paste", json!({}));
        }
        if let Some(a) = arrow {
            egui::Popup::menu(&a).show(|ui| {
                if ui.button("Einfügen").clicked() {
                    run(app, "edit.paste", json!({}));
                }
                if ui.button("Einfügen und Formatierung anpassen").clicked() {
                    run(app, "edit.pasteText", json!({}));
                }
                if ui.button("Inhalte einfügen…").clicked() {
                    run(app, "app.pasteSpecial", json!({}));
                }
                if ui.button("Formatierung einfügen").clicked() {
                    run(app, "format.painterApply", json!({}));
                }
            });
        }
        crate::widgets::stack(ui, |ui| {
            small(app, ui, Icon::Cut, "Ausschneiden", "edit.cut", json!({}));
            small(app, ui, Icon::Copy, "Kopieren", "edit.copy", json!({}));
            let on = app.session.painter.is_some();
            let en = enabled(app, "format.painter");
            let r = small_button(ui, Icon::FormatPainter, "Format", en, on).on_hover_text("Format übertragen (Doppelklick hält es aktiv)");
            if r.double_clicked() {
                run(app, "format.painter", json!({"sticky": true}));
            } else if r.clicked() {
                if on {
                    app.session.painter = None;
                } else {
                    run(app, "format.painter", json!({}));
                }
            }
        });
    });
}

pub(super) fn layout_menu(app: &mut SlideApp, ui: &mut Ui, cmd: &str) {
    let layouts: Vec<(String, deckcraft_model::LayoutId)> = app
        .session
        .active()
        .and_then(|d| d.doc.masters.first().map(|m| m.layouts.iter().map(|l| (l.name.clone(), l.id)).collect()))
        .unwrap_or_default();
    egui::Grid::new(("layouts", cmd)).spacing(vec2(6.0, 6.0)).show(ui, |ui| {
        for (k, (name, id)) in layouts.iter().enumerate() {
            let idx = app.session.active().and_then(|d| d.doc.masters.first().and_then(|m| m.layouts.iter().position(|l| l.id == *id)));
            let resp = ui.vertical(|ui| {
                let (rect, resp) = ui.allocate_exact_size(vec2(96.0, 54.0), Sense::click());
                if let (Some(d), Some(li)) = (app.session.active(), idx) {
                    let img = deckcraft_render::render_layout(
                        &d.doc,
                        0,
                        Some(li),
                        &deckcraft_render::RenderOpts {
                            scale: 192.0 / d.doc.slide_size.width.max(1.0),
                            edit: true,
                            size: Some((192, 108)),
                            ..Default::default()
                        },
                    );
                    let tex = crate::textures::upload_editor(ui.ctx(), format!("layout-{li}"), crate::textures::to_color_image(&img, false));
                    let at = crate::textures::device_pixel_rect(rect, ui.ctx().pixels_per_point());
                    ui.painter().image(tex.id(), at, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                }
                let t = Tokens::of(ui);
                ui.painter().rect_stroke(
                    rect,
                    CornerRadius::ZERO,
                    Stroke::new(if resp.hovered() { 2.0 } else { 1.0 }, if resp.hovered() { t.accent } else { t.border }),
                    egui::StrokeKind::Outside,
                );
                ui.add_sized(vec2(96.0, 14.0), egui::Label::new(egui::RichText::new(name).size(10.5)).truncate());
                resp
            });
            if resp.inner.clicked() {
                run(app, cmd, json!({"layout": id.0}));
                ui.close();
            }
            if k % 4 == 3 {
                ui.end_row();
            }
        }
    });
}

/// Render the Home Slides group: New Slide, Layout, Reset, and Section controls.
fn slides_group(app: &mut SlideApp, ui: &mut Ui) {
    crate::widgets::group_t(ui, "Folien", |ui| {
        let (main, arrow) = big_button_ex(ui, Icon::NewSlide, "Neue\nFolie", enabled(app, "slide.new"), true, false);
        if main.on_hover_text("Neue Folie (⇧⌘N)").clicked() {
            run(app, "slide.new", json!({}));
        }
        if let Some(a) = arrow {
            egui::Popup::menu(&a).width(420.0).show(|ui| new_slide_menu(app, ui));
        }
        crate::widgets::stack(ui, |ui| {
            let (main, arrow) = small_button_ex(ui, Icon::Layout, "Layout", enabled(app, "slide.layout"), false, true);
            if let Some(arrow) = arrow {
                widgets::split_menu(&main, &arrow, |ui| layout_menu(app, ui, "slide.layout"));
            }
            small(app, ui, Icon::ResetSlide, "Zurücksetzen", "slide.reset", json!({}));
            let (main, arrow) = small_button_ex(ui, Icon::Section, "Abschnitt", enabled(app, "section.add"), false, true);
            if let Some(arrow) = arrow {
                widgets::split_menu(&main, &arrow, |ui| section_menu(app, ui));
            }
        });
    });
}

/// The New Slide button's menu: layouts, duplication, outline import and slide reuse.
fn new_slide_menu(app: &mut SlideApp, ui: &mut Ui) {
    layout_menu(app, ui, "slide.new");
    ui.separator();
    if ui.button("Ausgewählte Folien duplizieren").clicked() {
        run(app, "slide.duplicate", json!({}));
    }
    if ui.button("Folien aus Gliederung…").clicked() {
        app.dialog = Some(crate::dialogs::Dialog::new("outline"));
    }
    let desktop = app.services.pick_open.is_some();
    for (label, keep) in [("Folien wiederverwenden…", false), ("Folien wiederverwenden (Ursprüngliche Formatierung beibehalten)…", true)] {
        let r = ui.add_enabled(desktop, egui::Button::new(label));
        if r.clicked() {
            run(app, "app.reuseSlidesDialog", json!({"keepFormatting": keep}));
        }
        r.on_disabled_hover_text("Zum Auswählen einer Präsentation zur Wiederverwendung wird die Desktop-App benötigt");
    }
}

/// The Section split button's menu.
fn section_menu(app: &mut SlideApp, ui: &mut Ui) {
    if ui.button("Abschnitt hinzufügen").clicked() {
        run(app, "section.add", json!({}));
    }
    if ui.button("Alle Abschnitte entfernen").clicked() {
        run(app, "section.removeAll", json!({}));
    }
}

pub fn font_families(app: &SlideApp) -> Vec<String> {
    let mut v = vec![];
    if let Some(m) = app.session.active().and_then(|d| d.doc.masters.first()) {
        v.push(m.theme.fonts.major.latin.clone());
        v.push(m.theme.fonts.minor.latin.clone());
    }
    v.extend(deckcraft_fonts::FontDb::global().families());
    v.dedup();
    v
}

fn font_group(app: &mut SlideApp, ui: &mut Ui, st: &Value) {
    let en = enabled(app, "format.bold");
    crate::widgets::group_t(ui, "Schriftart", |ui| {
        // Feder: two roomy rows (taller boxes, larger buttons) fill the group's height.
        let was_roomy = widgets::set_roomy(ui, !app.phone);
        rows(ui, |ui| {
            if !app.phone {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.add_space(1.0);
            }
            crate::widgets::row(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 3.0 + widgets::roomy_gap(ui);
                let font = st.get("font").and_then(Value::as_str).unwrap_or("").to_string();
                let size = st.get("size").and_then(Value::as_f64);
                let fams = font_families(app);
                let theme_fonts: Vec<String> = fams.iter().take(2).cloned().collect();
                let theme_n = theme_fonts.len();
                let row_label = |k: usize| {
                    let f = fams.get(k).cloned().unwrap_or_default();
                    if k == 0 && theme_n == 2 {
                        format!("{f} (Überschriften)")
                    } else if k == 1 && theme_n == 2 {
                        format!("{f} (Textkörper)")
                    } else {
                        f
                    }
                };
                // Feder: type a name, the list suggests the matching fonts (Enter takes the first).
                let t = crate::theme::Tokens::of(ui);
                let roomy = widgets::roomy(ui);
                let look = crate::font_box::FontBoxLook {
                    size: if roomy { egui::vec2(180.0, 29.0) } else { egui::vec2(150.0, 22.0) },
                    fill: t.field_bg,
                    border: t.border,
                    border_hover: t.text_faint,
                    text: t.text,
                    faint: t.text_dim,
                    font: crate::theme::font(if roomy { 13.0 } else { 12.0 }),
                };
                if let Some(f) = crate::font_box::font_box(ui, "folie_font", "Schriftart", &font, &fams, &row_label, en, &look) {
                    run(app, "format.font", json!({"family": f}));
                }
                widgets::note_roomy_item(ui);
                let size_text = size.map(|s| widgets::fmt_num(s, "")).unwrap_or_default();
                dropdown(ui, "Schriftgröße", &size_text, 52.0, en, |ui| {
                    for s in deckcraft_engine::cmd::format::SIZES.iter() {
                        if ui.button(widgets::fmt_num(*s, "")).clicked() {
                            run(app, "format.size", json!({"size": s}));
                            ui.close();
                        }
                    }
                });
                // Feder auf dem Handy: nur Schriftart, Größe, Fett, Kursiv, Unterstrichen,
                // Markieren und Farbe (wie in Feder Text).
                if !app.phone {
                    toggle(app, ui, Icon::FontGrow, "Schriftgrad erhöhen", "format.grow", false);
                    toggle(app, ui, Icon::FontShrink, "Schriftgrad verringern", "format.shrink", false);
                    toggle(app, ui, Icon::ClearFormatting, "Alle Formatierungen löschen", "format.clear", false);
                }
            });
            ui.add_space(3.0);
            crate::widgets::row(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 1.0 + widgets::roomy_gap(ui);
                let b = |k: &str| st.get(k).and_then(Value::as_bool).unwrap_or(false);
                toggle(app, ui, Icon::Bold, "Bold", "format.bold", b("bold"));
                toggle(app, ui, Icon::Italic, "Kursiv", "format.italic", b("italic"));
                toggle(app, ui, Icon::Underline, "Unterstreichen", "format.underline", b("underline"));
                if !app.phone {
                    toggle(app, ui, Icon::Strikethrough, "Durchstreichen", "format.strikethrough", b("strike"));
                    toggle(app, ui, Icon::Superscript, "Hochgestellt", "format.superscript", b("superscript"));
                    toggle(app, ui, Icon::Subscript, "Tiefgestellt", "format.subscript", b("subscript"));
                    let r = icon_toggle(ui, Icon::CharSpacing, "Zeichenabstand", en, false);
                    egui::Popup::menu(&r).show(|ui| {
                        for (label, pt) in [("Sehr eng", -3.0), ("Eng", -1.5), ("Normal", 0.0), ("Weit", 3.0), ("Sehr weit", 6.0)] {
                            if ui.button(label).clicked() {
                                run(app, "format.spacing", json!({"pt": pt}));
                            }
                        }
                    });
                    let r = icon_toggle(ui, Icon::ChangeCase, "Groß-/Kleinschreibung ändern", en, false);
                    egui::Popup::menu(&r).show(|ui| {
                        for (label, mode) in [
                            ("Nur erstes Wort groß.", "sentence"),
                            ("lowercase", "lower"),
                            ("GROSSBUCHSTABEN", "upper"),
                            ("Jedes Wort großschreiben", "title"),
                            ("tOGGLE cASE", "toggle"),
                        ] {
                            if ui.button(label).clicked() {
                                run(app, "format.case", json!({"mode": mode}));
                            }
                        }
                    });
                }
                let sc = scheme(app);
                let (m, a) = color_split(ui, Icon::Highlight, "Texthervorhebungsfarbe", Color32::from_rgb(255, 230, 0), en);
                if m.clicked() {
                    run(app, "format.highlight", json!({"color": "#FFFF00"}));
                }
                widgets::color_popup(&a).show(|ui| {
                    if let Some(c) = widgets::color_grid(ui, &sc, Some("Ohne Farbe")) {
                        run(app, "format.highlight", json!({"color": c.map(|c| serde_json::to_value(cref_param(&c)).unwrap_or_default())}));
                    }
                });
                let (m, a) = color_split(ui, Icon::FontColor, "Schriftfarbe", Color32::from_rgb(0xD8, 0x3F, 0x3F), en);
                if m.clicked() {
                    run(app, "format.color", json!({"color": "#C00000"}));
                }
                widgets::color_popup(&a).show(|ui| {
                    if let Some(Some(c)) = widgets::color_grid(ui, &sc, None) {
                        run(app, "format.color", json!({"color": cref_param(&c)}));
                    }
                });
                widgets::note_roomy_item(ui);
                if !app.phone && ui.add_enabled(en, egui::Button::new("Schriftart…").min_size(vec2(52.0, 29.0))).on_hover_text("Schriftart").clicked()
                {
                    run(app, "format.fontDialog", json!({}));
                }
            });
        });
        widgets::set_roomy(ui, was_roomy);
    });
}

/// Render paragraph formatting controls using the current paragraph state.
fn paragraph_group(app: &mut SlideApp, ui: &mut Ui, st: &Value) {
    let en = enabled(app, "format.bullets");
    crate::widgets::group_t(ui, "Absatz", |ui| {
        // Feder: roomy like Schriftart, so the two rows fill the group's height.
        let was_roomy = widgets::set_roomy(ui, !app.phone);
        rows(ui, |ui| {
            if !app.phone {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.add_space(1.0);
            }
            crate::widgets::row(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 1.0 + widgets::roomy_gap(ui);
                let b = |k: &str| st.get(k).and_then(Value::as_bool).unwrap_or(false);
                let (m, a) = small_button_named(ui, Icon::Bullets, "", "Aufzählungszeichen", en, b("bullets"), true);
                if m.on_hover_text("Aufzählungszeichen").clicked() {
                    run(app, "format.bullets", json!({}));
                }
                if let Some(a) = a {
                    egui::Popup::menu(&a).show(|ui| {
                        if ui.button("Keine").clicked() {
                            run(app, "format.bullets", json!({"on": false}));
                        }
                        for ch in ["•", "○", "■", "□", "◆", "➢", "✓", "–", "★"] {
                            if ui.button(egui::RichText::new(format!("{ch}  Bullet")).size(14.0)).clicked() {
                                run(app, "format.bullets", json!({"on": true, "char": ch}));
                            }
                        }
                        ui.separator();
                        if ui.button("Aufzählungszeichen und Nummerierung…").clicked() {
                            let mut dlg = crate::dialogs::Dialog::new("bullets");
                            dlg.fields.insert("tab".into(), "bulleted".into());
                            app.dialog = Some(dlg);
                        }
                    });
                }
                let (m, a) = small_button_named(ui, Icon::Numbering, "", "Nummerierung", en, b("numbering"), true);
                if m.on_hover_text("Nummerierung").clicked() {
                    run(app, "format.numbering", json!({}));
                }
                if let Some(a) = a {
                    egui::Popup::menu(&a).show(|ui| {
                        if ui.button("Keine").clicked() {
                            run(app, "format.numbering", json!({"on": false}));
                        }
                        for (label, sch) in [
                            ("1. 2. 3.", "arabicPeriod"),
                            ("1) 2) 3)", "arabicParenR"),
                            ("I. II. III.", "romanUcPeriod"),
                            ("i. ii. iii.", "romanLcPeriod"),
                            ("A. B. C.", "alphaUcPeriod"),
                            ("a) b) c)", "alphaLcParenR"),
                            ("a. b. c.", "alphaLcPeriod"),
                        ] {
                            if ui.button(label).clicked() {
                                run(app, "format.numbering", json!({"on": true, "scheme": sch}));
                            }
                        }
                        ui.separator();
                        if ui.button("Aufzählungszeichen und Nummerierung…").clicked() {
                            let mut dlg = crate::dialogs::Dialog::new("bullets");
                            dlg.fields.insert("tab".into(), "numbered".into());
                            app.dialog = Some(dlg);
                        }
                    });
                }
                toggle(app, ui, Icon::DecreaseIndent, "Listenebene verringern", "format.outdent", false);
                toggle(app, ui, Icon::IncreaseIndent, "Listenebene erhöhen", "format.indent", false);
                let r = icon_toggle(ui, Icon::LineSpacing, "Zeilenabstand", en, false);
                egui::Popup::menu(&r).show(|ui| line_spacing_menu(app, ui));
                let r = icon_toggle(ui, Icon::Columns, "Spalten", en, false);
                egui::Popup::menu(&r).show(|ui| {
                    for n in 1..=3 {
                        if ui.button(format!("{n} Column{}", if n > 1 { "s" } else { "" })).clicked() {
                            run(app, "format.columns", json!({"count": n, "spacing": 18}));
                        }
                    }
                    if ui.button("Weitere Spalten…").clicked() {
                        run(app, "format.columns", json!({}));
                    }
                });
            });
            ui.add_space(3.0);
            crate::widgets::row(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 1.0 + widgets::roomy_gap(ui);
                let al = st.get("align").and_then(Value::as_str).unwrap_or("");
                toggle(app, ui, Icon::AlignLeft, "Linksbündig", "format.alignLeft", al == "l");
                toggle(app, ui, Icon::AlignCenter, "Center", "format.alignCenter", al == "ctr");
                toggle(app, ui, Icon::AlignRight, "Rechtsbündig", "format.alignRight", al == "r");
                toggle(app, ui, Icon::Justify, "Blocksatz", "format.justify", al == "just");
                let r = icon_toggle(ui, Icon::TextDirection, "Textrichtung", en, false);
                egui::Popup::menu(&r).show(|ui| {
                    for (l, d) in [
                        ("Horizontal", "horizontal"),
                        ("Gesamten Text um 90° drehen", "rotate90"),
                        ("Gesamten Text um 270° drehen", "rotate270"),
                        ("Gestapelt", "stacked"),
                    ] {
                        if ui.button(l).clicked() {
                            run(app, "format.direction", json!({"dir": d}));
                        }
                    }
                });
                let r = icon_toggle(ui, Icon::AlignText, "Text ausrichten", en, false);
                egui::Popup::menu(&r).show(|ui| {
                    for (l, a) in [("Oben", "top"), ("Mitte", "middle"), ("Unten", "bottom")] {
                        if ui.button(l).clicked() {
                            run(app, "format.anchor", json!({"anchor": a}));
                        }
                    }
                });
                let r = icon_toggle(ui, Icon::SmartArt, "In Diagramm konvertieren", enabled(app, "smartArt.fromText"), false);
                egui::Popup::menu(&r).show(|ui| smartart_gallery(app, ui, "smartArt.fromText", json!({}), "", ("", ""), None));
                widgets::note_roomy_item(ui);
                if ui.add_enabled(en, egui::Button::new("Absatz…").min_size(vec2(88.0, 29.0))).on_hover_text("Absatz").clicked() {
                    run(app, "format.paragraphDialog", json!({}));
                }
            });
        });
        widgets::set_roomy(ui, was_roomy);
    });
}

/// Render drawing controls for shapes, text, arrange, quick styles, fill, and outline.
fn drawing_group(app: &mut SlideApp, ui: &mut Ui) {
    crate::widgets::group_t(ui, "Zeichnen", |ui| {
        let en = enabled(app, "shape.insert");
        let r = big_button(ui, Icon::Shapes, "Formen", en).on_hover_text("Formen");
        egui::Popup::menu(&r).show(|ui| {
            if let Some(p) = shapes_gallery(ui) {
                app.session.set_tool(deckcraft_engine::ToolKind::Shape { preset: p.to_string() });
            }
        });
        big(app, ui, Icon::TextBox, "Textfeld", "insert.textBox", json!({}));
        let sel = enabled(app, "shape.fill");
        let r = big_button(ui, Icon::Arrange, "Anordnen", sel);
        egui::Popup::menu(&r).show(|ui| arrange_menu(app, ui));
        let r = big_button(ui, Icon::QuickStyles, "Schnell-\nformate", sel);
        egui::Popup::menu(&r).width(330.0).show(|ui| quick_styles(app, ui));
        crate::widgets::stack(ui, |ui| {
            let sc = scheme(app);
            let (m, a) = small_button_ex(ui, Icon::ShapeFill, "Formfüllung", sel, false, true);
            if m.clicked() {
                let c = app.last_fill.clone();
                run(app, "shape.fill", json!({"color": c}));
            }
            if let Some(a) = a {
                widgets::color_popup(&a).show(|ui| {
                    if let Some(c) = widgets::color_grid(ui, &sc, Some("Keine Füllung")) {
                        match c {
                            Some(c) => {
                                app.last_fill = cref_param(&c);
                                run(app, "shape.fill", json!({"color": cref_param(&c)}));
                            }
                            None => run(app, "shape.fill", json!({"none": true})),
                        }
                    }
                });
            }
            let (m, a) = small_button_ex(ui, Icon::ShapeOutline, "Formkontur", sel, false, true);
            if m.clicked() {
                let c = app.last_outline.clone();
                run(app, "shape.line", json!({"color": c}));
            }
            if let Some(a) = a {
                widgets::color_popup(&a).show(|ui| outline_menu(app, ui, &sc));
            }
            let (main, arrow) = small_button_ex(ui, Icon::ShapeEffects, "Formeffekte", sel, false, true);
            if let Some(arrow) = arrow {
                widgets::split_menu(&main, &arrow, |ui| effects_menu(app, ui));
            }
        });
    });
}

pub(super) fn home(app: &mut SlideApp, ui: &mut Ui) {
    let st = fmt_state(app);
    let _ = st;
    clipboard_group(app, ui);
    slides_group(app, ui);
    crate::widgets::group_t(ui, "Bilder", |ui| {
        big(app, ui, Icon::Picture, "Bilder", "app.insertPictureDialog", json!({}));
    });
    // Editing, as in PowerPoint: Find, Replace and Replace Fonts, then the Selection Pane.
    crate::widgets::group_t(ui, "Bearbeiten", |ui| {
        crate::widgets::stack(ui, |ui| {
            small(app, ui, Icon::Search, "Suchen", "app.find", json!({}));
            small(app, ui, Icon::Spelling, "Ersetzen", "app.replace", json!({}));
            if small_button(ui, Icon::Fonts, "Schriftarten ersetzen…", enabled(app, "font.replace"), false).clicked() {
                app.dialog = Some(crate::dialogs::Dialog::new("replaceFonts"));
            }
        });
        // Also under Arrange, but that is disabled until something is selected (#132).
        big(app, ui, Icon::SelectionPane, "Auswahl-\nbereich", "view.pane", json!({"pane": "selection"}));
    });
    // Feder: Designideen entfernt.
}

/// Feder: the Format tab, split off Home: font, paragraph and drawing.
pub(super) fn format_tab(app: &mut SlideApp, ui: &mut Ui) {
    let st = fmt_state(app);
    font_group(app, ui, &st);
    paragraph_group(app, ui, &st);
    drawing_group(app, ui);
}

/// Feder: the Line Spacing menu, as in Feder Text: a check mark at the current spacing, the
/// paragraph's space before and after below it, then the options.
fn line_spacing_menu(app: &mut SlideApp, ui: &mut Ui) {
    let t = crate::theme::Tokens::of(ui);
    let p = deckcraft_engine::cmd::format::paragraph_state(&app.session);
    let multiple = (p.get("lineKind").and_then(Value::as_str) == Some("multiple")).then(|| p.get("lineValue").and_then(Value::as_f64)).flatten();
    let width_id = ui.id().with("feder_line_spacing_w");
    let width = ui.data(|d| d.get_temp::<f32>(width_id)).unwrap_or(220.0);
    let inset = ui.spacing().button_padding.x + 14.0 + ui.spacing().icon_spacing;
    let item = |ui: &mut Ui, text: &str, checked: bool| {
        let mark = egui::Atom::paint(egui::vec2(14.0, 14.0), move |ui, args| {
            if checked {
                let r = args.rect;
                let pts = vec![
                    r.min + r.size() * egui::vec2(0.15, 0.5),
                    r.min + r.size() * egui::vec2(0.4, 0.75),
                    r.min + r.size() * egui::vec2(0.85, 0.2),
                ];
                ui.painter().add(egui::Shape::line(pts, egui::Stroke::new(1.5, args.fallback_text_color)));
            }
        });
        ui.add(egui::Button::new((mark, text.to_string())).selected(checked).min_size(egui::vec2(220.0, 0.0))).clicked()
    };
    for v in [1.0f64, 1.15, 1.5, 2.0, 2.5, 3.0] {
        let checked = multiple.is_some_and(|m| (m - v).abs() < 0.005);
        if item(ui, &format!("{v}").replace('.', ","), checked) {
            run(app, "format.lineSpacing", json!({"lines": v}));
            ui.close();
        }
    }
    ui.separator();
    let (r, _) = ui.allocate_exact_size(egui::vec2(width, 20.0), egui::Sense::hover());
    ui.painter().text(egui::pos2(r.min.x + inset, r.center().y), egui::Align2::LEFT_CENTER, "ABSATZABSTAND", crate::theme::bold(11.0), t.text_dim);
    for (label, key, kind) in [("Vor dem Absatz", "spaceBefore", "spaceBeforeKind"), ("Nach dem Absatz", "spaceAfter", "spaceAfterKind")] {
        let v = p.get(key).and_then(Value::as_f64).unwrap_or(0.0);
        let value = if p.get(kind).and_then(Value::as_str) == Some("pct") {
            format!("{} Zeilen", format!("{}", (v * 100.0).round() / 100.0).replace('.', ","))
        } else {
            format!("{} pt", format!("{}", (v * 10.0).round() / 10.0).replace('.', ","))
        };
        let (r, _) = ui.allocate_exact_size(egui::vec2(width, 20.0), egui::Sense::hover());
        ui.painter().text(egui::pos2(r.min.x + inset, r.center().y), egui::Align2::LEFT_CENTER, label, crate::theme::font(13.0), t.text);
        ui.painter().text(egui::pos2(r.max.x - 8.0, r.center().y), egui::Align2::RIGHT_CENTER, value, crate::theme::bold(13.0), t.accent);
    }
    ui.add_space(2.0);
    ui.separator();
    if item(ui, "Zeilenabstandsoptionen…", false) {
        run(app, "format.paragraphDialog", json!({}));
        ui.close();
    }
    if item(ui, "Tabulatoren…", false) {
        app.dialog = Some(crate::dialogs::Dialog::new("tabs"));
        ui.close();
    }
    let w = ui.min_rect().width();
    ui.data_mut(|d| d.insert_temp(width_id, w));
}
