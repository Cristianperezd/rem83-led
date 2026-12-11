//! REM83 LED's update policy on top of [`crate::update`]: which asset to fetch, how to
//! install it, and the "check for updates" setting.

use crate::update::{self, Release};
use std::path::PathBuf;
use std::process::Command;

pub const REPO: &str = "Cristianperezd/rem83-led";

/// Installed with the Inno Setup installer (as opposed to the portable exe).
pub fn installed() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.join("unins000.exe").exists()))
        .unwrap_or(false)
}

pub fn check() -> Result<Option<Release>, String> {
    update::check(REPO)
}

/// Downloads and verifies the new version, then starts it. The caller must exit right after
/// `Ok`, so the installer can replace the files (or the new portable exe takes over).
pub fn install(r: &Release) -> Result<(), String> {
    let v = update::format_version(r.version);
    if installed() {
        let name = format!("rem83-led-setup-{v}.exe");
        let bytes = r.download_verified(&name)?;
        let path = std::env::temp_dir().join(&name);
        std::fs::write(&path, bytes).map_err(|e| format!("cannot save the installer: {e}"))?;
        // Silent setup: shows only a progress window and starts the app again when done.
        Command::new(&path)
            .args(["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART"])
            .spawn()
            .map_err(|e| format!("cannot start the installer: {e}"))?;
    } else {
        let bytes = r.download_verified(&format!("rem83-led-portable-{v}.exe"))?;
        let exe = update::replace_running_exe(&bytes)?;
        Command::new(exe).spawn().map_err(|e| format!("cannot start the new version: {e}"))?;
    }
    Ok(())
}

fn settings_path() -> PathBuf {
    crate::protocol::backup_dir().join("settings.txt")
}

/// Whether to look for a new release when the app starts (on unless turned off).
pub fn auto_check() -> bool {
    std::fs::read_to_string(settings_path())
        .map(|s| !s.lines().any(|l| l.replace(' ', "") == "check_updates=false"))
        .unwrap_or(true)
}

pub fn set_auto_check(on: bool) {
    let path = settings_path();
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    let mut out: String = old
        .lines()
        .filter(|l| !l.replace(' ', "").starts_with("check_updates="))
        .map(|l| format!("{l}\n"))
        .collect();
    out += &format!("check_updates = {on}\n");
    let _ = std::fs::create_dir_all(path.parent().unwrap_or(&path));
    let _ = std::fs::write(path, out);
}
