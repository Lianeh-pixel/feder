//! Opening OpenDocument presentations (`.odp`, ODF 1.3 Part 3 section 10): each `draw:page`
//! becomes a slide. Title, subtitle and outline frames fill the slide's placeholders at their
//! own position; other text frames become text boxes, pictures become pictures, and speaker
//! notes are kept. Animations, transitions, charts and drawing geometry are not translated.

use std::io::{Cursor, Read};
use std::sync::Arc;

use deckcraft_geom::{Size, Xfrm};
use deckcraft_model::style::PictureFill;
use deckcraft_model::text::TextBody;
use deckcraft_model::{Presentation, Shape, ShapeId, ShapeKind, defaults};
use deckcraft_pptx::XmlEl;
use serde_json::Value;

use crate::cmd::slide::find_layout;
use crate::{EngineError, Result};

const MIME: &[u8] = b"application/vnd.oasis.opendocument.presentation";
/// Largest part read from the package.
const MAX_PART: u64 = 256 * 1024 * 1024;
const MAX_ENTRIES: usize = 20_000;
const MAX_SLIDES: usize = 2_000;
const MAX_SHAPES: usize = 2_000;
const MAX_DEPTH: usize = 32;

/// Whether `bytes` is an ODP package (its `mimetype` entry says so).
pub fn sniff(bytes: &[u8]) -> bool {
    part(bytes, "mimetype").is_some_and(|m| m.trim_ascii() == MIME)
}

fn part(bytes: &[u8], name: &str) -> Option<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).ok()?;
    if zip.len() > MAX_ENTRIES {
        return None;
    }
    let file = zip.by_name(name).ok()?;
    let mut out = Vec::new();
    file.take(MAX_PART).read_to_end(&mut out).ok()?;
    Some(out)
}

/// An ODF length (`2.5cm`, `1in`, `72pt`, `20mm`) in points.
fn pt(s: &str) -> Option<f64> {
    let s = s.trim();
    let split = s.find(|c: char| c.is_ascii_alphabetic())?;
    let n: f64 = s.get(..split)?.trim().parse().ok()?;
    let v = match s.get(split..)? {
        "cm" => n * 72.0 / 2.54,
        "mm" => n * 72.0 / 25.4,
        "in" => n * 72.0,
        "pt" => n,
        "pc" => n * 12.0,
        "px" => n * 0.75,
        _ => return None,
    };
    v.is_finite().then_some(v.clamp(-100_000.0, 100_000.0))
}

fn rect(el: &XmlEl) -> Option<Xfrm> {
    let x = el.attr("svg:x").and_then(pt).unwrap_or(0.0);
    let y = el.attr("svg:y").and_then(pt).unwrap_or(0.0);
    let w = el.attr("svg:width").and_then(pt)?.max(1.0);
    let h = el.attr("svg:height").and_then(pt)?.max(1.0);
    Some(Xfrm::new(x, y, w, h))
}

/// The text of a frame: paragraphs and list items, with a tab per nested list level.
fn text_of(el: &XmlEl, lists: usize, out: &mut Vec<String>, depth: usize) {
    if depth > MAX_DEPTH || out.len() > 10_000 {
        return;
    }
    for c in el.elements() {
        match c.local() {
            "p" | "h" => {
                let mut line = "\t".repeat(lists.saturating_sub(1).min(8));
                inline(c, &mut line, depth + 1);
                out.push(line);
            }
            "list" => text_of(c, lists + 1, out, depth + 1),
            _ => text_of(c, lists, out, depth + 1),
        }
    }
}

fn inline(el: &XmlEl, line: &mut String, depth: usize) {
    if depth > MAX_DEPTH || line.len() > 100_000 {
        return;
    }
    for n in &el.children {
        match n {
            deckcraft_pptx::XmlNode::Text(t) => line.push_str(t),
            deckcraft_pptx::XmlNode::El(c) => match c.local() {
                "s" => line.push_str(&" ".repeat(c.attr("text:c").and_then(|v| v.parse::<usize>().ok()).unwrap_or(1).min(100))),
                "tab" => line.push(' '),
                "line-break" => line.push('\u{b}'),
                "note" | "annotation" => {}
                _ => inline(c, line, depth + 1),
            },
        }
    }
}

