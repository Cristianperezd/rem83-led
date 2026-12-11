mod gui;
mod protocol;

use anyhow::{bail, Result};
use protocol::*;

const USAGE: &str = "\
r83-led - control de LEDs para el teclado R83 (Sinowealth 258A:0049)

Uso:
  r83-led                       Abre la interfaz gráfica
  r83-led dump                  Lee y muestra la configuración (solo lectura)
  r83-led set <modo> [brillo 0-4] [velocidad 0-4] [color|arcoiris]
  r83-led restore <archivo.bin> Restaura una copia de seguridad
  r83-led modes                 Lista los modos
";

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None => gui::run(),
        Some("modes") => {
            for (v, n) in MODES {
                println!("{v:>2}  {n}");
            }
            Ok(())
        }
        Some("dump") => {
            let kb = Keyboard::open()?;
            let cfg = kb.read_lighting()?;
            println!("{}", hex(&cfg.0));
            match cfg.validate() {
                Ok(()) => {
                    let m = cfg.mode();
                    println!("\nValidación OK. Modo actual: {m} ({})", mode_name(m));
                    for (v, n) in MODES.iter().skip(1) {
                        if let Some(p) = cfg.params(*v) {
                            println!("  {v:>2} {n:<24} brillo={} velocidad={} arcoiris={}", p.brightness, p.speed, p.colorful);
                        }
                    }
                }
                Err(e) => println!("\nValidación FALLIDA: {e}"),
            }
            Ok(())
        }
        Some("set") => {
            let mode: u8 = args.get(1).map(|s| s.parse()).transpose()?.unwrap_or(1);
            if mode as usize >= MODES.len() {
                bail!("modo fuera de rango (usa `r83-led modes`)");
            }
            let kb = Keyboard::open()?;
            let mut cfg = kb.read_lighting()?;
            cfg.validate()?;
            let backup = save_backup(&cfg)?;
            cfg.set_mode(mode);
            if let Some(mut p) = cfg.params(mode) {
                if let Some(b) = args.get(2) { p.brightness = b.parse::<u8>()?.min(4); }
                if let Some(s) = args.get(3) { p.speed = s.parse::<u8>()?.min(4); }
                if let Some(c) = args.get(4) { p.colorful = c.starts_with('a'); }
                cfg.set_params(mode, p);
            }
            kb.write_lighting(&cfg)?;
            println!("Modo {} aplicado. Copia previa: {}", mode_name(mode), backup.display());
            Ok(())
        }
        Some("restore") => {
            let Some(path) = args.get(1) else { bail!("falta el archivo") };
            let cfg = load_backup(path.as_ref())?;
            Keyboard::open()?.write_lighting(&cfg)?;
            println!("Restaurado desde {path}");
            Ok(())
        }
        _ => {
            print!("{USAGE}");
            Ok(())
        }
    }
}
