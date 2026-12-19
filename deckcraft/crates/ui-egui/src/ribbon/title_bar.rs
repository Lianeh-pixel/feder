use super::{Align2, Rect, Sense, SlideApp, Tokens, Ui, pos2, theme, vec2};

pub const TITLE_H: f32 = 38.0;

/// macOS draws the window into the title bar (`with_fullsize_content_view`) and AppKit paints the
/// traffic lights itself, 16 pt from the top of the window on macOS 27. Moving them would take
/// AppKit calls (`unsafe`, forbidden here), so on macOS the title bar is the band they are centred
/// in, with the controls beside them (#71). Up to macOS 15 the lights are smaller and centred 14 pt
/// from the top, about 2 pt above this bar's centre.
pub const MAC_TITLE_BAR: f32 = 32.0;

/// The traffic lights as AppKit lays them out, measured on macOS 27: button diameter,
/// centre-to-centre pitch and the first button's left edge.
pub(super) const MAC_LIGHT: f32 = 14.0;

pub(super) const MAC_LIGHT_PITCH: f32 = 23.0;

pub(super) const MAC_LIGHTS_LEFT: f32 = 9.0;

/// Where title-bar content starts on macOS: the end of the three lights plus the gap the lights
/// keep from the top of the window.
pub const MAC_CONTENT_LEFT: f32 = MAC_LIGHTS_LEFT + 2.0 * MAC_LIGHT_PITCH + MAC_LIGHT + (MAC_TITLE_BAR - MAC_LIGHT) / 2.0;

/// The title bar's height, the left edge of its content and the height of its tallest control.
/// With the integrated title bar (macOS) the bar is shorter, so the controls shrink to keep a
/// margin above and below them.
pub(super) fn title_geometry(integrated: bool) -> (f32, f32, f32) {
    if integrated { (MAC_TITLE_BAR, MAC_CONTENT_LEFT, 22.0) } else { (TITLE_H, 10.0, 26.0) }
}

/// The window's title row: traffic-light space, quick access, centred title, actions.
pub fn title_bar(app: &mut SlideApp, ui: &mut Ui) {
    let t = Tokens::of(ui);
    let (height, left, control_h) = title_geometry(app.integrated_titlebar);
    egui::Panel::top("title_bar").exact_size(height).show_separator_line(false).frame(egui::Frame::NONE.fill(t.chrome)).show(ui, |ui| {
        let rect = ui.max_rect();
        // Feder: the coloured head ("Farbband"), white on the app colour.
        theme::paint_band(ui.painter(), rect, 0.0, 1.0);
        theme::band_ui(ui);
        let t = Tokens::of(ui);
        // Dragging the empty title bar moves the window.
        let drag = ui.interact(rect, ui.scope_id().with("titledrag"), Sense::click_and_drag());
        // The drag surface is not a button: a full-width Button would be announced as one.
        drag.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Window, true, "Titelleiste des Fensters"));
        if drag.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            let max = ui.input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
        }
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_max(pos2(rect.min.x + left, rect.min.y), pos2(rect.min.x + 420.0, rect.max.y)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        child.spacing_mut().item_spacing.x = 2.0;
        let has_doc = app.session.active().is_some();
        let dirty = app.session.active().is_some_and(|d| d.is_dirty());
        autosave_switch(app, &mut child);
        child.add_space(10.0);
        crate::qat::show(app, &mut child);
        let title = app
            .session
            .active()
            .map(|d| format!("{}{}", d.title(), if dirty { " — Bearbeitet" } else { "" }))
            .unwrap_or_else(|| "Feder Folie".into());
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, title, theme::bold(13.5), t.text);
        // Right side.
        let mut right = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_max(pos2(rect.max.x - 360.0, rect.min.y), rect.max))
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        right.spacing_mut().item_spacing.x = 6.0;
        // Feder: the window's own buttons on the band (not on macOS); no search or comments here.
        if !app.integrated_titlebar && crate::feder_window::frameless() {
            crate::feder_window::buttons(&mut right, height, t.text);
            right.add_space(10.0);
        } else {
            right.add_space(10.0);
        }
        let share = right.add(
            egui::Button::new(egui::RichText::new("  Vorführen  ").color(t.accent_text).font(theme::bold(13.0)))
                .fill(t.accent)
                .corner_radius(control_h / 2.0)
                .min_size(vec2(84.0, control_h)),
        );
        if share.clicked() && has_doc {
            let from = app.session.active().map(|d| d.selection.slide).unwrap_or(0);
            app.start_show(from, false);
        }
    });
}

/// Feder: "Automatisch speichern" with a switch, as in Feder Text and Feder Tabelle.
fn autosave_switch(app: &mut SlideApp, ui: &mut Ui) {
    let t = Tokens::of(ui);
    let on = app.ui.autosave;
    let label = "Automatisch speichern";
    let galley = ui.painter().layout_no_wrap(label.into(), theme::font(13.0), t.text);
    let size = vec2(galley.size().x + 8.0 + 30.0, 22.0);
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, label));
    let p = ui.painter();
    p.galley(pos2(r.left(), r.center().y - galley.size().y / 2.0), galley, t.text);
    let pill = Rect::from_min_size(pos2(r.right() - 30.0, r.center().y - 8.0), vec2(30.0, 16.0));
    if on {
        p.rect_filled(pill, 8.0, t.text);
    } else {
        p.rect_stroke(pill, 8.0, egui::Stroke::new(1.4, t.text), egui::StrokeKind::Inside);
    }
    let knob = if on { pill.right() - 8.0 } else { pill.left() + 8.0 };
    p.circle_filled(pos2(knob, pill.center().y), 5.0, if on { theme::BAND_BOTTOM } else { t.text });
    let tip = if on { "Automatisch speichern ist an" } else { "Automatisch speichern: Änderungen gleich in die Datei schreiben" };
    if resp.on_hover_text(tip).clicked() {
        app.ui.autosave = !on;
        if app.ui.autosave && app.session.active().is_some_and(|d| d.path.is_none()) {
            app.set_status("Zum automatischen Speichern die Präsentation zuerst speichern");
        }
    }
}
