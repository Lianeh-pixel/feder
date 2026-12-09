//! Original starter presentations for File › New.
//!
//! Each deck is a few slides of our own text on one of our themes. Nothing here is copied from
//! another product's templates.

use std::sync::Arc;

use deckcraft_geom::Size;
use deckcraft_model::text::TextBody;
use deckcraft_model::{Presentation, defaults};
use serde_json::Value;

use crate::Result;
use crate::cmd::{bad, slide::find_layout};

/// One slide of a starter: a layout, a title, text for each non-title placeholder in order, and
/// optional speaker notes.
pub struct SlideSeed {
    pub layout: &'static str,
    pub title: &'static str,
    pub bodies: &'static [&'static str],
    pub notes: &'static str,
}

/// A starter deck shown in the template gallery.
pub struct Starter {
    pub name: &'static str,
    pub summary: &'static str,
    pub theme: &'static str,
    pub slides: &'static [SlideSeed],
}

const fn seed(layout: &'static str, title: &'static str, bodies: &'static [&'static str], notes: &'static str) -> SlideSeed {
    SlideSeed { layout, title, bodies, notes }
}

const STARTERS: &[Starter] = &[
    Starter {
        name: "Besprechung",
        summary: "Die wöchentliche Runde: was sich geändert hat, was hakt und wer als Nächstes dran ist",
        theme: "Harbor",
        slides: &[
            seed(
                "title",
                "Wochenbesprechung",
                &["Was sich geändert hat, was hakt und was wir als Nächstes tun"],
                "Mit dem beginnen, was sich seit letzter Woche geändert hat.",
            ),
            seed(
                "titleAndContent",
                "Tagesordnung",
                &[
                    "Seit dem letzten Mal erledigt\n\tEine konkrete Änderung\nNoch offen\n\tDie Entscheidung, die wir brauchen\nAls Nächstes\n\tWer macht es, und bis wann",
                ],
                "",
            ),
            seed("sectionHeader", "Wo wir stehen", &["Ein kurzer Überblick vor den Einzelheiten"], ""),
            seed(
                "twoContent",
                "Erledigt und als Nächstes",
                &[
                    "Erledigt\n\tDie Änderung ist bei den Leuten angekommen\n\tWir haben aufgeschrieben, was wir gelernt haben",
                    "Als Nächstes\n\tDas eine Risiko auswählen, das wir beseitigen\n\tFestlegen, wer zuständig ist",
                ],
                "",
            ),
            seed("title", "Bis nächste Woche", &["Bringt eine Zahl und eine Frage mit"], ""),
        ],
    },
    Starter {
        name: "Unterricht",
        summary: "Eine kurze Unterrichtsstunde, an deren Ende die Lernenden die Idee selbst erklären",
        theme: "Meadow",
        slides: &[
            seed("title", "Wie ein Schloss funktioniert", &["Eine kurze Stunde für alle, denen die Idee neu ist"], ""),
            seed(
                "titleAndContent",
                "Am Ende der Stunde",
                &["Du kannst sagen, was ein Schloss schützt\n\tUnd was nicht\nDu kannst es in drei Schritten skizzieren"],
                "",
            ),
            seed("sectionHeader", "Die Idee", &["Erst ein Bild, dann die Wirklichkeit"], ""),
            seed(
                "titleAndContent",
                "Drei Schritte",
                &["Benenne, was geteilt wird\nLege fest, wer es ändern darf\nHinterlasse es so, dass die nächste Person es erkennt"],
                "",
            ),
            seed("title", "Probier es aus", &["Erkläre ein Schloss jemandem, der noch nie eins gesehen hat"], ""),
        ],
    },
    Starter {
        name: "Projektvorstellung",
        summary: "Zehn Minuten über ein Versprechen, keine Tour durch alle Funktionen",
        theme: "Ember",
        slides: &[
            seed("title", "Ein ruhigeres Postfach", &["Zehn Minuten. Ein Versprechen."], ""),
            seed(
                "titleAndContent",
                "Das Durcheinander",
                &[
                    "Die eine wichtige Nachricht geht unter\n\tSie kam zwischen zwei Newslettern\nDer Vormittag geht fürs Sortieren drauf\n\tUnd trotzdem hängt man hinterher",
                ],
                "",
            ),
            seed("sectionHeader", "Ein kleineres Versprechen", &["Die eine Nachricht zeigen. Den Rest erst auf Wunsch."], ""),
            seed(
                "comparison",
                "Heute und danach",
                &[
                    "Heute",
                    "Die wichtige Notiz ist verschüttet\nMan findet sie nur über die Suche",
                    "Danach",
                    "Sie steht oben, bis sie erledigt ist\nAlles andere wartet",
                ],
                "",
            ),
            seed("title", "Unsere Bitte", &["Zwanzig Leute, zwei Wochen, eine Frage: Kam die richtige Notiz nach oben?"], ""),
        ],
    },
    Starter {
        name: "Ausflugsbericht",
        summary: "Was ein Ausflug sehen wollte und was er wirklich gefunden hat",
        theme: "Coral Reef",
        slides: &[
            seed("title", "Samstag auf dem Kamm", &["Was wir sehen wollten und was wir gefunden haben"], ""),
            seed(
                "titleAndContent",
                "Plan",
                &["Bei Sonnenaufgang los\n\tKalt, klar, kaum Wind\nDen Westweg gehen\nVor der Dämmerung zurück sein"],
                "",
            ),
            seed("sectionHeader", "Was wir gesehen haben", &["Notizen, vor Ort gemacht"], ""),
            seed(
                "twoContent",
                "Erwartet und gefunden",
                &[
                    "Erwartet\n\tFreie Sicht vom Kamm\n\tDen Bach von der Karte",
                    "Gefunden\n\tTiefe Wolken am Kamm\n\tDen Bach und einen besseren Bleistift",
                ],
                "",
            ),
            seed("title", "Packliste für das nächste Mal", &["Wärmere Handschuhe. Ein zweiter Bleistift. Die Karte mit dem Bach."], ""),
        ],
    },
    Starter {
        name: "Quartalsbericht",
        summary: "Ein Bericht, der in einer halben Stunde vorgelesen werden kann",
        theme: "Paper",
        slides: &[
            seed("title", "Frühjahrsbericht", &["In dreißig Minuten vorgelesen"], ""),
            seed(
                "titleAndContent",
                "Das Wichtigste",
                &[
                    "Die Warteliste ist kürzer geworden\n\tUm so viel wie versprochen\nZwei Dinge haben sich verschoben\n\tBeide haben einen neuen Termin",
                ],
                "",
            ),
            seed("sectionHeader", "Die Zahlen", &["Nur die, die eine Entscheidung ändern"], ""),
            seed("titleAndContent", "Was wir einstellen", &["Den Bericht, den niemand liest\nDie Besprechung, die den Bericht wiederholt"], ""),
            seed("title", "Fragen, die wir uns wünschen", &["Wo sollte das nächste Quartal Arbeit ablehnen?"], ""),
        ],
    },
    Starter {
        name: "Vortrag",
        summary: "Ein öffentlicher Abendvortrag, den das Publikum auf dem Heimweg überprüfen kann",
        theme: "Nocturne",
        slides: &[
            seed("title", "Licht aus", &["Ein Vortrag darüber, wie Städte schlafen"], ""),
            seed(
                "titleAndContent",
                "Überblick",
                &["Warum der Himmel orange aussieht\nWozu eine dunkle Straße da ist\nEine Änderung, die ein Viertel machen kann"],
                "",
            ),
            seed("sectionHeader", "Schau nach oben", &["Der Teil, den du auf dem Heimweg prüfen kannst"], ""),
            seed(
                "titleAndContent",
                "Eine Änderung",
                &[
                    "Die Lampe abschirmen, damit das Licht nach unten fällt\n\tNicht in Schlafzimmerfenster\nEinen Weg lassen, den man noch gehen kann",
                ],
                "",
            ),
            seed("title", "Heimweg", &["Zähl die Lampen, die du vom Kopfkissen aus siehst"], ""),
        ],
    },
];

