//! Feder auf dem Handy: die Bausteine des Fensters „Alle Funktionen“ (▲), in allen Programmen gleich:
//! Reiter als runde Knöpfe, kleine Überschriften, eine Reihe großer Knöpfe, Kacheln mit Symbol und Namen,
//! Auswahlfelder (Schriftart, Größe) und eine Reihe von Karten (Formatvorlagen, Designs).

use egui::{Align2, Color32, CornerRadius, FontId, Id, Painter, Rect, Sense, Stroke, Ui, pos2, vec2};

/// Die Farben des Fensters: App-Farbe, ihr heller Ton und die neutralen Töne.
#[derive(Clone, Copy)]
pub struct Kit {
    pub accent: Color32,
    pub light: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub fill: Color32,
    pub line: Color32,
}

impl Kit {
    pub fn new(accent: Color32, light: Color32) -> Self {
        Self {
            accent,
            light,
            text: Color32::from_rgb(0x25, 0x33, 0x35),
            muted: Color32::from_rgb(0x6b, 0x78, 0x7a),
            fill: Color32::WHITE,
            line: Color32::from_rgb(0xd3, 0xdc, 0xdd),
        }
    }

    /// Der Grund des Fensters: hellgrau mit Schatten nach oben, damit es sich vom weißen Papier abhebt.
    pub fn sheet_frame(&self) -> egui::Frame {
        egui::Frame::NONE
            .fill(Color32::from_rgb(0xe9, 0xee, 0xef))
            .stroke(Stroke::new(1.0, Color32::from_rgb(0xc4, 0xce, 0xd0)))
            .shadow(egui::Shadow { offset: [0, -3], blur: 14, spread: 0, color: Color32::from_black_alpha(40) })
            .corner_radius(CornerRadius { nw: 16, ne: 16, sw: 0, se: 0 })
    }

    /// Unter den runden Ecken des Fensters: das abgedunkelte Papier (Weiß unter dem Schleier), damit dort nichts
    /// Schwarzes durchscheint (Entwurf A „Mehr“-Fenster).
    pub fn under_sheet(&self) -> egui::Frame {
        egui::Frame::NONE.fill(Color32::from_rgb(0xb5, 0xb8, 0xb9))
    }
}

/// Der Schleier über dem Dokument, solange das Fenster offen ist.
pub const SCRIM: Color32 = Color32::from_rgba_premultiplied(6, 9, 10, 80);

/// Das Fenster „Mehr“ in seinem Bereich unten: dunkelt alles darüber ab und zeichnet den runden Grund.
pub fn sheet(ui: &mut Ui, k: &Kit, add: impl FnOnce(&mut Ui)) {
    let r = ui.max_rect();
    let screen = ui.ctx().content_rect();
    ui.ctx()
        .layer_painter(egui::LayerId::new(egui::Order::Middle, Id::new("feder-sheet-scrim")))
        .rect_filled(Rect::from_min_max(screen.min, pos2(screen.max.x, r.top())), CornerRadius::ZERO, SCRIM);
    k.sheet_frame().show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        add(ui);
    });
}

/// Was auf einem Knopf steht: ein Symbol (zeichnet sich selbst in der Farbe) oder Text.
pub enum Face<'a> {
    Icon(&'a dyn Fn(&Painter, Rect, Color32)),
    Text(&'a str, FontId),
}

/// Ein Knopf der Reihe: was darauf steht, ob er an ist, ob er geht, und sein Name für Vorleser.
pub struct Btn<'a> {
    pub face: Face<'a>,
    pub on: bool,
    pub enabled: bool,
    pub name: &'a str,
}

impl<'a> Btn<'a> {
    pub fn icon(icon: &'a dyn Fn(&Painter, Rect, Color32), name: &'a str, on: bool) -> Self {
        Self { face: Face::Icon(icon), on, enabled: true, name }
    }
    pub fn text(text: &'a str, size: f32, name: &'a str, on: bool) -> Self {
        Self { face: Face::Text(text, FontId::proportional(size)), on, enabled: true, name }
    }
}

