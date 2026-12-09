use super::common::{mi, mi_text, stack, stack_v};
use super::underline::underline_menu;
use super::{Remember, Stroke, Target, Tokens, Ui, Value, WordApp, group, json, menu_button, small, split, vec2};

/// The Format Painter button. A click arms it for one use (blue border only); a double-click keeps
/// it on across several uses (full checked look), like Word. Esc or another click turns it off.
fn format_painter_button(ui: &mut Ui, app: &mut WordApp) {
    let sticky = matches!(app.session.painter, Some((_, _, true)));
    let armed = app.session.painter.is_some();
    let resp = small(
        ui,
        app,
        "painter",
        Some("Format Painter"),
        "Format Painter",
        crate::widgets::ButtonAction::new("edit.formatPainter", json!({}), sticky),
    );
    if resp.double_clicked() {
        painter_double_click(app);
    } else if armed && !sticky {
        let t = Tokens::of(ui);
        ui.painter().rect_stroke(resp.rect, egui::CornerRadius::same(4), Stroke::new(1.0, t.accent.linear_multiply(0.5)), egui::StrokeKind::Inside);
    }
}

/// A double-click fires `clicked()` twice, so by now the painter has been armed and disarmed again.
/// Arm it once more, this time sticky.
pub(super) fn painter_double_click(app: &mut WordApp) {
    if app.session.painter.is_some() {
        let _ = app.run("edit.formatPainter", json!({}));
    }
    let _ = app.run("edit.formatPainter", json!({"sticky": true}));
}

/// Change List Level › and Define New Bullet… at the foot of the Bullets drop-down (#2786).
/// Change List Level is for a paragraph in a list of its own numbering, the one `para.listLevel`
/// changes (a style's numbering it leaves alone).
fn bullet_list_items(ui: &mut Ui, app: &mut WordApp) {
    ui.separator();
    let in_list = app.session.doc.para_at(&app.session.sel.focus).and_then(|p| p.props.numbering).is_some_and(|n| n.num != 0);
    ui.add_enabled_ui(in_list, |ui| {
        ui.menu_button(tl!("Change List Level"), |ui| {
            for level in 0..9u8 {
                let label = format!("{} {}", tl!("Level"), level + 1);
                mi_text(ui, app, &label, "para.listLevel", json!({"level": level}));
            }
        });
    });
    mi(ui, app, "Define New Bullet…", "ui.dialog", json!({"name": "defineBullet"}));
}

