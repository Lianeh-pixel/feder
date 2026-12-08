use super::{
    Align2, AnimClass, CornerRadius, Icon, Rect, Sense, SlideApp, Tokens, Ui, big, big_button, big_button_ex, dropdown, enabled, icons, json, pos2,
    rows, run, theme, vec2, widgets,
};

// ---------- Animations ----------

/// Render animation preview, gallery, add/effect options, trigger, timing, and playback controls.
pub(super) fn animations(app: &mut SlideApp, ui: &mut Ui) {
    let has_sel = app.session.active().is_some_and(|d| !d.selection.shapes.is_empty());
    let cur: Option<deckcraft_model::Animation> = app.session.active().and_then(|d| {
        let s = d.current_slide()?;
        let id = d.selection.shapes.first()?;
        s.animations.iter().find(|a| a.shape == *id).cloned()
    });
    crate::widgets::group_t(ui, "Vorschau", |ui| {
        let playing = app.anim_preview_active();
        let (resp, _) = big_button_ex(ui, Icon::Preview, "Vorschau", true, false, playing);
        if resp.on_hover_text("Animationen dieser Folie auf der Arbeitsfläche abspielen").clicked() {
            run(app, "animation.preview", json!({}));
        }
    });
    crate::widgets::group_t(ui, "Animation", |ui| {
        let quick: Vec<_> = deckcraft_model::anim::ANIMATIONS
            .iter()
            .filter(|a| {
                matches!(
                    a.0,
                    // Feder: a short choice; "Mehr" holds the rest.
                    "appear" | "fade" | "fly" | "zoom" | "pulse" | "fadeOut"
                )
            })
            .collect();
        let sel = cur.as_ref().and_then(|c| quick.iter().position(|a| a.0 == c.effect));
        if let Some(i) = widgets::gallery(
            ui,
            quick.len(),
            vec2(68.0, 56.0),
            sel,
            |p, r, i| {
                if let Some(a) = quick.get(i) {
                    paint_anim_tile(p, r, a.1, a.2, has_sel);
                }
            },
            |i| quick.get(i).map(|a| a.1.to_string()).unwrap_or_default(),
        ) && let Some(a) = quick.get(i)
        {
            run(app, "animation.set", json!({"effect": a.0, "class": a.2.xml()}));
        }
        let more = widgets::drop_button(ui, "Mehr", vec2(64.0, 30.0), has_sel);
        egui::Popup::menu(&more).width(420.0).show(|ui| {
            for (cls, label) in [
                (AnimClass::Entrance, "Eingang"),
                (AnimClass::Emphasis, "Betonung"),
                (AnimClass::Exit, "Beenden"),
                (AnimClass::Path, "Animationspfade"),
            ] {
                ui.label(egui::RichText::new(label).font(theme::bold(12.0)));
                ui.horizontal_wrapped(|ui| {
                    for a in deckcraft_model::anim::ANIMATIONS.iter().filter(|a| a.2 == cls) {
                        let (r, resp) = ui.allocate_exact_size(vec2(56.0, 54.0), Sense::click());
                        if resp.hovered() {
                            ui.painter().rect_filled(r, CornerRadius::same(4), Tokens::of(ui).hover);
                        }
                        paint_anim_tile(ui.painter(), r.shrink(2.0), a.1, a.2, true);
                        if resp.clicked() {
                            run(app, "animation.set", json!({"effect": a.0, "class": a.2.xml()}));
                            ui.close();
                        }
                    }
                });
            }
        });
        let effect_rows = cur.as_ref().map(|c| animation_effect_rows(&c.effect, c.class, Some(c.option.as_str()))).unwrap_or_default();
        let effect = cur.as_ref().map(|c| c.effect.as_str()).unwrap_or_default();
        let build = cur.as_ref().map(|c| text_build_id(c.text_build));
        let build_rows = marked_options(&["asOne", "byParagraph"], build);
        let r = big_button(ui, Icon::EffectOptions, "Effekt-\noptionen", !effect_rows.is_empty());
        egui::Popup::menu(&r).show(|ui| {
            for &(o, on) in &effect_rows {
                if ui.selectable_label(on, animation_option_label(effect, o)).clicked() {
                    run(app, "animation.options", json!({"option": o}));
                    ui.close();
                }
            }
            ui.separator();
            for &(id, on) in &build_rows {
                let label = if id == "byParagraph" { "Nach Absatz" } else { "Als ein Objekt" };
                if ui.selectable_label(on, label).clicked() {
                    run(app, "animation.options", json!({"textBuild": id}));
                    ui.close();
                }
            }
        });
    });
    crate::widgets::group_t(ui, "Erweiterte Animation", |ui| {
        let r = big_button(ui, Icon::AddAnimation, "Animation\nhinzufügen", has_sel);
        // Every effect in one column is taller than a 1440p screen, so cap the height and scroll (#1370).
        // The menu opens under the title bar and the ribbon; keep that chrome out of the cap.
        let max_h = (r.ctx.viewport_rect().height() - 160.0).max(120.0);
        egui::Popup::menu(&r).width(260.0).show(|ui| {
            egui::ScrollArea::vertical().id_salt("add_animation").max_height(max_h).show(ui, |ui| {
                for a in deckcraft_model::anim::ANIMATIONS.iter().filter(|a| a.2 != AnimClass::Media) {
                    if ui
                        .button(format!(
                            "{} — {}",
                            a.1,
                            match a.2 {
                                AnimClass::Entrance => "Eingang",
                                AnimClass::Emphasis => "Betonung",
                                AnimClass::Exit => "Beenden",
                                _ => "Bewegung",
                            }
                        ))
                        .clicked()
                    {
                        run(app, "animation.add", json!({"effect": a.0, "class": a.2.xml()}));
                    }
                }
            });
        });
        big(app, ui, Icon::AnimationPane, "Animations-\nbereich", "view.pane", json!({"pane": "animation"}));
        let r = big_button(ui, Icon::Trigger, "Auslöser", cur.is_some());
        egui::Popup::menu(&r).show(|ui| {
            if ui.button("Beim Klicken auf… (keine)").clicked() {
                run(app, "animation.timing", json!({"trigger": null}));
            }
            let shapes: Vec<(u32, String)> =
                app.session.active().map(|d| d.shapes().iter().map(|s| (s.id.0, s.name.clone())).collect()).unwrap_or_default();
            for (id, name) in shapes {
                if ui.button(format!("On Click of {name}")).clicked() {
                    run(app, "animation.timing", json!({"trigger": id}));
                }
            }
        });
        let on = app.session.anim_painter.is_some();
        let en = enabled(app, "animation.painter");
        let (r, _) = big_button_ex(ui, Icon::AnimationPainter, "Animation\nübertragen", en, false, on);
        let r = r.on_hover_text("Animation übertragen (Doppelklick hält es aktiv)");
        if r.double_clicked() {
            run(app, "animation.painter", json!({"sticky": true}));
        } else if r.clicked() {
            if on {
                app.session.anim_painter = None;
            } else {
                run(app, "animation.painter", json!({}));
            }
        }
    });
    crate::widgets::group_t(ui, "Anzeigedauer", |ui| {
        rows(ui, |ui| {
            crate::widgets::row(ui, |ui| {
                ui.label("Start:");
                let s = cur.as_ref().map(|c| match c.start {
                    deckcraft_model::AnimStart::OnClick => "Beim Klicken",
                    deckcraft_model::AnimStart::WithPrevious => "Mit vorheriger",
                    deckcraft_model::AnimStart::AfterPrevious => "Nach vorheriger",
                });
                dropdown(ui, "Start", s.unwrap_or(""), 112.0, cur.is_some(), |ui| {
                    for (l, v) in [("Beim Klicken", "onClick"), ("Mit vorheriger", "withPrevious"), ("Nach vorheriger", "afterPrevious")] {
                        if ui.button(l).clicked() {
                            run(app, "animation.timing", json!({"start": v}));
                            ui.close();
                        }
                    }
                });
            });
            crate::widgets::row(ui, |ui| {
                ui.label("Dauer:");
                if let Some(v) =
                    widgets::spinner(ui, "adur", "Dauer", cur.as_ref().map(|c| c.duration_ms as f64 / 1000.0).unwrap_or(0.5), 0.25, "", 46.0)
                {
                    run(app, "animation.timing", json!({"duration": (v.max(0.0) * 1000.0).round() as u64}));
                }
            });
            crate::widgets::row(ui, |ui| {
                ui.label("Verzögerung:");
                if let Some(v) =
                    widgets::spinner(ui, "adelay", "Verzögerung", cur.as_ref().map(|c| c.delay_ms as f64 / 1000.0).unwrap_or(0.0), 0.25, "", 46.0)
                {
                    run(app, "animation.timing", json!({"delay": (v.max(0.0) * 1000.0).round() as u64}));
                }
            });
        });
    });
}

