use super::{Icon, SlideApp, Target, Ui, big_button, big_button_ex, json, run};

pub(super) fn view(app: &mut SlideApp, ui: &mut Ui) {
    use crate::ViewMode;
    crate::widgets::group_t(ui, "Präsentationsansichten", |ui| {
        for (icon, label, id, mode) in [
            (Icon::ViewNormal, "Normal", "view.normal", Some(ViewMode::Normal)),
            (Icon::ViewOutline, "Gliederungs-\nansicht", "view.outline", Some(ViewMode::Outline)),
            (Icon::ViewSorter, "Foliensortierung", "view.sorter", Some(ViewMode::Sorter)),
            (Icon::ViewNotesPage, "Notizen-\nseite", "view.notesPage", Some(ViewMode::NotesPage)),
            (Icon::ViewReading, "Leseansicht", "view.reading", None),
        ] {
            let sel = mode.is_some_and(|m| app.ui.view == m);
            if big_button_ex(ui, icon, label, true, false, sel).0.clicked() {
                let _ = app.run(id, json!({}));
            }
        }
    });
    crate::widgets::group_t(ui, "Masteransichten", |ui| {
        let in_master = app.session.active().is_some_and(|d| d.selection.target != Target::Slides);
        if big_button_ex(ui, Icon::SlideMaster, "Folien-\nmaster", true, false, in_master).0.clicked() {
            let _ = app.run(if in_master { "view.closeMaster" } else { "view.slideMaster" }, json!({}));
        }
        let in_handout = app.session.active().is_some_and(|d| d.selection.target == Target::Handout);
        if big_button_ex(ui, Icon::HandoutMaster, "Handzettel-\nmaster", true, false, in_handout).0.clicked() {
            let _ = app.run(if in_handout { "view.closeMaster" } else { "view.handoutMaster" }, json!({}));
        }
        let in_notes = app.session.active().is_some_and(|d| d.selection.target == Target::NotesMaster);
        if big_button_ex(ui, Icon::NotesMaster, "Notizen-\nmaster", true, false, in_notes).0.clicked() {
            let _ = app.run(if in_notes { "view.closeMaster" } else { "view.notesMaster" }, json!({}));
        }
    });
    crate::widgets::group_t(ui, "Anzeigen", |ui| {
        crate::widgets::rows(ui, |ui| {
            let mut r = app.ui.ruler;
            if ui.checkbox(&mut r, "Lineal").changed() {
                app.ui.ruler = r;
            }
            let mut g = app.ui.gridlines;
            if ui.checkbox(&mut g, "Gitternetzlinien").changed() {
                app.ui.gridlines = g;
            }
            let mut gd = app.ui.guides;
            if ui.checkbox(&mut gd, "Hilfslinien").changed() {
                app.ui.guides = gd;
            }
        });
        if big_button(ui, Icon::Gridlines, "Raster-\noptionen", true).clicked() {
            let _ = app.run("view.gridOptions", json!({}));
        }
        let n = app.ui.notes;
        if big_button_ex(ui, Icon::Notes, "Notizen", true, false, n).0.clicked() {
            app.ui.notes = !n;
        }
    });
    crate::widgets::group_t(ui, "Zoom", |ui| {
        let (main, arrow) = big_button_ex(ui, Icon::ZoomGlass, "Zoom", true, true, false);
        if main.on_hover_text("Zoom").clicked() {
            let _ = app.run("view.zoomDialog", json!({}));
        }
        if let Some(a) = arrow {
            egui::Popup::menu(&a).show(|ui| {
                for pct in [400, 200, 150, 100, 75, 66, 50, 33] {
                    if ui.button(format!("{pct}%")).clicked() {
                        let _ = app.run("view.zoom", json!({"percent": pct}));
                        ui.close();
                    }
                }
                if ui.button("Einpassen").clicked() {
                    let _ = app.run("view.fit", json!({}));
                    ui.close();
                }
            });
        }
        if big_button(ui, Icon::FitToWindow, "An Fenster\nanpassen", true).clicked() {
            app.ui.zoom = None;
        }
    });
    crate::widgets::group_t(ui, "Farbe", |ui| {
        let gs = app.ui.grayscale;
        if big_button_ex(ui, Icon::Grayscale, "Graustufen", true, false, gs).0.clicked() {
            app.ui.grayscale = !gs;
        }
    });
}

/// Insert › Zoom: pick Summary, Section or Slide Zoom and what it zooms to, as PowerPoint's
/// Insert Zoom dialogs do (a checklist of slides or sections).
pub(super) fn zoom_menu(app: &mut SlideApp, ui: &mut Ui) {
    let Some(doc) = app.session.active().map(|d| d.doc.clone()) else { return };
    let id = egui::Id::unique("insert_zoom_menu");
    let (mut kind, mut picked): (u8, Vec<usize>) = ui.data_mut(|d| d.get_temp(id).unwrap_or((0, vec![])));
    crate::widgets::row(ui, |ui| {
        for (k, label) in [(0u8, "Folienzoom"), (1, "Abschnittszoom"), (2, "Zusammenfassungszoom")] {
            if ui.selectable_label(kind == k, label).clicked() && kind != k {
                kind = k;
                picked.clear();
            }
        }
    });
    ui.separator();
    let items: Vec<String> = if kind == 1 {
        doc.sections.iter().map(|s| s.name.clone()).collect()
    } else {
        doc.slides
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let t = s.title();
                format!("{}. {}", i + 1, t.lines().next().unwrap_or("").trim())
            })
            .collect()
    };
    if items.is_empty() {
        ui.label(if kind == 1 { "Die Präsentation hat keine Abschnitte. Einen über Start › Abschnitt hinzufügen." } else { "Keine Folien." });
    }
    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
        for (i, label) in items.iter().enumerate() {
            let mut on = picked.contains(&i);
            if ui.checkbox(&mut on, label).changed() {
                if on {
                    picked.push(i);
                } else {
                    picked.retain(|x| *x != i);
                }
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(id, (kind, picked.clone())));
    ui.separator();
    if ui.add_enabled(!picked.is_empty(), egui::Button::new("Insert")).clicked() {
        let mut v = picked.clone();
        v.sort_unstable();
        let p = match kind {
            1 => json!({"kind": "section", "sections": v}),
            2 => json!({"kind": "summary", "slides": v}),
            _ => json!({"kind": "slide", "slides": v}),
        };
        run(app, "insert.zoom", p);
        ui.data_mut(|d| d.remove::<(u8, Vec<usize>)>(id));
        ui.close();
    }
}
