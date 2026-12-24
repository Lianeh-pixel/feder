//! A program's event loop without a window: input comes from the shared app, painted frames go to
//! it. Follows eframe's own native loop (`epi_integration.rs`): the raw input hook, then `logic`
//! and `ui` in one pass, or `logic` alone while the document isn't shown.

use std::os::fd::AsFd as _;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use egui::{Rect, ViewportCommand, ViewportEvent, ViewportId};

use crate::proto::{self, Commands, Frame, FromDocument, Input, Request, ToDocument};

/// How often a hidden document that asks for repaints ticks at most.
const HIDDEN_TICK: Duration = Duration::from_millis(100);
/// A frame that was never acknowledged doesn't stop the document for longer than this.
const ACK_TIMEOUT: Duration = Duration::from_millis(500);

enum Wake {
    Message(ToDocument),
    /// A repaint is wanted at this time.
    Repaint(Instant),
    /// The shared app is gone.
    Gone,
}

#[derive(Debug)]
struct PathFile(PathBuf);

impl egui::DroppedFile for PathFile {
    fn path(&self) -> &Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

/// The programs keep their settings in files of their own; `save` is only the moment to write them.
struct NoStorage;

impl eframe::Storage for NoStorage {
    fn get_string(&self, _key: &str) -> Option<String> {
        None
    }
    fn set_string(&mut self, _key: &str, _value: String) {}
    fn remove_string(&mut self, _key: &str) {}
    fn flush(&mut self) {}
}

/// The socket the shared app gave this program as its standard input, which programs started from
/// here must not inherit.
fn connect() -> std::io::Result<UnixStream> {
    let socket = UnixStream::from(std::io::stdin().as_fd().try_clone_to_owned()?);
    rustix::stdio::dup2_stdin(std::fs::File::open("/dev/null")?)?;
    Ok(socket)
}

fn error(e: impl std::error::Error + Send + Sync + 'static) -> eframe::Error {
    eframe::Error::AppCreation(Box::new(e))
}

pub(crate) fn run(options: &eframe::NativeOptions, app_creator: eframe::AppCreator<'_>) -> eframe::Result {
    let socket = connect().map_err(error)?;
    let reader = socket.try_clone().map_err(error)?;
    let (wake, wakes) = channel();
    let from_shell = wake.clone();
    std::thread::Builder::new()
        .name("feder input".into())
        .spawn(move || {
            let mut reader = std::io::BufReader::new(reader);
            while let Ok(m) = proto::read_to_document(&mut reader) {
                if from_shell.send(Wake::Message(m)).is_err() {
                    return;
                }
            }
            let _ = from_shell.send(Wake::Gone);
        })
        .map_err(error)?;

    // The first message has the size and scale, which the app's start-up may read.
    let first = loop {
        match wakes.recv() {
            Ok(Wake::Message(ToDocument::Input(i))) => break *i,
            Ok(Wake::Gone) | Err(_) => return Ok(()),
            Ok(_) => {}
        }
    };

    let ctx = egui::Context::default();
    // No window for further viewports: they are drawn inside this one, as in the browser.
    ctx.set_embed_viewports(true);
    let repaint: Sender<Wake> = wake;
    ctx.set_request_repaint_callback(move |info| {
        // `Duration::MAX` is "never".
        if let Some(at) = Instant::now().checked_add(info.delay) {
            let _ = repaint.send(Wake::Repaint(at));
        }
    });
    if options.system_font_fallback {
        log::debug!("system font fallback is not available inside Feder");
    }

    let mut document = Document {
        started: Instant::now(),
        ctx: ctx.clone(),
        frame: eframe::Frame::_new_kittest(),
        out: std::io::BufWriter::with_capacity(1 << 16, socket),
        state: Input::default(),
        carried: Vec::new(),
        textures: egui::TexturesDelta::default(),
        close: false,
    };
    document.merge(first);
    // What a program reads while it is created: the size and the scale.
    let raw = document.raw_input(Vec::new());
    ctx.input_mut(|i| i.raw = raw);
    let mut app = app_creator(&eframe::CreationContext::_new_kittest(ctx)).map_err(eframe::Error::AppCreation)?;
    crate::started();
    document.run(app.as_mut(), &wakes);
    app.save(&mut NoStorage);
    #[cfg(feature = "glow")]
    app.on_exit(None);
    #[cfg(not(feature = "glow"))]
    app.on_exit();
    Ok(())
}

struct Document {
    started: Instant,
    ctx: egui::Context,
    frame: eframe::Frame,
    out: std::io::BufWriter<UnixStream>,
    /// The latest input; its events are those no pass has seen yet.
    state: Input,
    /// Input hidden ticks couldn't give to egui, for the next real pass.
    carried: Vec<egui::Event>,
    /// Texture changes not sent yet.
    textures: egui::TexturesDelta,
    /// The next pass carries a close request.
    close: bool,
}

impl Document {
    fn run(&mut self, app: &mut dyn eframe::App, wakes: &Receiver<Wake>) {
        let mut due: Option<Instant> = Some(Instant::now());
        let mut unacknowledged: Option<Instant> = None;
        let mut last_save = Instant::now();
        let mut last_hidden = Instant::now().checked_sub(HIDDEN_TICK);
        loop {
            // The earliest moment the next pass may run, if one is wanted.
            let next = due.map(|at| {
                let mut at = at;
                if let Some(sent) = unacknowledged {
                    at = at.max(sent + ACK_TIMEOUT);
                }
                if !self.state.visible && !self.close
                    && let Some(last) = last_hidden
                {
                    at = at.max(last + HIDDEN_TICK);
                }
                at
            });
            let wake = match next {
                Some(at) => wakes.recv_timeout(at.saturating_duration_since(Instant::now())),
                None => wakes.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match wake {
                Ok(Wake::Message(ToDocument::Input(i))) => {
                    self.merge(*i);
                    due = Some(Instant::now());
                }
                Ok(Wake::Message(ToDocument::Presented)) => unacknowledged = None,
                Ok(Wake::Repaint(at)) => due = Some(due.map_or(at, |d| d.min(at))),
                // The shared app ended without closing this document (a crash): leave without the
                // app's clean exit, so its recovery copies stay for the next start.
                Ok(Wake::Gone) | Err(RecvTimeoutError::Disconnected) => std::process::exit(1),
                Err(RecvTimeoutError::Timeout) => {
                    due = None;
                    let result = if self.state.visible {
                        unacknowledged = Some(Instant::now());
                        self.paint(app)
                    } else {
                        last_hidden = Some(Instant::now());
                        self.tick(app)
                    };
                    match result {
                        Ok(true) => {
                            let _ = proto::write_from_document(&mut self.out, &FromDocument::Closed);
                            return;
                        }
                        Ok(false) => {}
                        Err(e) => {
                            log::error!("Feder: {e}");
                            std::process::exit(1);
                        }
                    }
                    if last_save.elapsed() >= app.auto_save_interval() {
                        last_save = Instant::now();
                        app.save(&mut NoStorage);
                    }
                    if self.close {
                        due = Some(Instant::now());
                    }
                }
            }
        }
    }

    fn merge(&mut self, mut new: Input) {
        let mut events = std::mem::take(&mut self.state.events);
        events.append(&mut new.events);
        let mut dropped = std::mem::take(&mut self.state.dropped);
        dropped.append(&mut new.dropped);
        self.close |= new.close;
        self.state = Input { events, dropped, ..new };
    }

    fn raw_input(&self, events: Vec<egui::Event>) -> egui::RawInput {
        let s = &self.state;
        let ppp = s.native_ppp * self.ctx.zoom_factor();
        let screen = Rect::from_min_size(egui::Pos2::ZERO, proto::size(s.size) / ppp);
        let info = egui::ViewportInfo {
            events: if self.close { vec![ViewportEvent::Close] } else { Vec::new() },
            native_pixels_per_point: Some(s.native_ppp),
            monitor_size: s.monitor.map(|m| proto::size(m) / ppp),
            inner_rect: Some(screen),
            outer_rect: Some(screen),
            minimized: Some(false),
            maximized: Some(s.maximized),
            fullscreen: Some(s.fullscreen),
            focused: Some(s.focused),
            occluded: Some(!s.visible),
            ..Default::default()
        };
        egui::RawInput {
            viewports: std::iter::once((ViewportId::ROOT, info)).collect(),
            screen_rect: Some(screen),
            max_texture_side: Some(s.max_texture_side),
            time: Some(self.started.elapsed().as_secs_f64()),
            events,
            hovered_files: s.hovered.iter().map(|p| egui::HoveredFile { path: Some(p.clone()), ..Default::default() }).collect(),
            focused: s.focused,
            system_theme: s.theme,
            keyboard_layout_is_latin: s.latin_layout,
            latin_layout_chars: s.latin_chars.clone(),
            ..Default::default()
        }
    }

    /// The next pass's input, through the app's own hook.
    fn take_input(&mut self, app: &mut dyn eframe::App) -> egui::RawInput {
        let mut events = std::mem::take(&mut self.carried);
        let scale = 1.0 / (self.state.native_ppp * self.ctx.zoom_factor());
        events.extend(std::mem::take(&mut self.state.events).into_iter().map(|mut e| {
            proto::map_event(&mut e, egui::Vec2::ZERO, scale);
            e
        }));
        let mut raw = self.raw_input(events);
        raw.dropped_files = std::mem::take(&mut self.state.dropped).into_iter().map(|p| Arc::new(PathFile(p)) as egui::DroppedFileHandle).collect();
        app.raw_input_hook(&self.ctx, &mut raw);
        raw
    }

    /// A full pass, sent as a frame. `true` once the document is closed.
    fn paint(&mut self, app: &mut dyn eframe::App) -> std::io::Result<bool> {
        let raw = self.take_input(app);
        let size = self.state.size;
        let closing = std::mem::take(&mut self.close);
        let (ctx, frame) = (self.ctx.clone(), &mut self.frame);
        let mut out = ctx.run_ui(raw, |ui| {
            app.logic(ui.ctx(), frame);
            app.ui(ui, frame);
        });
        let viewport = out.viewport_output.get_mut(&ViewportId::ROOT).map(|v| std::mem::take(&mut v.commands)).unwrap_or_default();
        let (commands, closed) = self.commands(viewport, std::mem::take(&mut out.platform_output.commands), closing)?;
        self.textures.append(out.textures_delta);
        let mut textures = std::mem::take(&mut self.textures);
        let frame = Frame {
            size,
            ppp: out.pixels_per_point,
            meshes: proto::meshes(self.ctx.tessellate(out.shapes, out.pixels_per_point)),
            textures: std::mem::take(&mut textures.set).into_iter().filter_map(|(id, d)| managed(id).map(|id| (id, d))).flat_map(|(id, d)| d.into_iter().map(move |d| (id, d))).collect(),
            free: std::mem::take(&mut textures.free).into_iter().filter_map(managed).collect(),
            cursor: out.platform_output.cursor_icon,
            ime: out.platform_output.ime,
            commands,
        };
        proto::write_from_document(&mut self.out, &FromDocument::Frame(Box::new(frame)))?;
        Ok(closed)
    }

    /// `logic` alone, for a document that isn't shown.
    fn tick(&mut self, app: &mut dyn eframe::App) -> std::io::Result<bool> {
        let raw = self.take_input(app);
        let closing = std::mem::take(&mut self.close);
        let (ctx, frame) = (self.ctx.clone(), &mut self.frame);
        let mut out = ctx.run_logic(&raw, |ctx| app.logic(ctx, frame));
        // No pass consumed it.
        self.carried = raw.events;
        let viewport = out.viewport_commands.remove(&ViewportId::ROOT).unwrap_or_default();
        let (commands, closed) = self.commands(viewport, out.platform_output.commands, closing)?;
        if !commands.viewport.is_empty() || !commands.output.is_empty() {
            proto::write_from_document(&mut self.out, &FromDocument::Commands(commands))?;
        }
        Ok(closed)
    }

    /// Sorts out what a pass asked for: the shared app's part of it, and whether the document is
    /// closed now (`closing`: the pass had a close request the app didn't cancel).
    fn commands(&mut self, viewport: Vec<ViewportCommand>, output: Vec<egui::OutputCommand>, closing: bool) -> std::io::Result<(Commands, bool)> {
        let mut commands = Commands { output, ..Default::default() };
        let mut cancelled = false;
        for c in viewport {
            match c {
                ViewportCommand::CancelClose => cancelled = true,
                // The app closes itself: as in eframe, a request it can still refuse.
                ViewportCommand::Close => self.close = true,
                ViewportCommand::Title(_)
                | ViewportCommand::StartDrag
                | ViewportCommand::BeginResize(_)
                | ViewportCommand::Minimized(_)
                | ViewportCommand::Maximized(_)
                | ViewportCommand::Fullscreen(_)
                | ViewportCommand::CursorVisible(_)
                | ViewportCommand::RequestCut
                | ViewportCommand::RequestCopy
                | ViewportCommand::RequestPaste => commands.viewport.push(c),
                // The window's size, place, icon and frame are the shared app's.
                _ => {}
            }
        }
        for r in crate::take_requests() {
            match r {
                Request::Close => self.close = true,
                r => proto::write_from_document(&mut self.out, &FromDocument::Request(r))?,
            }
        }
        let closed = closing && !cancelled;
        Ok((commands, closed))
    }
}

fn managed(id: egui::TextureId) -> Option<u64> {
    match id {
        egui::TextureId::Managed(id) => Some(id),
        egui::TextureId::User(_) => None,
    }
}
