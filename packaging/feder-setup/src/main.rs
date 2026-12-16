//! Feder Office einrichten: eigener Installer im dunklen Feder-Stil (Entwurf C, Lia 16.12.).
//!
//! Die setup.exe trägt die vier Apps als Paket am Dateiende (siehe `paket.rs`, gebaut von
//! `feder-pack`). Ohne Paket (als „Feder deinstallieren.exe“ im Programmordner) entfernt sie
//! Feder Office wieder.
//!
//! Aufruf: `setup.exe` · `setup.exe /S` (ohne Fenster) · `Feder deinstallieren.exe [/S]`

#![windows_subsystem = "windows"]

mod paket;
mod system;
mod ui;

use std::path::PathBuf;

pub enum Modus {
    Installieren(paket::Paket),
    Entfernen(PathBuf),
    /// Weder Paket noch Installation gefunden.
    Nichts,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let hat = |a: &str| args.iter().any(|x| x.eq_ignore_ascii_case(a));
    let wert = |a: &str| args.iter().position(|x| x == a).and_then(|i| args.get(i + 1)).map(PathBuf::from);
    let still = hat("/S") || hat("--still");
    let exe = std::env::current_exe().expect("eigener Pfad");

    let paket = if hat("--deinstallieren") { None } else { paket::lesen(&exe).ok().flatten() };
    let modus = match paket {
        Some(p) => Modus::Installieren(p),
        None => {
            let ordner = wert("--ordner")
                .or_else(system::bisheriger_ordner)
                .or_else(|| exe.parent().map(|p| p.to_path_buf()));
            match ordner {
                Some(o) if o.join(system::APPS[0].name).exists() => {
                    if !hat("--temp-kopie") && !still && system::aus_temp_neu_starten(&o).unwrap_or(false) {
                        return;
                    }
                    Modus::Entfernen(o)
                }
                _ => Modus::Nichts,
            }
        }
    };

    if still {
        let stand = system::Geteilt::default();
        match &modus {
            Modus::Installieren(p) => {
                let o = system::Optionen { ordner: system::standard_ordner(), desktop: true };
                system::installieren(p, &o, &stand);
            }
            Modus::Entfernen(o) => system::entfernen(o, &stand),
            Modus::Nichts => std::process::exit(2),
        }
        let fehler = stand.lock().unwrap().fehler.clone();
        if let Some(f) = fehler {
            eprintln!("{f}");
            std::process::exit(1);
        }
        return;
    }

    let temp_kopie = hat("--temp-kopie");
    ui::starten(modus);
    if temp_kopie {
        system::temp_kopie_aufraeumen();
    }
}
