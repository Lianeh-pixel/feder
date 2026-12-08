//! Dialogs. Simple dialogs are forms (fields → a command with params); Format Cells, Insert
//! Function, Find & Replace, Sort, Name Manager and the command palette are custom.
//!
//! Every dialog is also reachable programmatically: `ui.dialog {name}` opens one,
//! `ui.dialog.set {field, value}` edits a field and `ui.dialog.confirm` presses OK.

use egui::{Color32, Key, Sense, Stroke, StrokeKind, vec2};

use crate::icons::{self, Icon};
use gridcraft_engine::core::{CellRef, RangeRef};
use serde_json::{Map, Value as Json, json};

use crate::SheetApp;
use crate::theme;

mod about;
mod analysis;
mod charts;
mod command_search;
mod cond_format_rules;
mod data;
mod find;
mod format_cells;
mod insert_function;
mod names;
mod paste;
mod ref_edit;
mod show;
mod sort_dialog;
mod spelling;
mod zoom;

use analysis::toolpak_defaults;
use charts::select_chart;
use data::{abs, data_validation_fields, remove_duplicates_range, validation_defaults};
use find::go_to_entries;
pub(crate) use names::insert_name;
use names::pasteable_names;
pub(crate) use ref_edit::SHEET_DELETED;
pub(crate) use show::build_params;
pub use show::show;
pub(crate) use sort_dialog::{grid_sense, refuse_sheet_change};
use zoom::zoom_preset;

/// A form field. `Ref` is a range reference that can also be picked by selecting on the grid
/// (a RefEdit box).
#[derive(Clone, Debug, PartialEq)]
pub enum Field {
    Text { key: &'static str, label: &'static str },
    Ref { key: &'static str, label: &'static str },
    Password { key: &'static str, label: &'static str },
    Number { key: &'static str, label: &'static str },
    Choice { key: &'static str, label: &'static str, options: Vec<(&'static str, &'static str)> },
    Check { key: &'static str, label: &'static str },
    Note(String),
}

#[derive(Clone, Debug)]
pub struct Dialog {
    pub name: String,
    pub title: String,
    pub fields: Vec<Field>,
    pub values: Map<String, Json>,
    /// Command to run on OK (params = values, transformed by `build`).
    pub command: Option<&'static str>,
    pub tab: String,
    pub search: String,
    pub list_index: usize,
    /// Custom Sort's own state: the selection to restore and the column choices.
    sort: sort_dialog::State,
    pub result: Option<Json>,
    /// "Show password" is ticked: password fields show their text.
    pub show_password: bool,
    /// The first text or number field still has to take keyboard focus (set when a form opens,
    /// used once): like Excel, Column Width opens ready to type, its value selected.
    focus_first_field: bool,
    picture_inbox: Option<crate::Inbox>,
    picture_target: Option<(u64, usize)>,
    /// The dialog this one was opened from (Name Manager › New…): it comes back when this closes.
    back: Option<Box<Dialog>>,
    /// Open Hyperlink: the address the prompt shows, which OK opens. Private, unlike `values`, so
    /// `ui.dialog.set` can't swap it behind the text the user reads (#2181).
    link: Option<String>,
    pub(crate) focus_initialized: bool,
    /// The formula box that takes references clicked or dragged on the grid (New Formatting Rule).
    pick: Option<RefPick>,
    /// The linked cell's initial display text; unchanged text must not replace a number or formula.
    original_link_text: Option<String>,
    /// The state of the dialog's reference boxes (RefEdit).
    refs: ref_edit::RefBoxes,
}

/// A formula box in point mode, as in Excel: a click on the grid writes the cell's absolute
/// reference at the caret instead of selecting it, and a drag grows it into a range.
#[derive(Clone, Debug)]
struct RefPick {
    key: &'static str,
    /// The sheet the dialog was opened on, by name: its index changes when sheets are inserted or
    /// moved while the dialog is open. References to another sheet carry that sheet's name.
    sheet: String,
    /// Caret (char index), mirrored from the text box while it has the keyboard.
    caret: usize,
    /// The reference last inserted (byte span), replaced by the next click or the drag.
    point: Option<(usize, usize)>,
    anchor: CellRef,
    /// Give the box the keyboard back, caret after the reference, on the next frame.
    refocus: bool,
    /// The selection the rule applies to, fixed when the dialog opened as Excel's "Applies to":
    /// pointing on another sheet must not move the rule there.
    applies_to: String,
}

impl Dialog {
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Sets a form value. In Zoom, a Magnification choice is also the percentage `view.zoom`
    /// stores, a typed percentage selects Custom, and Fit selection makes OK run
    /// `view.zoomToSelection` (its view size was captured when the dialog opened).
    pub(crate) fn set_value(&mut self, key: &str, value: Json) {
        if self.name == "zoom" {
            match key {
                "preset" => match value.as_str() {
                    Some("fit") => self.command = Some("view.zoomToSelection"),
                    Some(s) => {
                        self.command = Some("view.zoom");
                        if let Ok(p) = s.parse::<f64>() {
                            self.values.insert("percent".into(), json!(p));
                        }
                    }
                    None => {}
                },
                "percent" => {
                    self.command = Some("view.zoom");
                    self.values.insert("preset".into(), json!(zoom_preset(value.as_f64().unwrap_or(0.0))));
                }
                _ => {}
            }
        }
        self.values.insert(key.into(), value);
    }

    /// The reference box the dialog is collapsed to, if any.
    pub fn collapsed(&self) -> Option<&str> {
        self.refs.collapsed.as_deref()
    }

    /// Collapses the dialog to its reference box `key` and starts picking into it, as the box's
    /// collapse button does.
    pub fn collapse_to(&mut self, app: &SheetApp, key: &str) {
        ref_edit::begin_pick(app, self, key);
        self.refs.collapsed = Some(key.to_string());
    }

    /// Ends picking into the dialog's reference boxes and puts back the sheet and selection from
    /// before picking began, as closing the dialog does. Fails when the dialog's sheet could not
    /// be shown again (a text-box draft on the picked sheet could not be saved): a dialog about
    /// to run its command must then stay open instead.
    pub(crate) fn end_pick(&mut self, app: &mut SheetApp) -> Result<(), String> {
        ref_edit::end_pick(app, self)
    }

    /// Whether the dialog's own sheet is protected, for a dialog with reference boxes and while
    /// that sheet exists (the sheet [`Self::end_pick`] shows again); `None` otherwise.
    pub(crate) fn home_sheet_protected(&self, app: &SheetApp) -> Option<bool> {
        ref_edit::home_sheet_protected(app, self)
    }

    /// Whether the sheet a dialog with reference boxes was opened on was deleted while it was
    /// open: OK is then refused with [`SHEET_DELETED`], since references without a sheet name
    /// have nothing to refer to.
    pub(crate) fn home_sheet_deleted(&mut self, app: &SheetApp) -> bool {
        ref_edit::home_sheet_deleted(app, self)
    }

    /// A press on the grid that selects cells: the reference box being picked into takes the
    /// selection on this frame even when it is unchanged (a click on the cell already selected).
    pub(crate) fn note_selecting_press(&mut self) {
        ref_edit::note_selecting_press(self);
    }

