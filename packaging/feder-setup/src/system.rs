//! Was beim Installieren und Entfernen am System passiert: Dateien, Verknüpfungen, Registry.
//! Entspricht dem bisherigen NSIS-Installer (packaging/windows-setup/feder-office-setup.nsi),
//! damit eine ältere Installation sauber überschrieben und später entfernt werden kann.
//! Unter Linux läuft nur eine Vorschau (entpackt in einen Probeordner, ohne Registry).

use crate::paket::{self, Paket};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub const DEINSTALLIERER: &str = "Feder deinstallieren.exe";

#[derive(Clone, Copy)]
pub struct App {
    pub name: &'static str,
    pub kurz: &'static str,
    pub beschreibung: &'static str,
    pub exe: &'static str,
    /// Farbe der Kachel (oberer Ton des App-Symbols)
    pub farbe: [u8; 3],
}

pub const APPS: [App; 4] = [
    App { name: "Feder Text", kurz: "Text", beschreibung: "Briefe und Dokumente", exe: "wordcraft.exe", farbe: [0x1d, 0x8f, 0x94] },
    App { name: "Feder Tabelle", kurz: "Tabelle", beschreibung: "Rechnen und Listen", exe: "gridcraft.exe", farbe: [0x23, 0x94, 0x6f] },
    App { name: "Feder Folie", kurz: "Folie", beschreibung: "Präsentationen", exe: "deckcraft.exe", farbe: [0xc2, 0x42, 0x5f] },
    App { name: "Feder Leser", kurz: "Leser", beschreibung: "PDFs lesen und ausfüllen", exe: "pdfcraft.exe", farbe: [0xa8, 0x82, 0x1f] },
];

/// Laufender Stand für die Oberfläche.
#[derive(Default, Clone)]
pub struct Stand {
    pub anteil: f32,
    /// Index in APPS, an der gerade gearbeitet wird
    pub app: usize,
    pub fertig: bool,
    pub fehler: Option<String>,
}
pub type Geteilt = Arc<Mutex<Stand>>;

#[derive(Clone)]
pub struct Optionen {
    pub ordner: PathBuf,
    pub desktop: bool,
}

pub fn standard_ordner() -> PathBuf {
    if let Some(alt) = bisheriger_ordner() {
        return alt;
    }
    #[cfg(windows)]
    {
        dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("C:\\")).join("Programs").join("Feder")
    }
    #[cfg(not(windows))]
    {
        std::env::temp_dir().join("feder-setup-vorschau")
    }
}

fn setzen(s: &Geteilt, f: impl FnOnce(&mut Stand)) {
    if let Ok(mut g) = s.lock() {
        f(&mut g);
    }
}

// ───────────────────────── Installieren ─────────────────────────

pub fn installieren(p: &Paket, o: &Optionen, stand: &Geteilt) {
    if let Err(e) = installieren_inner(p, o, stand) {
        setzen(stand, |s| s.fehler = Some(fehlertext(&e)));
    } else {
        setzen(stand, |s| {
            s.anteil = 1.0;
            s.fertig = true
        });
    }
}

fn fehlertext(e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::PermissionDenied => format!(
            "Eine Datei ist gesperrt. Bitte schließen Sie alle Feder-Programme und versuchen Sie es erneut. ({e})"
        ),
        _ => e.to_string(),
    }
}

