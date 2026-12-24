//! What goes over the socket. Every message is a little-endian `u32` length and that many bytes.
//! Input and requests are JSON; a painted frame is a JSON head (`u32` length first) followed by the
//! raw texture pixels, vertices and indices it describes.

use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::sync::Arc;

use egui::epaint::{ImageDelta, Mesh, Primitive, Vertex};
use egui::{ClippedPrimitive, ColorImage, Event, Pos2, Rect, TextureId, TextureOptions, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};

pub use crate::Request;

/// Larger than any real message; a length above it means the stream is broken.
const MAX_MESSAGE: usize = 1 << 30;

/// From the shared app to a document.
#[derive(Debug, Serialize, Deserialize)]
pub enum ToDocument {
    Input(Box<Input>),
    /// The last frame is on screen (or was dropped): the next one may come.
    Presented,
}

/// One frame's input. Lengths are physical pixels, relative to the document's top left corner.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Input {
    pub events: Vec<Event>,
    pub size: [f32; 2],
    pub monitor: Option<[f32; 2]>,
    pub native_ppp: f32,
    pub max_texture_side: usize,
    pub focused: bool,
    /// Whether this document is the one shown. A hidden one only ticks its logic (autosave).
    pub visible: bool,
    pub maximized: bool,
    pub fullscreen: bool,
    /// The person wants this document closed.
    pub close: bool,
    pub hovered: Vec<PathBuf>,
    pub dropped: Vec<PathBuf>,
    pub theme: Option<egui::Theme>,
    pub latin_layout: Option<bool>,
    pub latin_chars: Vec<(egui::Key, char)>,
}

/// From a document to the shared app.

pub enum FromDocument {
    Frame(Box<Frame>),
    /// Commands from a pass that painted nothing (a hidden document).
    Commands(Commands),
    Request(Request),
    /// The document is closed; the process saves its settings and ends.
    Closed,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Commands {
    pub viewport: Vec<egui::ViewportCommand>,
    pub output: Vec<egui::OutputCommand>,
}

#[derive(Default)]
pub struct Frame {
    /// The size the frame was laid out for, in physical pixels.
    pub size: [f32; 2],
    /// Physical pixels per point of every position below.
    pub ppp: f32,
    pub meshes: Vec<(Rect, Mesh)>,
    pub textures: Vec<(u64, ImageDelta)>,
    /// To be freed once this frame is replaced.
    pub free: Vec<u64>,
    pub cursor: egui::CursorIcon,
    pub ime: Option<egui::output::IMEOutput>,
    pub commands: Commands,
}

#[derive(Serialize, Deserialize)]
struct FrameHead {
    size: [f32; 2],
    ppp: f32,
    meshes: Vec<([f32; 4], u64, usize, usize)>,
    textures: Vec<TextureHead>,
    free: Vec<u64>,
    cursor: egui::CursorIcon,
    ime: Option<egui::output::IMEOutput>,
    commands: Commands,
}

#[derive(Serialize, Deserialize)]
struct TextureHead {
    id: u64,
    size: [usize; 2],
    source_size: [f32; 2],
    options: TextureOptions,
    pos: Option<[usize; 2]>,
}

fn invalid(e: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, e.to_string())
}

fn write_message(w: &mut impl Write, kind: u8, parts: &[&[u8]]) -> io::Result<()> {
    let len = 1 + parts.iter().map(|p| p.len()).sum::<usize>();
    w.write_all(&u32::try_from(len).map_err(invalid)?.to_le_bytes())?;
    w.write_all(&[kind])?;
    for p in parts {
        w.write_all(p)?;
    }
    w.flush()
}

fn read_u32(r: &mut impl Read) -> io::Result<usize> {
    let mut b = [0; 4];
    r.read_exact(&mut b)?;
    Ok(u32::from_le_bytes(b) as usize)
}

fn read_message(r: &mut impl Read) -> io::Result<Vec<u8>> {
    let len = read_u32(r)?;
    if len == 0 || len > MAX_MESSAGE {
        return Err(invalid("message length"));
    }
    let mut b = vec![0; len];
    r.read_exact(&mut b)?;
    Ok(b)
}

pub fn write_to_document(w: &mut impl Write, m: &ToDocument) -> io::Result<()> {
    write_message(w, 0, &[&serde_json::to_vec(m).map_err(invalid)?])
}

pub fn read_to_document(r: &mut impl Read) -> io::Result<ToDocument> {
    serde_json::from_slice(&read_message(r)?[1..]).map_err(invalid)
}

