use super::{Icon, ShapeKind, SlideApp, Ui, big, big_button, group, json, rows, run};

pub(super) fn playback(app: &mut SlideApp, ui: &mut Ui) {
    let m = app
        .session
        .active()
        .and_then(|d| d.selected_shapes().into_iter().find_map(|s| if let ShapeKind::Media(m) = &s.kind { Some(m.clone()) } else { None }));
    group(ui, |ui| {
        let playing = app.session.active().and_then(|d| d.selection.shapes.first().copied()).is_some_and(|id| app.media.is_playing(id));
        if big_button(ui, if playing { Icon::Pause } else { Icon::Play }, if playing { "Pause" } else { "Wiedergeben" }, m.is_some()).clicked() {
            run(app, "media.toggle", json!({}));
        }
        big(app, ui, Icon::TrimMedia, "Kürzen", "app.dialog", json!({"id": "trim"}));
    });
    group(ui, |ui| {
        rows(ui, |ui| {
            let mut auto = m.as_ref().is_some_and(|x| x.autoplay);
            if ui.checkbox(&mut auto, "Automatisch starten").changed() {
                run(app, "media.options", json!({"autoplay": auto}));
            }
            let mut across = m.as_ref().is_some_and(|x| x.play_across_slides);
            if ui.checkbox(&mut across, "Folienübergreifend wiedergeben").changed() {
                run(app, "media.options", json!({"acrossSlides": across}));
            }
            let mut lp = m.as_ref().is_some_and(|x| x.loop_play);
            if ui.checkbox(&mut lp, "Wiederholen bis zum Beenden").changed() {
                run(app, "media.options", json!({"loop": lp}));
            }
        });
        rows(ui, |ui| {
            let mut hide = m.as_ref().is_some_and(|x| x.hide_while_not_playing);
            if ui.checkbox(&mut hide, "Während der Präsentation ausblenden").changed() {
                run(app, "media.options", json!({"hide": hide}));
            }
            let mut rw = m.as_ref().is_some_and(|x| x.rewind);
            if ui.checkbox(&mut rw, "Nach Wiedergabe zurückspulen").changed() {
                run(app, "media.options", json!({"rewind": rw}));
            }
            let mut fs = m.as_ref().is_some_and(|x| x.full_screen);
            if ui.checkbox(&mut fs, "Im Vollbild wiedergeben").changed() {
                run(app, "media.options", json!({"fullScreen": fs}));
            }
        });
    });
    group(ui, |ui| {
        let r = big_button(ui, Icon::Volume, "Lautstärke", m.is_some());
        egui::Popup::menu(&r).show(|ui| {
            for (l, v) in [("Niedrig", 0.25), ("Mittel", 0.5), ("Hoch", 1.0), ("Stumm", 0.0)] {
                if ui.button(l).clicked() {
                    run(app, "media.options", json!({"volume": v}));
                }
            }
        });
    });
}
