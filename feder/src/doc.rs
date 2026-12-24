//! One open file: its program's process, the socket to it and the last picture it sent.

use std::collections::HashSet;
use std::io::BufReader;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};

use egui::epaint::Mesh;
use egui::{Context, Rect, TextureId, Vec2, ViewportCommand};
use feder_embed::proto::{self, Frame, FromDocument, Input, Request, ToDocument};

use crate::kind::Kind;

/// Texture ids of document `n` start here, clear of this app's own and every other document's.
const TEXTURES_PER_DOCUMENT: u32 = 40;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Start {
    File(PathBuf),
    Blank,
    Template(String),
    /// A copy left behind by a crash, if there still is one.
    Recover,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Running,
    /// Closed as asked; the entry can go.
    Closed,
    /// The program ended by itself.
    Crashed,
}

pub struct Doc {
    pub id: u64,
    pub kind: Kind,
    pub name: String,
    pub path: Option<PathBuf>,
    pub unsaved: bool,
    pub state: State,
    /// Input was given to it, so what it asks of the window is the person's wish.
    pub used: bool,
    pub cursor: egui::CursorIcon,
    pub ime: Option<egui::output::IMEOutput>,
    pub has_picture: bool,
    /// Started to bring back a lost document; ending at once only means there was none.
    pub recovers: bool,
    /// Its next input carries the wish to close.
    pub wants_close: bool,
    /// The path last put in „Zuletzt geöffnet“.
    pub noted: Option<PathBuf>,
    process: Option<Child>,
    to: Sender<ToDocument>,
    from: Receiver<FromDocument>,
    sent: Option<Input>,
    frame: Frame,
    /// Textures of the frame shown now that it was the last to use.
    outdated: Vec<u64>,
    textures: HashSet<u64>,
    shapes: Vec<(Rect, Arc<Mesh>)>,
    /// The place and scale `shapes` were made for.
    shapes_for: Option<(Vec2, f32)>,
}

/// What a document wants of the window, in order.
#[derive(Default)]
pub struct Wishes {
    pub viewport: Vec<ViewportCommand>,
    pub output: Vec<egui::OutputCommand>,
    pub requests: Vec<Request>,
}

impl Doc {
    pub fn start(id: u64, kind: Kind, start: &Start, ctx: &Context) -> std::io::Result<Doc> {
        let (ours, theirs) = UnixStream::pair()?;
        let mut command = Command::new(kind.path());
        command.env(feder_embed::ENV_EMBED, std::process::id().to_string()).stdin(Stdio::from(OwnedFd::from(theirs)));
        if kind == Kind::Leser {
            // Not to a Feder Leser already running on its own.
            command.arg("--new-window");
        }
        match start {
            Start::File(p) => command.arg(p),
            Start::Blank => command.env(feder_embed::ENV_START, "leer"),
            Start::Template(t) => command.env(feder_embed::ENV_START, format!("vorlage:{t}")),
            Start::Recover => command.env(feder_embed::ENV_START, "wiederherstellen"),
        };
        let process = command.spawn()?;
        // The command holds the document's end of the socket until it is dropped; without it the
        // end of the process ends the stream.
        drop(command);
        let mut writer = ours.try_clone()?;
        let (to, outbox) = channel::<ToDocument>();
        std::thread::Builder::new().name(format!("an Dokument {id}")).spawn(move || {
            while let Ok(m) = outbox.recv() {
                if proto::write_to_document(&mut writer, &m).is_err() {
                    return;
                }
            }
        })?;
        let (inbox, from) = channel();
        let wake = ctx.clone();
        std::thread::Builder::new().name(format!("von Dokument {id}")).spawn(move || {
            let mut reader = BufReader::with_capacity(1 << 16, ours);
            loop {
                match proto::read_from_document(&mut reader) {
                    Ok(m) => {
                        if inbox.send(m).is_err() {
                            return;
                        }
                        wake.request_repaint();
                    }
                    Err(e) => {
                        if e.kind() != std::io::ErrorKind::UnexpectedEof {
                            log::warn!("Dokument {id}: {e}");
                        }
                        drop(inbox);
                        wake.request_repaint();
                        return;
                    }
                }
            }
        })?;
        let path = match start {
            Start::File(p) => Some(p.clone()),
            _ => None,
        };
        Ok(Doc {
            id,
            kind,
            name: path.as_deref().map_or_else(|| kind.new_label().to_string(), stem),
            path,
            unsaved: false,
            state: State::Running,
            used: false,
            cursor: egui::CursorIcon::Default,
            ime: None,
            has_picture: false,
            recovers: *start == Start::Recover,
            wants_close: false,
            noted: None,
            process: Some(process),
            to,
            from,
            sent: None,
            frame: Frame::default(),
            outdated: Vec::new(),
            textures: HashSet::new(),
            shapes: Vec::new(),
            shapes_for: None,
        })
    }

    /// Sends the input unless nothing in it is new.
    pub fn send(&mut self, input: Input) {
        let news = !input.events.is_empty()
            || input.close
            || !input.dropped.is_empty()
            || self.sent.as_ref().is_none_or(|s| {
                (s.size, s.native_ppp, s.focused, s.visible, s.maximized, s.fullscreen, s.theme, &s.hovered, s.monitor)
                    != (input.size, input.native_ppp, input.focused, input.visible, input.maximized, input.fullscreen, input.theme, &input.hovered, input.monitor)
            });
        if news {
            self.sent = Some(Input { events: Vec::new(), dropped: Vec::new(), close: false, ..input.clone() });
            let _ = self.to.send(ToDocument::Input(Box::new(input)));
        }
    }

