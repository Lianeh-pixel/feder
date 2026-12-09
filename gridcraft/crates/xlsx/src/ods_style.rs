//! Cell formatting, number formats, column widths and row heights of an ODS file (ODF 1.3
//! Part 3, sections 16 and 20), read from `content.xml` and `styles.xml` for the cell data
//! `craft-ods` reads. Only what the model has a place for is kept.

use std::collections::HashMap;

use gridcraft_model::{Color, HAlign, NumFmt, PatternType, StyleId, Underline, VAlign, Workbook};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

/// Most styles, columns or row runs kept from one file.
const MAX_ITEMS: usize = 100_000;
/// Deepest `style:parent-style-name` chain followed.
const MAX_CHAIN: usize = 16;

#[derive(Clone, Debug, Default)]
pub(crate) struct CellStyle {
    parent: Option<String>,
    data_style: Option<String>,
    bold: Option<bool>,
    italic: Option<bool>,
    underline: Option<bool>,
    strike: Option<bool>,
    color: Option<u32>,
    background: Option<u32>,
    size: Option<f32>,
    font: Option<String>,
    halign: Option<HAlign>,
    valign: Option<VAlign>,
    wrap: Option<bool>,
}

/// A run of `table:table-column` elements.
#[derive(Clone, Debug)]
pub(crate) struct ColumnRun {
    pub start: u32,
    pub count: u32,
    pub style: Option<String>,
    pub default_cell: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct TableLayout {
    pub columns: Vec<ColumnRun>,
    /// (first row, rows, row style)
    pub rows: Vec<(u32, u32, String)>,
}

/// A number format being read: its code so far and its `style:map` to the positive section.
#[derive(Clone, Debug, Default)]
struct DataStyle {
    code: String,
    percent: bool,
    color: Option<u32>,
    positive: Option<String>,
}

#[derive(Default)]
pub(crate) struct OdsStyles {
    cell: HashMap<String, CellStyle>,
    data: HashMap<String, DataStyle>,
    col_width: HashMap<String, f32>,
    row_height: HashMap<String, f32>,
    pub tables: Vec<TableLayout>,
    ids: HashMap<String, StyleId>,
}

fn local(name: &[u8]) -> String {
    let name = String::from_utf8_lossy(name);
    match name.rsplit_once(':') {
        Some((_, l)) => l.to_string(),
        None => name.into_owned(),
    }
}

fn attrs(e: &BytesStart<'_>) -> Vec<(String, String)> {
    e.attributes()
        .with_checks(false)
        .flatten()
        .map(|a| {
            let k = String::from_utf8_lossy(a.key.as_ref()).into_owned();
            let v = match a.normalized_value(quick_xml::XmlVersion::Explicit1_0) {
                Ok(v) => v.into_owned(),
                Err(_) => String::from_utf8_lossy(&a.value).into_owned(),
            };
            (k, v)
        })
        .collect()
}

fn get<'a>(a: &'a [(String, String)], key: &str) -> Option<&'a str> {
    a.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

/// `#rrggbb` → 0xRRGGBB.
fn hex(s: &str) -> Option<u32> {
    let h = s.trim().strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    u32::from_str_radix(h, 16).ok()
}

/// An ODF length (`2.258cm`, `0.889in`, `64pt`, `20mm`) in pixels at 96 dpi.
fn length_px(s: &str) -> Option<f32> {
    let s = s.trim();
    let split = s.find(|c: char| c.is_ascii_alphabetic())?;
    let n: f32 = s.get(..split)?.trim().parse().ok()?;
    let px = match s.get(split..)? {
        "cm" => n * 96.0 / 2.54,
        "mm" => n * 96.0 / 25.4,
        "in" => n * 96.0,
        "pt" => n * 96.0 / 72.0,
        "pc" => n * 16.0,
        "px" => n,
        _ => return None,
    };
    (px.is_finite() && px >= 0.0).then_some(px.min(10_000.0))
}

fn quote(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    format!("\"{}\"", text.replace('"', ""))
}

impl OdsStyles {
    /// Reads `content.xml` and, when present, `styles.xml`. Unreadable markup keeps what was
    /// read before it: formatting is never a reason to refuse a file `craft-ods` read.
    pub(crate) fn read(content: &[u8], styles: Option<&[u8]>) -> OdsStyles {
        let mut out = OdsStyles::default();
        if let Some(s) = styles {
            out.scan(s, false);
        }
        out.scan(content, true);
        out
    }