pub(super) fn home(app: &mut WordApp, ui: &mut Ui) {
    let st = app.session.run("format.state", &json!({})).unwrap_or_default();
    let flag = |k: &str| st.get(k).and_then(Value::as_bool).unwrap_or(false);
    // Feder: the "Absatz" tab (id Format) has its own large-button layout.
    if app.ui.tab == "Format" {
        absatz(app, ui);
        return;
    }
    group(ui, "Clipboard", Some("edit.clipboardPane"), app, |ui, app| {
        // The hint adds the platform's key ("Paste (Ctrl+V)"); the name screen readers read is "Paste".
        menu_button(ui, app, crate::widgets::MenuButtonOptions::new("paste", Some("Paste"), "Paste", true, "edit.paste"), |ui, app| {
            mi(ui, app, "Paste", "edit.paste", json!({}));
            mi(ui, app, "Keep Text Only", "edit.pasteText", json!({}));
            mi(ui, app, "Merge Formatting", "edit.pasteMerge", json!({}));
            mi(ui, app, "Paste Special…", "edit.pasteSpecial", json!({}));
        });
        stack(ui, |ui| {
            small(ui, app, "cut", Some("Cut"), "Cut", crate::widgets::ButtonAction::new("edit.cut", json!({}), false));
            small(ui, app, "copy", Some("Copy"), "Copy", crate::widgets::ButtonAction::new("edit.copy", json!({}), false));
            format_painter_button(ui, app);
        });
    });
    group(ui, "Font", Some("format.fontDialog"), app, |ui, app| {
        stack_v(ui, |ui| {
            crate::widgets::row(ui, |ui| {
                let font = st.get("font").and_then(Value::as_str).unwrap_or("").to_string();
                let warning = app.font_box_warning(&font);
                let font = app.previews.font_shown(&font);
                let fams = app.previews.families();
                let recent: Vec<String> = app.ui.recent_fonts.iter().map(|f| app.previews.font_shown(f)).collect();
                let prev = app.previews.font_preview_fn();
                if let Some(f) = crate::widgets::font_combo_with_recent_hint(
                    ui,
                    crate::widgets::FontComboOptions {
                        id: "font",
                        width: 150.0,
                        current: &font,
                        items: &fams,
                        recent: &recent,
                        preview: Some(&*prev),
                        tip: tl!("Font"),
                        shown_as: warning.as_deref(),
                    },
                ) {
                    let _ = if f == crate::widgets::ADD_FONT {
                        app.run("font.add", json!({}))
                    } else if f == crate::widgets::LOAD_SYSTEM_FONTS {
                        app.run("font.loadSystem", json!({}))
                    } else {
                        let f = app.previews.font_stored(&f);
                        app.run("format.font", json!({"name": f}))
                    };
                }
                let size = st
                    .get("size")
                    .and_then(Value::as_f64)
                    .map(|s| if s.fract() == 0.0 { format!("{s:.0}") } else { format!("{s}") })
                    .unwrap_or_default();
                let sizes: Vec<String> =
                    wordcraft_engine::cmd::format::SIZES.iter().map(|s| if s.fract() == 0.0 { format!("{s:.0}") } else { s.to_string() }).collect();
                if let Some(v) = crate::widgets::combo_hint(ui, "size", 52.0, &size, &sizes, None, tl!("Font Size"))
                    && let Ok(x) = v.trim().parse::<f64>()
                {
                    let _ = app.run("format.size", json!({"size": x}));
                }
                // Feder auf dem Handy: nur Schriftart, Größe, Fett, Kursiv, Unterstrichen,
                // Markieren und Farbe.
                ui.add_space(3.0);
                if !app.phone {
                    small(ui, app, "grow", None, "Increase Font Size", crate::widgets::ButtonAction::new("format.growFont", json!({}), false));
                    small(ui, app, "shrink", None, "Decrease Font Size", crate::widgets::ButtonAction::new("format.shrinkFont", json!({}), false));
                    menu_button(
                        ui,
                        app,
                        crate::widgets::MenuButtonOptions::new("case", None, "Change Case", false, "format.changeCase"),
                        |ui, app| {
                            mi(ui, app, "Sentence case.", "format.changeCase", json!({"mode": "sentence"}));
                            mi(ui, app, "lowercase", "format.changeCase", json!({"mode": "lower"}));
                            mi(ui, app, "UPPERCASE", "format.changeCase", json!({"mode": "upper"}));
                            mi(ui, app, "Capitalize Each Word", "format.changeCase", json!({"mode": "title"}));
                            mi(ui, app, "tOGGLE cASE", "format.changeCase", json!({"mode": "toggle"}));
                        },
                    );
                    small(ui, app, "clear", None, "Clear All Formatting", crate::widgets::ButtonAction::new("format.clear", json!({}), false));
                    small(ui, app, "phonetic", None, "Phonetic Guide", crate::widgets::ButtonAction::new("format.phonetic", json!({}), false));
                }
            });
            ui.add_space(3.0);
            crate::widgets::row(ui, |ui| {
                small(ui, app, "bold", None, "Bold", crate::widgets::ButtonAction::new("format.bold", json!({}), flag("bold")));
                small(ui, app, "italic", None, "Italic", crate::widgets::ButtonAction::new("format.italic", json!({}), flag("italic")));
                split(
                    ui,
                    app,
                    "underline",
                    "Underline",
                    crate::widgets::ButtonAction::new("format.underline", json!({}), flag("underline")),
                    None,
                    underline_menu,
                );
                if !app.phone {
                    small(
                        ui,
                        app,
                        "strike",
                        None,
                        "Strikethrough",
                        crate::widgets::ButtonAction::new("format.strikethrough", json!({}), flag("strike")),
                    );
                    small(
                        ui,
                        app,
                        "subscript",
                        None,
                        "Subscript",
                        crate::widgets::ButtonAction::new("format.subscript", json!({}), flag("subscript")),
                    );
                    small(
                        ui,
                        app,
                        "superscript",
                        None,
                        "Superscript",
                        crate::widgets::ButtonAction::new("format.superscript", json!({}), flag("superscript")),
                    );
                    ui.add_space(4.0);
                    menu_button(
                        ui,
                        app,
                        crate::widgets::MenuButtonOptions::new("effects", None, "Text Effects and Typography", false, ""),
                        |ui, app| {
                            let theme = app.session.doc.settings.theme_colors.clone();
                            crate::wordart_menus::style_gallery(ui, app, "format.textEffects");
                            ui.separator();
                            ui.menu_button(tl!("Text Fill"), |ui| crate::wordart_menus::fill_menu(ui, app, &theme));
                            let outline = crate::wordart_menus::current_outline(app);
                            ui.menu_button(tl!("Text Outline"), |ui| crate::wordart_menus::outline_menu(ui, app, &theme, outline));
                            crate::wordart_menus::effects_menu(ui, app, &theme, false);
                            ui.separator();
                            mi(ui, app, "Outline", "format.outline", json!({}));
                            mi(ui, app, "Shadow", "format.shadow", json!({}));
                            mi(ui, app, "Small Caps", "format.smallCaps", json!({}));
                            mi(ui, app, "All Caps", "format.allCaps", json!({}));
                            mi(ui, app, "Double Strikethrough", "format.doubleStrikethrough", json!({}));
                        },
                    );
                }
                let hl = app.canvas.last_highlight.clone();
                let (icon, sw, color) = crate::mini_toolbar::highlight_button_appearance(&hl);
                split(
                    ui,
                    app,
                    icon,
                    "Text Highlight Color",
                    crate::widgets::ButtonAction::new("format.highlight", json!({"color": color}), false),
                    sw,
                    crate::mini_toolbar::highlight_menu,
                );
                let fc = app.canvas.last_font_color.clone();
                let sw = wordcraft_doc::Rgb::parse(&fc).map(crate::theme::c32);
                split(
                    ui,
                    app,
                    "fontcolor",
                    "Font Color",
                    crate::widgets::ButtonAction::new("format.color", json!({"color": fc}), false),
                    sw,
                    |ui, app| {
                        mi(ui, app, "Automatic", "format.color", json!({"color": "auto"}));
                        let theme = app.session.doc.settings.theme_colors.clone();
                        crate::colors::menu(ui, app, &theme, Target::cmd("format.color").remember(Remember::FontColor));
                    },
                );
            });
        });
    });
    group(ui, "Styles", Some("styles.pane"), app, |ui, app| {
        crate::previews::style_gallery(app, ui, &st);
    });
}

