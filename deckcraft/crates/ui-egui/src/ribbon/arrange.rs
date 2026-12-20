use super::{
    Icon, ShapeId, SlideApp, Ui, big, big_button, big_button_ex, enabled, group, json, menu_item, rows, run, small_button_ex, theme, widgets,
};

pub fn arrange_menu(app: &mut SlideApp, ui: &mut Ui) {
    ui.label(egui::RichText::new("Objekte anordnen").font(theme::bold(12.0)));
    for (l, id, ic) in [
        ("In den Vordergrund", "arrange.bringToFront", Icon::BringToFront),
        ("In den Hintergrund", "arrange.sendToBack", Icon::SendToBack),
        ("Schrittweise nach vorne", "arrange.bringForward", Icon::BringForward),
        ("Schrittweise nach hinten", "arrange.sendBackward", Icon::SendBackward),
    ] {
        menu_item(app, ui, ic, l, id, json!({}));
    }
    ui.separator();
    ui.label(egui::RichText::new("Objekte gruppieren").font(theme::bold(12.0)));
    menu_item(app, ui, Icon::Group, "Gruppieren", "arrange.group", json!({}));
    menu_item(app, ui, Icon::Ungroup, "Gruppierung aufheben", "arrange.ungroup", json!({}));
    menu_item(app, ui, Icon::Group, "Gruppierung wiederherstellen", "arrange.regroup", json!({}));
    ui.separator();
    ui.label(egui::RichText::new("Objekte positionieren").font(theme::bold(12.0)));
    ui.menu_button("Ausrichten", |ui| align_menu(app, ui));
    ui.menu_button("Drehen", |ui| {
        menu_item(app, ui, Icon::RotateRight, "90° nach rechts drehen", "arrange.rotateRight", json!({}));
        menu_item(app, ui, Icon::RotateLeft, "90° nach links drehen", "arrange.rotateLeft", json!({}));
        menu_item(app, ui, Icon::FlipV, "Vertikal spiegeln", "arrange.flipVertical", json!({}));
        menu_item(app, ui, Icon::FlipH, "Horizontal spiegeln", "arrange.flipHorizontal", json!({}));
    });
    if ui.button("Auswahlbereich…").clicked() {
        let _ = app.run("view.pane", json!({"pane": "selection"}));
        ui.close();
    }
}

pub fn align_menu(app: &mut SlideApp, ui: &mut Ui) {
    let selection = app.session.active().map(|d| d.selection.shapes.clone()).unwrap_or_default();
    let to_slide = align_to_slide(app.align_to.as_ref(), &selection);
    let to = if to_slide { "slide" } else { "selection" };
    for (l, e, ic) in [
        ("Linksbündig", "left", Icon::AlignObjLeft),
        ("Zentriert ausrichten", "center", Icon::AlignObjCenter),
        ("Rechtsbündig", "right", Icon::AlignObjRight),
        ("Oben ausrichten", "top", Icon::AlignObjTop),
        ("Vertikal zentrieren", "middle", Icon::AlignObjMiddle),
        ("Unten ausrichten", "bottom", Icon::AlignObjBottom),
    ] {
        menu_item(app, ui, ic, l, "arrange.align", json!({"edge": e, "to": to}));
    }
    ui.separator();
    menu_item(app, ui, Icon::DistributeH, "Horizontal verteilen", "arrange.distribute", json!({"dir": "horizontal", "to": to}));
    menu_item(app, ui, Icon::DistributeV, "Vertikal verteilen", "arrange.distribute", json!({"dir": "vertical", "to": to}));
    ui.separator();
    let en = enabled(app, "arrange.align");
    for (l, slide) in [("An Folie ausrichten", true), ("Ausgewählte Objekte ausrichten", false)] {
        if widgets::check_item(ui, l, en, to_slide == slide).clicked() {
            app.align_to = Some((selection.clone(), slide));
            ui.close();
        }
    }
}

/// Align to Slide or to the selected objects, as in PowerPoint: one object aligns to the slide and
/// several to each other, unless the other choice was ticked for this same selection.
fn align_to_slide(choice: Option<&(Vec<ShapeId>, bool)>, selection: &[ShapeId]) -> bool {
    match choice {
        Some((ids, to_slide)) if ids.as_slice() == selection => *to_slide,
        _ => selection.len() < 2,
    }
}

