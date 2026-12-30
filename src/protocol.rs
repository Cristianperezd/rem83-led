//! Lighting protocol for Sinowealth 258A:0049 keyboards (REM83 "R83-Niemi101" / FL Esports F11).
//!
//! Based on OpenRGB's (disabled) `SinowealthKeyboardController`.
//! Safety strategy:
//!   * The device is only opened if its HID descriptors match exactly
//!     (report 5 = 5-byte feature, report 6 = 1031-byte feature).
//!   * A fixed template is never sent: the keyboard's config block is READ,
//!     only known bytes are changed, and it is written back.
//!   * The block is validated (5A A5 marker) before any write is allowed.
//!   * A backup is saved to disk before the first write.

use anyhow::{bail, Context, Result};
use hidapi::{HidApi, HidDevice};
use std::{path::{Path, PathBuf}, thread, time::Duration};

pub const VID: u16 = 0x258A;
pub const PID: u16 = 0x0049;

pub const CFG_LEN: usize = 1032; // report ID + 1031 bytes
/// Bytes the keyboard actually returns for block B6 (measured on a REM83, report ID included).
const MIN_READ_LEN: usize = 262;
const CMD_READ: u8 = 0x83;
const CMD_WRITE: u8 = 0x03;
const BLOCK_LIGHTING: u8 = 0xB6;

const OFF_MODE: usize = 0x15;
const OFF_MAGIC: usize = 0x0E; // 5A A5

pub const MODES: &[(u8, &str)] = &[
    (0x00, "Off"),
    (0x01, "Static"),
    (0x02, "Breathing"),
    (0x03, "Rainbow"),
    (0x04, "Flash away"),
    (0x05, "Raindrops"),
    (0x06, "Rainbow wheel"),
    (0x07, "Shining ripples"),
    (0x08, "Twinkling stars"),
    (0x09, "Fading shadow"),
    (0x0A, "Retro snake"),
    (0x0B, "Neon stream"),
    (0x0C, "Reactive"),
    (0x0D, "Sine wave"),
    (0x0E, "Scanning"),
    (0x0F, "Rotating windmill"),
    (0x10, "Colorful waterfall"),
    (0x11, "Blossoming"),
    (0x12, "Rotating storm"),
    (0x13, "Collision"),
    (0x14, "Perfect"),
];

pub fn mode_name(m: u8) -> &'static str {
    MODES.iter().find(|(v, _)| *v == m).map(|(_, n)| *n).unwrap_or("Unknown")
}

/// Parses an effect given by number or by name. Case, spaces, `-` and `_` are ignored in names,
/// so "Rainbow wheel", `rainbow-wheel` and `rainbowwheel` are the same effect.
pub fn parse_mode(s: &str) -> Option<u8> {
    if let Ok(n) = s.trim().parse::<u8>() {
        return MODES.iter().any(|(v, _)| *v == n).then_some(n);
    }
    let key = |s: &str| -> String {
        s.chars().filter(|c| !matches!(c, ' ' | '-' | '_')).map(|c| c.to_ascii_lowercase()).collect()
    };
    let wanted = key(s);
    MODES.iter().find(|(_, n)| key(n) == wanted).map(|(v, _)| *v)
}

/// Lighting config block as returned by the keyboard.
#[derive(Clone)]
pub struct LightingConfig(pub Vec<u8>);

/// Editable parameters of a mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModeParams {
    pub brightness: u8, // 0..=4
    pub speed: u8,      // 0..=4
    /// Color style: an index into the keyboard's palette ([`COLORS`]), or [`RAINBOW`].
    pub color: u8,
}

/// The keyboard's built-in palette, in the order stored in block B8 (index = color byte).
pub const COLORS: &[(&str, [u8; 3])] = &[
    ("Red", [255, 0, 0]),
    ("Yellow", [255, 255, 0]),
    ("Green", [0, 255, 0]),
    ("Cyan", [0, 255, 255]),
    ("Blue", [0, 0, 255]),
    ("Magenta", [255, 0, 255]),
    ("White", [255, 255, 255]),
];
/// Color byte for random/rainbow colors.
pub const RAINBOW: u8 = 0x07;

pub fn color_name(c: u8) -> &'static str {
    match c {
        RAINBOW => "Rainbow",
        _ => COLORS.get(c as usize).map_or("Unknown", |(n, _)| n),
    }
}

/// Parses a color name (any case) into its color byte.
pub fn parse_color(s: &str) -> Option<u8> {
    let s = s.to_ascii_lowercase();
    if s == "rainbow" {
        return Some(RAINBOW);
    }
    COLORS.iter().position(|(n, _)| n.to_ascii_lowercase() == s).map(|i| i as u8)
}

