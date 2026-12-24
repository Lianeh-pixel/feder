//! The four programs, their colours, file types and templates.

use std::path::{Path, PathBuf};

use egui::Color32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Text,
    Tabelle,
    Folie,
    Leser,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Text, Kind::Tabelle, Kind::Folie, Kind::Leser];

    /// The heading above the program's files.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Text => "Text",
            Kind::Tabelle => "Tabelle",
            Kind::Folie => "Präsentation",
            Kind::Leser => "PDF",
        }
    }

    /// The program's name on the command line and in requests between two launches.
    pub fn id(self) -> &'static str {
        match self {
            Kind::Text => "text",
            Kind::Tabelle => "tabelle",
            Kind::Folie => "folie",
            Kind::Leser => "leser",
        }
    }

    pub fn from_id(id: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.id() == id)
    }

    fn program(self) -> &'static str {
        match self {
            Kind::Text => "wordcraft",
            Kind::Tabelle => "gridcraft",
            Kind::Folie => "deckcraft",
            Kind::Leser => "pdfcraft",
        }
    }

    /// The program's file: beside this one, or in the folder `FEDER_PROGRAMME` names (tests).
    pub fn path(self) -> PathBuf {
        let dir = std::env::var_os("FEDER_PROGRAMME")
            .map(PathBuf::from)
            .or_else(|| std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)))
            .unwrap_or_default();
        dir.join(self.program())
    }

    /// The entry that starts an empty file; a PDF can only be opened.
    pub fn new_label(self) -> &'static str {
        match self {
            Kind::Text => "Leeres Dokument",
            Kind::Tabelle => "Leere Tabelle",
            Kind::Folie => "Leere Präsentation",
            Kind::Leser => "PDF öffnen",
        }
    }

    /// The program's colour.
    pub fn color(self) -> Color32 {
        match self {
            Kind::Text => Color32::from_rgb(0x1b, 0x8c, 0x91),
            Kind::Tabelle => Color32::from_rgb(0x23, 0x91, 0x6a),
            Kind::Folie => Color32::from_rgb(0xbe, 0x42, 0x5f),
            Kind::Leser => Color32::from_rgb(0x8d, 0xa0, 0xa3),
        }
    }

    /// Lighter, for thin lines and words on the dark bar.
    pub fn light(self) -> Color32 {
        match self {
            Kind::Text => Color32::from_rgb(0x5c, 0xc3, 0xc7),
            Kind::Tabelle => Color32::from_rgb(0x5f, 0xc7, 0x9f),
            Kind::Folie => Color32::from_rgb(0xee, 0x8a, 0xa2),
            Kind::Leser => Color32::from_rgb(0xb9, 0xc6, 0xc8),
        }
    }

    /// The colour at the top of the program's window, shown until its first picture is there.
    pub fn band(self) -> Color32 {
        match self {
            Kind::Text => Color32::from_rgb(0x1d, 0x8f, 0x94),
            Kind::Tabelle => Color32::from_rgb(0x23, 0x94, 0x6f),
            Kind::Folie => Color32::from_rgb(0xc2, 0x42, 0x5f),
            Kind::Leser => Color32::from_rgb(0x1f, 0x2b, 0x2d),
        }
    }

    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            Kind::Text => &["docx", "docm", "doc", "dotx", "dotm", "dot", "odt", "rtf", "txt", "md"],
            Kind::Tabelle => &["xlsx", "xlsm", "xls", "xlsb", "ods", "csv", "tsv"],
            Kind::Folie => &["pptx", "ppsx", "potx", "odp", "deckcraft"],
            Kind::Leser => &["pdf"],
        }
    }

    /// The program for a file, by its ending.
    pub fn of(path: &Path) -> Option<Kind> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        Kind::ALL.into_iter().find(|k| k.extensions().contains(&ext.as_str()))
    }

    /// The templates' names in the program and on screen, as on the Android start page.
    pub fn templates(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Kind::Text => &[("letter", "Brief (DIN 5008)"), ("resume", "Lebenslauf"), ("invoice", "Rechnung"), ("report", "Bericht")],
            Kind::Tabelle => &[("haushalt", "Haushaltsbuch"), ("rechnung", "Rechnung"), ("umsatz", "Umsatzübersicht")],
            Kind::Folie => &[
                ("Besprechung", "Besprechung"),
                ("Unterricht", "Unterricht"),
                ("Projektvorstellung", "Projektvorstellung"),
                ("Ausflugsbericht", "Ausflugsbericht"),
                ("Quartalsbericht", "Quartalsbericht"),
                ("Vortrag", "Vortrag"),
            ],
            Kind::Leser => &[],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_goes_to_its_program_by_its_ending() {
        for (name, kind) in [("a.docx", Some(Kind::Text)), ("A.XLSX", Some(Kind::Tabelle)), ("b.odp", Some(Kind::Folie)), ("c.pdf", Some(Kind::Leser)), ("d.png", None), ("e", None)] {
            assert_eq!(Kind::of(Path::new(name)), kind, "{name}");
        }
    }

    #[test]
    fn no_ending_belongs_to_two_programs() {
        let mut all: Vec<&str> = Kind::ALL.iter().flat_map(|k| k.extensions()).copied().collect();
        let n = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), n);
    }
}
