//! Protocolo de iluminación para teclados Sinowealth 258A:0049 (R83-Niemi101 / FL Esports F11).
//!
//! Basado en el controlador (desactivado) de OpenRGB `SinowealthKeyboardController`.
//! Estrategia de seguridad:
//!   * Solo se abre el dispositivo si los descriptores HID coinciden exactamente
//!     (reporte 5 = 5 bytes de feature, reporte 6 = 1031 bytes de feature).
//!   * Nunca se envía una plantilla fija: se LEE el bloque de configuración del
//!     teclado, se cambian solo los bytes conocidos y se vuelve a escribir.
//!   * El bloque se valida (marcas 5A A5) antes de permitir cualquier escritura.
//!   * Antes de la primera escritura se guarda una copia de seguridad en disco.

use anyhow::{bail, Context, Result};
use hidapi::{HidApi, HidDevice};
use std::{path::PathBuf, thread, time::Duration};

pub const VID: u16 = 0x258A;
pub const PID: u16 = 0x0049;

pub const CFG_LEN: usize = 1032; // ID de reporte + 1031 bytes
const CMD_READ: u8 = 0x83;
const CMD_WRITE: u8 = 0x03;
const BLOCK_LIGHTING: u8 = 0xB6;

const OFF_MODE: usize = 0x15;
const OFF_MAGIC: usize = 0x0E; // 5A A5

pub const MODES: &[(u8, &str)] = &[
    (0x00, "Apagado"),
    (0x01, "Estático"),
    (0x02, "Respiración"),
    (0x03, "Arcoíris"),
    (0x04, "Flash away"),
    (0x05, "Gotas de lluvia"),
    (0x06, "Rueda arcoíris"),
    (0x07, "Ondas brillantes"),
    (0x08, "Estrellas"),
    (0x09, "Sombra que desaparece"),
    (0x0A, "Serpiente retro"),
    (0x0B, "Corriente de neón"),
    (0x0C, "Reacción al pulsar"),
    (0x0D, "Onda senoidal"),
    (0x0E, "Escaneo"),
    (0x0F, "Molino giratorio"),
    (0x10, "Cascada de colores"),
    (0x11, "Florecer"),
    (0x12, "Tormenta giratoria"),
    (0x13, "Colisión"),
    (0x14, "Perfect"),
];

pub fn mode_name(m: u8) -> &'static str {
    MODES.iter().find(|(v, _)| *v == m).map(|(_, n)| *n).unwrap_or("Desconocido")
}

/// Bloque de configuración de iluminación tal como lo devuelve el teclado.
#[derive(Clone)]
pub struct LightingConfig(pub Vec<u8>);

/// Parámetros editables de un modo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModeParams {
    pub brightness: u8, // 0..=4
    pub speed: u8,      // 0..=4
    pub colorful: bool, // true = colores aleatorios/arcoíris
}

impl LightingConfig {
    pub fn validate(&self) -> Result<()> {
        let b = &self.0;
        if b.len() != CFG_LEN {
            bail!("longitud inesperada: {}", b.len());
        }
        if b[0] != 0x06 {
            bail!("ID de reporte inesperado: 0x{:02X}", b[0]);
        }
        if b[OFF_MAGIC] != 0x5A || b[OFF_MAGIC + 1] != 0xA5 {
            bail!(
                "el bloque no tiene la marca 5A A5 en 0x0E (tiene {:02X} {:02X}); \
                 el firmware no es el esperado, no se escribirá nada",
                b[OFF_MAGIC],
                b[OFF_MAGIC + 1]
            );
        }
        Ok(())
    }

    pub fn mode(&self) -> u8 {
        self.0[OFF_MODE]
    }

    fn param_index(mode: u8) -> Option<usize> {
        // OpenRGB: idx = 0x29 + (mode - 2) * 2  ->  0x25 + mode * 2
        (1..=0x14).contains(&mode).then(|| 0x25 + mode as usize * 2)
    }

    pub fn params(&self, mode: u8) -> Option<ModeParams> {
        let i = Self::param_index(mode)?;
        let v = self.0[i];
        Some(ModeParams {
            brightness: v & 0x0F,
            speed: v >> 4,
            colorful: self.0[i - 1] == 0x07,
        })
    }

    pub fn set_mode(&mut self, mode: u8) {
        self.0[OFF_MODE] = mode;
    }

    pub fn set_params(&mut self, mode: u8, p: ModeParams) {
        if let Some(i) = Self::param_index(mode) {
            self.0[i] = (p.speed.min(4) << 4) | p.brightness.min(4);
            self.0[i - 1] = if p.colorful { 0x07 } else { 0x00 };
        }
    }
}

pub struct Keyboard {
    cmd: HidDevice, // colección con reporte 5 (comandos)
    data: HidDevice, // colección con reporte 6 (bloque de 1032 bytes)
}

/// Devuelve (id_reporte, tamaño_feature_en_bytes) si el descriptor define un único reporte feature.
fn feature_report(desc: &[u8]) -> Option<(u8, usize)> {
    let mut id = None;
    let mut size = 0usize;
    let mut count = 0usize;
    let mut i = 0;
    let mut feature = None;
    while i < desc.len() {
        let prefix = desc[i];
        let len = match prefix & 0x03 {
            3 => 4,
            n => n as usize,
        };
        let val = desc[i + 1..(i + 1 + len).min(desc.len())]
            .iter()
            .rev()
            .fold(0usize, |a, b| (a << 8) | *b as usize);
        match prefix & 0xFC {
            0x84 => id = Some(val as u8),
            0x74 => size = val,
            0x94 => count = val,
            0xB0 => feature = Some(size * count / 8),
            _ => {}
        }
        i += 1 + len;
    }
    Some((id?, feature?))
}

