//! The window: which file is shown, where the input goes, and what the files ask for.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use eframe::egui_wgpu::RenderState;
use egui::{Color32, Event, Pos2, Rect, Ui, ViewportCommand, pos2, vec2};
use feder_embed::proto::{Input, Request, map_event, map_rect};

use crate::bar::{self, Action};
use crate::doc::{Doc, Start, State, Wishes};
use crate::instance::Launch;
use crate::kind::Kind;
use crate::recent::{self, Recent};
use crate::start::{self, StartPage};
use crate::style;

/// The strip along the window's edge that resizes it.
const EDGE: f32 = 5.0;
const NOTICE: Duration = Duration::from_secs(7);

/// Who gets the pointer until its button is released.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Held {
    Nobody,
    Document,
    Window,
}

pub struct App {
    docs: Vec<Doc>,
    active: Option<u64>,
    next_id: u64,
    bar_open: bool,
    recent: Recent,
    start: StartPage,
    launches: Option<Receiver<Launch>>,
    /// Files chosen in a dialog.
    picked: (Sender<Vec<PathBuf>>, Receiver<Vec<PathBuf>>),
    picking: bool,
    /// The window closes once every file has.
    closing: bool,
    notice: Option<(String, Instant)>,
    title: String,

    /// Where the document was last drawn, in points.
    doc_rect: Rect,
    held: Held,
    pointer_in_doc: bool,
    /// The input for the shown document since its last picture, in points of this window.
    events: Vec<Event>,
    hovered: Vec<PathBuf>,
    dropped: Vec<PathBuf>,
    /// The document that has the keyboard.
    keyboard: Option<u64>,
    size: [f32; 2],
    maximized_once: bool,
}

fn bar_file() -> Option<PathBuf> {
    recent::config_dir().map(|d| d.join("leiste.json"))
}

impl App {
    pub fn new(ctx: &egui::Context, launch: Launch, launches: Option<Receiver<Launch>>) -> App {
        let bar_open = bar_file().and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(true);
        let mut app = App {
            docs: Vec::new(),
            active: None,
            next_id: 1,
            bar_open,
            recent: Recent::load(recent::config_dir().map(|d| d.join("zuletzt.json"))),
            start: StartPage::default(),
            launches,
            picked: channel(),
            picking: false,
            closing: false,
            notice: None,
            title: String::new(),
            doc_rect: Rect::NOTHING,
            held: Held::Nobody,
            pointer_in_doc: false,
            events: Vec::new(),
            hovered: Vec::new(),
            dropped: Vec::new(),
            keyboard: None,
            size: [0.0; 2],
            maximized_once: false,
        };
        app.launch(launch, ctx);
        app
    }

    fn launch(&mut self, launch: Launch, ctx: &egui::Context) {
        for f in &launch.files {
            self.open(f, ctx);
        }
        if let Some(kind) = launch.new.as_deref().and_then(Kind::from_id).filter(|k| *k != Kind::Leser) {
            self.begin(kind, Start::Blank, ctx);
        }
    }

    fn say(&mut self, text: String) {
        self.notice = Some((text, Instant::now()));
    }

    /// Shows `path`: its entry if it is open already, else a new one.
    fn open(&mut self, path: &Path, ctx: &egui::Context) {
        if let Some(d) = self.docs.iter().find(|d| d.path.as_deref().is_some_and(|p| same_file(p, path))) {
            self.active = Some(d.id);
            return;
        }
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if !path.is_file() {
            self.recent.remove(path);
            self.say(format!("„{name}“ wurde nicht gefunden. Vielleicht wurde die Datei verschoben oder gelöscht."));
            return;
        }
        let Some(kind) = Kind::of(path) else {
            self.say(format!("„{name}“ kann Office nicht öffnen."));
            return;
        };
        self.begin(kind, Start::File(path.to_path_buf()), ctx);
    }

    fn begin(&mut self, kind: Kind, start: Start, ctx: &egui::Context) {
        let id = self.next_id;
        self.next_id += 1;
        match Doc::start(id, kind, &start, ctx) {
            Ok(d) => {
                self.docs.push(d);
                self.active = Some(id);
                self.closing = false;
            }
            Err(e) => {
                log::error!("{}: {e}", kind.path().display());
                self.say(format!("{} konnte nicht gestartet werden: {e}", kind.name()));
            }
        }
    }