/// Der Griff oben; Antippen schließt das Fenster.
pub fn grab(ui: &mut Ui, kit: &Kit) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::click());
    ui.painter().rect_filled(Rect::from_center_size(r.center(), vec2(40.0, 4.0)), 2.0, kit.line);
    resp.clicked()
}

/// Die Reiter als runde Knöpfe in einer Zeile (wischen, wenn sie nicht passen). Gibt den gewählten zurück.
pub fn chips(ui: &mut Ui, kit: &Kit, id: &str, tabs: &[&str]) -> usize {
    let key = Id::new(("feder-phone-tab", id));
    let mut active = ui.data(|d| d.get_temp::<usize>(key)).unwrap_or(0).min(tabs.len().saturating_sub(1));
    let lane_out = egui::ScrollArea::horizontal().id_salt(("feder-phone-chips", id)).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 0.0);
            ui.add_space(10.0);
            for (i, tab) in tabs.iter().enumerate() {
                let font = FontId::proportional(13.0);
                let galley = ui.painter().layout_no_wrap(tab.to_string(), font, kit.text);
                let (r, resp) = ui.allocate_exact_size(vec2(galley.size().x + 22.0, 30.0), Sense::click());
                let on = i == active;
                ui.painter().rect_filled(r, CornerRadius::same(15), if on { kit.accent } else { kit.fill });
                let color = if on { Color32::WHITE } else { kit.text };
                ui.painter().galley(r.center() - galley.size() / 2.0, galley, color);
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, *tab));
                if resp.clicked() {
                    active = i;
                }
            }
            ui.add_space(10.0);
        });
    });
    lane(ui, Rect::from_min_size(lane_out.inner_rect.min, vec2(lane_out.inner_rect.width(), lane_out.content_size.y)));
    ui.data_mut(|d| d.insert_temp(key, active));
    ui.data_mut(|d| d.insert_temp(Id::new(("feder-phone-tabs", id)), tabs.len()));
    ui.add_space(6.0);
    active
}

/// Wischen nach links oder rechts über das Fenster wechselt zum nächsten oder vorigen Reiter. Nach dem Inhalt
/// des Fensters aufrufen, mit der Fläche des Fensters. Wischen in einer Zeile, die selbst seitwärts rollt
/// (Reiter, Karten), zählt nicht.
pub fn swipe(ui: &Ui, id: &str, area: Rect) {
    let tabs: usize = ui.data(|d| d.get_temp(Id::new(("feder-phone-tabs", id)))).unwrap_or(0);
    if tabs < 2 {
        return;
    }
    let lanes: Vec<Rect> = ui.data(|d| d.get_temp(Id::new("feder-phone-lanes"))).unwrap_or_default();
    let in_lane = |p: egui::Pos2| lanes.iter().any(|r| r.contains(p));
    let gesture = Id::new(("feder-phone-swipe", id));
    // (Summe der Bewegung, Zeit der letzten, schon gewechselt, Anfang eines Fingerdrucks)
    let (mut sum, mut last, mut fired, mut start): (egui::Vec2, f64, bool, Option<egui::Pos2>) =
        ui.data(|d| d.get_temp(gesture)).unwrap_or((egui::Vec2::ZERO, 0.0, false, None));
    let (now, hover, wheel, pressed, released, latest) = ui.input(|i| {
        let wheel = i.events.iter().fold(egui::Vec2::ZERO, |sum, e| match e {
            egui::Event::MouseWheel { delta, .. } if delta.is_finite() => sum + *delta,
            _ => sum,
        });
        (i.time, i.pointer.hover_pos().or(i.pointer.latest_pos()), wheel, i.pointer.any_pressed(), i.pointer.any_released(), i.pointer.latest_pos())
    });
    let mut step = 0i32;
    // Text und Tabelle: der Finger kommt als Rollen an.
    if wheel != egui::Vec2::ZERO && hover.is_some_and(|p| area.contains(p) && !in_lane(p)) {
        if now - last > 0.35 {
            sum = egui::Vec2::ZERO;
            fired = false;
        }
        sum += wheel;
        last = now;
        if !fired && sum.x.abs() > 70.0 && sum.x.abs() > 1.8 * sum.y.abs() {
            step = if sum.x < 0.0 { 1 } else { -1 };
            fired = true;
        }
    }
    // Sonst als Ziehen mit gedrücktem Finger.
    if pressed {
        start = latest.filter(|p| area.contains(*p) && !in_lane(*p));
    }
    if released {
        if let (Some(a), Some(b)) = (start, latest) {
            let d = b - a;
            if d.x.abs() > 70.0 && d.x.abs() > 1.8 * d.y.abs() {
                step = if d.x < 0.0 { 1 } else { -1 };
            }
        }
        start = None;
    }
    ui.data_mut(|d| d.insert_temp(gesture, (sum, last, fired, start)));
    if step != 0 {
        let key = Id::new(("feder-phone-tab", id));
        let active: usize = ui.data(|d| d.get_temp(key)).unwrap_or(0);
        let next = (active as i32 + step).clamp(0, tabs as i32 - 1) as usize;
        ui.data_mut(|d| d.insert_temp(key, next));
        ui.ctx().request_repaint();
    }
}

