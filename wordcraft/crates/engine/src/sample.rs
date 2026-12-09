//! Built-in sample documents and templates (original text, generated in code).

use std::sync::Arc;
use wordcraft_doc::para::InlineObject;
use wordcraft_doc::props::{Align, Border, BorderStyle, Borders, CharProps, NumRef, Rgb, TabAlign, TabLeader, TabStop, TextColor};
use wordcraft_doc::{Block, Document, ListKind, Paragraph, PartKind, Table, para_block};

fn para(text: &str) -> Paragraph {
    Paragraph::with_text(text, CharProps::default())
}

fn styled(text: &str, style: &str) -> Paragraph {
    para(text).styled(style)
}

/// Append text with formatting to a paragraph.
fn add(p: &mut Paragraph, text: &str, props: CharProps) {
    let at = p.len();
    let _ = p.insert_text(at, text, &props);
}

fn bold() -> CharProps {
    CharProps { bold: Some(true), ..Default::default() }
}
fn italic() -> CharProps {
    CharProps { italic: Some(true), ..Default::default() }
}

/// The showcase document: a short studio handbook with headings, lists, a table, a quote,
/// a footer with page numbers.
pub fn sample_document() -> Document {
    let mut d = Document::new();
    d.core.title = "The Open Studio Handbook".into();
    d.core.creator = "WordCraft".into();
    let mut b: Vec<Block> = Vec::new();
    b.push(Block::Para(styled("The Open Studio Handbook", "Title")));
    b.push(Block::Para(styled("How a small community of makers shares space, tools and time", "Subtitle")));
    let mut intro = para("Every Thursday evening the old print shop on Alder Street fills with people who make things. ");
    add(&mut intro, "Painters", bold());
    add(&mut intro, " set up by the north windows, ", CharProps::default());
    add(&mut intro, "letterpress", italic());
    add(
        &mut intro,
        " regulars claim the back room, and somebody always brings bread. This handbook collects what we have learned about running a shared studio: the routines that keep it pleasant, the tools we pool, and the small agreements that let thirty strangers become a crew.",
        CharProps::default(),
    );
    b.push(Block::Para(intro));
    b.push(Block::Para(styled("Why share a studio?", "Heading1")));
    b.push(Block::Para(para("Rent is the obvious reason, but it is not the best one. A shared room puts your work next to work you would never have seen otherwise. A ceramicist explains glaze chemistry to a comic artist; a photographer borrows a weaver's loom for a still life. The cross-talk is the point.")));
    let mut quote = styled("A studio is a place where unfinished things are welcome.", "Quote");
    quote.props.space_before = Some(12.0);
    b.push(Block::Para(quote));
    b.push(Block::Para(styled("What we agree on", "Heading2")));
    let mut num = (*d.numbering).clone();
    let bullets = num.add_list(ListKind::Bullet);
    let steps = num.add_list(ListKind::Numbered);
    d.numbering = Arc::new(num);
    for (lead, rest) in [
        ("Clean as you go. ", "Leave a table the way you would like to find it."),
        ("Label what is yours. ", "Unlabelled supplies on the commons shelf are fair game."),
        ("Ask before you borrow. ", "Even from the shelf, a quick note helps everyone keep track."),
        ("Quiet hours ", "run from 9 to 11 on weekday mornings."),
    ] {
        let mut p = Paragraph::new().styled("ListParagraph");
        add(&mut p, lead, bold());
        add(&mut p, rest, CharProps::default());
        p.props.numbering = Some(NumRef { num: bullets, level: 0 });
        b.push(Block::Para(p));
    }
    b.push(Block::Para(styled("Shared equipment", "Heading2")));
    b.push(Block::Para(para("The table below lists what the membership owns together and who keeps each item in working order.")));
    let rows = [
        ["Equipment", "Location", "Steward", "Booking"],
        ["Etching press", "Back room", "Mara O.", "Sign-up sheet"],
        ["Kiln (cone 10)", "Yard shed", "Theo P.", "48 h notice"],
        ["Large-format printer", "Office", "Ines R.", "Calendar"],
        ["Light table", "North windows", "Anyone", "First come"],
    ];
    let mut t = Table::new(rows.len(), 4, 468.0);
    t.props.style = Some("GridTable4AccentBlue".into());
    for (r, row) in rows.iter().enumerate() {
        for (c, txt) in row.iter().enumerate() {
            if let Some(cell) = t.rows.get_mut(r).and_then(|x| x.cells.get_mut(c)) {
                cell.blocks = vec![para_block(para(txt))];
            }
        }
    }
    if let Some(r) = t.rows.first_mut() {
        r.props.header = true;
    }
    b.push(Block::Table(t));
    b.push(Block::Para(styled("Opening the studio", "Heading2")));
    for s in [
        "Switch on the main breaker by the door.",
        "Open both skylights unless it is raining.",
        "Start the kettle. This step is not optional.",
        "Check the booking sheet for the kiln and press.",
    ] {
        let mut p = para(s).styled("ListParagraph");
        p.props.numbering = Some(NumRef { num: steps, level: 0 });
        b.push(Block::Para(p));
    }
    b.push(Block::Para(styled("Membership", "Heading1")));
    let mut m = para("Membership is ");
    add(&mut m, "pay what you can", CharProps { bold: Some(true), color: Some(TextColor::Rgb(Rgb(0x15, 0x60, 0x82))), ..Default::default() });
    add(
        &mut m,
        ", reviewed every season. New members shadow a regular for their first two visits, and everyone takes one cleaning shift a month. If you have never made anything before, you are exactly who we hoped would show up.",
        CharProps::default(),
    );
    b.push(Block::Para(m));
    let mut h = para("Questions go to the front desk, or to the notice board by the sink. ");
    add(
        &mut h,
        "Visit the community board",
        CharProps { style: Some("Hyperlink".into()), link: Some("https://getartcraft.com/".into()), ..Default::default() },
    );
    add(&mut h, " for events.", CharProps::default());
    b.push(Block::Para(h));
    d.body = b.into_iter().map(std::sync::Arc::new).collect();
    // Footer: centred page number.
    let mut f = Paragraph::new().styled("Footer");
    f.props.align = Some(Align::Center);
    let _ = f.insert_object(
        0,
        InlineObject::Field { instr: "PAGE".into(), result: "1".into(), locked: false, dirty: false, code: false, form: String::new() },
        &CharProps::default(),
    );
    let fid = d.add_part(PartKind::Footer, vec![para_block(f)]);
    d.last_section.footers.default = Some(fid);
    let mut hd = styled("The Open Studio Handbook\t\tSpring edition", "Header");
    hd.props.borders = Some(Borders {
        bottom: Some(Border { style: BorderStyle::Single, width: 0.5, color: Some(Rgb(0xBF, 0xBF, 0xBF)), space: 4.0 }),
        ..Default::default()
    });
    let hid = d.add_part(PartKind::Header, vec![para_block(hd)]);
    d.last_section.headers.default = Some(hid);
    d
}