    fn full(&self) -> bool {
        self.cell.len() + self.data.len() + self.col_width.len() + self.row_height.len() > MAX_ITEMS
    }

    // One pass over the events, as the ODS styles and tables nest; split, it would need the same state passed around.
    #[allow(clippy::cognitive_complexity)]
    fn scan(&mut self, xml: &[u8], body: bool) {
        let mut reader = Reader::from_reader(xml);
        let mut buf = Vec::new();
        // The style or data style being read.
        let mut cur_style: Option<(String, String)> = None; // (family, name)
        let mut cur_data: Option<String> = None;
        let mut data_text: Option<String> = None; // inside number:text or currency-symbol
        let mut data_text_kind = String::new();
        let mut in_table = false;
        let mut row = 0u32;
        let mut col = 0u32;
        while let Ok(ev) = reader.read_event_into(&mut buf) {
            let (start, empty) = match &ev {
                Event::Start(e) => (Some(e.clone()), false),
                Event::Empty(e) => (Some(e.clone()), true),
                _ => (None, false),
            };
            if let Some(e) = start {
                let name = local(e.name().as_ref());
                let a = attrs(&e);
                match name.as_str() {
                    "style" if !self.full() => {
                        let family = get(&a, "style:family").unwrap_or_default().to_string();
                        let sname = get(&a, "style:name").unwrap_or_default().to_string();
                        if family == "table-cell" && body {
                            let st = CellStyle {
                                parent: get(&a, "style:parent-style-name").filter(|p| *p != "Default").map(str::to_string),
                                data_style: get(&a, "style:data-style-name").map(str::to_string),
                                ..CellStyle::default()
                            };
                            self.cell.insert(sname.clone(), st);
                        }
                        if !empty {
                            cur_style = Some((family, sname));
                        }
                    }
                    "table-cell-properties" | "text-properties" | "paragraph-properties" | "table-column-properties" | "table-row-properties" => {
                        if let Some(dn) = &cur_data {
                            if name == "text-properties"
                                && let Some(c) = get(&a, "fo:color").and_then(hex)
                                && let Some(d) = self.data.get_mut(dn)
                            {
                                d.color = Some(c);
                            }
                        } else if let Some((family, sname)) = &cur_style {
                            self.properties(family, sname, &name, &a);
                        }
                    }
                    "number-style" | "currency-style" | "percentage-style" | "date-style" | "time-style" | "boolean-style" | "text-style" => {
                        if let Some(n) = get(&a, "style:name")
                            && !self.full()
                        {
                            self.data.insert(n.to_string(), DataStyle { percent: name == "percentage-style", ..DataStyle::default() });
                            if !empty {
                                cur_data = Some(n.to_string());
                            }
                        }
                    }
                    _ if cur_data.is_some() => {
                        let Some(d) = cur_data.as_ref().and_then(|n| self.data.get_mut(n)) else {
                            buf.clear();
                            continue;
                        };
                        let long = get(&a, "number:style") == Some("long");
                        match name.as_str() {
                            "number" => {
                                let places = get(&a, "number:decimal-places").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0).min(30);
                                let grouping = get(&a, "number:grouping") == Some("true");
                                d.code.push_str(if grouping { "#,##0" } else { "0" });
                                if places > 0 {
                                    d.code.push('.');
                                    d.code.push_str(&"0".repeat(places));
                                }
                            }
                            "scientific-number" => {
                                let places = get(&a, "number:decimal-places").and_then(|v| v.parse::<usize>().ok()).unwrap_or(2).min(30);
                                d.code.push_str("0.");
                                d.code.push_str(&"0".repeat(places));
                                d.code.push_str("E+00");
                            }
                            "fraction" => d.code.push_str("# ?/?"),
                            "day" => d.code.push_str(if long { "dd" } else { "d" }),
                            "month" => {
                                let textual = get(&a, "number:textual") == Some("true");
                                d.code.push_str(match (textual, long) {
                                    (true, true) => "mmmm",
                                    (true, false) => "mmm",
                                    (false, true) => "mm",
                                    (false, false) => "m",
                                });
                            }
                            "year" => d.code.push_str(if long { "yyyy" } else { "yy" }),
                            "day-of-week" => d.code.push_str(if long { "dddd" } else { "ddd" }),
                            "hours" => d.code.push_str(if long { "hh" } else { "h" }),
                            "minutes" => d.code.push_str(if long { "mm" } else { "m" }),
                            "seconds" => d.code.push_str(if long { "ss" } else { "s" }),
                            "am-pm" => d.code.push_str("AM/PM"),
                            "boolean" => d.code.push_str("\"WAHR\";\"WAHR\";\"FALSCH\""),
                            "text-content" => d.code.push('@'),
                            "text" | "currency-symbol" if !empty => {
                                data_text = Some(String::new());
                                data_text_kind = name.clone();
                            }
                            "map" => {
                                if get(&a, "style:condition").is_some_and(|c| c.contains(">=0") || c.contains(">0"))
                                    && let Some(p) = get(&a, "style:apply-style-name")
                                {
                                    d.positive = Some(p.to_string());
                                }
                            }
                            _ => {}
                        }
                    }
                    "table" if body => {
                        in_table = true;
                        row = 0;
                        col = 0;
                        self.tables.push(TableLayout::default());
                    }
                    "table-column" if in_table => {
                        let count = get(&a, "table:number-columns-repeated").and_then(|v| v.parse::<u32>().ok()).unwrap_or(1).clamp(1, 16_384);
                        if let Some(t) = self.tables.last_mut()
                            && t.columns.len() < MAX_ITEMS
                            && col < 16_384
                        {
                            t.columns.push(ColumnRun {
                                start: col,
                                count,
                                style: get(&a, "table:style-name").map(str::to_string),
                                default_cell: get(&a, "table:default-cell-style-name").filter(|s| *s != "Default").map(str::to_string),
                            });
                        }
                        col = col.saturating_add(count);
                    }
                    "table-row" if in_table => {
                        let count = get(&a, "table:number-rows-repeated").and_then(|v| v.parse::<u32>().ok()).unwrap_or(1).clamp(1, 1 << 20);
                        if let Some(s) = get(&a, "table:style-name")
                            && let Some(t) = self.tables.last_mut()
                            && t.rows.len() < MAX_ITEMS
                            && row < (1 << 20)
                        {
                            t.rows.push((row, count, s.to_string()));
                        }
                        row = row.saturating_add(count);
                    }
                    _ => {}
                }
                buf.clear();
                continue;
            }
            match ev {
                Event::Text(t) => {
                    if let Some(txt) = data_text.as_mut() {
                        txt.push_str(&String::from_utf8_lossy(&t));
                    }
                }
                Event::GeneralRef(r) => {
                    if let Some(txt) = data_text.as_mut() {
                        match r.resolve_char_ref() {
                            Ok(Some(c)) => txt.push(c),
                            _ => match String::from_utf8_lossy(&r).as_ref() {
                                "amp" => txt.push('&'),
                                "lt" => txt.push('<'),
                                "gt" => txt.push('>'),
                                "quot" => txt.push('"'),
                                "apos" => txt.push('\''),
                                _ => {}
                            },
                        }
                    }
                }
                Event::End(e) => {
                    let name = local(e.name().as_ref());
                    match name.as_str() {
                        "style" => cur_style = None,
                        "number-style" | "currency-style" | "percentage-style" | "date-style" | "time-style" | "boolean-style" | "text-style" => {
                            cur_data = None
                        }
                        "text" | "currency-symbol" if data_text.is_some() && name == data_text_kind => {
                            if let Some(txt) = data_text.take()
                                && let Some(d) = cur_data.as_ref().and_then(|n| self.data.get_mut(n))
                            {
                                if d.percent && txt.trim() == "%" {
                                    d.code.push('%');
                                } else {
                                    d.code.push_str(&quote(&txt));
                                }
                            }
                        }
                        "table" => in_table = false,
                        _ => {}
                    }
                }
                Event::Eof => break,
                _ => {}
            }
            buf.clear();
        }
    }

    fn properties(&mut self, family: &str, name: &str, element: &str, a: &[(String, String)]) {
        match (family, element) {
            ("table-column", "table-column-properties") => {
                if let Some(w) = get(a, "style:column-width").and_then(length_px) {
                    self.col_width.insert(name.to_string(), w);
                }
            }
            ("table-row", "table-row-properties") => {
                if get(a, "style:use-optimal-row-height") != Some("true")
                    && let Some(h) = get(a, "style:row-height").and_then(length_px)
                {
                    self.row_height.insert(name.to_string(), h);
                }
            }
            ("table-cell", _) => {
                let Some(st) = self.cell.get_mut(name) else { return };
                match element {
                    "text-properties" => {
                        if let Some(w) = get(a, "fo:font-weight") {
                            st.bold = Some(w == "bold" || w.parse::<u32>().is_ok_and(|n| n >= 600));
                        }
                        if let Some(s) = get(a, "fo:font-style") {
                            st.italic = Some(s == "italic" || s == "oblique");
                        }
                        if let Some(u) = get(a, "style:text-underline-style") {
                            st.underline = Some(u != "none");
                        }
                        if let Some(u) = get(a, "style:text-line-through-style") {
                            st.strike = Some(u != "none");
                        }
                        if let Some(c) = get(a, "fo:color").and_then(hex) {
                            st.color = Some(c);
                        }
                        if let Some(sz) = get(a, "fo:font-size").and_then(|s| s.strip_suffix("pt")).and_then(|s| s.trim().parse::<f32>().ok())
                            && (1.0..=409.0).contains(&sz)
                        {
                            st.size = Some(sz);
                        }
                        if let Some(f) = get(a, "style:font-name").or_else(|| get(a, "fo:font-family")) {
                            let f = f.trim_matches('\'').trim();
                            if !f.is_empty() {
                                st.font = Some(f.chars().take(64).collect());
                            }
                        }
                    }
                    "table-cell-properties" => {
                        if let Some(bg) = get(a, "fo:background-color") {
                            st.background = hex(bg);
                        }
                        if let Some(w) = get(a, "fo:wrap-option") {
                            st.wrap = Some(w == "wrap");
                        }
                        if let Some(v) = get(a, "style:vertical-align") {
                            st.valign = match v {
                                "top" => Some(VAlign::Top),
                                "middle" => Some(VAlign::Center),
                                "bottom" => Some(VAlign::Bottom),
                                _ => None,
                            };
                        }
                    }
                    "paragraph-properties" => {
                        if let Some(al) = get(a, "fo:text-align") {
                            st.halign = match al {
                                "start" | "left" => Some(HAlign::Left),
                                "center" => Some(HAlign::Center),
                                "end" | "right" => Some(HAlign::Right),
                                "justify" => Some(HAlign::Justify),
                                _ => None,
                            };
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// The format code a data style stands for, `None` for none or an empty one.
    fn code(&self, name: &str) -> Option<String> {
        let d = self.data.get(name)?;
        let section = |d: &DataStyle| {
            let mut c = d.code.clone();
            if d.color == Some(0xFF0000) {
                c.insert_str(0, "[Red]");
            }
            c
        };
        let own = section(d);
        let code = match d.positive.as_deref().and_then(|p| self.data.get(p)) {
            Some(pos) if !pos.code.is_empty() => format!("{};{}", section(pos), own),
            _ => own,
        };
        (!code.is_empty()).then_some(code)
    }

    /// The model style for an ODS cell style name, made once per name.
    pub(crate) fn style_id(&mut self, wb: &mut Workbook, name: &str) -> Option<StyleId> {
        if let Some(id) = self.ids.get(name) {
            return Some(*id);
        }
        // Merge the chain, nearest first.
        let mut chain = Vec::new();
        let mut cur = Some(name.to_string());
        while let Some(n) = cur {
            if chain.len() >= MAX_CHAIN {
                break;
            }
            let Some(st) = self.cell.get(&n) else { break };
            chain.push(st.clone());
            cur = st.parent.clone().filter(|p| *p != n);
        }
        if chain.is_empty() {
            return None;
        }
        let mut m = CellStyle::default();
        for st in chain.iter().rev() {
            macro_rules! over {
                ($($f:ident),*) => { $( if st.$f.is_some() { m.$f = st.$f.clone(); } )* };
            }
            over!(data_style, bold, italic, underline, strike, color, background, size, font, halign, valign, wrap);
        }
        let code = m.data_style.as_deref().and_then(|d| self.code(d));
        let id = wb.styles.derive(StyleId::DEFAULT, |s| {
            if let Some(b) = m.bold {
                s.font.bold = b;
            }
            if let Some(i) = m.italic {
                s.font.italic = i;
            }
            if let Some(u) = m.underline {
                s.font.underline = if u { Underline::Single } else { Underline::None };
            }
            if let Some(x) = m.strike {
                s.font.strike = x;
            }
            if let Some(c) = m.color {
                s.font.color = Color::Rgb(c);
            }
            if let Some(sz) = m.size {
                s.font.size = sz;
            }
            if let Some(f) = &m.font {
                s.font.name = f.clone();
                s.font.minor = false;
            }
            if let Some(bg) = m.background {
                s.fill.pattern = PatternType::Solid;
                s.fill.fg = Color::Rgb(bg);
            }
            if let Some(h) = m.halign {
                s.align.h = h;
            }
            if let Some(v) = m.valign {
                s.align.v = v;
            }
            if let Some(w) = m.wrap {
                s.align.wrap = w;
            }
            if let Some(c) = &code {
                s.num_fmt = NumFmt::new(c);
            }
        });
        self.ids.insert(name.to_string(), id);
        Some(id)
    }

    /// Whether a cell style names a number format.
    pub(crate) fn has_format(&self, name: &str) -> bool {
        let mut cur = Some(name.to_string());
        let mut n = 0;
        while let Some(s) = cur {
            n += 1;
            if n > MAX_CHAIN {
                return false;
            }
            let Some(st) = self.cell.get(&s) else { return false };
            if st.data_style.as_deref().is_some_and(|d| self.code(d).is_some()) {
                return true;
            }
            cur = st.parent.clone();
        }
        false
    }

    pub(crate) fn col_width(&self, style: &str) -> Option<f32> {
        self.col_width.get(style).copied()
    }

    pub(crate) fn row_height(&self, style: &str) -> Option<f32> {
        self.row_height.get(style).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_become_pixels() {
        assert_eq!(length_px("2.54cm"), Some(96.0));
        assert_eq!(length_px("1in"), Some(96.0));
        assert_eq!(length_px("72pt"), Some(96.0));
        assert_eq!(length_px("abc"), None);
        assert_eq!(length_px("-3cm"), None);
    }

    #[test]
    fn currency_with_negative_map_reads_as_two_sections() {
        let xml = r##"<office:document-content xmlns:office="o" xmlns:number="n" xmlns:style="s" xmlns:fo="f"><office:automatic-styles>
<number:currency-style style:name="N1P0"><number:number number:decimal-places="2" number:min-integer-digits="1" number:grouping="true"/><number:text> </number:text><number:currency-symbol>€</number:currency-symbol></number:currency-style>
<number:currency-style style:name="N1"><style:text-properties fo:color="#ff0000"/><number:text>-</number:text><number:number number:decimal-places="2" number:grouping="true"/><number:text> </number:text><number:currency-symbol>€</number:currency-symbol><style:map style:condition="value()&gt;=0" style:apply-style-name="N1P0"/></number:currency-style>
<number:date-style style:name="N2"><number:day number:style="long"/><number:text>.</number:text><number:month number:style="long"/><number:text>.</number:text><number:year number:style="long"/></number:date-style>
<number:percentage-style style:name="N3"><number:number number:decimal-places="1"/><number:text>%</number:text></number:percentage-style>
</office:automatic-styles></office:document-content>"##.as_bytes();
        let s = OdsStyles::read(xml, None);
        assert_eq!(s.code("N1").as_deref(), Some("#,##0.00\" \"\"€\";[Red]\"-\"#,##0.00\" \"\"€\""));
        assert_eq!(s.code("N2").as_deref(), Some("dd\".\"mm\".\"yyyy"));
        assert_eq!(s.code("N3").as_deref(), Some("0.0%"));
    }

    #[test]
    fn hostile_markup_does_not_panic() {
        for xml in [&b"<a"[..], b"<style:style style:family='table-cell'><style:text-properties fo:font-size='1e99pt'/>", b"\xff\xfe"] {
            let _ = OdsStyles::read(xml, Some(xml));
        }
    }
}
