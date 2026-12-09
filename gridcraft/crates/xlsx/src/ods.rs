//! OpenDocument Spreadsheet import backed by `craft-ods`: values, formulas (translated from
//! OpenFormula), cell formatting, number formats, column widths, row heights and merges.
//! Charts, pictures, comments and other ODF features are not translated.

use std::io::{Cursor, Read};
use std::sync::Arc;

use gridcraft_core::{CellError, CellRef, RangeRef, Value};
use gridcraft_model::{Cell, Formula, NumFmt, Sheet, StyleId, Workbook};

use crate::package::MAX_ENTRIES;
use crate::read::SheetNames;
use crate::{IoError, ReadReport};

const MIME: &[u8] = b"application/vnd.oasis.opendocument.spreadsheet";
const MAX_SHEETS: usize = 1024;

/// Reads only the small, exact mimetype entry, including when the ZIP uses compression.
/// Looking at a filename or at arbitrary bytes inside the archive is not sufficient.
pub(crate) fn has_mimetype(bytes: &[u8]) -> bool {
    let Ok(mut zip) = zip::ZipArchive::new(Cursor::new(bytes)) else { return false };
    if zip.len() > MAX_ENTRIES {
        return false;
    }
    let Ok(mut file) = zip.by_name("mimetype") else { return false };
    if file.size() != MIME.len() as u64 {
        return false;
    }
    let mut value = Vec::new();
    (&mut file).take(MIME.len() as u64 + 1).read_to_end(&mut value).is_ok() && value == MIME
}

/// Reads the named part of a package, within the package limit.
fn part(bytes: &[u8], name: &str) -> Option<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).ok()?;
    if zip.len() > MAX_ENTRIES {
        return None;
    }
    let file = zip.by_name(name).ok()?;
    let mut out = Vec::new();
    file.take(crate::package::MAX_PART).read_to_end(&mut out).ok()?;
    Some(out)
}

