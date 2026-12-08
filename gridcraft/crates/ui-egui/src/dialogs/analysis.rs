use super::ref_edit::{RefLabel, SHEET_DELETED, current_area_ref, end_pick, home_sheet_deleted, ref_edit};
use super::show::{build_params, form_fields, ok_cancel};
use super::{Dialog, Field, Json, Map, SheetApp, json, vec2};

/// Data › What-If Analysis › Goal Seek. OK runs `data.goalSeek` here; Cancel clears `open`, as
/// the shared buttons do, so cancelling is never taken for a confirmation.
pub(super) fn goal_seek(app: &mut SheetApp, ui: &mut egui::Ui, d: &mut Dialog, confirm: &mut bool, open: &mut bool) {
    egui::Grid::new("gs").show(ui, |ui| {
        let l = ui.label("Zielzelle:");
        ref_edit(app, ui, d, "set", RefLabel::By(l.id), 200.0);
        ui.end_row();
        let l = ui.label("Zielwert:");
        let mut to = d.values.get("to").and_then(Json::as_str).unwrap_or("").to_string();
        if ui.add(egui::TextEdit::singleline(&mut to).desired_width(170.0)).labelled_by(l.id).changed() {
            d.values.insert("to".into(), json!(to));
        }
        ui.end_row();
        let l = ui.label("Veränderbare Zelle:");
        ref_edit(app, ui, d, "changing", RefLabel::By(l.id), 200.0);
        ui.end_row();
    });
    let get = |k: &str| d.values.get(k).and_then(Json::as_str).unwrap_or("").to_string();
    let (set, to, changing) = (get("set"), get("to"), get("changing"));
    ok_cancel(ui, confirm, open);
    if *confirm && home_sheet_deleted(app, d) {
        app.message = Some((d.title.clone(), SHEET_DELETED.into()));
        *confirm = false;
    }
    if *confirm && let Err(e) = end_pick(app, d) {
        // The dialog's sheet can't be shown again (a draft on the picked sheet could not be
        // saved): the cells would be read against the wrong sheet, so Goal Seek doesn't run.
        app.message = Some((d.title.clone(), crate::clean_error(&e)));
        *confirm = false;
    }
    if *confirm {
        match app.run("data.goalSeek", json!({"set": set, "to": to.parse::<f64>().unwrap_or(0.0), "changing": changing})) {
            Ok(r) => {
                let text = app.ui.language.tr_fill("Goal Seeking found a solution: {value}", &[("value", &r["value"].to_string())]);
                app.toast = Some((text, crate::now_ms()));
            }
            Err(e) => app.message = Some(("Zielwertsuche".into(), crate::clean_error(&e))),
        }
    }
}

