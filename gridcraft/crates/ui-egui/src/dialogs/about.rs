use super::Dialog;

/// Help ▸ About GridCraft: the app, its contributors and the AI models that helped. The credits
/// are compiled in (`crate::credits`, docs/contributors.md).
pub(super) fn about(ui: &mut egui::Ui, d: &mut Dialog) {
    ui.horizontal(|ui| {
        for (tab, label) in [("Über", "Informationen"), ("Contributors", "Mitwirkende"), ("Models", "Modelle")] {
            if ui.selectable_label(d.tab == tab, label).clicked() {
                d.tab = tab.to_string();
            }
        }
    });
    ui.separator();
    match d.tab.as_str() {
        "Contributors" => crate::credits::contributors_ui(ui),
        "Models" => crate::credits::models_ui(ui),
        _ => {
            ui.heading("Feder Tabelle");
            ui.label(concat!("Feder ", env!("CARGO_PKG_VERSION_MAJOR"), ".", env!("CARGO_PKG_VERSION_MINOR")));
            ui.add_space(4.0);
            ui.label("Feder Tabelle ist eine freie Tabellenkalkulation.");
            ui.add_space(4.0);
            // Feder: the licence notices of the original authors ship as LICENSE files in the program folder.
            ui.label(
                egui::RichText::new("Quelloffen unter der MIT- oder Apache-2.0-Lizenz. Die Lizenztexte liegen im Programmordner.").small().weak(),
            );
        }
    }
}
