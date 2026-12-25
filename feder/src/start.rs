//! The start page: a new file, a template or a file from the disk for each program, the search and
//! „Zuletzt geöffnet“, on Feder's dark ground with the feather's colours glowing from the top.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};

use egui::{Color32, CornerRadius, Rect, Sense, Ui, Vec2, pos2, vec2};

use crate::app::folder;
use crate::kind::Kind;
use crate::recent::{self, Recent};
use crate::style::{self, Icon};

pub enum Wish {
    New(Kind),
    Template(Kind, &'static str),
    Pick(Kind),
    Open(PathBuf),
    Forget(PathBuf),
    CloseWindow,
}

#[derive(Default)]
pub struct StartPage {
    query: String,
    /// Files found in the home folder, once the search has been used.
    found: Vec<PathBuf>,
    finding: Option<Receiver<Vec<PathBuf>>>,
    glow: Option<egui::TextureHandle>,
    /// The program whose templates are shown.
    templates: Option<Kind>,
}

/// A rounded button with an icon, as on the start page.
pub fn button(ui: &mut Ui, rect: Rect, icon: Option<(Icon, Color32)>, label: &str, fill: Color32, ink: Color32) -> egui::Response {
    let r = ui.interact(rect, ui.scope_id().with(("knopf", label, rect.left() as i32, rect.top() as i32)), Sense::click());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    ui.painter().rect_filled(rect, CornerRadius::same(13), fill);
    if r.hovered() || r.has_focus() {
        ui.painter().rect_filled(rect, CornerRadius::same(13), Color32::from_white_alpha(22));
    }
    if let Some((icon, tint)) = icon {
        icon.paint(ui, pos2(rect.left() + 26.0, rect.center().y), 21.0, tint);
        style::text(ui, rect.left() + 48.0, rect.center().y, label, style::regular(15.0), ink, rect.width() - 56.0);
    } else {
        let g = style::line(ui, label, style::regular(15.0), ink, rect.width() - 16.0);
        ui.painter().galley(rect.center() - g.size() / 2.0, g, ink);
    }
    r
}

/// The glow: four soft lights along the top, drawn small and stretched.
fn glow() -> egui::ColorImage {
    const W: usize = 256;
    const H: usize = 160;
    // Centre, radii (of the page's size), colour, strength, where it has faded out.
    let lights = [
        ((0.0, 0.0), (0.70, 0.75), [27.0, 140.0, 145.0], 0.8, 0.64),
        ((0.42, 0.0), (0.45, 0.60), [35.0, 145.0, 106.0], 0.5, 0.62),
        ((1.0, 0.0), (0.60, 0.75), [190.0, 66.0, 95.0], 0.65, 0.62),
        ((0.72, 0.0), (0.40, 0.45), [181.0, 129.0, 24.0], 0.4, 0.62),
    ];
    let mut pixels = Vec::with_capacity(W * H);
    for y in 0..H {
        for x in 0..W {
            let (u, v) = ((x as f32 + 0.5) / W as f32, (y as f32 + 0.5) / H as f32);
            let mut c = [31.0_f32, 43.0, 45.0];
            // The first light is on top, so it comes last.
            for ((cx, cy), (rx, ry), color, alpha, end) in lights.iter().rev() {
                let d = (((u - cx) / rx).powi(2) + ((v - cy) / ry).powi(2)).sqrt() / end;
                let a = alpha * (1.0 - d).max(0.0);
                for (c, l) in c.iter_mut().zip(color) {
                    *c += (l - *c) * a;
                }
            }
            pixels.push(Color32::from_rgb(c[0].round() as u8, c[1].round() as u8, c[2].round() as u8));
        }
    }
    egui::ColorImage::new([W, H], pixels)
}

/// Minimize, maximize and close at the page's top right; whether to close.
pub fn window_buttons(ui: &mut Ui, page: Rect) -> bool {
    let maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
    let mut close = false;
    for (i, label) in ["Schließen", if maximized { "Verkleinern" } else { "Maximieren" }, "Minimieren"].into_iter().enumerate() {
        let r = Rect::from_min_size(pos2(page.right() - 46.0 * (i as f32 + 1.0), page.top()), vec2(46.0, 40.0));
        let resp = ui.interact(r, ui.scope_id().with(("fenster", i)), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
        if resp.hovered() {
            ui.painter().rect_filled(r, 0.0, if i == 0 { Color32::from_rgb(0xc4, 0x2b, 0x1c) } else { Color32::from_white_alpha(40) });
        }
        let (m, s, p) = (r.center(), egui::Stroke::new(1.2, Color32::WHITE), ui.painter());
        match i {
            0 => {
                p.line_segment([m - vec2(5.0, 5.0), m + vec2(5.0, 5.0)], s);
                p.line_segment([m + vec2(5.0, -5.0), m - vec2(5.0, -5.0)], s);
            }
            1 if maximized => {
                p.rect_stroke(Rect::from_min_size(m - vec2(5.0, 3.0), Vec2::splat(8.0)), 0.0, s, egui::StrokeKind::Inside);
                p.line_segment([m + vec2(-3.0, -5.0), m + vec2(5.0, -5.0)], s);
                p.line_segment([m + vec2(5.0, -5.0), m + vec2(5.0, 3.0)], s);
            }
            1 => {
                p.rect_stroke(Rect::from_center_size(m, Vec2::splat(10.0)), 0.0, s, egui::StrokeKind::Inside);
            }
            _ => {
                p.line_segment([m - vec2(5.0, 0.0), m + vec2(5.0, 0.0)], s);
            }
        }
        if resp.clicked() {
            match i {
                0 => close = true,
                1 => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized)),
                _ => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
            }
        }
    }
    close
}

