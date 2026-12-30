// No console window when opening the GUI.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod gui;
mod profiles;
mod protocol;
mod update;
mod updater;
mod watch;

use anyhow::{bail, Result};
use protocol::*;

const USAGE: &str = "\
rem83-led - lighting control for the REM83 keyboard (Sinowealth 258A:0049)

Usage:
  rem83-led                         Open the graphical interface
  rem83-led dump                    Read and print the current settings (read-only)
  rem83-led status                  Show the active effect and its settings (read-only)
  rem83-led brightness <0-4>        Change only the active effect's brightness
  rem83-led modes                   List the effects and their numbers
  rem83-led set <mode> [brightness 0-4] [speed 0-4] [color]
                                    color: red, yellow, green, cyan, blue, magenta,
                                    white or rainbow
  rem83-led restore <file.bin>      Restore a backup
  rem83-led profile                 List the saved profiles
  rem83-led profile save <name> [<mode> <brightness> <speed> <color>]
                                    Save the keyboard's current effect as a profile,
                                    or the given settings
  rem83-led profile apply <name>    Apply a saved profile
  rem83-led profile delete <name>   Delete a saved profile
  rem83-led update                  Install the latest release, if newer
  rem83-led update --check          Only check whether a newer release exists
  rem83-led version                 Print the version
  rem83-led help                    Show this help

<mode> is an effect's number or name, as listed by `rem83-led modes`: 6, rainbow-wheel
or \"Rainbow wheel\".
";

/// With `windows_subsystem = "windows"` the process has no console, so for
/// terminal commands we attach to the console we were launched from.
fn attach_console() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    update::cleanup_previous();
    if args.is_empty() {
        if let Err(e) = gui::run() {
            eprintln!("{e:#}");
        }
        return;
    }
    attach_console();
    if args[0] != "status" {
        println!();
    }
    if let Err(e) = cli(&args) {
        eprintln!("Error: {e:#}");
        std::process::exit(1);
    }
}

/// Reject incomplete or extra arguments before opening a device, changing files or updating.
fn check_args(args: &[String]) -> Result<()> {
    let tail = &args[1..];
    match args[0].as_str() {
        "set" if !(1..=4).contains(&tail.len()) => bail!("expected set <mode> [brightness] [speed] [color]"),
        "set" if parse_mode(&tail[0]) == Some(0) && tail.len() > 1 => bail!("Off takes no settings"),
        "brightness" if tail.len() != 1 => bail!("expected brightness <0-4>"),
        "status" if !tail.is_empty() => bail!("status takes no arguments"),
        "restore" if tail.len() != 1 => bail!("expected restore <file.bin>"),
        "update" if !tail.is_empty() && tail != ["--check"] => bail!("expected update [--check]"),
        "profile" | "profiles" => match tail.first().map(String::as_str) {
            Some("apply" | "delete") if tail.len() != 2 => bail!("expected profile {} <name>", tail[0]),
            Some("list") if tail.len() != 1 => bail!("profile list takes no arguments"),
            _ => {}
        },
        _ => {}
    }
    Ok(())
}