    fn pick(&mut self, kind: Kind, ctx: &egui::Context) {
        if self.picking {
            return;
        }
        self.picking = true;
        let (tx, ctx) = (self.picked.0.clone(), ctx.clone());
        let spawned = std::thread::Builder::new().name("Datei öffnen".into()).spawn(move || {
            let title = match kind {
                Kind::Text => "Dokument öffnen",
                Kind::Tabelle => "Tabelle öffnen",
                Kind::Folie => "Präsentation öffnen",
                Kind::Leser => "PDF öffnen",
            };
            let all: Vec<&str> = Kind::ALL.iter().flat_map(|k| k.extensions()).copied().collect();
            let files = rfd::FileDialog::new().set_title(title).add_filter(kind.name(), kind.extensions()).add_filter("Alle Dateien für Office", &all).pick_files();
            let _ = tx.send(files.unwrap_or_default());
            ctx.request_repaint();
        });
        if spawned.is_err() {
            self.picking = false;
        }
    }

    fn act(&mut self, action: Action, ctx: &egui::Context) {
        match action {
            Action::Home => self.active = None,
            Action::Fold(fold) => {
                self.bar_open = !fold;
                if let Some(f) = bar_file() {
                    recent::write(&f, &self.bar_open);
                }
            }
            Action::Show(id) => {
                self.active = Some(id);
                self.closing = false;
            }
            Action::Close(id) => {
                self.active = Some(id);
                self.closing = false;
                if let Some(d) = self.docs.iter_mut().find(|d| d.id == id) {
                    d.close();
                }
            }
            Action::New(kind) => self.begin(kind, Start::Blank, ctx),
            Action::Open(kind) => self.pick(kind, ctx),
        }
    }

