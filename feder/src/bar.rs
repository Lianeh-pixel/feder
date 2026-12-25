//! The bar on the left: the open files by program, each program's „neue leere Datei“, and the
//! feather that leads to the start page. Open or folded to its icons.

use egui::{Color32, CornerRadius, Rect, Sense, Ui, Vec2, pos2, vec2};

use crate::doc::Doc;
use crate::kind::Kind;
use crate::style::{self, Icon};

pub const OPEN: f32 = 240.0;
pub const FOLDED: f32 = 64.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Home,
    Fold(bool),
    Show(u64),
    Close(u64),
    New(Kind),
    Open(Kind),
}

pub fn show(ui: &mut Ui, rect: Rect, open: bool, docs: &[Doc], active: Option<u64>) -> Option<Action> {
    ui.painter().rect_filled(rect, 0.0, style::DARK);
    // The free part of the bar moves the window, as a title bar does.
    let back = ui.interact(rect, ui.scope_id().with("leiste"), Sense::click_and_drag());
    if back.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    if back.double_clicked() {
        let maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    }
    let mut action = None;
    let inner = rect.shrink2(vec2(10.0, 8.0));
    let head = Rect::from_min_size(inner.min, vec2(inner.width(), 48.0));
    let fold = if open {
        Rect::from_center_size(pos2(head.right() - 19.0, head.center().y), Vec2::splat(30.0))
    } else {
        Rect::from_center_size(pos2(rect.center().x, rect.bottom() - 26.0), Vec2::splat(38.0))
    };

    let home = Rect::from_min_max(head.min, pos2(if open { fold.left() - 4.0 } else { head.right() }, head.bottom()));
    let r = entry(ui, home, "start", active.is_none(), "Startseite");
    if r.clicked() {
        action = Some(Action::Home);
    }
    if open {
        Icon::Feder.paint(ui, pos2(home.left() + 23.0, home.center().y), 34.0, Color32::WHITE);
        style::text(ui, home.left() + 49.0, home.center().y, "Office", style::semibold(17.0), Color32::WHITE, 90.0);
    } else {
        Icon::Feder.paint(ui, home.center(), 38.0, Color32::WHITE);
        r.on_hover_ui_at_pointer(|ui| tip(ui, "Startseite"));
    }

    let label = if open { "Leiste einklappen" } else { "Leiste ausklappen" };
    let r = entry(ui, fold, "falten", false, label);
    if open { Icon::Einklappen } else { Icon::Ausklappen }.paint(ui, fold.center(), 19.0, style::MUTED);
    if r.clicked() {
        action = Some(Action::Fold(open));
    }
    r.on_hover_ui_at_pointer(|ui| tip(ui, label));

    let list = Rect::from_min_max(pos2(inner.left(), head.bottom() + 6.0), pos2(inner.right(), if open { inner.bottom() } else { fold.top() - 6.0 }));
    ui.scope_builder(egui::UiBuilder::new().max_rect(list).id_salt("dateien"), |ui| {
        egui::ScrollArea::vertical().scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            for (i, kind) in Kind::ALL.into_iter().enumerate() {
                let files = docs.iter().filter(|d| d.kind == kind);
                let a = if open { group_open(ui, kind, files, active) } else { group_folded(ui, i, kind, files, active) };
                action = action.take().or(a);
            }
        });
    });
    action
}

/// The clickable ground of an entry.
fn entry(ui: &Ui, rect: Rect, id: impl std::hash::Hash + std::fmt::Debug, selected: bool, label: &str) -> egui::Response {
    let r = ui.interact(rect, ui.scope_id().with(id), Sense::click());
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, label));
    if selected {
        ui.painter().rect_filled(rect, CornerRadius::same(10), style::selected());
    } else if r.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(10), style::hover());
    }
    r
}

fn tip(ui: &mut Ui, text: &str) {
    ui.label(egui::RichText::new(text).font(style::regular(13.0)).color(Color32::WHITE));
}

fn new_action(kind: Kind) -> Action {
    if kind == Kind::Leser { Action::Open(kind) } else { Action::New(kind) }
}

fn new_icon(kind: Kind) -> Icon {
    if kind == Kind::Leser { Icon::Oeffnen } else { Icon::Neu }
}

