// Sin ventana de consola al abrir la interfaz gráfica.
#![cfg_attr(windows, windows_subsystem = "windows")]

mod gui;
mod protocol;

use anyhow::{bail, Result};
use protocol::*;

const USAGE: &str = "\
rem83-led - control de iluminación para el teclado REM83 (Sinowealth 258A:0049)

Uso:
  rem83-led                         Abre la interfaz gráfica
  rem83-led dump                    Lee y muestra la configuración (solo lectura)
  rem83-led set <modo> [brillo 0-4] [velocidad 0-4] [color|arcoiris]
  rem83-led restore <archivo.bin>   Restaura una copia de seguridad
  rem83-led modes                   Lista los efectos
";

/// Con `windows_subsystem = "windows"` el proceso no tiene consola: para los
/// comandos de terminal nos enganchamos a la consola desde la que se lanzó.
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
                    println!("\nValidación OK. Modo actual: {m} ({})", mode_name(m));
                    for (v, n) in MODES.iter().skip(1) {
                        if let Some(p) = cfg.params(*v) {
                            println!(
                                "  {v:>2} {n:<24} brillo={} velocidad={} arcoiris={}",
                                p.brightness, p.speed, p.colorful
                            );
                        }
                    }
                }
                Err(e) => println!("\nValidación FALLIDA: {e}"),
            }
        }
        "set" => {
            let mode: u8 = args.get(1).map(|s| s.parse()).transpose()?.unwrap_or(1);
            if mode as usize >= MODES.len() {
                bail!("modo fuera de rango (usa `rem83-led modes`)");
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
                    p.colorful = c.starts_with('a');
                }
                cfg.set_params(mode, p);
            }
            kb.write_lighting(&cfg)?;
            println!("Efecto {} aplicado. Copia previa: {}", mode_name(mode), backup.display());
        }
        "restore" => {
            let Some(path) = args.get(1) else { bail!("falta el archivo") };
            let cfg = load_backup(path.as_ref())?;
            Keyboard::open()?.write_lighting(&cfg)?;
            println!("Restaurado desde {path}");
        }
        _ => print!("{USAGE}"),
    }
    Ok(())
}