fn cli(args: &[String]) -> Result<()> {
    check_args(args)?;
    match args[0].as_str() {
        "modes" => {
            for (v, n) in MODES {
                println!("{v:>2}  {n}");
            }
        }
        "dump" => {
            let kb = Keyboard::open()?;
            let cfg = kb.read_lighting()?;
            println!("{}", hex(&cfg.0));
            match cfg.validate() {
                Ok(()) => {
                    let m = cfg.mode();
                    println!("\nValidation OK. Current effect: {m} ({})", mode_name(m));
                    for (v, n) in MODES.iter().skip(1) {
                        if let Some(p) = cfg.params(*v) {
                            println!(
                                "  {v:>2} {n:<20} brightness={} speed={} color={}",
                                p.brightness, p.speed, color_name(p.color)
                            );
                        }
                    }
                }
                Err(e) => println!("\nValidation FAILED: {e}"),
            }
        }
        "status" => {
            let cfg = Keyboard::open()?.read_lighting()?;
            println!("{}", status(&cfg)?);
        }
        "brightness" => {
            let level = args[1].parse::<u8>().ok().filter(|v| *v <= 4)
                .ok_or_else(|| anyhow::anyhow!("brightness ranges from 0 to 4"))?;
            let backup = change_lighting(|cfg| cfg.set_brightness(level))?;
            println!("Brightness {level}. Previous settings saved to: {}", backup.display());
        }
        "set" => {
            let mode = effect(&args[1])?;
            let level = |i: usize| -> Result<Option<u8>> {
                match args.get(i).map(|s| s.parse::<u8>()).transpose()? {
                    Some(v) if v > 4 => bail!("brightness and speed range from 0 to 4"),
                    v => Ok(v),
                }
            };
            let (brightness, speed) = (level(2)?, level(3)?);
            let backup = write_effect(mode, |p| {
                if let Some(b) = brightness {
                    p.brightness = b;
                }
                if let Some(s) = speed {
                    p.speed = s;
                }
                if let Some(c) = args.get(4) {
                    p.color = match parse_color(c) {
                        Some(color) => color,
                        // Older spelling: any single color (keeps the current one).
                        None if c.eq_ignore_ascii_case("fixed") => if p.color < RAINBOW { p.color } else { 0 },
                        None => bail!("unknown color `{c}` (red, yellow, green, cyan, blue, magenta, white or rainbow)"),
                    };
                }
                Ok(())
            })?;
            println!("Applied {}. Previous settings saved to: {}", mode_name(mode), backup.display());
        }
        "profile" | "profiles" => profile_cli(&args[1..])?,
        "restore" => {
            let Some(path) = args.get(1) else { bail!("missing file argument") };
            let cfg = load_backup(path.as_ref())?;
            let kb = Keyboard::open()?;
            let current = kb.read_lighting()?;
            current.validate()?;
            let backup = save_backup(&current)?;
            kb.write_lighting(&cfg)?;
            println!("Restored from {path}. Previous settings saved to: {}", backup.display());
        }
        "version" => println!("rem83-led {}", env!("CARGO_PKG_VERSION")),
        "update" => {
            let current = env!("CARGO_PKG_VERSION");
            match updater::check().map_err(anyhow::Error::msg)? {
                None => println!("rem83-led {current} is the latest version."),
                Some(r) if args.get(1).map(String::as_str) == Some("--check") => {
                    println!("rem83-led {} is available (installed: {current}): {}", update::format_version(r.version), r.page_url());
                }
                Some(r) => {
                    println!("Updating rem83-led {current} -> {}...", update::format_version(r.version));
                    updater::install(&r).map_err(anyhow::Error::msg)?;
                    println!("Done. The new version is starting.");
                }
            }
        }
        "help" | "--help" | "-h" => print!("{USAGE}"),
        other => bail!("unknown command `{other}` (see `rem83-led help`)"),
    }
    Ok(())
}

/// Effect argument of a command: its number or its name.
fn effect(s: &str) -> Result<u8> {
    parse_mode(s).ok_or_else(|| anyhow::anyhow!("unknown effect `{s}` (see `rem83-led modes`)"))
}

fn status(cfg: &LightingConfig) -> Result<String> {
    cfg.validate()?;
    let mode = cfg.mode();
    if mode == 0 {
        return Ok(mode_name(mode).to_string());
    }
    let params = cfg.params(mode).ok_or_else(|| anyhow::anyhow!("unknown effect {mode}"))?;
    Ok(profiles::describe(mode, params))
}

/// Edit a copy so a failed edit stops before backup and the backup always contains the original.
fn change_lighting(edit: impl FnOnce(&mut LightingConfig) -> Result<()>) -> Result<std::path::PathBuf> {
    let kb = Keyboard::open()?;
    let current = kb.read_lighting()?;
    current.validate()?;
    let mut cfg = current.clone();
    edit(&mut cfg)?;
    let backup = save_backup(&current)?;
    kb.write_lighting(&cfg)?;
    Ok(backup)
}

fn write_effect(mode: u8, edit: impl FnOnce(&mut ModeParams) -> Result<()>) -> Result<std::path::PathBuf> {
    change_lighting(|cfg| {
        cfg.set_mode(mode);
        if let Some(mut p) = cfg.params(mode) {
            edit(&mut p)?;
            cfg.set_params(mode, p);
        }
        Ok(())
    })
}