impl StartPage {
    pub fn show(&mut self, ui: &mut Ui, page: Rect, recent: &Recent) -> Option<Wish> {
        let mut wish = None;
        let glow = self.glow.get_or_insert_with(|| ui.ctx().load_texture("schimmer", glow(), egui::TextureOptions::LINEAR)).id();
        ui.painter().image(glow, page, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);

        // The free top moves the window.
        let top = ui.interact(page.with_max_y(page.top() + 46.0), ui.scope_id().with("titel"), Sense::click_and_drag());
        if top.drag_started_by(egui::PointerButton::Primary) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if top.double_clicked() {
            let maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
        }
        if window_buttons(ui, page) {
            wish = Some(Wish::CloseWindow);
        }

        let body = page.with_min_y(page.top() + 46.0);
        ui.scope_builder(egui::UiBuilder::new().max_rect(body).id_salt("inhalt"), |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                let width = (page.width() - 80.0).clamp(320.0, 1120.0);
                let left = page.left() + (page.width() - width) / 2.0;
                let (head, _) = ui.allocate_exact_size(vec2(page.width(), 122.0), Sense::hover());
                let y = head.top() + 48.0;
                style::text(ui, left, y, "Office", style::semibold(34.0), Color32::WHITE, 200.0);
                self.search(ui, Rect::from_min_size(pos2(left + width - 330.0, y - 21.0), vec2(330.0, 42.0)));
                // Placing the field moved the layout back up to its lower edge.
                ui.add_space((head.bottom() - ui.cursor().top()).max(0.0));

                if self.query.trim().is_empty() {
                    let w = self.programs(ui, left, width);
                    wish = wish.take().or(w);
                    if !recent.entries.is_empty() {
                        let files: Vec<(PathBuf, Option<u64>)> = recent.entries.iter().take(10).map(|e| (e.path.clone(), Some(e.time))).collect();
                        let w = files_list(ui, left, width, "Zuletzt geöffnet", &files, true);
                        wish = wish.take().or(w);
                    }
                } else {
                    let files = self.matches(recent);
                    let title = match (files.is_empty(), self.finding.is_some()) {
                        (true, true) => "Suche läuft …",
                        (true, false) => "Keine passende Datei gefunden",
                        _ => "Gefundene Dateien",
                    };
                    let w = files_list(ui, left, width, title, &files, false);
                    wish = wish.take().or(w);
                }
                ui.allocate_space(vec2(1.0, 40.0));
            });
        });
        wish
    }

    fn search(&mut self, ui: &mut Ui, rect: Rect) {
        ui.painter().rect_filled(rect, CornerRadius::same(21), Color32::from_white_alpha(30));
        Icon::Suchen.paint(ui, pos2(rect.left() + 25.0, rect.center().y), 18.0, style::INK);
        let edit = egui::TextEdit::singleline(&mut self.query)
            .hint_text(egui::RichText::new("Datei suchen").color(Color32::from_rgb(0xcf, 0xda, 0xda)))
            .font(style::regular(14.5))
            .text_color(Color32::WHITE)
            .frame(egui::Frame::NONE)
            .align(egui::Align2::LEFT_CENTER)
            .margin(egui::Margin::ZERO);
        let r = ui.put(Rect::from_min_max(pos2(rect.left() + 44.0, rect.top()), pos2(rect.right() - 40.0, rect.bottom())), edit);
        if r.gained_focus() {
            self.find(ui.ctx());
        }
        if let Some(found) = self.finding.as_ref().and_then(|f| f.try_recv().ok()) {
            self.found = found;
            self.finding = None;
        }
        if !self.query.is_empty() {
            let c = pos2(rect.right() - 22.0, rect.center().y);
            let x = ui.interact(Rect::from_center_size(c, Vec2::splat(28.0)), ui.scope_id().with("suche leeren"), Sense::click());
            Icon::Zu.paint(ui, c, 13.0, if x.hovered() { Color32::WHITE } else { style::INK });
            if x.clicked() || (r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape))) {
                self.query.clear();
            }
        }
    }

    /// Looks through the home folder in the background.
    fn find(&mut self, ctx: &egui::Context) {
        let Some(home) = std::env::var_os("HOME").filter(|_| self.finding.is_none()) else { return };
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        let spawned = std::thread::Builder::new().name("Datei suchen".into()).spawn(move || {
            let _ = tx.send(recent::find_files(&PathBuf::from(home)));
            ctx.request_repaint();
        });
        self.finding = spawned.is_ok().then_some(rx);
    }

    /// Files whose name has every word of the search, those opened lately first.
    fn matches(&self, recent: &Recent) -> Vec<(PathBuf, Option<u64>)> {
        let words: Vec<String> = self.query.split_whitespace().map(str::to_lowercase).collect();
        let fits = |p: &PathBuf| {
            let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            words.iter().all(|w| name.contains(w))
        };
        let mut files: Vec<(PathBuf, Option<u64>)> = recent.entries.iter().filter(|e| fits(&e.path)).map(|e| (e.path.clone(), Some(e.time))).collect();
        let more: Vec<_> = self.found.iter().filter(|p| fits(p) && !files.iter().any(|(f, _)| f == *p)).take(40).map(|p| (p.clone(), None)).collect();
        files.extend(more);
        files.truncate(40);
        files
    }

    fn programs(&mut self, ui: &mut Ui, left: f32, width: f32) -> Option<Wish> {
        let mut wish = None;
        // Narrow windows put the programs in two rows of two.
        let columns = if width < 780.0 { 2 } else { 4 };
        let gap = 34.0;
        let w = (width - gap * (columns as f32 - 1.0)) / columns as f32;
        for row in Kind::ALL.chunks(columns) {
            let height = 60.0 + 59.0 * row.iter().map(|k| if *k == Kind::Leser { 1.0 } else { 3.0 }).fold(0.0, f32::max);
            let (area, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
            for (i, kind) in row.iter().copied().enumerate() {
                let x = left + i as f32 * (w + gap);
                Icon::of(kind).paint(ui, pos2(x + 15.0, area.top() + 23.0), 30.0, Color32::WHITE);
                style::text(ui, x + 41.0, area.top() + 23.0, kind.name(), style::semibold(18.0), Color32::WHITE, w - 41.0);
                let fill = kind.color().gamma_multiply(if kind == Kind::Leser { 0.24 } else { 0.36 });
                let place = |n: usize| Rect::from_min_size(pos2(x, area.top() + 52.0 + 59.0 * n as f32), vec2(w, 50.0));
                if kind == Kind::Leser {
                    if button(ui, place(0), Some((Icon::Oeffnen, kind.light())), kind.new_label(), fill, Color32::WHITE).clicked() {
                        wish = Some(Wish::Pick(kind));
                    }
                    continue;
                }
                if button(ui, place(0), Some((Icon::Neu, kind.light())), kind.new_label(), fill, Color32::WHITE).clicked() {
                    wish = Some(Wish::New(kind));
                }
                let from = button(ui, place(1), Some((Icon::Vorlage, kind.light())), "Aus Vorlage", fill, Color32::WHITE);
                if from.clicked() {
                    self.templates = if self.templates == Some(kind) { None } else { Some(kind) };
                }
                if button(ui, place(2), Some((Icon::Oeffnen, kind.light())), "Öffnen", fill, Color32::WHITE).clicked() {
                    wish = Some(Wish::Pick(kind));
                }
                if self.templates == Some(kind) {
                    let (t, outside) = templates(ui, kind, place(1), w.max(220.0));
                    if outside && !from.clicked() || t.is_some() {
                        self.templates = None;
                    }
                    wish = wish.take().or(t);
                }
            }
        }
        wish
    }
}

