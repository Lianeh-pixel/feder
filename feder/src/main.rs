//! Feder: one app for texts, spreadsheets, presentations and PDFs.
//!
//! `feder [--neu text|tabelle|folie] [Dateien…]`
//!
//! The window is this program's: the bar with the open files on the left, and the start page. Each
//! open file is a process of its own running Feder Text, Tabelle, Folie or Leser without a window
//! (`../feder-embed`); this program gives it the input and draws the pictures it sends. A crash in
//! one file leaves the others alone.

mod app;
mod bar;
mod doc;
mod instance;
mod kind;
// The graphics card and display server are chosen as in the programs themselves.
#[allow(dead_code)]
#[path = "../../deckcraft/apps/deckcraft/src/display.rs"]
mod display;
#[path = "../../wordcraft/apps/wordcraft/src/linux_gpu.rs"]
mod linux_gpu;
mod recent;
mod start;
mod style;

use std::sync::{Arc, OnceLock};

use instance::{Claim, Launch};

/// Also the `.desktop` file's name, by which the desktop finds the window's icon.
const APP_ID: &str = "app.feder.Feder";

fn launch(args: impl Iterator<Item = String>) -> Launch {
    let mut launch = Launch::default();
    let mut args = args.peekable();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--neu" => launch.new = args.next(),
            "--" => launch.files.extend(args.by_ref().filter_map(|a| std::path::absolute(a).ok())),
            // The file manager's place for files, unused.
            a if a.starts_with("--") => {}
            a => launch.files.extend(std::path::absolute(a.strip_prefix("file://").unwrap_or(a)).ok()),
        }
    }
    launch
}

fn icon() -> Option<egui::IconData> {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/feder-256.png")).ok()
}

fn main() -> eframe::Result {
    env_logger::init();
    if std::env::args().any(|a| a == "--version") {
        println!("Feder {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let launch = launch(std::env::args().skip(1));
    let ctx: Arc<OnceLock<egui::Context>> = Arc::default();
    let for_launches = Arc::clone(&ctx);
    let launches = match instance::claim(&launch, move || {
        if let Some(ctx) = for_launches.get() {
            ctx.request_repaint();
        }
    }) {
        Claim::HandedOver => return Ok(()),
        Claim::First(rx) => rx,
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Office")
        .with_app_id(APP_ID)
        .with_inner_size([1440.0, 920.0])
        .with_min_inner_size([760.0, 480.0])
        .with_maximized(true)
        .with_drag_and_drop(true)
        // The window buttons sit on the documents' coloured band.
        .with_decorations(false);
    if let Some(icon) = icon() {
        viewport = viewport.with_icon(icon);
    }
    let mut options = eframe::NativeOptions { viewport, ..Default::default() };
    // X11 where there is one (also through Xwayland): winit takes no files dropped from the file
    // manager on Wayland.
    if display::choose_from_env() == display::Choice::X11 && std::env::var_os("FEDER_WAYLAND").is_none() {
        options.event_loop_builder = Some(Box::new(|b| {
            use winit::platform::x11::EventLoopBuilderExtX11 as _;
            b.with_x11();
        }));
    }
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
        setup.native_adapter_selector = Some(Arc::new(linux_gpu::pick_adapter));
    }
    eframe::run_native(
        "Feder",
        options,
        Box::new(move |cc| {
            let _ = ctx.set(cc.egui_ctx.clone());
            style::install(&cc.egui_ctx);
            Ok(Box::new(app::App::new(&cc.egui_ctx, launch, launches)))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_line_names_files_and_new_documents() {
        let l = launch(["--neu", "text", "/a/b.docx", "--unbekannt", "--", "--c.pdf"].map(String::from).into_iter());
        assert_eq!(l.new.as_deref(), Some("text"));
        assert_eq!(l.files[0], std::path::Path::new("/a/b.docx"));
        assert!(l.files[1].ends_with("--c.pdf") && l.files[1].is_absolute());
    }
}