/// Lines with leading tabs for levels, as one string.
fn frame_text(frame: &XmlEl) -> String {
    let mut lines = Vec::new();
    if let Some(tb) = frame.child("text-box") {
        text_of(tb, 0, &mut lines, 0);
    } else {
        text_of(frame, 0, &mut lines, 0);
    }
    lines.join("\n")
}

fn body(text: &str) -> TextBody {
    let mut b = TextBody::from_text(text);
    for para in &mut b.paragraphs {
        let tabs = para.runs.first().map(|r| r.text.chars().take_while(|c| *c == '\t').count()).unwrap_or(0);
        if tabs > 0
            && let Some(run) = para.runs.first_mut()
        {
            run.text = run.text.trim_start_matches('\t').to_string();
            para.level = tabs.min(8) as u8;
        }
    }
    b
}

/// The slide size: the page layout of the first master page in `styles.xml` (not the notes
/// or handout layouts, which come first in LibreOffice's files).
fn slide_size(styles: Option<&[u8]>) -> Size {
    let fallback = defaults::WIDE;
    let Some(doc) = styles.and_then(|s| deckcraft_pptx::parse_xml(s).ok()) else { return fallback };
    let Some(layout_name) = doc.root.find("master-page").and_then(|m| m.attr("style:page-layout-name")) else { return fallback };
    let mut layouts = Vec::new();
    doc.root.find_all("page-layout", &mut layouts);
    let Some(props) = layouts.iter().find(|l| l.attr("style:name") == Some(layout_name)).and_then(|l| l.child("page-layout-properties")) else {
        return fallback;
    };
    match (props.attr("fo:page-width").and_then(pt), props.attr("fo:page-height").and_then(pt)) {
        (Some(w), Some(h)) if (72.0..=4000.0).contains(&w) && (72.0..=4000.0).contains(&h) => Size::new(w, h),
        _ => fallback,
    }
}

fn image_type(name: &str) -> &'static str {
    let lower = name.to_ascii_lowercase();
    if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".gif") {
        "image/gif"
    } else if lower.ends_with(".svg") {
        "image/svg+xml"
    } else {
        "application/octet-stream"
    }
}