impl Keyboard {
    pub fn open() -> Result<Self> {
        let api = HidApi::new()?;
        let mut cmd = None;
        let mut data = None;
        for info in api
            .device_list()
            .filter(|d| d.vendor_id() == VID && d.product_id() == PID && d.usage_page() == 0xFF00)
        {
            let Ok(dev) = info.open_device(&api) else { continue };
            let mut buf = [0u8; 4096];
            let Ok(n) = dev.get_report_descriptor(&mut buf) else { continue };
            match feature_report(&buf[..n]) {
                Some((0x05, 5)) => cmd = Some(dev),
                Some((0x06, 1031)) => data = Some(dev),
                _ => {}
            }
        }
        match (cmd, data) {
            (Some(cmd), Some(data)) => Ok(Self { cmd, data }),
            _ => bail!(
                "no se encontró un teclado 258A:0049 con los reportes esperados \
                 (5 = 5 bytes, 6 = 1031 bytes). No se envió nada."
            ),
        }
    }

    pub fn read_lighting(&self) -> Result<LightingConfig> {
        self.cmd
            .send_feature_report(&[0x05, CMD_READ, BLOCK_LIGHTING, 0, 0, 0])
            .context("enviando comando de lectura")?;
        thread::sleep(Duration::from_millis(30));
        let mut buf = vec![0u8; CFG_LEN];
        buf[0] = 0x06;
        let n = self.data.get_feature_report(&mut buf).context("leyendo bloque")?;
        buf.truncate(n.max(1));
        buf.resize(CFG_LEN, 0);
        Ok(LightingConfig(buf))
    }

    pub fn write_lighting(&self, cfg: &LightingConfig) -> Result<()> {
        cfg.validate()?;
        let mut buf = cfg.0.clone();
        buf[0] = 0x06;
        buf[1] = CMD_WRITE;
        buf[2] = BLOCK_LIGHTING;
        self.data.send_feature_report(&buf).context("escribiendo bloque")?;
        Ok(())
    }
}

pub fn backup_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| ".".into());
    let dir = base.join("rem83-led");
    // Migración desde el nombre anterior del proyecto (r83-led): conserva la copia original.
    let old = base.join("r83-led").join("original.bin");
    let new = dir.join("original.bin");
    if old.exists() && !new.exists() {
        let _ = std::fs::create_dir_all(&dir).and_then(|_| std::fs::copy(&old, &new));
    }
    dir
}

/// Guarda una copia del bloque. La primera vez también crea `original.bin`, que nunca se sobrescribe.
pub fn save_backup(cfg: &LightingConfig) -> Result<PathBuf> {
    let dir = backup_dir();
    std::fs::create_dir_all(&dir)?;
    let original = dir.join("original.bin");
    if !original.exists() {
        std::fs::write(&original, &cfg.0)?;
    }
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    let path = dir.join(format!("backup-{ts}.bin"));
    std::fs::write(&path, &cfg.0)?;
    Ok(path)
}

pub fn load_backup(path: &std::path::Path) -> Result<LightingConfig> {
    let cfg = LightingConfig(std::fs::read(path)?);
    cfg.validate()?;
    Ok(cfg)
}

pub fn hex(b: &[u8]) -> String {
    b.chunks(16)
        .enumerate()
        .map(|(i, c)| {
            format!(
                "{:04X}: {}",
                i * 16,
                c.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ")
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_descriptors_from_device() {
        let col5 = [
            0x06, 0x00, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x85, 0x05, 0x19, 0x01, 0x29, 0x02, 0x15,
            0x00, 0x26, 0xFF, 0x00, 0x75, 0x08, 0x95, 0x05, 0xB1, 0x02, 0xC0,
        ];
        let col6 = [
            0x06, 0x00, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x85, 0x06, 0x19, 0x01, 0x29, 0x02, 0x15,
            0x00, 0x26, 0xFF, 0x00, 0x75, 0x08, 0x96, 0x07, 0x04, 0xB1, 0x02, 0xC0,
        ];
        let col3 = [
            0x06, 0x00, 0xFF, 0x09, 0x01, 0xA1, 0x01, 0x85, 0x03, 0x09, 0x2F, 0x15, 0x00, 0x26,
            0xFF, 0x00, 0x75, 0x08, 0x95, 0x03, 0x81, 0x02, 0xC0,
        ];
        assert_eq!(feature_report(&col5), Some((5, 5)));
        assert_eq!(feature_report(&col6), Some((6, 1031)));
        assert_eq!(feature_report(&col3), None);
    }

    #[test]
    fn param_roundtrip() {
        let mut b = vec![0u8; CFG_LEN];
        b[0] = 6;
        b[0x0E] = 0x5A;
        b[0x0F] = 0xA5;
        let mut c = LightingConfig(b);
        c.validate().unwrap();
        let p = ModeParams { brightness: 3, speed: 2, colorful: true };
        c.set_params(2, p);
        assert_eq!(c.0[0x29], 0x23); // mismo índice que OpenRGB para el modo 2
        assert_eq!(c.0[0x28], 0x07);
        assert_eq!(c.params(2), Some(p));
    }
}
