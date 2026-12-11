//! Feder Leser: the Feder look of the reader. The ochre band with AutoSpeichern, Save, Undo and Redo, the file name
//! and the window buttons; the contents panel at the start (the PDF's outline or the reader's own bookmarks); the
//! floating tool strip at the right of the pages; the page pill at the bottom; reading mode; and saving on its own.

use std::collections::BTreeMap;
use std::path::PathBuf;

use craft::behavior::IconId;
use craft::host::target::WindowState;
use craft::ui::runtime::windows::{self, WindowAction, WindowHost};
use craft::window::policy::Frame;
use craft::ui::contract::Show as _;
use craft::ui::primitives::IconSpec;
use egui::{Align2, Color32, CornerRadius, FontId, Id, Rect, Sense, Stroke, Ui, pos2, vec2};
use serde::{Deserialize, Serialize};

use crate::{Mode, PdfCraftApp, QuickTool};

/// Feder auf dem Handy, für Stellen ohne Zugriff auf die App (z. B. das Unterschrift-Foto).
pub static PHONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Ochre, the app's colour (Feder Text petrol, Feder Tabelle green, Feder Folie raspberry).
pub(crate) const ACCENT: Color32 = Color32::from_rgb(0x94, 0x70, 0x1a);
const BAND_TOP: Color32 = Color32::from_rgb(0xa8, 0x82, 0x1f);
const BAND_BOTTOM: Color32 = Color32::from_rgb(0x83, 0x62, 0x0f);
const LIGHT: Color32 = Color32::from_rgb(0xf3, 0xec, 0xd6);
const INK: Color32 = Color32::from_rgb(0x71, 0x54, 0x10);
const TEXT: Color32 = Color32::from_rgb(0x1c, 0x2a, 0x2c);
const MUTED: Color32 = Color32::from_rgb(0x5d, 0x6f, 0x71);
const LINE: Color32 = Color32::from_rgb(0xd5, 0xdf, 0xdf);
/// The neutral grey behind the pages, the same in reading mode.
pub(crate) const CANVAS: Color32 = Color32::from_rgb(0xe9, 0xee, 0xee);

const BLUE: Color32 = Color32::from_rgb(0x2f, 0x6f, 0xd0);
const GREEN: Color32 = Color32::from_rgb(0x2e, 0x9a, 0x5a);
const RED: Color32 = Color32::from_rgb(0xd6, 0x45, 0x45);
const AMBER: Color32 = Color32::from_rgb(0xd9, 0x9a, 0x00);
const PURPLE: Color32 = Color32::from_rgb(0x7b, 0x4f, 0xc9);
const TEAL: Color32 = Color32::from_rgb(0x14, 0x91, 0x9b);
const DARK: Color32 = Color32::from_rgb(0x2f, 0x3f, 0x41);

/// Width of the contents list.
pub(crate) const LEFT_W: f32 = 270.0;
/// Height of the ochre band.
pub(crate) const BAND_H: f32 = 46.0;
/// Seconds without a pointer move before reading mode hides the controls.
const CALM_AFTER: f64 = 2.5;
/// Seconds after the last change before it is saved on its own.
const SAVE_AFTER: f64 = 1.2;

/// What the left panel lists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum LeftTab {
    #[default]
    Contents,
    Bookmarks,
}

/// One of the reader's own bookmarks: a page and a name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Mark {
    pub page: usize,
    pub title: String,
}

/// The Feder state of the reader.
pub(crate) struct FederState {
    /// Changes are saved on their own (AutoSpeichern).
    pub autosave: bool,
    /// The left panel shows and which list it shows.
    pub left_open: bool,
    pub left_tab: LeftTab,
    /// Reading mode: two pages side by side, the title page alone when the PDF has one, and the controls hide
    /// while the pointer rests.
    pub reading: bool,
    /// The layout to go back to when reading mode ends: (two-up, cover, continuous).
    before_reading: Option<(bool, bool, bool)>,
    /// When the pointer last moved (seconds of egui time).
    last_motion: f64,
    /// The time the active document was first seen dirty, for saving on its own.
    dirty_since: Option<f64>,
    /// The reader's own bookmarks per file, kept in the settings folder.
    marks: BTreeMap<String, Vec<Mark>>,
    marks_loaded: bool,
    /// Where the pages are: the dock's room, measured by the window body.
    pub area: Rect,
    /// Where the contents list is: the start of the window body, or nothing while it is hidden.
    pub list: Rect,
    /// The save running now is AutoSpeichern's: it shows no notice.
    pub quiet_save: bool,
    /// When "Gespeichert" last showed after a save.
    saved_at: Option<f64>,
    /// Feder auf dem Handy (`?phone`): schmale Leiste oben, Werkzeuge unten.
    pub phone: bool,
    /// Feder auf dem Handy: Zurück zur Startseite der Android-App.
    pub phone_back: Option<Box<dyn Fn()>>,
    /// Feder auf dem Handy: der Speichern-Knopf wurde gedrückt (die App fragt dann wieder nach dem Ort).
    pub phone_save: Option<Box<dyn Fn()>>,
    /// Feder auf dem Handy: eine Methode der Android-App aufrufen (`fileInfo`, `saveAsNext`, `rename`, `share`,
    /// `printFile`).
    pub phone_host: Option<Box<dyn Fn(&str) -> String>>,
    /// Feder auf dem Handy: das Fenster „Mehr“ ist offen.
    pub phone_more: bool,
    /// Feder auf dem Handy: die Datei-Seite ist offen.
    pub phone_file: bool,
    /// Zuletzt an die Seite gemeldet: Wischen mit dem Finger scrollt (Lesen, kein Fenster offen).
    pub phone_pan: Option<bool>,
}

impl Default for FederState {
    fn default() -> Self {
        Self {
            autosave: true,
            left_open: true,
            left_tab: LeftTab::Contents,
            reading: false,
            before_reading: None,
            last_motion: 0.0,
            dirty_since: None,
            marks: BTreeMap::new(),
            marks_loaded: false,
            area: Rect::NOTHING,
            list: Rect::NOTHING,
            quiet_save: false,
            saved_at: None,
            phone: false,
            phone_back: None,
            phone_save: None,
            phone_host: None,
            phone_more: false,
            phone_file: false,
            phone_pan: None,
        }
    }
}

/// The settings folder of Feder Leser (where the bookmarks are kept).
fn settings_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(target_os = "windows"))]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    base.map(|b| b.join("Feder Leser"))
}

fn marks_file() -> Option<PathBuf> {
    settings_dir().map(|d| d.join("lesezeichen.json"))
}

impl FederState {
    fn load_marks(&mut self) {
        if self.marks_loaded {
            return;
        }
        self.marks_loaded = true;
        if let Some(text) = marks_file().and_then(|f| std::fs::read_to_string(f).ok())
            && let Ok(marks) = serde_json::from_str(&text)
        {
            self.marks = marks;
        }
    }

    fn store_marks(&self) {
        let Some(file) = marks_file() else { return };
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(&self.marks) {
            let _ = std::fs::write(file, text);
        }
    }

    pub(crate) fn marks_of(&mut self, key: &str) -> Vec<Mark> {
        self.load_marks();
        self.marks.get(key).cloned().unwrap_or_default()
    }

    fn toggle_mark(&mut self, key: &str, page: usize, title: String) {
        self.load_marks();
        let list = self.marks.entry(key.to_string()).or_default();
        if let Some(at) = list.iter().position(|m| m.page == page) {
            list.remove(at);
        } else {
            list.push(Mark { page, title });
            list.sort_by_key(|m| m.page);
        }
        if list.is_empty() {
            self.marks.remove(key);
        }
        self.store_marks();
    }

    fn remove_mark(&mut self, key: &str, page: usize) {
        self.load_marks();
        if let Some(list) = self.marks.get_mut(key) {
            list.retain(|m| m.page != page);
            if list.is_empty() {
                self.marks.remove(key);
            }
        }
        self.store_marks();
    }