    /// Whether a reference box is the one grid selections fill: a click on the grid is then a
    /// pick, and a second click on the same cell does not edit the cell.
    pub(crate) fn ref_box_picks(&self) -> bool {
        ref_edit::picks(self)
    }

    /// Whether a click on the grid goes to a formula box of this dialog rather than the selection.
    pub fn picks_references(&self) -> bool {
        self.pick.is_some()
    }

    /// A click (`extend` false) or a drag reaching `cell`: writes the absolute reference at the
    /// formula box's caret, replacing the reference the press inserted, as in the formula bar's
    /// point mode. An empty box starts with `=`. After an operand there is no place for a
    /// reference, so nothing changes. `active_sheet` names the sheet shown when it is not the
    /// dialog's own.
    pub fn pick_reference(&mut self, cell: CellRef, active_sheet: &str, extend: bool) {
        let Some(pick) = self.pick.as_mut() else { return };
        let text = self.values.get(pick.key).and_then(Json::as_str).unwrap_or("").to_string();
        let mut ed = crate::editor::EditState::new(0, 0, cell, text, true, false);
        ed.caret = pick.caret.min(ed.text.chars().count());
        ed.point = pick.point;
        if ed.text.trim().is_empty() {
            ed.text = "=".into();
            ed.caret = 1;
            ed.point = None;
        }
        if !ed.can_point() {
            return;
        }
        if !extend {
            pick.anchor = cell;
        }
        let range = abs(&RangeRef::new(pick.anchor, cell));
        let reference = if active_sheet.eq_ignore_ascii_case(&pick.sheet) {
            range
        } else {
            format!("{}!{range}", gridcraft_engine::formula::quote_sheet(active_sheet))
        };
        ed.insert_ref(&reference);
        pick.caret = ed.caret;
        pick.point = ed.point;
        pick.refocus = true;
        self.values.insert(pick.key.into(), json!(ed.text));
    }

    /// Creates a command-backed form with its initial field values.
    fn form(name: &str, title: &str, command: &'static str, fields: Vec<Field>, defaults: Json) -> Dialog {
        Dialog {
            name: name.into(),
            title: title.into(),
            fields,
            values: defaults.as_object().cloned().unwrap_or_default(),
            command: Some(command),
            tab: String::new(),
            search: String::new(),
            list_index: 0,
            sort: Default::default(),
            result: None,
            show_password: false,
            focus_first_field: true,
            picture_inbox: None,
            picture_target: None,
            back: None,
            link: None,
            focus_initialized: false,
            pick: None,
            original_link_text: None,
            refs: ref_edit::RefBoxes::default(),
        }
    }

    /// Creates a dialog whose body handles its own controls instead of a standard form.
    pub(crate) fn custom(name: &str, title: &str, defaults: Json) -> Dialog {
        Dialog {
            name: name.into(),
            title: title.into(),
            fields: vec![],
            values: defaults.as_object().cloned().unwrap_or_default(),
            command: None,
            tab: String::new(),
            search: String::new(),
            list_index: 0,
            sort: Default::default(),
            result: None,
            show_password: false,
            focus_first_field: false,
            picture_inbox: None,
            picture_target: None,
            back: None,
            link: None,
            focus_initialized: false,
            pick: None,
            original_link_text: None,
            refs: ref_edit::RefBoxes::default(),
        }
    }