/// Render ordering, align, group/ungroup, and rotate controls for the current selection.
pub(super) fn arrange_group(app: &mut SlideApp, ui: &mut Ui) {
    group(ui, |ui| {
        let sel = enabled(app, "arrange.bringForward");
        let (m, a) = big_button_ex(ui, Icon::BringForward, "Nach vorne\nbringen", sel, true, false);
        if m.clicked() {
            run(app, "arrange.bringForward", json!({}));
        }
        if let Some(a) = a {
            egui::Popup::menu(&a).show(|ui| {
                menu_item(app, ui, Icon::BringForward, "Schrittweise nach vorne", "arrange.bringForward", json!({}));
                menu_item(app, ui, Icon::BringToFront, "In den Vordergrund", "arrange.bringToFront", json!({}));
            });
        }
        let (m, a) = big_button_ex(ui, Icon::SendBackward, "Nach hinten\nstellen", sel, true, false);
        if m.clicked() {
            run(app, "arrange.sendBackward", json!({}));
        }
        if let Some(a) = a {
            egui::Popup::menu(&a).show(|ui| {
                menu_item(app, ui, Icon::SendBackward, "Schrittweise nach hinten", "arrange.sendBackward", json!({}));
                menu_item(app, ui, Icon::SendToBack, "In den Hintergrund", "arrange.sendToBack", json!({}));
            });
        }
        big(app, ui, Icon::SelectionPane, "Auswahl-\nbereich", "view.pane", json!({"pane": "selection"}));
        let r = big_button(ui, Icon::AlignObjects, "Ausrichten", sel);
        egui::Popup::menu(&r).show(|ui| align_menu(app, ui));
        rows(ui, |ui| {
            let (main, arrow) = small_button_ex(ui, Icon::Group, "Gruppieren", sel, false, true);
            if main.clicked() {
                run(app, "arrange.group", json!({}));
            }
            if let Some(arrow) = arrow {
                egui::Popup::menu(&arrow).show(|ui| {
                    menu_item(app, ui, Icon::Group, "Gruppieren", "arrange.group", json!({}));
                    menu_item(app, ui, Icon::Ungroup, "Gruppierung aufheben", "arrange.ungroup", json!({}));
                    menu_item(app, ui, Icon::Group, "Gruppierung wiederherstellen", "arrange.regroup", json!({}));
                });
            }
            let (main, arrow) = small_button_ex(ui, Icon::Rotate, "Drehen", sel, false, true);
            if main.clicked() {
                run(app, "arrange.rotateRight", json!({}));
            }
            if let Some(arrow) = arrow {
                egui::Popup::menu(&arrow).show(|ui| {
                    menu_item(app, ui, Icon::RotateRight, "90° nach rechts drehen", "arrange.rotateRight", json!({}));
                    menu_item(app, ui, Icon::RotateLeft, "90° nach links drehen", "arrange.rotateLeft", json!({}));
                    menu_item(app, ui, Icon::FlipV, "Vertikal spiegeln", "arrange.flipVertical", json!({}));
                    menu_item(app, ui, Icon::FlipH, "Horizontal spiegeln", "arrange.flipHorizontal", json!({}));
                });
            }
        });
    });
}

/// Render width and height controls bound to the selected shape, plus the size-position dialog.
pub(super) fn size_group(app: &mut SlideApp, ui: &mut Ui) {
    let bx = app
        .session
        .active()
        .and_then(|d| d.selection.shapes.first().and_then(|id| d.shape(*id).map(|s| deckcraft_engine::cmd::xfrm_of(&d.doc, &d.selection, s))));
    group(ui, |ui| {
        rows(ui, |ui| {
            let Some(x) = bx else {
                ui.label("Höhe:");
                ui.label("Breite:");
                return;
            };
            let len = app.session.prefs.units;
            let (ppu, suffix) = (len.points_per_unit(), len.suffix());
            // " cm" needs more room than the inch mark.
            let width = if len == deckcraft_geom::Unit::Inches { 54.0 } else { 66.0 };
            ui.horizontal(|ui| {
                ui.label("Höhe:");
                if let Some(v) = widgets::spinner(ui, "sh", "Höhe", x.h / ppu, 0.1, suffix, width) {
                    run(app, "shape.resize", json!({"h": v.max(0.0) * ppu}));
                }
            });
            ui.horizontal(|ui| {
                ui.label("Breite: ");
                if let Some(v) = widgets::spinner(ui, "sw", "Breite", x.w / ppu, 0.1, suffix, width) {
                    run(app, "shape.resize", json!({"w": v.max(0.0) * ppu}));
                }
            });
        });
        if ui.add_enabled(bx.is_some(), egui::Button::new("Größe und Position…")).clicked() {
            run(app, "shape.sizePosition", json!({}));
        }
    });
}
