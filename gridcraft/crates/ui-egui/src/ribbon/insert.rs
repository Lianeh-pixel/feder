use super::controls::{act, anchor_keytip, control_keytip, invoke, popup_command, row, sep_t, stack_v};
use super::{Icon, Sense, SheetApp, Stroke, StrokeKind, Tokens, Ui, big_button, big_split_button, icons, json, small_button, vec2};

/// Draws the Insert tab: PivotTable, Table, Pictures, Shapes, Icons, charts, slicer, sparklines, form controls (button, slider, spin button), checkbox, links, comments, text box, header/footer and symbols.
pub(super) fn insert(app: &mut SheetApp, ui: &mut Ui) {
    let __k = big_button(ui, Icon::PivotTable, "PivotTable", "PivotTable", false);
    control_keytip(app, ui, &__k, "insert.pivotTable");
    if __k.clicked() {
        act(app, "insert.pivotTable", json!({}));
    }
    let __k = big_button(ui, Icon::Table, "Table", "Table", false);
    control_keytip(app, ui, &__k, "insert.table");
    if __k.clicked() {
        act(app, "insert.table", json!({}));
    }
    sep_t(ui, "Tabellen");
    let pic = big_button(ui, Icon::Picture, "Bilder", "Bild einfügen", true);
    anchor_keytip(app, ui, &pic, &["insert.picture"]);
    pic.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), "Bilder"));
    egui::Popup::menu(&pic).show(|ui| {
        for (label, placement) in [("In Zelle platzieren", "cell"), ("Über Zellen platzieren", "overCells")] {
            if ui.button(label).clicked() {
                app.open_dialog("insertPicture", json!({"placement": placement}));
                ui.close();
            }
        }
    });
    let shapes = big_button(ui, Icon::Shapes, "Formen", "Formen", true);
    anchor_keytip(app, ui, &shapes, &["insert.shape"]);
    egui::Popup::menu(&shapes).show(|ui| {
        for (label, kind) in [
            ("Rechteck", "rectangle"),
            ("Abgerundetes Rechteck", "roundedRectangle"),
            ("Ellipse", "ellipse"),
            ("Dreieck", "triangle"),
            ("Linie", "line"),
            ("Pfeil", "arrow"),
            ("Textfeld", "textBox"),
        ] {
            if ui.button(label).clicked() {
                act(app, "insert.shape", json!({"kind": kind}));
            }
        }
    });
    let icn = big_button(ui, Icon::Theme, "Symbole", "Symbol einfügen", true);
    anchor_keytip(app, ui, &icn, &["insert.icons"]);
    egui::Popup::menu(&icn).show(|ui| {
        ui.set_width(260.0);
        egui::Grid::new("icon_lib").show(ui, |ui| {
            for (i, (name, icon)) in icons::LIBRARY.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(r, 4.0, Tokens::get(ui.ctx()).hover);
                }
                icons::paint(ui.painter(), r.shrink(6.0), *icon, Tokens::get(ui.ctx()).text);
                if resp.on_hover_text(*name).clicked() {
                    act(app, "insert.icons", json!({"name": name}));
                    ui.close();
                }
                if (i + 1) % 6 == 0 {
                    ui.end_row();
                }
            }
        });
    });
    sep_t(ui, "Illustrationen");
    let __k = big_button(ui, Icon::Chart, "Empfohlene\nDiagramme", "Empfohlene Diagramme", false);
    control_keytip(app, ui, &__k, "insert.recommendedCharts");
    if __k.clicked() {
        // Menu-style: with no chart type, run_or_alert opens the Insert Chart dialog.
        act(app, "insert.recommendedCharts", json!({}));
    }
    stack_v(ui, |ui| {
        row(ui, |ui| {
            for (icon, tip, cid, subs) in [
                (
                    Icon::ChartBar,
                    "Säule oder Balken",
                    "insert.chart.column",
                    vec![
                        ("Gruppierte Säulen", "column", ""),
                        ("Gestapelte Säulen", "column", "stacked"),
                        ("100% Stacked Column", "column", "stacked100"),
                        ("Gruppierte Balken", "bar", ""),
                        ("Gestapelte Balken", "bar", "stacked"),
                        ("100% Stacked Bar", "bar", "stacked100"),
                    ],
                ),
                (
                    Icon::ChartLine,
                    "Linie oder Fläche",
                    "insert.chart.line",
                    vec![
                        ("Linie", "line", ""),
                        ("Linie mit Datenpunkten", "line", "markers"),
                        ("Gestapelte Linie", "line", "stacked"),
                        ("Fläche", "area", ""),
                        ("Gestapelte Fläche", "area", "stacked"),
                        ("100% Stacked Area", "area", "stacked100"),
                    ],
                ),
                (Icon::ChartPie, "Kreis oder Ring", "insert.chart.pie", vec![("Kreis", "pie", ""), ("Ring", "doughnut", "")]),
            ] {
                let r = small_button(ui, icon, "", tip, true);
                control_keytip(app, ui, &r, cid);
                let forced_c = invoke(app, cid);
                egui::Popup::menu(&r).open_memory(popup_command(forced_c, r.clicked())).show(|ui| {
                    for (label, k, s) in &subs {
                        if ui.button(*label).clicked() {
                            act(app, "insert.chart", json!({"type": k, "subtype": s}));
                        }
                    }
                });
            }
        });
        row(ui, |ui| {
            for (icon, tip, cid, subs) in [
                (
                    Icon::ChartScatter,
                    "Punkt oder Blase",
                    "insert.chart.scatter",
                    vec![("Punkt (XY)", "scatter", ""), ("Punkte mit Linien", "scatter", "lines"), ("Blase", "bubble", "")],
                ),
                (Icon::Chart, "Statistik", "insert.chart.statistic", vec![("Histogramm", "histogram", ""), ("Kastengrafik", "boxWhisker", "")]),
                (
                    Icon::Theme,
                    "Hierarchie und mehr",
                    "insert.chart.hierarchy",
                    vec![
                        ("Treemap", "treemap", ""),
                        ("Sunburst", "sunburst", ""),
                        ("Wasserfall", "waterfall", ""),
                        ("Trichter", "funnel", ""),
                        ("Netz", "radar", ""),
                        ("Kurs", "stock", ""),
                        ("Kombi", "combo", ""),
                    ],
                ),
            ] {
                let r = small_button(ui, icon, "", tip, true);
                control_keytip(app, ui, &r, cid);
                let forced_c = invoke(app, cid);
                egui::Popup::menu(&r).open_memory(popup_command(forced_c, r.clicked())).show(|ui| {
                    for (label, k, s) in &subs {
                        if ui.button(*label).clicked() {
                            act(app, "insert.chart", json!({"type": k, "subtype": s}));
                        }
                    }
                });
            }
        });
    });
    sep_t(ui, "Diagramme");
    if big_button(ui, Icon::Filter, "Filter", "Filter für eine Tabelle einfügen", false).clicked() {
        act(app, "insert.slicer", json!({}));
    }
    sep_t(ui, "Filter");
    let sp = big_button(ui, Icon::Sparkline, "Sparklines", "Sparklines", true);
    anchor_keytip(app, ui, &sp, &["dialog:sparkline"]);
    egui::Popup::menu(&sp).show(|ui| {
        for (label, kind) in [("Linie", "line"), ("Spalte", "column"), ("Gewinn/Verlust", "winLoss")] {
            if ui.button(label).clicked() {
                app.open_dialog("sparkline", json!({"type": kind}));
            }
        }
    });
    sep_t(ui, "Sparklines");
    // Feder: no form controls or check boxes on the Insert tab.
    let __k = big_button(ui, Icon::Link, "Link", "Link einfügen", false);
    control_keytip(app, ui, &__k, "dialog:insertLink");
    if __k.clicked() {
        app.open_dialog("insertLink", json!({}));
    }
    let __k = big_button(ui, Icon::Comment, "Kommentar", "Neuer Kommentar", false);
    control_keytip(app, ui, &__k, "dialog:comment");
    if __k.clicked() {
        app.open_dialog("comment", json!({"threaded": true}));
    }
    sep_t(ui, "Links und Kommentare");
    let __k = big_button(ui, Icon::TextBox, "Text-\nfeld", "Textfeld", false);
    control_keytip(app, ui, &__k, "insert.textBox");
    if __k.clicked() {
        act(app, "insert.textBox", json!({}));
    }
    // Two lines like its neighbours, so the Insert tab stays as wide as before; the translated label is split, the catalog key is one line.
    let label = app.ui.language.tr("Dekorativer Text").replacen(' ', "\n", 1);
    let wa = big_button(ui, Icon::WordArt, &label, "Dekorativer Text", true);
    anchor_keytip(app, ui, &wa, &["insert.wordArt"]);
    // Menu invocation shows the style gallery; the command itself never opens a dialog.
    egui::Popup::menu(&wa).show(|ui| crate::wordart::gallery(app, ui));
    let __k = big_button(ui, Icon::PageLayout, "Kopf- und\nFußzeile", "Kopf- und Fußzeile", false);
    control_keytip(app, ui, &__k, "dialog:headerFooter");
    if __k.clicked() {
        // As in Excel: Page Layout view, editing the header in place (the dialog is under Page Setup).
        crate::paper_view::start_editing(app);
    }
    // Symbols: Equation, then Symbol.
    sep_t(ui, "Text");
    let (eq, eq_menu) = big_split_button(ui, Icon::Equation, "Formel", "Formel einfügen oder aus dem Katalog wählen");
    control_keytip(app, ui, &eq, "dialog:equation");
    if eq.clicked() {
        app.open_dialog("equation", json!({}));
    }
    egui::Popup::menu(&eq_menu).show(|ui| {
        ui.set_width(300.0);
        if ui.add(egui::Button::new(app.ui.language.tr("Neue Formel einfügen")).frame(false).min_size(vec2(290.0, 24.0))).clicked() {
            app.open_dialog("equation", json!({}));
            ui.close();
        }
        ui.separator();
        if let Some(latex) = crate::equation::gallery(ui) {
            act(app, "insert.equation", json!({"latex": latex}));
            ui.close();
        }
    });
    let sym = big_button(ui, Icon::Symbol, "Symbol", "Symbol", true);
    control_keytip(app, ui, &sym, "insert.symbol");
    // Opened by its key tip too (Alt+I, S): the gallery picks the symbol, nothing is inserted before.
    let forced = invoke(app, "insert.symbol");
    egui::Popup::menu(&sym).open_memory(popup_command(forced, sym.clicked())).show(|ui| {
        ui.set_width(260.0);
        ui.horizontal_wrapped(|ui| {
            for ch in [
                "€", "£", "¥", "©", "®", "™", "±", "≠", "≤", "≥", "÷", "×", "∞", "µ", "α", "β", "π", "Σ", "Ω", "°", "•", "…", "→", "←", "↑", "↓",
                "✓", "★", "½", "¼",
            ] {
                // No bundled face has ✓: the button paints a code-drawn check instead of a tofu box.
                if crate::widgets::glyph_button(ui, ch.chars().next().unwrap_or('?'), &format!("Insert {ch}")).clicked() {
                    act(app, "insert.symbol", json!({"char": ch}));
                }
            }
        });
    });
    super::controls::group_title(ui, "Sonderzeichen");
}