/// JSON has no infinity: what reaches past every screen is cut to a number that still does.
fn finite(v: f32) -> f32 {
    if v.is_nan() { 0.0 } else { v.clamp(-1e7, 1e7) }
}

pub fn write_from_document(w: &mut impl Write, m: &FromDocument) -> io::Result<()> {
    let frame = match m {
        FromDocument::Frame(f) => f,
        FromDocument::Commands(c) => return write_message(w, 1, &[&serde_json::to_vec(c).map_err(invalid)?]),
        FromDocument::Request(r) => return write_message(w, 2, &[&serde_json::to_vec(r).map_err(invalid)?]),
        FromDocument::Closed => return write_message(w, 3, &[]),
    };
    let head = FrameHead {
        size: frame.size,
        ppp: frame.ppp,
        meshes: frame
            .meshes
            .iter()
            .map(|(clip, m)| {
                let (TextureId::Managed(id) | TextureId::User(id)) = m.texture_id;
                ([clip.min.x, clip.min.y, clip.max.x, clip.max.y].map(finite), id, m.vertices.len(), m.indices.len())
            })
            .collect(),
        textures: frame
            .textures
            .iter()
            .map(|(id, d)| {
                let egui::ImageData::Color(image) = &d.image;
                TextureHead { id: *id, size: image.size, source_size: image.source_size.into(), options: d.options, pos: d.pos }
            })
            .collect(),
        free: frame.free.clone(),
        cursor: frame.cursor,
        ime: frame.ime.clone(),
        commands: frame.commands.clone(),
    };
    let head = serde_json::to_vec(&head).map_err(invalid)?;
    let head_len = u32::try_from(head.len()).map_err(invalid)?.to_le_bytes();
    let mut parts: Vec<&[u8]> = vec![&head_len, &head];
    for (_, d) in &frame.textures {
        let egui::ImageData::Color(image) = &d.image;
        parts.push(bytemuck::cast_slice(&image.pixels));
    }
    for (_, m) in &frame.meshes {
        parts.push(bytemuck::cast_slice(&m.vertices));
        parts.push(bytemuck::cast_slice(&m.indices));
    }
    write_message(w, 0, &parts)
}

/// Copies the next `n` items out of `rest`, which need not be aligned for them.
fn take<T: bytemuck::Pod>(rest: &mut &[u8], n: usize) -> io::Result<Vec<T>> {
    let bytes = n.checked_mul(size_of::<T>()).filter(|b| *b <= rest.len()).ok_or_else(|| invalid("short frame"))?;
    let (now, later) = rest.split_at(bytes);
    *rest = later;
    let mut out = vec![T::zeroed(); n];
    bytemuck::cast_slice_mut::<T, u8>(&mut out).copy_from_slice(now);
    Ok(out)
}

pub fn read_from_document(r: &mut impl Read) -> io::Result<FromDocument> {
    let message = read_message(r)?;
    let body = &message[1..];
    match message[0] {
        0 => {}
        1 => return serde_json::from_slice(body).map(FromDocument::Commands).map_err(invalid),
        2 => return serde_json::from_slice(body).map(FromDocument::Request).map_err(invalid),
        3 => return Ok(FromDocument::Closed),
        k => return Err(invalid(format!("message kind {k}"))),
    }
    let mut rest = body;
    let n = read_u32(&mut rest)?;
    if n > rest.len() {
        return Err(invalid("short frame"));
    }
    let (head, mut rest) = rest.split_at(n);
    let head: FrameHead = serde_json::from_slice(head).map_err(invalid)?;
    let mut textures = Vec::with_capacity(head.textures.len());
    for t in head.textures {
        let count = t.size[0].checked_mul(t.size[1]).ok_or_else(|| invalid("texture size"))?;
        let pixels = take(&mut rest, count)?;
        let image = ColorImage { size: t.size, source_size: t.source_size.into(), pixels };
        textures.push((t.id, ImageDelta { image: egui::ImageData::Color(Arc::new(image)), options: t.options, pos: t.pos }));
    }
    let mut meshes = Vec::with_capacity(head.meshes.len());
    for (c, id, vertices, indices) in head.meshes {
        let vertices: Vec<Vertex> = take(&mut rest, vertices)?;
        let indices: Vec<u32> = take(&mut rest, indices)?;
        let mesh = Mesh { indices, vertices, texture_id: TextureId::Managed(id) };
        if !mesh.is_valid() {
            return Err(invalid("mesh indices"));
        }
        meshes.push((Rect::from_min_max(pos2(c[0], c[1]), pos2(c[2], c[3])), mesh));
    }
    let FrameHead { size, ppp, free, cursor, ime, commands, .. } = head;
    Ok(FromDocument::Frame(Box::new(Frame { size, ppp, meshes, textures, free, cursor, ime, commands })))
}