/// The list of templates under its button. Also: whether it should close.
fn templates(ui: &Ui, kind: Kind, under: Rect, width: f32) -> (Option<Wish>, bool) {
    let list = kind.templates();
    let rect = Rect::from_min_size(under.left_bottom() + vec2(0.0, 6.0), vec2(width, 12.0 + 42.0 * list.len() as f32));
    let mut wish = None;
    egui::Area::new(egui::Id::unique(("vorlagen", kind.id()))).order(egui::Order::Foreground).fixed_pos(rect.min).show(ui.ctx(), |ui| {
        ui.allocate_rect(rect, Sense::click());
        ui.painter().rect_filled(rect.translate(vec2(0.0, 3.0)).expand(1.0), CornerRadius::same(14), Color32::from_black_alpha(70));
        ui.painter().rect_filled(rect, CornerRadius::same(13), style::RAISED);
        for (i, (id, name)) in list.iter().enumerate() {
            let row = Rect::from_min_size(rect.min + vec2(6.0, 6.0 + 42.0 * i as f32), vec2(width - 12.0, 42.0));
            if button(ui, row, Some((Icon::Vorlage, kind.light())), name, Color32::TRANSPARENT, Color32::WHITE).clicked() {
                wish = Some(Wish::Template(kind, id));
            }
        }
    });
    let outside = ui.input(|i| i.key_pressed(egui::Key::Escape) || (i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !rect.contains(p) && !under.contains(p))));
    (wish, outside)
}