pub(super) fn draw(app: &mut SheetApp, ui: &mut Ui) {
    let tool = app.session.draw_tool.clone();
    let __k = big_button(ui, Icon::Shapes, "Objekte\nauswählen", "Select and move ink and shapes", false);
    control_keytip(app, ui, &__k, "draw.lasso");
    if __k.clicked() {
        act(app, "draw.lasso", json!({}));
    }
    sep_t(ui, "Sonderzeichen");
    for (label, color) in [("Pen\nBlue", "#1F5FC9"), ("Pen\nBlack", "#000000"), ("Pen\nRed", "#D13B2F"), ("Highlighter", "#F2E33A")] {
        let on = tool == "pen" && app.session.draw_color.eq_ignore_ascii_case(color);
        let r = big_button(ui, Icon::Pen, label, "Mit Freihand zeichnen", false);
        if on {
            ui.painter().rect_stroke(r.rect, 5.0, Stroke::new(2.0, Tokens::get(ui.ctx()).accent), StrokeKind::Inside);
        }
        if r.clicked() {
            let width = if label == "Highlighter" { 12.0 } else { 2.0 };
            act(app, "draw.pen", json!({"on": !on, "color": color, "width": width}));
        }
    }
    let er = big_button(ui, Icon::Eraser, "Radierer", "Erase ink strokes", false);
    if tool == "eraser" {
        ui.painter().rect_stroke(er.rect, 5.0, Stroke::new(2.0, Tokens::get(ui.ctx()).accent), StrokeKind::Inside);
    }
    if er.clicked() {
        act(app, "draw.eraser", json!({}));
    }
    sep_t(ui, "Freihand");
    let __k = big_button(ui, Icon::Shapes, "Freihand in\nForm umwandeln", "Convert the last ink stroke to a shape", false);
    control_keytip(app, ui, &__k, "draw.inkToShape");
    if __k.clicked() {
        act(app, "draw.inkToShape", json!({}));
    }
}