    pub fn close(&mut self) {
        if self.state == State::Crashed {
            self.state = State::Closed;
        }
        self.wants_close = true;
    }

    /// Takes everything the document sent. `gpu` gets the textures.
    pub fn receive(&mut self, gpu: &eframe::egui_wgpu::RenderState) -> Wishes {
        let mut wishes = Wishes::default();
        while self.state == State::Running {
            match self.from.try_recv() {
                Ok(m) => self.take(m, gpu, &mut wishes),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) if self.recovers && !self.has_picture => self.state = State::Closed,
                Err(TryRecvError::Disconnected) => self.state = State::Crashed,
            }
        }
        wishes
    }

    /// Waits a moment for a picture of `size`, so a resized window never shows the old one.
    pub fn wait_for_size(&mut self, size: [f32; 2], gpu: &eframe::egui_wgpu::RenderState, wishes: &mut Wishes) {
        let until = Instant::now() + Duration::from_millis(60);
        while self.state == State::Running && self.has_picture && self.frame.size != size {
            let Some(left) = until.checked_duration_since(Instant::now()) else { return };
            match self.from.recv_timeout(left) {
                Ok(m) => self.take(m, gpu, wishes),
                Err(_) => return,
            }
        }
    }

    fn take(&mut self, m: FromDocument, gpu: &eframe::egui_wgpu::RenderState, wishes: &mut Wishes) {
        let commands = match m {
            FromDocument::Frame(mut frame) => {
                let mut renderer = gpu.renderer.write();
                for id in self.outdated.drain(..) {
                    self.textures.remove(&id);
                    renderer.free_texture(&texture(self.id, id));
                }
                for (id, delta) in frame.textures.drain(..) {
                    self.textures.insert(id);
                    renderer.update_texture(&gpu.device, &gpu.queue, texture(self.id, id), &delta);
                }
                drop(renderer);
                self.outdated = std::mem::take(&mut frame.free);
                self.cursor = frame.cursor;
                self.ime = frame.ime.take();
                let commands = std::mem::take(&mut frame.commands);
                self.frame = *frame;
                self.shapes_for = None;
                self.has_picture = true;
                let _ = self.to.send(ToDocument::Presented);
                commands
            }
            FromDocument::Commands(c) => c,
            FromDocument::Request(Request::Document { name, path, unsaved }) => {
                // The bar shows the program's icon, so „.docx“ says nothing new.
                self.name = if Kind::of(Path::new(&name)).is_some() { stem(Path::new(&name)) } else { name };
                self.path = path.map(PathBuf::from);
                self.unsaved = unsaved;
                return;
            }
            FromDocument::Request(r) => {
                wishes.requests.push(r);
                return;
            }
            FromDocument::Closed => {
                self.state = State::Closed;
                return;
            }
        };
        wishes.viewport.extend(commands.viewport);
        wishes.output.extend(commands.output);
    }

    /// Draws the last picture into `rect`, whose corner is on a whole pixel.
    pub fn paint(&mut self, painter: &egui::Painter, rect: Rect, ppp: f32) {
        let offset = rect.min.to_vec2();
        if self.shapes_for != Some((offset, ppp)) {
            let scale = self.frame.ppp / ppp;
            let id = self.id;
            self.shapes = self
                .frame
                .meshes
                .iter()
                .map(|(clip, mesh)| {
                    let mut mesh = mesh.clone();
                    if let TextureId::Managed(t) = mesh.texture_id {
                        mesh.texture_id = texture(id, t);
                    }
                    for v in &mut mesh.vertices {
                        v.pos = (v.pos.to_vec2() * scale + offset).to_pos2();
                    }
                    (proto::map_rect(*clip, scale, offset), Arc::new(mesh))
                })
                .collect();
            self.shapes_for = Some((offset, ppp));
        }
        for (clip, mesh) in &self.shapes {
            painter.with_clip_rect(clip.intersect(rect)).add(egui::Shape::Mesh(Arc::clone(mesh)));
        }
    }

    /// The pixels per point its picture was made with.
    pub fn ppp(&self) -> f32 {
        self.frame.ppp
    }

    /// Frees what it kept on the graphics card.
    pub fn release(&mut self, gpu: &eframe::egui_wgpu::RenderState) {
        let mut renderer = gpu.renderer.write();
        for id in self.textures.drain() {
            renderer.free_texture(&texture(self.id, id));
        }
    }
}

impl Drop for Doc {
    fn drop(&mut self) {
        // A closed document saves its settings and ends by itself; it is collected when it does.
        if let Some(mut process) = self.process.take() {
            if self.state != State::Closed {
                let _ = process.kill();
            }
            let _ = std::thread::Builder::new().name("Dokument beenden".into()).spawn(move || process.wait());
        }
    }
}

fn texture(doc: u64, id: u64) -> TextureId {
    TextureId::Managed((doc << TEXTURES_PER_DOCUMENT) | id)
}

/// A file's name without its folder and ending.
pub fn stem(path: &Path) -> String {
    path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
}
