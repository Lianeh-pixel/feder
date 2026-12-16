//! Die Oberfläche: randloses, dunkles Fenster (Anthrazit #1f2b2d) mit Feder-Schimmer oben,
//! wie die Download-Seite und Files. Alles selbst gezeichnet, damit es genau wie der Entwurf
//! aussieht (design-entwuerfe/installer/Entwurf-C-Eigener-Installer-dunkel.png).

use crate::Modus;
use crate::system::{self, APPS, Geteilt, Optionen};
use egui::{
    Align2, Color32, ColorImage, CornerRadius, FontFamily, FontId, Pos2, Rect, Sense, Stroke, TextureHandle,
    TextureOptions, pos2, vec2,
};
use std::sync::Arc;

const B: f32 = 580.0;
const H: f32 = 440.0;
const RAND: f32 = 30.0;
const GRUND: Color32 = Color32::from_rgb(0x1f, 0x2b, 0x2d);
const WEISS: Color32 = Color32::from_rgb(0xee, 0xf3, 0xf3);

fn gedimmt(a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(0xee, 0xf3, 0xf3, (a * 255.0) as u8)
}

#[derive(Clone, Copy, PartialEq)]
enum Seite {
    Start,
    Laeuft,
    Fertig,
    Fehler,
}

struct Bilder {
    schimmer: TextureHandle,
    feder: TextureHandle,
    apps: [TextureHandle; 4],
}

pub struct FederSetup {
    modus: Modus,
    seite: Seite,
    optionen_offen: bool,
    optionen: Optionen,
    stand: Geteilt,
    angezeigt: f32,
    vorher: Option<String>,
    bilder: Bilder,
}

fn png(ctx: &egui::Context, name: &str, bytes: &[u8]) -> TextureHandle {
    let img = image::load_from_memory(bytes).expect("Bild").to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let ci = ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    ctx.load_texture(name, ci, TextureOptions::LINEAR)
}

/// Der weiche Farbschimmer oben (wie `radial-gradient` auf der Download-Seite), einmal berechnet.
fn schimmer(ctx: &egui::Context) -> TextureHandle {
    let (w, h) = (232usize, 104usize); // ¼ der Fenstergröße, wird weich hochskaliert
    // (Mitte x, Radius x, Radius y, Farbe, Deckkraft) – die erste liegt oben
    let flecken: [(f32, f32, f32, [f32; 3], f32); 4] = [
        (0.00, 0.60, 1.20, [29.0, 143.0, 148.0], 0.75),
        (0.35, 0.45, 1.10, [35.0, 148.0, 111.0], 0.55),
        (0.70, 0.50, 1.20, [194.0, 66.0, 95.0], 0.60),
        (1.00, 0.40, 1.00, [168.0, 130.0, 31.0], 0.60),
    ];
    let g = [GRUND.r() as f32, GRUND.g() as f32, GRUND.b() as f32];
    let mut px = Vec::with_capacity(w * h);
    for y in 0..h {
        let v = y as f32 / (h - 1) as f32;
        // Maske: oben voll, ab 20 % nach unten auslaufend
        let maske = if v < 0.2 { 1.0 } else { (1.0 - (v - 0.2) / 0.8).max(0.0) };
        for x in 0..w {
            let u = x as f32 / (w - 1) as f32;
            let mut c = g;
            for &(cx, rx, ry, f, a) in flecken.iter().rev() {
                let d = (((u - cx) / rx).powi(2) + (v / ry).powi(2)).sqrt();
                let t = (1.0 - d / 0.7).clamp(0.0, 1.0) * a * maske;
                for i in 0..3 {
                    c[i] = c[i] * (1.0 - t) + f[i] * t;
                }
            }
            px.push(Color32::from_rgb(c[0] as u8, c[1] as u8, c[2] as u8));
        }
    }
    let ci = ColorImage::new([w, h], px);
    ctx.load_texture("schimmer", ci, TextureOptions::LINEAR)
}