/// Merkt sich eine Zeile, die selbst seitwärts rollt (dort wechselt Wischen nicht den Reiter).
fn lane(ui: &Ui, rect: Rect) {
    ui.data_mut(|d| {
        let lanes: &mut Vec<Rect> = d.get_temp_mut_or_default(Id::new("feder-phone-lanes"));
        lanes.push(rect);
    });
}

/// Zu Beginn jedes Fensters: die seitwärts rollenden Zeilen des letzten Bildes vergessen.
pub fn begin(ui: &Ui) {
    ui.data_mut(|d| d.insert_temp(Id::new("feder-phone-lanes"), Vec::<Rect>::new()));
}

/// Eine kleine Überschrift (GROSS, gedämpft).
pub fn label(ui: &mut Ui, kit: &Kit, text: &str) {
    ui.add_space(0.0);
    ui.horizontal(|ui| {
        ui.add_space(16.0);
        ui.label(egui::RichText::new(text.to_uppercase()).font(FontId::proportional(10.5)).color(kit.muted));
    });
    ui.add_space(4.0);
}

/// Die Fläche einer Zeile mit dem Rand links und rechts.
fn row_rect(ui: &mut Ui, h: f32) -> Rect {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
    Rect::from_min_max(pos2(r.left() + 14.0, r.top()), pos2(r.right() - 14.0, r.bottom()))
}

/// Eine Reihe großer Knöpfe in `cols` Spalten (mehrere Zeilen, wenn es mehr sind). Gibt den angetippten zurück
/// und, für Knöpfe mit Auswahlmenü, seine Fläche.
pub fn buttons(ui: &mut Ui, kit: &Kit, id: &str, cols: usize, items: &[Btn]) -> Option<(usize, egui::Response)> {
    let mut hit = None;
    for (line, chunk) in items.chunks(cols).enumerate() {
        let row = row_rect(ui, 40.0);
        let gap = 6.0;
        let w = (row.width() - gap * (cols as f32 - 1.0)) / cols as f32;
        for (k, b) in chunk.iter().enumerate() {
            let i = line * cols + k;
            let r = Rect::from_min_size(pos2(row.left() + k as f32 * (w + gap), row.top()), vec2(w, 40.0));
            let resp = ui.interact(r, Id::new(("feder-phone-btn", id, i)), if b.enabled { Sense::click() } else { Sense::hover() });
            let fill = if b.on {
                kit.light
            } else if resp.is_pointer_button_down_on() {
                kit.line
            } else {
                kit.fill
            };
            ui.painter().rect_filled(r, CornerRadius::same(10), fill);
            let ink = if !b.enabled {
                Color32::from_rgb(0xb4, 0xbd, 0xbe)
            } else if b.on {
                kit.accent
            } else {
                kit.text
            };
            match &b.face {
                Face::Icon(paint) => paint(ui.painter(), Rect::from_center_size(r.center(), vec2(20.0, 20.0)), ink),
                Face::Text(text, font) => {
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, *text, font.clone(), ink);
                }
            }
            let name = b.name;
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, b.enabled, b.on, name));
            if b.enabled && resp.clicked() {
                hit = Some((i, resp));
            }
        }
        ui.add_space(6.0);
    }
    ui.add_space(4.0);
    hit
}