/// The fields of one Analysis ToolPak tool's form (input and options; output is drawn apart).
fn toolpak_fields(tool: &str, values: &Map<String, Json>) -> Vec<Field> {
    use Field::*;
    let grouped = || Choice { key: "groupedBy", label: "Geordnet nach:", options: vec![("columns", "Spalten"), ("rows", "Zeilen")] };
    let labels = || Check { key: "labels", label: "Beschriftungen in erster Zeile" };
    let range = || Ref { key: "range", label: "Eingabebereich:" };
    let two = || vec![Ref { key: "range1", label: "Variablenbereich 1:" }, Ref { key: "range2", label: "Variablenbereich 2:" }];
    match tool {
        "descriptive" => vec![
            range(),
            grouped(),
            labels(),
            Check { key: "summary", label: "Statistische Kenngrößen" },
            Text { key: "confidence", label: "Konfidenzniveau für Mittelwert (%), leer für keines:" },
            Text { key: "kthLargest", label: "K-größter Wert (leer für keinen):" },
            Text { key: "kthSmallest", label: "K-kleinster Wert (leer für keinen):" },
        ],
        "histogram" => vec![
            range(),
            Ref { key: "bins", label: "Klassenbereich (leer für automatische Klassen):" },
            labels(),
            Check { key: "pareto", label: "Pareto (sortiertes Histogramm)" },
            Check { key: "cumulative", label: "Kumulierte Häufigkeit" },
        ],
        "correlation" | "covariance" | "rankPercentile" => vec![range(), grouped(), labels()],
        "anovaSingle" => vec![range(), grouped(), labels(), Text { key: "alpha", label: "Alpha:" }],
        // With Labels ticked this tool reads row names from the first column as well as column
        // names from the first row, so the caption says both.
        "anovaTwoFactorWithout" => {
            vec![range(), Check { key: "labels", label: "Beschriftungen in erster Zeile und Spalte" }, Text { key: "alpha", label: "Alpha:" }]
        }
        "anovaTwoFactorWith" => vec![
            Note("Der Eingabebereich enthält Spaltenbeschriftungen in der ersten Zeile und Stichprobenbeschriftungen in der ersten Spalte.".into()),
            range(),
            Text { key: "rowsPerSample", label: "Zeilen pro Stichprobe:" },
            Text { key: "alpha", label: "Alpha:" },
        ],
        "regression" => vec![
            Ref { key: "inputY", label: "Y-Eingabebereich:" },
            Ref { key: "inputX", label: "X-Eingabebereich:" },
            labels(),
            Check { key: "constantZero", label: "Konstante ist Null" },
            Text { key: "confidence", label: "Konfidenzniveau (%):" },
            Check { key: "residuals", label: "Residuen" },
            Check { key: "standardizedResiduals", label: "Standardisierte Residuen" },
            Check { key: "normalProbability", label: "Normalverteilung" },
        ],
        "movingAverage" => {
            vec![range(), labels(), Text { key: "interval", label: "Intervall:" }, Check { key: "standardErrors", label: "Standardfehler" }]
        }
        "randomNumberGeneration" => {
            let dist = values.get("distribution").and_then(Json::as_str).unwrap_or("uniform");
            let mut v = vec![Text { key: "variables", label: "Anzahl der Variablen:" }];
            // A patterned sequence sets its own length, so it has no count to type.
            if dist != "patterned" {
                v.push(Text { key: "count", label: "Anzahl der Zufallszahlen:" });
            }
            v.push(Choice {
                key: "distribution",
                label: "Verteilung:",
                options: vec![
                    ("uniform", "Gleichmäßig"),
                    ("normal", "Normal"),
                    ("bernoulli", "Bernoulli"),
                    ("binomial", "Binomial"),
                    ("poisson", "Poisson"),
                    ("patterned", "Mit Muster"),
                    ("discrete", "Diskret"),
                ],
            });
            v.extend(match dist {
                "normal" => vec![Text { key: "mean", label: "Mittelwert:" }, Text { key: "standardDeviation", label: "Standardabweichung:" }],
                "bernoulli" => vec![Text { key: "p", label: "p Value:" }],
                "binomial" => vec![Text { key: "p", label: "p Value:" }, Text { key: "trials", label: "Anzahl der Versuche:" }],
                "poisson" => vec![Text { key: "lambda", label: "Lambda:" }],
                "patterned" => vec![
                    Note("Jede Zahl wird wiederholt, dann die ganze Folge; zusammen bestimmen sie, wie viele Werte geschrieben werden.".into()),
                    Text { key: "from", label: "Von:" },
                    Text { key: "to", label: "Bis:" },
                    Text { key: "step", label: "In Schritten von:" },
                    Text { key: "repeatEach", label: "Jede Zahl wiederholen (mal):" },
                    Text { key: "repeatSequence", label: "Jede Folge wiederholen (mal):" },
                ],
                "discrete" => vec![Text { key: "valueRange", label: "Eingabebereich für Wert und Wahrscheinlichkeit:" }],
                _ => vec![Text { key: "from", label: "Zwischen:" }, Text { key: "to", label: "Und:" }],
            });
            // A patterned sequence draws nothing, so it has no seed.
            if dist != "patterned" {
                v.push(Text { key: "seed", label: "Startwert (leer für eine neue Folge):" });
            }
            v
        }
        "sampling" => {
            let mut v = vec![
                range(),
                labels(),
                Choice { key: "method", label: "Stichprobenverfahren:", options: vec![("periodic", "Periodisch"), ("random", "Zufällig")] },
            ];
            // Periodic sampling takes every period-th value and draws nothing, so only random
            // sampling has a seed.
            if values.get("method").and_then(Json::as_str) == Some("random") {
                v.push(Text { key: "samples", label: "Anzahl der Stichproben:" });
                v.push(Text { key: "seed", label: "Startwert (leer für eine neue Folge):" });
            } else {
                v.push(Text { key: "period", label: "Periode:" });
            }
            v
        }
        "fourierAnalysis" => vec![range(), labels(), Check { key: "inverse", label: "Invers" }],
        "exponentialSmoothing" => {
            vec![range(), labels(), Text { key: "damping", label: "Dämpfungsfaktor:" }, Check { key: "standardErrors", label: "Standardfehler" }]
        }
        "fTest" => {
            let mut v = two();
            v.extend([labels(), Text { key: "alpha", label: "Alpha:" }]);
            v
        }
        "zTest" => {
            let mut v = two();
            v.extend([
                Text { key: "hypothesizedDifference", label: "Hypothetische Differenz der Mittelwerte:" },
                Text { key: "variance1", label: "Varianz der Variablen 1 (bekannt):" },
                Text { key: "variance2", label: "Varianz der Variablen 2 (bekannt):" },
                labels(),
                Text { key: "alpha", label: "Alpha:" },
            ]);
            v
        }
        _ => {
            let mut v = two();
            v.extend([
                Text { key: "hypothesizedDifference", label: "Hypothetische Differenz der Mittelwerte:" },
                labels(),
                Text { key: "alpha", label: "Alpha:" },
            ]);
            v
        }
    }
}

