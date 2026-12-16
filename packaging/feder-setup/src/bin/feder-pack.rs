//! Hängt die vier portablen App-Ordner als Paket an die gebaute feder-setup.exe.
//!
//!   feder-pack --setup feder-setup.exe --version 1.0.10 --out Feder-Office-…-setup.exe \
//!     --app "Feder Text=<Ordner>" --dok "Feder Text=<dokument.ico>" … \
//!     [--datei "Feder Text/neu.docx=<Datei>" …] [--stufe 19]

#[path = "../paket.rs"]
#[allow(dead_code)]
mod paket;

use std::fs::File;
use std::io::{self, Write};
use std::path::PathBuf;

fn main() -> io::Result<()> {
    let mut setup = None;
    let mut version = None;
    let mut out = None;
    let mut stufe = 19;
    let mut apps: Vec<(String, PathBuf)> = Vec::new();
    let mut doks: Vec<(String, PathBuf)> = Vec::new();
    let mut dateien: Vec<(String, PathBuf)> = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut wert = || args.next().expect("Wert fehlt");
        match a.as_str() {
            "--setup" => setup = Some(PathBuf::from(wert())),
            "--version" => version = Some(wert()),
            "--out" => out = Some(PathBuf::from(wert())),
            "--stufe" => stufe = wert().parse().expect("Stufe"),
            "--app" | "--dok" | "--datei" => {
                let w = wert();
                let (n, p) = w.split_once('=').expect("Name=Pfad");
                let ziel = match a.as_str() {
                    "--app" => &mut apps,
                    "--dok" => &mut doks,
                    _ => &mut dateien,
                };
                ziel.push((n.to_string(), PathBuf::from(p)));
            }
            _ => panic!("unbekannt: {a}"),
        }
    }
    let setup = setup.expect("--setup");
    let version = version.expect("--version");
    let out = out.expect("--out");
    assert!(!apps.is_empty(), "--app fehlt");

    // Erst das tar bauen (zählt die entpackte Größe), dann komprimieren.
    let mut tar_daten = Vec::new();
    {
        let mut b = tar::Builder::new(&mut tar_daten);
        b.mode(tar::HeaderMode::Deterministic);
        b.follow_symlinks(true);
        for (name, ordner) in &apps {
            eprintln!("+ {name} aus {}", ordner.display());
            b.append_dir_all(name, ordner)?;
            if let Some((_, ico)) = doks.iter().find(|(n, _)| n == name) {
                b.append_path_with_name(ico, format!("{name}/dokument.ico"))?;
            }
        }
        for (ziel, quelle) in &dateien {
            b.append_path_with_name(quelle, ziel)?;
        }
        b.finish()?;
    }
    let entpackt = tar_daten.len() as u64;
    eprintln!("entpackt {:.1} MB, komprimiere (Stufe {stufe}) …", entpackt as f64 / 1e6);
    let mut enc = zstd::stream::Encoder::new(Vec::new(), stufe)?;
    enc.multithread(std::thread::available_parallelism().map(|n| n.get() as u32).unwrap_or(1))?;
    enc.include_checksum(true)?;
    enc.write_all(&tar_daten)?;
    let komp = enc.finish()?;

    let mut f = File::create(&out)?;
    f.write_all(&std::fs::read(&setup)?)?;
    f.write_all(&komp)?;
    f.write_all(&paket::anhang(&version, entpackt, komp.len() as u64))?;
    f.flush()?;
    eprintln!("fertig: {} ({:.1} MB)", out.display(), (komp.len() as f64) / 1e6);
    Ok(())
}