/// Kacheln mit Symbol und Namen, vier pro Zeile. Gibt die angetippte zurück.
pub fn tiles(ui: &mut Ui, kit: &Kit, id: &str, items: &[(&dyn Fn(&Painter, Rect, Color32), &str, bool)]) -> Option<(usize, egui::Response)> {
    let mut hit = None;
    let cols = 4;
    for (line, chunk) in items.chunks(cols).enumerate() {
        let row = row_rect(ui, 56.0);
        let gap = 8.0;
        let w = (row.width() - gap * (cols as f32 - 1.0)) / cols as f32;
        for (k, (paint, name, enabled)) in chunk.iter().enumerate() {
            let i = line * cols + k;
            let r = Rect::from_min_size(pos2(row.left() + k as f32 * (w + gap), row.top()), vec2(w, 56.0));
            let resp = ui.interact(r, Id::new(("feder-phone-tile", id, i)), if *enabled { Sense::click() } else { Sense::hover() });
            let fill = if resp.is_pointer_button_down_on() { kit.line } else { kit.fill };
            ui.painter().rect_filled(r, CornerRadius::same(12), fill);
            let ink = if *enabled { kit.accent } else { Color32::from_rgb(0xb4, 0xbd, 0xbe) };
            paint(ui.painter(), Rect::from_center_size(pos2(r.center().x, r.top() + 20.0), vec2(21.0, 21.0)), ink);
            // Long names get a smaller size before they are cut short.
            let fit = |size: f32| {
                let mut job = egui::text::LayoutJob::simple_singleline(name.to_string(), FontId::proportional(size), kit.text);
                job.wrap = egui::text::TextWrapping::truncate_at_width(w - 6.0);
                ui.painter().layout_job(job)
            };
            let mut galley = fit(11.0);
            if galley.elided {
                galley = fit(10.0);
            }
            ui.painter().galley(pos2(r.center().x - galley.size().x / 2.0, r.bottom() - 7.0 - galley.size().y), galley, kit.text);
            let name = *name;
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, *enabled, name));
            if *enabled && resp.clicked() {
                hit = Some((i, resp));
            }
        }
        ui.add_space(8.0);
    }
    ui.add_space(2.0);
    hit
}

/// Auswahlfelder nebeneinander (Schriftart, Größe): `(Text, Anteil der Breite)`. Gibt das angetippte Feld zurück.
pub fn fields(ui: &mut Ui, kit: &Kit, id: &str, items: &[(&str, f32)]) -> Option<(usize, egui::Response)> {
    let row = row_rect(ui, 36.0);
    let gap = 8.0;
    let total: f32 = items.iter().map(|i| i.1).sum();
    let room = row.width() - gap * (items.len() as f32 - 1.0);
    let mut x = row.left();
    let mut hit = None;
    for (i, (text, share)) in items.iter().enumerate() {
        let w = room * share / total;
        let r = Rect::from_min_size(pos2(x, row.top()), vec2(w, 36.0));
        x += w + gap;
        let resp = ui.interact(r, Id::new(("feder-phone-field", id, i)), Sense::click());
        ui.painter().rect(r, CornerRadius::same(10), Color32::WHITE, Stroke::new(1.0, kit.line), egui::StrokeKind::Inside);
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), FontId::proportional(13.5), kit.text);
        job.wrap = egui::text::TextWrapping::truncate_at_width(w - 38.0);
        let galley = ui.painter().layout_job(job);
        ui.painter().galley(pos2(r.left() + 12.0, r.center().y - galley.size().y / 2.0), galley, kit.text);
        ui.painter().text(pos2(r.right() - 16.0, r.center().y), Align2::CENTER_CENTER, "▾", FontId::proportional(13.0), kit.muted);
        let name = *text;
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, name));
        if resp.clicked() {
            hit = Some((i, resp));
        }
    }
    ui.add_space(8.0);
    hit
}