    /// The window's Close: every file closes, each asking about its unsaved changes.
    fn close_all(&mut self, ctx: &egui::Context) {
        if self.docs.is_empty() {
            self.closing = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        self.closing = true;
        for d in &mut self.docs {
            d.close();
        }
        ctx.request_repaint();
    }

    fn grant(&mut self, id: u64, wishes: Wishes, ctx: &egui::Context) {
        let Some((kind, used)) = self.docs.iter().find(|d| d.id == id).map(|d| (d.kind, d.used)) else { return };
        let shown = self.active == Some(id);
        for c in wishes.viewport {
            match c {
                // The left edge of the document isn't the window's; `edges` resizes it.
                ViewportCommand::BeginResize(_) | ViewportCommand::Title(_) => {}
                // The programs maximize their window as they start.
                ViewportCommand::Maximized(_) if !used => {}
                c if shown => ctx.send_viewport_cmd(c),
                _ => {}
            }
        }
        ctx.output_mut(|o| o.commands.extend(wishes.output));
        for r in wishes.requests {
            match r {
                Request::Open(path) => {
                    if let Ok(path) = std::path::absolute(&path) {
                        self.open(&path, ctx);
                    }
                }
                Request::New(None) => self.begin(kind, Start::Blank, ctx),
                Request::New(Some(t)) if t == "blank" => self.begin(kind, Start::Blank, ctx),
                Request::New(Some(t)) => self.begin(kind, Start::Template(t), ctx),
                Request::Recover => {
                    // Several files opening at once find the same copy.
                    if !self.docs.iter().any(|d| d.kind == kind && d.recovers && !d.has_picture) {
                        let before = self.active;
                        self.begin(kind, Start::Recover, ctx);
                        self.active = before.or(self.active);
                    }
                }
                Request::CloseWindow => self.close_all(ctx),
                Request::Close | Request::Document { .. } => {}
            }
        }
    }

    /// Takes away closed files; the neighbour of the shown one comes forward.
    fn tidy(&mut self, gpu: &RenderState) {
        while let Some(i) = self.docs.iter().position(|d| d.state == State::Closed) {
            let mut gone = self.docs.remove(i);
            gone.release(gpu);
            if self.active == Some(gone.id) {
                // The next file in the bar's order: of the same program first.
                let next = self.docs.iter().skip(i).chain(self.docs.iter().take(i).rev());
                self.active = next.clone().find(|d| d.kind == gone.kind).or_else(|| next.clone().next()).map(|d| d.id);
            }
        }
        // Closing everything: the first file still there has a question.
        if self.closing && self.active.is_none_or(|a| !self.docs.iter().any(|d| d.id == a && d.unsaved))
            && let Some(d) = self.docs.iter().find(|d| d.unsaved)
        {
            self.active = Some(d.id);
        }
        for d in &mut self.docs {
            if d.path != d.noted {
                if let Some(p) = &d.path {
                    self.recent.add(p);
                }
                d.noted = d.path.clone();
            }
        }
    }

    fn switch(&mut self, back: bool) {
        // In the order of the bar.
        let order: Vec<u64> = Kind::ALL.iter().flat_map(|k| self.docs.iter().filter(move |d| d.kind == *k)).map(|d| d.id).collect();
        if order.is_empty() {
            return;
        }
        let n = order.len();
        let at = self.active.and_then(|a| order.iter().position(|id| *id == a));
        let next = match at {
            Some(i) => (i + if back { n - 1 } else { 1 }) % n,
            None => 0,
        };
        self.active = Some(order[next]);
    }

    /// Sorts this frame's events: the shown document's leave egui's hands here.
    fn route(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let window = raw.screen_rect.unwrap_or_else(|| ctx.content_rect());
        let resizable = raw.viewports.get(&raw.viewport_id).is_none_or(|v| v.maximized != Some(true) && v.fullscreen != Some(true));
        let doc = self.doc_rect;
        let shown = self.active.is_some_and(|a| self.docs.iter().any(|d| d.id == a && d.state == State::Running));
        let inside = |p: Pos2| shown && doc.contains(p) && !(resizable && !window.shrink(EDGE).contains(p));
        let mut keep = Vec::with_capacity(raw.events.len());
        for e in raw.events.drain(..) {
            match &e {
                Event::PointerMoved(p) => {
                    let here = match self.held {
                        Held::Document => true,
                        Held::Window => false,
                        Held::Nobody => inside(*p),
                    };
                    if here {
                        self.events.push(e.clone());
                    } else if self.pointer_in_doc {
                        self.events.push(Event::PointerGone);
                    }
                    self.pointer_in_doc = here;
                    keep.push(e);
                }
                Event::PointerButton { pos, button, pressed, .. } => {
                    // Moving the window takes the pointer away, and with it the button's release:
                    // a new press always counts.
                    if *pressed && (self.held == Held::Nobody || *button == egui::PointerButton::Primary) {
                        self.held = if inside(*pos) { Held::Document } else { Held::Window };
                    }
                    if self.held == Held::Document {
                        self.events.push(e.clone());
                    } else {
                        keep.push(e.clone());
                    }
                    if !*pressed {
                        self.held = Held::Nobody;
                    }
                }
                Event::PointerGone => {
                    if self.pointer_in_doc {
                        self.events.push(Event::PointerGone);
                    }
                    self.pointer_in_doc = false;
                    keep.push(e);
                }
                Event::Touch { pos, .. } | Event::MiddleClickPaste { pos, .. } => {
                    if inside(*pos) || self.held == Held::Document { self.events.push(e) } else { keep.push(e) }
                }
                Event::MouseWheel { .. } | Event::Zoom(_) | Event::Rotate(_) | Event::MouseMoved(_) => {
                    if self.pointer_in_doc { self.events.push(e) } else { keep.push(e) }
                }
                Event::Key { key: egui::Key::Tab, pressed, modifiers, .. } if modifiers.ctrl && !modifiers.alt && !self.docs.is_empty() => {
                    if *pressed {
                        self.switch(modifiers.shift);
                    }
                }
                Event::ModifiersChanged(_) => {
                    if shown {
                        self.events.push(e.clone());
                    }
                    keep.push(e);
                }
                // Told through `keyboard`, as the document may change while the window has it.
                Event::WindowFocused(_) => keep.push(e),
                _ if shown => {
                    if matches!(e, Event::Text(_)) {
                        // Writing on: closing the window was given up.
                        self.closing = false;
                    }
                    self.events.push(e);
                }
                _ => keep.push(e),
            }
        }
        raw.events = keep;
        self.hovered = raw.hovered_files.iter().filter_map(|f| f.path.clone()).collect();
        for f in std::mem::take(&mut raw.dropped_files) {
            self.dropped.push(f.path().to_path_buf());
        }
    }

    /// Gives every document its input.
    fn send(&mut self, ctx: &egui::Context, gpu: &RenderState, rect: Rect) -> Wishes {
        let ppp = ctx.pixels_per_point();
        let limits = gpu.device.limits().max_texture_dimension_2d;
        let mut base = ctx.input(|i| {
            let v = i.viewport();
            Input {
                size: (rect.size() * ppp).round().into(),
                monitor: v.monitor_size.map(|m| (m * ppp).into()),
                native_ppp: v.native_pixels_per_point.unwrap_or(ppp),
                max_texture_side: limits as usize,
                focused: i.focused,
                maximized: v.maximized.unwrap_or(false),
                fullscreen: v.fullscreen.unwrap_or(false),
                theme: Some(egui::Theme::Light),
                latin_layout: i.raw.keyboard_layout_is_latin,
                latin_chars: i.raw.latin_layout_chars.clone(),
                ..Default::default()
            }
        });
        base.size = base.size.map(|s| s.max(1.0));
        let resized = self.size != base.size;
        self.size = base.size;
        let window_shown = ctx.input(|i| i.viewport().visible()).unwrap_or(true);
        let events = std::mem::take(&mut self.events);
        let keyboard = self.active.filter(|_| base.focused);
        let mut wishes = Wishes::default();
        for d in &mut self.docs {
            let shown = self.active == Some(d.id);
            let mut input = Input { visible: shown && window_shown, focused: shown && base.focused, close: std::mem::take(&mut d.wants_close), ..base.clone() };
            let (had, has) = (self.keyboard == Some(d.id), keyboard == Some(d.id));
            if had != has {
                if !has {
                    input.events.push(Event::PointerGone);
                }
                input.events.push(Event::WindowFocused(has));
            }
            if shown {
                input.hovered = self.hovered.clone();
                input.dropped = std::mem::take(&mut self.dropped);
                for mut e in events.iter().cloned() {
                    d.used |= matches!(e, Event::PointerButton { pressed: true, .. } | Event::Key { pressed: true, .. });
                    map_event(&mut e, -rect.min.to_vec2(), ppp);
                    input.events.push(e);
                }
            }
            d.send(input);
            if shown && resized {
                d.wait_for_size(base.size, gpu, &mut wishes);
            }
        }
        self.keyboard = keyboard;
        wishes
    }

    fn show_document(&mut self, ui: &mut Ui, gpu: &RenderState, rect: Rect, id: u64) {
        let ctx = ui.ctx().clone();
        let ppp = ctx.pixels_per_point();
        let wishes = self.send(&ctx, gpu, rect);
        self.grant(id, wishes, &ctx);
        let Some(d) = self.docs.iter_mut().find(|d| d.id == id) else { return };
        if d.state == State::Crashed {
            if let Some(again) = crashed(ui, rect, d) {
                d.state = State::Closed;
                let (kind, path) = (d.kind, d.path.clone());
                if again {
                    // Without a file there is only the copy kept for a crash, if it got that far.
                    self.begin(kind, path.map_or(Start::Recover, Start::File), &ctx);
                }
                ctx.request_repaint();
            }
            if start::window_buttons(ui, rect) {
                self.close_all(&ctx);
            }
            return;
        }
        if !d.has_picture {
            waiting(ui, rect, d);
            if start::window_buttons(ui, rect) {
                self.close_all(&ctx);
            }
            return;
        }
        d.paint(&ui.painter().with_clip_rect(rect), rect, ppp);
        if self.pointer_in_doc && self.held != Held::Window {
            // Its left edge would offer to resize a window of its own.
            let at_bar = ctx.pointer_hover_pos().is_some_and(|p| p.x < rect.left() + EDGE + 2.0 && rect.left() > 0.0);
            let resizes = matches!(d.cursor, egui::CursorIcon::ResizeWest | egui::CursorIcon::ResizeNorthWest | egui::CursorIcon::ResizeSouthWest);
            ctx.set_cursor_icon(if at_bar && resizes { egui::CursorIcon::Default } else { d.cursor });
        }
        if let Some(ime) = &d.ime {
            let scale = d.ppp() / ppp;
            let mut ime = ime.clone();
            ime.rect = map_rect(ime.rect, scale, rect.min.to_vec2());
            ime.cursor_rect = map_rect(ime.cursor_rect, scale, rect.min.to_vec2());
            ctx.output_mut(|o| o.ime = Some(ime));
        }
    }

    fn show_notice(&mut self, ui: &mut Ui, rect: Rect) {
        let Some((text, since)) = &self.notice else { return };
        let Some(left) = NOTICE.checked_sub(since.elapsed()) else {
            self.notice = None;
            return;
        };
        ui.ctx().request_repaint_after(left);
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect).layer_id(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("hinweis"))));
        ui.set_clip_rect(rect);
        let galley = ui.painter().layout(text.clone(), style::regular(14.0), Color32::WHITE, (rect.width() - 80.0).min(560.0));
        let r = Rect::from_center_size(pos2(rect.center().x, rect.bottom() - 40.0 - galley.size().y / 2.0), galley.size() + vec2(36.0, 24.0));
        ui.painter().rect_filled(r, 12.0, Color32::from_rgb(0x32, 0x42, 0x45));
        ui.painter().galley(r.min + vec2(18.0, 12.0), galley, Color32::WHITE);
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// Until the program has drawn: its band and its icon.
fn waiting(ui: &Ui, rect: Rect, d: &Doc) {
    ui.painter().rect_filled(rect, 0.0, Color32::from_rgb(0xe9, 0xee, 0xee));
    ui.painter().rect_filled(rect.with_max_y(rect.top() + 46.0), 0.0, d.kind.band());
    style::Icon::of(d.kind).paint(ui, rect.center(), 72.0, Color32::WHITE);
}

