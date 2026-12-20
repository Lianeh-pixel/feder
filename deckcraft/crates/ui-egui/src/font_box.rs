//! Feder: the font box. A text field showing the current font: typing lists the matching
//! families under it (names starting with the text first), Up/Down walk the list, Enter or a
//! click applies the highlighted family ("ari" + Enter applies "Arial"), Escape restores the
//! current font. The arrow opens the whole list. Text matching no family is applied as typed.

use egui::{Align2, Color32, CornerRadius, FontId, Id, Key, Rect, Sense, Stroke, Ui, pos2, vec2};

/// How the box is drawn.
pub struct FontBoxLook {
    pub size: egui::Vec2,
    pub fill: Color32,
    pub border: Color32,
    pub border_hover: Color32,
    pub text: Color32,
    pub faint: Color32,
    pub font: FontId,
}

#[derive(Clone, Default)]
struct State {
    open: bool,
    typed: bool,
    text: String,
    highlight: usize,
    /// Where the list was drawn last frame.
    popup: Option<Rect>,
    /// The highlight moved with the keys: scroll it into view.
    scroll: bool,
}

/// Indices of `items` matching `query`, ignoring case: exact, then starting with it, then
/// containing it, each in list order. A blank query matches everything.
pub fn font_matches(query: &str, items: &[String]) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return (0..items.len()).collect();
    }
    let (mut exact, mut prefix, mut inner) = (Vec::new(), Vec::new(), Vec::new());
    for (i, it) in items.iter().enumerate() {
        let name = it.to_lowercase();
        if name == q {
            exact.push(i);
        } else if name.starts_with(&q) {
            prefix.push(i);
        } else if name.contains(&q) {
            inner.push(i);
        }
    }
    exact.extend(prefix);
    exact.extend(inner);
    exact
}

