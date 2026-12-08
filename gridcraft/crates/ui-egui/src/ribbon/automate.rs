use super::controls::{control_keytip, sep};
use super::{Icon, SheetApp, Ui, big_button, json};
use crate::theme::Tokens;
use crate::widgets::{big_split_button, small_button, small_toggle_button};
use egui::vec2;

pub(super) fn automate(app: &mut SheetApp, ui: &mut Ui) {
    // Macros: the Macros dialog; Record Macro (Stop Recording while recording), Use Relative
    // References; Run Macro, whose main part runs the last macro and whose menu lists them all.
    if big_button(ui, Icon::Script, "Makros", "Makros und Skripte in dieser Arbeitsmappe (Alt+F8)", false).clicked() {
        app.open_dialog("macros", json!({}));
    }
    let recording = app.session.is_recording();
    ui.vertical(|ui| {
        let (label, tip) = if recording {
            ("Aufzeichnung beenden", "Aufzeichnung beenden und Makro speichern")
        } else {
            ("Makro aufzeichnen", "Ihre Aktionen als Makro aufzeichnen")
        };
        let r = small_button(ui, Icon::Record, label, tip, false);
        control_keytip(app, ui, &r, "macro.record");
        if r.clicked() {
            crate::macro_ui::toggle_recording(app);
        }
        let tip = "Schritte relativ zu den beim Start ausgewählten Zellen aufzeichnen, damit das Makro auch mit anderen Daten funktioniert";
        let rel = app.macros.relative;
        let r = ui.add_enabled_ui(!recording, |ui| small_toggle_button(ui, Icon::Relative, "Relative Verweise verwenden", tip, rel)).inner;
        if r.clicked() && !recording {
            app.macros.relative = !rel;
        }
        if small_button(ui, Icon::Macro, "Neues Makro", "Ein Makro Schritt für Schritt schreiben", false).clicked() {
            app.open_dialog("macroEditor", json!({}));
        }
    });
    let macros = crate::macro_ui::macro_list(app);
    let recent: Vec<String> = app.macros.recent.iter().filter(|r| macros.iter().any(|(n, ..)| n.eq_ignore_ascii_case(r))).cloned().collect();
    let (main, arrow) = big_split_button(ui, Icon::Macro, "Makro ausführen", "Ein Makro auf die Auswahl anwenden");
    control_keytip(app, ui, &arrow, "macro.run");
    if main.clicked() {
        // The last macro run, or the only one; otherwise choose in the Macros dialog.
        match recent.first().or(macros.first().map(|m| &m.0)) {
            Some(name) if macros.len() == 1 || !recent.is_empty() => {
                let name = name.clone();
                crate::macro_ui::run_macro(app, &name);
            }
            _ => app.open_dialog("macros", json!({})),
        }
    }
    egui::Popup::menu(&arrow).show(|ui| {
        let t = Tokens::get(ui.ctx());
        if !recent.is_empty() {
            ui.label(egui::RichText::new(app.ui.language.tr("Zuletzt verwendet")).small().color(t.text_dim));
            for n in &recent {
                if ui.add(egui::Button::new(n.as_str()).frame(false).min_size(vec2(200.0, 22.0))).clicked() {
                    crate::macro_ui::run_macro(app, n);
                }
            }
            ui.separator();
        }
        if macros.is_empty() {
            ui.label(egui::RichText::new("Keine Makros in dieser Arbeitsmappe").italics().color(t.text_dim));
        }
        for (n, desc, _) in macros.iter().take(30) {
            let r = ui.add(egui::Button::new(n.as_str()).frame(false).min_size(vec2(200.0, 22.0)));
            let r = if desc.is_empty() { r } else { r.on_hover_text(desc) };
            if r.clicked() {
                crate::macro_ui::run_macro(app, n);
            }
        }
        ui.separator();
        if ui.add(egui::Button::new(app.ui.language.tr("Makros…")).frame(false).min_size(vec2(200.0, 22.0))).clicked() {
            app.open_dialog("macros", json!({}));
        }
    });
    sep(ui);
    let __k = big_button(ui, Icon::Script, "Befehls-\npalette", "Beliebigen Befehl suchen und ausführen", false);
    control_keytip(app, ui, &__k, "commandSearch");
    if __k.clicked() {
        app.open_dialog("commandSearch", json!({}));
    }
    let __k = big_button(ui, Icon::Script, "Agenten-\nsteuerung", "Wie Agenten Feder Tabelle steuern (MCP / Steuerkanal)", false);
    control_keytip(app, ui, &__k, "agents");
    if __k.clicked() {
        app.open_dialog("agents", json!({}));
    }
    let __k = big_button(ui, Icon::Script, "Aktions-\nprotokoll", "Jeder in dieser Sitzung ausgeführte Befehl (wiederholbar)", false);
    control_keytip(app, ui, &__k, "journal");
    if __k.clicked() {
        app.open_dialog("journal", json!({}));
    }
}