    /// Whether the controls are hidden: reading mode with the pointer resting.
    pub(crate) fn calm(&self, ctx: &egui::Context) -> bool {
        self.reading && ctx.input(|i| i.time) - self.last_motion > CALM_AFTER
    }
}

/// The key the bookmarks of a document are kept under: its path, else its name.
fn doc_key(app: &PdfCraftApp) -> Option<String> {
    let (_, id) = app.active_ids()?;
    let doc = app.session.get(id)?;
    Some(doc.path.clone().unwrap_or_else(|| doc.name.clone()))
}

fn vertical_gradient(ui: &Ui, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// An icon of the catalog at `rect`, in `color`.
fn icon_at(ui: &mut Ui, rect: Rect, name: &'static str, color: Color32) {
    let spec = IconSpec::svg(IconId::new(name)).color(craft::ui::style::StyleColor(color));
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect).id_salt(("feder-icon", name, rect.min.x as i32, rect.min.y as i32)), |ui| {
        ui.centered_and_justified(|ui| {
            let _ = craft::ui::display::Icon::new(spec).show(ui);
        });
    });
}

/// A plain button on the band: an icon in white, a soft light when hovered.
fn band_icon(ui: &mut Ui, rect: Rect, icon: &'static str, label: &str, enabled: bool) -> bool {
    let resp = ui.interact(rect, Id::unique(("feder-band", icon)), if enabled { Sense::click() } else { Sense::hover() });
    if enabled && resp.hovered() {
        ui.painter().rect_filled(rect.shrink(3.0), CornerRadius::same(6), Color32::from_white_alpha(40));
    }
    let color = if enabled { Color32::WHITE } else { Color32::from_white_alpha(110) };
    icon_at(ui, rect, icon, color);
    resp.on_hover_text(label).clicked() && enabled
}

/// The ochre band at the top: AutoSpeichern, Save, Undo, Redo; the file name and whether it is saved; the window
/// buttons. Pressing and dragging the free band moves the window; a double click maximizes it.
pub(crate) fn title_bar(app: &mut PdfCraftApp, ui: &mut Ui) {
    if app.feder.phone {
        return phone_title_bar(app, ui);
    }
    let ctx = ui.ctx().clone();
    let full = ctx.content_rect();
    let top = ui.max_rect().top();
    let rect = Rect::from_min_max(pos2(full.left(), top), pos2(full.right(), top + BAND_H));
    ui.allocate_rect(Rect::from_min_max(ui.max_rect().left_top(), pos2(ui.max_rect().right(), top + BAND_H)), Sense::hover());
    vertical_gradient(ui, rect, BAND_TOP, BAND_BOTTOM);

    // The free band moves the window; widgets drawn after it take their own clicks.
    let host = WindowHost::of(&ctx);
    let frame = host.frame();
    let own_frame = matches!(frame, Frame::Integrated(_) | Frame::Inset(_));
    if own_frame {
        let drag = ui.interact(rect, Id::unique("feder-band-drag"), Sense::click_and_drag());
        let viewport = host.current();
        if drag.double_clicked() {
            let shell = windows::shell_of(&ctx, viewport);
            if let Some(action) = windows::double_click_action(&frame, shell.double_click, shell.window.state == WindowState::Maximized) {
                host.act(viewport, action);
            }
        } else if drag.drag_started_by(egui::PointerButton::Primary) {
            host.act(viewport, WindowAction::StartMove);
        }
    }

    let cy = rect.center().y;
    let mut x = rect.left() + 16.0;
    // AutoSpeichern with its switch.
    let label = "AutoSpeichern";
    let galley = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(13.0), Color32::WHITE);
    let text_w = galley.size().x;
    ui.painter().galley(pos2(x, cy - galley.size().y / 2.0), galley, Color32::WHITE);
    x += text_w + 8.0;
    let switch = Rect::from_center_size(pos2(x + 15.0, cy), vec2(30.0, 16.0));
    let toggle = ui.interact(Rect::from_min_max(pos2(rect.left() + 10.0, cy - 14.0), pos2(switch.right() + 4.0, cy + 14.0)), Id::unique("feder-autosave"), Sense::click());
    if toggle.clicked() {
        app.feder.autosave = !app.feder.autosave;
    }
    let on = app.feder.autosave;
    let p = ui.painter();
    if on {
        p.rect_filled(switch, CornerRadius::same(8), Color32::WHITE);
        p.circle_filled(pos2(switch.right() - 8.0, cy), 4.5, BAND_BOTTOM);
    } else {
        p.rect_stroke(switch, CornerRadius::same(8), Stroke::new(1.5, Color32::WHITE), egui::StrokeKind::Inside);
        p.circle_filled(pos2(switch.left() + 8.0, cy), 4.5, Color32::WHITE);
    }
    toggle.on_hover_text(if on { "Änderungen werden automatisch gespeichert" } else { "Automatisches Speichern ist aus" });
    x = switch.right() + 14.0;

    let active = app.active_ids();
    let (dirty, can_undo, can_redo, name) = match active.and_then(|(_, id)| app.session.get(id)) {
        Some(doc) => (doc.dirty, doc.can_undo().is_some(), doc.can_redo().is_some(), doc.display_name()),
        None => (false, false, false, String::new()),
    };
    for (icon, label, id, enabled) in [
        ("save", "Speichern (Strg+S)", "file.save", active.is_some()),
        ("undo", "Rückgängig (Strg+Z)", "edit.undo", can_undo),
        ("redo", "Wiederholen (Strg+Y)", "edit.redo", can_redo),
    ] {
        let r = Rect::from_center_size(pos2(x + 16.0, cy), vec2(32.0, 32.0));
        if band_icon(ui, r, icon, label, enabled) {
            app.execute(&ctx, id);
        }
        x += 34.0;
    }

    // The window buttons at the right end.
    let mut right = rect.right();
    if matches!(frame, Frame::Integrated(_)) {
        let (left, close) = window_buttons(ui, rect);
        right = left;
        if close {
            let _ = app.request_quit(&ctx);
        }
    }

    // The file name in the middle, with whether it is saved.
    if !name.is_empty() {
        let p = ui.painter();
        let title = p.layout_no_wrap(name, FontId::proportional(15.0), Color32::WHITE);
        let state = if dirty {
            if app.feder.autosave { "Wird gespeichert …" } else { "Nicht gespeichert" }
        } else {
            "✓ Gespeichert"
        };
        let badge = p.layout_no_wrap(state.to_string(), FontId::proportional(12.0), Color32::WHITE);
        let total = title.size().x + 10.0 + badge.size().x + 18.0;
        let mut left = rect.center().x - total / 2.0;
        // Keep clear of the buttons on both sides.
        left = left.max(x + 16.0).min(right - total - 16.0);
        p.galley(pos2(left, cy - title.size().y / 2.0), title.clone(), Color32::WHITE);
        let pill = Rect::from_min_size(pos2(left + title.size().x + 10.0, cy - 10.0), vec2(badge.size().x + 18.0, 20.0));
        p.rect_filled(pill, CornerRadius::same(10), Color32::from_white_alpha(46));
        p.galley(pos2(pill.left() + 9.0, cy - badge.size().y / 2.0), badge, Color32::WHITE);
    }
}

impl PdfCraftApp {
    /// Feder auf dem Handy: schmale Leiste oben (Zurück, Name, Speichern, Rückgängig, Wiederholen), die Werkzeuge
    /// als Leiste unten, kein Inhaltsverzeichnis am Rand, bis es jemand öffnet.
    pub fn set_phone(&mut self, back: Box<dyn Fn()>, save: Box<dyn Fn()>, host: Box<dyn Fn(&str) -> String>) {
        self.feder.phone = true;
        PHONE.store(true, std::sync::atomic::Ordering::Relaxed);
        self.feder.phone_host = Some(host);
        // Seiten untereinander zum Scrollen, so breit wie der Bildschirm.
        self.view_defaults = crate::canvas::ViewDefaults::default().with_zoom("fit-width").unwrap_or_default();
        if let Some((display, continuous)) = crate::canvas::parse_display_token("continuous") {
            self.view_defaults.display = display;
            self.view_defaults.continuous = continuous;
        }
        self.feder.left_open = false;
        self.feder.autosave = true;
        self.feder.phone_back = Some(back);
        self.feder.phone_save = Some(save);
    }
}

