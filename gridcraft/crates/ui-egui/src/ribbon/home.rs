use super::controls::{
    ComboResult, act, active_style, anchor_keytip, control_keytip, editable_combo, invoke, keytip, list_combo, menu_items, popup_command, row, sep_t,
    stack, stack_v, theme_colors,
};
use super::galleries::{cell_style_gallery, table_gallery};
use super::{
    HAlign, Icon, Key, Modifiers, Rect, SheetApp, Style, Tokens, Ui, VAlign, big_button, color_palette, icon_button, json, keytip_table,
    small_button, small_split_button, split_button, theme, toggle_button, vec2,
};

/// Feder: the Accounting button's own format, euros as written in Germany.
const EURO_ACCOUNTING: &str = "_-* #,##0.00 \"€\"_-;-* #,##0.00 \"€\"_-;_-* \"-\"?? \"€\"_-;_-@_-";

/// The Accounting Number Format dropdown: label and the code Excel applies for that symbol.
const ACCOUNTING_SYMBOLS: &[(&str, &str)] = &[
    ("€ Deutsch (Deutschland)", EURO_ACCOUNTING),
    ("$ English (United States)", "_(\"$\"* #,##0.00_);_(\"$\"* \\(#,##0.00\\);_(\"$\"* \"-\"??_);_(@_)"),
    ("£ English (United Kingdom)", "_-[$£-809]* #,##0.00_-;-[$£-809]* #,##0.00_-;_-[$£-809]* \"-\"??_-;_-@_-"),
    ("€ Euro", "_-[$€-x-euro2] * #,##0.00_-;-[$€-x-euro2] * #,##0.00_-;_-[$€-x-euro2] * \"-\"??_-;_-@_-"),
    ("¥ Japanese", "_-[$¥-411]* #,##0_-;-[$¥-411]* #,##0_-;_-[$¥-411]* \"-\"_-;_-@_-"),
    ("¥ Chinese (PRC)", "_-[$¥-804]* #,##0.00_-;-[$¥-804]* #,##0.00_-;_-[$¥-804]* \"-\"??_-;_-@_-"),
    ("₹ English (India)", "_-[$₹-4009]* #,##0.00_-;-[$₹-4009]* #,##0.00_-;_-[$₹-4009]* \"-\"??_-;_-@_-"),
    ("CHF German (Switzerland)", "_-[$CHF-807]* #,##0.00_-;-[$CHF-807]* #,##0.00_-;_-[$CHF-807]* \"-\"??_-;_-@_-"),
    ("Rp Indonesian", "_-[$Rp-421]* #,##0.00_-;-[$Rp-421]* #,##0.00_-;_-[$Rp-421]* \"-\"??_-;_-@_-"),
    ("₩ Korean", "_-[$₩-412]* #,##0_-;-[$₩-412]* #,##0_-;_-[$₩-412]* \"-\"_-;_-@_-"),
    ("R$ Portuguese (Brazil)", "_-[$R$-416]* #,##0.00_-;-[$R$-416]* #,##0.00_-;_-[$R$-416]* \"-\"??_-;_-@_-"),
    ("₽ Russian", "_-[$₽-419]* #,##0.00_-;-[$₽-419]* #,##0.00_-;_-[$₽-419]* \"-\"??_-;_-@_-"),
];

