use super::controls::{act, anchor_keytip, control_keytip, menu_items, sep_t, stack};
use super::{Icon, SheetApp, Stroke, StrokeKind, Tokens, Ui, big_button, json, small_button};

pub(super) fn review(app: &mut SheetApp, ui: &mut Ui) {
    let __k = big_button(ui, Icon::Spell, "Rechtschreibung", "Rechtschreibung (F7)", false);
    control_keytip(app, ui, &__k, "dialog:spelling");
    if __k.clicked() {
        app.open_dialog("spelling", json!({}));
    }
    let __k = big_button(ui, Icon::Calc, "Arbeitsmappen-\nstatistik", "Arbeitsmappenstatistik", false);
    control_keytip(app, ui, &__k, "statistics");
    if __k.clicked() {
        app.open_dialog("statistics", json!({}));
    }
    let __k = big_button(ui, Icon::Validation, "Barrierefreiheit\nprüfen", "Barrierefreiheit prüfen", false);
    control_keytip(app, ui, &__k, "dialog:accessibility");
    if __k.clicked() {
        app.open_dialog("accessibility", json!({}));
    }
    sep_t(ui, "Dokumentprüfung");
    let __k = big_button(ui, Icon::Comment, "Neuer\nKommentar", "Neuer Kommentar", false);
    control_keytip(app, ui, &__k, "dialog:comment");
    if __k.clicked() {
        app.open_dialog("comment", json!({"threaded": true}));
    }
    let __k = big_button(ui, Icon::Delete, "Löschen", "Kommentar löschen", false);
    control_keytip(app, ui, &__k, "review.deleteComment");
    if __k.clicked() {
        act(app, "review.deleteComment", json!({}));
    }
    stack(ui, |ui| {
        for (icon, label, tip, id) in [
            (Icon::Left, "Zurück", "Vorheriger Kommentar", "review.previousComment"),
            (Icon::Right, "Weiter", "Nächster Kommentar", "review.nextComment"),
        ] {
            if small_button(ui, icon, label, tip, false).clicked() {
                act(app, id, json!({}));
                app.grid.ensure_visible = true;
            }
        }
    });
    let shown = app.session.comments_pane;
    let r = big_button(ui, Icon::Comment, "Kommentare\nanzeigen", "Kommentarbereich", false);
    if shown {
        ui.painter().rect_stroke(r.rect, 5.0, Stroke::new(2.0, Tokens::get(ui.ctx()).accent), StrokeKind::Inside);
    }
    if r.clicked() {
        act(app, "review.showComments", json!({"on": !shown}));
        if app.session.comments_pane {
            app.grid.pane = None;
        }
    }
    let notes = big_button(ui, Icon::Note, "Notizen", "Notizen", true);
    anchor_keytip(app, ui, &notes, &["review.nextComment"]);
    egui::Popup::menu(&notes).show(|ui| {
        menu_items(
            app,
            ui,
            &[
                ("Neue Notiz", "dialog:comment", json!({"threaded": false})),
                ("Notiz anzeigen/ausblenden", "review.showNote", json!({})),
                ("Alle Notizen anzeigen", "review.showAllNotes", json!({})),
                ("-", "", json!({})),
                ("In Kommentare konvertieren", "review.convertToComments", json!({})),
            ],
        );
    });
    sep_t(ui, "Kommentare");
    let protected = app.active_sheet_protected();
    let __k = big_button(ui, Icon::Lock, if protected { "Blattschutz\naufheben" } else { "Blatt\nschützen" }, "Blatt schützen", false);
    control_keytip(app, ui, &__k, "dialog:protectSheet");
    if __k.clicked() {
        app.open_dialog("protectSheet", json!({}));
    }
    let __k = big_button(ui, Icon::Book, "Arbeitsmappe\nschützen", "Arbeitsmappenstruktur schützen", false);
    control_keytip(app, ui, &__k, "review.protectWorkbook");
    if __k.clicked() {
        crate::backstage::protect_workbook(app);
    }
    if big_button(ui, Icon::Validation, "Bearbeiten von\nBereichen zulassen", "Bearbeiten von Bereichen zulassen", false).clicked() {
        app.open_dialog("allowEditRanges", json!({}));
    }
    super::controls::group_title(ui, "Schützen");
}