/// The starting values of a tool's form: the selection as its input, a new sheet as output.
pub(super) fn toolpak_defaults(sel: &str, tool: &str) -> Map<String, Json> {
    let mut v = json!({
        "tool": tool, "range": sel, "inputY": "", "inputX": "", "range1": sel, "range2": "", "bins": "",
        "groupedBy": "columns", "labels": false, "summary": true, "confidence": "", "kthLargest": "", "kthSmallest": "",
        "interval": "3", "damping": "0.3", "alpha": "0.05", "hypothesizedDifference": "0",
        "rowsPerSample": "", "variance1": "", "variance2": "", "inverse": false,
        "outputTo": "newSheet", "output": "", "newSheet": "",
    });
    // Random Number Generation and Sampling.
    for (k, x) in [
        ("variables", "1"),
        ("count", ""),
        ("distribution", "uniform"),
        ("from", "0"),
        ("to", "1"),
        ("mean", "0"),
        ("standardDeviation", "1"),
        ("p", "0.5"),
        ("trials", "10"),
        ("lambda", "1"),
        ("step", "1"),
        ("repeatEach", "1"),
        ("repeatSequence", "1"),
        ("valueRange", ""),
        ("seed", ""),
        ("method", "periodic"),
        ("period", ""),
        ("samples", ""),
    ] {
        v[k] = json!(x);
    }
    if tool == "regression" {
        v["confidence"] = json!("95");
        v["inputY"] = json!(sel);
    }
    v.as_object().cloned().unwrap_or_default()
}

/// Height a ToolPak form needs besides the tool's own options: title bar, output options, OK
/// and the window's margins.
const TOOLPAK_CHROME: f32 = 240.0;