/// Draws the Home tab: clipboard/paste menu, font, alignment, number, style, cell and editing commands with keytips.
pub(super) fn home(app: &mut SheetApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let st = active_style(app);
    // Feder: "Home" is split: Schrift (clipboard, font, alignment) and Zellen (the rest).
    let cells = app.ui.ribbon_tab == "Cells";
    if !cells {
        // Feder auf dem Handy: keine Zwischenablage (das Handy hat Kopieren und Einfügen selbst).
        if !app.phone {
            // Clipboard
            let paste = big_button(ui, Icon::Paste, "Einfügen", "Einfügen", true);
            paste.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), "Einfügen"));
            for sequence in
                keytip_table::group_extension(app.keytips.prefix().unwrap_or_default(), &["edit.paste", "edit.pasteSpecial", "dialog:pasteSpecial"])
            {
                keytip(app, ui, sequence, paste.rect.center_bottom());
            }
            if paste.clicked() {
                app.paste_from_clipboard();
            }
            let paste_keys = matches!(app.keytips.prefix(), Some("HV" | "E"));
            // Keep a keyboard-opened menu anchored to the button when a pointer click
            // cancels keytips, so its items remain in place and can still be clicked.
            let anchor_id = paste.id.with("keytip_anchor");
            // Query response state before taking the egui context write lock.
            // Calling secondary_clicked() inside data_mut can deadlock.
            let paste_secondary_clicked = paste.secondary_clicked();
            let anchored = ui.ctx().data_mut(|data| {
                let anchored = if paste_keys {
                    true
                } else if paste_secondary_clicked {
                    false
                } else {
                    data.get_temp::<bool>(anchor_id).unwrap_or(false)
                };
                data.insert_temp(anchor_id, anchored);
                anchored
            });
            let mut paste_popup = egui::Popup::context_menu(&paste);
            if anchored {
                paste_popup = paste_popup.anchor(&paste);
            }
            if paste_keys {
                paste_popup = paste_popup.open_memory(egui::SetOpenCommand::Bool(true));
            }
            paste_popup.show(|ui| {
                menu_items(
                    app,
                    ui,
                    &[
                        ("Einfügen", "edit.paste", json!({})),
                        ("Werte einfügen", "edit.pasteSpecial", json!({"what": "values"})),
                        ("Formeln einfügen", "edit.pasteSpecial", json!({"what": "formulas"})),
                        ("Formatierung einfügen", "edit.pasteSpecial", json!({"what": "formats"})),
                        ("Transponieren", "edit.pasteSpecial", json!({"what": "all", "transpose": true})),
                        ("Verknüpfung einfügen", "edit.pasteSpecial", json!({"what": "all", "link": true})),
                        ("-", "", json!(null)),
                        ("Inhalte einfügen…", "dialog:pasteSpecial", json!({})),
                    ],
                );
            });
            stack(ui, |ui| {
                let __k = big_button(ui, Icon::Cut, "Ausschneiden", "Ausschneiden", false);
                control_keytip(app, ui, &__k, "edit.cut");
                if __k.clicked() {
                    app.copy_to_clipboard(ui.ctx(), "edit.cut");
                }
                let __k = big_button(ui, Icon::Copy, "Kopieren", "Kopieren", false);
                control_keytip(app, ui, &__k, "edit.copy");
                if __k.clicked() {
                    app.copy_to_clipboard(ui.ctx(), "edit.copy");
                }
                let fp_on = app.session.format_painter.is_some();
                let fp = big_button(ui, Icon::Brush, "Format\nübertragen", "Format übertragen (Doppelklick zum Beibehalten)", false);
                if fp_on {
                    ui.painter().rect_stroke(fp.rect, 5.0, egui::Stroke::new(2.0, t.accent), egui::StrokeKind::Inside);
                }
                fp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), fp_on, "Format übertragen"));
                control_keytip(app, ui, &fp, "edit.formatPainter");
                if fp.double_clicked() {
                    act(app, "edit.formatPainter", json!({"sticky": true}));
                } else if fp.clicked() {
                    if fp_on {
                        app.session.format_painter = None;
                    } else {
                        act(app, "edit.formatPainter", json!({}));
                    }
                }
            });
            sep_t(ui, "Zwischenablage");
        }
        // Font. Feder: two roomy rows (taller boxes, larger buttons) fill the group's height.
        let was_roomy = crate::widgets::set_roomy(ui, !app.phone);
        stack_v(ui, |ui| {
            if !app.phone {
                ui.add_space(4.0);
            }
            row(ui, |ui| {
                font_combo(app, ui, &st);
                size_combo(app, ui, &st);
                // Feder auf dem Handy: nur Schriftart, Größe, Fett, Kursiv, Unterstrichen, Füll- und Schriftfarbe.
                if !app.phone {
                    let __k = icon_button(ui, Icon::Plus, t.text, "Schriftgrad vergrößern", vec2(30.0, 30.0));
                    control_keytip(app, ui, &__k, "home.increaseFontSize");
                    if __k.clicked() {
                        act(app, "home.increaseFontSize", json!({}));
                    }
                    let __k = icon_button(ui, Icon::Minus, t.text, "Schriftgrad verkleinern", vec2(30.0, 30.0));
                    control_keytip(app, ui, &__k, "home.decreaseFontSize");
                    if __k.clicked() {
                        act(app, "home.decreaseFontSize", json!({}));
                    }
                }
            });
            row(ui, |ui| {
                let __k = toggle_button(ui, Icon::Bold, st.font.bold, "Bold");
                control_keytip(app, ui, &__k, "home.bold");
                if __k.clicked() {
                    act(app, "home.bold", json!({}));
                }
                let __k = toggle_button(ui, Icon::Italic, st.font.italic, "Kursiv");
                control_keytip(app, ui, &__k, "home.italic");
                if __k.clicked() {
                    act(app, "home.italic", json!({}));
                }
                let (u, ua) = split_button(ui, Icon::Underline, None, "Unterstrichen");
                control_keytip(app, ui, &ua, "home.underline");
                if u {
                    act(app, "home.underline", json!({}));
                }
                egui::Popup::menu(&ua).show(|ui| {
                    menu_items(
                        app,
                        ui,
                        &[
                            ("Unterstrichen", "home.underline", json!({"style": "single"})),
                            ("Doppelt unterstrichen", "home.underline", json!({"style": "double"})),
                        ],
                    );
                });
                if !app.phone {
                    let __k = toggle_button(ui, Icon::Strike, st.font.strike, "Durchgestrichen");
                    control_keytip(app, ui, &__k, "home.strikethrough");
                    if __k.clicked() {
                        act(app, "home.strikethrough", json!({}));
                    }
                }
                let (b, ba) = split_button(ui, Icon::Borders, None, "Rahmen");
                control_keytip(app, ui, &ba, "home.borders");
                if b {
                    act(app, "home.borders", json!({"preset": app.grid.last_border.clone()}));
                }
                ba.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), "Rahmenvorlagen"));
                // Alt, H, B opens the menu with each item's letter, as Excel's does (#2964); a letter
                // or Esc changes the prefix, which closes it again (`ribbon_keys`).
                let prefix = app.keytips.prefix().unwrap_or_default().to_owned();
                let keyed = keytip_table::opens_menu(&prefix, "home.borders");
                egui::Popup::menu(&ba).open_memory(popup_command(keyed, ba.clicked())).show(|ui| {
                    for (label, preset) in [
                        ("Untere Rahmenlinie", "bottom"),
                        ("Obere Rahmenlinie", "top"),
                        ("Left Border", "left"),
                        ("Right Border", "right"),
                        ("Keine Rahmenlinie", "none"),
                        ("Alle Rahmenlinien", "all"),
                        ("Außenrahmen", "outside"),
                        ("Dicke Rahmenlinie außen", "thickOutside"),
                        ("Rahmenlinie unten doppelt", "doubleBottom"),
                        ("Dicke Rahmenlinie unten", "thickBottom"),
                        ("Rahmenlinie oben und unten", "topBottom"),
                        ("Rahmenlinie oben und dicke Rahmenlinie unten", "topThickBottom"),
                        ("Rahmenlinie oben und doppelte Rahmenlinie unten", "topDoubleBottom"),
                        ("Inside Borders", "inside"),
                    ] {
                        let item = crate::border_preview::preset_button(ui, label, preset);
                        if let Some(sequence) = keytip_table::item_letter_with(&prefix, "home.borders", &json!({"preset": preset})) {
                            keytip(app, ui, sequence, egui::pos2(item.rect.right() - 10.0, item.rect.center().y));
                        }
                        if item.clicked() {
                            app.grid.last_border = preset.to_string();
                            act(app, "home.borders", json!({"preset": preset}));
                        }
                    }
                    ui.separator();
                    let more = ui.button("Weitere Rahmenlinien…");
                    if let Some(sequence) = keytip_table::item_letter(&prefix, "dialog:formatCells") {
                        keytip(app, ui, sequence, egui::pos2(more.rect.right() - 10.0, more.rect.center().y));
                    }
                    if more.clicked() {
                        app.open_dialog("formatCells", json!({"tab": "Border"}));
                    }
                });
                let fill = app.grid.last_fill.clone();
                let fill_c = gridcraft_engine::model::Color::from_hex(&fill).and_then(|c| c.resolve(&Default::default())).map(theme::color32);
                let (f, fa) = split_button(ui, Icon::Fill, fill_c, "Füllfarbe");
                control_keytip(app, ui, &fa, "home.fillColor");
                if f {
                    act(app, "home.fillColor", json!({"color": fill}));
                }
                let forced = invoke(app, "home.fillColor");
                egui::Popup::menu(&fa)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .open_memory(popup_command(forced, fa.clicked()))
                    .show(|ui| {
                        if let Some(c) = color_palette(ui, &theme_colors(app), "Keine Füllung") {
                            if c != "none" {
                                app.grid.last_fill = c.clone();
                            }
                            act(app, "home.fillColor", json!({"color": c}));
                            ui.close();
                        }
                    });
                let fc = app.grid.last_font_color.clone();
                let fc_c = gridcraft_engine::model::Color::from_hex(&fc).and_then(|c| c.resolve(&Default::default())).map(theme::color32);
                let (c, ca) = split_button(ui, Icon::FontColor, fc_c, "Schriftfarbe");
                control_keytip(app, ui, &ca, "home.fontColor");
                if c {
                    act(app, "home.fontColor", json!({"color": fc}));
                }
                let forced = invoke(app, "home.fontColor");
                egui::Popup::menu(&ca)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .open_memory(popup_command(forced, ca.clicked()))
                    .show(|ui| {
                        if let Some(c) = color_palette(ui, &theme_colors(app), "Automatisch") {
                            if c != "none" {
                                app.grid.last_font_color = c.clone();
                            }
                            act(app, "home.fontColor", json!({"color": if c == "none" { "auto".to_string() } else { c }}));
                            ui.close();
                        }
                    });
            });
        });
        crate::widgets::set_roomy(ui, was_roomy);
        sep_t(ui, "Schriftart");
        // Alignment. Feder: roomy like Schriftart, so the two rows fill the group's height.
        let was_roomy = crate::widgets::set_roomy(ui, !app.phone);
        stack_v(ui, |ui| {
            if !app.phone {
                ui.add_space(4.0);
            }
            row(ui, |ui| {
                for (icon, v, id, tip) in [
                    (Icon::AlignTop, VAlign::Top, "home.alignTop", "Oben ausrichten"),
                    (Icon::AlignMiddle, VAlign::Center, "home.alignMiddle", "Zentriert ausrichten"),
                    (Icon::AlignBottom, VAlign::Bottom, "home.alignBottom", "Unten ausrichten"),
                ] {
                    let __k = toggle_button(ui, icon, st.align.v == v, tip);
                    control_keytip(app, ui, &__k, id);
                    if __k.clicked() {
                        act(app, id, json!({}));
                    }
                }
                let o = small_button(ui, Icon::Orientation, "", "Ausrichtung", true);
                control_keytip(app, ui, &o, "home.orientation");
                let forced_o = invoke(app, "home.orientation");
                egui::Popup::menu(&o).open_memory(popup_command(forced_o, o.clicked())).show(|ui| {
                    menu_items(
                        app,
                        ui,
                        &[
                            ("Gegen den Uhrzeigersinn neigen", "home.orientation", json!({"angle": "counterclockwise"})),
                            ("Im Uhrzeigersinn neigen", "home.orientation", json!({"angle": "clockwise"})),
                            ("Vertikaler Text", "home.orientation", json!({"angle": "vertical"})),
                            ("Text nach oben drehen", "home.orientation", json!({"angle": "up"})),
                            ("Text nach unten drehen", "home.orientation", json!({"angle": "down"})),
                            ("Horizontal", "home.orientation", json!({"angle": 0})),
                            ("-", "", json!(null)),
                            ("Zellausrichtung…", "dialog:formatCells", json!({"tab": "Alignment"})),
                        ],
                    );
                });
                // The button and its name stay together when a roomy row spreads its controls.
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let wrap = toggle_button(ui, Icon::Wrap, st.align.wrap, "Zeilenumbruch");
                    control_keytip(app, ui, &wrap, "home.wrapText");
                    if wrap.clicked() {
                        act(app, "home.wrapText", json!({}));
                    }
                    ui.label(egui::RichText::new(app.ui.language.tr("Zeilenumbruch")).font(theme::ui_font(12.5)));
                });
            });
            row(ui, |ui| {
                for (icon, h, id, tip) in [
                    (Icon::AlignLeft, HAlign::Left, "home.alignLeft", "Linksbündig"),
                    (Icon::AlignCenter, HAlign::Center, "home.alignCenter", "Zentriert"),
                    (Icon::AlignRight, HAlign::Right, "home.alignRight", "Rechtsbündig"),
                ] {
                    let response = toggle_button(ui, icon, st.align.h == h, tip);
                    for sequence in keytip_table::control_badges(app.keytips.prefix().unwrap_or_default(), id) {
                        keytip(app, ui, sequence, response.rect.center_bottom());
                    }
                    if response.clicked() {
                        act(app, id, json!({}));
                    }
                }
                let __k = icon_button(ui, Icon::IndentDec, t.text, "Einzug verkleinern", vec2(24.0, 23.0));
                control_keytip(app, ui, &__k, "home.decreaseIndent");
                if __k.clicked() {
                    act(app, "home.decreaseIndent", json!({}));
                }
                let __k = icon_button(ui, Icon::IndentInc, t.text, "Einzug vergrößern", vec2(24.0, 23.0));
                control_keytip(app, ui, &__k, "home.increaseIndent");
                if __k.clicked() {
                    act(app, "home.increaseIndent", json!({}));
                }
                let (m, ma) = small_split_button(ui, Icon::Merge, "Verbinden und zentrieren", "Verbinden und zentrieren");
                control_keytip(app, ui, &ma, "home.mergeCenter");
                if m.clicked() {
                    act(app, "home.mergeCenter", json!({}));
                }
                egui::Popup::menu(&ma).show(|ui| {
                    menu_items(
                        app,
                        ui,
                        &[
                            ("Verbinden und zentrieren", "home.mergeCenter", json!({})),
                            ("Zeilenweise verbinden", "home.mergeAcross", json!({})),
                            ("Zellen verbinden", "home.mergeCells", json!({})),
                            ("Zellverbindung aufheben", "home.unmergeCells", json!({})),
                        ],
                    );
                });
            });
        });
        crate::widgets::set_roomy(ui, was_roomy);
        super::controls::group_title(ui, "Ausrichtung");
    }
    if cells {
        // Number
        stack_v(ui, |ui| {
            number_combo(app, ui, &st);
            row(ui, |ui| {
                let (c, ca) = split_button(ui, Icon::Currency, None, "Buchhaltungszahlenformat");
                control_keytip(app, ui, &ca, "home.accounting");
                if c {
                    act(app, "home.numberFormat", json!({"code": EURO_ACCOUNTING}));
                }
                egui::Popup::menu(&ca).show(|ui| {
                    let mut items: Vec<_> =
                        ACCOUNTING_SYMBOLS.iter().map(|(label, code)| (*label, "home.numberFormat", json!({"code": code}))).collect();
                    items.push(("-", "", json!(null)));
                    items.push(("Weitere Buchhaltungsformate…", "dialog:formatCells", json!({"tab": "Number"})));
                    menu_items(app, ui, &items);
                });
                let __k = icon_button(ui, Icon::Percent, t.text, "Prozentformat", vec2(24.0, 23.0));
                control_keytip(app, ui, &__k, "home.percent");
                if __k.clicked() {
                    act(app, "home.percent", json!({}));
                }
                let __k = icon_button(ui, Icon::Comma, t.text, "Kommaformat", vec2(24.0, 23.0));
                control_keytip(app, ui, &__k, "home.comma");
                if __k.clicked() {
                    act(app, "home.comma", json!({}));
                }
                let __k = icon_button(ui, Icon::DecInc, t.text, "Dezimalstelle hinzufügen", vec2(26.0, 23.0));
                control_keytip(app, ui, &__k, "home.increaseDecimal");
                if __k.clicked() {
                    act(app, "home.increaseDecimal", json!({}));
                }
                let __k = icon_button(ui, Icon::DecDec, t.text, "Dezimalstelle entfernen", vec2(26.0, 23.0));
                control_keytip(app, ui, &__k, "home.decreaseDecimal");
                if __k.clicked() {
                    act(app, "home.decreaseDecimal", json!({}));
                }
            });
        });
        sep_t(ui, "Zahl");
        // Styles
        let cf = big_button(ui, Icon::CondFormat, "Bedingte\nFormatierung", "Bedingte Formatierung", true);
        anchor_keytip(app, ui, &cf, &["home.conditionalFormat", "home.manageRules", "home.clearRules"]);
        egui::Popup::menu(&cf).show(|ui| cf_menu(app, ui));
        let ft = big_button(ui, Icon::FormatTable, "Als Tabelle\nformatieren", "Als Tabelle formatieren", true);
        anchor_keytip(app, ui, &ft, &["table.style"]);
        egui::Popup::menu(&ft).show(|ui| table_gallery(app, ui, "home.formatAsTable"));
        let cs = big_button(ui, Icon::CellStyles, "Zell-\nformate", "Zellenformatvorlagen", true);
        anchor_keytip(app, ui, &cs, &["home.newCellStyle"]);
        egui::Popup::menu(&cs).show(|ui| cell_style_gallery(app, ui));
        sep_t(ui, "Formatvorlagen");
        // Cells
        stack(ui, |ui| {
            let ins = small_button(ui, Icon::Insert, "Einfügen", "Einfügen", true);
            for sequence in keytip_table::group_extension(
                app.keytips.prefix().unwrap_or_default(),
                &["dialog:insertCells", "home.insertRows", "home.insertColumns", "home.insertSheet"],
            ) {
                keytip(app, ui, sequence, ins.rect.center_bottom());
            }
            egui::Popup::menu(&ins).show(|ui| {
                menu_items(
                    app,
                    ui,
                    &[
                        ("Zellen einfügen…", "dialog:insertCells", json!({})),
                        ("Blattzeilen einfügen", "home.insertRows", json!({})),
                        ("Blattspalten einfügen", "home.insertColumns", json!({})),
                        ("Blatt einfügen", "home.insertSheet", json!({})),
                    ],
                );
            });
            let del = small_button(ui, Icon::Delete, "Löschen", "Löschen", true);
            for sequence in keytip_table::group_extension(
                app.keytips.prefix().unwrap_or_default(),
                &["dialog:deleteCells", "home.deleteRows", "home.deleteColumns", "home.deleteSheet"],
            ) {
                keytip(app, ui, sequence, del.rect.center_bottom());
            }
            egui::Popup::menu(&del).show(|ui| {
                menu_items(
                    app,
                    ui,
                    &[
                        ("Zellen löschen…", "dialog:deleteCells", json!({})),
                        ("Blattzeilen löschen", "home.deleteRows", json!({})),
                        ("Blattspalten löschen", "home.deleteColumns", json!({})),
                        ("Blatt löschen", "home.deleteSheet", json!({})),
                    ],
                );
            });
            let fmt = small_button(ui, Icon::Format, "Format", "Format", true);
            for sequence in keytip_table::group_extension(
                app.keytips.prefix().unwrap_or_default(),
                &[
                    "dialog:rowHeight",
                    "home.autofitRowHeight",
                    "dialog:columnWidth",
                    "home.autofitColumnWidth",
                    "dialog:defaultWidth",
                    "home.hideRows",
                    "home.hideColumns",
                    "home.unhideRows",
                    "home.unhideColumns",
                    "sheet.hide",
                    "sheet.unhide",
                    "dialog:renameSheet",
                    "dialog:moveSheet",
                    "dialog:protectSheet",
                    "home.lockCell",
                    "dialog:formatCells",
                ],
            ) {
                keytip(app, ui, sequence, fmt.rect.center_bottom());
            }
            let format_keys = matches!(app.keytips.prefix(), Some("HO" | "OC"));
            let mut format_popup = egui::Popup::menu(&fmt);
            if format_keys {
                format_popup = format_popup.open_memory(egui::SetOpenCommand::Bool(true));
            }
            let protect_label = if app.active_sheet_protected() { "Unprotect Sheet…" } else { "Blatt schützen…" };
            format_popup.show(|ui| {
                menu_items(
                    app,
                    ui,
                    &[
                        ("Zeilenhöhe…", "dialog:rowHeight", json!({})),
                        ("Zeilenhöhe automatisch anpassen", "home.autofitRowHeight", json!({})),
                        ("Spaltenbreite…", "dialog:columnWidth", json!({})),
                        ("Spaltenbreite automatisch anpassen", "home.autofitColumnWidth", json!({})),
                        ("Standardbreite…", "dialog:defaultWidth", json!({})),
                        ("-", "", json!(null)),
                        ("Zeilen ausblenden", "home.hideRows", json!({})),
                        ("Spalten ausblenden", "home.hideColumns", json!({})),
                        ("Zeilen einblenden", "home.unhideRows", json!({})),
                        ("Spalten einblenden", "home.unhideColumns", json!({})),
                        ("Blatt ausblenden", "sheet.hide", json!({})),
                        ("Blatt einblenden…", "sheet.unhide", json!({})),
                        ("-", "", json!(null)),
                        ("Blatt umbenennen", "dialog:renameSheet", json!({})),
                        ("Blatt verschieben oder kopieren…", "dialog:moveSheet", json!({})),
                        ("-", "", json!(null)),
                        (protect_label, "dialog:protectSheet", json!({})),
                        ("Zelle sperren", "home.lockCell", json!({})),
                        ("Zellen formatieren…", "dialog:formatCells", json!({})),
                    ],
                );
            });
        });
        sep_t(ui, "Zellen");
        // Editing
        stack(ui, |ui| {
            let (s, sa) = crate::widgets::big_split_button(ui, Icon::Sum, "Summe", "AutoSumme");
            control_keytip(app, ui, &sa, "formulas.autoSum");
            if s.clicked() {
                act(app, "formulas.autoSum", json!({}));
            }
            egui::Popup::menu(&sa).show(|ui| crate::function_library::auto_sum_menu(app, ui));
            let fill = small_button(ui, Icon::FillDown, "Füllen", "Füllen", true);
            for sequence in keytip_table::group_extension(
                app.keytips.prefix().unwrap_or_default(),
                &["edit.fillDown", "edit.fillRight", "edit.fillUp", "edit.fillLeft", "dialog:series", "edit.flashFill"],
            ) {
                keytip(app, ui, sequence, fill.rect.center_bottom());
            }
            egui::Popup::menu(&fill).show(|ui| {
                menu_items(
                    app,
                    ui,
                    &[
                        ("Nach unten", "edit.fillDown", json!({})),
                        ("Rechts", "edit.fillRight", json!({})),
                        ("Nach oben", "edit.fillUp", json!({})),
                        ("Links", "edit.fillLeft", json!({})),
                        ("Reihe…", "dialog:series", json!({})),
                        ("Blitzvorschau", "edit.flashFill", json!({})),
                    ],
                );
            });
            let clear = small_button(ui, Icon::Eraser, "Löschen", "Löschen", true);
            for sequence in keytip_table::group_extension(
                app.keytips.prefix().unwrap_or_default(),
                &["edit.clearAll", "edit.clearFormats", "edit.clearContents", "edit.clearComments", "edit.clearHyperlinks"],
            ) {
                keytip(app, ui, sequence, clear.rect.center_bottom());
            }
            egui::Popup::menu(&clear).show(|ui| {
                menu_items(
                    app,
                    ui,
                    &[
                        ("Alles löschen", "edit.clearAll", json!({})),
                        ("Formate löschen", "edit.clearFormats", json!({})),
                        ("Inhalte löschen", "edit.clearContents", json!({})),
                        ("Kommentare und Notizen löschen", "edit.clearComments", json!({})),
                        ("Hyperlinks löschen", "edit.clearHyperlinks", json!({})),
                    ],
                );
            });
        });
        let sf = big_button(ui, Icon::SortFilter, "Sortieren und\nFiltern", "Sortieren und Filtern", true);
        for sequence in keytip_table::group_extension(
            app.keytips.prefix().unwrap_or_default(),
            &["data.sortAscending", "data.sortDescending", "dialog:sort", "data.filter", "data.clearFilter", "data.reapply"],
        ) {
            keytip(app, ui, sequence, sf.rect.center_bottom());
        }
        egui::Popup::menu(&sf).show(|ui| {
            menu_items(
                app,
                ui,
                &[
                    ("Von A bis Z sortieren", "data.sortAscending", json!({})),
                    ("Von Z bis A sortieren", "data.sortDescending", json!({})),
                    ("Benutzerdefiniertes Sortieren…", "dialog:sort", json!({})),
                    ("-", "", json!(null)),
                    ("Filtern", "data.filter", json!({})),
                    ("Löschen", "data.clearFilter", json!({})),
                    ("Erneut anwenden", "data.reapply", json!({})),
                ],
            );
        });
        let fs = big_button(ui, Icon::Find, "Suchen und\nAuswählen", "Suchen und Auswählen", true);
        for sequence in keytip_table::group_extension(
            app.keytips.prefix().unwrap_or_default(),
            &["dialog:find", "dialog:goTo", "dialog:goToSpecial", "edit.goToSpecial"],
        ) {
            keytip(app, ui, sequence, fs.rect.center_bottom());
        }
        egui::Popup::menu(&fs).show(|ui| {
            menu_items(
                app,
                ui,
                &[
                    ("Suchen…", "dialog:find", json!({})),
                    ("Ersetzen…", "dialog:find", json!({"replace": true})),
                    ("Gehe zu…", "dialog:goTo", json!({})),
                    ("Inhalte auswählen…", "dialog:goToSpecial", json!({})),
                    ("-", "", json!(null)),
                    ("Formulas", "edit.goToSpecial", json!({"kind": "formulas"})),
                    ("Notizen", "edit.goToSpecial", json!({"kind": "notes"})),
                    ("Bedingte Formatierung", "edit.goToSpecial", json!({"kind": "conditionalFormats"})),
                    ("Konstanten", "edit.goToSpecial", json!({"kind": "constants"})),
                    ("Datenüberprüfung", "edit.goToSpecial", json!({"kind": "dataValidation"})),
                ],
            );
        });
        super::controls::group_title(ui, "Bearbeiten");
    }
}