fn group_open<'a>(ui: &mut Ui, kind: Kind, docs: impl Iterator<Item = &'a Doc>, active: Option<u64>) -> Option<Action> {
    let mut action = None;
    let w = ui.available_width();
    let (head, _) = ui.allocate_exact_size(vec2(w, 36.0), Sense::hover());
    style::text(ui, head.left() + 10.0, head.bottom() - 13.0, kind.name(), style::regular(12.5), style::MUTED, w);
    for d in docs {
        let (row, _) = ui.allocate_exact_size(vec2(w, 38.0), Sense::hover());
        let on = active == Some(d.id);
        let r = entry(ui, row, ("datei", d.id), on, &d.name);
        let y = row.center().y;
        Icon::of(kind).paint(ui, pos2(row.left() + 21.0, y), 22.0, Color32::WHITE);
        let close = Rect::from_center_size(pos2(row.right() - 18.0, y), Vec2::splat(24.0));
        // Above the row, so its own click doesn't also switch to the file.
        let x = ui.interact(close, ui.scope_id().with(("schließen", d.id)), Sense::click());
        x.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} schließen", d.name)));
        let show_x = on || r.hovered() || x.hovered();
        let font = if on { style::semibold(13.5) } else { style::regular(13.5) };
        let end = if show_x || d.unsaved { close.left() - 2.0 } else { row.right() - 8.0 };
        let name = style::text(ui, row.left() + 42.0, y, &d.name, font, if on { Color32::WHITE } else { style::INK }, end - row.left() - 42.0);
        if show_x {
            if x.hovered() {
                ui.painter().rect_filled(close, CornerRadius::same(7), style::selected());
            }
            Icon::Zu.paint(ui, close.center(), 13.0, if x.hovered() { Color32::WHITE } else { style::MUTED });
        } else if d.unsaved {
            ui.painter().circle_filled(close.center(), 3.5, style::MUTED);
        }
        if x.clicked() || r.middle_clicked() {
            action = Some(Action::Close(d.id));
        } else if r.clicked() {
            action = Some(Action::Show(d.id));
        }
        if name.right() >= end - 1.0 {
            r.on_hover_ui_at_pointer(|ui| tip(ui, &d.name));
        }
    }
    let (row, _) = ui.allocate_exact_size(vec2(w, 36.0), Sense::hover());
    let r = entry(ui, row, ("neu", kind.id()), false, kind.new_label());
    new_icon(kind).paint(ui, pos2(row.left() + 21.0, row.center().y), 22.0, kind.light());
    style::text(ui, row.left() + 42.0, row.center().y, kind.new_label(), style::regular(13.5), kind.light(), w - 50.0);
    if r.clicked() {
        action = Some(new_action(kind));
    }
    action
}

fn group_folded<'a>(ui: &mut Ui, index: usize, kind: Kind, docs: impl Iterator<Item = &'a Doc>, active: Option<u64>) -> Option<Action> {
    let mut action = None;
    let w = ui.available_width();
    if index > 0 {
        let (line, _) = ui.allocate_exact_size(vec2(w, 13.0), Sense::hover());
        ui.painter().hline(line.center().x - 15.0..=line.center().x + 15.0, line.center().y, egui::Stroke::new(1.0, style::LINE));
    }
    for d in docs {
        let (cell, _) = ui.allocate_exact_size(vec2(w, 46.0), Sense::hover());
        let r = entry(ui, cell.shrink(1.0), ("datei", d.id), active == Some(d.id), &d.name);
        Icon::of(kind).paint(ui, cell.center(), 30.0, Color32::WHITE);
        if d.unsaved {
            ui.painter().circle_filled(cell.center() + vec2(15.0, -14.0), 4.0, style::INK);
        }
        if r.middle_clicked() {
            action = Some(Action::Close(d.id));
        } else if r.clicked() {
            action = Some(Action::Show(d.id));
        }
        r.on_hover_ui_at_pointer(|ui| tip(ui, &d.name));
    }
    let (cell, _) = ui.allocate_exact_size(vec2(w, 42.0), Sense::hover());
    let r = entry(ui, cell.shrink(1.0), ("neu", kind.id()), false, kind.new_label());
    new_icon(kind).paint(ui, cell.center(), 27.0, kind.light());
    if r.clicked() {
        action = Some(new_action(kind));
    }
    r.on_hover_ui_at_pointer(|ui| tip(ui, kind.new_label()));
    action
}