/// The font box. `items` are the families, `label(i)` what row `i` shows (e.g. "Aptos
/// (Überschriften)"). Returns the family to apply.
#[allow(clippy::too_many_arguments)]
pub fn font_box(
    ui: &mut Ui,
    salt: &str,
    label: &str,
    current: &str,
    items: &[String],
    row_label: &dyn Fn(usize) -> String,
    enabled: bool,
    look: &FontBoxLook,
) -> Option<String> {
    let id = Id::new(("feder_font_box", salt));
    let field = id.with("field");
    let ctx = ui.ctx().clone();
    let mut st = ctx.data_mut(|d| d.get_temp::<State>(id)).unwrap_or_default();
    let (rect, frame_resp) = ui.allocate_exact_size(look.size, Sense::hover());
    let arrow_w = 16.0;
    let arrow_rect = Rect::from_min_max(pos2(rect.max.x - arrow_w, rect.min.y), rect.max);
    let focused = ctx.memory(|m| m.has_focus(field));
    if !focused && !st.open {
        st.text = current.to_string();
        st.typed = false;
    }
    let hovered = frame_resp.hovered() || focused;
    let bg = ui.painter().add(egui::Shape::Noop);

    // Up/Down/Enter for the list, taken before the field sees them.
    let (mut down, mut up) = (false, false);
    if focused && st.open {
        ui.input_mut(|i| {
            down = i.consume_key(egui::Modifiers::NONE, Key::ArrowDown);
            up = i.consume_key(egui::Modifiers::NONE, Key::ArrowUp);
        });
    } else if focused {
        ui.input_mut(|i| {
            if i.consume_key(egui::Modifiers::NONE, Key::ArrowDown) {
                st.open = true;
            }
        });
    }
    let enter = focused && ui.input(|i| i.key_pressed(Key::Enter));
    let escape = focused && ui.input(|i| i.key_pressed(Key::Escape));

    let text_rect = Rect::from_min_max(rect.min, pos2(arrow_rect.min.x, rect.max.y)).shrink2(vec2(6.0, 0.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(text_rect).layout(egui::Layout::left_to_right(egui::Align::Center)));
    if !enabled {
        child.disable();
    }
    let before = st.text.clone();
    let out = egui::TextEdit::singleline(&mut st.text)
        .id(field)
        .font(look.font.clone())
        .text_color(if enabled { look.text } else { look.faint })
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .align(Align2::LEFT_CENTER)
        .desired_width(text_rect.width())
        .show(&mut child);
    let resp = out.response;
    resp.widget_info(|| egui::WidgetInfo {
        current_text_value: Some(current.to_string()),
        ..egui::WidgetInfo::labeled(egui::Role::ComboBox, enabled, label)
    });
    if resp.gained_focus() {
        st.text = current.to_string();
        let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(st.text.chars().count()));
        if let Some(mut s) = egui::TextEdit::load_state(&ctx, field) {
            s.cursor.set_char_range(Some(all));
            s.store(&ctx, field);
        }
    }
    if st.text != before {
        st.typed = true;
        st.open = true;
        st.highlight = 0;
        st.scroll = true;
    }

    // The arrow: opens (or closes) the whole list.
    let arrow = ui.interact(arrow_rect, id.with("arrow"), if enabled { Sense::click() } else { Sense::hover() });
    arrow.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, format!("{label} options")));
    if arrow.clicked() {
        st.open = !st.open;
        st.typed = false;
        if st.open {
            st.highlight = items.iter().position(|f| f.eq_ignore_ascii_case(current)).unwrap_or(0);
            st.scroll = true;
            ctx.memory_mut(|m| m.request_focus(field));
        }
    }
    let hovered = hovered || arrow.hovered();
    ui.painter().set(
        bg,
        egui::epaint::RectShape::new(
            rect,
            CornerRadius::same(4),
            look.fill,
            Stroke::new(1.0, if hovered { look.border_hover } else { look.border }),
            egui::StrokeKind::Inside,
        ),
    );
    let c = arrow_rect.center();
    let s = 3.0;
    ui.painter().add(egui::Shape::line(
        vec![pos2(c.x - s, c.y - s * 0.5), pos2(c.x, c.y + s * 0.5), pos2(c.x + s, c.y - s * 0.5)],
        Stroke::new(1.3, look.faint),
    ));

    let matches = font_matches(if st.typed { &st.text } else { "" }, items);
    if !matches.is_empty() {
        if down {
            st.highlight = (st.highlight + 1).min(matches.len() - 1);
            st.scroll = true;
        }
        if up {
            st.highlight = st.highlight.saturating_sub(1);
            st.scroll = true;
        }
        st.highlight = st.highlight.min(matches.len() - 1);
    }

    let mut picked = None;
    if enter {
        picked = Some(match matches.get(st.highlight) {
            Some(&i) if st.open || st.typed => items[i].clone(),
            _ => st.text.trim().to_string(),
        });
    }
    if escape {
        st.open = false;
        st.text = current.to_string();
    }

    if st.open && enabled && picked.is_none() && !escape {
        let width = rect.width().max(220.0);
        let area = egui::Area::new(id.with("list")).order(egui::Order::Foreground).fixed_pos(pos2(rect.min.x, rect.max.y + 2.0)).show(&ctx, |ui| {
            egui::Frame::menu(ui.style()).show(ui, |ui| {
                ui.set_width(width);
                egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                    if matches.is_empty() {
                        ui.label(egui::RichText::new("Keine passende Schriftart").color(look.faint));
                    }
                    for (pos, &i) in matches.iter().enumerate() {
                        let row = ui.add(
                            egui::Button::selectable(pos == st.highlight, egui::RichText::new(row_label(i)).font(look.font.clone()))
                                .min_size(vec2(width - 12.0, 22.0)),
                        );
                        if pos == st.highlight && st.scroll {
                            row.scroll_to_me(None);
                        }
                        if row.hovered() && ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO) {
                            st.highlight = pos;
                        }
                        if row.clicked() {
                            picked = Some(items[i].clone());
                        }
                    }
                });
            });
        });
        st.scroll = false;
        st.popup = Some(area.response.rect);
        // A click anywhere else closes the list.
        let clicked_elsewhere = ctx.input(|i| i.pointer.any_pressed())
            && ctx.pointer_interact_pos().is_some_and(|p| !area.response.rect.contains(p) && !rect.contains(p));
        if clicked_elsewhere {
            st.open = false;
        }
    } else {
        st.popup = None;
    }
    // Focus left the box (Tab, a click on the slide) without a pick: back to the current font.
    if !focused && !resp.has_focus() && !st.open {
        st.text = current.to_string();
        st.typed = false;
    }

    if let Some(p) = &picked {
        st.open = false;
        st.typed = false;
        st.text = p.clone();
        ctx.memory_mut(|m| m.surrender_focus(field));
    }
    ctx.data_mut(|d| d.insert_temp(id, st));
    picked.filter(|p| !p.is_empty() && p != current)
}