/// Karten in einer Zeile zum Wischen (Formatvorlagen, Designs): `(Titel, Untertitel, aktiv)`. Gibt die angetippte zurück.
pub fn cards(ui: &mut Ui, kit: &Kit, id: &str, items: &[(String, String, bool, Option<Color32>)]) -> Option<usize> {
    let mut hit = None;
    let lane_out = egui::ScrollArea::horizontal().id_salt(("feder-phone-cards", id)).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            ui.add_space(14.0);
            for (i, (title, sub, on, band)) in items.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(88.0, 50.0), Sense::click());
                let p = ui.painter();
                p.rect(r, CornerRadius::same(10), Color32::WHITE, Stroke::new(if *on { 2.0 } else { 1.0 }, if *on { kit.accent } else { kit.line }), egui::StrokeKind::Inside);
                if let Some(c) = band {
                    let top = Rect::from_min_max(r.min + vec2(2.0, 2.0), pos2(r.right() - 2.0, r.top() + 20.0));
                    p.rect_filled(top, CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }, *c);
                }
                let mut job = egui::text::LayoutJob::simple_singleline(title.clone(), FontId::proportional(13.0), kit.text);
                job.wrap = egui::text::TextWrapping::truncate_at_width(r.width() - 16.0);
                let galley = p.layout_job(job);
                p.galley(pos2(r.left() + 8.0, r.top() + if band.is_some() { 26.0 } else { 9.0 }), galley, kit.text);
                if !sub.is_empty() {
                    p.text(pos2(r.left() + 8.0, r.bottom() - 9.0), Align2::LEFT_BOTTOM, sub, FontId::proportional(11.0), kit.muted);
                }
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, *on, title));
                if resp.clicked() {
                    hit = Some(i);
                }
            }
            ui.add_space(14.0);
        });
    });
    lane(ui, Rect::from_min_size(lane_out.inner_rect.min, vec2(lane_out.inner_rect.width(), lane_out.content_size.y)));
    ui.add_space(8.0);
    hit
}

/// Merkt sich, unter welcher Fläche eine Auswahlliste aufgeht (`None` lässt sie, wie sie ist).
pub fn remember(ui: &Ui, name: &str, rect: Option<Rect>) {
    if let Some(rect) = rect {
        ui.data_mut(|d| d.insert_temp(Id::new(("feder-phone-popup", name)), rect));
    }
}