/// Feder auf dem Handy: die Leiste oben. Zurück, Name mit Speicherstand, Speichern, Rückgängig, Wiederholen.
fn phone_title_bar(app: &mut PdfCraftApp, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    // Der Seite sagen, ob Wischen mit dem Finger die Seiten scrollen soll: beim Lesen ja; beim Markieren,
    // Ausfüllen, Unterschreiben oder in einem offenen Fenster (z. B. Unterschrift zeichnen) nicht.
    let pan = matches!(app.quick_tool, crate::QuickTool::Select | crate::QuickTool::Hand)
        && app.dialogs.stack().top().is_none()
        && !app.feder.phone_more
        && !app.feder.phone_file;
    if app.feder.phone_pan != Some(pan) {
        app.feder.phone_pan = Some(pan);
        phone_host(app, if pan { "pan:1" } else { "pan:0" });
    }
    let full = ctx.content_rect();
    let top = ui.max_rect().top();
    // Wie die Leiste in Text, Tabelle und Präsentation: in CSS-Pixeln 56 hoch, Knöpfe 46, Name 19, Stand 13.
    let z = (ctx.pixels_per_point() / ctx.native_pixels_per_point().unwrap_or(1.0)).max(0.1);
    let PHONE_BAND_H: f32 = 56.0 / z;
    let rect = Rect::from_min_max(pos2(full.left(), top), pos2(full.right(), top + PHONE_BAND_H));
    ui.allocate_rect(Rect::from_min_max(ui.max_rect().left_top(), pos2(ui.max_rect().right(), top + PHONE_BAND_H)), Sense::hover());
    // The shell may give the title row less height than asked: centre on what is shown.
    let rect = if ui.clip_rect().bottom() > rect.top() + 24.0 / z { Rect::from_min_max(rect.min, pos2(rect.right(), rect.bottom().min(ui.clip_rect().bottom()))) } else { rect };
    vertical_gradient(ui, rect, BAND_TOP, BAND_BOTTOM);
    let cy = rect.center().y;
    let active = app.active_ids();
    let (dirty, can_undo, can_redo, name) = match active.and_then(|(_, id)| app.session.get(id)) {
        Some(doc) => (doc.dirty, doc.can_undo().is_some(), doc.can_redo().is_some(), doc.display_name()),
        None => (false, false, false, String::new()),
    };
    let B: f32 = 46.0 / z;
    if band_icon(ui, Rect::from_center_size(pos2(rect.left() + 4.0 / z + B / 2.0, cy), vec2(B, B)), "chevron_left", "Zurück", true)
        && let Some(back) = &app.feder.phone_back
    {
        back();
    }
    let mut x = rect.right() - 4.0 / z;
    let mut run = None;
    for (icon, label, id, enabled) in [
        ("redo", "Wiederholen", "edit.redo", can_redo),
        ("undo", "Rückgängig", "edit.undo", can_undo),
        ("save", "Speichern", "file.save", active.is_some()),
        ("search", "Suchen", "edit.find", active.is_some()),
    ] {
        let r = Rect::from_center_size(pos2(x - B / 2.0, cy), vec2(B, B));
        if band_icon(ui, r, icon, label, enabled) {
            run = Some(id);
        }
        x -= B;
    }
    // Name und Speicherstand, zwischen Zurück und den Knöpfen, notfalls gekürzt.
    let left = rect.left() + 10.0 / z + B;
    let width = (x - 6.0 / z - left).max(20.0);
    let state = if active.is_none() { "" } else if dirty { "Wird gespeichert …" } else { "Automatisch gespeichert" };
    let p = ui.painter();
    let fit = |text: String, size: f32| {
        let mut job = egui::text::LayoutJob::simple_singleline(text, FontId::proportional(size), Color32::WHITE);
        if size > 15.0 / z {
            job.sections[0].format.font_id = FontId::new(size, egui::FontFamily::Name("semibold".into()));
        }
        job.wrap = egui::text::TextWrapping::truncate_at_width(width);
        p.layout_job(job)
    };
    // So groß wie in Text, Tabelle und Präsentation, soweit die Leiste es zulässt.
    let title = fit(name, 19.0 / z);
    let sub = fit(state.to_string(), 13.0 / z);
    let h = title.size().y + sub.size().y;
    let y = cy - h / 2.0;
    let th = title.size().y;
    p.galley(pos2(left, y), title, Color32::WHITE);
    p.galley(pos2(left, y + th), sub, Color32::from_white_alpha(0xD8));
    // Antippen des Namens öffnet die Datei-Seite.
    let name_rect = Rect::from_min_max(pos2(left, rect.top()), pos2(left + width, rect.bottom()));
    if active.is_some() && ui.interact(name_rect, Id::unique("feder-phone-title"), Sense::click()).clicked() {
        app.feder.phone_file = true;
        app.feder.phone_more = false;
    }
    if let Some(id) = run {
        if id == "file.save"
            && let Some(hint) = &app.feder.phone_save
        {
            hint();
        }
        app.execute(&ctx, id);
    }
}

/// Minimize, Maximize/Restore and Close at the right end of `band`; returns their left edge and whether Close was
/// clicked (the app then asks about unsaved work before it closes).
fn window_buttons(ui: &mut Ui, band: Rect) -> (f32, bool) {
    const W: f32 = 46.0;
    let ctx = ui.ctx().clone();
    let host = WindowHost::of(&ctx);
    let viewport = host.current();
    let maximized = windows::shell_of(&ctx, viewport).window.state == WindowState::Maximized;
    let mut close = false;
    let mut left = band.right();
    for kind in ["close", "maximize", "minimize"] {
        let r = Rect::from_min_max(pos2(left - W, band.top()), pos2(left, band.bottom()));
        left -= W;
        let resp = ui.interact(r, Id::unique(("feder-window", kind)), Sense::click());
        let label = match kind {
            "minimize" => "Minimieren",
            "maximize" if maximized => "Verkleinern",
            "maximize" => "Maximieren",
            _ => "Schließen",
        };
        let hot = resp.hovered() || resp.is_pointer_button_down_on();
        if hot {
            let fill = if kind == "close" { Color32::from_rgb(0xC4, 0x2B, 0x1C) } else { Color32::from_white_alpha(40) };
            ui.painter().rect_filled(r, 0.0, fill);
        }
        let m = r.center();
        let stroke = Stroke::new(1.2, Color32::WHITE);
        let p = ui.painter();
        match kind {
            "minimize" => {
                p.line_segment([pos2(m.x - 5.0, m.y), pos2(m.x + 5.0, m.y)], stroke);
            }
            "maximize" if maximized => {
                let front = Rect::from_min_size(pos2(m.x - 5.0, m.y - 3.0), vec2(8.0, 8.0));
                p.rect_stroke(front, 0.0, stroke, egui::StrokeKind::Inside);
                p.line_segment([pos2(m.x - 3.0, m.y - 5.0), pos2(m.x + 5.0, m.y - 5.0)], stroke);
                p.line_segment([pos2(m.x + 5.0, m.y - 5.0), pos2(m.x + 5.0, m.y + 3.0)], stroke);
            }
            "maximize" => {
                p.rect_stroke(Rect::from_center_size(m, vec2(10.0, 10.0)), 0.0, stroke, egui::StrokeKind::Inside);
            }
            _ => {
                p.line_segment([m - vec2(5.0, 5.0), m + vec2(5.0, 5.0)], stroke);
                p.line_segment([m + vec2(5.0, -5.0), m - vec2(5.0, -5.0)], stroke);
            }
        }
        if resp.on_hover_text(label).clicked() {
            let _ = match kind {
                "minimize" => host.act(viewport, WindowAction::Minimize),
                "maximize" => host.act(viewport, WindowAction::SetMaximized(!maximized)),
                _ => {
                    close = true;
                    true
                }
            };
        }
    }
    (left, close)
}

