// No console window when opening the GUI.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod gui;
mod protocol;
mod update;
mod updater;

use anyhow::{bail, Result};
use protocol::*;

const USAGE: &str = "\
rem83-led - lighting control for the REM83 keyboard (Sinowealth 258A:0049)

Usage:
  rem83-led                         Open the graphical interface
  rem83-led dump                    Read and print the current settings (read-only)
  rem83-led modes                   List the effects and their numbers
  rem83-led set <mode> [brightness 0-4] [speed 0-4] [color]
                                    color: red, yellow, green, cyan, blue, magenta,
                                    white or rainbow
  rem83-led restore <file.bin>      Restore a backup
  rem83-led update                  Install the latest release, if newer
  rem83-led update --check          Only check whether a newer release exists
  rem83-led version                 Print the version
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
    println!();
    if let Err(e) = cli(&args) {
        eprintln!("Error: {e:#}");
        std::process::exit(1);
    }
}

fn cli(args: &[String]) -> Result<()> {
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
        "set" => {
            let mode: u8 = args.get(1).map(|s| s.parse()).transpose()?.unwrap_or(1);
            if mode as usize >= MODES.len() {
                bail!("effect out of range (see `rem83-led modes`)");
            }
            let level = |i: usize| -> Result<Option<u8>> {
                match args.get(i).map(|s| s.parse::<u8>()).transpose()? {
                    Some(v) if v > 4 => bail!("brightness and speed range from 0 to 4"),
                    v => Ok(v),
                }
            };
            let (brightness, speed) = (level(2)?, level(3)?);
            let kb = Keyboard::open()?;
            let mut cfg = kb.read_lighting()?;
            cfg.validate()?;
            let backup = save_backup(&cfg)?;
            cfg.set_mode(mode);
            if let Some(mut p) = cfg.params(mode) {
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
                cfg.set_params(mode, p);
            }
            kb.write_lighting(&cfg)?;
            println!("Applied {}. Previous settings saved to: {}", mode_name(mode), backup.display());
        }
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
        _ => print!("{USAGE}"),
    }
    Ok(())
}