/// Die Auswahlliste `name`, wenn sie offen ist: unter ihrer Fläche, schließt beim Tippen daneben.
pub fn popup(ui: &mut Ui, name: &str, add: impl FnOnce(&mut Ui)) {
    let key = Id::new(("feder-phone-popup", name));
    let Some(rect) = ui.data(|d| d.get_temp::<Rect>(key)) else { return };
    let mut open = true;
    // Unter der Fläche, oder darüber, wenn unten kein Platz ist.
    let screen = ui.ctx().content_rect();
    let below = screen.bottom() - rect.bottom() > 300.0;
    let (pos, pivot) = if below { (egui::pos2(rect.left(), rect.bottom() + 4.0), Align2::LEFT_TOP) } else { (egui::pos2(rect.left(), rect.top() - 4.0), Align2::LEFT_BOTTOM) };
    let pos = egui::pos2(pos.x.min(screen.right() - 220.0).max(screen.left() + 4.0), pos.y);
    let area = egui::Area::new(key.with("area")).order(egui::Order::Foreground).pivot(pivot).fixed_pos(pos).show(ui.ctx(), |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.set_min_width(rect.width().max(200.0));
            ui.style_mut().spacing.button_padding = vec2(12.0, 9.0);
            ui.style_mut().override_font_id = Some(egui::FontId::proportional(15.0));
            egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                add(ui);
                if ui.should_close() {
                    open = false;
                }
            });
        });
    });
    let clicked_out = ui.input(|i| i.pointer.any_pressed()) && !area.response.contains_pointer() && !rect.contains(ui.input(|i| i.pointer.interact_pos()).unwrap_or_default());
    if !open || clicked_out {
        ui.data_mut(|d| d.remove::<Rect>(key));
    }
}


/// Was auf der Datei-Seite angetippt wurde.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileAction {
    Back,
    SaveAs,
    Rename,
    Pdf,
    Share,
    Print,
    Close,
}

/// Ein einfaches Strich-Symbol der Datei-Seite in `r` (24er-Raster).
pub fn line_icon(p: &Painter, r: Rect, name: &str, c: Color32) {
    let k = r.width() / 24.0;
    let at = |x: f32, y: f32| pos2(r.left() + x * k, r.top() + y * k);
    let s = Stroke::new(1.8 * k.max(0.8), c);
    let line = |pts: &[(f32, f32)]| {
        p.add(egui::Shape::line(pts.iter().map(|(x, y)| at(*x, *y)).collect(), s));
    };
    let page = || {
        line(&[(14.0, 2.0), (6.0, 2.0), (4.5, 3.5), (4.5, 20.5), (6.0, 22.0), (18.0, 22.0), (19.5, 20.5), (19.5, 7.5), (14.0, 2.0)]);
        line(&[(14.0, 2.0), (14.0, 7.5), (19.5, 7.5)]);
    };
    match name {
        "back" => line(&[(15.0, 18.0), (9.0, 12.0), (15.0, 6.0)]),
        "undo" | "redo" => {
            // Gebogener Pfeil wie in Feder Text (für Wiederholen gespiegelt).
            let m = |x: f32| if name == "redo" { 24.0 - x } else { x };
            line(&[(m(9.0), 14.0), (m(4.0), 9.0), (m(9.0), 4.0)]);
            let mut pts = vec![(m(4.0), 9.0), (m(14.5), 9.0)];
            for i in 1..=12 {
                let a = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / 12.0;
                pts.push((m(14.5 + 5.5 * a.cos()), 14.5 + 5.5 * a.sin()));
            }
            pts.push((m(11.0), 20.0));
            line(&pts);
        }
        "file" => {
            page();
            line(&[(8.0, 13.0), (16.0, 13.0)]);
            line(&[(8.0, 17.0), (14.0, 17.0)]);
        }
        "saveas" => {
            p.rect_stroke(Rect::from_min_max(at(3.0, 3.0), at(21.0, 21.0)), CornerRadius::same((2.5 * k) as u8), s, egui::StrokeKind::Middle);
            line(&[(8.0, 12.0), (16.0, 12.0)]);
            line(&[(12.0, 8.0), (12.0, 16.0)]);
        }
        "rename" => {
            line(&[(12.0, 20.0), (21.0, 20.0)]);
            line(&[(16.5, 3.5), (20.5, 7.5), (8.0, 20.0), (3.5, 20.5), (4.0, 16.0), (16.5, 3.5)]);
        }
        "pdf" => {
            page();
            line(&[(12.0, 11.0), (12.0, 18.0)]);
            line(&[(9.0, 15.0), (12.0, 18.0), (15.0, 15.0)]);
        }
        "share" => {
            for (x, y) in [(18.0, 5.0), (6.0, 12.0), (18.0, 19.0)] {
                p.circle_stroke(at(x, y), 3.0 * k, s);
            }
            line(&[(8.6, 13.5), (15.4, 17.5)]);
            line(&[(15.4, 6.5), (8.6, 10.5)]);
        }
        "print" => {
            line(&[(6.0, 9.0), (6.0, 2.0), (18.0, 2.0), (18.0, 9.0)]);
            line(&[(6.0, 18.0), (3.5, 18.0), (2.0, 16.5), (2.0, 10.5), (3.5, 9.0), (20.5, 9.0), (22.0, 10.5), (22.0, 16.5), (20.5, 18.0), (18.0, 18.0)]);
            p.rect_stroke(Rect::from_min_max(at(6.0, 14.0), at(18.0, 22.0)), CornerRadius::same(1), s, egui::StrokeKind::Middle);
        }
        "close" => {
            line(&[(6.0, 6.0), (18.0, 18.0)]);
            line(&[(18.0, 6.0), (6.0, 18.0)]);
        }
        "check" => line(&[(20.0, 6.0), (9.0, 17.0), (4.0, 12.0)]),
        _ => {}
    }
}