fn schriften(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    for (n, b) in [
        ("inter", &include_bytes!("../assets/schriften/Inter-Regular.otf")[..]),
        ("inter-semibold", &include_bytes!("../assets/schriften/Inter-SemiBold.otf")[..]),
        ("inter-bold", &include_bytes!("../assets/schriften/Inter-Bold.otf")[..]),
    ] {
        f.font_data.insert(n.into(), Arc::new(egui::FontData::from_static(b)));
    }
    f.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "inter".into());
    for n in ["inter-semibold", "inter-bold"] {
        let mut liste = vec![n.to_string()];
        liste.extend(f.families[&FontFamily::Proportional].iter().cloned());
        f.families.insert(FontFamily::Name(n.into()), liste);
    }
    ctx.set_fonts(f);
}

fn normal(s: f32) -> FontId {
    FontId::new(s, FontFamily::Proportional)
}
fn halbfett(s: f32) -> FontId {
    FontId::new(s, FontFamily::Name("inter-semibold".into()))
}
fn fett(s: f32) -> FontId {
    FontId::new(s, FontFamily::Name("inter-bold".into()))
}

fn app_farbe(i: usize, a: f32) -> Color32 {
    // Kachel: App-Farbe zu 30 % über dem Anthrazit (wie color-mix auf der Download-Seite)
    let f = APPS[i].farbe;
    let m = |c: u8, g: u8| (c as f32 * a + g as f32 * (1.0 - a)) as u8;
    Color32::from_rgb(m(f[0], GRUND.r()), m(f[1], GRUND.g()), m(f[2], GRUND.b()))
}

impl FederSetup {
    fn new(cc: &eframe::CreationContext<'_>, modus: Modus) -> Self {
        let ctx = &cc.egui_ctx;
        schriften(ctx);
        ctx.set_visuals(egui::Visuals::dark());
        #[cfg(windows)]
        runde_ecken(cc);
        let bilder = Bilder {
            schimmer: schimmer(ctx),
            feder: png(ctx, "feder", include_bytes!("../assets/symbole/feder.png")),
            apps: [
                png(ctx, "text", include_bytes!("../assets/symbole/text.png")),
                png(ctx, "tabelle", include_bytes!("../assets/symbole/tabelle.png")),
                png(ctx, "folie", include_bytes!("../assets/symbole/folie.png")),
                png(ctx, "leser", include_bytes!("../assets/symbole/leser.png")),
            ],
        };
        let ordner = match &modus {
            Modus::Entfernen(o) => o.clone(),
            _ => system::standard_ordner(),
        };
        let mut s = Self {
            modus,
            seite: Seite::Start,
            optionen_offen: false,
            optionen: Optionen { ordner, desktop: true },
            stand: Geteilt::default(),
            angezeigt: 0.0,
            vorher: system::installierte_version(),
            bilder,
        };
        // Nur für Bildschirmfotos der Oberfläche (Linux-Vorschau): FEDER_VORSCHAU=laeuft|fertig|fehler|optionen
        if let Ok(v) = std::env::var("FEDER_VORSCHAU") {
            let mut st = s.stand.lock().unwrap();
            st.anteil = 0.63;
            st.app = 2;
            s.angezeigt = 0.63;
            match v.as_str() {
                "laeuft" => s.seite = Seite::Laeuft,
                "fertig" => s.seite = Seite::Fertig,
                "fehler" => {
                    st.fehler = Some("Eine Datei ist gesperrt. Bitte schließen Sie alle Feder-Programme und versuchen Sie es erneut. (Feder Text ist noch geöffnet)".into());
                    s.seite = Seite::Fehler
                }
                "optionen" => s.optionen_offen = true,
                _ => {}
            }
        }
        s
    }

    fn entfernen_modus(&self) -> bool {
        matches!(self.modus, Modus::Entfernen(_))
    }

    fn los(&mut self, ctx: &egui::Context) {
        self.stand = Geteilt::default();
        self.angezeigt = 0.0;
        self.seite = Seite::Laeuft;
        let stand = self.stand.clone();
        let ctx = ctx.clone();
        match &self.modus {
            Modus::Installieren(p) => {
                let (p, o) = (p.clone(), self.optionen.clone());
                std::thread::spawn(move || {
                    system::installieren(&p, &o, &stand);
                    ctx.request_repaint();
                });
            }
            Modus::Entfernen(o) => {
                let o = o.clone();
                std::thread::spawn(move || {
                    system::entfernen(&o, &stand);
                    ctx.request_repaint();
                });
            }
            Modus::Nichts => {}
        }
    }
}

// ───────────────────────── Zeichenhelfer ─────────────────────────