impl LightingConfig {
    pub fn validate(&self) -> Result<()> {
        let b = &self.0;
        if b.len() != CFG_LEN {
            bail!("unexpected length: {}", b.len());
        }
        if b[0] != 0x06 {
            bail!("unexpected report ID: 0x{:02X}", b[0]);
        }
        if b[OFF_MAGIC] != 0x5A || b[OFF_MAGIC + 1] != 0xA5 {
            bail!(
                "the block lacks the 5A A5 marker at 0x0E (found {:02X} {:02X}); \
                 unexpected firmware, nothing will be written",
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
            color: self.0[i - 1],
        })
    }

    pub fn set_mode(&mut self, mode: u8) {
        self.0[OFF_MODE] = mode;
    }

    pub fn set_brightness(&mut self, level: u8) -> Result<()> {
        if level > 4 {
            bail!("brightness ranges from 0 to 4");
        }
        let mode = self.mode();
        if mode == 0 {
            bail!("lighting is off; select an effect first");
        }
        let i = Self::param_index(mode).ok_or_else(|| anyhow::anyhow!("unknown effect {mode}"))?;
        // Preserve the speed nibble exactly, even for an unfamiliar firmware value.
        self.0[i] = (self.0[i] & 0xF0) | level;
        Ok(())
    }

    pub fn set_params(&mut self, mode: u8, p: ModeParams) {
        if let Some(i) = Self::param_index(mode) {
            self.0[i] = (p.speed.min(4) << 4) | p.brightness.min(4);
            // Unknown values read from the keyboard are kept as they are.
            if p.color <= RAINBOW {
                self.0[i - 1] = p.color;
            }
        }
    }
}

/// Reading and writing the lighting block. Implemented by [`Keyboard`], and by an in-memory
/// stand-in in the tests.
pub trait Lighting {
    fn read_lighting(&self) -> Result<LightingConfig>;
    fn write_lighting(&self, cfg: &LightingConfig) -> Result<()>;
}

impl Lighting for Keyboard {
    fn read_lighting(&self) -> Result<LightingConfig> {
        Keyboard::read_lighting(self)
    }

    fn write_lighting(&self, cfg: &LightingConfig) -> Result<()> {
        Keyboard::write_lighting(self, cfg)
    }
}

pub struct Keyboard {
    cmd: HidDevice, // collection with report 5 (commands)
    data: HidDevice, // collection with report 6 (1032-byte block)
}

/// Returns (report_id, feature_size_bytes) if the descriptor defines a single feature report.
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
                "no 258A:0049 keyboard with the expected reports was found \
                 (5 = 5 bytes, 6 = 1031 bytes). Nothing was sent."
            ),
        }
    }

    pub fn read_lighting(&self) -> Result<LightingConfig> {
        self.cmd
            .send_feature_report(&[0x05, CMD_READ, BLOCK_LIGHTING, 0, 0, 0])
            .context("sending read command")?;
        thread::sleep(Duration::from_millis(30));
        let mut buf = vec![0u8; CFG_LEN];
        buf[0] = 0x06;
        let n = self.data.get_feature_report(&mut buf).context("reading block")?;
        // The REM83 answers with 262 bytes (report ID included); the rest of the 1031-byte
        // report is never sent and goes back as zeros on write, as in OpenRGB. A shorter
        // answer, or one for another block, is refused so a partial block is never written.
        if n < MIN_READ_LEN {
            bail!("short read from the keyboard ({n} bytes, expected at least {MIN_READ_LEN}); nothing will be written");
        }
        if buf[1] != CMD_READ || buf[2] != BLOCK_LIGHTING {
            bail!(
                "the keyboard answered {:02X} {:02X} instead of {CMD_READ:02X} {BLOCK_LIGHTING:02X}; nothing will be written",
                buf[1],
                buf[2]
            );
        }
        buf.truncate(n);
        buf.resize(CFG_LEN, 0);
        Ok(LightingConfig(buf))
    }

    pub fn write_lighting(&self, cfg: &LightingConfig) -> Result<()> {
        cfg.validate()?;
        let mut buf = cfg.0.clone();
        buf[0] = 0x06;
        buf[1] = CMD_WRITE;
        buf[2] = BLOCK_LIGHTING;
        self.data.send_feature_report(&buf).context("writing block")?;
        Ok(())
    }
}

pub fn backup_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| ".".into());
    let dir = base.join("rem83-led");
    // Migration from the project's former name (r83-led): keeps the original backup.
    let old = base.join("r83-led").join("original.bin");
    let new = dir.join("original.bin");
    if old.exists() && !new.exists() {
        let _ = std::fs::create_dir_all(&dir).and_then(|_| std::fs::copy(&old, &new));
    }
    dir
}