fn font_combo(app: &mut SheetApp, ui: &mut Ui, st: &Style) {
    let name = st.font.name.clone();
    let roomy = crate::widgets::roomy(ui);
    let size = if roomy { [180.0, 30.0] } else { [150.0, 24.0] };
    // Feder: type a name, the list suggests the matching fonts (Enter takes the first).
    let t = Tokens::get(ui.ctx());
    let w = ui.visuals().widgets.clone();
    let look = crate::font_box::FontBoxLook {
        size: vec2(size[0], size[1]),
        fill: w.inactive.weak_bg_fill,
        border: w.inactive.bg_stroke.color,
        border_hover: w.hovered.bg_stroke.color,
        text: t.text,
        faint: t.text_dim,
        font: theme::ui_font(if roomy { 13.5 } else { 12.5 }),
    };
    let fams = crate::fonts::families();
    let label = |k: usize| fams.get(k).cloned().unwrap_or_default();
    let picked = crate::font_box::font_box(ui, "tabelle_font", "Schriftart", &name, &fams, &label, true, &look);
    crate::widgets::note_roomy_item(ui);
    if invoke(app, "home.fontName") {
        ui.memory_mut(|m| m.request_focus(egui::Id::new(("feder_font_box", "tabelle_font")).with("field")));
    }
    if let Some(value) = picked {
        act(app, "home.fontName", json!({"name": value}));
    }
}