/// Feder: the Bullets drop-down (library, None, list level, new bullet).
fn bullets_menu(ui: &mut Ui, app: &mut WordApp) {
    ui.label(egui::RichText::new(tl!("Bullet Library")).small().weak());
    ui.horizontal(|ui| {
        for c in ["•", "○", "▪", "◆", "➢", "✓", "–"] {
            // The interface fonts have no ➢, so its tile draws the arrowhead.
            let label = if c == "➢" { " " } else { c };
            let resp = ui.button(egui::RichText::new(label).size(16.0));
            if c == "➢" {
                let m = resp.rect.center();
                let pts = [(-4.0, -5.0), (5.0, 0.0), (-4.0, 5.0), (-1.5, 0.0)].map(|(x, y)| m + vec2(x, y));
                ui.painter().add(egui::Shape::convex_polygon(vec![pts[0], pts[1], pts[3]], Tokens::of(ui).text, Stroke::NONE));
                ui.painter().add(egui::Shape::convex_polygon(vec![pts[3], pts[1], pts[2]], Tokens::of(ui).text, Stroke::NONE));
            }
            if resp.clicked() {
                let _ = app.run("para.bullets", json!({"kind": c}));
                ui.close();
            }
        }
    });
    mi(ui, app, "None", "para.bullets", json!({"off": true}));
    bullet_list_items(ui, app);
}

