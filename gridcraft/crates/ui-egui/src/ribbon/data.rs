use super::controls::{act, control_keytip, keytip, menu_items, sep_t, stack, stack_v};
use super::{Icon, SheetApp, Ui, big_button, json, keytip_table, small_button};

pub(super) fn data(app: &mut SheetApp, ui: &mut Ui) {
    let gd = big_button(ui, Icon::Folder, "Daten abrufen\n(Text/CSV)", "Text- oder CSV-Datei importieren", false);
    control_keytip(app, ui, &gd, "data.getData");
    if gd.clicked() {
        app.open_dialog("open", json!({}));
    }
    sep_t(ui, "Daten abrufen");
    stack(ui, |ui| {
        let __k = small_button(ui, Icon::SortAsc, "", "Von A bis Z sortieren", false);
        control_keytip(app, ui, &__k, "data.sortAscending");
        if __k.clicked() {
            act(app, "data.sortAscending", json!({}));
        }
        let __k = small_button(ui, Icon::SortDesc, "", "Von Z bis A sortieren", false);
        control_keytip(app, ui, &__k, "data.sortDescending");
        if __k.clicked() {
            act(app, "data.sortDescending", json!({}));
        }
    });
    let __k = big_button(ui, Icon::SortFilter, "Sortieren", "Benutzerdefiniertes Sortieren", false);
    control_keytip(app, ui, &__k, "dialog:sort");
    if __k.clicked() {
        app.open_dialog("sort", json!({}));
    }
    let __k = big_button(ui, Icon::Filter, "Filtern", "Filtern", false);
    control_keytip(app, ui, &__k, "data.filter");
    if __k.clicked() {
        act(app, "data.filter", json!({}));
    }
    stack_v(ui, |ui| {
        let __k = small_button(ui, Icon::Eraser, "Löschen", "Filter löschen", false);
        control_keytip(app, ui, &__k, "data.clearFilter");
        if __k.clicked() {
            act(app, "data.clearFilter", json!({}));
        }
        let __k = small_button(ui, Icon::Redo, "Erneut anwenden", "Erneut anwenden", false);
        control_keytip(app, ui, &__k, "data.reapply");
        if __k.clicked() {
            act(app, "data.reapply", json!({}));
        }
        let __k = small_button(ui, Icon::Filter, "Erweitert", "Spezialfilter", false);
        control_keytip(app, ui, &__k, "dialog:advancedFilter");
        if __k.clicked() {
            app.open_dialog("advancedFilter", json!({}));
        }
    });
    sep_t(ui, "Sortieren und Filtern");
    let __k = big_button(ui, Icon::TextColumns, "Text in\nSpalten", "Text in Spalten", false);
    control_keytip(app, ui, &__k, "dialog:textToColumns");
    if __k.clicked() {
        app.open_dialog("textToColumns", json!({}));
    }
    let __k = big_button(ui, Icon::FillDown, "Blitz-\nvorschau", "Blitzvorschau", false);
    control_keytip(app, ui, &__k, "edit.flashFill");
    if __k.clicked() {
        act(app, "edit.flashFill", json!({}));
    }
    let __k = big_button(ui, Icon::Duplicates, "Duplikate\nentfernen", "Duplikate entfernen", false);
    control_keytip(app, ui, &__k, "dialog:removeDuplicates");
    if __k.clicked() {
        app.open_dialog("removeDuplicates", json!({}));
    }
    let dv = big_button(ui, Icon::Validation, "Daten-\nüberprüfung", "Datenüberprüfung", true);
    for sequence in keytip_table::group_extension(app.keytips.prefix().unwrap_or_default(), &["data.validation", "data.circleInvalid"]) {
        keytip(app, ui, sequence, dv.rect.center_bottom());
    }
    egui::Popup::menu(&dv).show(|ui| {
        menu_items(
            app,
            ui,
            &[
                ("Datenüberprüfung…", "dialog:dataValidation", json!({})),
                ("Ungültige Daten einkreisen", "data.circleInvalid", json!({})),
                ("Datenüberprüfung löschen", "data.validation", json!({"clear": true})),
            ],
        );
    });
    sep_t(ui, "Datentools");
    let wi = big_button(ui, Icon::Calc, "Was-wäre-wenn-\nAnalyse", "Was-wäre-wenn-Analyse", true);
    for sequence in
        keytip_table::group_extension(app.keytips.prefix().unwrap_or_default(), &["dialog:goalSeek", "data.scenarioManager", "data.dataTable"])
    {
        keytip(app, ui, sequence, wi.rect.center_bottom());
    }
    egui::Popup::menu(&wi).show(|ui| {
        menu_items(
            app,
            ui,
            &[
                ("Zielwertsuche…", "dialog:goalSeek", json!({})),
                ("Szenario-Manager…", "data.scenarioManager", json!({})),
                ("Datentabelle…", "data.dataTable", json!({})),
            ],
        );
    });
    if big_button(ui, Icon::ChartLine, "Prognose-\nblatt", "Prognoseblatt", false).clicked() {
        app.open_dialog("forecastSheet", json!({}));
    }
    sep_t(ui, "Prognose");
    stack_v(ui, |ui| {
        let __k = small_button(ui, Icon::Group, "Gruppieren", "Gruppieren", false);
        control_keytip(app, ui, &__k, "data.group");
        if __k.clicked() {
            act(app, "data.group", json!({}));
        }
        let __k = small_button(ui, Icon::Ungroup, "Gruppierung aufheben", "Gruppierung aufheben", false);
        control_keytip(app, ui, &__k, "data.ungroup");
        if __k.clicked() {
            act(app, "data.ungroup", json!({}));
        }
        let __k = small_button(ui, Icon::Subtotal, "Teilergebnis", "Teilergebnis", false);
        control_keytip(app, ui, &__k, "dialog:subtotal");
        if __k.clicked() {
            app.open_dialog("subtotal", json!({}));
        }
    });
    stack_v(ui, |ui| {
        if small_button(ui, Icon::Plus, "Details anzeigen", "Details anzeigen", false).clicked() {
            act(app, "data.showDetail", json!({}));
        }
        if small_button(ui, Icon::Minus, "Details ausblenden", "Details ausblenden", false).clicked() {
            act(app, "data.hideDetail", json!({}));
        }
        if small_button(ui, Icon::Settings, "Einstellungen", "Gliederungseinstellungen", false).clicked() {
            app.open_dialog("outlineSettings", json!({}));
        }
    });
    sep_t(ui, "Gliederung");
    if big_button(ui, Icon::ChartBar, "Daten-\nanalyse", "Datenanalyse", false).clicked() {
        app.open_dialog("analysisToolPak", json!({}));
    }
    if big_button(ui, Icon::Function, "Solver", "Solver", false).clicked() {
        app.open_dialog("solver", json!({}));
    }
    super::controls::group_title(ui, "Analyse");
}