/// Data › Data Analysis: pick a tool, then fill in its form. OK runs `data.analysisToolPak`
/// (through the dialog's command); a report that would replace data asks first.
pub(super) fn analysis_toolpak(app: &mut SheetApp, ui: &mut egui::Ui, d: &mut Dialog, confirm: &mut bool, open: &mut bool) {
    use gridcraft_engine::cmd::analysis::TOOLS;
    if d.values.get("askOverwrite").and_then(Json::as_bool) == Some(true) {
        ui.label("Der Ausgabebereich enthält bereits Daten. Durch den Bericht ersetzen?");
        ui.horizontal(|ui| {
            if ui.button("Replace").clicked() {
                d.values.remove("askOverwrite");
                d.values.insert("overwrite".into(), json!(true));
                *confirm = true;
            }
            if ui.button("Abbrechen").clicked() {
                d.values.remove("askOverwrite");
            }
        });
        return;
    }
    let tool = d.values.get("tool").and_then(Json::as_str).unwrap_or("").to_string();
    let Some((_, label)) = TOOLS.iter().find(|(id, _)| *id == tool) else {
        ui.label(egui::RichText::new("Analysefunktionen").strong());
        let pick = d.values.get("pick").and_then(Json::as_str).unwrap_or("").to_string();
        let mut chosen = false;
        egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
            for (id, label) in TOOLS {
                let r = ui.selectable_label(pick == *id, *label);
                if r.clicked() {
                    d.values.insert("pick".into(), json!(id));
                }
                if r.double_clicked() {
                    chosen = true;
                }
            }
        });
        let mut ok = false;
        ok_cancel(ui, &mut ok, open);
        let pick = d.values.get("pick").and_then(Json::as_str).unwrap_or("").to_string();
        if (ok || chosen) && TOOLS.iter().any(|(id, _)| *id == pick) {
            // The selection becomes the input range, with its sheet's name when another sheet
            // than the dialog's own is shown.
            let sel = current_area_ref(app, d);
            d.values = toolpak_defaults(&sel, &pick);
        }
        return;
    };
    d.title = label.to_string();
    d.fields = toolpak_fields(&tool, &d.values);
    // The tool's options scroll in a short window (the patterned Random Number Generation form
    // is taller than 600 points); the output options and OK below always stay in view.
    let room = (ui.ctx().content_rect().height() - TOOLPAK_CHROME).max(120.0);
    egui::ScrollArea::vertical().id_salt("toolpakForm").max_height(room).show(ui, |ui| form_fields(app, ui, d));
    ui.separator();
    ui.label(egui::RichText::new("Ausgabe").strong());
    let to = d.values.get("outputTo").and_then(Json::as_str).unwrap_or("newSheet").to_string();
    for (key, choice, text_label) in [("output", "range", "Ausgabebereich:"), ("newSheet", "newSheet", "Neues Tabellenblatt:")] {
        ui.horizontal(|ui| {
            let r = ui.radio(to == choice, text_label);
            if r.clicked() {
                d.values.insert("outputTo".into(), json!(choice));
                // Another output option ends picking into Output Range, so a later selection on
                // the grid doesn't choose it again.
                if key != "output" && d.refs.target.as_deref() == Some("output") {
                    d.refs.target = None;
                }
            }
            if key == "output" {
                let before = d.values.get(key).cloned();
                let was_target = d.refs.target.as_deref() == Some(key);
                ref_edit(app, ui, d, key, RefLabel::By(r.id), 190.0);
                // Clicking into the box, typing or picking an output range chooses it; only a
                // change does, so an option chosen later stays chosen.
                if d.refs.target.as_deref() == Some(key) && (!was_target || d.values.get(key) != before.as_ref()) {
                    d.values.insert("outputTo".into(), json!(choice));
                }
            } else {
                let mut t = d.values.get(key).and_then(Json::as_str).unwrap_or("").to_string();
                if ui.add(egui::TextEdit::singleline(&mut t).desired_width(160.0)).changed() {
                    d.values.insert(key.into(), json!(t));
                    d.values.insert("outputTo".into(), json!(choice));
                }
            }
        });
    }
    ok_cancel(ui, confirm, open);
}

/// The Solver Options fields: (key, label, default).
const SOLVER_OPTIONS: [(&str, &str, &str); 7] = [
    ("maxEvaluations", "Max Evaluations:", "20000"),
    ("integerOptimality", "Integer Optimality (%):", "0"),
    ("convergence", "Convergence:", "0.0001"),
    ("mutationRate", "Mutation Rate:", "0.075"),
    ("populationSize", "Population Size:", "100"),
    ("randomSeed", "Random Seed:", "0"),
    ("generationsWithoutImprovement", "Maximum Generations without Improvement:", "50"),
];

/// Data › Solver › Options: the Solver Options in the Solver Parameters window. OK keeps the
/// changes for the next solve; Cancel restores them.
fn solver_options(ui: &mut egui::Ui, d: &mut Dialog, edit: impl Fn(&mut egui::Ui, &mut Dialog, &str, f32, &str)) {
    let mut done = false;
    egui::Grid::new("solverOptions").num_columns(2).spacing(vec2(8.0, 6.0)).show(ui, |ui| {
        for (title, keys) in [("Alle Methoden", &SOLVER_OPTIONS[..2]), ("EA", &SOLVER_OPTIONS[2..])] {
            ui.label(egui::RichText::new(title).strong());
            ui.end_row();
            for (key, label, _) in keys {
                ui.label(*label);
                edit(ui, d, key, 100.0, label);
                ui.end_row();
            }
        }
    });
    let mut bounds = d.values.get("requireBounds").and_then(Json::as_bool).unwrap_or(true);
    if ui.checkbox(&mut bounds, "Grenzen für Variablen erforderlich").changed() {
        d.values.insert("requireBounds".into(), json!(bounds));
    }
    ui.add_space(8.0);
    // A row as tall as the buttons (see `ok_cancel`): a right-to-left layout straight in the
    // window takes all the height it is offered.
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(" Cancel ").clicked() {
                cancel_solver_options(d);
            }
            if ui.button("  OK  ").clicked() {
                done = true;
            }
        });
    });
    if done {
        close_solver_options(d);
    }
}