/// Feder: German templates on A4 (DIN 5008 margins: 2.5 cm left, 2 cm right), written in German.
fn german_a4(mut d: Document) -> Document {
    const CM: f32 = 72.0 / 2.54;
    d.last_section.page_w = 595.28;
    d.last_section.page_h = 841.89;
    d.last_section.margin_left = 2.5 * CM;
    d.last_section.margin_right = 2.0 * CM;
    Arc::make_mut(&mut d.styles).default_chr.lang = Some("de-DE".into());
    d
}

/// Today as `8. Dezember 2026`.
fn german_date() -> String {
    const MONTHS: [&str; 12] =
        ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
    let numeric = crate::cmd::insert::format_date("d.M.yyyy");
    let mut parts = numeric.split('.');
    match (parts.next(), parts.next().and_then(|m| m.parse::<usize>().ok()), parts.next()) {
        (Some(d), Some(m), Some(y)) => format!("{d}. {} {y}", MONTHS.get(m.saturating_sub(1)).copied().unwrap_or("")),
        _ => numeric,
    }
}

fn small(text: &str) -> Paragraph {
    let mut p = Paragraph::new();
    add(&mut p, text, CharProps { size: Some(8.0), ..Default::default() });
    p
}

fn spaced(mut p: Paragraph, after: f32) -> Paragraph {
    p.props.space_after = Some(after);
    p
}

