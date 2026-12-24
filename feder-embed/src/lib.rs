//! Feder on Linux is one app: `../feder` draws the bar on the left and the start page, and every
//! open document is one of the four programs (Feder Text, Tabelle, Folie, Leser) running without a
//! window. It gets the window's input over a socket and sends back what it would have painted.
//!
//! In a program:
//! * `run_native` (feature `child`) stands in for `eframe::run_native`. Started on its own, the
//!   program behaves exactly as before; the same goes for Windows, macOS and the browser.
//! * [`embedded`], [`startup`], [`show_document`], [`open_in_feder`], [`new_in_feder`], [`close_document`] and
//!   [`close_window`] let the
//!   user interface hand "another document" to the bar instead of opening it in this one.

#[cfg(all(target_os = "linux", feature = "proto"))]
pub mod proto;

#[cfg(all(target_os = "linux", feature = "child"))]
mod child;

/// Names the shared app's process id for a program started inside it.
pub const ENV_EMBED: &str = "FEDER_EMBED";
/// What a program started without a file opens: `leer`, `vorlage:<id>` or `wiederherstellen`.
pub const ENV_START: &str = "FEDER_START";

/// What a document program asks the shared app for.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "proto", derive(serde::Serialize, serde::Deserialize))]
pub enum Request {
    /// Show this file as an entry of its own.
    Open(String),
    /// A new document of the asking program, from this template if one is given.
    New(Option<String>),
    /// Start the asking program once more to bring back a copy that a crash left behind.
    Recover,
    /// Close this document (File › Close), asking about unsaved changes first.
    Close,
    /// The Close button at the window's top right corner: the whole window is meant.
    CloseWindow,
    /// What the bar shows for this document.
    Document { name: String, path: Option<String>, unsaved: bool },
}

/// The document a program starts with when it was given no file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Startup {
    Blank,
    Template(String),
    /// One unsaved document left by a program that ended unexpectedly. Finding none, the program
    /// just ends ([`nothing_to_recover`]).
    Recover,
}

#[cfg(target_os = "linux")]
static REQUESTS: std::sync::Mutex<Vec<Request>> = std::sync::Mutex::new(Vec::new());

/// Whether this process runs inside the shared app. Programs it starts in turn (a browser, a file
/// manager) inherit the variable but have another parent, so they are not taken for documents.
#[cfg(target_os = "linux")]
pub fn embedded() -> bool {
    static EMBEDDED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *EMBEDDED.get_or_init(|| std::env::var(ENV_EMBED).ok().and_then(|p| p.parse().ok()) == Some(std::os::unix::process::parent_id()))
}

#[cfg(not(target_os = "linux"))]
pub fn embedded() -> bool {
    false
}

/// The new document the shared app asked for, if it started this program.
pub fn startup() -> Option<Startup> {
    if !embedded() {
        return None;
    }
    let start = std::env::var(ENV_START).unwrap_or_default();
    Some(match start.strip_prefix("vorlage:") {
        Some(id) => Startup::Template(id.to_string()),
        None if start == "wiederherstellen" => Startup::Recover,
        None => Startup::Blank,
    })
}

/// Unsaved copies were found: the shared app shows each as an entry of its own. `false`: not
/// inside the shared app, or this program is the one started for it, so open them here.
pub fn recover_in_feder() -> bool {
    if !embedded() || startup() == Some(Startup::Recover) {
        return false;
    }
    recover_next();
    true
}

/// There is another copy than the one this program brought back.
pub fn recover_next() {
    #[cfg(target_os = "linux")]
    if embedded() {
        REQUESTS.lock().unwrap_or_else(|e| e.into_inner()).push(Request::Recover);
    }
}

/// Started to recover, but another program has already taken the copy.
pub fn nothing_to_recover() -> ! {
    std::process::exit(0)
}

/// Tells the bar this document's name, file and whether it has unsaved changes. Call it as often
/// as convenient: only changes are sent.
pub fn show_document(name: &str, path: Option<&str>, unsaved: bool) {
    #[cfg(target_os = "linux")]
    if embedded() {
        static LAST: std::sync::Mutex<Option<Request>> = std::sync::Mutex::new(None);
        let now = Request::Document { name: name.to_string(), path: path.map(str::to_string), unsaved };
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if last.as_ref() != Some(&now) {
            REQUESTS.lock().unwrap_or_else(|e| e.into_inner()).push(now.clone());
            *last = Some(now);
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = (name, path, unsaved);
}

/// Whether the program is past its start-up, during which it opens its own document.
#[cfg(target_os = "linux")]
static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Hands `request` to the shared app; `false` when this program runs on its own and has to do it
/// itself.
fn ask(request: Request) -> bool {
    if !embedded() {
        return false;
    }
    #[cfg(target_os = "linux")]
    if !STARTED.load(std::sync::atomic::Ordering::Relaxed) {
        return false;
    }
    #[cfg(target_os = "linux")]
    REQUESTS.lock().unwrap_or_else(|e| e.into_inner()).push(request);
    #[cfg(not(target_os = "linux"))]
    let _ = request;
    true
}

/// Whether no other document of this shared app has asked for `what` yet, so a question for the
/// person comes up once and not in every document. Always `true` in a program on its own.
pub fn first_time(what: &str) -> bool {
    if !embedded() {
        return true;
    }
    let (Some(dir), Ok(app)) = (std::env::var_os("XDG_RUNTIME_DIR"), std::env::var(ENV_EMBED)) else { return true };
    // The folder is emptied at log-out.
    let mark = std::path::PathBuf::from(dir).join(format!("feder-{app}-{what}"));
    !matches!(std::fs::File::create_new(mark), Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists)
}

/// Show `path` as its own entry in the bar. `false`: not inside the shared app, open it here.
pub fn open_in_feder(path: &str) -> bool {
    ask(Request::Open(path.to_string()))
}

/// Start another new document of this program. `false`: not inside the shared app.
pub fn new_in_feder(template: Option<&str>) -> bool {
    ask(Request::New(template.map(str::to_string)))
}

/// Close this document's entry. `false`: not inside the shared app.
pub fn close_document() -> bool {
    ask(Request::Close)
}

/// The window's Close button: every document closes. `false`: not inside the shared app.
pub fn close_window() -> bool {
    ask(Request::CloseWindow)
}

#[cfg(all(target_os = "linux", feature = "child"))]
pub(crate) fn started() {
    STARTED.store(true, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(all(target_os = "linux", feature = "child"))]
pub(crate) fn take_requests() -> Vec<Request> {
    std::mem::take(&mut *REQUESTS.lock().unwrap_or_else(|e| e.into_inner()))
}

/// `eframe::run_native`, except inside the shared app, where the document has no window of its own.
#[cfg(feature = "child")]
pub fn run_native(app_name: &str, options: eframe::NativeOptions, app_creator: eframe::AppCreator<'_>) -> eframe::Result {
    #[cfg(target_os = "linux")]
    if embedded() {
        return child::run(&options, app_creator);
    }
    eframe::run_native(app_name, options, app_creator)
}