/// Whether the Solver dialog shows its Solver Options.
pub(super) fn in_solver_options(d: &Dialog) -> bool {
    d.name == "solver" && d.values.get("optionsView").and_then(Json::as_bool) == Some(true)
}

/// Solver Options › Cancel (also Escape or closing the window there): back to the parameters
/// with the options as they were.
pub(super) fn cancel_solver_options(d: &mut Dialog) {
    if let Some(old) = d.values.get("optionsBackup").and_then(Json::as_object).cloned() {
        for (k, v) in old {
            d.values.insert(k, v);
        }
    }
    close_solver_options(d);
}

/// Solver Parameters › Options (also opening the dialog with `optionsView`): shows the Solver
/// Options, each field with its value or its default, and keeps the values for Cancel.
pub(super) fn open_solver_options(d: &mut Dialog) {
    let mut backup = serde_json::Map::new();
    for (key, _, default) in SOLVER_OPTIONS {
        let v = d.values.get(key).cloned().unwrap_or_else(|| json!(default));
        backup.insert(key.into(), v.clone());
        d.values.insert(key.into(), v);
    }
    backup.insert("requireBounds".into(), d.values.get("requireBounds").cloned().unwrap_or(json!(true)));
    d.values.insert("optionsBackup".into(), Json::Object(backup));
    d.values.insert("optionsView".into(), json!(true));
    d.title = "Solver-Optionen".into();
}

fn close_solver_options(d: &mut Dialog) {
    d.values.insert("optionsView".into(), json!(false));
    d.values.remove("optionsBackup");
    d.title = "Solver-Parameter".into();
}

/// Removes the model's options (the Solver Options fields and Require Bounds) from the form. A
/// key that is absent means the option's default, so Reset All and Load Model remove them all
/// before a model of their own; an option of the model before would otherwise go with the next
/// solve.
fn clear_solver_options(d: &mut Dialog) {
    for (key, _, _) in SOLVER_OPTIONS {
        d.values.remove(key);
    }
    d.values.remove("requireBounds");
}

/// Before one of Solver's commands other than Solve runs from the form (Reset All, Load, Save,
/// Replace): the dialog's sheet must be there and shown again, as `dialogs::show` requires for
/// Solve, since the commands act on the active sheet and read references without a sheet name
/// against it. Shows the reason and answers `false` when the command must not run: the sheet
/// was deleted, or it cannot be shown again (a draft on the picked sheet could not be saved).
fn at_home(app: &mut SheetApp, d: &mut Dialog) -> bool {
    if home_sheet_deleted(app, d) {
        app.message = Some((d.title.clone(), SHEET_DELETED.into()));
        return false;
    }
    if let Err(e) = end_pick(app, d) {
        app.message = Some((d.title.clone(), crate::clean_error(&e)));
        return false;
    }
    true
}

/// Save Model from the Solver Parameters form: writes the form's model down from `range`. A
/// range that holds data is replaced only with `overwrite`; without it the form asks first.
fn save_solver_model(app: &mut SheetApp, d: &mut Dialog, range: &str, overwrite: bool) {
    d.values.remove("askModelOverwrite");
    let note = match app.run("data.solverSaveModel", json!({"to": range.trim(), "model": build_params(d), "overwrite": overwrite})) {
        Ok(r) => format!("The model was saved to {}.", r.get("range").and_then(Json::as_str).unwrap_or("")),
        Err(e) if !overwrite && e.contains(gridcraft_engine::cmd::analysis::OVERWRITE_ERROR) => {
            d.values.insert("askModelOverwrite".into(), json!(range.trim()));
            crate::clean_error(&e)
        }
        Err(e) => crate::clean_error(&e),
    };
    d.values.insert("modelNote".into(), json!(note));
}