/// Whether the left panel shows: a document is open, reading mode isn't resting, and there is something to list
/// (the PDF's contents or bookmarks of the reader's own), or the reader opened it on the bookmarks.
pub(crate) fn left_visible(app: &mut PdfCraftApp, ctx: &egui::Context) -> bool {
    if !app.feder.left_open || app.feder.calm(ctx) || app.feder.reading {
        return false;
    }
    let Some((_, id)) = app.active_ids() else { return false };
    let has_outline = app.session.get(id).is_some_and(|d| !d.info.outline.is_empty());
    let key = doc_key(app).unwrap_or_default();
    let has_marks = !app.feder.marks_of(&key).is_empty();
    has_outline || has_marks || app.feder.left_tab == LeftTab::Bookmarks
}

/// The left panel: Inhalt (the PDF's outline) or Lesezeichen (the reader's own bookmarks).
pub(crate) fn left_panel(app: &mut PdfCraftApp, ui: &mut Ui) {
    let rect = ui.max_rect();
    ui.painter().rect_filled(rect, 0.0, Color32::WHITE);
    ui.painter().line_segment([rect.right_top(), rect.right_bottom()], Stroke::new(1.0, LINE));
    ui.add_space(12.0);
    // The switch between the two lists.
    let seg = Rect::from_min_size(pos2(rect.left() + 12.0, ui.cursor().top()), vec2(rect.width() - 24.0, 34.0));
    ui.allocate_rect(seg, Sense::hover());
    ui.painter().rect_filled(seg, CornerRadius::same(9), Color32::from_rgb(0xee, 0xf2, 0xf2));
    for (i, (tab, label)) in [(LeftTab::Contents, "Inhalt"), (LeftTab::Bookmarks, "Lesezeichen")].into_iter().enumerate() {
        let half = Rect::from_min_size(pos2(seg.left() + 3.0 + i as f32 * (seg.width() - 6.0) / 2.0, seg.top() + 3.0), vec2((seg.width() - 6.0) / 2.0, 28.0));
        let resp = ui.interact(half, ui.scope_id().with(("feder-left-tab", i)), Sense::click());
        let on = app.feder.left_tab == tab;
        if on {
            ui.painter().rect_filled(half, CornerRadius::same(7), Color32::WHITE);
        }
        let font = FontId::proportional(13.0);
        let color = if on { INK } else { MUTED };
        ui.painter().text(half.center(), Align2::CENTER_CENTER, label, font, color);
        if resp.clicked() {
            app.feder.left_tab = tab;
        }
    }
    ui.add_space(10.0);
    let inner = Rect::from_min_max(pos2(rect.left() + 10.0, ui.cursor().top()), pos2(rect.right() - 10.0, rect.bottom()));
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| match app.feder.left_tab {
        LeftTab::Contents => contents(app, ui),
        LeftTab::Bookmarks => bookmarks(app, ui),
    });
}

fn contents(app: &mut PdfCraftApp, ui: &mut Ui) {
    let Some((index, id)) = app.active_ids() else { return };
    if app.session.get(id).is_some_and(|d| d.info.outline.is_empty()) {
        ui.add_space(20.0);
        ui.vertical_centered(|ui| {
            ui.label(egui::RichText::new("Dieses PDF hat kein Inhaltsverzeichnis.").color(MUTED).size(13.0));
        });
        return;
    }
    let _ = (index, id);
    crate::panels::outline_body(app, ui);
}

fn bookmarks(app: &mut PdfCraftApp, ui: &mut Ui) {
    let Some(key) = doc_key(app) else { return };
    let Some((index, _)) = app.active_ids() else { return };
    let current = app.views.get(index).map_or(0, |v| v.current());
    let marks = app.feder.marks_of(&key);
    let mut go = None;
    let mut remove = None;
    egui::ScrollArea::vertical().auto_shrink([false, true]).show(ui, |ui| {
        for mark in &marks {
            let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 16.0, 36.0), Sense::click());
            let row = row.translate(vec2(8.0, 0.0));
            if mark.page == current {
                ui.painter().rect_filled(row, CornerRadius::same(7), LIGHT);
            } else if resp.hovered() {
                ui.painter().rect_filled(row, CornerRadius::same(7), Color32::from_rgb(0xf4, 0xf6, 0xf6));
            }
            ui.painter().rect_filled(Rect::from_min_size(row.left_top() + vec2(0.0, 6.0), vec2(3.0, row.height() - 12.0)), 0.0, RED);
            ui.painter().text(row.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, format!("Seite {}", mark.page + 1), FontId::proportional(13.0), MUTED);
            ui.painter().text(row.left_center() + vec2(78.0, 0.0), Align2::LEFT_CENTER, &mark.title, FontId::proportional(14.0), TEXT);
            let x = Rect::from_center_size(row.right_center() - vec2(16.0, 0.0), vec2(22.0, 22.0));
            let xr = ui.interact(x, ui.scope_id().with(("feder-mark-x", mark.page)), Sense::click());
            if resp.hovered() || xr.hovered() {
                ui.painter().text(x.center(), Align2::CENTER_CENTER, "×", FontId::proportional(16.0), MUTED);
            }
            if xr.on_hover_text("Lesezeichen entfernen").clicked() {
                remove = Some(mark.page);
            } else if resp.clicked() {
                go = Some(mark.page);
            }
        }
        ui.add_space(10.0);
        let has = marks.iter().any(|m| m.page == current);
        let label = if has { "Lesezeichen entfernen" } else { "+ Lesezeichen für diese Seite" };
        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width() - 16.0, 36.0), Sense::click());
        let r = r.translate(vec2(8.0, 0.0));
        ui.painter().rect_stroke(r, CornerRadius::same(8), Stroke::new(1.0, ACCENT), egui::StrokeKind::Inside);
        if resp.hovered() {
            ui.painter().rect_filled(r.shrink(1.0), CornerRadius::same(8), LIGHT);
        }
        ui.painter().text(r.center(), Align2::CENTER_CENTER, label, FontId::proportional(13.5), INK);
        if resp.clicked() {
            toggle_bookmark(app);
        }
    });
    if let Some(page) = remove {
        app.feder.remove_mark(&key, page);
    }
    if let Some(page) = go
        && let Some(view) = app.views.get_mut(index)
    {
        view.go_to_page(page);
    }
}

/// Sets or removes the bookmark of the current page; its name is the outline entry of the page, else "Seite n".
pub(crate) fn toggle_bookmark(app: &mut PdfCraftApp) {
    let Some(key) = doc_key(app) else { return };
    let Some((index, id)) = app.active_ids() else { return };
    let page = app.views.get(index).map_or(0, |v| v.current());
    let title = app
        .session
        .get(id)
        .and_then(|d| {
            fn find(items: &[pdfcraft_render::OutlineItem], page: usize) -> Option<String> {
                let mut best = None;
                for item in items {
                    if item.page.is_some_and(|p| p <= page) {
                        best = Some(item.title.clone());
                    }
                    if let Some(t) = find(&item.children, page) {
                        best = Some(t);
                    }
                }
                best
            }
            find(&d.info.outline, page)
        })
        .unwrap_or_else(|| format!("Seite {}", page + 1));
    app.feder.toggle_mark(&key, page, title);
    app.feder.left_open = true;
    app.feder.left_tab = LeftTab::Bookmarks;
}