/// Feder auf dem Handy: die Datei-Seite, in allen Programmen gleich (Lias Entwurf). Oben die Leiste der App
/// (`band` malt ihren Verlauf) mit Zurück und „Datei“, darunter das Dokument mit Ort und Speicherstand,
/// Speichern unter, Umbenennen, Als PDF speichern, Teilen, Drucken und Schließen.
pub fn file_page(ui: &mut Ui, kit: &Kit, band: &dyn Fn(&Painter, Rect), top_h: f32, name: &str, place: &str, saved: Option<bool>, with_pdf: bool) -> Option<FileAction> {
    let mut hit = None;
    let full = ui.max_rect();
    let p = ui.painter().clone();
    p.rect_filled(full, CornerRadius::ZERO, Color32::from_rgb(0xf3, 0xf6, 0xf6));
    // Die Leiste oben.
    let bar = Rect::from_min_size(full.min, vec2(full.width(), top_h));
    band(&p, bar);
    let back = Rect::from_min_size(pos2(bar.left() + 2.0, bar.top() + (top_h - 44.0) / 2.0), vec2(44.0, 44.0));
    let resp = ui.interact(back, Id::new("feder-file-back"), Sense::click());
    if resp.is_pointer_button_down_on() {
        p.circle_filled(back.center(), 19.0, Color32::from_white_alpha(46));
    }
    line_icon(&p, Rect::from_center_size(back.center(), vec2(23.0, 23.0)), "back", Color32::WHITE);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Zurück"));
    if resp.clicked() {
        hit = Some(FileAction::Back);
    }
    p.text(pos2(back.right() + 6.0, bar.center().y), Align2::LEFT_CENTER, "Datei", FontId::proportional(17.0), Color32::WHITE);

    let x0 = full.left() + 12.0;
    let w = full.width() - 24.0;
    let mut y = bar.bottom() + 14.0;
    // Das Dokument: Symbol, Name, Ort, Speicherstand.
    let card = Rect::from_min_size(pos2(x0, y), vec2(w, 84.0));
    p.rect_filled(card, CornerRadius::same(18), Color32::WHITE);
    let ic = Rect::from_min_size(pos2(card.left() + 16.0, card.center().y - 26.0), vec2(52.0, 52.0));
    p.rect_filled(ic, CornerRadius::same(14), kit.light);
    line_icon(&p, Rect::from_center_size(ic.center(), vec2(28.0, 28.0)), "file", kit.accent);
    let tx = ic.right() + 14.0;
    let tw = card.right() - 14.0 - tx;
    let fit = |text: &str, size: f32, color: Color32| {
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), FontId::proportional(size), color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(tw);
        p.layout_job(job)
    };
    let title = fit(name, 17.0, kit.text);
    let place_g = fit(if place.is_empty() { "Noch an keinem Ort gespeichert" } else { place }, 13.0, kit.muted);
    let (state, green) = match saved {
        Some(true) => ("Automatisch gespeichert", true),
        Some(false) => ("Wird gespeichert …", false),
        None => ("Noch nicht gespeichert", false),
    };
    let state_color = if green { Color32::from_rgb(0x2e, 0x7d, 0x4f) } else { kit.muted };
    let mut ty = card.top() + 12.0;
    let th = title.size().y;
    p.galley(pos2(tx, ty), title, kit.text);
    ty += th + 2.0;
    let ph = place_g.size().y;
    p.galley(pos2(tx, ty), place_g, kit.muted);
    ty += ph + 4.0;
    let mut sx = tx;
    if green {
        line_icon(&p, Rect::from_min_size(pos2(tx, ty), vec2(15.0, 15.0)), "check", state_color);
        sx += 19.0;
    }
    p.text(pos2(sx, ty), Align2::LEFT_TOP, state, FontId::proportional(13.0), state_color);
    y = card.bottom() + 14.0;

    // Die Aktionen.
    let mut rows = |y: &mut f32, items: &[(&str, &str, &str, FileAction)]| {
        let rh = 56.0;
        let card = Rect::from_min_size(pos2(x0, *y), vec2(w, rh * items.len() as f32 + 8.0));
        p.rect_filled(card, CornerRadius::same(18), Color32::WHITE);
        for (i, (icon, label, sub, action)) in items.iter().enumerate() {
            let r = Rect::from_min_size(pos2(card.left(), card.top() + 4.0 + i as f32 * rh), vec2(w, rh));
            let resp = ui.interact(r, Id::new(("feder-file-row", *label)), Sense::click());
            if resp.is_pointer_button_down_on() {
                p.rect_filled(r.shrink2(vec2(6.0, 2.0)), CornerRadius::same(10), Color32::from_rgb(0xf1, 0xf4, 0xf4));
            }
            if i > 0 {
                p.line_segment([pos2(r.left() + 20.0, r.top()), pos2(r.right() - 20.0, r.top())], Stroke::new(1.0, Color32::from_rgb(0xee, 0xf2, 0xf2)));
            }
            line_icon(&p, Rect::from_center_size(pos2(r.left() + 32.0, r.center().y), vec2(23.0, 23.0)), icon, kit.accent);
            let lx = r.left() + 62.0;
            if sub.is_empty() {
                p.text(pos2(lx, r.center().y), Align2::LEFT_CENTER, *label, FontId::proportional(16.0), kit.text);
            } else {
                p.text(pos2(lx, r.center().y - 1.0), Align2::LEFT_BOTTOM, *label, FontId::proportional(16.0), kit.text);
                p.text(pos2(lx, r.center().y + 1.0), Align2::LEFT_TOP, *sub, FontId::proportional(12.5), kit.muted);
            }
            let label = *label;
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
            if resp.clicked() {
                hit = Some(*action);
            }
        }
        *y = card.bottom() + 14.0;
    };
    let mut items = vec![
        ("saveas", "Speichern unter …", "Anderer Ort oder Name, z. B. in HiDrive", FileAction::SaveAs),
        ("rename", "Umbenennen", "", FileAction::Rename),
    ];
    if with_pdf {
        items.push(("pdf", "Als PDF speichern", "", FileAction::Pdf));
    }
    items.push(("share", "Teilen", "Per E-Mail, Messenger …", FileAction::Share));
    items.push(("print", "Drucken", "", FileAction::Print));
    rows(&mut y, &items);
    rows(&mut y, &[("close", "Schließen", "Zurück zur Startseite", FileAction::Close)]);
    ui.allocate_rect(full, Sense::hover());
    hit
}