/// Saves a copy of the block. The first time it also creates `original.bin`, which is never overwritten.
pub fn save_backup(cfg: &LightingConfig) -> Result<PathBuf> {
    save_backup_in(&backup_dir(), cfg)
}

pub fn save_backup_in(dir: &Path, cfg: &LightingConfig) -> Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let original = dir.join("original.bin");
    if !original.exists() {
        std::fs::write(&original, &cfg.0)?;
    }
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_millis();
    // Several writes can happen in quick succession; never overwrite.
    let mut path = dir.join(format!("backup-{ts}.bin"));
    let mut n = 1;
    while path.exists() {
        path = dir.join(format!("backup-{ts}-{n}.bin"));
        n += 1;
    }
    std::fs::write(&path, &cfg.0)?;
    Ok(path)
}

pub fn load_backup(path: &Path) -> Result<LightingConfig> {
    let cfg = LightingConfig(std::fs::read(path)?);
    cfg.validate()?;
    Ok(cfg)
}

/// Sort key of an automatic backup's file name, `backup-<milliseconds>[-<n>].bin`.
fn backup_order(name: &str) -> Option<(u128, u32)> {
    let stem = name.strip_prefix("backup-")?.strip_suffix(".bin")?;
    let (ts, n) = stem.split_once('-').unwrap_or((stem, "0"));
    Some((ts.parse().ok()?, n.parse().ok()?))
}

/// The newest automatic backup whose active effect or settings differ from `current`: what the
/// keyboard had before the last change that can be seen. Files that are not valid are skipped.
pub fn previous_settings(dir: &Path, current: &LightingConfig) -> Option<LightingConfig> {
    // Applying the same settings repeatedly leaves equal backups; do not read them all.
    const MAX_READ: usize = 100;
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|e| Some((backup_order(e.file_name().to_str()?)?, e.path())))
        .collect();
    files.sort_unstable_by(|a, b| b.cmp(a));
    let active = |c: &LightingConfig| (c.mode(), c.params(c.mode()));
    files
        .iter()
        .take(MAX_READ)
        .filter_map(|(_, path)| load_backup(path).ok())
        .find(|c| active(c) != active(current))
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
        let p = ModeParams { brightness: 3, speed: 2, color: RAINBOW };
        c.set_params(2, p);
        assert_eq!(c.0[0x29], 0x23); // same index as OpenRGB for mode 2
        assert_eq!(c.0[0x28], 0x07);
        assert_eq!(c.params(2), Some(p));
        c.set_params(2, ModeParams { color: 4, ..p });
        assert_eq!(c.0[0x28], 0x04); // blue
        c.set_params(2, ModeParams { color: 0x30, ..p });
        assert_eq!(c.0[0x28], 0x04); // unknown values never written
    }

    #[test]
    fn brightness_only_changes_the_active_low_nibble() {
        for mode in 1..=20 {
            for level in 0..=4 {
                let mut cfg = LightingConfig(vec![0xA5; CFG_LEN]);
                cfg.set_mode(mode);
                let mut expected = cfg.0.clone();
                expected[0x25 + 2 * mode as usize] = 0xA0 | level;
                cfg.set_brightness(level).unwrap();
                assert_eq!(cfg.0, expected);
            }
        }
    }

    #[test]
    fn invalid_brightness_changes_leave_the_block_intact() {
        for (mode, level) in [(0, 3), (21, 1), (255, 4), (1, 5), (20, 255)] {
            let mut cfg = LightingConfig(vec![0; CFG_LEN]);
            cfg.set_mode(mode);
            let before = cfg.0.clone();
            assert!(cfg.set_brightness(level).is_err());
            assert_eq!(cfg.0, before);
        }
    }

    #[test]
    fn effects_by_number_or_name() {
        assert_eq!(parse_mode("0"), Some(0));
        assert_eq!(parse_mode("20"), Some(0x14));
        assert_eq!(parse_mode("21"), None);
        assert_eq!(parse_mode("-1"), None);
        for name in ["Rainbow wheel", "rainbow-wheel", "RAINBOW_WHEEL", "rainbowwheel"] {
            assert_eq!(parse_mode(name), Some(6), "{name}");
        }
        assert_eq!(parse_mode("rainbow"), Some(3)); // whole names only
        assert_eq!(parse_mode("rain"), None);
        assert_eq!(parse_mode(""), None);
        for (v, n) in MODES {
            assert_eq!(parse_mode(n), Some(*v));
        }
    }

    #[test]
    fn color_names() {
        assert_eq!(parse_color("Blue"), Some(4));
        assert_eq!(parse_color("RAINBOW"), Some(RAINBOW));
        assert_eq!(parse_color("pink"), None);
        assert_eq!(color_name(6), "White");
        assert_eq!(color_name(9), "Unknown");
    }
}