fn profile_cli(args: &[String]) -> Result<()> {
    let name = || -> Result<String> {
        match args.get(1) {
            Some(n) => profiles::validate_name(n),
            None => bail!("missing profile name"),
        }
    };
    match args.first().map(String::as_str) {
        None | Some("list") => {
            let list = profiles::load()?;
            if list.is_empty() {
                println!("No saved profiles. Create one with `rem83-led profile save <name>`.");
            }
            for p in &list {
                println!("  {:<w$}  {}", p.name, profiles::describe(p.mode, p.params), w = 20);
            }
        }
        Some("save") => {
            let name = name()?;
            let (mode, params) = match &args[2..] {
                // Without settings: what the keyboard shows now (read-only).
                [] => {
                    let cfg = Keyboard::open()?.read_lighting()?;
                    cfg.validate()?;
                    let mode = cfg.mode();
                    let params = cfg.params(mode).unwrap_or(ModeParams { brightness: 0, speed: 0, color: 0 });
                    (mode, params)
                }
                [mode] if parse_mode(mode) == Some(0) => (0, ModeParams { brightness: 0, speed: 0, color: 0 }),
                [mode, brightness, speed, color] => {
                    let color = parse_color(color).ok_or_else(|| {
                        anyhow::anyhow!("unknown color `{color}` (red, yellow, green, cyan, blue, magenta, white or rainbow)")
                    })?;
                    let params = ModeParams { brightness: brightness.parse()?, speed: speed.parse()?, color };
                    (effect(mode)?, params)
                }
                _ => bail!("give all of <mode> <brightness> <speed> <color>, or none to save the keyboard's current effect"),
            };
            profiles::validate(mode, params)?;
            let profile = profiles::Profile { name: name.clone(), mode, params };
            let (replaced, _) = profiles::update(|list| Ok(profiles::upsert(list, profile)))?;
            let verb = if replaced { "Updated" } else { "Saved" };
            println!("{verb} profile \"{name}\": {}", profiles::describe(mode, params));
        }
        Some("apply") => {
            let name = name()?;
            let Some(p) = profiles::find(&profiles::load()?, &name).cloned() else {
                bail!("no profile named \"{name}\" (see `rem83-led profile`)");
            };
            let backup = write_effect(p.mode, |params| {
                *params = p.params;
                Ok(())
            })?;
            println!("Applied profile \"{}\": {}. Previous settings saved to: {}", p.name, profiles::describe(p.mode, p.params), backup.display());
        }
        Some("delete") => {
            let name = name()?;
            profiles::update(|list| match profiles::remove(list, &name) {
                true => Ok(()),
                false => bail!("no profile named \"{name}\""),
            })?;
            println!("Deleted profile \"{name}\".");
        }
        Some(other) => bail!("unknown profile command `{other}` (list, save, apply or delete)"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_arguments_without_running_commands() {
        let check = |line: &str| {
            let args: Vec<_> = line.split_whitespace().map(String::from).collect();
            check_args(&args)
        };
        for line in [
            "set", "set off 1", "set 0 4 2 pink", "set static 4 2 blue extra",
            "restore a.bin b.bin", "profile apply Night mode", "profiles delete Night mode",
            "update --chek", "update --check extra", "brightness", "brightness 2 3", "status extra",
        ] {
            assert!(check(line).is_err(), "{line}");
        }
        for line in [
            "set off", "set rainbow-wheel 4 2 blue", "restore a.bin", "profile apply Night",
            "profiles delete Night", "update", "update --check", "brightness 0", "status",
        ] {
            assert!(check(line).is_ok(), "{line}");
        }
    }

    #[test]
    fn status_reports_only_the_active_effect() {
        let mut cfg = LightingConfig(vec![0; CFG_LEN]);
        cfg.0[..3].copy_from_slice(&[6, 0x83, 0xB6]);
        assert!(status(&cfg).is_err());
        cfg.0[0x0E..=0x0F].copy_from_slice(&[0x5A, 0xA5]);
        assert_eq!(status(&cfg).unwrap(), "Off");
        cfg.set_mode(6);
        cfg.set_params(6, ModeParams { brightness: 1, speed: 3, color: 4 });
        assert_eq!(status(&cfg).unwrap(), "Rainbow wheel · brightness 1 · speed 3 · Blue");
        cfg.set_mode(21);
        assert!(status(&cfg).is_err());
    }
}
