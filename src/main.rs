// No console window when opening the GUI.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod gui;
mod protocol;

use anyhow::{bail, Result};
use protocol::*;

const USAGE: &str = "\
rem83-led - lighting control for the REM83 keyboard (Sinowealth 258A:0049)

Usage:
  rem83-led                         Open the graphical interface
  rem83-led dump                    Read and print the current settings (read-only)
  rem83-led modes                   List the effects and their numbers
  rem83-led set <mode> [brightness 0-4] [speed 0-4] [fixed|rainbow]
  rem83-led restore <file.bin>      Restore a backup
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
                                "  {v:>2} {n:<20} brightness={} speed={} rainbow={}",
                                p.brightness, p.speed, p.colorful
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
            let kb = Keyboard::open()?;
            let mut cfg = kb.read_lighting()?;
            cfg.validate()?;
            let backup = save_backup(&cfg)?;
            cfg.set_mode(mode);
            if let Some(mut p) = cfg.params(mode) {
                if let Some(b) = args.get(2) {
                    p.brightness = b.parse::<u8>()?.min(4);
                }
                if let Some(s) = args.get(3) {
                    p.speed = s.parse::<u8>()?.min(4);
                }
                if let Some(c) = args.get(4) {
                    p.colorful = c.starts_with('r');
                }
                cfg.set_params(mode, p);
            }
            kb.write_lighting(&cfg)?;
            println!("Applied {}. Previous settings saved to: {}", mode_name(mode), backup.display());
        }
        "restore" => {
            let Some(path) = args.get(1) else { bail!("missing file argument") };
            let cfg = load_backup(path.as_ref())?;
            Keyboard::open()?.write_lighting(&cfg)?;
            println!("Restored from {path}");
        }
        _ => print!("{USAGE}"),
    }
    Ok(())
}