fn installieren_inner(p: &Paket, o: &Optionen, stand: &Geteilt) -> io::Result<()> {
    let ziel = &o.ordner;
    std::fs::create_dir_all(ziel)?;
    // Läuft noch ein Feder-Programm? Dann lieber vorher Bescheid sagen als halb zu installieren.
    for app in APPS {
        let exe = ziel.join(app.name).join(app.exe);
        if exe.exists() && std::fs::OpenOptions::new().write(true).open(&exe).is_err() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("{} ist noch geöffnet", app.kurz),
            ));
        }
    }
    // Alte Programmdateien weg, damit keine Reste älterer Versionen liegen bleiben.
    for app in APPS {
        let d = ziel.join(app.name);
        if d.exists() {
            std::fs::remove_dir_all(&d)?;
        }
    }
    let gesamt = p.entpackt.max(1) as f32;
    paket::entpacken(p, ziel, |n, pfad| {
        let anteil = (n as f32 / gesamt).min(1.0) * 0.95;
        let app = pfad
            .and_then(|p| p.components().next())
            .and_then(|c| APPS.iter().position(|a| c.as_os_str() == a.name));
        setzen(stand, |s| {
            s.anteil = anteil;
            if let Some(i) = app {
                s.app = i;
            }
        });
    })?;
    let _ = std::fs::remove_file(ziel.join("Feder Leser").join("portable.txt"));
    deinstallierer_schreiben(p, ziel)?;
    #[cfg(windows)]
    windows::einrichten(p, o)?;
    Ok(())
}

/// Der Deinstallierer ist die setup.exe ohne angehängtes Paket.
fn deinstallierer_schreiben(p: &Paket, ziel: &Path) -> io::Result<()> {
    use std::io::{Read, Write};
    let mut ein = std::fs::File::open(&p.exe)?.take(p.start);
    let mut aus = std::fs::File::create(ziel.join(DEINSTALLIERER))?;
    io::copy(&mut ein, &mut aus)?;
    aus.flush()
}

pub fn starten(ordner: &Path, app: &App) {
    let d = ordner.join(app.name);
    let _ = std::process::Command::new(d.join(app.exe)).current_dir(&d).spawn();
}

// ───────────────────────── Entfernen ─────────────────────────

pub fn entfernen(ordner: &Path, stand: &Geteilt) {
    match entfernen_inner(ordner, stand) {
        Ok(()) => setzen(stand, |s| {
            s.anteil = 1.0;
            s.fertig = true
        }),
        Err(e) => setzen(stand, |s| s.fehler = Some(fehlertext(&e))),
    }
}

fn entfernen_inner(ordner: &Path, stand: &Geteilt) -> io::Result<()> {
    for app in APPS {
        let exe = ordner.join(app.name).join(app.exe);
        if exe.exists() && std::fs::OpenOptions::new().write(true).open(&exe).is_err() {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("{} ist noch geöffnet", app.kurz),
            ));
        }
    }
    #[cfg(windows)]
    windows::austragen(ordner);
    for (i, app) in APPS.iter().enumerate() {
        setzen(stand, |s| {
            s.app = i;
            s.anteil = i as f32 / APPS.len() as f32
        });
        let d = ordner.join(app.name);
        if d.exists() {
            std::fs::remove_dir_all(&d)?;
        }
    }
    let _ = std::fs::remove_file(ordner.join(DEINSTALLIERER));
    let _ = std::fs::remove_dir(ordner);
    Ok(())
}

pub fn bisheriger_ordner() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        windows::bisheriger_ordner()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

pub fn installierte_version() -> Option<String> {
    #[cfg(windows)]
    {
        windows::installierte_version()
    }
    #[cfg(not(windows))]
    {
        std::env::var("FEDER_VORSCHAU_INSTALLIERT").ok()
    }
}

/// Windows lässt eine laufende .exe nicht löschen. Läuft der Deinstallierer aus dem
/// Programmordner, kopiert er sich in den Temp-Ordner und startet dort neu.
pub fn aus_temp_neu_starten(ordner: &Path) -> io::Result<bool> {
    #[cfg(windows)]
    {
        let ich = std::env::current_exe()?;
        let klein = |p: &Path| p.display().to_string().to_lowercase().replace('/', "\\");
        if klein(&ich).starts_with(&klein(ordner)) {
            let kopie = std::env::temp_dir().join(format!("feder-deinstallieren-{}.exe", std::process::id()));
            std::fs::copy(&ich, &kopie)?;
            std::process::Command::new(&kopie)
                .arg("--deinstallieren")
                .arg("--ordner")
                .arg(ordner)
                .arg("--temp-kopie")
                .spawn()?;
            return Ok(true);
        }
    }
    let _ = ordner;
    Ok(false)
}