/// Data › Solver: the Solver Parameters form. Solve runs `data.solver` through the dialog's
/// command; the result opens Solver Results. Reset All clears the form and the sheet's model;
/// Load/Save reads or writes the model on cells of the sheet; Options shows the Solver Options
/// in the same window.
pub(super) fn solver(app: &mut SheetApp, ui: &mut egui::Ui, d: &mut Dialog, confirm: &mut bool, open: &mut bool) {
    let lang = crate::i18n::current(ui.ctx());
    let text = |d: &Dialog, k: &str| d.values.get(k).map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string())).unwrap_or_default();
    let edit = |ui: &mut egui::Ui, d: &mut Dialog, k: &str, width: f32, label: &str| {
        let mut t = text(d, k);
        if ui.add(egui::TextEdit::singleline(&mut t).desired_width(width)).accessible_name(lang.tr(label)).changed() {
            d.values.insert(k.into(), json!(t));
        }
    };
    if d.values.get("optionsView").and_then(Json::as_bool) == Some(true) {
        solver_options(ui, d, edit);
        return;
    }
    ui.horizontal(|ui| {
        let l = ui.label("Ziel festlegen:");
        ref_edit(app, ui, d, "objective", RefLabel::By(l.id), 230.0);
    });
    let goal = text(d, "goal");
    ui.horizontal(|ui| {
        ui.label("Bis:");
        for (g, label) in [("max", "Max"), ("min", "Min"), ("value", "Wert:")] {
            if ui.radio(goal == g, label).clicked() {
                d.values.insert("goal".into(), json!(g));
            }
        }
        edit(ui, d, "value", 80.0, "Wert:");
    });
    let l = ui.label("Durch Ändern von Variablenzellen:");
    ref_edit(app, ui, d, "variables", RefLabel::By(l.id), 420.0);
    ui.label("Unterliegt den Nebenbedingungen:");
    let list: Vec<String> = d
        .values
        .get("constraints")
        .and_then(Json::as_array)
        .map(|a| a.iter().map(|c| c.as_str().map(str::to_string).unwrap_or_else(|| c.to_string())).collect())
        .unwrap_or_default();
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_min_size(vec2(420.0, 90.0));
        egui::ScrollArea::vertical().max_height(110.0).show(ui, |ui| {
            for (i, c) in list.iter().enumerate() {
                if ui.selectable_label(d.list_index == i, c).clicked() {
                    d.list_index = i;
                }
            }
        });
    });
    ui.horizontal(|ui| {
        ref_edit(app, ui, d, "newLhs", RefLabel::Named("Zellbezug der Nebenbedingung"), 130.0);
        let op = text(d, "newOp");
        craft_ui::ComboBox::from_id_salt("solverOp")
            .selected_text(op.clone())
            .width(60.0)
            .show_ui(ui, |ui| {
                for o in ["<=", "=", ">=", "int", "bin"] {
                    if ui.selectable_label(op == o, o).clicked() {
                        d.values.insert("newOp".into(), json!(o));
                    }
                }
            })
            .response
            .accessible_name(lang.tr("Operator der Nebenbedingung"));
        if !matches!(op.as_str(), "int" | "bin") {
            ref_edit(app, ui, d, "newRhs", RefLabel::Named("Wert der Nebenbedingung"), 130.0);
        }
        if ui.button("Hinzufügen").clicked() {
            let lhs = text(d, "newLhs");
            if !lhs.trim().is_empty() {
                let rhs = if matches!(op.as_str(), "int" | "bin") { String::new() } else { format!(" {}", text(d, "newRhs").trim()) };
                let mut list = list.clone();
                list.push(format!("{} {op}{rhs}", lhs.trim()));
                d.values.insert("constraints".into(), json!(list));
                d.values.insert("newLhs".into(), json!(""));
                d.values.insert("newRhs".into(), json!(""));
            }
        }
        if ui.add_enabled(d.list_index < list.len(), egui::Button::new("Löschen")).clicked() {
            let mut list = list.clone();
            if d.list_index < list.len() {
                list.remove(d.list_index);
            }
            d.values.insert("constraints".into(), json!(list));
        }
    });
    let mut nonneg = d.values.get("nonNegative").and_then(Json::as_bool).unwrap_or(true);
    if ui.checkbox(&mut nonneg, "Nicht eingeschränkte Variablen als nicht-negativ festlegen").changed() {
        d.values.insert("nonNegative".into(), json!(nonneg));
    }
    let method = text(d, "method");
    ui.horizontal(|ui| {
        ui.label("Lösungsmethode auswählen:");
        let label = |m: &str| match m {
            "simplex" => "Simplex-LP",
            "evolutionary" => "EA",
            _ => "GRG-Nichtlinear",
        };
        craft_ui::ComboBox::from_id_salt("solverMethod")
            .selected_text(label(&method))
            .show_ui(ui, |ui| {
                for m in ["grg", "simplex", "evolutionary"] {
                    if ui.selectable_label(method == m, label(m)).clicked() {
                        d.values.insert("method".into(), json!(m));
                    }
                }
            })
            .response
            .accessible_name(lang.tr("Lösungsmethode auswählen:"));
    });
    ui.label(
        egui::RichText::new(match method.as_str() {
            "simplex" => "Simplex-LP: für lineare Modelle; ganzzahlige und binäre Nebenbedingungen per Branch and Bound.",
            "evolutionary" => "EA: eine genetische Suche für nicht glatte Modelle; jede Variablenzelle braucht Grenzen.",
            _ => "GRG-Nichtlinear: ein lokales Optimum eines glatten Modells, ausgehend von den aktuellen Werten.",
        })
        .small(),
    );
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if ui.button("Alles zurücksetzen").clicked() && at_home(app, d) {
            match app.run("data.solverReset", json!({})) {
                Ok(_) => {
                    for (k, v) in [
                        ("objective", json!("")),
                        ("goal", json!("max")),
                        ("value", json!("0")),
                        ("variables", json!("")),
                        ("constraints", json!([])),
                        ("nonNegative", json!(true)),
                        ("method", json!("grg")),
                    ] {
                        d.values.insert(k.into(), v);
                    }
                    // The options go back to their defaults too.
                    clear_solver_options(d);
                    for key in ["optionsBackup", "modelNote", "askModelOverwrite"] {
                        d.values.remove(key);
                    }
                }
                Err(e) => {
                    d.values.insert("modelNote".into(), json!(crate::clean_error(&e)));
                }
            }
        }
        let shown = d.values.get("modelArea").and_then(Json::as_bool).unwrap_or(false);
        // Hiding the area ends picking into Model Range, as a box that is not drawn is no longer
        // picked into (`ref_edit::window_shown`).
        if ui.selectable_label(shown, "Laden/Speichern").clicked() {
            d.values.insert("modelArea".into(), json!(!shown));
        }
        if ui.button("Optionen").clicked() {
            open_solver_options(d);
        }
    });
    if d.values.get("modelArea").and_then(Json::as_bool) == Some(true) {
        ui.horizontal(|ui| {
            let l = ui.label("Modellbereich:");
            ref_edit(app, ui, d, "modelRange", RefLabel::By(l.id), 170.0);
            let range = text(d, "modelRange");
            let ready = !range.trim().is_empty();
            if ui.add_enabled(ready, egui::Button::new("Laden")).clicked() && at_home(app, d) {
                d.values.remove("askModelOverwrite");
                match app.run("data.solverLoadModel", json!({"from": range.trim()})) {
                    Ok(r) => {
                        if let Some(m) = r.get("model").and_then(Json::as_object) {
                            // The loaded model's options only: one it omits takes its default.
                            clear_solver_options(d);
                            for (k, x) in m {
                                d.values.insert(k.clone(), if k == "value" { json!(x.to_string()) } else { x.clone() });
                            }
                        }
                        d.values.insert("modelNote".into(), json!("The model was loaded."));
                    }
                    Err(e) => {
                        d.values.insert("modelNote".into(), json!(crate::clean_error(&e)));
                    }
                }
            }
            if ui.add_enabled(ready, egui::Button::new("Speichern")).clicked() && at_home(app, d) {
                save_solver_model(app, d, &range, false);
            }
        });
        // Save Model asks before it replaces data in the model range; the question goes when
        // the range is edited, so Replace writes only where it asked about.
        let asked = d.values.get("askModelOverwrite").and_then(Json::as_str).map(str::to_string);
        if asked.as_deref().is_some_and(|a| a != text(d, "modelRange").trim()) {
            d.values.remove("askModelOverwrite");
            d.values.remove("modelNote");
        } else if let Some(asked) = asked {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{asked} already holds data. Replace it with the model?"));
                if ui.button("Replace").clicked() && at_home(app, d) {
                    save_solver_model(app, d, &asked, true);
                }
                if ui.button("Nicht ersetzen").clicked() {
                    d.values.remove("askModelOverwrite");
                    d.values.remove("modelNote");
                }
            });
        }
    }
    let note = text(d, "modelNote");
    if !note.is_empty() {
        ui.label(egui::RichText::new(note).small());
    }
    ui.add_space(8.0);
    // A row as tall as the buttons (see `ok_cancel`): the Load/Save area and the notes can make
    // the form shorter, and a right-to-left layout straight in the window would fill what is
    // left.
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let t = crate::theme::Tokens::get(ui.ctx());
            let solve = ui.add(egui::Button::new(egui::RichText::new("  Solve  ").color(t.on_accent)).fill(t.accent));
            if solve.clicked() && !text(d, "objective").trim().is_empty() {
                *confirm = true;
            }
            if ui.button(" Close ").clicked() {
                *open = false;
            }
        });
    });
}