fn numbering_menu(ui: &mut Ui, app: &mut WordApp) {
    for (l, k) in [
        ("1. 2. 3.", "numbered"),
        ("1) 2) 3)", "numberedParen"),
        ("I. II. III.", "outline"),
        ("A. B. C.", "upperLetter"),
        ("a) b) c)", "lowerLetter"),
        ("i. ii. iii.", "lowerRoman"),
    ] {
        mi(ui, app, l, "para.numbering", json!({"kind": k}));
    }
    ui.separator();
    mi(ui, app, "Restart at 1", "para.restartNumbering", json!({}));
    mi(ui, app, "None", "para.numbering", json!({"off": true}));
}

fn multilevel_menu(ui: &mut Ui, app: &mut WordApp) {
    mi(ui, app, "1. 1.1. 1.1.1.", "para.multilevel", json!({"kind": "legal"}));
    mi(ui, app, "I. A. 1. a.", "para.multilevel", json!({"kind": "outline"}));
    ui.separator();
    // Lists linked to the heading styles: the headings carry the numbers. Each item reads as its
    // first three levels, number then (translated) style name.
    for (numbers, k) in [
        (["1", "1.1", "1.1.1"], "headings"),
        (["Article I.", "Section 1.01", "(a)"], "article"),
        (["I.", "A.", "1."], "outlineHeadings"),
        (["Chapter 1", "", ""], "chapter"),
    ] {
        let text = numbers
            .iter()
            .zip(["Heading 1", "Heading 2", "Heading 3"])
            .map(|(n, h)| if n.is_empty() { tl!(h).to_string() } else { format!("{} {}", tl!(n), tl!(h)) })
            .collect::<Vec<_>>()
            .join(" / ");
        mi_text(ui, app, &text, "list.multilevelPreset", json!({"preset": k}));
    }
    ui.separator();
    mi(ui, app, "Define New Multilevel List…", "list.define", json!({}));
    ui.separator();
    for lv in 0..5u64 {
        mi(ui, app, &format!("Change to Level {}", lv + 1), "para.listLevel", json!({"level": lv}));
    }
}

fn line_spacing_menu(ui: &mut Ui, app: &mut WordApp) {
    for v in [1.0, 1.15, 1.5, 2.0, 2.5, 3.0] {
        mi(ui, app, &format!("{v}"), "para.lineSpacing", json!({"value": v}));
    }
    ui.separator();
    mi(ui, app, "Add Space Before Paragraph", "para.addSpaceBefore", json!({}));
    mi(ui, app, "Remove Space After Paragraph", "para.removeSpaceAfter", json!({}));
    mi(ui, app, "Line Spacing Options…", "para.dialog", json!({}));
}

fn shading_menu(ui: &mut Ui, app: &mut WordApp) {
    mi(ui, app, "No Color", "para.shading", json!({"color": null}));
    let theme = app.session.doc.settings.theme_colors.clone();
    crate::colors::menu(ui, app, &theme, Target::cmd("para.shading").remember(Remember::Shading));
}

fn borders_menu(ui: &mut Ui, app: &mut WordApp) {
    for (l, k) in [
        ("Bottom Border", "bottom"),
        ("Top Border", "top"),
        ("Left Border", "left"),
        ("Right Border", "right"),
        ("No Border", "none"),
        ("All Borders", "all"),
        ("Outside Borders", "outside"),
        ("Inside Borders", "inside"),
    ] {
        mi(ui, app, l, "para.borders", json!({"kind": k}));
    }
    ui.separator();
    mi(ui, app, "Horizontal Line", "insert.horizontalLine", json!({}));
    mi(ui, app, "Borders and Shading…", "para.borders", json!({}));
}