pub const FONTS: &[&str] = &[
    "Aptos",
    "Aptos Narrow",
    "Arial",
    "Calibri",
    "Cambria",
    "Candara",
    "Consolas",
    "Courier New",
    "Garamond",
    "Georgia",
    "Helvetica",
    "Helvetica Neue",
    "Segoe UI",
    "Tahoma",
    "Times New Roman",
    "Trebuchet MS",
    "Verdana",
];

/// Excel's size box: type a size and press Enter to apply exactly that number (the command refuses
/// sizes outside 1 to 409), Escape or clicking away reverts; the arrow opens the standard sizes.
fn size_combo(app: &mut SheetApp, ui: &mut Ui, st: &Style) {
    let t = Tokens::get(ui.ctx());
    let size = st.font.size;
    let current = if size.fract() == 0.0 { format!("{}", size as i32) } else { format!("{size}") };
    let field = egui::Id::unique("gridcraft.font_size_box");
    let draft = field.with("draft");
    let mut text = ui.data_mut(|d| d.get_temp::<String>(draft)).unwrap_or_else(|| current.clone());
    // One frame like the Font name box beside it (same fill, border, height and corners), with the
    // text field and the dropdown arrow inside it, as in Excel.
    let (frame, _) = ui.allocate_exact_size(if crate::widgets::roomy(ui) { vec2(58.0, 30.0) } else { vec2(52.0, 24.0) }, egui::Sense::hover());
    crate::widgets::note_roomy_item(ui);
    // Painted once the field's focus and hover are known, but beneath the field and the arrow.
    let bg = ui.painter().add(egui::Shape::Noop);
    let text_rect = Rect::from_min_max(frame.min, egui::pos2(frame.right() - 16.0, frame.bottom()));
    let arrow_rect = Rect::from_min_max(egui::pos2(frame.right() - 16.0, frame.top() + 1.0), egui::pos2(frame.right() - 1.0, frame.bottom() - 1.0));
    let mut field_ui =
        ui.new_child(egui::UiBuilder::new().max_rect(text_rect.shrink2(vec2(6.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    // The text edit is `interact_size.y` tall and puts its text at the top of that unless told
    // otherwise: center it, on the Font name's baseline (#3155).
    let out = egui::TextEdit::singleline(&mut text)
        .id(field)
        .font(theme::ui_font(12.5))
        .frame(egui::Frame::NONE)
        .align(egui::Align2::LEFT_CENTER)
        .desired_width(text_rect.width() - 12.0)
        .show(&mut field_ui);
    let resp = out.response;
    ui.ctx().accesskit_node_builder(resp.id, |node| node.set_label(app.ui.language.tr("Schriftgröße")));
    control_keytip(app, ui, &resp, "home.fontSize");
    if invoke(app, "home.fontSize") {
        ui.memory_mut(|m| m.request_focus(field));
    }
    if resp.gained_focus() {
        // Typing replaces the size, as in Excel, whether the box was clicked or reached by keytip.
        let mut state = out.state;
        state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(text.chars().count()))));
        state.store(ui.ctx(), field);
    }
    if resp.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(draft));
        // Consume the Enter so the grid behind does not also move the active cell down.
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter))
            && let Some(v) = text.trim().parse::<f64>().ok().filter(|v| v.is_finite())
        {
            act(app, "home.fontSize", json!({"size": v}));
        }
    } else if resp.has_focus() {
        ui.data_mut(|d| d.insert_temp(draft, text));
    } else {
        ui.data_mut(|d| d.remove::<String>(draft));
    }
    let mut arrow_ui = ui.new_child(egui::UiBuilder::new().max_rect(arrow_rect));
    let arrow = icon_button(&mut arrow_ui, Icon::Chevron, t.text_dim, "Schriftgröße", arrow_rect.size());
    let visuals = ui.style().visuals.clone();
    let looks = if resp.has_focus() || ui.rect_contains_pointer(frame) { &visuals.widgets.hovered } else { &visuals.widgets.inactive };
    let stroke = if resp.has_focus() { visuals.selection.stroke } else { looks.bg_stroke };
    ui.painter().set(bg, egui::epaint::RectShape::new(frame, looks.corner_radius, looks.weak_bg_fill, stroke, egui::StrokeKind::Inside));
    arrow.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), "Schriftgröße"));
    let sizes = [8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 22.0, 24.0, 26.0, 28.0, 36.0, 48.0, 72.0];
    let labels: Vec<String> = sizes.iter().map(|s| format!("{}", *s as i32)).collect();
    let items: Vec<(&str, String)> = labels.iter().map(|s| (s.as_str(), s.clone())).collect();
    if let ComboResult::Picked(value) = list_combo(ui, &arrow, frame, "size", &current, &items)
        && let Ok(v) = value.parse::<f32>()
    {
        act(app, "home.fontSize", json!({"size": v}));
    }
}