/// Text width of the German A4 templates (21 cm minus 4.5 cm margins), in points.
const A4_TEXT_W: f32 = 467.7;

/// A business letter after DIN 5008 (Form B): return address, address field, date on the right,
/// subject in bold, salutation and closing.
pub fn letter() -> Document {
    let mut d = Document::new();
    let mut date = para(&format!("Musterstadt, {}", german_date()));
    date.props.align = Some(Align::Right);
    let mut subject = Paragraph::new();
    add(&mut subject, "Betreff: Ihr Anliegen in wenigen Worten", bold());
    let lines: Vec<Paragraph> = vec![
        spaced(para("Vorname Nachname"), 0.0),
        spaced(para("Musterstraße 1 · 12345 Musterstadt · Telefon 0123 456789 · name@beispiel.de"), 36.0),
        spaced(small("Vorname Nachname · Musterstraße 1 · 12345 Musterstadt"), 6.0),
        spaced(para("Firma Beispiel GmbH"), 0.0),
        spaced(para("Frau Erika Mustermann"), 0.0),
        spaced(para("Beispielweg 5"), 0.0),
        spaced(para("54321 Beispielstadt"), 36.0),
        spaced(date, 24.0),
        spaced(subject, 18.0),
        para("Sehr geehrte Frau Mustermann,"),
        para(
            "mit dem ersten Satz sagen Sie, worum es geht. Halten Sie die Absätze kurz und konkret, und schließen Sie mit dem, was als Nächstes geschehen soll.",
        ),
        para("Für Rückfragen stehe ich Ihnen gern zur Verfügung."),
        spaced(para("Mit freundlichen Grüßen"), 36.0),
        para("Vorname Nachname"),
    ];
    d.body = lines.into_iter().map(para_block).collect();
    german_a4(d)
}

/// A one-page German CV (Lebenslauf) in table-free tab layout.
pub fn resume() -> Document {
    let mut d = Document::new();
    let mut b: Vec<Block> = vec![
        Block::Para(styled("Lebenslauf", "Title")),
        Block::Para(para("Vorname Nachname · Musterstraße 1 · 12345 Musterstadt · 0123 456789 · name@beispiel.de")),
    ];
    for (head, items) in [
        ("Persönliche Daten", vec![("Geburtsdatum", "1. Januar 1990"), ("Geburtsort", "Musterstadt")]),
        ("Berufserfahrung", vec![("seit 03/2021", "Projektleitung, Beispiel GmbH, Musterstadt"), ("08/2016 – 02/2021", "Sachbearbeitung, Muster AG, Beispielstadt")]),
        ("Ausbildung", vec![("10/2012 – 07/2016", "Bachelor of Arts, Hochschule Musterstadt"), ("2012", "Abitur, Gymnasium Beispielstadt")]),
        ("Kenntnisse", vec![("Sprachen", "Deutsch (Muttersprache), Englisch (fließend)"), ("Software", "Feder Text, Feder Tabelle, Feder Folie")]),
    ] {
        b.push(Block::Para(styled(head, "Heading1")));
        for (when, what) in items {
            let mut p = para(when);
            p.props.tabs = Some(vec![TabStop { pos: 150.0, align: TabAlign::Left, leader: TabLeader::None }]);
            add(&mut p, &format!("\t{what}"), CharProps::default());
            b.push(Block::Para(p));
        }
    }
    b.push(Block::Para(spaced(para(""), 24.0)));
    b.push(Block::Para(para(&format!("Musterstadt, {}", german_date()))));
    d.body = b.into_iter().map(std::sync::Arc::new).collect();
    german_a4(d)
}