pub fn paint_anim_tile(p: &egui::Painter, r: Rect, label: &str, class: AnimClass, enabled: bool) {
    let t = Tokens::get(p.ctx());
    let icon = match class {
        AnimClass::Entrance => Icon::AnimEntrance,
        AnimClass::Emphasis => Icon::AnimEmphasis,
        AnimClass::Exit => Icon::AnimExit,
        _ => Icon::AnimPath,
    };
    icons::paint(p, Rect::from_center_size(pos2(r.center().x, r.min.y + 18.0), vec2(28.0, 28.0)), icon, t.text, !enabled);
    p.text(pos2(r.center().x, r.max.y - 8.0), Align2::CENTER_CENTER, label, theme::font(10.0), if enabled { t.text } else { t.text_faint });
}

/// The stored id is the one marked row. Every other id stays unmarked.
pub(super) fn marked_options<'a>(options: &'a [&'a str], current: Option<&str>) -> Vec<(&'a str, bool)> {
    options.iter().copied().map(|o| (o, current == Some(o))).collect()
}

/// One row of Animations ▸ Effect Options for the selected effect.
pub(super) fn animation_effect_rows(effect: &str, class: AnimClass, current: Option<&str>) -> Vec<(&'static str, bool)> {
    let opts = deckcraft_model::anim::animation_info(effect, class).map(|x| x.5).unwrap_or(&[]);
    marked_options(opts, current)
}