fn number_combo(app: &mut SheetApp, ui: &mut Ui, st: &Style) {
    let code = st.num_fmt.as_str().to_string();
    let kind = gridcraft_engine::display::number_format(&code).kind();
    let current = format!("{kind:?}");
    let lang = app.ui.language;
    let sample = app.session.active().and_then(|d| d.wb.active().map(|sh| sh.value(d.selection.active))).unwrap_or_default();
    let resp = ui.add_sized([150.0, 24.0], egui::Button::new(egui::RichText::new(lang.tr(&current)).font(theme::ui_font(12.5))));
    control_keytip(app, ui, &resp, "home.numberFormat");
    let forced = invoke(app, "home.numberFormat");
    let names = ["General", "Number", "Currency", "Accounting", "Short Date", "Long Date", "Time", "Percentage", "Fraction", "Scientific", "Text"];
    let items: Vec<(&str, String)> = names
        .iter()
        .map(|n| {
            let code = gridcraft_engine::cmd::format::format_code_for(n);
            let preview = app.session.active().map(|d| gridcraft_engine::display::format(&sample, code, &d.wb).text).unwrap_or_default();
            (*n, format!("{:<12}   {preview}", lang.tr(n)))
        })
        .chain(std::iter::once(("__more", format!("{:>12}", lang.tr("Weitere Zahlenformate…")))))
        .collect();
    if let ComboResult::Picked(value) = editable_combo(ui, &resp, "number", &current, &items, forced) {
        match value.as_str() {
            "__more" => app.open_dialog("formatCells", json!({"tab": "Number"})),
            n => act(app, "home.numberFormat", json!({"format": n})),
        }
    }
}

