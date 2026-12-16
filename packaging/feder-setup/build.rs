// Symbol, Versionsangaben und Manifest (asInvoker: Windows soll bei „…setup.exe“ nicht nach
// Administratorrechten fragen, Feder installiert nur für den aktuellen Benutzer).
fn main() {
    println!("cargo:rerun-if-changed=assets/symbole/feder-office.ico");
    println!("cargo:rerun-if-changed=feder-setup.manifest");
    println!("cargo:rerun-if-env-changed=FEDER_VERSION");
    // Zielsystem zählt, nicht das System, auf dem gebaut wird.
    let windows = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    if windows && std::env::var_os("FEDER_OHNE_RESSOURCEN").is_none() {
        let version = std::env::var("FEDER_VERSION").unwrap_or_else(|_| "1.0.0".into());
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/symbole/feder-office.ico")
            .set_manifest_file("feder-setup.manifest")
            .set("ProductName", "Feder Office")
            .set("FileDescription", "Feder Office einrichten")
            .set("CompanyName", "Feder")
            .set("LegalCopyright", "MIT OR Apache-2.0")
            .set("ProductVersion", &version)
            .set("FileVersion", &version);
        res.compile().expect("Windows-Ressourcen");
    }
}