/// Die Temp-Kopie des Deinstallierers räumt sich nach dem Beenden selbst weg.
pub fn temp_kopie_aufraeumen() {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        if let Ok(ich) = std::env::current_exe() {
            let befehl = format!("ping -n 3 127.0.0.1 >nul & del /f /q \"{}\"", ich.display());
            let _ = std::process::Command::new("cmd")
                .args(["/c", &befehl])
                .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
                .spawn();
        }
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    // Die Schlüssel behalten den alten Namen, damit Updates die installierte Version finden.
    const UNINST: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Feder Office";
    const EIGEN: &str = "Software\\Feder\\Feder Office";

    fn hkcu() -> RegKey {
        RegKey::predef(HKEY_CURRENT_USER)
    }

    pub fn bisheriger_ordner() -> Option<PathBuf> {
        let k = hkcu().open_subkey(EIGEN).ok()?;
        let s: String = k.get_value("InstallDir").ok()?;
        (!s.is_empty()).then(|| PathBuf::from(s))
    }

    pub fn installierte_version() -> Option<String> {
        let k = hkcu().open_subkey(UNINST).ok()?;
        k.get_value("DisplayVersion").ok()
    }

    fn startmenue() -> Option<PathBuf> {
        Some(dirs::data_dir()?.join("Microsoft\\Windows\\Start Menu\\Programs\\Feder"))
    }

    // (Dateiendung, ProgId, App)
    const TYPEN: &[(&str, &str, &str)] = &[
        (".docx", "FederText.Document", "Feder Text"),
        (".docm", "FederText.Document", "Feder Text"),
        (".dotx", "FederText.Document", "Feder Text"),
        (".doc", "FederText.Document", "Feder Text"),
        (".odt", "FederText.OpenDocumentText", "Feder Text"),
        (".rtf", "FederText.RichText", "Feder Text"),
        (".xlsx", "FederTabelle.Workbook", "Feder Tabelle"),
        (".xlsm", "FederTabelle.Workbook", "Feder Tabelle"),
        (".ods", "FederTabelle.Workbook", "Feder Tabelle"),
        (".csv", "FederTabelle.TextData", "Feder Tabelle"),
        (".tsv", "FederTabelle.TextData", "Feder Tabelle"),
        (".pptx", "FederFolie.Presentation", "Feder Folie"),
        (".potx", "FederFolie.Presentation", "Feder Folie"),
        (".ppsx", "FederFolie.Presentation", "Feder Folie"),
        (".deckcraft", "FederFolie.Presentation", "Feder Folie"),
        (".pdf", "FederLeser.Document", "Feder Leser"),
    ];
    // Explorer „Neu“: (Endung, ProgId, App, Vorlage im App-Ordner)
    const NEU: &[(&str, &str, &str, &str)] = &[
        (".docx", "FederText.Document", "Feder Text", "neu.docx"),
        (".xlsx", "FederTabelle.Workbook", "Feder Tabelle", "neu.xlsx"),
        (".pptx", "FederFolie.Presentation", "Feder Folie", "neu.pptx"),
    ];

    /// Standardwert von HKCR\<ext> (Benutzer vor Computer), wie NSIS `ReadRegStr HKCR`.
    fn klassen_standard(ext: &str) -> String {
        use winreg::enums::HKEY_LOCAL_MACHINE;
        let pfad = format!("Software\\Classes\\{ext}");
        for wurzel in [hkcu(), RegKey::predef(HKEY_LOCAL_MACHINE)] {
            if let Ok(k) = wurzel.open_subkey(&pfad) {
                if let Ok(v) = k.get_value::<String, _>("") {
                    return v;
                }
            }
        }
        String::new()
    }

    // (ProgId, Beschreibung, App)
    const PROGIDS: &[(&str, &str, &str)] = &[
        ("FederText.Document", "Textdokument", "Feder Text"),
        ("FederText.OpenDocumentText", "OpenDocument-Text", "Feder Text"),
        ("FederText.RichText", "Rich-Text-Dokument", "Feder Text"),
        ("FederTabelle.Workbook", "Tabelle", "Feder Tabelle"),
        ("FederTabelle.TextData", "Text mit Trennzeichen", "Feder Tabelle"),
        ("FederFolie.Presentation", "Präsentation", "Feder Folie"),
        ("FederLeser.Document", "PDF-Dokument", "Feder Leser"),
    ];
    const BESCHREIBUNG: &[(&str, &str)] = &[
        ("Feder Text", "Textverarbeitung für Word-, OpenDocument- und RTF-Dateien"),
        ("Feder Tabelle", "Tabellenkalkulation für Excel-, CSV- und TSV-Dateien"),
        ("Feder Folie", "Präsentationen für PowerPoint-Dateien"),
        ("Feder Leser", "PDFs lesen, markieren, ausfüllen und unterschreiben"),
    ];

    fn exe_von(ordner: &Path, app: &str) -> PathBuf {
        let a = APPS.iter().find(|a| a.name == app).unwrap();
        ordner.join(a.name).join(a.exe)
    }

    fn ordner_groesse(p: &Path) -> u64 {
        let mut n = 0;
        if let Ok(rd) = std::fs::read_dir(p) {
            for e in rd.flatten() {
                match e.metadata() {
                    Ok(m) if m.is_dir() => n += ordner_groesse(&e.path()),
                    Ok(m) => n += m.len(),
                    _ => {}
                }
            }
        }
        n
    }

    pub fn einrichten(p: &Paket, o: &Optionen) -> io::Result<()> {
        let d = &o.ordner;
        // Verknüpfungen
        let sm = startmenue().ok_or_else(|| io::Error::other("Startmenü nicht gefunden"))?;
        std::fs::create_dir_all(&sm)?;
        let desktop = dirs::desktop_dir();
        for app in APPS {
            let exe = d.join(app.name).join(app.exe);
            let lnk = |ziel: PathBuf| -> io::Result<()> {
                let mut l = mslnk::ShellLink::new(&exe).map_err(io::Error::other)?;
                l.set_working_dir(Some(d.join(app.name).display().to_string()));
                l.create_lnk(ziel).map_err(io::Error::other)
            };
            // Verknüpfungen heißen nur „Text“, „Tabelle“ … (Lia 25.12.); die alten „Feder …“ weg.
            let _ = std::fs::remove_file(sm.join(format!("{}.lnk", app.name)));
            lnk(sm.join(format!("{}.lnk", app.kurz)))?;
            if let Some(dt) = &desktop {
                let _ = std::fs::remove_file(dt.join(format!("{}.lnk", app.name)));
                let ziel = dt.join(format!("{}.lnk", app.kurz));
                if o.desktop {
                    lnk(ziel)?;
                } else {
                    let _ = std::fs::remove_file(ziel);
                }
            }
        }

        // Eintrag unter „Apps & Features“
        let h = hkcu();
        let (eigen, _) = h.create_subkey(EIGEN)?;
        eigen.set_value("InstallDir", &d.display().to_string())?;
        let (u, _) = h.create_subkey(UNINST)?;
        u.set_value("DisplayName", &"Office (Text, Tabelle, Folie, Leser)")?;
        u.set_value("DisplayVersion", &p.version)?;
        u.set_value("Publisher", &"Feder")?;
        u.set_value("DisplayIcon", &format!("{},0", d.join(DEINSTALLIERER).display()))?;
        u.set_value("InstallLocation", &d.display().to_string())?;
        u.set_value("UninstallString", &format!("\"{}\"", d.join(DEINSTALLIERER).display()))?;
        u.set_value("NoModify", &1u32)?;
        u.set_value("NoRepair", &1u32)?;
        u.set_value("EstimatedSize", &((ordner_groesse(d) / 1024) as u32))?;

        // Dateitypen: „Öffnen mit“ und Standard-Apps, ohne Feder ungefragt zum Standard zu machen.
        for (id, desc, app) in PROGIDS {
            let (k, _) = h.create_subkey(format!("Software\\Classes\\{id}"))?;
            k.set_value("", desc)?;
            let ico = d.join(app).join("dokument.ico");
            let (k, _) = h.create_subkey(format!("Software\\Classes\\{id}\\DefaultIcon"))?;
            k.set_value("", &format!("\"{}\",0", ico.display()))?;
            let (k, _) = h.create_subkey(format!("Software\\Classes\\{id}\\shell\\open\\command"))?;
            k.set_value("", &format!("\"{}\" \"%1\"", exe_von(d, app).display()))?;
        }
        for (app, desc) in BESCHREIBUNG {
            let (k, _) = h.create_subkey(format!("Software\\{app}\\Capabilities"))?;
            // Angezeigt wird nur der kurze Name; der Registry-Pfad bleibt für Updates gleich.
            let kurz = APPS.iter().find(|a| a.name == *app).map_or(*app, |a| a.kurz);
            k.set_value("ApplicationName", &kurz)?;
            k.set_value("ApplicationDescription", desc)?;
            let (r, _) = h.create_subkey("Software\\RegisteredApplications")?;
            r.set_value(app, &format!("Software\\{app}\\Capabilities"))?;
        }
        for (ext, id, app) in TYPEN {
            let (k, _) = h.create_subkey(format!("Software\\Classes\\{ext}\\OpenWithProgids"))?;
            k.set_value(id, &"")?;
            let (k, _) = h.create_subkey(format!("Software\\{app}\\Capabilities\\FileAssociations"))?;
            k.set_value(ext, id)?;
        }
        // Symbol auch dann, wenn Windows die Datei über „Öffnen mit → andere App wählen“ an die
        // exe gebunden hat (Zuordnung Applications\<exe> statt unserer ProgId).
        for app in APPS {
            let ico = d.join(app.name).join("dokument.ico");
            let (k, _) = h.create_subkey(format!("Software\\Classes\\Applications\\{}\\DefaultIcon", app.exe))?;
            k.set_value("", &format!("\"{}\",0", ico.display()))?;
        }
        // Explorer „Neu“ (Lia 16.12., gekürzt 25.12.): „Textdokument“, „Tabelle“, „Präsentation“.
        // Windows zeigt „Neu“-Einträge nur für den Standard-Typ der Endung, daher wird Feder
        // Standard-Typ von .docx/.xlsx/.pptx (das Programm von vorher merken wir uns fürs
        // Entfernen). Eine vom Benutzer in Windows bestätigte Wahl (UserChoice) gilt weiter
        // fürs Öffnen.
        for (ext, id, app, datei) in NEU {
            let vorlage = d.join(app).join(datei).display().to_string();
            let vorher = klassen_standard(ext);
            if vorher != *id {
                eigen.set_value(format!("Vorher{ext}"), &vorher)?;
            }
            let (k, _) = h.create_subkey(format!("Software\\Classes\\{ext}"))?;
            k.set_value("", id)?;
            let (k, _) = h.create_subkey(format!("Software\\Classes\\{ext}\\ShellNew"))?;
            k.set_value("FileName", &vorlage)?;
            let (k, _) = h.create_subkey(format!("Software\\Classes\\{ext}\\{id}\\ShellNew"))?;
            k.set_value("FileName", &vorlage)?;
        }
        // Feder Leser ist Standardprogramm für PDFs (Lias Wunsch). Eine vom Benutzer in
        // Windows bestätigte Wahl (UserChoice) hat weiter Vorrang.
        let (pdf, _) = h.create_subkey("Software\\Classes\\.pdf")?;
        let vorher: String = pdf.get_value("").unwrap_or_default();
        if vorher != "FederLeser.Document" {
            eigen.set_value("PdfBefore", &vorher)?;
        }
        pdf.set_value("", &"FederLeser.Document")?;
        benachrichtigen();
        Ok(())
    }

    pub fn austragen(d: &Path) {
        let h = hkcu();
        if let Some(sm) = startmenue() {
            for app in APPS {
                let _ = std::fs::remove_file(sm.join(format!("{}.lnk", app.name)));
                let _ = std::fs::remove_file(sm.join(format!("{}.lnk", app.kurz)));
            }
            let _ = std::fs::remove_dir(&sm);
        }
        if let Some(dt) = dirs::desktop_dir() {
            for app in APPS {
                let _ = std::fs::remove_file(dt.join(format!("{}.lnk", app.name)));
                let _ = std::fs::remove_file(dt.join(format!("{}.lnk", app.kurz)));
            }
        }
        for (ext, id, _, _) in NEU {
            let _ = h.delete_subkey_all(format!("Software\\Classes\\{ext}\\{id}"));
            let eigen = h.open_subkey(EIGEN).ok();
            let vorher: String = eigen.as_ref().and_then(|k| k.get_value(format!("Vorher{ext}")).ok()).unwrap_or_default();
            if let Ok(k) = h.open_subkey_with_flags(format!("Software\\Classes\\{ext}"), winreg::enums::KEY_ALL_ACCESS) {
                let jetzt: String = k.get_value("").unwrap_or_default();
                if jetzt == *id {
                    let _ = k.delete_subkey_all("ShellNew");
                    if !vorher.is_empty() {
                        let _ = k.set_value("", &vorher);
                    } else {
                        let _ = k.delete_value("");
                    }
                }
            }
        }
        for app in APPS {
            let _ = h.delete_subkey_all(format!("Software\\Classes\\Applications\\{}\\DefaultIcon", app.exe));
        }
        // PDFs wieder dem Programm von vorher geben.
        if let Ok(pdf) = h.open_subkey_with_flags("Software\\Classes\\.pdf", winreg::enums::KEY_ALL_ACCESS) {
            let jetzt: String = pdf.get_value("").unwrap_or_default();
            if jetzt == "FederLeser.Document" {
                let vorher: String = h
                    .open_subkey(EIGEN)
                    .and_then(|k| k.get_value("PdfBefore"))
                    .unwrap_or_default();
                if vorher.is_empty() {
                    let _ = pdf.delete_value("");
                } else {
                    let _ = pdf.set_value("", &vorher);
                }
            }
        }
        for (ext, id, _) in TYPEN {
            if let Ok(k) = h.open_subkey_with_flags(
                format!("Software\\Classes\\{ext}\\OpenWithProgids"),
                winreg::enums::KEY_ALL_ACCESS,
            ) {
                let _ = k.delete_value(id);
            }
        }
        for (id, _, _) in PROGIDS {
            let _ = h.delete_subkey_all(format!("Software\\Classes\\{id}"));
        }
        if let Ok(r) = h.open_subkey_with_flags("Software\\RegisteredApplications", winreg::enums::KEY_ALL_ACCESS) {
            for (app, _) in BESCHREIBUNG {
                let _ = r.delete_value(app);
            }
        }
        for (app, _) in BESCHREIBUNG {
            let _ = h.delete_subkey_all(format!("Software\\{app}\\Capabilities"));
            let _ = h.delete_subkey(format!("Software\\{app}"));
        }
        let _ = h.delete_subkey_all(UNINST);
        let _ = h.delete_subkey_all(EIGEN);
        let _ = h.delete_subkey("Software\\Feder");
        let _ = d;
        benachrichtigen();
    }

    fn benachrichtigen() {
        use windows_sys::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as _, SHCNF_IDLIST, std::ptr::null(), std::ptr::null()) };
    }
}