/// Imports ODS sheets: typed values, formulas with their cached results, cell formatting,
/// number formats, column widths, row heights and merges. Always inspect the returned warnings.
pub fn read_ods(bytes: &[u8]) -> Result<(Workbook, ReadReport), IoError> {
    // The exact mimetype, as `sniff` requires: craft-ods alone accepts some near misses.
    if !has_mimetype(bytes) {
        return Err(IoError::Format("missing or invalid ODS mimetype".into()));
    }
    let book = craft_ods::read(bytes, &craft_ods::Options::default()).map_err(map_error)?;
    if book.sheets.is_empty() {
        return Err(IoError::Format("ODS contains no worksheets".into()));
    }
    if book.sheets.len() > MAX_SHEETS {
        return Err(IoError::TooLarge("ODS contains more than 1024 sheets".into()));
    }

    // `Workbook::new` starts with an empty Sheet1; the ODS tables are the only sheets.
    let mut wb = Workbook::new();
    wb.sheets.clear();
    let mut names = SheetNames::default();
    let mut report = ReadReport::default();
    let mut styles = match part(bytes, "content.xml") {
        Some(content) => crate::ods_style::OdsStyles::read(&content, part(bytes, "styles.xml").as_deref()),
        None => crate::ods_style::OdsStyles::default(),
    };
    let mut warned_formula = false;

    let mut warned_rename = false;
    let mut warned_unavailable = false;

    for (table_index, src_sheet) in book.sheets.into_iter().enumerate() {
        let layout = styles.tables.get(table_index).cloned().unwrap_or_default();
        let mut name = names.unique(src_sheet.name.trim_matches('\''), wb.sheets.len());
        if wb.check_sheet_name(&name, None).is_err() {
            name = wb.next_sheet_name();
            names.insert(&name);
        }
        let mut sheet = Sheet::new(name);
        if !warned_rename && sheet.name != src_sheet.name {
            warned_rename = true;
            report.warn("Some ODS sheet names were shortened or renamed to valid, unique XLSX sheet names.");
        }

        for run in &layout.columns {
            if let Some(w) = run.style.as_deref().and_then(|s| styles.col_width(s)) {
                // The run to the sheet's last column is its default width, not 16 000 columns.
                if run.count > 1024 && run.start.saturating_add(run.count) >= gridcraft_core::MAX_COLS {
                    sheet.default_col_width = w;
                    continue;
                }
                for c in run.start..run.start.saturating_add(run.count).min(gridcraft_core::MAX_COLS) {
                    sheet.cols.entry(c).or_default().size = Some(w);
                }
            }
        }
        for (first, count, style) in &layout.rows {
            if let Some(h) = styles.row_height(style)
                && *count <= 10_000
            {
                for r in *first..first.saturating_add(*count) {
                    let info = sheet.rows.entry(r).or_default();
                    info.size = Some(h);
                    info.custom = true;
                }
            }
        }
        let column_style =
            |col: u32| layout.columns.iter().find(|r| col >= r.start && col < r.start.saturating_add(r.count)).and_then(|r| r.default_cell.clone());

        for (coord, src_cell) in src_sheet.cells {
            let style_name = src_cell.style.clone().or_else(|| column_style(coord.col));
            let file_style = style_name.as_deref().and_then(|n| styles.style_id(&mut wb, n));
            let file_format = style_name.as_deref().is_some_and(|n| styles.has_format(n));
            let formula = src_cell.formula.as_deref().and_then(crate::ods_formula::from_ods).map(|text| Formula::new(&text));
            if src_cell.formula.is_some() && formula.as_ref().is_none_or(|f| f.expr.is_none()) && !warned_formula {
                warned_formula = true;
                report.warn("Einige Formeln aus der ODS-Datei konnten nicht übernommen werden; ihr gespeichertes Ergebnis bleibt erhalten.");
            }
            let formula = formula.filter(|f| f.expr.is_some());
            // A typed value that cannot be read (an unparsable number or date, an error cache,
            // a formula without a result) keeps what the cell showed, else its raw value.
            let Some(value) = src_cell.value().map(map_value) else {
                if !warned_unavailable {
                    warned_unavailable = true;
                    report.warn("Some ODS values or formula caches were unsupported or missing; their displayed text (or raw value) was kept as text. A formula without either is marked [Unavailable ODS formula result].");
                }
                let text = if !src_cell.text.is_empty() {
                    src_cell.text.as_str()
                } else if let Some(raw) = src_cell.raw.as_deref() {
                    raw
                } else if src_cell.formula.is_some() {
                    "[Unavailable ODS formula result]"
                } else {
                    "[Unsupported ODS value]"
                };
                let mut cell = Cell::styled(Value::Text(Arc::from(text)), file_style.unwrap_or(StyleId::DEFAULT));
                if let Some(f) = formula {
                    cell.formula = Some(Arc::new(f));
                }
                sheet.set_cell(CellRef::new(coord.row, coord.col), cell);
                continue;
            };

            let format = match src_cell.value_type {
                Some(craft_ods::ValueType::Date) => {
                    let with_time = src_cell.raw.as_deref().and_then(craft_ods::date_serial).is_some_and(|(_, time)| time);
                    Some(if with_time { "yyyy-mm-dd hh:mm:ss.000" } else { "yyyy-mm-dd" })
                }
                Some(craft_ods::ValueType::Time) => Some("[h]:mm:ss.000"),
                Some(craft_ods::ValueType::Percentage) => Some("0.00%"),
                Some(craft_ods::ValueType::Currency) => Some("#,##0.00"),
                _ => None,
            };
            let base = file_style.unwrap_or(StyleId::DEFAULT);
            let style_id = match format {
                Some(code) if !file_format => wb.styles.derive(base, |s| s.num_fmt = NumFmt::new(code)),
                _ => base,
            };

            let target_coord = CellRef::new(coord.row, coord.col);
            let mut cell = Cell::styled(value, style_id);
            if let Some(f) = formula {
                cell.formula = Some(Arc::new(f));
            }
            sheet.set_cell(target_coord, cell);
        }

        for m in src_sheet.merges {
            let range = RangeRef::new(CellRef::new(m.first.row, m.first.col), CellRef::new(m.last.row, m.last.col));
            sheet.merges.push(range);
        }
        wb.sheets.push(Arc::new(sheet));
    }

    Ok((wb, report))
}

fn map_error(e: craft_ods::Error) -> IoError {
    match e {
        craft_ods::Error::Encrypted => IoError::Format("encrypted ODS files are not supported".into()),
        craft_ods::Error::Xml(msg) => IoError::Xml(format!("ODS: {msg}")),
        craft_ods::Error::TooLarge(msg) => IoError::TooLarge(msg),
        craft_ods::Error::Invalid(msg) => IoError::Format(msg),
        other => IoError::Format(other.to_string()),
    }
}

fn map_value(v: craft_ods::Value) -> Value {
    match v {
        craft_ods::Value::Empty => Value::Empty,
        craft_ods::Value::Number(n) => Value::Number(n),
        craft_ods::Value::Text(s) => Value::Text(s),
        craft_ods::Value::Bool(b) => Value::Bool(b),
        craft_ods::Value::Error(e) => Value::Error(map_cell_error(e)),
    }
}

fn map_cell_error(e: craft_ods::CellError) -> CellError {
    match e {
        craft_ods::CellError::Null => CellError::Null,
        craft_ods::CellError::Div0 => CellError::Div0,
        craft_ods::CellError::Value => CellError::Value,
        craft_ods::CellError::Ref => CellError::Ref,
        craft_ods::CellError::Name => CellError::Name,
        craft_ods::CellError::Num => CellError::Num,
        craft_ods::CellError::NA => CellError::NA,
        craft_ods::CellError::GettingData => CellError::GettingData,
        craft_ods::CellError::Spill => CellError::Spill,
        craft_ods::CellError::Calc => CellError::Calc,
        craft_ods::CellError::Blocked => CellError::Blocked,
        _ => CellError::Value,
    }
}
