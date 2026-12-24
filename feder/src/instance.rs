//! One Feder at a time: a second launch (a double-click in the file manager) hands its files to
//! the window that is already open.

use std::io::{BufRead as _, BufReader, Write as _};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// What a launch asks for.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Launch {
    pub files: Vec<PathBuf>,
    /// A new empty file of this program (`--neu text`).
    pub new: Option<String>,
}

pub enum Claim {
    HandedOver,
    First(Option<Receiver<Launch>>),
}

/// The socket's place: a folder only this user can use.
fn socket() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|p| p.is_absolute()).map(|d| d.join("feder.socket"))
}

fn hand_over(path: &std::path::Path, launch: &Launch) -> std::io::Result<()> {
    let mut s = UnixStream::connect(path)?;
    s.set_read_timeout(Some(Duration::from_secs(3)))?;
    s.set_write_timeout(Some(Duration::from_secs(3)))?;
    let mut line = serde_json::to_vec(launch)?;
    line.push(b'\n');
    s.write_all(&line)?;
    // Its answer: a window that is hanging doesn't swallow the file.
    let mut ok = String::new();
    BufReader::new(s).read_line(&mut ok)?;
    if ok.trim() == "ok" { Ok(()) } else { Err(std::io::ErrorKind::InvalidData.into()) }
}

pub fn claim(launch: &Launch, wake: impl Fn() + Send + 'static) -> Claim {
    let Some(path) = socket() else { return Claim::First(None) };
    if hand_over(&path, launch).is_ok() {
        return Claim::HandedOver;
    }
    // Nobody answered: what is there is left over.
    let _ = std::fs::remove_file(&path);
    let listener = match UnixListener::bind(&path) {
        Ok(l) => l,
        Err(e) => {
            log::warn!("{}: {e}", path.display());
            return Claim::First(None);
        }
    };
    let (tx, rx) = channel();
    let spawned = std::thread::Builder::new().name("weitere Starts".into()).spawn(move || {
        for s in listener.incoming().flatten() {
            let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
            let mut line = String::new();
            let mut reader = BufReader::new(s);
            if reader.read_line(&mut line).is_err() {
                continue;
            }
            if let Ok(launch) = serde_json::from_str::<Launch>(&line) {
                let _ = reader.get_mut().write_all(b"ok\n");
                if tx.send(launch).is_err() {
                    return;
                }
                wake();
            }
        }
    });
    Claim::First(spawned.is_ok().then_some(rx))
}