/// One tool of the strip: its icon, label, colour and what it does.
struct Tool {
    icon: &'static str,
    label: &'static str,
    color: Color32,
    action: Action,
}

#[derive(Clone, Copy)]
enum Action {
    Command(&'static str),
    Reading,
    Bookmark,
}

const TOOLS: &[&[Tool]] = &[
    &[
        Tool { icon: "mouse_pointer_2", label: "Auswählen", color: DARK, action: Action::Command("view.select_tool") },
        Tool { icon: "highlighter", label: "Markieren", color: AMBER, action: Action::Command("comment.highlight") },
        Tool { icon: "sticky-note", label: "Notiz", color: AMBER, action: Action::Command("comment.note") },
    ],
    &[
        Tool { icon: "type", label: "Ausfüllen", color: BLUE, action: Action::Command("sign.fill.text") },
        Tool { icon: "signature", label: "Unterschreiben", color: BLUE, action: Action::Command("sign.fill.signature") },
    ],
    &[
        Tool { icon: "book-open", label: "Lesemodus", color: PURPLE, action: Action::Reading },
        Tool { icon: "bookmark-plus", label: "Lesezeichen", color: RED, action: Action::Bookmark },
        Tool { icon: "search", label: "Suchen", color: PURPLE, action: Action::Command("edit.find") },
        Tool { icon: "printer", label: "Drucken", color: BLUE, action: Action::Command("print.dialog") },
    ],
];

fn tool_active(app: &PdfCraftApp, action: Action) -> bool {
    match action {
        Action::Reading => app.feder.reading,
        Action::Bookmark => !app.feder.reading && app.feder.left_open && app.feder.left_tab == LeftTab::Bookmarks,
        Action::Command("view.select_tool") => matches!(app.quick_tool, QuickTool::Select),
        Action::Command("comment.highlight") => matches!(app.quick_tool, QuickTool::Comment(crate::comments::CommentTool::Highlight)),
        Action::Command("comment.note") => matches!(app.quick_tool, QuickTool::Comment(crate::comments::CommentTool::Note)),
        Action::Command("sign.fill.text") => matches!(app.quick_tool, QuickTool::Fill(crate::fill_sign::FillTool::Text)),
        Action::Command("sign.fill.signature") => matches!(app.quick_tool, QuickTool::Fill(crate::fill_sign::FillTool::Signature)),
        Action::Command(_) => false,
    }
}

/// The floating strip at the right of the pages, and the page pill at the bottom. Drawn over `area`, the pages.
pub(crate) fn overlays(app: &mut PdfCraftApp, ctx: &egui::Context, area: Rect) {
    let list = app.feder.list;
    if list.is_positive() {
        egui::Area::new(Id::unique("feder-contents")).order(egui::Order::Middle).fixed_pos(list.min).show(ctx, |ui| {
            ui.set_clip_rect(list);
            ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| left_panel(app, ui));
        });
    }
    if app.active_ids().is_none() || !area.is_positive() {
        return;
    }
    // Clear of the notice bar over the pages.
    let area = Rect::from_min_max(pos2(area.left(), area.top() + app.notice_inset), area.max);
    // Any pointer move brings the controls back in reading mode.
    let (moved, now) = ctx.input(|i| (i.pointer.delta() != egui::Vec2::ZERO || i.pointer.any_pressed() || !i.events.is_empty(), i.time));
    if moved {
        app.feder.last_motion = now;
    }
    if app.feder.reading && !app.feder.calm(ctx) {
        // Check again when the controls should hide.
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(CALM_AFTER + 0.1));
    }
    if app.feder.calm(ctx) {
        return;
    }
    if app.feder.phone {
        if app.feder.phone_file {
            phone_file_page(app, ctx);
            return;
        }
        let bar = phone_tools(app, ctx, area);
        page_badge(app, ctx, Rect::from_min_max(area.min, pos2(area.right(), area.bottom() - bar)));
        if app.feder.phone_more {
            phone_more(app, ctx, area, bar);
        }
        return;
    }
    strip(app, ctx, area);
    page_pill(app, ctx, area);
}

/// Feder auf dem Handy: die Werkzeuge als Leiste unten über den Seiten: Markieren, Notiz, Ausfüllen, Unterschreiben
/// und „Mehr“. Antippen schaltet ein Werkzeug an, nochmal Antippen wieder aus. Gibt die Höhe der Leiste zurück.
fn phone_tools(app: &mut PdfCraftApp, ctx: &egui::Context, area: Rect) -> f32 {
    // Neuer Stil wie Text, Tabelle und Präsentation (Lias Entwurf „Leser im neuen Stil“): ein
    // Hinweis, was gerade geht, und darunter Knöpfe als Pillen.
    const H: f32 = 52.0;
    const CHIP_H: f32 = 34.0;
    let tools: [(&'static str, Option<Action>, &'static str); 6] = [
        ("Lesen", Some(Action::Command("view.select_tool")), "Wischen zum Blättern, zwei Finger zum Vergrößern."),
        ("Markieren", Some(Action::Command("comment.highlight")), "Mit dem Finger über den Text streichen, um ihn gelb zu markieren."),
        ("Notiz", Some(Action::Command("comment.note")), "Auf die Stelle tippen, an die die Notiz soll."),
        ("Ausfüllen", Some(Action::Command("sign.fill.text")), "Auf ein Feld oder eine Linie tippen und hineinschreiben."),
        ("Unterschreiben", Some(Action::Command("sign.fill.signature")), "Auf die Stelle tippen, an die die Unterschrift soll."),
        ("Mehr", None, ""),
    ];
    let rect = Rect::from_min_max(pos2(area.left(), area.bottom() - H), area.max);
    let mut run = None;
    let mut more = false;
    // Welches Werkzeug an ist; keins = Lesen.
    let active: Vec<bool> = tools
        .iter()
        .map(|(_, action, _)| match action {
            Some(Action::Command("view.select_tool")) => false,
            Some(a) => tool_active(app, *a),
            None => app.feder.phone_more,
        })
        .collect();
    let any = active[1..5].iter().any(|b| *b);
    egui::Area::new(Id::unique("feder-phone-tools")).order(egui::Order::Foreground).fixed_pos(rect.min).show(ctx, |ui| {
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::ZERO, Color32::WHITE);
        p.line_segment([rect.left_top(), rect.right_top()], Stroke::new(1.0, LINE));
        ui.allocate_rect(rect, Sense::hover());
        let row = Rect::from_min_size(pos2(rect.left() + 10.0, rect.top() + 9.0), vec2(rect.width() - 20.0, CHIP_H));
        ui.scope_builder(egui::UiBuilder::new().max_rect(row), |ui| {
            egui::ScrollArea::horizontal().id_salt("feder-phone-tools-row").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for (i, (label, action, _)) in tools.iter().enumerate() {
                        let on = if i == 0 { !any && !app.feder.phone_more } else { active[i] };
                        let font = FontId::proportional(13.5);
                        let w = ui.fonts_mut(|f| f.layout_no_wrap(label.to_string(), font.clone(), Color32::WHITE).size().x) + 22.0;
                        let (r, resp) = ui.allocate_exact_size(vec2(w, CHIP_H), Sense::click());
                        let p = ui.painter();
                        if on {
                            p.rect_filled(r, CornerRadius::same(17), ACCENT);
                        } else {
                            p.rect_filled(r, CornerRadius::same(17), if resp.is_pointer_button_down_on() { Color32::from_rgb(0xf0, 0xf3, 0xf3) } else { Color32::WHITE });
                            p.rect_stroke(r, CornerRadius::same(17), Stroke::new(1.0, LINE), egui::StrokeKind::Inside);
                        }
                        p.text(r.center(), Align2::CENTER_CENTER, *label, font, if on { Color32::WHITE } else { TEXT });
                        let l = *label;
                        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, l));
                        if resp.clicked() {
                            match action {
                                // Ein Werkzeug, das an ist, geht beim zweiten Antippen aus (zurück zum Lesen).
                                Some(_) if on && i > 0 => run = Some(Action::Command("view.select_tool")),
                                Some(a) => run = Some(*a),
                                None => more = true,
                            }
                        }
                    }
                });
            });
        });
    });
    if more {
        app.feder.phone_more = !app.feder.phone_more;
    }
    if let Some(Action::Command(id)) = run {
        app.feder.phone_more = false;
        app.execute(ctx, id);
    }
    H
}