/// The starter gallery, in the order File › New shows it.
pub fn starters() -> &'static [Starter] {
    STARTERS
}

/// Starters whose name, summary, theme or a slide title contains `query` (empty matches all).
pub fn matching(query: &str) -> Vec<&'static Starter> {
    let q = query.trim().to_lowercase();
    let hit = |text: &str| text.to_lowercase().contains(&q);
    starters()
        .iter()
        .filter(|t| q.is_empty() || hit(t.name) || hit(t.summary) || hit(t.theme) || t.slides.iter().any(|slide| hit(slide.title)))
        .collect()
}

pub fn find(name: &str) -> Option<&'static Starter> {
    let name = name.trim();
    starters().iter().find(|t| t.name.eq_ignore_ascii_case(name))
}

fn text_with_levels(text: &str) -> TextBody {
    let mut body = TextBody::from_text(text);
    for para in &mut body.paragraphs {
        let tabs = para.runs.first().map(|r| r.text.chars().take_while(|c| *c == '\t').count()).unwrap_or(0);
        if tabs > 0
            && let Some(run) = para.runs.first_mut()
        {
            run.text = run.text.trim_start_matches('\t').to_string();
            para.level = tabs.min(8) as u8;
        }
    }
    body
}

/// A new presentation filled with `name`'s slides. `size` is the slide size in points.
pub fn build(name: &str, size: Size) -> Result<Presentation> {
    let starter = find(name).ok_or_else(|| {
        let names = starters().iter().map(|t| t.name).collect::<Vec<_>>().join(", ");
        bad("file.new", format!("no template `{name}`; use {names}"))
    })?;
    let theme = deckcraft_model::theme::builtin_themes()
        .into_iter()
        .find(|t| t.name.eq_ignore_ascii_case(starter.theme))
        .ok_or_else(|| bad("file.new", format!("template `{}` names a missing theme `{}`", starter.name, starter.theme)))?;
    let mut doc = defaults::blank_presentation(size, theme, false);
    for seed in starter.slides {
        let key = Value::String(seed.layout.to_string());
        let layout = find_layout(&doc, &key, 0)
            .ok_or_else(|| bad("file.new", format!("template `{}` uses an unknown layout `{}`", starter.name, seed.layout)))?;
        let mut slide = defaults::new_slide(&mut doc, layout).ok_or_else(|| bad("file.new", crate::cmd::NO_ID_SPACE))?;
        if !seed.title.is_empty()
            && let Some(sh) = slide.shapes.iter_mut().find(|sh| sh.ph_type().is_some_and(|k| k.is_title()))
        {
            sh.text = Some(text_with_levels(seed.title));
        }
        let mut bodies = seed.bodies.iter();
        for sh in slide.shapes.iter_mut().filter(|sh| sh.ph_type().is_some_and(|k| !k.is_title())) {
            let Some(text) = bodies.next() else { break };
            if !text.is_empty() {
                sh.text = Some(text_with_levels(text));
            }
        }
        if bodies.next().is_some() {
            return Err(bad("file.new", format!("template `{}` has more text than the `{}` layout holds", starter.name, seed.layout)));
        }
        if !seed.notes.is_empty() {
            slide.notes = text_with_levels(seed.notes);
        }
        doc.slides.push(Arc::new(slide));
    }
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::Session;

    fn body(doc: &Presentation, slide: usize, n: usize) -> (String, u8) {
        let para_slide = &doc.slides[slide];
        let text = para_slide
            .shapes
            .iter()
            .filter(|sh| sh.ph_type().is_some_and(|k| !k.is_title()))
            .nth(n)
            .and_then(|sh| sh.text.as_ref())
            .cloned()
            .unwrap_or_default();
        let level = text.paragraphs.get(1).map(|p| p.level).unwrap_or(0);
        (text.text(), level)
    }

    #[test]
    fn every_starter_opens_on_its_theme_and_is_a_clean_document() {
        let mut s = Session::new();
        for starter in starters() {
            s.execute("file.new", &json!({"template": starter.name.to_lowercase()})).unwrap();
            let st = s.active().unwrap();
            assert_eq!(st.doc.masters[0].theme.name, starter.theme, "{}", starter.name);
            assert_eq!(st.doc.slides.len(), starter.slides.len(), "{}", starter.name);
            assert_eq!(st.doc.slides[0].title(), starter.slides[0].title, "{}", starter.name);
            assert!(!st.is_dirty(), "{}", starter.name);
            assert!(st.history.undo.is_empty(), "{}", starter.name);
            assert_eq!(st.selection.slide, 0);
        }
        let listed = s.execute("file.templates", &json!({})).unwrap();
        assert_eq!(listed["templates"].as_array().map(Vec::len), Some(starters().len()));
    }

    #[test]
    fn briefing_keeps_notes_columns_and_outline_levels() {
        let mut s = Session::new();
        s.execute("file.new", &json!({"template": "Besprechung", "size": [800.0, 450.0]})).unwrap();
        let doc = &s.active().unwrap().doc;
        assert_eq!(doc.slide_size.width, 800.0);
        assert_eq!(doc.slides[0].notes_text(), "Mit dem beginnen, was sich seit letzter Woche geändert hat.");
        let (agenda, level) = body(doc, 1, 0);
        assert!(agenda.contains("Eine konkrete Änderung"), "{agenda}");
        assert_eq!(level, 1);
        let (done, _) = body(doc, 3, 0);
        let (next, _) = body(doc, 3, 1);
        assert!(done.starts_with("Erledigt"), "{done}");
        assert!(next.starts_with("Als Nächstes"), "{next}");
    }

    #[test]
    fn pitch_comparison_fills_both_columns() {
        let doc = build("Projektvorstellung", defaults::WIDE).unwrap();
        assert_eq!(body(&doc, 3, 0).0, "Heute");
        assert!(body(&doc, 3, 1).0.contains("verschüttet"));
        assert_eq!(body(&doc, 3, 2).0, "Danach");
        assert!(body(&doc, 3, 3).0.contains("oben"));
    }

    #[test]
    fn search_matches_name_summary_and_theme() {
        assert_eq!(matching("kamm").iter().map(|t| t.name).collect::<Vec<_>>(), vec!["Ausflugsbericht"]);
        assert_eq!(matching("nocturne").iter().map(|t| t.name).collect::<Vec<_>>(), vec!["Vortrag"]);
        assert_eq!(matching("").len(), starters().len());
        assert!(matching("facet").is_empty());
    }

    #[test]
    fn unknown_blank_and_theme_are_refused() {
        let mut s = Session::new();
        let unknown = s.execute("file.new", &json!({"template": "Ion"})).unwrap_err();
        assert!(unknown.to_string().contains("Besprechung"), "{unknown}");
        let both = s.execute("file.new", &json!({"template": "Unterricht", "theme": "Harbor"})).unwrap_err();
        assert!(both.to_string().contains("not both"), "{both}");
        let blank = s.execute("file.new", &json!({"template": "Unterricht", "blank": true})).unwrap_err();
        assert!(blank.to_string().contains("blank"), "{blank}");
        assert!(s.active().is_none());
    }

    #[test]
    fn a_starter_round_trips_through_pptx() {
        let doc = build("Vortrag", defaults::WIDE).unwrap();
        let bytes = deckcraft_pptx::export(&doc).unwrap();
        let back = deckcraft_pptx::import(&bytes).unwrap();
        assert_eq!(back.slides.len(), doc.slides.len());
        for (before, after) in doc.slides.iter().zip(back.slides.iter()) {
            assert_eq!(after.title(), before.title());
        }
        assert!(back.slides[3].shapes.iter().any(|sh| sh.text.as_ref().is_some_and(|t| t.text().contains("Schlafzimmer"))));
    }
}