fn cf_menu(app: &mut SheetApp, ui: &mut Ui) {
    ui.menu_button("Regeln zum Hervorheben von Zellen", |ui| {
        for (label, op) in [("Größer als…", "greater"), ("Kleiner als…", "less"), ("Zwischen…", "between"), ("Gleich…", "equal")] {
            if ui.button(label).clicked() {
                app.open_dialog("cfQuick", json!({"type": "cellIs", "operator": op, "title": label}));
            }
        }
        if ui.button("Textinhalt…").clicked() {
            app.open_dialog("cfQuick", json!({"type": "containsText", "title": "Text that Contains"}));
        }
        if ui.button("Datum…").clicked() {
            app.open_dialog("cfQuick", json!({"type": "timePeriod", "title": "A Date Occurring"}));
        }
        if ui.button("Doppelte Werte…").clicked() {
            act(app, "home.conditionalFormat", json!({"rule": {"type": "duplicate"}}));
        }
    });
    ui.menu_button("Obere/untere Regeln", |ui| {
        menu_items(
            app,
            ui,
            &[
                ("Obere 10 Elemente", "home.conditionalFormat", json!({"rule": {"type": "top10", "rank": 10}})),
                ("Obere 10 %", "home.conditionalFormat", json!({"rule": {"type": "top10", "rank": 10, "percent": true}})),
                ("Untere 10 Elemente", "home.conditionalFormat", json!({"rule": {"type": "top10", "rank": 10, "bottom": true}})),
                ("Untere 10 %", "home.conditionalFormat", json!({"rule": {"type": "top10", "rank": 10, "bottom": true, "percent": true}})),
                ("Überdurchschnittlich", "home.conditionalFormat", json!({"rule": {"type": "aboveAverage"}})),
                ("Unterdurchschnittlich", "home.conditionalFormat", json!({"rule": {"type": "aboveAverage", "below": true}})),
            ],
        );
    });
    ui.menu_button("Datenbalken", |ui| {
        for (label, c) in
            [("Blau", "#638EC6"), ("Grün", "#63BE7B"), ("Rot", "#F8696B"), ("Orange", "#FFB628"), ("Hellblau", "#008AEF"), ("Lila", "#D6007B")]
        {
            if ui.button(label).clicked() {
                act(app, "home.conditionalFormat", json!({"rule": {"type": "dataBar", "color": c}}));
            }
        }
    });
    ui.menu_button("Farbskalen", |ui| {
        for (label, cols) in [
            ("Grün - Gelb - Rot", vec!["#63BE7B", "#FFEB84", "#F8696B"]),
            ("Rot - Gelb - Grün", vec!["#F8696B", "#FFEB84", "#63BE7B"]),
            ("Grün - Weiß - Rot", vec!["#63BE7B", "#FCFCFF", "#F8696B"]),
            ("Blau - Weiß - Rot", vec!["#5A8AC6", "#FCFCFF", "#F8696B"]),
            ("Weiß - Grün", vec!["#FCFCFF", "#63BE7B"]),
            ("Weiß - Rot", vec!["#FCFCFF", "#F8696B"]),
        ] {
            if ui.button(label).clicked() {
                act(app, "home.conditionalFormat", json!({"rule": {"type": "colorScale", "colors": cols}}));
            }
        }
    });
    ui.menu_button("Symbolsätze", |ui| {
        for (label, set) in [
            ("3 Arrows", "3Arrows"),
            ("3 Traffic Lights", "3TrafficLights1"),
            ("3 Symbols", "3Symbols"),
            ("4 Ratings", "4Rating"),
            ("5 Arrows", "5Arrows"),
            ("5 Quarters", "5Quarters"),
        ] {
            if ui.button(label).clicked() {
                act(app, "home.conditionalFormat", json!({"rule": {"type": "iconSet", "set": set}}));
            }
        }
    });
    ui.separator();
    if ui.button("Neue Regel…").clicked() {
        app.open_dialog("cfQuick", json!({"type": "expression", "title": "New Formatting Rule"}));
    }
    ui.menu_button("Regeln löschen", |ui| {
        menu_items(
            app,
            ui,
            &[
                ("Regeln in den ausgewählten Zellen löschen", "home.clearRules", json!({})),
                ("Regeln im gesamten Blatt löschen", "home.clearRules", json!({"sheet": true})),
            ],
        );
    });
    if ui.button("Regeln verwalten…").clicked() {
        app.open_dialog("manageRules", json!({}));
    }
}