/// The program ended by itself: `Some(true)` to open the file again, `Some(false)` to let it go.
fn crashed(ui: &mut Ui, rect: Rect, d: &Doc) -> Option<bool> {
    ui.painter().rect_filled(rect, 0.0, style::DARK);
    let mut answer = None;
    let c = rect.center();
    style::Icon::of(d.kind).paint(ui, c - vec2(0.0, 110.0), 64.0, Color32::WHITE);
    let center = |ui: &Ui, y: f32, text: &str, font, color| {
        let g = style::line(ui, text, font, color, rect.width() - 60.0);
        ui.painter().galley(pos2(c.x - g.size().x / 2.0, y), g, color);
    };
    center(ui, c.y - 50.0, &format!("„{}“ wurde unerwartet beendet", d.name), style::semibold(20.0), Color32::WHITE);
    center(ui, c.y - 18.0, "Deine anderen Dateien sind davon nicht betroffen.", style::regular(14.5), style::MUTED);
    for (i, (label, again)) in [("Wieder öffnen", true), ("Schließen", false)].into_iter().enumerate() {
        let r = Rect::from_center_size(pos2(c.x + if i == 0 { -84.0 } else { 84.0 }, c.y + 42.0), vec2(156.0, 42.0));
        if start::button(ui, r, None, label, style::selected(), Color32::WHITE).clicked() {
            answer = Some(again);
        }
    }
    answer
}