/// Solver Results: the outcome, and keeping or restoring the variable cells.
pub(super) fn solver_results(app: &mut SheetApp, ui: &mut egui::Ui, d: &mut Dialog, open: &mut bool) {
    let message = d.values.get("message").and_then(Json::as_str).unwrap_or("").to_string();
    ui.label(message);
    let changed = d.values.get("changed").and_then(Json::as_bool).unwrap_or(false);
    let restore = d.values.get("restore").and_then(Json::as_bool).unwrap_or(false);
    if changed {
        ui.add_space(4.0);
        if ui.radio(!restore, "Solver-Lösung behalten").clicked() {
            d.values.insert("restore".into(), json!(false));
        }
        if ui.radio(restore, "Ursprüngliche Werte wiederherstellen").clicked() {
            d.values.insert("restore".into(), json!(true));
        }
    }
    // Reports describe the solution whether it is kept or not.
    let solved = d.values.get("values").and_then(Json::as_object).is_some_and(|v| !v.is_empty());
    // Integer models, the Evolutionary method and Value Of goals have no Sensitivity report, and
    // it describes an optimum, so a run that stopped before one (at the evaluation limit) has
    // none either.
    let model_allows = d.values.get("model").is_none_or(gridcraft_engine::cmd::solver::sensitivity_applies);
    let optimum = d.values.get("status").and_then(Json::as_str).is_some_and(gridcraft_engine::cmd::solver::sensitivity_status);
    let sensitivity = model_allows && optimum;
    let why_not = if model_allows {
        "Braucht eine optimale oder konvergierte Lösung: Solver hat vorher angehalten."
    } else {
        "Braucht Simplex-LP oder GRG-Nichtlinear, ein Max- oder Min-Ziel und keine ganzzahligen Nebenbedingungen."
    };
    let offered = |key: &str| key != "sensitivityReport" || sensitivity;
    if solved {
        ui.add_space(4.0);
        ui.label("Berichte:");
        for (key, label) in [("answerReport", "Antwort"), ("sensitivityReport", "Empfindlichkeit"), ("limitsReport", "Grenzen")] {
            let mut on = offered(key) && d.values.get(key).and_then(Json::as_bool).unwrap_or(false);
            let check = ui.add_enabled(offered(key), egui::Checkbox::new(&mut on, label)).on_disabled_hover_text(why_not);
            if check.changed() {
                d.values.insert(key.into(), json!(on));
            }
        }
    }
    let mut confirm = false;
    ok_cancel(ui, &mut confirm, open);
    if confirm {
        // The solution (and the saved model) is one undo step.
        if changed && restore {
            app.run_or_alert("edit.undo", json!({}));
        }
        let reports: Vec<&str> = [("answerReport", "answer"), ("sensitivityReport", "sensitivity"), ("limitsReport", "limits")]
            .into_iter()
            .filter(|(key, _)| offered(key) && d.values.get(*key).and_then(Json::as_bool) == Some(true))
            .map(|(_, kind)| kind)
            .collect();
        if solved && !reports.is_empty() {
            let field = |k: &str| d.values.get(k).cloned().unwrap_or(Json::Null);
            // A Sensitivity report the values turn out not to support is left out, and the other
            // reports are still written.
            let params = json!({"reports": reports, "model": field("model"), "values": field("values"), "original": field("original"),
                "message": field("message"), "skipNotOptimal": true});
            match app.run("data.solverReport", params) {
                Ok(r) => {
                    let reasons: Vec<&str> = r
                        .get("skippedReports")
                        .and_then(Json::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(|k| k.get("reason").and_then(Json::as_str))
                        .collect();
                    if !reasons.is_empty() {
                        app.message = Some(("Solver-Ergebnisse".into(), reasons.join("\n")));
                    }
                }
                Err(e) => app.message = Some(("Solver-Ergebnisse".into(), crate::clean_error(&e))),
            }
        }
        *open = false;
    }
}