/// Feder auf dem Handy: „2 / 44“ rechts über den Seiten, solange gescrollt wird.
fn page_badge(app: &mut PdfCraftApp, ctx: &egui::Context, area: Rect) {
    let Some((index, _)) = app.active_ids() else { return };
    let Some(view) = app.views.get(index) else { return };
    let (current, count) = (view.current(), view.page_count());
    let now = ctx.input(|i| i.time);
    let key = Id::unique("feder-phone-badge");
    let last: (usize, f64) = ctx.data(|d| d.get_temp(key)).unwrap_or((usize::MAX, f64::NEG_INFINITY));
    let scrolling = ctx.input(|i| i.smooth_scroll_delta != egui::Vec2::ZERO || i.pointer.is_decidedly_dragging());
    let since = if current != last.0 || scrolling { now } else { last.1 };
    ctx.data_mut(|d| d.insert_temp(key, (current, since)));
    let age = now - since;
    if age > 1.6 {
        return;
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(200));
    let alpha = if age < 1.2 { 1.0 } else { 1.0 - ((age - 1.2) / 0.4) as f32 };
    let text = format!("{} / {}", current + 1, count);
    egui::Area::new(Id::unique("feder-phone-badge-area")).order(egui::Order::Foreground).interactable(false).fixed_pos(area.min).show(ctx, |ui| {
        let p = ui.painter();
        let galley = p.layout_no_wrap(text, FontId::proportional(13.0), Color32::WHITE);
        let r = Rect::from_min_size(pos2(area.right() - galley.size().x - 34.0, area.top() + 14.0), galley.size() + vec2(20.0, 10.0));
        p.rect_filled(r, CornerRadius::same(14), Color32::from_rgba_unmultiplied(40, 50, 52, (200.0 * alpha) as u8));
        p.galley(r.min + vec2(10.0, 5.0), galley, Color32::from_white_alpha((255.0 * alpha) as u8));
    });
}

/// Feder auf dem Handy: das Fenster „Mehr“ über der Werkzeugleiste: Suchen, Lesezeichen, Inhalt, Teilen, Drucken.
fn phone_more(app: &mut PdfCraftApp, ctx: &egui::Context, area: Rect, bar: f32) {
    use crate::phone_kit as kit;
    let k = kit::Kit::new(ACCENT, LIGHT);
    let h = 2.0 * 74.0 + 34.0;
    let rect = Rect::from_min_max(pos2(area.left(), area.bottom() - bar - h), pos2(area.right(), area.bottom() - bar));
    let mut hit = None;
    // Das Dokument dahinter abdunkeln (Entwurf A „Mehr“-Fenster, wie in Text, Tabelle und Präsentation).
    ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, Id::new("feder-sheet-scrim")))
        .rect_filled(ctx.content_rect(), CornerRadius::ZERO, Color32::from_rgba_premultiplied(6, 9, 10, 80));
    egui::Area::new(Id::unique("feder-phone-more")).order(egui::Order::Foreground).fixed_pos(rect.min).show(ctx, |ui| {
        ui.set_width(rect.width());
        let p = ui.painter();
        p.rect_filled(rect.translate(vec2(0.0, -2.0)).expand2(vec2(0.0, 2.0)), CornerRadius { nw: 22, ne: 22, sw: 0, se: 0 }, Color32::from_black_alpha(18));
        p.rect_filled(rect, CornerRadius { nw: 22, ne: 22, sw: 0, se: 0 }, Color32::from_rgb(0xe9, 0xee, 0xef));
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            if kit::grab(ui, &k) {
                app.feder.phone_more = false;
            }
            // Die Symbole kommen aus dem Katalog der App (icon_at braucht eine Ui); die Kacheln zeichnen sie danach.
            let none = |_: &egui::Painter, _: Rect, _: Color32| {};
            let items: [(&dyn Fn(&egui::Painter, Rect, Color32), &str, bool); 5] =
                [(&none, "Suchen", true), (&none, "Lesezeichen", true), (&none, "Inhalt", true), (&none, "Teilen", true), (&none, "Drucken", true)];
            let top = ui.cursor().top();
            hit = kit::tiles(ui, &k, "leser-more", &items).map(|(i, _)| i);
            // Symbole in die Kacheln (vier pro Zeile, wie kit::tiles sie legt).
            let icons = ["search", "bookmark-plus", "book-open", "share-2", "printer"];
            let row_w = rect.width() - 28.0;
            let w = (row_w - 3.0 * 8.0) / 4.0;
            for (i, name) in icons.iter().enumerate() {
                let (line, col) = (i / 4, i % 4);
                let x = rect.left() + 14.0 + col as f32 * (w + 8.0) + w / 2.0;
                let y = top + line as f32 * 74.0 + 24.0;
                icon_at(ui, Rect::from_center_size(pos2(x, y), vec2(24.0, 24.0)), name, ACCENT);
            }
        });
    });
    // Tippen außerhalb schließt das Fenster.
    if hit.is_none() && ctx.input(|i| i.pointer.any_pressed()) && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|pos| pos.y < rect.top()) {
        app.feder.phone_more = false;
    }
    let Some(i) = hit else { return };
    app.feder.phone_more = false;
    match i {
        0 => drop(app.execute(ctx, "edit.find")),
        1 => {
            app.feder.left_open = !(app.feder.left_open && app.feder.left_tab == LeftTab::Bookmarks);
            app.feder.left_tab = LeftTab::Bookmarks;
        }
        2 => {
            app.feder.left_open = !(app.feder.left_open && app.feder.left_tab == LeftTab::Contents);
            app.feder.left_tab = LeftTab::Contents;
        }
        3 => phone_share(app, ctx),
        _ => {
            phone_save_now(app, ctx);
            phone_host(app, "printFile");
        }
    }
}

/// Feder auf dem Handy ohne geöffnetes PDF: keine Startseite der PC-Fassung. Beim Öffnen einer Datei ist der
/// Leser hier nur kurz; erst wenn nach ein paar Sekunden nichts kommt, gibt es einen Knopf zum Öffnen.
pub(crate) fn phone_empty(app: &mut PdfCraftApp, ui: &mut Ui) {
    let rect = ui.max_rect();
    ui.painter().rect_filled(rect, 0.0, Color32::from_rgb(0xe9, 0xee, 0xee));
    let time = ui.ctx().input(|i| i.time);
    if time < 4.0 {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        return;
    }
    let ink = Color32::from_rgb(0x1c, 0x2a, 0x2c);
    let c = rect.center();
    ui.painter().text(pos2(c.x, c.y - 40.0), Align2::CENTER_CENTER, "Kein PDF geöffnet", FontId::proportional(17.0), ink);
    let label = "PDF öffnen";
    let b = Rect::from_center_size(pos2(c.x, c.y + 10.0), vec2(160.0, 44.0));
    let resp = ui.interact(b, Id::unique("feder-phone-open"), Sense::click());
    let fill = if resp.is_pointer_button_down_on() { Color32::from_rgb(0x83, 0x62, 0x0f) } else { Color32::from_rgb(0x94, 0x70, 0x1a) };
    ui.painter().rect_filled(b, CornerRadius::same(22), fill);
    ui.painter().text(b.center(), Align2::CENTER_CENTER, label, FontId::proportional(16.0), Color32::WHITE);
    if resp.clicked() {
        phone_host(app, "openFile");
    }
}