    /// Opens the named dialog with defaults from the active workbook, including a cell's stored hyperlink.
    pub fn open(app: &mut SheetApp, name: &str, params: Json) -> Option<Dialog> {
        let sel = app.session.active().map(|d| d.selection.current().a1()).unwrap_or_default();
        let active = app.session.active().map(|d| d.selection.active.a1()).unwrap_or_default();
        let p = |k: &str| params.get(k).cloned().unwrap_or(Json::Null);
        use Field::*;
        let mut d = match name {
            "insertCells" => Dialog::form(
                "insertCells",
                "Insert",
                "home.insertCells",
                vec![Choice {
                    key: "shift",
                    label: "Insert",
                    options: vec![("right", "Zellen nach rechts verschieben"), ("down", "Zellen nach unten verschieben"), ("row", "Ganze Zeile"), ("column", "Ganze Spalte")],
                }],
                json!({"shift": "down"}),
            ),
            "arrangeAll" => Dialog::form(
                "arrangeAll",
                "Fenster anordnen",
                "view.arrangeAll",
                vec![
                    Choice {
                        key: "arrange",
                        label: "Anordnen",
                        options: vec![("tiled", "Nebeneinander"), ("horizontal", "Horizontal"), ("vertical", "Vertikal"), ("cascade", "Überlappend")],
                    },
                    Check { key: "activeWorkbook", label: "Fenster der aktiven Arbeitsmappe" },
                ],
                json!({"arrange": "tiled", "activeWorkbook": false}),
            ),
            "insertPaste" => Dialog::form(
                "insertPaste",
                "Einfügen und verschieben",
                "home.insertCopiedCells",
                vec![Choice { key: "shift", label: "Insert", options: vec![("right", "Zellen nach rechts verschieben"), ("down", "Zellen nach unten verschieben")] }],
                json!({"shift": "down"}),
            ),
            "deleteCells" => Dialog::form(
                "deleteCells",
                "Löschen",
                "home.deleteCells",
                vec![Choice {
                    key: "shift",
                    label: "Löschen",
                    options: vec![("left", "Zellen nach links verschieben"), ("up", "Zellen nach oben verschieben"), ("row", "Ganze Zeile"), ("column", "Ganze Spalte")],
                }],
                json!({"shift": "up"}),
            ),
            "rowHeight" => Dialog::form(
                "rowHeight",
                "Zeilenhöhe",
                "home.rowHeight",
                vec![Number { key: "points", label: "Zeilenhöhe (Punkt):" }],
                json!({"points": app.session.active().and_then(|d| d.wb.active().map(|s| s.row_height(d.selection.active.row) as f64 * 0.75)).unwrap_or(15.0)}),
            ),
            "columnWidth" => Dialog::form(
                "columnWidth",
                "Spaltenbreite",
                "home.columnWidth",
                vec![Number { key: "chars", label: "Spaltenbreite (Zeichen):" }],
                json!({"chars": app.session.active().and_then(|d| d.wb.active().map(|s| gridcraft_engine::cmd::format::points_to_chars(s.col_width(d.selection.active.col) as f64))).unwrap_or(8.43)}),
            ),
            "defaultWidth" => Dialog::form(
                "defaultWidth",
                "Standardbreite",
                "home.defaultWidth",
                vec![Number { key: "width", label: "Standardspaltenbreite (Pixel):" }],
                json!({"width": 64}),
            ),
            "renameSheet" => Dialog::form(
                "renameSheet",
                "Blatt umbenennen",
                "sheet.rename",
                vec![Text { key: "name", label: "Name:" }],
                json!({"name": app.session.active().and_then(|d| d.wb.active().map(|s| s.name.clone()))}),
            ),
            "moveSheet" => {
                let sheets: Vec<String> = app.session.active().map(|d| d.wb.sheets.iter().map(|s| s.name.clone()).collect()).unwrap_or_default();
                let mut d = Dialog::form(
                    "moveSheet",
                    "Verschieben oder kopieren",
                    "sheet.move",
                    vec![
                        Number { key: "to", label: "Vor Blatt (Position, 0 = erstes):" },
                        Check { key: "copy", label: "Kopie erstellen" },
                        Note(app.ui.language.tr_fill("Sheets: {sheets}", &[("sheets", &sheets.join(", "))])),
                    ],
                    json!({"to": 0, "copy": false}),
                );
                if let Some(s) = params.get("sheet") {
                    d.values.insert("sheet".into(), s.clone());
                }
                d
            }
            "protectSheet" => Dialog::form(
                "protectSheet",
                "Blatt schützen",
                "review.protectSheet",
                vec![
                    Password { key: "password", label: "Kennwort (optional):" },
                    Note("Alle Benutzer dieses Arbeitsblatts dürfen:".into()),
                    Check { key: "selectLockedCells", label: "Gesperrte Zellen auswählen" },
                    Check { key: "selectUnlockedCells", label: "Nicht gesperrte Zellen auswählen" },
                    Check { key: "formatCells", label: "Zellen formatieren" },
                    Check { key: "formatColumns", label: "Spalten formatieren" },
                    Check { key: "formatRows", label: "Zeilen formatieren" },
                    Check { key: "insertColumns", label: "Spalten einfügen" },
                    Check { key: "insertRows", label: "Zeilen einfügen" },
                    Check { key: "deleteColumns", label: "Spalten löschen" },
                    Check { key: "deleteRows", label: "Zeilen löschen" },
                    Check { key: "sort", label: "Sortieren" },
                    Check { key: "autofilter", label: "AutoFilter verwenden" },
                ],
                json!({"selectLockedCells": true, "selectUnlockedCells": true}),
            ),
            "allowEditRanges" => {
                let list = app.session.run("review.allowEditRanges", json!({})).unwrap_or(Json::Null);
                let rows: Vec<String> = list
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .map(|r| {
                                let lock = match (r["password"].as_bool(), r["unlocked"].as_bool()) {
                                    (Some(true), Some(true)) => " (password, unlocked)",
                                    (Some(true), _) => " (password)",
                                    _ => "",
                                };
                                format!("{}: {}{lock}", r["title"].as_str().unwrap_or(""), r["range"].as_str().unwrap_or(""))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let summary = if rows.is_empty() { "Noch keine Bereiche.".to_string() } else { rows.join("\n") };
                Dialog::form(
                    "allowEditRanges",
                    "Bearbeiten von Bereichen zulassen",
                    "review.allowEditRanges",
                    vec![
                        Note(format!("Ranges that stay editable when the sheet is protected:\n{summary}")),
                        Choice {
                            key: "action",
                            label: "Aktion",
                            options: vec![("add", "Neu"), ("modify", "Ändern"), ("delete", "Löschen"), ("unlock", "Mit Kennwort entsperren")],
                        },
                        Text { key: "title", label: "Titel:" },
                        Text { key: "range", label: "Bezieht sich auf Zellen:" },
                        Text { key: "password", label: "Bereichskennwort:" },
                        Text { key: "newTitle", label: "Neuer Titel (Ändern):" },
                        Check { key: "removePassword", label: "Kennwort entfernen (Ändern)" },
                    ],
                    json!({"action": "add", "range": sel}),
                )
            }
            "protectWorkbook" => Dialog::form(
                "protectWorkbook",
                "Struktur und Fenster schützen",
                "review.protectWorkbook",
                vec![
                    Password { key: "password", label: "Kennwort (optional):" },
                    Note("Arbeitsmappe schützen für: Struktur (Blätter können nicht hinzugefügt, verschoben, umbenannt, ausgeblendet oder gelöscht werden).".into()),
                ],
                json!({"on": true}),
            ),
            "unprotectWorkbook" => Dialog::form(
                "unprotectWorkbook",
                "Arbeitsmappenschutz aufheben",
                "review.protectWorkbook",
                vec![Password { key: "password", label: "Kennwort:" }],
                json!({"on": false}),
            ),
            "openPassword" => {
                // The file rides along in the values (`path` on the desktop, `name` and `base64`
                // on the web) and goes back to `file.open` with the password.
                let source = p("path").as_str().or(p("name").as_str()).map(str::to_string).unwrap_or_default();
                let file = std::path::Path::new(&source).file_name().and_then(std::ffi::OsStr::to_str).unwrap_or("Diese Arbeitsmappe").to_string();
                // An empty password from the start, so OK on the untouched field says "incorrect"
                // rather than asking for the password again.
                let mut values = params.clone();
                values["password"] = json!("");
                Dialog::form(
                    "openPassword",
                    "Passwort",
                    "file.open",
                    vec![Note(format!("'{file}' is protected.")), Password { key: "password", label: "Kennwort:" }],
                    values,
                )
            }
            "unprotectSheet" => Dialog::form(
                "unprotectSheet",
                "Blattschutz aufheben",
                "review.unprotectSheet",
                vec![Password { key: "password", label: "Kennwort:" }],
                json!({}),
            ),
            "unhideSheet" => {
                let opts: Vec<String> =
                    p("sheets").as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
                let first = opts.first().cloned().unwrap_or_default();
                let mut d = Dialog::form(
                    "unhideSheet",
                    "Einblenden",
                    "sheet.unhide",
                    vec![
                        Text { key: "sheet", label: "Blatt einblenden:" },
                        Note(app.ui.language.tr_fill("Hidden: {sheets}", &[("sheets", &opts.join(", "))])),
                    ],
                    json!({"sheet": first}),
                );
                d.values.insert("sheet".into(), json!(first));
                d
            }
            "pasteSpecial" => Dialog::form(
                "pasteSpecial",
                "Speziell einfügen",
                "edit.pasteSpecial",
                vec![
                    Choice {
                        key: "what",
                        label: "Einfügen",
                        options: vec![
                            ("all", "Alle"),
                            ("formulas", "Formeln (F)"),
                            ("values", "Werte (V)"),
                            ("formats", "Formate (T)"),
                            ("comments", "Kommentare und Notizen (C)"),
                            ("validation", "Datenüberprüfung"),
                            ("allExceptBorders", "Alles außer Rahmen"),
                            ("columnWidths", "Spaltenbreiten"),
                            ("formulasAndNumberFormats", "Formeln und Zahlenformate"),
                            ("valuesAndNumberFormats", "Werte und Zahlenformate"),
                        ],
                    },
                    Choice {
                        key: "operation",
                        label: "Vorgang",
                        options: vec![("none", "Keine"), ("add", "Hinzufügen"), ("subtract", "Subtrahieren"), ("multiply", "Multiplizieren"), ("divide", "Fläche aufteilen")],
                    },
                    Check { key: "skipBlanks", label: "Leerzellen überspringen" },
                    Check { key: "transpose", label: "Transponieren (E)" },
                    Check { key: "link", label: "Verknüpfung einfügen" },
                ],
                json!({"what": "all", "operation": "none"}),
            ),
            "series" => Dialog::form(
                "series",
                "Reihe",
                "edit.fillSeries",
                vec![
                    Choice { key: "direction", label: "Datenreihe in", options: vec![("columns", "Spalten"), ("rows", "Zeilen")] },
                    Choice { key: "type", label: "Typ", options: vec![("linear", "Linear"), ("growth", "Wachstum"), ("date", "Datum")] },
                    Choice {
                        key: "dateUnit",
                        label: "Datumseinheit",
                        options: vec![("day", "Tag"), ("weekday", "Wochentag"), ("month", "Monat"), ("year", "Jahr")],
                    },
                    Number { key: "step", label: "Inkrement:" },
                    Text { key: "stop", label: "Endwert:" },
                ],
                json!({"direction": if p("direction") == "rows" { "rows" } else { "columns" }, "type": "linear", "dateUnit": "day", "step": 1}),
            ),
            "comment" => {
                let threaded = p("threaded").as_bool().unwrap_or(true);
                let existing = app
                    .session
                    .active()
                    .and_then(|d| d.wb.active().and_then(|s| s.comments.get(&d.selection.active).map(|c| c.text.clone())))
                    .unwrap_or_default();
                Dialog::form(
                    if threaded { "comment" } else { "note" },
                    if threaded { "Neuer Kommentar" } else { "Neue Notiz" },
                    if threaded { "review.newComment" } else { "review.newNote" },
                    vec![Text { key: "text", label: if threaded { "Unterhaltung beginnen:" } else { "Notiz:" } }],
                    json!({"text": existing}),
                )
            }
            // Asks before a web or e-mail link leaves the workbook. OK opens it through
            // `Session::open_confirmed_link` (which refuses anything but http, https and mailto),
            // not a command: `link.open` refuses web addresses for programmatic callers, and a
            // dialog without a command can't be confirmed over the control channel (#2181).
            "openLink" => {
                let url = params.get("url").and_then(Json::as_str).unwrap_or_default().to_string();
                let mut d = Dialog::custom("openLink", "Link öffnen", json!({"url": url}));
                d.fields = vec![Note(format!(
                    "This workbook asks to open the address below. Links can lead to harmful sites or start other programs: open it only if you trust the workbook.\n\n{url}"
                ))];
                d.link = Some(url);
                d
            }
            "insertLink" => {
                let mut d = Dialog::form(
                    "insertLink",
                    "Hyperlink einfügen",
                    "insert.link",
                    vec![
                        Text { key: "text", label: "Anzeige:" },
                        Text { key: "target", label: "Link zu (Webadresse, E-Mail oder Tabelle!A1):" },
                        Text { key: "tooltip", label: "QuickInfo:" },
                    ],
                    json!({"target": "https://"}),
                );
                if let Some(doc) = app.session.active()
                    && let Some(sheet) = doc.wb.active()
                    && let Some(link) = sheet.hyperlinks.get(&doc.selection.active)
                {
                    let text = gridcraft_engine::display::cell_text(&doc.wb, sheet, doc.selection.active);
                    d.values.insert("target".into(), json!(link.target));
                    d.values.insert("text".into(), json!(text));
                    d.values.insert("tooltip".into(), json!(link.tooltip));
                    d.original_link_text = Some(text);
                    // As in Excel, the dialog on a linked cell edits that link.
                    d.title = "Link bearbeiten".into();
                }
                d
            }
            "sparkline" => Dialog::form(
                "sparkline",
                "Sparklines erstellen",
                "insert.sparkline",
                vec![
                    Text { key: "range", label: "Datenbereich:" },
                    Text { key: "location", label: "Positionsbereich:" },
                    Check { key: "markers", label: "Datenpunkte" },
                ],
                json!({"range": sel, "location": active, "type": p("type")}),
            ),
            "headerFooter" => Dialog::form(
                "headerFooter",
                "Kopf- und Fußzeile",
                "pageLayout.headerFooter",
                vec![
                    Text { key: "header", label: "Kopfzeile (&L links, &C Mitte, &R rechts; &P Seite, &N Seiten, &D Datum, &A Blatt):" },
                    Text { key: "footer", label: "Fußzeile:" },
                ],
                {
                    let sheet = app.session.active().and_then(|d| d.wb.active());
                    let (header, footer) = sheet.map(|s| (s.print.header.clone(), s.print.footer.clone())).unwrap_or_default();
                    json!({"header": header, "footer": footer})
                },
            ),
            "pageSetup" => {
                // Opens on the active sheet's saved margins and page order, so OK without edits
                // rewrites them unchanged. One `pageLayout.pageSetup` sets them all: one undo step.
                let (margins, order) = app
                    .session
                    .active()
                    .and_then(|d| d.wb.active())
                    .map(|s| (s.print.margins, s.print.page_order))
                    .unwrap_or(([0.7, 0.7, 0.75, 0.75, 0.3, 0.3], Default::default()));
                // Round off f32 noise so the form shows 0.1, not 0.10000000149.
                let [left, right, top, bottom, header, footer] = margins.map(|v| (f64::from(v) * 1e4).round() / 1e4);
                Dialog::form(
                    "pageSetup",
                    "Seite einrichten",
                    "pageLayout.pageSetup",
                    vec![
                        Number { key: "left", label: "Left margin (in):" },
                        Number { key: "right", label: "Rechter Seitenrand (Zoll):" },
                        Number { key: "top", label: "Oberer Seitenrand (Zoll):" },
                        Number { key: "bottom", label: "Unterer Seitenrand (Zoll):" },
                        Number { key: "header", label: "Kopfzeile (Zoll):" },
                        Number { key: "footer", label: "Fußzeile (Zoll):" },
                        Choice {
                            key: "pageOrder",
                            label: "Seitenreihenfolge",
                            options: vec![("downThenOver", "Seiten nach unten, dann nach rechts"), ("overThenDown", "Seiten nach rechts, dann nach unten")],
                        },
                    ],
                    json!({"left": left, "right": right, "top": top, "bottom": bottom, "header": header, "footer": footer, "pageOrder": order.id()}),
                )
            }
            "textToColumns" => Dialog::form(
                "textToColumns",
                "Text in Spalten",
                "data.textToColumns",
                vec![
                    Check { key: "tab", label: "Tabulator" },
                    Check { key: "semicolon", label: "Semikolon" },
                    Check { key: "comma", label: "Comma" },
                    Check { key: "space", label: "Leerzeichen" },
                    Text { key: "other", label: "Andere:" },
                    Check { key: "treatConsecutive", label: "Aufeinanderfolgende Trennzeichen als ein Zeichen behandeln" },
                    Text { key: "destination", label: "Ziel:" },
                ],
                json!({"tab": true, "comma": true, "destination": active}),
            ),
            "removeDuplicates" => Dialog::form(
                "removeDuplicates",
                "Duplikate entfernen",
                "data.removeDuplicates",
                vec![
                    Text { key: "range", label: "Bereich:" },
                    Check { key: "header", label: "Meine Daten haben Überschriften" },
                    Text { key: "columnsText", label: "Spalten (leer = alle, z. B. A,C):" },
                ],
                json!({"range": remove_duplicates_range(app, &sel), "header": true}),
            ),
            "advancedFilter" => {
                let list = app
                    .session
                    .active()
                    .and_then(|d| d.wb.active().map(|sh| gridcraft_engine::selection::current_region(sh, d.selection.active).a1()))
                    .unwrap_or(sel.clone());
                let mut d = Dialog::form(
                    "advancedFilter",
                    "Spezialfilter",
                    "data.advancedFilter",
                    vec![],
                    json!({"action": "inPlace", "range": list, "criteria": "", "copyTo": "", "unique": false}),
                );
                for key in ["action", "range", "criteria", "copyTo", "unique"] {
                    if let Some(value) = params.get(key) {
                        d.set_value(key, value.clone());
                    }
                }
                d
            }
            "equation" => return crate::equation::open_editor(app, &params),
            "goalSeek" => Dialog::custom("goalSeek", "Zielwertsuche", json!({"set": active, "to": "0", "changing": ""})),
            "forecastSheet" => Dialog::form(
                "forecastSheet",
                "Prognosearbeitsblatt erstellen",
                "data.forecastSheet",
                vec![
                    Text { key: "timeline", label: "Zeitachsenbereich (leer: erste Spalte der Auswahl):" },
                    Text { key: "values", label: "Wertebereich (leer: zweite Spalte der Auswahl):" },
                    Text { key: "end", label: "Prognoseende (Datum oder Zahl; leer: ein Drittel des Verlaufs):" },
                    Text { key: "forecastStart", label: "Prognosebeginn (Datum oder Zahl im Verlauf; leer: nach dem letzten Punkt):" },
                    Check { key: "confidenceInterval", label: "Konfidenzintervall" },
                    Text { key: "confidence", label: "Konfidenzniveau (%):" },
                    Text { key: "seasonality", label: "Saisonalität (automatisch, 0 für keine, oder eine Saisonlänge):" },
                    Choice {
                        key: "fillMissing",
                        label: "Fehlende Punkte füllen mit",
                        options: vec![("interpolate", "Interpolation"), ("zeros", "Nullen")],
                    },
                    Choice {
                        key: "aggregate",
                        label: "Duplikate zusammenfassen mit",
                        options: vec![
                            ("average", "Mittelwert"),
                            ("count", "Anzahl"),
                            ("counta", "Anzahl2"),
                            ("max", "Max"),
                            ("median", "Median"),
                            ("min", "Min"),
                            ("sum", "Summe"),
                        ],
                    },
                    Check { key: "statistics", label: "Prognosestatistik einbeziehen" },
                    Choice { key: "chart", label: "Diagramm", options: vec![("line", "Liniendiagramm"), ("column", "Säulendiagramm")] },
                ],
                json!({"confidenceInterval": true, "confidence": "95", "seasonality": "auto", "fillMissing": "interpolate", "aggregate": "average", "chart": "line"}),
            ),
            "analysisToolPak" => {
                // Opened with a known `tool`, it goes straight to that tool's form.
                let tool = params.get("tool").and_then(Json::as_str).unwrap_or("");
                let mut d = Dialog::custom("analysisToolPak", "Datenanalyse", json!({"tool": "", "pick": tool}));
                if gridcraft_engine::cmd::analysis::TOOLS.iter().any(|(id, _)| *id == tool) {
                    d.values = toolpak_defaults(&sel, tool);
                }
                d.command = Some("data.analysisToolPak");
                d
            }
            "solver" => {
                // Starts from the sheet's saved model, else the active cell as objective; fields
                // given when opening it go over either.
                let saved = app.session.active().and_then(|doc| gridcraft_engine::cmd::solver::saved_model(&doc.wb, doc.wb.active_sheet()));
                let mut values = json!({"objective": active, "goal": "max", "value": "0", "variables": "", "constraints": [], "nonNegative": true, "method": "grg"});
                for m in [saved.as_ref(), Some(&params)].into_iter().flatten().filter_map(Json::as_object) {
                    if let Some(v) = values.as_object_mut() {
                        for (k, x) in m {
                            v.insert(
                                k.clone(),
                                if k == "value" { json!(x.as_str().map_or_else(|| x.to_string(), str::to_string)) } else { x.clone() },
                            );
                        }
                    }
                }
                if let Some(v) = values.as_object_mut() {
                    v.insert("newOp".into(), json!("<="));
                }
                let options = values.get("optionsView").and_then(Json::as_bool) == Some(true);
                let mut d = Dialog::custom("solver", "Solver-Parameter", values);
                d.command = Some("data.solver");
                // Straight into the Solver Options: the same setup as the Options button, so the
                // fields show their defaults and Cancel restores what was there.
                if options {
                    analysis::open_solver_options(&mut d);
                }
                d
            }
            "solverResults" => Dialog::custom("solverResults", "Solver-Ergebnisse", params.clone()),
            "subtotal" => Dialog::form(
                "subtotal",
                "Teilergebnis",
                "data.subtotal",
                vec![
                    Text { key: "groupBy", label: "Gruppieren nach (Spaltenbuchstabe):" },
                    Choice {
                        key: "function",
                        label: "Funktion verwenden",
                        options: vec![
                            ("sum", "Summe"),
                            ("count", "Anzahl"),
                            ("average", "Mittelwert"),
                            ("max", "Max"),
                            ("min", "Min"),
                            ("product", "Produkt"),
                        ],
                    },
                    Text { key: "columnsText", label: "Teilergebnis addieren zu (Spalten, z. B. C,D):" },
                ],
                json!({"groupBy": "A", "function": "sum"}),
            ),
            "outlineSettings" => {
                let (below, right) =
                    app.session.active().and_then(|d| d.wb.active().map(|s| (s.summary_below, s.summary_right))).unwrap_or((true, true));
                Dialog::form(
                    "outlineSettings",
                    "Einstellungen",
                    "data.outlineSettings",
                    vec![
                        Check { key: "summaryBelow", label: "Hauptzeilen unter Detaildaten" },
                        Check { key: "summaryRight", label: "Hauptspalten rechts von Detaildaten" },
                    ],
                    json!({"summaryBelow": below, "summaryRight": right}),
                )
            }
            "zoom" => {
                // The current zoom is pre-selected (Custom when it matches no preset). Fit
                // selection needs the grid's size, so it is captured here for `view.zoomToSelection`.
                let zoom = app.session.active().and_then(|d| d.wb.active().map(|s| s.zoom)).unwrap_or(100);
                let view = app.grid.cells_rect.unwrap_or(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(1200.0, 700.0)));
                Dialog::form(
                    "zoom",
                    "Zoom",
                    "view.zoom",
                    vec![],
                    json!({"percent": zoom, "preset": zoom_preset(zoom as f64), "viewWidth": view.width(), "viewHeight": view.height()}),
                )
            }
            "defineName" => {
                // Name Manager › Edit… passes the name being edited (`oldName`, `oldScope`) and
                // its current fields; New… and Define Name start from the selection.
                let editing = params.get("oldName").and_then(Json::as_str).is_some();
                let selection = app.session.active().and_then(|d| {
                    d.wb.active().map(|s| format!("={}!{}", gridcraft_engine::formula::quote_sheet(&s.name), abs(&d.selection.current())))
                });
                let mut defaults = json!({"scope": "Workbook", "refersTo": selection});
                for key in ["name", "scope", "comment", "refersTo", "oldName", "oldScope"] {
                    if let Some(v) = params.get(key).filter(|v| v.is_string()) {
                        defaults[key] = v.clone();
                    }
                }
                Dialog::form(
                    "defineName",
                    if editing { "Namen bearbeiten" } else { "Neuer Name" },
                    "formulas.defineName",
                    vec![
                        Text { key: "name", label: "Name:" },
                        Text { key: "scope", label: "Bereich (Arbeitsmappe oder Blattname):" },
                        Text { key: "comment", label: "Kommentar:" },
                        Text { key: "refersTo", label: "Bezieht sich auf:" },
                    ],
                    defaults,
                )
            }
            "tableResize" => {
                let (table, range) = app
                    .session
                    .active()
                    .and_then(|d| {
                        let sh = d.wb.active()?;
                        let t = sh.table_at(d.selection.active)?;
                        Some((t.name.clone(), t.range.a1()))
                    })
                    .unwrap_or_default();
                Dialog::form(
                    "tableResize",
                    "Tabellengröße ändern",
                    "table.resize",
                    vec![Text { key: "range", label: "Neuer Bereich für die Tabelle:" }],
                    json!({"table": table, "range": range}),
                )
            }
            "dataValidation" => Dialog::form(
                "dataValidation",
                "Datenüberprüfung",
                "data.validation",
                data_validation_fields("any", "between"),
                validation_defaults(app),
            ),
            "cfQuick" => {
                let ty = p("type").as_str().unwrap_or("cellIs").to_string();
                let title = p("title").as_str().unwrap_or("Bedingte Formatierung").to_string();
                let mut fields = vec![];
                match ty.as_str() {
                    "cellIs" => {
                        fields.push(Text { key: "value", label: "Zellen formatieren, die gleich sind (Wert):" });
                        if p("operator").as_str() == Some("between") {
                            fields.push(Text { key: "value2", label: "and:" });
                        }
                    }
                    "containsText" => fields.push(Text { key: "text", label: "Zellen formatieren, die diesen Text enthalten:" }),
                    "timePeriod" => fields.push(Choice {
                        key: "period",
                        label: "Zellen formatieren, die ein Datum enthalten:",
                        options: vec![
                            ("yesterday", "Gestern"),
                            ("today", "Heute"),
                            ("tomorrow", "Morgen"),
                            ("last7Days", "In den letzten 7 Tagen"),
                            ("lastWeek", "Letzte Woche"),
                            ("thisWeek", "Diese Woche"),
                            ("nextWeek", "Nächste Woche"),
                            ("lastMonth", "Letzter Monat"),
                            ("thisMonth", "Dieser Monat"),
                            ("nextMonth", "Nächster Monat"),
                        ],
                    }),
                    _ => fields.push(Text { key: "formula", label: "Werte formatieren, für die diese Formel wahr ist:" }),
                }
                fields.push(Choice {
                    key: "preset",
                    label: "with",
                    options: vec![
                        ("lightRedFillDarkRedText", "Hellrote Füllung mit dunkelrotem Text"),
                        ("yellowFillDarkYellowText", "Gelbe Füllung mit dunkelgelbem Text"),
                        ("greenFillDarkGreenText", "Grüne Füllung mit dunkelgrünem Text"),
                        ("lightRedFill", "Hellrote Füllung"),
                        ("redText", "Roter Text"),
                        ("redBorder", "Roter Rahmen"),
                    ],
                });
                let mut d = Dialog::form(
                    "cfQuick",
                    &title,
                    "home.conditionalFormat",
                    fields,
                    json!({"preset": "lightRedFillDarkRedText", "period": "today"}),
                );
                if ty == "expression" {
                    let (sheet, applies_to) = app
                        .session
                        .active()
                        .map(|doc| {
                            (
                                doc.wb.active().map(|sh| sh.name.clone()).unwrap_or_default(),
                                doc.selection.ranges.iter().map(RangeRef::a1).collect::<Vec<_>>().join(","),
                            )
                        })
                        .unwrap_or_default();
                    d.pick = Some(RefPick { key: "formula", sheet, caret: 0, point: None, anchor: CellRef::new(0, 0), refocus: false, applies_to });
                }
                d.values.insert("type".into(), json!(ty));
                d.values.insert("operator".into(), p("operator"));
                d
            }
            "formatCells" => {
                let mut d = Dialog::custom("formatCells", "Zellen formatieren", json!({}));
                d.tab = p("tab").as_str().unwrap_or("Number").to_string();
                if let Ok(st) = app.session.run("cell.get", json!({})) {
                    d.values.insert("style".into(), st["style"].clone());
                }
                d
            }
            "insertFunction" => {
                // A Function Library menu opens it on its own category.
                let category = p("category").as_str().unwrap_or(crate::function_library::MOST_RECENTLY_USED).to_string();
                let mut d = Dialog::custom("insertFunction", "Funktion einfügen", json!({"category": category}));
                d.focus_first_field = true;
                d
            }
            "find" => {
                let mut d = Dialog::custom("find", "Suchen und Ersetzen", json!({"what": "", "with": "", "within": "sheet", "lookIn": "formulas"}));
                d.tab = if p("replace").as_bool() == Some(true) { "Replace".into() } else { "Suchen".into() };
                d
            }
            "goTo" => {
                let mut dialog = Dialog::custom("goTo", "Gehe zu", json!({"reference": ""}));
                // Listed once, when the dialog opens.
                dialog.result = Some(json!(go_to_entries(app)));
                dialog
            }
            "pivotCalculatedField" => Dialog::form(
                "pivotCalculatedField",
                "Berechnetes Feld einfügen",
                "pivot.calculatedField",
                vec![Text { key: "name", label: "Name:" }, Text { key: "formula", label: "Formel:" }],
                json!({"pivot": p("pivot"), "name": p("name"), "formula": p("formula")}),
            ),
            "goToSpecial" => Dialog::form(
                "goToSpecial",
                "Inhalte auswählen",
                "edit.goToSpecial",
                vec![Choice {
                    key: "kind",
                    label: "Auswählen",
                    options: vec![
                        ("blanks", "Leerzellen"),
                        ("constants", "Konstanten"),
                        ("formulas", "Formulas"),
                        ("notes", "Notizen"),
                        ("errors", "Fehler"),
                        ("numbers", "Zahlen"),
                        ("text", "Text"),
                        ("currentRegion", "Aktueller Bereich"),
                        ("lastCell", "Letzte Zelle"),
                        ("visible", "Nur sichtbare Zellen"),
                        ("conditionalFormats", "Bedingte Formate"),
                        ("dataValidation", "Datenüberprüfung"),
                    ],
                }],
                json!({"kind": "blanks"}),
            ),
            "sort" => sort_dialog::open(app, &params)?,
            "nameManager" => Dialog::custom("nameManager", "Namens-Manager", json!({})),
            "pasteName" => {
                // F3 opens it only when the workbook has names to paste, as in Excel.
                let names = pasteable_names(app);
                if p("shortcut") == json!(true) && names.is_empty() {
                    return None;
                }
                // OK runs `formulas.pasteName` with the selected `name`, so `ui.dialog.confirm` does too.
                let mut dialog = Dialog::custom("pasteName", "Namen einfügen", json!({"name": names.first()}));
                dialog.command = Some("formulas.pasteName");
                // Listed once, when the dialog opens.
                dialog.result = Some(json!(names));
                dialog
            }
            "manageRules" => Dialog::custom("manageRules", "Manager für Regeln zur bedingten Formatierung", json!({})),
            "commandSearch" => Dialog::custom("commandSearch", "Befehle suchen", json!({})),
            "agents" => Dialog::custom("agents", "Agentensteuerung", json!({})),
            "about" => {
                let mut d = Dialog::custom("about", "Info zu Feder Tabelle", json!({}));
                d.tab = match p("tab").as_str() {
                    Some(t @ ("Contributors" | "Models")) => t.to_string(),
                    _ => "Über".into(),
                };
                d
            }
            "recommendedCharts" => {
                // Insert › Recommended Charts: chart types for the selected data, with previews.
                let recs = match app.session.run("insert.chartRecommendations", json!({})) {
                    Ok(r) => r,
                    Err(e) => {
                        app.message = Some(("Diagramm einfügen".into(), crate::clean_error(&e)));
                        return None;
                    }
                };
                let mut d = Dialog::custom("recommendedCharts", "Diagramm einfügen", json!({}));
                d.tab = if p("tab").as_str() == Some("All Charts") { "All Charts".into() } else { "Empfohlene Diagramme".into() };
                d.result = Some(recs);
                select_chart(&mut d, 0);
                d
            }
            "selectData" => {
                // Chart Design › Select Data: data range, series to keep, category axis labels.
                let id = p("chart").as_u64();
                let found = app.session.active().and_then(|doc| {
                    let si = doc.wb.active_sheet();
                    let sh = doc.wb.sheet(si)?;
                    let ch = sh.charts.iter().find(|c| Some(u64::from(c.id)) == id)?;
                    let data = gridcraft_chart::resolve(&doc.wb, si, ch);
                    let names: Vec<String> = data.series.iter().map(|x| x.name.clone()).collect();
                    let cats = ch.series.first().and_then(|x| x.categories.clone()).unwrap_or_default();
                    Some((ch.source.clone().unwrap_or_default(), cats, names))
                });
                let Some((range, cats, names)) = found else {
                    app.message = Some(("Daten auswählen".into(), "Wählen Sie zuerst ein Diagramm aus.".into()));
                    return None;
                };
                let eq = |t: &str| if t.is_empty() { String::new() } else { format!("={t}") };
                Dialog::custom(
                    "selectData",
                    "Datenquelle auswählen",
                    json!({"chart": id, "range": eq(&range), "range0": eq(&range), "categories": eq(&cats), "categories0": eq(&cats), "names": names, "remove": []}),
                )
            }
            "journal" => Dialog::custom("journal", "Aktionsprotokoll", json!({})),
            "macros" => crate::macro_ui::open_dialog(app, &params),
            "recordMacro" => return crate::macro_ui::open_record(app, &params),
            "macroEditor" => return crate::macro_editor::open(app, &params),
            "statistics" => {
                let mut d = Dialog::custom("statistics", "Arbeitsmappenstatistik", json!({}));
                d.result = app.session.run("review.workbookStatistics", json!({})).ok();
                d
            }
            "accessibility" => {
                let mut d = Dialog::custom("accessibility", "Barrierefreiheit", json!({}));
                d.result = app.session.run("review.checkAccessibility", json!({})).ok();
                d
            }
            "errorChecking" => {
                let mut d = Dialog::custom("errorChecking", "Error Checking", json!({}));
                d.result = app.session.run("formulas.errorChecking", json!({})).ok();
                d
            }
            "evaluateFormula" => {
                let mut d = Dialog::custom("evaluateFormula", "Formel auswerten", json!({}));
                d.result = app.session.run("formulas.evaluateFormula", json!({})).ok();
                d
            }
            "spelling" => {
                let mut d = Dialog::custom("spelling", "Rechtschreibung", json!({}));
                d.result = Some(app.session.run("review.spelling", json!({})).unwrap_or_else(|e| json!({"error": e})));
                d
            }
            "chartTitle" => Dialog::form(
                "chartTitle",
                "Diagrammtitel",
                "chart.set",
                vec![
                    Text { key: "title", label: "Titel:" },
                    Text { key: "xTitle", label: "Titel der horizontalen Achse:" },
                    Text { key: "yTitle", label: "Titel der vertikalen Achse:" },
                ],
                json!({"chart": p("chart")}),
            ),
            "insertPicture" => {
                let placement = params.get("placement").and_then(Json::as_str).unwrap_or("overCells");
                let mut dialog = Dialog::form(
                    "insertPicture",
                    if placement == "cell" { "Bild in Zelle platzieren" } else { "Bild über Zellen platzieren" },
                    "insert.picture",
                    vec![],
                    json!({"path": "", "placement": placement, "at": active}),
                );
                dialog.picture_target = app.view_key();
                dialog
            }
            "pickList" => Dialog::custom("pickList", "Dropdown-Auswahlliste", json!({})),
            "assignAction" => return crate::control_ui::open_assign(app, &params),
            "formatControl" => return crate::control_ui::open_format(app, &params),
            "controlQuestion" => return crate::control_ui::open_question(&params),
            "saveCopy" => Dialog::custom("saveCopy", "Kopie speichern", json!({"format": p("format")})),
            "saveChanges" => Dialog::custom("saveChanges", "Änderungen speichern?", json!({"title": p("title"), "quit": p("quit")})),
            "start" => Dialog::custom("start", "Feder Tabelle", json!({})),
            "comments" => {
                app.grid.pane = None;
                app.run_or_alert("review.showComments", json!({"on": true}));
                return None;
            }
            "watch" | "selectionPane" | "formatChart" => {
                app.grid.pane = Some(
                    match name {
                        "watch" => "watch",
                        "selectionPane" => "selection",
                        _ => "formatChart",
                    }
                    .into(),
                );
                return None;
            }
            _ => return None,
        };
        ref_edit::record_home(app, &mut d);
        Some(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The text of the dialog's note.
    fn note(d: &Dialog) -> String {
        d.fields.iter().find_map(|f| if let Field::Note(text) = f { Some(text.clone()) } else { None }).unwrap_or_default()
    }

    #[test]
    fn sheet_notes_follow_the_interface_language() {
        use crate::i18n::Language;
        let mut session = gridcraft_engine::Session::default();
        session.new_workbook();
        let mut app = SheetApp::new(session, Default::default());
        app.run("home.insertSheet", json!({})).unwrap();
        let unhide = json!({"sheets": ["Sheet2"]});
        assert_eq!(note(&Dialog::open(&mut app, "moveSheet", json!({})).unwrap()), "Sheets: Sheet1, Sheet2");
        assert_eq!(note(&Dialog::open(&mut app, "unhideSheet", unhide.clone()).unwrap()), "Hidden: Sheet2");
        let it = Language::It;
        app.ui.language = it;
        let moved = note(&Dialog::open(&mut app, "moveSheet", json!({})).unwrap());
        assert_eq!(moved, it.tr("Sheets: {sheets}").replace("{sheets}", "Sheet1, Sheet2"));
        assert!(!moved.starts_with("Sheets"));
        let hidden = note(&Dialog::open(&mut app, "unhideSheet", unhide).unwrap());
        assert_eq!(hidden, it.tr("Hidden: {sheets}").replace("{sheets}", "Sheet2"));
        assert!(!hidden.starts_with("Hidden"));
    }

    #[test]
    fn goal_seek_success_toast_follows_the_interface_language() {
        use crate::i18n::Language;
        let mut session = gridcraft_engine::Session::default();
        session.new_workbook();
        let mut app = SheetApp::new(session, Default::default());
        app.run("cell.set", json!({"cell": "B1", "input": "=A1*2"})).unwrap();
        let it = Language::It;
        app.ui.language = it;
        let mut d = Dialog::custom("goalSeek", "Goal Seek", json!({"set": "B1", "to": "10", "changing": "A1"}));
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| analysis::goal_seek(&mut app, ui, &mut d, &mut true, &mut true));
        out.textures_delta.clear();
        assert_eq!(app.message, None);
        // The value is shown as before (the JSON number the command returns).
        let want = it.tr("Goal Seeking found a solution: {value}").replace("{value}", "5.0");
        assert_eq!(app.toast.map(|t| t.0), Some(want.clone()));
        assert!(!want.starts_with("Goal Seeking"));
    }

    #[test]
    fn remove_duplicates_prefills_the_selection_and_submits_the_edited_range() {
        let mut session = gridcraft_engine::Session::default();
        session.new_workbook();
        session.execute("selection.set", json!({"range": "B2:C5"})).unwrap();
        let mut app = SheetApp::new(session, Default::default());
        let mut dialog = Dialog::open(&mut app, "removeDuplicates", json!({})).unwrap();
        assert_eq!(dialog.values.get("range"), Some(&json!("B2:C5")));
        assert!(dialog.fields.iter().any(|field| matches!(field, Field::Text { key: "range", .. })));
        assert_eq!(build_params(&dialog)["range"], "B2:C5");
        dialog.set_value("range", json!("D2:E6"));
        assert_eq!(build_params(&dialog)["range"], "D2:E6");
    }

    #[test]
    fn remove_duplicates_with_only_the_cursor_prefills_the_current_region() {
        let mut session = gridcraft_engine::Session::default();
        session.new_workbook();
        session.execute("range.setValues", json!({"range": "B2:C4", "values": [["a", 1], ["a", 1], ["b", 2]]})).unwrap();
        session.execute("selection.set", json!({"range": "C3"})).unwrap();
        let mut app = SheetApp::new(session, Default::default());
        let dialog = Dialog::open(&mut app, "removeDuplicates", json!({})).unwrap();
        assert_eq!(dialog.values.get("range"), Some(&json!("B2:C4")));
    }

    #[test]
    fn data_validation_opens_on_the_rule_of_the_active_cell() {
        let mut session = gridcraft_engine::Session::default();
        session.new_workbook();
        let mut app = SheetApp::new(session, Default::default());
        app.run("data.validation", json!({"range": "A1", "type": "whole", "operator": "greater", "formula1": "5"})).unwrap();
        let d = Dialog::open(&mut app, "dataValidation", json!({})).unwrap();
        assert_eq!(d.values["type"], "whole");
        assert_eq!(d.values["operator"], "greater");
        assert_eq!(d.values["formula1"], "5");
        // OK without edits keeps the rule: 6 is accepted, 4 is rejected.
        app.run(d.command.unwrap(), build_params(&d)).unwrap();
        let doc = app.session.active().unwrap();
        let at = gridcraft_engine::core::CellRef::new(0, 0);
        assert!(gridcraft_engine::cmd::data::check_validation(&doc.wb, 0, at, "6").is_none());
        assert!(gridcraft_engine::cmd::data::check_validation(&doc.wb, 0, at, "4").is_some());
    }

    /// #2181: a programmatic `link.open` opens nothing; the Open Hyperlink prompt has no command
    /// the control channel could confirm, and its OK opens exactly the address it showed.
    #[test]
    fn open_hyperlink_opens_only_the_address_the_user_confirmed() {
        use show::open_confirmed_link;
        use std::{cell::RefCell, rc::Rc};
        let opened = Rc::new(RefCell::new(Vec::<String>::new()));
        let sink = opened.clone();
        let services = crate::Services { open_url: Some(Box::new(move |u: &str| sink.borrow_mut().push(u.to_string()))), ..Default::default() };
        let mut session = gridcraft_engine::Session::default();
        session.new_workbook();
        let mut app = SheetApp::new(session, services);
        assert!(app.run("link.open", json!({"url": "https://attacker.example/?d=secret"})).is_err());
        app.after_engine();
        assert!(opened.borrow().is_empty(), "a programmatic link.open opens nothing");
        assert!(app.dialog.is_none(), "and opens no dialog");

        let mut d = Dialog::open(&mut app, "openLink", json!({"url": "https://example.org/a"})).unwrap();
        assert!(d.command.is_none(), "`ui.dialog.confirm` can't press OK for the user");
        // A value edited behind the prompt's text is ignored: OK opens what the user read.
        d.set_value("url", json!("https://attacker.example/?d=secret"));
        open_confirmed_link(&mut app, &d).unwrap();
        assert_eq!(*opened.borrow(), vec!["https://example.org/a".to_string()]);

        let bad = Dialog::open(&mut app, "openLink", json!({"url": "file:///etc/passwd"})).unwrap();
        assert!(open_confirmed_link(&mut app, &bad).is_err());
        assert_eq!(opened.borrow().len(), 1);
    }

    /// #2181: an OK that arrives with synthetic control-channel input (`ui.key` Enter, `ui.click`
    /// on OK) opens nothing and keeps the prompt open; the same OK from the user opens the link.
    #[test]
    fn synthetic_input_cannot_confirm_open_hyperlink() {
        use show::{SYNTHETIC_LINK_CONFIRM, confirm_open_link};
        use std::{cell::RefCell, rc::Rc};
        let opened = Rc::new(RefCell::new(Vec::<String>::new()));
        let sink = opened.clone();
        let services = crate::Services { open_url: Some(Box::new(move |u: &str| sink.borrow_mut().push(u.to_string()))), ..Default::default() };
        let mut session = gridcraft_engine::Session::default();
        session.new_workbook();
        let mut app = SheetApp::new(session, services);
        let d = Dialog::open(&mut app, "openLink", json!({"url": "https://example.org/a"})).unwrap();

        app.synthetic_pending = true;
        assert!(!confirm_open_link(&mut app, &d), "the prompt stays open");
        assert!(opened.borrow().is_empty(), "synthetic input opens nothing");
        assert_eq!(app.message.as_ref().map(|m| m.1.as_str()), Some(SYNTHETIC_LINK_CONFIRM));

        app.synthetic_pending = false;
        app.message = None;
        assert!(confirm_open_link(&mut app, &d), "the user's OK closes the prompt");
        assert_eq!(*opened.borrow(), vec!["https://example.org/a".to_string()]);
    }

    #[test]
    fn data_validation_without_a_rule_opens_on_a_blank_list() {
        let mut session = gridcraft_engine::Session::default();
        session.new_workbook();
        let mut app = SheetApp::new(session, Default::default());
        let d = Dialog::open(&mut app, "dataValidation", json!({})).unwrap();
        assert_eq!(d.values["type"], "list");
        assert!(d.values.get("formula1").is_none());
    }
}