#[cfg(test)]
mod accounting_symbol_tests {
    use super::*;
    use gridcraft_engine::core::{DateSystem, Value};
    use gridcraft_engine::numfmt::{NumberFormat, format_value};

    #[test]
    fn accounting_dropdown_offers_the_issue_currencies_with_excel_codes() {
        // #1063: label, Excel's [$symbol-LCID] tag, and 1234.5 as Excel shows it (fill and the
        // `_-` padding aside). The yen and won have no minor unit, so their codes show no decimals.
        for (label, tag, shown) in [
            ("Rp Indonesian", "[$Rp-421]", "Rp1,234.50"),
            ("₹ English (India)", "[$₹-4009]", "₹1,234.50"),
            ("₩ Korean", "[$₩-412]", "₩1,235"),
            ("¥ Chinese (PRC)", "[$¥-804]", "¥1,234.50"),
            ("¥ Japanese", "[$¥-411]", "¥1,235"),
        ] {
            let code = ACCOUNTING_SYMBOLS.iter().find(|(l, _)| *l == label).map(|(_, c)| *c);
            let Some(code) = code else { panic!("{label} is not in the Accounting dropdown") };
            assert!(code.split(';').take(3).all(|section| section.contains(tag)), "{label}: {code}");
            let out = format_value(&Value::Number(1234.5), &NumberFormat::parse(code), DateSystem::D1900);
            assert_eq!(out.text.trim(), shown, "{label}");
            let symbol = tag.trim_start_matches("[$").split('-').next().unwrap_or_default();
            assert_eq!(out.fill.map(|(c, at)| (c, out.text[..at].trim_start())), Some((' ', symbol)), "{label}");
        }
    }
}