/// Feder: the "Absatz" tab: lists, alignment, indents and spacing, borders and editing, all as
/// large buttons side by side.
fn absatz(app: &mut WordApp, ui: &mut Ui) {
    use crate::widgets::{ButtonAction, big_split};
    let rp = app.session.doc.para_at(&app.session.sel.focus).map(|_| wordcraft_engine::cmd::para::selection_para(&app.session));
    // The buttons show alignment as seen on the page (Align Right is a right-to-left paragraph's start).
    let align = rp.as_ref().map(|r| r.align.visual(r.bidi)).unwrap_or_default();
    let lists = wordcraft_engine::cmd::para::list_buttons(&app.session.doc, rp.as_ref().and_then(|r| r.numbering));
    group(ui, "Lists", None, app, |ui, app| {
        big_split(ui, app, "bullets", "Aufzählung", ButtonAction::new("para.bullets", json!({}), lists.bullets), bullets_menu);
        big_split(ui, app, "numbering", "Nummerierung", ButtonAction::new("para.numbering", json!({}), lists.numbering), numbering_menu);
        big_split(ui, app, "multilevel", "Liste mit\nEbenen", ButtonAction::new("para.multilevel", json!({}), lists.multilevel), multilevel_menu);
    });
    group(ui, "Alignment", None, app, |ui, app| {
        use wordcraft_doc::Align as A;
        stack(ui, |ui| {
            small(ui, app, "alignLeft", Some("Links"), "Align Left", ButtonAction::new("para.alignLeft", json!({}), align == A::Left));
            small(ui, app, "alignCenter", Some("Zentriert"), "Center", ButtonAction::new("para.alignCenter", json!({}), align == A::Center));
            small(ui, app, "alignRight", Some("Rechts"), "Align Right", ButtonAction::new("para.alignRight", json!({}), align == A::Right));
            small(ui, app, "justify", Some("Justify"), "Justify", ButtonAction::new("para.justify", json!({}), align == A::Justify));
        });
    });
    group(ui, "Indent and Spacing", Some("para.dialog"), app, |ui, app| {
        stack(ui, |ui| {
            small(ui, app, "outdent", Some("Einzug\nkleiner"), "Decrease Indent", ButtonAction::new("para.outdent", json!({}), false));
            small(ui, app, "indent", Some("Einzug\ngrößer"), "Increase Indent", ButtonAction::new("para.indent", json!({}), false));
            menu_button(
                ui,
                app,
                crate::widgets::MenuButtonOptions::new(
                    "lineSpacing",
                    Some("Zeilen-\nabstand"),
                    "Line and Paragraph Spacing",
                    true,
                    "para.lineSpacing",
                ),
                line_spacing_menu,
            );
        });
    });
    group(ui, "Rahmen", None, app, |ui, app| {
        let shade = app.canvas.last_shading.clone();
        big_split(ui, app, "shadingNoBar", "Schattierung", ButtonAction::new("para.shading", json!({"color": shade}), false), shading_menu);
        big_split(ui, app, "borders", "Rahmen", ButtonAction::new("para.borders", json!({"kind": "bottom"}), false), borders_menu);
    });
    group(ui, "Editing", None, app, |ui, app| {
        stack(ui, |ui| {
            menu_button(ui, app, crate::widgets::MenuButtonOptions::new("find", Some("Find"), "Find", false, "edit.find"), |ui, app| {
                // As in Word: Find searches in the Navigation pane; Advanced Find is the dialog (#712).
                mi(ui, app, "Find", "edit.find", json!({}));
                mi(ui, app, "Advanced Find…", "edit.advancedFind", json!({}));
                mi(ui, app, "Go To…", "ui.dialog", json!({"name": "goto"}));
            });
            small(ui, app, "replace", Some("Replace"), "Replace", ButtonAction::new("ui.dialog", json!({"name": "replace"}), false));
            menu_button(ui, app, crate::widgets::MenuButtonOptions::new("select", Some("Markieren"), "Select", false, "select.all"), |ui, app| {
                mi(ui, app, "Select All", "select.all", json!({}));
                mi(ui, app, "Select Paragraph", "select.paragraph", json!({}));
                mi(ui, app, "Select Sentence", "select.sentence", json!({}));
            });
            let marks = app.session.view.marks;
            small(ui, app, "pilcrow", Some("¶ zeigen"), "Show/Hide ¶", ButtonAction::new("view.marks", json!({}), marks));
        });
    });
}
