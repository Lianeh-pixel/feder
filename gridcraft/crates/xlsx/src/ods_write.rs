//! Saving an OpenDocument spreadsheet (ODF 1.3): values, formulas as OpenFormula with their
//! results, cell formatting, number formats, column widths, row heights and merges.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{Cursor, Write};

use gridcraft_core::{CellRef, Value};
use gridcraft_model::{Cell, Color, HAlign, PatternType, Sheet, Style, StyleId, Underline, VAlign, Workbook};

use crate::IoError;
use crate::xml::{esc, esc_attr};

const MIME: &str = "application/vnd.oasis.opendocument.spreadsheet";

const NS: &str = r#"xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:style="urn:oasis:names:tc:opendocument:xmlns:style:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:number="urn:oasis:names:tc:opendocument:xmlns:datastyle:1.0" xmlns:fo="urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0" xmlns:of="urn:oasis:names:tc:opendocument:xmlns:of:1.2" xmlns:meta="urn:oasis:names:tc:opendocument:xmlns:meta:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0""#;

/// What a number format shows, for the cell's value type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Number,
    Percent,
    Currency,
    Date,
    Time,
}

/// One token of a format code's first section.
enum Tok {
    Lit(String),
    Number { places: usize, grouping: bool },
    Part(&'static str, bool, Option<bool>), // element, long, textual
    AmPm,
    Percent,
}

/// Splits the first section of `code` into tokens and says what kind of value it formats.
fn tokens(code: &str) -> (Kind, Vec<Tok>) {
    let section = first_section(code);
    let chars: Vec<char> = section.chars().collect();
    let mut toks = Vec::new();
    let mut lit = String::new();
    let mut i = 0;
    let mut kind = Kind::Number;
    let mut seen_hour = false;
    let flush = |lit: &mut String, toks: &mut Vec<Tok>| {
        if !lit.is_empty() {
            toks.push(Tok::Lit(std::mem::take(lit)));
        }
    };
    while let Some(&c) = chars.get(i) {
        let run = |c: char| chars.iter().skip(i).take_while(|&&x| x.eq_ignore_ascii_case(&c)).count();
        match c {
            '"' => {
                i += 1;
                while let Some(&x) = chars.get(i) {
                    i += 1;
                    if x == '"' {
                        break;
                    }
                    lit.push(x);
                }
            }
            '\\' => {
                if let Some(&x) = chars.get(i + 1) {
                    lit.push(x);
                }
                i += 2;
            }
            '[' => {
                // [$€-407] currency, [Red] colour, [h] elapsed.
                let end = chars.iter().skip(i).position(|&x| x == ']').map_or(chars.len(), |p| p + i);
                let inner: String = chars.get(i + 1..end).map(|s| s.iter().collect()).unwrap_or_default();
                if let Some(sym) = inner.strip_prefix('$') {
                    let sym = sym.split('-').next().unwrap_or("");
                    if !sym.is_empty() {
                        lit.push_str(sym);
                        kind = Kind::Currency;
                    }
                }
                i = end + 1;
            }
            '_' | '*' => i += 2,
            '%' => {
                flush(&mut lit, &mut toks);
                toks.push(Tok::Percent);
                kind = Kind::Percent;
                i += 1;
            }
            '0' | '#' | '?' | ',' | '.' if matches!(c, '0' | '#' | '?') || chars.get(i + 1).is_some_and(|n| matches!(n, '0' | '#' | '?')) => {
                flush(&mut lit, &mut toks);
                let mut places = 0;
                let mut grouping = false;
                let mut after_point = false;
                while let Some(&x) = chars.get(i) {
                    match x {
                        '0' | '#' | '?' => {
                            if after_point {
                                places += 1;
                            }
                        }
                        ',' => grouping = true,
                        '.' if !after_point => after_point = true,
                        _ => break,
                    }
                    i += 1;
                }
                toks.push(Tok::Number { places, grouping });
            }
            'y' | 'Y' => {
                flush(&mut lit, &mut toks);
                let n = run(c);
                toks.push(Tok::Part("year", n > 2, None));
                kind = Kind::Date;
                i += n;
            }
            'd' | 'D' => {
                flush(&mut lit, &mut toks);
                let n = run(c);
                toks.push(if n >= 3 { Tok::Part("day-of-week", n > 3, None) } else { Tok::Part("day", n == 2, None) });
                kind = Kind::Date;
                i += n;
            }
            'h' | 'H' => {
                flush(&mut lit, &mut toks);
                let n = run(c);
                toks.push(Tok::Part("hours", n >= 2, None));
                if kind != Kind::Date {
                    kind = Kind::Time;
                }
                seen_hour = true;
                i += n;
            }
            's' | 'S' => {
                flush(&mut lit, &mut toks);
                let n = run(c);
                toks.push(Tok::Part("seconds", n >= 2, None));
                if kind != Kind::Date {
                    kind = Kind::Time;
                }
                i += n;
            }
            'm' | 'M' => {
                flush(&mut lit, &mut toks);
                let n = run(c);
                // Minutes right after hours or right before seconds.
                let next_s = chars.iter().skip(i + n).find(|x| x.is_ascii_alphabetic()).is_some_and(|x| x.eq_ignore_ascii_case(&'s'));
                if (seen_hour && n <= 2) || (next_s && n <= 2) {
                    toks.push(Tok::Part("minutes", n == 2, None));
                    if kind != Kind::Date {
                        kind = Kind::Time;
                    }
                } else {
                    toks.push(Tok::Part("month", n == 2 || n >= 4, Some(n >= 3)));
                    kind = Kind::Date;
                }
                seen_hour = false;
                i += n;
            }
            'A' | 'a' if chars.get(i..i + 5).is_some_and(|r| r.iter().collect::<String>().eq_ignore_ascii_case("AM/PM")) => {
                flush(&mut lit, &mut toks);
                toks.push(Tok::AmPm);
                i += 5;
            }
            '€' | '$' | '£' | '¥' => {
                lit.push(c);
                if kind == Kind::Number {
                    kind = Kind::Currency;
                }
                i += 1;
            }
            'E' | 'e' if chars.get(i + 1).is_some_and(|x| *x == '+' || *x == '-') => {
                lit.push_str(&chars.get(i..(i + 2).min(chars.len())).map(|s| s.iter().collect::<String>()).unwrap_or_default());
                i += 2;
            }
            'G' if chars.get(i..i + 7).is_some_and(|r| r.iter().collect::<String>() == "General") => {
                flush(&mut lit, &mut toks);
                i += 7;
            }
            '@' => i += 1,
            _ => {
                lit.push(c);
                i += 1;
            }
        }
    }
    flush(&mut lit, &mut toks);
    // A literal "€" inside quotes also makes it a currency format.
    if kind == Kind::Number && toks.iter().any(|t| matches!(t, Tok::Lit(s) if s.contains(['€', '$', '£', '¥']))) {
        kind = Kind::Currency;
    }
    (kind, toks)
}

fn first_section(code: &str) -> &str {
    let mut quoted = false;
    for (i, c) in code.char_indices() {
        match c {
            '"' => quoted = !quoted,
            ';' if !quoted => return code.get(..i).unwrap_or(code),
            _ => {}
        }
    }
    code
}

/// The data style element for `code`, named `name`; `None` for General or text formats.
fn data_style(name: &str, code: &str) -> Option<(Kind, String)> {
    if code.eq_ignore_ascii_case("general") || code == "@" || code.is_empty() {
        return None;
    }
    let (kind, toks) = tokens(code);
    if toks.is_empty() {
        return None;
    }
    let el = match kind {
        Kind::Number => "number-style",
        Kind::Percent => "percentage-style",
        Kind::Currency => "currency-style",
        Kind::Date => "date-style",
        Kind::Time => "time-style",
    };
    let mut x = format!(r#"<number:{el} style:name="{name}">"#);
    for t in &toks {
        match t {
            Tok::Lit(s) => {
                let sym: String = s.chars().filter(|c| matches!(c, '€' | '$' | '£' | '¥')).collect();
                let rest: String = s.chars().filter(|c| !matches!(c, '€' | '$' | '£' | '¥')).collect();
                if kind == Kind::Currency && !sym.is_empty() {
                    if !rest.is_empty() && s.starts_with(rest.as_str()) {
                        let _ = write!(x, "<number:text>{}</number:text>", esc(&rest));
                    }
                    let _ = write!(x, "<number:currency-symbol>{}</number:currency-symbol>", esc(&sym));
                    if !rest.is_empty() && !s.starts_with(rest.as_str()) {
                        let _ = write!(x, "<number:text>{}</number:text>", esc(&rest));
                    }
                } else {
                    let _ = write!(x, "<number:text>{}</number:text>", esc(s));
                }
            }
            Tok::Number { places, grouping } => {
                let _ = write!(
                    x,
                    r#"<number:number number:decimal-places="{places}" number:min-decimal-places="{places}" number:min-integer-digits="1"{}/>"#,
                    if *grouping { r#" number:grouping="true""# } else { "" }
                );
            }
            Tok::Part(el, long, textual) => {
                let _ = write!(
                    x,
                    r#"<number:{el}{}{}/>"#,
                    if *long { r#" number:style="long""# } else { "" },
                    if *textual == Some(true) { r#" number:textual="true""# } else { "" }
                );
            }
            Tok::AmPm => x.push_str("<number:am-pm/>"),
            Tok::Percent => x.push_str("<number:text>%</number:text>"),
        }
    }
    let _ = write!(x, "</number:{el}>");
    Some((kind, x))
}

fn rgb(c: &Color) -> Option<String> {
    match c {
        Color::Rgb(v) => Some(format!("#{:06x}", v & 0xFF_FFFF)),
        _ => None,
    }
}

fn length(px: f32) -> String {
    format!("{:.3}cm", px.max(0.0) * 2.54 / 96.0)
}

/// The automatic cell style for a model style.
fn cell_style(name: &str, data: Option<&str>, s: &Style, default: &Style) -> String {
    let mut x = format!(r#"<style:style style:name="{name}" style:family="table-cell" style:parent-style-name="Default""#);
    if let Some(d) = data {
        let _ = write!(x, r#" style:data-style-name="{d}""#);
    }
    x.push('>');
    let mut cell = String::new();
    if s.fill.pattern == PatternType::Solid
        && let Some(c) = rgb(&s.fill.fg)
    {
        let _ = write!(cell, r#" fo:background-color="{c}""#);
    }
    if s.align.wrap {
        cell.push_str(r#" fo:wrap-option="wrap""#);
    }
    match s.align.v {
        VAlign::Top => cell.push_str(r#" style:vertical-align="top""#),
        VAlign::Center => cell.push_str(r#" style:vertical-align="middle""#),
        _ => {}
    }
    if !cell.is_empty() {
        let _ = write!(x, "<style:table-cell-properties{cell}/>");
    }
    let align = match s.align.h {
        HAlign::Left => Some("start"),
        HAlign::Center | HAlign::CenterAcross => Some("center"),
        HAlign::Right => Some("end"),
        HAlign::Justify => Some("justify"),
        _ => None,
    };
    if let Some(a) = align {
        let _ = write!(x, r#"<style:paragraph-properties fo:text-align="{a}"/>"#);
    }
    let mut text = String::new();
    if s.font.bold {
        text.push_str(r#" fo:font-weight="bold""#);
    }
    if s.font.italic {
        text.push_str(r#" fo:font-style="italic""#);
    }
    if s.font.underline != Underline::None {
        text.push_str(r#" style:text-underline-style="solid" style:text-underline-width="auto" style:text-underline-color="font-color""#);
    }
    if s.font.strike {
        text.push_str(r#" style:text-line-through-style="solid""#);
    }
    if let Some(c) = rgb(&s.font.color) {
        let _ = write!(text, r#" fo:color="{c}""#);
    }
    if (s.font.size - default.font.size).abs() > 0.01 && s.font.size.is_finite() {
        let _ = write!(text, r#" fo:font-size="{}pt""#, s.font.size);
    }
    if !s.font.minor && s.font.name != default.font.name && !s.font.name.is_empty() {
        let _ = write!(text, r#" fo:font-family="{}""#, esc_attr(&s.font.name));
    }
    if !text.is_empty() {
        let _ = write!(x, "<style:text-properties{text}/>");
    }
    x.push_str("</style:style>");
    x
}

/// An ISO date-time for a serial day number (1900 date system).
fn iso_date(serial: f64) -> Option<String> {
    if !serial.is_finite() || !(0.0..3_000_000.0).contains(&serial) {
        return None;
    }
    let mut day = serial.floor() as i64;
    // The 1900 system counts a 29 February 1900 that did not happen.
    if day < 61 {
        day += 1;
    }
    let (y, m, d) = gridcraft_core::date::civil_from_days(day - 25_569);
    let secs = ((serial - serial.floor()) * 86_400.0).round() as i64;
    let (hh, mm, ss) = (secs / 3600 % 24, secs / 60 % 60, secs % 60);
    Some(if secs == 0 { format!("{y:04}-{m:02}-{d:02}") } else { format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}") })
}

/// An ISO duration for a fraction of days.
fn iso_duration(days: f64) -> Option<String> {
    if !days.is_finite() || days.abs() > 1e7 {
        return None;
    }
    let total = (days.abs() * 86_400.0).round() as i64;
    let sign = if days < 0.0 { "-" } else { "" };
    Some(format!("{sign}PT{}H{:02}M{:02}S", total / 3600, total / 60 % 60, total % 60))
}

fn number(n: f64) -> String {
    let s = format!("{n}");
    if s == "-0" { "0".into() } else { s }
}

struct Styles {
    /// Model style → (automatic style name, value kind).
    names: BTreeMap<StyleId, (String, Option<Kind>)>,
    xml: String,
}

fn collect_styles(wb: &Workbook) -> Styles {
    let default = wb.styles.get(StyleId::DEFAULT).clone();
    let mut names = BTreeMap::new();
    let mut xml = String::new();
    let mut used: Vec<StyleId> = Vec::new();
    for sh in &wb.sheets {
        for (_, cell) in sh.cells.iter() {
            if cell.style != StyleId::DEFAULT && !used.contains(&cell.style) {
                used.push(cell.style);
            }
            if used.len() > 60_000 {
                break;
            }
        }
    }
    used.sort();
    for (n, id) in used.into_iter().enumerate() {
        let st = wb.styles.get(id);
        let data = data_style(&format!("N{n}"), st.num_fmt.as_str());
        if let Some((_, x)) = &data {
            xml.push_str(x);
        }
        let name = format!("ce{n}");
        let dn = format!("N{n}");
        xml.push_str(&cell_style(&name, data.as_ref().map(|_| dn.as_str()), st, &default));
        names.insert(id, (name, data.map(|(k, _)| k)));
    }
    Styles { names, xml }
}

fn write_cell(x: &mut String, cell: Option<&Cell>, styles: &Styles, repeat: u32, span: Option<(u32, u32)>) {
    x.push_str("<table:table-cell");
    if repeat > 1 {
        let _ = write!(x, r#" table:number-columns-repeated="{repeat}""#);
    }
    if let Some((cols, rows)) = span {
        let _ = write!(x, r#" table:number-columns-spanned="{cols}" table:number-rows-spanned="{rows}""#);
    }
    let Some(cell) = cell else {
        x.push_str("/>");
        return;
    };
    let (style, kind) = match styles.names.get(&cell.style) {
        Some((n, k)) => (Some(n.as_str()), *k),
        None => (None, None),
    };
    if let Some(s) = style {
        let _ = write!(x, r#" table:style-name="{s}""#);
    }
    if let Some(f) = &cell.formula {
        let _ = write!(x, r#" table:formula="{}""#, esc_attr(&crate::ods_formula::to_ods(&f.text)));
    }
    let text = match &cell.value {
        Value::Number(n) => {
            let n = *n;
            match kind {
                Some(Kind::Date) if iso_date(n).is_some() => {
                    let _ = write!(x, r#" office:value-type="date" office:date-value="{}""#, iso_date(n).unwrap_or_default());
                }
                Some(Kind::Time) if iso_duration(n).is_some() => {
                    let _ = write!(x, r#" office:value-type="time" office:time-value="{}""#, iso_duration(n).unwrap_or_default());
                }
                Some(Kind::Percent) => {
                    let _ = write!(x, r#" office:value-type="percentage" office:value="{}""#, number(n));
                }
                Some(Kind::Currency) => {
                    let _ = write!(x, r#" office:value-type="currency" office:currency="EUR" office:value="{}""#, number(n));
                }
                _ => {
                    let _ = write!(x, r#" office:value-type="float" office:value="{}""#, number(n));
                }
            }
            Some(number(n))
        }
        Value::Text(s) => {
            x.push_str(r#" office:value-type="string""#);
            Some(s.to_string())
        }
        Value::Bool(b) => {
            let _ = write!(x, r#" office:value-type="boolean" office:boolean-value="{b}""#);
            Some(if *b { "WAHR".into() } else { "FALSCH".into() })
        }
        Value::Error(e) => {
            x.push_str(r#" office:value-type="string" calcext:value-type="error""#);
            Some(e.to_string())
        }
        Value::Empty | Value::Array(_) => None,
    };
    match text {
        Some(t) => {
            x.push('>');
            for (i, line) in t.split('\n').enumerate() {
                if i > 0 || !line.is_empty() || t.is_empty() {
                    let _ = write!(x, "<text:p>{}</text:p>", esc(line));
                }
            }
            x.push_str("</table:table-cell>");
        }
        None => x.push_str("/>"),
    }
}

fn write_sheet(x: &mut String, sh: &Sheet, styles: &Styles, col_styles: &mut BTreeMap<u32, String>, row_styles: &mut BTreeMap<u32, String>) {
    let _ = write!(x, r#"<table:table table:name="{}">"#, esc_attr(&sh.name));
    let used = sh.cells.used_range();
    let (max_row, max_col) = used.map_or((0, 0), |r| (r.end.row, r.end.col));
    let max_col_w = sh.cols.keys().next_back().copied().unwrap_or(0).max(max_col).min(16_383);
    // Columns
    let mut c = 0;
    while c <= max_col_w {
        let w = sh.cols.get(&c).and_then(|i| i.size);
        let mut n = 1;
        while c + n <= max_col_w && sh.cols.get(&(c + n)).and_then(|i| i.size) == w {
            n += 1;
        }
        let w_px = w.unwrap_or(sh.default_col_width);
        let key = (w_px * 100.0).round() as u32;
        let next = col_styles.len();
        let name = col_styles.entry(key).or_insert_with(|| format!("co{next}")).clone();
        let _ = write!(x, r#"<table:table-column table:style-name="{name}""#);
        if n > 1 {
            let _ = write!(x, r#" table:number-columns-repeated="{n}""#);
        }
        x.push_str(r#" table:default-cell-style-name="Default"/>"#);
        c += n;
    }
    // Merges: anchor → span; covered cells.
    let mut spans: BTreeMap<CellRef, (u32, u32)> = BTreeMap::new();
    let covered = |r: u32, c: u32| sh.merges.iter().any(|m| m.contains(CellRef::new(r, c)) && !(m.start.row == r && m.start.col == c));
    for m in &sh.merges {
        spans.insert(m.start, (m.end.col.saturating_sub(m.start.col) + 1, m.end.row.saturating_sub(m.start.row) + 1));
    }
    let merge_rows = sh.merges.iter().map(|m| m.end.row).max().unwrap_or(0);
    let last_row = if used.is_some() { max_row.max(merge_rows) } else { 0 };
    for r in 0..=last_row {
        let h = sh.rows.get(&r).and_then(|i| i.size);
        let _ = write!(x, "<table:table-row");
        if let Some(h) = h {
            let key = (h * 100.0).round() as u32;
            let next = row_styles.len();
            let name = row_styles.entry(key).or_insert_with(|| format!("ro{next}")).clone();
            let _ = write!(x, r#" table:style-name="{name}""#);
        }
        x.push('>');
        let mut c = 0;
        let row_end = max_col.max(sh.merges.iter().filter(|m| m.start.row <= r && m.end.row >= r).map(|m| m.end.col).max().unwrap_or(0));
        let mut empty = 0u32;
        let mut wrote = false;
        while c <= row_end {
            let at = CellRef::new(r, c);
            let cell = sh.cells.get(at);
            if covered(r, c) {
                if empty > 0 {
                    write_cell(x, None, styles, empty, None);
                    empty = 0;
                }
                x.push_str("<table:covered-table-cell/>");
                wrote = true;
            } else if cell.is_none() && !spans.contains_key(&at) {
                empty += 1;
            } else {
                if empty > 0 {
                    write_cell(x, None, styles, empty, None);
                    empty = 0;
                }
                write_cell(x, cell, styles, 1, spans.get(&at).copied());
                wrote = true;
            }
            c += 1;
        }
        if empty > 0 && wrote {
            write_cell(x, None, styles, empty, None);
        } else if !wrote {
            write_cell(x, None, styles, empty.max(1), None);
        }
        x.push_str("</table:table-row>");
    }
    x.push_str("</table:table>");
}

/// Encodes `wb` as an OpenDocument spreadsheet.
pub fn write_ods(wb: &Workbook) -> Result<Vec<u8>, IoError> {
    let styles = collect_styles(wb);
    let mut col_styles = BTreeMap::new();
    let mut row_styles = BTreeMap::new();
    let mut body = String::new();
    for sh in &wb.sheets {
        write_sheet(&mut body, sh, &styles, &mut col_styles, &mut row_styles);
    }
    let mut auto = String::new();
    for (key, name) in &col_styles {
        let _ = write!(
            auto,
            r#"<style:style style:name="{name}" style:family="table-column"><style:table-column-properties fo:break-before="auto" style:column-width="{}"/></style:style>"#,
            length(*key as f32 / 100.0)
        );
    }
    for (key, name) in &row_styles {
        let _ = write!(
            auto,
            r#"<style:style style:name="{name}" style:family="table-row"><style:table-row-properties style:row-height="{}" fo:break-before="auto" style:use-optimal-row-height="false"/></style:style>"#,
            length(*key as f32 / 100.0)
        );
    }
    auto.push_str(&styles.xml);
    let content = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><office:document-content {NS} xmlns:calcext="urn:org:documentfoundation:names:experimental:calc:xmlns:calcext:1.0" office:version="1.3"><office:automatic-styles>{auto}</office:automatic-styles><office:body><office:spreadsheet>{body}</office:spreadsheet></office:body></office:document-content>"#
    );
    let default = wb.styles.get(StyleId::DEFAULT);
    let styles_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><office:document-styles {NS} office:version="1.3"><office:styles><style:default-style style:family="table-cell"><style:text-properties fo:font-size="{}pt"/></style:default-style><style:style style:name="Default" style:family="table-cell"/></office:styles></office:document-styles>"#,
        default.font.size
    );
    let meta = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><office:document-meta {NS} office:version="1.3"><office:meta><meta:generator>Feder Tabelle</meta:generator></office:meta></office:document-meta>"#
    );
    let manifest = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><manifest:manifest xmlns:manifest="urn:oasis:names:tc:opendocument:xmlns:manifest:1.0" manifest:version="1.3"><manifest:file-entry manifest:full-path="/" manifest:version="1.3" manifest:media-type="{MIME}"/><manifest:file-entry manifest:full-path="content.xml" manifest:media-type="text/xml"/><manifest:file-entry manifest:full-path="styles.xml" manifest:media-type="text/xml"/><manifest:file-entry manifest:full-path="meta.xml" manifest:media-type="text/xml"/></manifest:manifest>"#
    );
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let stored = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let deflated = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let io = |e: std::io::Error| IoError::Format(e.to_string());
    let z = |e: zip::result::ZipError| IoError::Format(e.to_string());
    zip.start_file("mimetype", stored).map_err(z)?;
    zip.write_all(MIME.as_bytes()).map_err(io)?;
    for (name, data) in [("content.xml", &content), ("styles.xml", &styles_xml), ("meta.xml", &meta), ("META-INF/manifest.xml", &manifest)] {
        zip.start_file(name, deflated).map_err(z)?;
        zip.write_all(data.as_bytes()).map_err(io)?;
    }
    Ok(zip.finish().map_err(z)?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(code: &str) -> Option<Kind> {
        data_style("N", code).map(|(k, _)| k)
    }

    #[test]
    fn format_codes_pick_the_value_type() {
        assert_eq!(kind("General"), None);
        assert_eq!(kind("0.00"), Some(Kind::Number));
        assert_eq!(kind("0.0%"), Some(Kind::Percent));
        assert_eq!(kind("#,##0.00 \"€\""), Some(Kind::Currency));
        assert_eq!(kind("dd.mm.yyyy"), Some(Kind::Date));
        assert_eq!(kind("hh:mm"), Some(Kind::Time));
        assert_eq!(kind("[$€-407] #,##0.00"), Some(Kind::Currency));
    }

    #[test]
    fn dates_and_times_are_iso() {
        assert_eq!(iso_date(45_000.0).as_deref(), Some("2023-03-15"));
        assert_eq!(iso_date(45_000.5).as_deref(), Some("2023-03-15T12:00:00"));
        assert_eq!(iso_duration(0.5).as_deref(), Some("PT12H00M00S"));
        assert_eq!(iso_date(f64::NAN), None);
    }

    #[test]
    fn hostile_codes_do_not_panic() {
        for code in ["[", "\"", "\\", "[$", "AM/P", "E+", "mmmmmmmm", ";;;", "€€€", "0.0.0.0", "\u{1F600}m"] {
            let _ = data_style("N", code);
        }
    }
}