fn files_list(ui: &mut Ui, left: f32, width: f32, title: &str, files: &[(PathBuf, Option<u64>)], can_forget: bool) -> Option<Wish> {
    let mut wish = None;
    let (head, _) = ui.allocate_exact_size(vec2(width, 52.0), Sense::hover());
    style::text(ui, left, head.top() + 26.0, title, style::semibold(18.0), Color32::WHITE, width);
    let columns = if width < 780.0 { 1 } else { 2 };
    let gap = 46.0;
    let w = (width - gap * (columns as f32 - 1.0)) / columns as f32;
    let now = recent::now();
    let offset = i64::from(chrono::Local::now().offset().local_minus_utc());
    for row in files.chunks(columns) {
        let (area, _) = ui.allocate_exact_size(vec2(width, 62.0), Sense::hover());
        for (i, (path, time)) in row.iter().enumerate() {
            let Some(kind) = Kind::of(path) else { continue };
            let r = Rect::from_min_size(pos2(left + i as f32 * (w + gap), area.top()), vec2(w, 62.0));
            let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let resp = ui.interact(r, ui.scope_id().with(("zuletzt", path)), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
            let close = Rect::from_center_size(pos2(r.right() - 18.0, r.center().y), Vec2::splat(28.0));
            let x = can_forget.then(|| ui.interact(close, ui.scope_id().with(("vergessen", path)), Sense::click()));
            let over_x = x.as_ref().is_some_and(egui::Response::hovered);
            if resp.hovered() || over_x {
                ui.painter().rect_filled(r.expand2(vec2(10.0, 0.0)), CornerRadius::same(12), style::hover());
            } else {
                ui.painter().hline(r.x_range(), r.bottom(), egui::Stroke::new(1.0, Color32::from_white_alpha(25)));
            }
            Icon::of(kind).paint(ui, pos2(r.left() + 18.0, r.center().y), 34.0, Color32::WHITE);
            style::text(ui, r.left() + 50.0, r.top() + 21.0, &name, style::regular(15.5), Color32::from_rgb(0xee, 0xf3, 0xf2), w - 90.0);
            let place = folder(path);
            let small = match time {
                Some(t) => format!("{} · {place}", recent::when(*t, now, offset)),
                None => place,
            };
            style::text(ui, r.left() + 50.0, r.top() + 42.0, &small, style::regular(13.0), style::MUTED, w - 90.0);
            if let Some(x) = x
                && (resp.hovered() || over_x)
            {
                Icon::Zu.paint(ui, close.center(), 13.0, if over_x { Color32::WHITE } else { style::MUTED });
                if x.clone().on_hover_text("Aus der Liste nehmen").clicked() {
                    wish = Some(Wish::Forget(path.clone()));
                }
            }
            if resp.clicked() && !over_x {
                wish = Some(Wish::Open(path.clone()));
            }
        }
    }
    wish
}
