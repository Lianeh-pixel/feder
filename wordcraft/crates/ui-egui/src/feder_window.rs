//! Feder: the window's own Minimize, Maximize and Close buttons on the coloured band, and edge
//! resizing, for the frameless window (Windows and Linux; macOS keeps its traffic lights).

use egui::{Color32, Rect, Sense, Stroke, Ui, pos2, vec2};

/// Width of one window button.
pub const BUTTON_W: f32 = 46.0;
/// The band around the window's edge that resizes it.
const RESIZE_BAND: f32 = 5.0;

/// Whether this platform draws its own window frame (no system title bar). Not in a browser
/// or the Android app: the page has no window to minimize, maximize or close.
pub fn frameless() -> bool {
    cfg!(not(any(target_os = "macos", target_arch = "wasm32"))) && std::env::var_os("FEDER_SYSTEM_TITLEBAR").is_none()
}

/// Draw Minimize, Maximize/Restore and Close, `h` high, in a right-to-left layout on the band,
/// with `ink` for the glyphs. Returns the left edge of the three buttons.
pub fn buttons(ui: &mut Ui, h: f32, ink: Color32) -> f32 {
    let maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
    let old = ui.spacing().item_spacing;
    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
    let mut left = f32::MAX;
    for kind in ["close", "maximize", "minimize"] {
        let (r, resp) = ui.allocate_exact_size(vec2(BUTTON_W, h), Sense::click());
        left = left.min(r.min.x);
        let label = match kind {
            "minimize" => "Minimieren",
            "maximize" if maximized => "Verkleinern",
            "maximize" => "Maximieren",
            _ => "Schließen",
        };
        let hot = resp.hovered() || resp.is_pointer_button_down_on();
        if hot {
            let fill = if kind == "close" {
                Color32::from_rgb(0xC4, 0x2B, 0x1C)
            } else if resp.is_pointer_button_down_on() {
                Color32::from_white_alpha(70)
            } else {
                Color32::from_white_alpha(40)
            };
            ui.painter().rect_filled(r, 0.0, fill);
        }
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
        let m = r.center();
        let stroke = Stroke::new(1.2, if kind == "close" && hot { Color32::WHITE } else { ink });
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
            if kind == "close" && feder_embed::close_window() {
                continue;
            }
            let cmd = match kind {
                "minimize" => egui::ViewportCommand::Minimized(true),
                "maximize" => egui::ViewportCommand::Maximized(!maximized),
                _ => egui::ViewportCommand::Close,
            };
            ui.ctx().send_viewport_cmd(cmd);
        }
    }
    ui.spacing_mut().item_spacing = old;
    left
}

/// Resize the frameless window from its edges and corners. Call once per frame.
pub fn edge_resize(ctx: &egui::Context) {
    if !frameless() {
        return;
    }
    let (maximized, fullscreen) = ctx.input(|i| (i.viewport().maximized.unwrap_or(false), i.viewport().fullscreen.unwrap_or(false)));
    if maximized || fullscreen {
        return;
    }
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let screen = ctx.content_rect();
    let l = pos.x <= screen.min.x + RESIZE_BAND;
    let r = pos.x >= screen.max.x - RESIZE_BAND;
    let t = pos.y <= screen.min.y + RESIZE_BAND;
    let b = pos.y >= screen.max.y - RESIZE_BAND;
    use egui::viewport::ResizeDirection as D;
    let (dir, cursor) = match (l, r, t, b) {
        (true, _, true, _) => (D::NorthWest, egui::CursorIcon::ResizeNorthWest),
        (_, true, true, _) => (D::NorthEast, egui::CursorIcon::ResizeNorthEast),
        (true, _, _, true) => (D::SouthWest, egui::CursorIcon::ResizeSouthWest),
        (_, true, _, true) => (D::SouthEast, egui::CursorIcon::ResizeSouthEast),
        (true, ..) => (D::West, egui::CursorIcon::ResizeWest),
        (_, true, ..) => (D::East, egui::CursorIcon::ResizeEast),
        (_, _, true, _) => (D::North, egui::CursorIcon::ResizeNorth),
        (_, _, _, true) => (D::South, egui::CursorIcon::ResizeSouth),
        _ => return,
    };
    ctx.set_cursor_icon(cursor);
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
    }
}

/// Feder: the folder with the German dictionary that comes with the app: `woerterbuch` next to
/// the program, or `share/<program>/woerterbuch` beside its `bin` folder (Linux packages).
pub fn dictionary_dir() -> Option<std::path::PathBuf> {
    std::env::current_exe()
        .ok()
        .map(|e| {
            let dir = e.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
            let stem = e.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            [dir.join("woerterbuch"), dir.join("..").join("share").join(stem).join("woerterbuch")]
        })
        .into_iter()
        .flatten()
        .find(|d| d.join("de_DE.dic").is_file())
}