fn text(p: &egui::Painter, pos: Pos2, a: Align2, t: &str, f: FontId, c: Color32) -> Rect {
    p.text(pos, a, t, f, c)
}

fn umbrochen(p: &egui::Painter, pos: Pos2, breite: f32, t: &str, f: FontId, c: Color32, mitte: bool) -> f32 {
    let mut job = egui::text::LayoutJob::simple(t.to_owned(), f, c, breite);
    if mitte {
        job.halign = egui::Align::Center;
    }
    let g = p.layout_job(job);
    let h = g.size().y;
    p.galley(pos, g, c);
    h
}

fn bild(p: &egui::Painter, t: &TextureHandle, r: Rect, alpha: f32) {
    p.image(t.id(), r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_white_alpha((alpha * 255.0) as u8));
}

/// Weißer Pillen-Knopf mit dunkler Schrift.
fn knopf(ui: &mut egui::Ui, r: Rect, t: &str, id: &str) -> bool {
    let resp = ui.interact(r, ui.scope_id().with(id), Sense::click());
    let f = if resp.is_pointer_button_down_on() {
        Color32::from_rgb(0xd6, 0xde, 0xde)
    } else if resp.hovered() {
        Color32::from_rgb(0xe8, 0xee, 0xee)
    } else {
        Color32::WHITE
    };
    ui.painter().rect_filled(r, CornerRadius::same(255), f);
    text(ui.painter(), r.center(), Align2::CENTER_CENTER, t, halbfett(15.0), GRUND);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

/// Leiser Text-Knopf.
fn verweis(ui: &mut egui::Ui, pos: Pos2, a: Align2, t: &str, id: &str) -> bool {
    let galley = ui.painter().layout_no_wrap(t.to_owned(), normal(13.0), WEISS);
    let r = a.anchor_size(pos, galley.size()).expand(6.0);
    let resp = ui.interact(r, ui.scope_id().with(id), Sense::click());
    let c = if resp.hovered() { gedimmt(0.95) } else { gedimmt(0.65) };
    text(ui.painter(), pos, a, t, normal(13.0), c);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn haken(p: &egui::Painter, m: Pos2, s: f32, c: Color32, w: f32) {
    p.line(vec![m + vec2(-0.42, 0.02) * s, m + vec2(-0.12, 0.32) * s, m + vec2(0.45, -0.3) * s], Stroke::new(w, c));
}

/// Fortschrittsring mit Verlauf Petrol → Grün → Himbeere → Ocker.
fn ring(p: &egui::Painter, m: Pos2, r: f32, anteil: f32) {
    p.circle_stroke(m, r, Stroke::new(10.0, gedimmt(0.10)));
    let farben = [APPS[0].farbe, APPS[1].farbe, APPS[2].farbe, APPS[3].farbe];
    let n = (anteil.clamp(0.0, 1.0) * 180.0).ceil() as usize;
    if n == 0 {
        return;
    }
    let punkt = |i: usize| {
        let w = -std::f32::consts::FRAC_PI_2 + (i as f32 / 180.0).min(anteil) * std::f32::consts::TAU;
        m + vec2(w.cos(), w.sin()) * r
    };
    let farbe = |t: f32| {
        let x = t * 3.0;
        let i = (x.floor() as usize).min(2);
        let f = x - i as f32;
        let (a, b) = (farben[i], farben[i + 1]);
        let l = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * f) as u8;
        Color32::from_rgb(l(a[0], b[0]), l(a[1], b[1]), l(a[2], b[2]))
    };
    for i in 0..n {
        let t = i as f32 / 180.0;
        p.line_segment([punkt(i), punkt(i + 1)], Stroke::new(10.0, farbe(t)));
    }
    // runde Enden
    p.circle_filled(punkt(0), 5.0, farbe(0.0));
    p.circle_filled(punkt(n), 5.0, farbe(((n - 1) as f32 / 180.0).min(1.0)));
}

// ───────────────────────── Seiten ─────────────────────────

impl FederSetup {
    fn kopfzeile(&mut self, ui: &mut egui::Ui, darf_schliessen: bool) {
        let p = ui.painter().clone();
        for (i, id) in ["min", "zu"].iter().enumerate() {
            let r = Rect::from_min_size(pos2(B - 92.0 + i as f32 * 46.0, 0.0), vec2(46.0, 36.0));
            let resp = ui.interact(r, ui.scope_id().with(id), Sense::click());
            if resp.hovered() {
                let f = if i == 1 { Color32::from_rgb(0xc4, 0x2b, 0x1c) } else { gedimmt(0.10) };
                p.rect_filled(r, CornerRadius { ne: if i == 1 { 12 } else { 0 }, ..Default::default() }, f);
            }
            let c = if i == 1 && !darf_schliessen { gedimmt(0.3) } else { gedimmt(0.85) };
            let m = r.center();
            if i == 0 {
                p.line_segment([m - vec2(5.0, 0.0), m + vec2(5.0, 0.0)], Stroke::new(1.2, c));
            } else {
                p.line_segment([m - vec2(5.0, 5.0), m + vec2(5.0, 5.0)], Stroke::new(1.2, c));
                p.line_segment([m + vec2(-5.0, 5.0), m + vec2(5.0, -5.0)], Stroke::new(1.2, c));
            }
            if resp.clicked() {
                if i == 0 {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                } else if darf_schliessen {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    fn kachel(&self, ui: &mut egui::Ui, r: Rect, i: usize, dunkel: bool) {
        let p = ui.painter();
        p.rect_filled(r, CornerRadius::same(12), app_farbe(i, if dunkel { 0.18 } else { 0.30 }));
        let s = 32.0;
        bild(p, &self.bilder.apps[i], Rect::from_min_size(pos2(r.min.x + 10.0, r.center().y - s / 2.0), vec2(s, s)), 1.0);
        text(p, pos2(r.min.x + 52.0, r.center().y - 9.0), Align2::LEFT_CENTER, APPS[i].name, halbfett(14.0), WEISS);
        text(p, pos2(r.min.x + 52.0, r.center().y + 9.0), Align2::LEFT_CENTER, APPS[i].beschreibung, normal(12.0), gedimmt(0.72));
    }

    fn kopf_titel(&self, p: &egui::Painter, titel: &str, unter: &str) {
        bild(p, &self.bilder.feder, Rect::from_min_size(pos2(RAND, 46.0), vec2(40.0, 40.0)), 1.0);
        text(p, pos2(RAND + 50.0, 66.0), Align2::LEFT_CENTER, titel, fett(30.0), WEISS);
        text(p, pos2(RAND, 108.0), Align2::LEFT_CENTER, unter, normal(14.0), gedimmt(0.75));
    }

    fn seite_start(&mut self, ui: &mut egui::Ui) {
        let p = ui.painter().clone();
        let entfernen = self.entfernen_modus();
        let neu = match &self.modus {
            Modus::Installieren(pk) => pk.version.clone(),
            _ => String::new(),
        };
        let unter = if entfernen {
            "Ihre Dokumente bleiben erhalten.".to_string()
        } else {
            match &self.vorher {
                Some(v) if *v == neu => format!("Version {neu} ist schon installiert und wird neu eingerichtet."),
                Some(v) => format!("Version {v} wird auf {neu} aktualisiert."),
                None => "Vier Programme. Ein Klick.".to_string(),
            }
        };
        self.kopf_titel(&p, if entfernen { "Feder Office entfernen" } else { "Feder Office" }, &unter);

        let bw = (B - 2.0 * RAND - 8.0) / 2.0;
        for i in 0..4 {
            let r = Rect::from_min_size(
                pos2(RAND + (i % 2) as f32 * (bw + 8.0), 132.0 + (i / 2) as f32 * 60.0),
                vec2(bw, 52.0),
            );
            self.kachel(ui, r, i, entfernen);
        }

        let unten = H - RAND - 22.0;
        if entfernen {
            if verweis(ui, pos2(RAND, unten), Align2::LEFT_CENTER, "Abbrechen", "abbrechen") {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
            let r = Rect::from_center_size(pos2(B - RAND - 95.0, unten), vec2(190.0, 44.0));
            if knopf(ui, r, "Entfernen", "los") {
                self.los(ui.ctx());
            }
            return;
        }

        if self.optionen_offen {
            self.optionen_zeigen(ui, 268.0);
        }
        if verweis(ui, pos2(RAND, unten), Align2::LEFT_CENTER, "Optionen", "optionen") {
            self.optionen_offen = !self.optionen_offen;
        }
        // kleiner Winkel neben „Optionen“ (▾/▴ fehlen in Inter)
        let x = RAND + ui.painter().layout_no_wrap("Optionen".into(), normal(13.0), WEISS).size().x + 9.0;
        let r = if self.optionen_offen { -1.0 } else { 1.0 };
        ui.painter().line(
            vec![pos2(x - 4.0, unten - 2.0 * r), pos2(x, unten + 2.0 * r), pos2(x + 4.0, unten - 2.0 * r)],
            Stroke::new(1.4, gedimmt(0.65)),
        );
        let r = Rect::from_center_size(pos2(B - RAND - 95.0, unten), vec2(190.0, 44.0));
        let wort = if self.vorher.is_some() { "Aktualisieren" } else { "Installieren" };
        if knopf(ui, r, wort, "los") {
            self.los(ui.ctx());
        }
    }

    fn optionen_zeigen(&mut self, ui: &mut egui::Ui, y: f32) {
        let p = ui.painter().clone();
        let r = Rect::from_min_size(pos2(RAND, y), vec2(B - 2.0 * RAND, 76.0));
        p.rect_filled(r, CornerRadius::same(12), gedimmt(0.06));
        text(&p, pos2(r.min.x + 14.0, y + 20.0), Align2::LEFT_CENTER, "Speicherort", halbfett(13.0), WEISS);
        let pfad = self.optionen.ordner.display().to_string();
        let kurz = if pfad.chars().count() > 46 {
            format!("…{}", pfad.chars().rev().take(45).collect::<Vec<_>>().into_iter().rev().collect::<String>())
        } else {
            pfad
        };
        text(&p, pos2(r.min.x + 104.0, y + 20.0), Align2::LEFT_CENTER, &kurz, normal(12.5), gedimmt(0.72));
        if verweis(ui, pos2(r.max.x - 14.0, y + 20.0), Align2::RIGHT_CENTER, "Ändern …", "ordner") {
            if let Some(neu) = rfd::FileDialog::new().set_directory(&self.optionen.ordner).pick_folder() {
                self.optionen.ordner = if neu.ends_with("Feder") { neu } else { neu.join("Feder") };
            }
        }
        // Schalter Desktop-Verknüpfungen
        let zeile = Rect::from_min_size(pos2(r.min.x + 8.0, y + 40.0), vec2(r.width() - 16.0, 30.0));
        let resp = ui.interact(zeile, ui.scope_id().with("desktop"), Sense::click());
        if resp.clicked() {
            self.optionen.desktop = !self.optionen.desktop;
        }
        let k = Rect::from_center_size(pos2(r.min.x + 22.0, y + 55.0), vec2(16.0, 16.0));
        if self.optionen.desktop {
            p.rect_filled(k, CornerRadius::same(4), Color32::WHITE);
            haken(&p, k.center(), 11.0, GRUND, 2.0);
        } else {
            p.rect_stroke(k, CornerRadius::same(4), Stroke::new(1.4, gedimmt(0.6)), egui::StrokeKind::Inside);
        }
        text(&p, pos2(r.min.x + 40.0, y + 55.0), Align2::LEFT_CENTER, "Verknüpfungen auf dem Desktop anlegen", normal(13.0), gedimmt(0.9));
    }

    fn seite_laeuft(&mut self, ui: &mut egui::Ui) {
        let st = self.stand.lock().unwrap().clone();
        // weich nachziehen
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        self.angezeigt += (st.anteil - self.angezeigt) * (dt * 6.0).min(1.0);
        let p = ui.painter().clone();
        let m = pos2(B / 2.0, 150.0);
        ring(&p, m, 64.0, self.angezeigt);
        bild(&p, &self.bilder.apps[st.app], Rect::from_center_size(m, vec2(56.0, 56.0)), 1.0);
        let wort = if self.entfernen_modus() { "wird entfernt" } else { "wird eingerichtet" };
        text(&p, pos2(B / 2.0, 258.0), Align2::CENTER_CENTER, &format!("{} {wort}", APPS[st.app].name), fett(20.0), WEISS);
        text(&p, pos2(B / 2.0, 284.0), Align2::CENTER_CENTER, &format!("{} %", (self.angezeigt * 100.0).round() as i32), normal(13.0), gedimmt(0.7));
        let s = 26.0;
        let x0 = B / 2.0 - (4.0 * s + 3.0 * 10.0) / 2.0;
        for i in 0..4 {
            let a = if i < st.app || (st.fertig && !self.entfernen_modus()) {
                if self.entfernen_modus() { 0.3 } else { 1.0 }
            } else if i == st.app {
                1.0
            } else if self.entfernen_modus() {
                1.0
            } else {
                0.3
            };
            bild(&p, &self.bilder.apps[i], Rect::from_min_size(pos2(x0 + i as f32 * (s + 10.0), 312.0), vec2(s, s)), a);
        }
        if st.fehler.is_some() {
            self.seite = Seite::Fehler;
        } else if st.fertig && (st.anteil - self.angezeigt).abs() < 0.01 {
            self.seite = Seite::Fertig;
        }
        ui.ctx().request_repaint();
    }

    fn seite_fertig(&mut self, ui: &mut egui::Ui) {
        let p = ui.painter().clone();
        let m = pos2(B / 2.0, 92.0);
        p.circle_filled(m, 32.0, gedimmt(0.12));
        haken(&p, m, 30.0, WEISS, 3.0);
        if self.entfernen_modus() {
            text(&p, pos2(B / 2.0, 156.0), Align2::CENTER_CENTER, "Feder Office wurde entfernt", fett(24.0), WEISS);
            text(&p, pos2(B / 2.0, 186.0), Align2::CENTER_CENTER, "Ihre Dokumente sind weiterhin da.", normal(14.0), gedimmt(0.75));
            let r = Rect::from_center_size(pos2(B / 2.0, H - RAND - 22.0), vec2(170.0, 44.0));
            if knopf(ui, r, "Schließen", "zu2") {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
            return;
        }
        text(&p, pos2(B / 2.0, 156.0), Align2::CENTER_CENTER, "Alles bereit", fett(24.0), WEISS);
        text(&p, pos2(B / 2.0, 184.0), Align2::CENTER_CENTER, "Womit möchten Sie anfangen?", normal(14.0), gedimmt(0.75));
        let gap = 10.0;
        let w = (B - 2.0 * RAND - 3.0 * gap) / 4.0;
        for i in 0..4 {
            let r = Rect::from_min_size(pos2(RAND + i as f32 * (w + gap), 212.0), vec2(w, 96.0));
            let resp = ui.interact(r, ui.scope_id().with(("app", i)), Sense::click());
            let a = if resp.hovered() { 0.42 } else { 0.30 };
            p.rect_filled(r, CornerRadius::same(12), app_farbe(i, a));
            bild(&p, &self.bilder.apps[i], Rect::from_center_size(r.center() - vec2(0.0, 12.0), vec2(42.0, 42.0)), 1.0);
            text(&p, r.center() + vec2(0.0, 28.0), Align2::CENTER_CENTER, APPS[i].kurz, halbfett(13.0), WEISS);
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked() {
                system::starten(&self.optionen.ordner, &APPS[i]);
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if verweis(ui, pos2(B / 2.0, H - RAND - 14.0), Align2::CENTER_CENTER, "Schließen", "zu3") {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn seite_fehler(&mut self, ui: &mut egui::Ui) {
        let p = ui.painter().clone();
        let m = pos2(B / 2.0, 92.0);
        p.circle_filled(m, 32.0, Color32::from_rgba_unmultiplied(194, 66, 95, 90));
        p.line_segment([m - vec2(0.0, 13.0), m + vec2(0.0, 5.0)], Stroke::new(3.4, WEISS));
        p.circle_filled(m + vec2(0.0, 13.0), 2.2, WEISS);
        text(&p, pos2(B / 2.0, 156.0), Align2::CENTER_CENTER, "Das hat nicht geklappt", fett(24.0), WEISS);
        let fehler = self.stand.lock().unwrap().fehler.clone().unwrap_or_default();
        umbrochen(&p, pos2(B / 2.0, 180.0), B - 4.0 * RAND, &fehler, normal(13.5), gedimmt(0.75), true);
        let y = H - RAND - 22.0;
        if verweis(ui, pos2(RAND, y), Align2::LEFT_CENTER, "Schließen", "zu4") {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let r = Rect::from_center_size(pos2(B - RAND - 95.0, y), vec2(190.0, 44.0));
        if knopf(ui, r, "Erneut versuchen", "nochmal") {
            self.los(ui.ctx());
        }
    }

    fn seite_nichts(&mut self, ui: &mut egui::Ui) {
        let p = ui.painter().clone();
        self.kopf_titel(&p, "Feder Office", "Hier ist nichts zu tun.");
        umbrochen(
            &p,
            pos2(RAND, 140.0),
            B - 2.0 * RAND,
            "Feder Office ist auf diesem Computer nicht installiert, und diese Datei enthält kein Installationspaket. Laden Sie die aktuelle Setup-Datei von der Feder-Download-Seite.",
            normal(14.0),
            gedimmt(0.8),
            false,
        );
        let r = Rect::from_center_size(pos2(B - RAND - 85.0, H - RAND - 22.0), vec2(170.0, 44.0));
        if knopf(ui, r, "Schließen", "zu5") {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for FederSetup {
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        GRUND.to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let laeuft = self.seite == Seite::Laeuft;
        if ctx.input(|i| i.viewport().close_requested()) && laeuft {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        let voll = ctx.content_rect();
        let p = ui.painter().clone();
        p.rect_filled(voll, CornerRadius::ZERO, GRUND);
        bild(&p, &self.bilder.schimmer, Rect::from_min_size(voll.min, vec2(voll.width(), 260.0)), 1.0);

        // Ziehen am Hintergrund verschiebt das Fenster (zuerst, damit Knöpfe darüber gewinnen).
        let zieh = ui.interact(voll, ui.scope_id().with("ziehen"), Sense::click_and_drag());
        if zieh.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        self.kopfzeile(ui, !laeuft);
        match (&self.modus, self.seite) {
            (Modus::Nichts, _) => self.seite_nichts(ui),
            (_, Seite::Start) => self.seite_start(ui),
            (_, Seite::Laeuft) => self.seite_laeuft(ui),
            (_, Seite::Fertig) => self.seite_fertig(ui),
            (_, Seite::Fehler) => self.seite_fehler(ui),
        }
    }
}

#[cfg(windows)]
fn runde_ecken(cc: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    let Ok(h) = cc.window_handle() else { return };
    let RawWindowHandle::Win32(w) = h.as_raw() else { return };
    let hwnd = w.hwnd.get() as windows_sys::Win32::Foundation::HWND;
    unsafe {
        // Windows 11: runde Ecken (DWMWA_WINDOW_CORNER_PREFERENCE = 33, DWMWCP_ROUND = 2)
        let rund: u32 = 2;
        DwmSetWindowAttribute(hwnd, 33, &rund as *const u32 as _, 4);
        // dunkler statt heller Fensterrand (DWMWA_BORDER_COLOR = 34, 0x00BBGGRR)
        let rand: u32 = 0x003b_392a;
        DwmSetWindowAttribute(hwnd, 34, &rand as *const u32 as _, 4);
    }
}

pub fn starten(modus: Modus) {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/symbole/feder-app.png")).ok();
    let titel = if matches!(modus, Modus::Entfernen(_)) { "Feder Office entfernen" } else { "Feder Office einrichten" };
    let mut vp = egui::ViewportBuilder::default()
        .with_title(titel)
        .with_inner_size(vec2(B, H))
        .with_resizable(false)
        .with_maximize_button(false)
        .with_decorations(false);
    if let Some(i) = icon {
        vp = vp.with_icon(Arc::new(i));
    }
    // Windows: wgpu (DirectX 12) wie die Feder-Apps, sonst OpenGL; klappt das erste nicht,
    // versuchen wir das andere.
    let reihenfolge = if cfg!(windows) {
        [eframe::Renderer::Wgpu, eframe::Renderer::Glow]
    } else {
        [eframe::Renderer::Glow, eframe::Renderer::Wgpu]
    };
    let modus = std::cell::RefCell::new(Some(modus));
    for r in reihenfolge {
        let opts = eframe::NativeOptions { viewport: vp.clone(), renderer: r, centered: true, ..Default::default() };
        let ergebnis = eframe::run_native(
            "feder-setup",
            opts,
            Box::new(|cc| {
                let m = modus.borrow_mut().take().unwrap_or(Modus::Nichts);
                Ok(Box::new(FederSetup::new(cc, m)))
            }),
        );
        // Nur wenn das Fenster gar nicht erst aufging (Modus noch nicht vergeben), anders versuchen.
        if ergebnis.is_ok() || modus.borrow().is_none() {
            return;
        }
    }
}
