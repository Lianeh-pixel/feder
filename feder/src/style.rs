//! Colours, fonts and icons.

use egui::{Color32, FontFamily, FontId, Pos2, Rect, Vec2};

pub const DARK: Color32 = Color32::from_rgb(0x1f, 0x2b, 0x2d);
pub const LINE: Color32 = Color32::from_rgb(0x3b, 0x4c, 0x4f);
pub const RAISED: Color32 = Color32::from_rgb(0x26, 0x34, 0x37);
pub const MUTED: Color32 = Color32::from_rgb(0xa3, 0xb1, 0xb3);
pub const INK: Color32 = Color32::from_rgb(0xd3, 0xdc, 0xdd);

pub fn hover() -> Color32 {
    Color32::from_white_alpha(18)
}

pub fn selected() -> Color32 {
    Color32::from_white_alpha(38)
}

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("InterSemiBold".into()))
}

macro_rules! icons {
    ($($name:ident $file:literal),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Icon { $($name),* }
        impl Icon {
            fn svg(self) -> (&'static str, &'static [u8]) {
                match self { $(Icon::$name => (concat!("bytes://feder/", $file), include_bytes!(concat!("../assets/", $file)))),* }
            }
        }
    };
}

icons! {
    Feder "feder.svg", Text "text.svg", Tabelle "tabelle.svg", Folie "folie.svg", Leser "leser.svg",
    Neu "neu.svg", Vorlage "vorlage.svg", Oeffnen "oeffnen.svg", Suchen "suchen.svg", Zu "zu.svg",
    Einklappen "einklappen.svg", Ausklappen "ausklappen.svg",
}

impl Icon {
    pub fn of(kind: crate::kind::Kind) -> Icon {
        match kind {
            crate::kind::Kind::Text => Icon::Text,
            crate::kind::Kind::Tabelle => Icon::Tabelle,
            crate::kind::Kind::Folie => Icon::Folie,
            crate::kind::Kind::Leser => Icon::Leser,
        }
    }

    /// Draws the icon around `center`. `tint` colours the line icons; white leaves the others as
    /// they are.
    pub fn paint(self, ui: &egui::Ui, center: Pos2, size: f32, tint: Color32) {
        let (uri, bytes) = self.svg();
        egui::Image::from_bytes(uri, bytes).tint(tint).fit_to_exact_size(Vec2::splat(size)).paint_at(ui, Rect::from_center_size(center, Vec2::splat(size)));
    }
}

/// `text` in one line, cut with „…“ at `width`.
pub fn line(ui: &egui::Ui, text: &str, font: FontId, color: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    ui.painter().layout_job(job)
}

/// Draws `text` with its middle at `left` (x) and `y`.
pub fn text(ui: &egui::Ui, left: f32, y: f32, text: &str, font: FontId, color: Color32, width: f32) -> Rect {
    let galley = line(ui, text, font, color, width.max(0.0));
    let r = Rect::from_min_size(egui::pos2(left, y - galley.size().y / 2.0), galley.size());
    ui.painter().galley(r.min, galley, color);
    r
}

pub fn install(ctx: &egui::Context) {
    egui_extras::install_image_loaders(ctx);
    let mut fonts = egui::FontDefinitions::default();
    for (name, bytes) in [
        ("Inter", include_bytes!("../../wordcraft/assets/fonts/Inter-Regular.ttf") as &[u8]),
        ("InterSemiBold", include_bytes!("../../wordcraft/assets/fonts/Inter-SemiBold.ttf")),
    ] {
        fonts.font_data.insert(name.into(), std::sync::Arc::new(egui::FontData::from_static(bytes)));
    }
    let fallback = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let family = |name: &str| std::iter::once(name.to_string()).chain(fallback.iter().cloned()).collect::<Vec<_>>();
    let (regular, semibold) = (family("Inter"), family("InterSemiBold"));
    fonts.families.insert(FontFamily::Proportional, regular);
    fonts.families.insert(FontFamily::Name("InterSemiBold".into()), semibold);
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Dark);
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    ctx.all_styles_mut(|s| {
        s.interaction.selectable_labels = false;
        s.visuals.override_text_color = Some(INK);
        s.visuals.panel_fill = DARK;
        s.visuals.window_fill = Color32::WHITE;
        s.visuals.selection.bg_fill = Color32::from_rgb(0x1b, 0x8c, 0x91);
        s.interaction.tooltip_delay = 0.25;
    });
}