fn phone_host(app: &PdfCraftApp, method: &str) -> String {
    app.feder.phone_host.as_ref().map(|h| h(method)).unwrap_or_default()
}

/// Ungesicherte Markierungen zuerst in die Datei, damit Teilen und Drucken sie mitnehmen.
fn phone_save_now(app: &mut PdfCraftApp, ctx: &egui::Context) {
    let dirty = app.active_ids().and_then(|(_, id)| app.session.get(id)).is_some_and(|d| d.dirty);
    if dirty {
        app.execute(ctx, "file.save");
    }
}

fn phone_share(app: &mut PdfCraftApp, ctx: &egui::Context) {
    phone_save_now(app, ctx);
    phone_host(app, "share");
}

/// Feder auf dem Handy: die Datei-Seite (wie in Text, Tabelle und Präsentation, ohne „Als PDF“).
fn phone_file_page(app: &mut PdfCraftApp, ctx: &egui::Context) {
    use crate::phone_kit::{self as kit, FileAction};
    let k = kit::Kit::new(ACCENT, LIGHT);
    let place = phone_host(app, "fileInfo");
    let (name, dirty) = match app.active_ids().and_then(|(_, id)| app.session.get(id)) {
        Some(d) => (d.display_name(), d.dirty),
        None => (String::new(), false),
    };
    let saved = if place.is_empty() { None } else { Some(!dirty) };
    let full = ctx.content_rect();
    let mut action = None;
    egui::Area::new(Id::unique("feder-phone-file")).order(egui::Order::Foreground).fixed_pos(full.min).show(ctx, |ui| {
        ui.set_min_size(full.size());
        ui.scope_builder(egui::UiBuilder::new().max_rect(full), |ui| {
            let band = |p: &egui::Painter, r: Rect| {
                let mut mesh = egui::Mesh::default();
                mesh.colored_vertex(r.left_top(), BAND_TOP);
                mesh.colored_vertex(r.right_top(), BAND_TOP);
                mesh.colored_vertex(r.left_bottom(), BAND_BOTTOM);
                mesh.colored_vertex(r.right_bottom(), BAND_BOTTOM);
                mesh.add_triangle(0, 1, 2);
                mesh.add_triangle(1, 2, 3);
                p.add(egui::Shape::mesh(mesh));
            };
            action = kit::file_page(ui, &k, &band, BAND_H, &name, &place, saved, false);
        });
    });
    let Some(action) = action else { return };
    match action {
        FileAction::Back => app.feder.phone_file = false,
        FileAction::SaveAs => {
            phone_host(app, "saveAsNext");
            app.execute(ctx, "file.save");
            app.feder.phone_file = false;
        }
        FileAction::Rename => {
            phone_save_now(app, ctx);
            phone_host(app, "rename");
        }
        FileAction::Pdf => {}
        FileAction::Share => phone_share(app, ctx),
        FileAction::Print => {
            phone_save_now(app, ctx);
            phone_host(app, "printFile");
        }
        FileAction::Close => {
            app.feder.phone_file = false;
            if let Some(back) = &app.feder.phone_back {
                back();
            }
        }
    }
}

fn strip(app: &mut PdfCraftApp, ctx: &egui::Context, area: Rect) {
    const W: f32 = 96.0;
    const ROW: f32 = 58.0;
    let rows: f32 = TOOLS.iter().map(|g| g.len() as f32).sum();
    let gaps = (TOOLS.len() - 1) as f32;
    let h = rows * ROW + gaps * 13.0 + 16.0;
    let rect = Rect::from_min_size(pos2(area.right() - W - 20.0, area.top() + 20.0), vec2(W, h));
    let mut run = None;
    egui::Area::new(Id::unique("feder-strip")).order(egui::Order::Foreground).fixed_pos(rect.min).show(ctx, |ui| {
        let p = ui.painter();
        p.add(egui::Shape::rect_filled(rect.translate(vec2(0.0, 3.0)).expand(2.0), CornerRadius::same(16), Color32::from_black_alpha(22)));
        p.rect_filled(rect, CornerRadius::same(14), Color32::WHITE);
        ui.allocate_rect(rect, Sense::hover());
        let mut y = rect.top() + 8.0;
        for (g, group) in TOOLS.iter().enumerate() {
            if g > 0 {
                ui.painter().line_segment([pos2(rect.left() + 18.0, y + 6.0), pos2(rect.right() - 18.0, y + 6.0)], Stroke::new(1.0, LINE));
                y += 13.0;
            }
            for tool in group.iter() {
                let r = Rect::from_min_size(pos2(rect.left() + 6.0, y), vec2(W - 12.0, ROW - 4.0));
                let resp = ui.interact(r, Id::unique(("feder-tool", tool.label)), Sense::click());
                let on = tool_active(app, tool.action);
                if on {
                    ui.painter().rect_filled(r, CornerRadius::same(9), LIGHT);
                } else if resp.hovered() {
                    ui.painter().rect_filled(r, CornerRadius::same(9), Color32::from_rgb(0xf4, 0xf6, 0xf6));
                }
                icon_at(ui, Rect::from_center_size(pos2(r.center().x, r.top() + 18.0), vec2(26.0, 26.0)), tool.icon, tool.color);
                let font = FontId::proportional(12.5);
                ui.painter().text(pos2(r.center().x, r.bottom() - 13.0), Align2::CENTER_CENTER, tool.label, font, if on { INK } else { TEXT });
                if resp.clicked() {
                    run = Some(tool.action);
                }
                y += ROW;
            }
        }
    });
    match run {
        Some(Action::Command(id)) => {
            app.execute(ctx, id);
        }
        Some(Action::Reading) => set_reading(app, ctx, !app.feder.reading),
        Some(Action::Bookmark) => {
            if app.feder.left_open && app.feder.left_tab == LeftTab::Bookmarks {
                app.feder.left_tab = LeftTab::Contents;
                let has_outline = app.active_ids().and_then(|(_, id)| app.session.get(id)).is_some_and(|d| !d.info.outline.is_empty());
                if !has_outline {
                    app.feder.left_open = false;
                }
            } else {
                app.feder.left_open = true;
                app.feder.left_tab = LeftTab::Bookmarks;
            }
        }
        None => {}
    }
}

fn page_pill(app: &mut PdfCraftApp, ctx: &egui::Context, area: Rect) {
    let Some((index, _)) = app.active_ids() else { return };
    let Some(view) = app.views.get(index) else { return };
    let (current, count) = (view.current(), view.page_count());
    let two = app.feder.reading;
    let pages = if two && current + 1 < count && !(current == 0 && view.view.cover) {
        format!("{}–{} / {}", current + 1, current + 2, count)
    } else {
        format!("{} / {}", current + 1, count)
    };
    let zoom = format!("{:.0} %", view.zoom() * 100.0);
    // Auf schmalen Bildschirmen (Handy) rückt alles enger zusammen.
    let k = ((area.width() - 16.0) / 330.0).clamp(0.6, 1.0);
    let w = 330.0 * k;
    let rect = Rect::from_center_size(pos2(area.center().x, area.bottom() - 36.0), vec2(w, 44.0));
    let mut run = None;
    egui::Area::new(Id::unique("feder-pill")).order(egui::Order::Foreground).fixed_pos(rect.min).show(ctx, |ui| {
        let p = ui.painter();
        p.rect_filled(rect.translate(vec2(0.0, 3.0)).expand(2.0), CornerRadius::same(24), Color32::from_black_alpha(22));
        p.rect_filled(rect, CornerRadius::same(22), Color32::WHITE);
        ui.allocate_rect(rect, Sense::hover());
        let cy = rect.center().y;
        let mut button = |ui: &mut Ui, x: f32, icon: &'static str, label: &str, color: Color32, id: &'static str| {
            let r = Rect::from_center_size(pos2(x, cy), vec2(32.0, 32.0));
            let resp = ui.interact(r, Id::unique(("feder-pill", id)), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(r, CornerRadius::same(16), Color32::from_rgb(0xf0, 0xf3, 0xf3));
            }
            icon_at(ui, r.shrink(5.0), icon, color);
            if resp.on_hover_text(label).clicked() {
                run = Some(id);
            }
        };
        let l = rect.left();
        button(ui, l + 26.0 * k, "chevron_left", "Vorherige Seite", TEAL, "view.previous_page");
        ui.painter().text(pos2(l + 92.0 * k, cy), Align2::CENTER_CENTER, &pages, FontId::proportional(14.5), TEXT);
        button(ui, l + 158.0 * k, "chevron_right", "Nächste Seite", TEAL, "view.next_page");
        ui.painter().line_segment([pos2(l + 184.0 * k, cy - 12.0), pos2(l + 184.0 * k, cy + 12.0)], Stroke::new(1.0, LINE));
        button(ui, l + 208.0 * k, "zoom_out", "Verkleinern", BLUE, "view.zoom.out");
        ui.painter().text(pos2(l + 254.0 * k, cy), Align2::CENTER_CENTER, &zoom, FontId::proportional(14.5), TEXT);
        button(ui, l + 300.0 * k, "zoom_in", "Vergrößern", BLUE, "view.zoom.in");
    });
    if let Some(id) = run {
        app.execute(ctx, id);
    }
}

