//! Feder: Del and the arrow keys act on the selected objects, and the font box takes typing.
//! The keys broke when the key names handed to the engine were translated ("Löschen",
//! "Nach oben"): the engine only knows the English names, so nothing happened.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use deckcraft_engine::Session;
use deckcraft_model::ShapeId;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::{Services, SlideApp};

fn harness(tab: &str) -> (Harness<'static, SlideApp>, ShapeId) {
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    let r = s.execute("shape.insert", &json!({"preset": "rect", "rect": [100.0, 100.0, 80.0, 60.0]})).unwrap();
    let id = ShapeId(r["id"].as_u64().unwrap() as u32);
    s.execute("selection.select", &json!({"ids": [id.0]})).unwrap();
    let mut app = SlideApp::new(s, Services::default());
    app.ui.tab = tab.into();
    let mut h = Harness::builder().with_size(egui::vec2(1800.0, 900.0)).build_ui_state(
        |ui, app: &mut SlideApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(3);
    (h, id)
}

fn press(h: &mut Harness<'static, SlideApp>, key: egui::Key, modifiers: egui::Modifiers) {
    h.key_press_modifiers(modifiers, key);
    h.run_steps(2);
}

fn x_of(h: &Harness<'static, SlideApp>, id: ShapeId) -> f64 {
    h.state().session.active().unwrap().shape(id).unwrap().xfrm.unwrap().x
}

#[test]
fn delete_key_removes_the_selected_object() {
    let (mut h, id) = harness("Home");
    press(&mut h, egui::Key::Delete, egui::Modifiers::NONE);
    assert!(h.state().session.active().unwrap().shape(id).is_none(), "Del deleted the shape");
}

#[test]
fn arrow_keys_move_the_selected_object() {
    let (mut h, id) = harness("Home");
    let x0 = x_of(&h, id);
    press(&mut h, egui::Key::ArrowRight, egui::Modifiers::NONE);
    let x1 = x_of(&h, id);
    assert!(x1 > x0, "Right moved the shape: {x0} → {x1}");
    press(&mut h, egui::Key::ArrowLeft, egui::Modifiers::CTRL);
    let x2 = x_of(&h, id);
    assert!(x2 < x1 && x1 - x2 < x1 - x0, "Ctrl+Left moved it back a finer step: {x1} → {x2}");
}

#[test]
fn key_names_are_the_engines() {
    for (k, name) in [
        (egui::Key::Delete, "Delete"),
        (egui::Key::Backspace, "Backspace"),
        (egui::Key::ArrowUp, "ArrowUp"),
        (egui::Key::Tab, "Tab"),
        (egui::Key::Space, "Space"),
        (egui::Key::End, "End"),
    ] {
        assert_eq!(crate::key_name(k), name);
    }
}

#[test]
fn font_box_suggests_and_applies_the_typed_font() {
    let fams = deckcraft_fonts::FontDb::global().families();
    let Some(target) = fams.iter().find(|f| f.len() > 4).cloned() else { return };
    let typed: String = target.chars().take(4).collect::<String>().to_lowercase();
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    let r = s.execute("insert.textBox", &json!({"rect": [100.0, 100.0, 300.0, 60.0], "text": "Hallo"})).unwrap();
    let id = r["id"].as_u64().unwrap() as u32;
    s.execute("selection.select", &json!({"ids": [id]})).unwrap();
    let mut app = SlideApp::new(s, Services::default());
    app.ui.tab = "Format".into();
    let mut h = Harness::builder().with_size(egui::vec2(1800.0, 900.0)).build_ui_state(
        |ui, app: &mut SlideApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(3);
    h.get_by_label("Schriftart").click();
    h.run_steps(2);
    h.get_by_label("Schriftart").type_text(&typed);
    h.run_steps(2);
    press(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    let st = h.state_mut().session.execute("format.state", &json!({})).unwrap_or_default();
    let font = st.get("font").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
    assert!(font.starts_with(&typed), "typing {typed:?} + Enter applied a matching font, got {font:?}");
}

/// A placeholder added to a layout in Slide Master view shows on the slides using that layout.
#[test]
fn layout_placeholder_reaches_its_slides() {
    let mut s = Session::with_new();
    s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
    let count = |s: &Session| s.active().unwrap().doc.slides.iter().map(|x| x.shapes.iter().filter(|p| p.ph.is_some()).count()).sum::<usize>();
    let before = count(&s);
    s.execute("view.slideMaster", &json!({})).unwrap();
    s.execute("master.insertPlaceholder", &json!({"kind": "text"})).unwrap();
    s.execute("view.closeMaster", &json!({})).unwrap();
    assert!(count(&s) > before, "the slide got the new placeholder");
}

#[test]
#[ignore]
fn feder_shots() {
    let (mut h, _) = harness("Format");
    h.get_by_label("Schriftart").click();
    h.run_steps(2);
    h.get_by_label("Schriftart").type_text("li");
    h.run_steps(3);
    h.render().unwrap().save("/tmp/folie-font.png").unwrap();
    let (mut h, _) = harness("Home");
    let sr = h.state().slide_rect.unwrap();
    let k = h.state().canvas_scale;
    let p = sr.min + egui::vec2(140.0 * k, 130.0 * k);
    h.hover_at(p);
    h.run_steps(1);
    h.event(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Secondary, pressed: true, modifiers: egui::Modifiers::NONE });
    h.event(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Secondary, pressed: false, modifiers: egui::Modifiers::NONE });
    h.run_steps(3);
    h.render().unwrap().save("/tmp/folie-menu.png").unwrap();
}
