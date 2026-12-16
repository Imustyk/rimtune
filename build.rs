//! Embeds the application icon and file details in the Windows executable.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("assets/icon.ico")
        .set("ProductName", "RimTune")
        .set("FileDescription", "RimTune")
        .set("LegalCopyright", "Copyright (C) 2026 Igor Musteata and contributors, GPL-3.0-or-later");
    // The app works without an icon, so a missing resource compiler is not fatal.
    if let Err(error) = resource.compile() {
        println!("cargo:warning=could not embed the icon: {error}");
    }
}