fn animation_option_label(effect: &str, option: &str) -> String {
    let direction = match option {
        "b" => Some("Von unten"),
        "lb" => Some("Von links unten"),
        "l" => Some("Von links"),
        "lt" => Some("Von links oben"),
        "t" => Some("Von oben"),
        "rt" => Some("Von rechts oben"),
        "r" => Some("Von rechts"),
        "rb" => Some("Von rechts unten"),
        _ => None,
    };
    if matches!(effect, "fly" | "flyOut" | "wipe" | "wipeOut" | "peek" | "peekOut" | "crawl" | "crawlOut")
        && let Some(label) = direction
    {
        if matches!(effect, "flyOut" | "peekOut" | "crawlOut") {
            return label.replacen("Von", "Nach", 1);
        }
        return label.into();
    }

    match (effect, option) {
        ("float" | "floatOut", "u") => "Nach oben".into(),
        ("float" | "floatOut", "d") => "Nach unten".into(),
        ("split" | "splitOut", "horzIn") => "Horizontal nach innen".into(),
        ("split" | "splitOut", "horzOut") => "Horizontal nach außen".into(),
        ("split" | "splitOut", "vertIn") => "Vertikal nach innen".into(),
        ("split" | "splitOut", "vertOut") => "Vertikal nach außen".into(),
        ("shape" | "shapeOut", o) if o.ends_with("In") => format!("{} In", title_first(shape_option_name(o))),
        ("shape" | "shapeOut", o) if o.ends_with("Out") => format!("{} Out", title_first(shape_option_name(o))),
        ("wheel" | "wheelOut", "1") => "1 Spoke".into(),
        ("wheel" | "wheelOut", n) => format!("{n} Spokes"),
        ("box" | "boxOut" | "circle" | "diamond" | "diamondOut", "in") => format!("{} In", title_first(effect.trim_end_matches("Heraus"))),
        ("box" | "boxOut" | "circle" | "diamond" | "diamondOut", "out") => format!("{} Out", title_first(effect.trim_end_matches("Heraus"))),
        ("zoom" | "zoomOut", "in") => "Vergrößern".into(),
        ("zoom" | "zoomOut", "out") => "Verkleinern".into(),
        ("strips" | "stripsOut", "lu") => "Links nach oben".into(),
        ("strips" | "stripsOut", "ru") => "Rechts nach oben".into(),
        ("strips" | "stripsOut", "ld") => "Links nach unten".into(),
        ("strips" | "stripsOut", "rd") => "Rechts nach unten".into(),
        (_, "horz") => "Horizontal".into(),
        (_, "vert") => "Vertikal".into(),
        (_, "across") => "Quer".into(),
        (_, "down") => "Nach unten".into(),
        (_, "up") => "Nach oben".into(),
        (_, "right") => "Rechts".into(),
        (_, "left") => "Links".into(),
        (_, "clockwise") => "Im Uhrzeigersinn".into(),
        (_, "counterClockwise") => "Gegen den Uhrzeigersinn".into(),
        (_, "in") => "Hinein".into(),
        (_, "out") => "Heraus".into(),
        (_, other) => super::transitions::option_label(other),
    }
}