/// A report with a title and sections.
pub fn report() -> Document {
    let mut d = Document::new();
    let b: Vec<Block> = vec![
        Block::Para(styled("Titel des Berichts", "Title")),
        Block::Para(styled(&german_date(), "Subtitle")),
        Block::Para(styled("Zusammenfassung", "Heading1")),
        Block::Para(para("Fassen Sie die Ergebnisse in zwei oder drei Sätzen zusammen.")),
        Block::Para(styled("Ausgangslage", "Heading1")),
        Block::Para(para("Beschreiben Sie den Hintergrund und die Frage, die der Bericht beantwortet.")),
        Block::Para(styled("Ergebnisse", "Heading1")),
        Block::Para(styled("Erstes Ergebnis", "Heading2")),
        Block::Para(para("Erläutern Sie die Belege.")),
        Block::Para(styled("Empfehlungen", "Heading1")),
        Block::Para(para("Nennen Sie, was als Nächstes geschehen soll.")),
    ];
    d.body = b.into_iter().map(std::sync::Arc::new).collect();
    german_a4(d)
}

/// An invoice (Rechnung) with positions, net amount, 19 % VAT and the total.
pub fn invoice() -> Document {
    let mut d = Document::new();
    let mut b: Vec<Block> = Vec::new();
    let mut date = para(&format!("Rechnungsdatum: {}", german_date()));
    date.props.align = Some(Align::Right);
    for p in [
        spaced(para("Vorname Nachname · Musterstraße 1 · 12345 Musterstadt"), 0.0),
        spaced(para("Steuernummer 123/456/78901 · name@beispiel.de"), 36.0),
        spaced(para("Firma Beispiel GmbH"), 0.0),
        spaced(para("Beispielweg 5"), 0.0),
        spaced(para("54321 Beispielstadt"), 30.0),
        spaced(date, 0.0),
    ] {
        b.push(Block::Para(p));
    }
    let mut no = para("Rechnungsnummer: 2026-001");
    no.props.align = Some(Align::Right);
    b.push(Block::Para(spaced(no, 24.0)));
    b.push(Block::Para(styled("Rechnung", "Title")));
    b.push(Block::Para(para("Für meine Leistungen erlaube ich mir, Ihnen Folgendes zu berechnen:")));
    let rows = [
        ["Pos.", "Beschreibung", "Menge", "Einzelpreis", "Gesamt"],
        ["1", "Beratung (Stunden)", "4", "80,00 €", "320,00 €"],
        ["2", "Konzept und Ausarbeitung", "1", "450,00 €", "450,00 €"],
        ["", "Nettobetrag", "", "", "770,00 €"],
        ["", "zzgl. 19 % USt.", "", "", "146,30 €"],
        ["", "Rechnungsbetrag", "", "", "916,30 €"],
    ];
    let mut t = Table::new(rows.len(), 5, A4_TEXT_W);
    t.props.style = Some("GridTable4AccentBlue".into());
    for (r, row) in rows.iter().enumerate() {
        for (c, txt) in row.iter().enumerate() {
            if let Some(cell) = t.rows.get_mut(r).and_then(|x| x.cells.get_mut(c)) {
                let mut p = para(txt);
                if c >= 2 {
                    p.props.align = Some(Align::Right);
                }
                if r + 1 == rows.len() && !txt.is_empty() {
                    p = Paragraph::new();
                    add(&mut p, txt, bold());
                    if c >= 2 {
                        p.props.align = Some(Align::Right);
                    }
                }
                cell.blocks = vec![para_block(p)];
            }
        }
    }
    if let Some(r) = t.rows.first_mut() {
        r.props.header = true;
    }
    b.push(Block::Table(t));
    for p in [
        para(""),
        para("Bitte überweisen Sie den Rechnungsbetrag innerhalb von 14 Tagen auf das unten genannte Konto."),
        para("Bank: Musterbank · IBAN: DE00 0000 0000 0000 0000 00 · BIC: MUSTDEXXX"),
        para(""),
        para("Mit freundlichen Grüßen"),
        para("Vorname Nachname"),
    ] {
        b.push(Block::Para(p));
    }
    d.body = b.into_iter().map(std::sync::Arc::new).collect();
    german_a4(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_are_valid() {
        assert_eq!(sample_document().word_count(), 361);
        for d in [sample_document(), letter(), resume(), report(), invoice()] {
            assert!(d.word_count() > 5);
            let l = wordcraft_layout::layout(&d, &mut wordcraft_layout::LayoutCache::new(), &Default::default());
            assert!(!l.pages.is_empty());
        }
    }
}