/// Reading mode turns a whole spread at a time: the arrow keys, Page Up/Down and Space, a notch of the wheel, or a
/// click on the free room beside the pages. Escape leaves reading mode.
pub(crate) fn reading_input(app: &mut PdfCraftApp, ctx: &egui::Context) {
    if !app.feder.reading || app.active_ids().is_none() {
        return;
    }
    use egui::{Key, Modifiers};
    let area = app.feder.area;
    let now = ctx.input(|i| i.time);
    let (mut step, leave) = ctx.input_mut(|i| {
        let mut step = 0i32;
        for key in [Key::ArrowRight, Key::ArrowDown, Key::PageDown, Key::Space] {
            if i.consume_key(Modifiers::NONE, key) {
                step += 1;
            }
        }
        for key in [Key::ArrowLeft, Key::ArrowUp, Key::PageUp] {
            if i.consume_key(Modifiers::NONE, key) {
                step -= 1;
            }
        }
        // The wheel turns pages instead of scrolling; a pinch or Ctrl+wheel still zooms.
        if !i.modifiers.command {
            let dy: f32 = i.events.iter().map(|e| if let egui::Event::MouseWheel { delta, .. } = e { delta.y } else { 0.0 }).sum();
            if dy.abs() > 0.5 {
                step += if dy < 0.0 { 1 } else { -1 };
            }
            i.smooth_scroll_delta = egui::Vec2::ZERO;
            i.events.retain(|e| !matches!(e, egui::Event::MouseWheel { .. }));
        }
        (step, false)
    });
    // A wheel sends many notches for one flick: one turn per quarter second.
    if step.abs() == 1 && !ctx.input(|i| i.pointer.any_click()) {
        let last = ctx.data(|d| d.get_temp::<f64>(Id::unique("feder-last-turn"))).unwrap_or(0.0);
        if now - last < 0.25 {
            step = 0;
        } else {
            ctx.data_mut(|d| d.insert_temp(Id::unique("feder-last-turn"), now));
        }
    }
    // A click on the free room left or right of the pages.
    if let Some(pos) = ctx.input(|i| if i.pointer.primary_clicked() { i.pointer.interact_pos() } else { None })
        && area.contains(pos)
        && ctx.layer_id_at(pos).is_none_or(|layer| layer.order != egui::Order::Foreground)
    {
        let edge = area.width() * 0.14;
        if pos.x < area.left() + edge {
            step -= 1;
        } else if pos.x > area.right() - edge {
            step += 1;
        }
    }
    if leave {
        set_reading(app, ctx, false);
        return;
    }
    let id = if step > 0 { "view.next_page" } else { "view.previous_page" };
    for _ in 0..step.unsigned_abs().min(1) {
        app.execute(ctx, id);
    }
}

/// Turns reading mode on or off: two pages side by side, the title page alone when the PDF seems to have one, whole
/// pages as large as the window allows, and the side panel away.
pub(crate) fn set_reading(app: &mut PdfCraftApp, ctx: &egui::Context, on: bool) {
    let Some((index, id)) = app.active_ids() else { return };
    let cover = on && app.session.get(id).is_some_and(title_page);
    let Some(view) = app.views.get_mut(index) else { return };
    if on {
        app.feder.before_reading = Some((view.view.display != crate::canvas::PageDisplay::Single, view.view.cover, view.view.continuous));
        view.view.display = crate::canvas::PageDisplay::TwoUp;
        view.view.cover = cover;
        view.view.continuous = false;
        view.view.fit = crate::canvas::Fit::Page;
    } else if let Some((two, cover, continuous)) = app.feder.before_reading.take() {
        view.view.display = if two { crate::canvas::PageDisplay::TwoUp } else { crate::canvas::PageDisplay::Single };
        view.view.cover = cover;
        view.view.continuous = continuous;
        view.view.fit = crate::canvas::Fit::Page;
    }
    let page = view.current();
    view.view.go_to(page);
    app.feder.reading = on;
    app.feder.last_motion = ctx.input(|i| i.time);
    if app.mode == Mode::Read && !on {
        app.switch_mode(ctx, Mode::AllTools, false);
    }
}

/// Whether the first page looks like a title page: a document of more than two pages whose first page has its own
/// bookmark or little text.
fn title_page(doc: &pdfcraft_engine::Document) -> bool {
    let info = &doc.info;
    if info.pages.len() <= 2 {
        return false;
    }
    let first_marked = info.outline.first().is_some_and(|o| o.page == Some(0)) && info.outline.get(1).is_some_and(|o| o.page.is_some_and(|p| p > 0));
    let titled = info.outline.first().is_some_and(|o| {
        let t = o.title.to_lowercase();
        t.contains("titel") || t.contains("title") || t.contains("cover") || t.contains("deckblatt") || t.contains("umschlag")
    });
    first_marked || titled || info.pages.len() >= 8
}

/// Saves the active document on its own a moment after a change, when AutoSpeichern is on and the document has a
/// file to save into.
pub(crate) fn autosave(app: &mut PdfCraftApp, ctx: &egui::Context) {
    let now = ctx.input(|i| i.time);
    let Some((index, id)) = app.active_ids() else { return };
    let Some(doc) = app.session.get(id) else { return };
    let can = app.feder.autosave && doc.dirty && doc.path.is_some() && doc.read_only_reason.is_none();
    if !can || app.has_unsaved_typing(index) {
        app.feder.dirty_since = None;
        return;
    }
    let since = *app.feder.dirty_since.get_or_insert(now);
    let busy = ctx.input(|i| i.pointer.any_down()) || ctx.dragged_id().is_some();
    if now - since >= SAVE_AFTER && !busy {
        app.feder.dirty_since = None;
        app.feder.quiet_save = true;
        app.execute(ctx, "file.save");
        app.feder.saved_at = Some(now);
    } else {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(SAVE_AFTER / 2.0));
    }
}

/// The Feder theme: ochre on the neutral greys of the other Feder apps, light only.
pub(crate) fn theme() -> Option<std::sync::Arc<craft::theme::ThemeDef>> {
    static THEME: std::sync::OnceLock<Option<std::sync::Arc<craft::theme::ThemeDef>>> = std::sync::OnceLock::new();
    THEME
        .get_or_init(|| match craft::theme::format::parse(include_bytes!("../../../assets/feder-leser-theme.json")) {
            Ok(file) => Some(std::sync::Arc::new(file.theme)),
            Err(e) => {
                log::warn!("Feder-Farben nicht lesbar: {e:?}");
                None
            }
        })
        .clone()
}
