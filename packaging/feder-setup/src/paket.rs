//! Das Paket hinter der setup.exe: [setup.exe][tar, zstd-komprimiert][Anhang].
//!
//! Anhang (am Dateiende, 56 Bytes): Version (32 Bytes, UTF-8, mit Nullen aufgefüllt),
//! entpackte Größe (u64 LE), Länge der komprimierten Daten (u64 LE), Kennung `FEDERPK1`.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub const KENNUNG: &[u8; 8] = b"FEDERPK1";
pub const ANHANG: u64 = 56;

#[derive(Clone, Debug)]
pub struct Paket {
    pub exe: PathBuf,
    /// Wo die komprimierten Daten beginnen (= Länge der eigentlichen setup.exe).
    pub start: u64,
    pub laenge: u64,
    pub entpackt: u64,
    pub version: String,
}

/// Liest den Anhang der Datei; `None`, wenn sie kein Paket trägt (z. B. der Deinstallierer).
pub fn lesen(exe: &Path) -> io::Result<Option<Paket>> {
    let mut f = File::open(exe)?;
    let gesamt = f.metadata()?.len();
    if gesamt < ANHANG {
        return Ok(None);
    }
    f.seek(SeekFrom::Start(gesamt - ANHANG))?;
    let mut a = [0u8; ANHANG as usize];
    f.read_exact(&mut a)?;
    if &a[48..56] != KENNUNG {
        return Ok(None);
    }
    let version = String::from_utf8_lossy(&a[..32]).trim_end_matches('\0').to_string();
    let entpackt = u64::from_le_bytes(a[32..40].try_into().unwrap());
    let laenge = u64::from_le_bytes(a[40..48].try_into().unwrap());
    let start = gesamt
        .checked_sub(ANHANG + laenge)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Paket beschädigt"))?;
    Ok(Some(Paket { exe: exe.to_path_buf(), start, laenge, entpackt, version }))
}

#[allow(dead_code)] // nur feder-pack
pub fn anhang(version: &str, entpackt: u64, laenge: u64) -> Vec<u8> {
    let mut a = vec![0u8; ANHANG as usize];
    let v = version.as_bytes();
    a[..v.len().min(32)].copy_from_slice(&v[..v.len().min(32)]);
    a[32..40].copy_from_slice(&entpackt.to_le_bytes());
    a[40..48].copy_from_slice(&laenge.to_le_bytes());
    a[48..56].copy_from_slice(KENNUNG);
    a
}

/// Zählt gelesene Bytes (entpackt), damit die Oberfläche den Fortschritt zeigen kann.
struct Zaehler<R, F> {
    inner: R,
    gelesen: u64,
    melden: F,
}
impl<R: Read, F: FnMut(u64)> Read for Zaehler<R, F> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.gelesen += n as u64;
        (self.melden)(self.gelesen);
        Ok(n)
    }
}

/// Entpackt alles nach `ziel`. `melden(bytes, pfad)` wird laufend aufgerufen.
pub fn entpacken(
    p: &Paket,
    ziel: &Path,
    mut melden: impl FnMut(u64, Option<&Path>),
) -> io::Result<()> {
    let mut f = File::open(&p.exe)?;
    f.seek(SeekFrom::Start(p.start))?;
    let roh = f.take(p.laenge);
    let dec = zstd::stream::read::Decoder::new(roh)?;
    let stand = std::rc::Rc::new(std::cell::Cell::new(0u64));
    let s2 = stand.clone();
    let z = Zaehler { inner: dec, gelesen: 0, melden: move |n| s2.set(n) };
    let mut ar = tar::Archive::new(z);
    ar.set_preserve_permissions(false);
    ar.set_overwrite(true);
    for e in ar.entries()? {
        let mut e = e?;
        let pfad = e.path()?.into_owned();
        melden(stand.get(), Some(&pfad));
        if !e.unpack_in(ziel)? {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "ungültiger Pfad im Paket"));
        }
        melden(stand.get(), None);
    }
    melden(p.entpackt, None);
    Ok(())
}
