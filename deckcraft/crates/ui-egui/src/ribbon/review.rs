use super::{Icon, SlideApp, Ui, Value, big, big_button, big_button_ex, enabled, json, run, small_button, tip};

fn comment_nav(app: &mut SlideApp, ui: &mut Ui, forward: bool) {
    let (icon, label, id) = if forward { (Icon::NextComment, "Weiter", "comment.next") } else { (Icon::PrevComment, "Zurück", "comment.prev") };
    if small_button(ui, icon, label, enabled(app, id), false).on_hover_text(tip(id, label)).clicked() {
        let params = match app.ui.comment_focus {
            Some((slide, index)) if app.session.active().is_some_and(|d| d.selection.slide == slide) => json!({"slide": slide, "index": index}),
            _ => json!({}),
        };
        if let Ok(v) = app.run(id, params)
            && let (Some(slide), Some(index)) = (v.get("slide").and_then(Value::as_u64), v.get("index").and_then(Value::as_u64))
            && let (Ok(slide), Ok(index)) = (usize::try_from(slide), usize::try_from(index))
        {
            app.ui.comment_focus = Some((slide, index));
            app.ui.pane = Some("comments".into());
        }
    }
}

pub(super) fn review(app: &mut SlideApp, ui: &mut Ui) {
    crate::widgets::group_t(ui, "Dokumentprüfung", |ui| {
        big(app, ui, Icon::Spelling, "Rechtschreibung", "app.dialog", json!({"id": "spelling"}));
        big(app, ui, Icon::Thesaurus, "Thesaurus", "review.thesaurusPane", json!({}));
    });
    crate::widgets::group_t(ui, "Barrierefreiheit", |ui| {
        big(app, ui, Icon::Accessibility, "Barrierefreiheit\nprüfen", "app.dialog", json!({"id": "accessibility"}));
    });
    crate::widgets::group_t(ui, "Sprache", |ui| {
        big(app, ui, Icon::Language, "Sprache", "app.dialog", json!({"id": "language"}));
    });
    crate::widgets::group_t(ui, "Vergleichen", |ui| {
        big(app, ui, Icon::Compare, "Vergleichen", "app.compareDialog", json!({}));
        let comparing = enabled(app, "review.endCompare");
        if big_button(ui, Icon::Check, "Alle\nannehmen", comparing).clicked() {
            run(app, "review.accept", json!({"all": true}));
        }
        if big_button(ui, Icon::Close, "Überprüfung\nbeenden", comparing).clicked() {
            run(app, "review.endCompare", json!({}));
            if app.ui.pane.as_deref() == Some("revisions") {
                app.ui.pane = None;
            }
        }
    });
    crate::widgets::group_t(ui, "Kommentare", |ui| {
        big(app, ui, Icon::NewComment, "Neuer\nKommentar", "app.dialog", json!({"id": "comment"}));
        crate::widgets::stack(ui, |ui| {
            comment_nav(app, ui, false);
            comment_nav(app, ui, true);
        });
        big(app, ui, Icon::DeleteComment, "Löschen", "comment.delete", json!({}));
        let show = app.ui.pane.as_deref() == Some("comments");
        if big_button_ex(ui, Icon::ShowComments, "Kommentare\nanzeigen", true, false, show).0.clicked() {
            let _ = app.run("view.pane", json!({"pane": "comments", "toggle": true}));
        }
    });
}
