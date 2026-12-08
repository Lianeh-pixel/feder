use super::{Icon, SlideApp, Ui, big, big_button, big_button_ex, json, run};

// ---------- Slide Show / Record / Review / View ----------

pub(super) fn slide_show(app: &mut SlideApp, ui: &mut Ui) {
    crate::widgets::group_t(ui, "Präsentation starten", |ui| {
        if big_button(ui, Icon::PlayFromStart, "Von Beginn\nan", true).clicked() {
            app.start_show(app.show_start_index(), false);
        }
        if big_button(ui, Icon::PlayFromCurrent, "Ab aktueller\nFolie", true).clicked() {
            let i = app.session.active().map(|d| d.selection.slide).unwrap_or(0);
            app.start_show(i, false);
        }
        let on = app.ui.presenter_view;
        if big_button_ex(ui, Icon::PresenterView, "Referenten-\nansicht", true, false, on).0.clicked() {
            app.ui.presenter_view = !on;
        }
        big(app, ui, Icon::CustomShow, "Benutzerdef.\nPräsentation", "app.dialog", json!({"id": "customShow"}));
    });
    crate::widgets::group_t(ui, "Einrichten", |ui| {
        big(app, ui, Icon::SetUpShow, "Bildschirm-\npräsentation einrichten", "app.dialog", json!({"id": "setupShow"}));
        let hidden = app.session.active().and_then(|d| d.current_slide().map(|s| s.hidden)).unwrap_or(false);
        if big_button_ex(ui, Icon::HideSlide, "Folie\nausblenden", true, false, hidden).0.clicked() {
            run(app, "slide.hide", json!({}));
        }
    });
    crate::widgets::group_t(ui, "Aufzeichnen", |ui| {
        if big_button(ui, Icon::RehearseTimings, "Neue Zeiten\nüben", true).clicked() {
            app.start_show(app.show_start_index(), false);
            if let Some(s) = app.show.as_mut() {
                s.rehearse = true;
            }
        }
    });
    crate::widgets::group_t(ui, "Optionen", |ui| {
        crate::widgets::rows(ui, |ui| {
            let mut use_t = app.session.active().is_none_or(|d| d.doc.show.use_timings);
            if ui.checkbox(&mut use_t, "Anzeigedauern verwenden").changed() {
                run(app, "show.setup", json!({"useTimings": use_t}));
            }
            let mut narr = app.session.active().is_none_or(|d| !d.doc.show.without_narration);
            if ui.checkbox(&mut narr, "Kommentare wiedergeben").changed() {
                run(app, "show.setup", json!({"noNarration": !narr}));
            }
            let mut mc = app.session.active().is_none_or(|d| d.doc.show.show_media_controls);
            if ui.checkbox(&mut mc, "Mediensteuerelemente anzeigen").changed() {
                run(app, "show.setup", json!({"showMediaControls": mc}));
            }
        });
    });
}

#[allow(dead_code)]
pub(super) fn record(app: &mut SlideApp, ui: &mut Ui) {
    crate::widgets::group_t(ui, "Aufzeichnen", |ui| {
        if big_button(ui, Icon::PlayFromStart, "Von\nBeginn an", true).clicked() {
            app.start_show(app.show_start_index(), false);
            if let Some(s) = app.show.as_mut() {
                s.rehearse = true;
            }
        }
        if big_button(ui, Icon::PlayFromCurrent, "Ab aktueller\nFolie", true).clicked() {
            let i = app.session.active().map(|d| d.selection.slide).unwrap_or(0);
            app.start_show(i, false);
            if let Some(s) = app.show.as_mut() {
                s.rehearse = true;
            }
        }
    });
    crate::widgets::group_t(ui, "Mehr", |ui| {
        if big_button(ui, Icon::Help, "Mehr\nerfahren", true).clicked() {
            app.open_url(deckcraft_engine::links::APP_PAGE);
        }
    });
}