/// Resizes the window from its edges and corners; it has no frame of its own.
fn edges(ui: &Ui, window: Rect) {
    let ctx = ui.ctx();
    if ctx.input(|i| i.viewport().maximized == Some(true) || i.viewport().fullscreen == Some(true)) {
        return;
    }
    let Some(p) = ctx.pointer_hover_pos() else { return };
    use egui::CursorIcon as C;
    use egui::viewport::ResizeDirection as D;
    let (l, r, t, b) = (p.x <= window.left() + EDGE, p.x >= window.right() - EDGE, p.y <= window.top() + EDGE, p.y >= window.bottom() - EDGE);
    let (direction, cursor) = match (l, r, t, b) {
        (true, _, true, _) => (D::NorthWest, C::ResizeNorthWest),
        (_, true, true, _) => (D::NorthEast, C::ResizeNorthEast),
        (true, _, _, true) => (D::SouthWest, C::ResizeSouthWest),
        (_, true, _, true) => (D::SouthEast, C::ResizeSouthEast),
        (true, ..) => (D::West, C::ResizeWest),
        (_, true, ..) => (D::East, C::ResizeEast),
        (_, _, true, _) => (D::North, C::ResizeNorth),
        (_, _, _, true) => (D::South, C::ResizeSouth),
        _ => return,
    };
    ctx.set_cursor_icon(cursor);
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.route(ctx, raw);
    }

    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let Some(gpu) = frame.wgpu_render_state().cloned() else { return };
        // Some window managers overlook the wish made before the window was shown.
        if !std::mem::replace(&mut self.maximized_once, true) {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
        }
        while let Some(launch) = self.launches.as_ref().and_then(|l| l.try_recv().ok()) {
            self.launch(launch, ctx);
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
        while let Ok(files) = self.picked.1.try_recv() {
            self.picking = false;
            for f in files {
                self.open(&f, ctx);
            }
        }
        // Dropped documents open; anything else (a picture) is for the document it was dropped on.
        for f in std::mem::take(&mut self.dropped) {
            if Kind::of(&f).is_some() || self.active.is_none() { self.open(&f, ctx) } else { self.dropped.push(f) }
        }
        let ids: Vec<u64> = self.docs.iter().map(|d| d.id).collect();
        for id in ids {
            if let Some(wishes) = self.docs.iter_mut().find(|d| d.id == id).map(|d| d.receive(&gpu)) {
                self.grant(id, wishes, ctx);
            }
        }
        self.tidy(&gpu);
        if ctx.input(|i| i.viewport().close_requested()) {
            if !self.docs.is_empty() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.close_all(ctx);
            }
        } else if self.closing && self.docs.is_empty() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        // A window nobody sees gets no `ui`: tell the documents, and pass on a close.
        if ctx.input(|i| i.viewport().visible()) == Some(false) {
            let wishes = self.send(ctx, &gpu, self.doc_rect);
            if let Some(id) = self.active {
                self.grant(id, wishes, ctx);
            }
        }
        let title = match self.active.and_then(|a| self.docs.iter().find(|d| d.id == a)) {
            Some(d) => format!("{} – Office", d.name),
            None => "Office".to_string(),
        };
        if title != self.title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.replace('\0', "")));
            self.title = title;
        }
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let Some(gpu) = frame.wgpu_render_state().cloned() else { return };
        let window = ui.max_rect();
        let ppp = ui.ctx().pixels_per_point();
        let fullscreen = ui.input(|i| i.viewport().fullscreen == Some(true)) && self.active.is_some();
        let width = if fullscreen { 0.0 } else if self.bar_open { bar::OPEN } else { bar::FOLDED };
        // On a whole pixel, so the document's own stay sharp.
        let split = window.left() + (width * ppp).round() / ppp;
        let content = window.with_min_x(split);
        self.doc_rect = content;
        let mut action = None;
        if !fullscreen {
            action = bar::show(ui, window.with_max_x(split), self.bar_open, &self.docs, self.active);
        }
        match self.active {
            Some(id) => self.show_document(ui, &gpu, content, id),
            None => {
                // Nobody is shown, so nobody has a wish.
                self.send(ui.ctx(), &gpu, content);
                let done = ui
                    .scope_builder(egui::UiBuilder::new().max_rect(content).id_salt("startseite"), |ui| self.start.show(ui, content, &self.recent))
                    .inner;
                let ctx = ui.ctx().clone();
                match done {
                    Some(start::Wish::New(kind)) => self.begin(kind, Start::Blank, &ctx),
                    Some(start::Wish::Template(kind, t)) => self.begin(kind, Start::Template(t.to_string()), &ctx),
                    Some(start::Wish::Pick(kind)) => self.pick(kind, &ctx),
                    Some(start::Wish::Open(path)) => self.open(&path, &ctx),
                    Some(start::Wish::Forget(path)) => self.recent.remove(&path),
                    Some(start::Wish::CloseWindow) => self.close_all(&ctx),
                    None => {}
                }
            }
        }
        if let Some(a) = action {
            let ctx = ui.ctx().clone();
            self.act(a, &ctx);
            ctx.request_repaint();
        }
        self.show_notice(ui, content);
        edges(ui, window);
    }

    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        style::DARK.to_normalized_gamma_f32()
    }
}

/// The start page's name for a file's folder: „Dokumente“, not the whole path.
pub fn folder(path: &Path) -> String {
    path.parent().map(stem_or_root).unwrap_or_default()
}

fn stem_or_root(dir: &Path) -> String {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if home.as_deref() == Some(dir) {
        return "Persönlicher Ordner".into();
    }
    dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "/".into())
}