/// The meshes of a tessellated pass. Paint callbacks (none of the programs uses one on Linux)
/// can't leave their process.
pub fn meshes(primitives: Vec<ClippedPrimitive>) -> Vec<(Rect, Mesh)> {
    primitives
        .into_iter()
        .filter_map(|p| match p.primitive {
            Primitive::Mesh(m) => Some((p.clip_rect, m)),
            Primitive::Callback(_) => None,
        })
        .collect()
}

/// Moves an event's position by `offset` and then scales every length in it.
pub fn map_event(event: &mut Event, offset: Vec2, scale: f32) {
    let point = |p: &mut Pos2| *p = ((*p + offset).to_vec2() * scale).to_pos2();
    match event {
        Event::PointerMoved(pos)
        | Event::PointerButton { pos, .. }
        | Event::Touch { pos, .. }
        | Event::MiddleClickPaste { pos, .. } => point(pos),
        Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta, .. } => *delta *= scale,
        _ => {}
    }
}

pub fn map_rect(r: Rect, scale: f32, offset: Vec2) -> Rect {
    Rect::from_min_max((r.min.to_vec2() * scale + offset).to_pos2(), (r.max.to_vec2() * scale + offset).to_pos2())
}

pub fn size(s: [f32; 2]) -> Vec2 {
    vec2(s[0], s[1])
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Color32;

    /// A frame with a texture, two meshes and an unbounded clip rectangle arrives as it left.
    #[test]
    fn a_frame_survives_the_wire() {
        let mut mesh = Mesh::default();
        mesh.add_colored_rect(Rect::from_min_max(pos2(1.0, 2.0), pos2(3.0, 4.0)), Color32::RED);
        mesh.texture_id = TextureId::Managed(7);
        let delta = ImageDelta::partial([3, 1], ColorImage::filled([2, 3], Color32::GREEN), TextureOptions::NEAREST);
        let sent = Frame {
            size: [800.0, 600.0],
            ppp: 1.5,
            meshes: vec![(Rect::EVERYTHING, mesh.clone()), (Rect::ZERO, Mesh::default())],
            textures: vec![(7, delta.clone())],
            free: vec![3],
            commands: Commands { viewport: vec![egui::ViewportCommand::Title("Brief".into())], ..Default::default() },
            ..Default::default()
        };
        let mut wire = Vec::new();
        write_from_document(&mut wire, &FromDocument::Frame(Box::new(sent))).unwrap();
        write_from_document(&mut wire, &FromDocument::Request(Request::New(None))).unwrap();
        let mut r = &wire[..];
        let FromDocument::Frame(got) = read_from_document(&mut r).unwrap() else { panic!("not a frame") };
        assert_eq!((got.size, got.ppp, got.free), ([800.0, 600.0], 1.5, vec![3]));
        assert_eq!(got.meshes[0].1, mesh);
        assert!(got.meshes[0].0.is_finite() && got.meshes[0].0.width() > 1e6);
        assert!(got.textures == vec![(7, delta)]);
        assert_eq!(got.commands.viewport, [egui::ViewportCommand::Title("Brief".into())]);
        assert!(matches!(read_from_document(&mut r).unwrap(), FromDocument::Request(Request::New(None))));
        assert!(read_from_document(&mut r).is_err(), "the end of the stream");
    }

    #[test]
    fn a_broken_frame_is_an_error() {
        let mut wire = Vec::new();
        let mut mesh = Mesh::default();
        mesh.add_colored_rect(Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::RED);
        mesh.texture_id = TextureId::Managed(7);
        let frame = Frame { meshes: vec![(Rect::ZERO, mesh)], ..Default::default() };
        write_from_document(&mut wire, &FromDocument::Frame(Box::new(frame))).unwrap();
        let end = wire.len() - 4;
        let len = u32::from_le_bytes([wire[0], wire[1], wire[2], wire[3]]) - 4;
        wire[..4].copy_from_slice(&len.to_le_bytes());
        assert!(read_from_document(&mut &wire[..end]).is_err());
    }

    #[test]
    fn events_move_and_scale() {
        let mut e = Event::PointerMoved(pos2(300.0, 50.0));
        map_event(&mut e, vec2(-200.0, 0.0), 2.0);
        assert_eq!(e, Event::PointerMoved(pos2(200.0, 100.0)));
    }
}