/// Reads an ODP package into a presentation, with warnings for what was left out.
pub fn import(bytes: &[u8]) -> Result<(Presentation, Vec<String>)> {
    if !sniff(bytes) {
        return Err(EngineError::Other("not an OpenDocument presentation".into()));
    }
    let content = part(bytes, "content.xml").ok_or_else(|| EngineError::Other("the presentation has no content.xml".into()))?;
    let doc = deckcraft_pptx::parse_xml(&content).map_err(|e| EngineError::Other(format!("content.xml: {e}")))?;
    let size = slide_size(part(bytes, "styles.xml").as_deref());
    let theme = deckcraft_model::theme::builtin_themes().into_iter().find(|t| t.name == "Feder").unwrap_or_default();
    let mut p = defaults::blank_presentation(size, theme, false);
    let mut warnings = Vec::new();
    let mut skipped = false;
    let Some(pres) = doc.root.find("presentation") else {
        return Err(EngineError::Other("the file holds no presentation".into()));
    };
    for page in pres.elements().filter(|e| e.is("page")).take(MAX_SLIDES) {
        let frames: Vec<&XmlEl> = page.elements().filter(|e| !e.is("notes") && !e.is("forms")).take(MAX_SHAPES).collect();
        let class = |e: &XmlEl| e.attr("presentation:class").unwrap_or("").to_string();
        let has = |k: &str| frames.iter().any(|f| class(f) == k);
        let outlines = frames.iter().filter(|f| class(f) == "outline").count();
        let layout = if has("title") && outlines >= 2 {
            "twoContent"
        } else if has("title") && has("outline") {
            "titleAndContent"
        } else if has("title") && has("subtitle") {
            "title"
        } else if has("title") {
            "titleOnly"
        } else {
            "blank"
        };
        let id = find_layout(&p, &Value::String(layout.into()), 0)
            .or_else(|| find_layout(&p, &Value::String("blank".into()), 0))
            .ok_or_else(|| EngineError::Other("no slide layout".into()))?;
        let mut slide = defaults::new_slide(&mut p, id).ok_or_else(|| EngineError::Other(crate::cmd::NO_ID_SPACE.into()))?;
        let mut used_title = false;
        let mut used_body = 0usize;
        let mut extra: Vec<Shape> = Vec::new();
        for f in &frames {
            let k = class(f);
            let Some(r) = rect(f) else {
                skipped = true;
                continue;
            };
            let text = frame_text(f);
            if k == "title"
                && !used_title
                && let Some(sh) = slide.shapes.iter_mut().find(|sh| sh.ph_type().is_some_and(|t| t.is_title()))
            {
                sh.text = Some(body(&text));
                sh.xfrm = Some(r);
                used_title = true;
                continue;
            }
            if (k == "outline" || k == "subtitle")
                && let Some(sh) = slide.shapes.iter_mut().filter(|sh| sh.ph_type().is_some_and(|t| !t.is_title())).nth(used_body)
            {
                sh.text = Some(body(&text));
                sh.xfrm = Some(r);
                used_body += 1;
                continue;
            }
            // A picture frame.
            if let Some(img) = f.child("image").filter(|_| f.is("frame"))
                && let Some(href) = img.attr("xlink:href")
                && !href.contains("://")
            {
                let path = href.trim_start_matches("./");
                match part(bytes, path) {
                    Some(data) if !data.is_empty() => {
                        let name = path.rsplit('/').next().unwrap_or("bild");
                        let Some(media) = p.add_media(name, image_type(name), data) else { continue };
                        let Some(sid) = p.alloc_id() else { continue };
                        extra.push(Shape {
                            id: ShapeId(sid),
                            name: format!("Bild {sid}"),
                            xfrm: Some(r),
                            kind: ShapeKind::Picture { fill: PictureFill { media, ..Default::default() } },
                            ..Default::default()
                        });
                    }
                    _ => skipped = true,
                }
                continue;
            }
            if text.trim().is_empty() {
                if !f.is("frame") {
                    skipped = true;
                }
                continue;
            }
            let Some(sid) = p.alloc_id() else { continue };
            let mut shape = crate::cmd::insert::new_text_box(r, "");
            shape.id = ShapeId(sid);
            shape.name = format!("Textfeld {sid}");
            shape.text = Some({
                let mut b = body(&text);
                if let Some(t) = &shape.text {
                    b.body = t.body.clone();
                }
                b
            });
            extra.push(shape);
        }
        // Placeholders the page left empty are dropped, as the file showed nothing there.
        slide.shapes.retain(|sh| sh.text.as_ref().is_some_and(|t| !t.text().trim().is_empty()) || sh.ph.is_none());
        slide.shapes.extend(extra);
        if let Some(notes) = page.child("notes") {
            let text: Vec<String> =
                notes.elements().filter(|f| f.attr("presentation:class") == Some("notes")).map(frame_text).filter(|t| !t.trim().is_empty()).collect();
            if !text.is_empty() {
                slide.notes = body(&text.join("\n"));
            }
        }
        p.slides.push(Arc::new(slide));
    }
    if p.slides.is_empty() {
        return Err(EngineError::Other("the presentation has no slides".into()));
    }
    if skipped {
        warnings.push("Einige Zeichnungen und Effekte der LibreOffice-Präsentation konnten nicht übernommen werden".into());
    }
    Ok((p, warnings))
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    fn odp(pages: &str) -> Vec<u8> {
        let content = format!(
            r#"<?xml version="1.0"?><office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:presentation="urn:oasis:names:tc:opendocument:xmlns:presentation:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:xlink="http://www.w3.org/1999/xlink"><office:body><office:presentation>{pages}</office:presentation></office:body></office:document-content>"#
        );
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        zip.start_file("mimetype", stored).unwrap();
        zip.write_all(MIME).unwrap();
        zip.start_file("content.xml", stored).unwrap();
        zip.write_all(content.as_bytes()).unwrap();
        zip.start_file("styles.xml", stored).unwrap();
        zip.write_all(br#"<office:document-styles xmlns:office="o" xmlns:style="s" xmlns:fo="f"><office:automatic-styles><style:page-layout style:name="PM0"><style:page-layout-properties fo:page-width="21cm" fo:page-height="29.7cm"/></style:page-layout><style:page-layout style:name="PM1"><style:page-layout-properties fo:page-width="28cm" fo:page-height="15.75cm"/></style:page-layout></office:automatic-styles><office:master-styles><style:master-page style:name="M" style:page-layout-name="PM1"/></office:master-styles></office:document-styles>"#).unwrap();
        zip.finish().unwrap().into_inner()
    }

    #[test]
    fn pages_become_slides_with_titles_bullets_boxes_and_notes() {
        let bytes = odp(r#"<draw:page draw:name="S1">
                <draw:frame presentation:class="title" svg:x="2cm" svg:y="1cm" svg:width="24cm" svg:height="3cm"><draw:text-box><text:p>Willkommen</text:p></draw:text-box></draw:frame>
                <draw:frame presentation:class="outline" svg:x="2cm" svg:y="5cm" svg:width="24cm" svg:height="9cm"><draw:text-box><text:list><text:list-item><text:p>Erster Punkt</text:p><text:list><text:list-item><text:p>Unterpunkt</text:p></text:list-item></text:list></text:list-item></text:list></draw:text-box></draw:frame>
                <draw:frame svg:x="20cm" svg:y="13cm" svg:width="6cm" svg:height="1cm"><draw:text-box><text:p>Fu<text:span>ß</text:span>note</text:p></draw:text-box></draw:frame>
                <presentation:notes><draw:frame presentation:class="notes" svg:width="10cm" svg:height="5cm"><draw:text-box><text:p>Langsam sprechen.</text:p></draw:text-box></draw:frame></presentation:notes>
            </draw:page>
            <draw:page draw:name="S2"><draw:frame presentation:class="title" svg:x="1cm" svg:y="1cm" svg:width="10cm" svg:height="2cm"><draw:text-box><text:p>Zweite</text:p></draw:text-box></draw:frame></draw:page>"#);
        assert!(sniff(&bytes));
        let (p, warnings) = import(&bytes).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(p.slides.len(), 2);
        assert!((p.slide_size.width - 28.0 * 72.0 / 2.54).abs() < 0.01);
        assert_eq!(p.slides[0].title(), "Willkommen");
        assert_eq!(p.slides[1].title(), "Zweite");
        let all: Vec<String> = p.slides[0].shapes.iter().filter_map(|s| s.text.as_ref()).map(|t| t.text()).collect();
        assert!(all.iter().any(|t| t.contains("Erster Punkt") && t.contains("Unterpunkt")), "{all:?}");
        assert!(all.iter().any(|t| t == "Fußnote"), "{all:?}");
        let outline = p.slides[0].shapes.iter().filter_map(|s| s.text.as_ref()).find(|t| t.text().contains("Unterpunkt")).unwrap();
        assert_eq!(outline.paragraphs[1].level, 1);
        assert_eq!(p.slides[0].notes_text(), "Langsam sprechen.");
        let bytes = deckcraft_pptx::export(&p).unwrap();
        assert_eq!(deckcraft_pptx::import(&bytes).unwrap().slides.len(), 2);
    }

    #[test]
    fn hostile_packages_are_errors_not_panics() {
        assert!(import(b"not a zip").is_err());
        assert!(import(&odp("")).is_err());
        let deep = format!(
            "<draw:page><draw:frame svg:width=\"1cm\" svg:height=\"1cm\"><draw:text-box>{}x{}</draw:text-box></draw:frame></draw:page>",
            "<text:span>".repeat(500),
            "</text:span>".repeat(500)
        );
        let _ = import(&odp(&deep));
        let _ = import(&odp(
            r#"<draw:page><draw:frame svg:width="1e999cm" svg:height="-3cm"><draw:image xlink:href="../../etc/passwd"/></draw:frame></draw:page>"#,
        ));
    }
}