fn shape_option_name(option: &str) -> &str {
    option.strip_suffix("Hinein").or_else(|| option.strip_suffix("Heraus")).unwrap_or(option)
}

fn title_first(value: &str) -> String {
    let mut chars = value.chars();
    chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default()
}

pub(super) fn text_build_id(build: deckcraft_model::anim::TextBuild) -> &'static str {
    match build {
        deckcraft_model::anim::TextBuild::ByParagraph => "byParagraph",
        deckcraft_model::anim::TextBuild::ByWord => "byWord",
        deckcraft_model::anim::TextBuild::ByLetter => "byLetter",
        deckcraft_model::anim::TextBuild::AsOne => "asOne",
    }
}

#[cfg(test)]
mod animation_option_label_tests {
    use super::animation_option_label;
    use deckcraft_model::anim::ANIMATIONS;

    #[test]
    fn labels_every_animation_gallery_option_without_changing_its_code() {
        for &(effect, _, _, _, _, options) in ANIMATIONS {
            for &option in options {
                let label = animation_option_label(effect, option);
                assert!(!label.is_empty(), "{effect}/{option}");
                assert_ne!(label, option, "raw option shown for {effect}/{option}");
            }
        }
        assert_eq!(animation_option_label("fly", "lb"), "From Bottom-Left");
        assert_eq!(animation_option_label("flyOut", "rt"), "To Top-Right");
        assert_eq!(animation_option_label("flyOut", "b"), "To Bottom");
        assert_eq!(animation_option_label("peekOut", "l"), "To Left");
        assert_eq!(animation_option_label("wipe", "b"), "From Bottom");
        assert_eq!(animation_option_label("wheel", "1"), "1 Spoke");
        assert_eq!(animation_option_label("split", "vertOut"), "Vertical Out");
        assert_eq!(animation_option_label("shape", "circleIn"), "Circle In");
        assert_eq!(animation_option_label("diamond", "out"), "Diamond Out");
        assert_eq!(animation_option_label("diamondOut", "in"), "Diamond In");
        assert_eq!(animation_option_label("diamondOut", "out"), "Diamond Out");
        assert_eq!(animation_option_label("strips", "lu"), "Left Up");
        assert_eq!(animation_option_label("strips", "ru"), "Right Up");
        assert_eq!(animation_option_label("strips", "ld"), "Left Down");
        assert_eq!(animation_option_label("strips", "rd"), "Right Down");
        assert_eq!(animation_option_label("crawl", "b"), "From Bottom");
        assert_eq!(animation_option_label("crawl", "l"), "From Left");
        assert_eq!(animation_option_label("crawl", "t"), "From Top");
        assert_eq!(animation_option_label("crawl", "r"), "From Right");
        assert_eq!(animation_option_label("crawlOut", "l"), "To Left");
        assert_eq!(animation_option_label("crawlOut", "r"), "To Right");
        assert_eq!(animation_option_label("plus", "in"), "In");
        assert_eq!(animation_option_label("plus", "out"), "Out");
        assert_eq!(animation_option_label("changeFontSize", "increase"), "Increase");
        assert_eq!(animation_option_label("changeFontSize", "decrease"), "Decrease");
    }
}
