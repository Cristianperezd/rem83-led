//! Named lighting profiles: an effect with its brightness, speed and color, saved on this PC so
//! it can be applied again in one step.
//!
//! Profiles only describe settings the app already writes (effect, brightness, speed and
//! palette color in block `B6`); applying one goes through the same read-modify-write path,
//! with a backup, as any other change.
//!
//! They are stored in `%APPDATA%\rem83-led\profiles.txt`, one per line:
//! `name<TAB>effect<TAB>brightness<TAB>speed<TAB>color`. A file that cannot be read is
//! reported and never overwritten.

use crate::protocol::{backup_dir, color_name, mode_name, parse_color, ModeParams, MODES, RAINBOW};
use anyhow::{bail, Context, Result};
use std::path::PathBuf;

pub const MAX_NAME_LEN: usize = 32;

const HEADER: &str = "\
# REM83 LED profiles: name<TAB>effect<TAB>brightness<TAB>speed<TAB>color
# Effects are numbered as in `rem83-led modes`; brightness and speed range from 0 to 4.
";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    pub mode: u8,
    pub params: ModeParams,
}

pub fn path() -> PathBuf {
    backup_dir().join("profiles.txt")
}

/// Trims a profile name and checks it can be stored: not empty, at most [`MAX_NAME_LEN`]
/// characters and no tabs, line breaks or other control characters.
pub fn validate_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        bail!("the profile name is empty");
    }
    if name.chars().count() > MAX_NAME_LEN {
        bail!("the profile name is longer than {MAX_NAME_LEN} characters");
    }
    if name.chars().any(char::is_control) {
        bail!("the profile name cannot contain tabs or line breaks");
    }
    Ok(name.to_string())
}

/// Checks the values a profile would write: a known effect, brightness and speed from 0 to 4.
pub fn validate(mode: u8, p: ModeParams) -> Result<()> {
    if mode as usize >= MODES.len() {
        bail!("effect {mode} out of range (see `rem83-led modes`)");
    }
    if p.brightness > 4 || p.speed > 4 {
        bail!("brightness and speed range from 0 to 4");
    }
    Ok(())
}

/// One-line summary of an effect and its settings.
pub fn describe(mode: u8, p: ModeParams) -> String {
    if mode == 0 {
        return mode_name(mode).to_string();
    }
    format!("{} · brightness {} · speed {} · {}", mode_name(mode), p.brightness, p.speed, color_name(p.color))
}

/// Color as stored in the file: its name, or the raw byte if the keyboard reported an
/// unknown one (applying such a profile keeps the keyboard's current color).
fn format_color(c: u8) -> String {
    if c <= RAINBOW { color_name(c).to_ascii_lowercase() } else { c.to_string() }
}

fn parse_line(line: &str) -> Result<Profile> {
    let fields: Vec<&str> = line.split('\t').collect();
    let [name, mode, brightness, speed, color] = fields[..] else {
        bail!("expected 5 tab-separated fields, found {}", fields.len());
    };
    let name = validate_name(name)?;
    let num = |s: &str, what: &str| s.trim().parse::<u8>().with_context(|| format!("invalid {what} `{s}`"));
    let mode = num(mode, "effect")?;
    let color = parse_color(color.trim()).map_or_else(|| num(color, "color"), Ok)?;
    let params = ModeParams { brightness: num(brightness, "brightness")?, speed: num(speed, "speed")?, color };
    validate(mode, params)?;
    Ok(Profile { name, mode, params })
}

/// Parses the profiles file. Blank lines and lines starting with `#` are ignored; any other
/// invalid line is an error, so a hand-edited file is never silently truncated.
pub fn parse(text: &str) -> Result<Vec<Profile>> {
    let mut list: Vec<Profile> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let line = line.trim_end_matches('\r');
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        let p = parse_line(line).with_context(|| format!("{} line {}", path().display(), i + 1))?;
        upsert(&mut list, p);
    }
    Ok(list)
}

pub fn serialize(list: &[Profile]) -> String {
    let mut out = HEADER.to_string();
    for p in list {
        let ModeParams { brightness, speed, color } = p.params;
        out += &format!("{}\t{}\t{brightness}\t{speed}\t{}\n", p.name, p.mode, format_color(color));
    }
    out
}

/// Reads the saved profiles; none if the file does not exist yet.
pub fn load() -> Result<Vec<Profile>> {
    match std::fs::read_to_string(path()) {
        Ok(text) => parse(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e).with_context(|| format!("cannot read {}", path().display())),
    }
}

pub fn save(list: &[Profile]) -> Result<()> {
    let path = path();
    std::fs::create_dir_all(backup_dir())?;
    // Write to a temporary file first, so a failed write never leaves a truncated file.
    let tmp = path.with_extension("txt.tmp");
    std::fs::write(&tmp, serialize(list))?;
    std::fs::rename(&tmp, &path).with_context(|| format!("cannot write {}", path.display()))
}

/// Finds a profile by name, ignoring case.
pub fn find<'a>(list: &'a [Profile], name: &str) -> Option<&'a Profile> {
    let name = name.trim();
    list.iter().find(|p| p.name.eq_ignore_ascii_case(name))
}

/// Adds a profile, or replaces the one with the same name (ignoring case). Returns whether
/// one was replaced.
pub fn upsert(list: &mut Vec<Profile>, profile: Profile) -> bool {
    match list.iter_mut().find(|p| p.name.eq_ignore_ascii_case(&profile.name)) {
        Some(existing) => {
            *existing = profile;
            true
        }
        None => {
            list.push(profile);
            false
        }
    }
}

/// Removes a profile by name (ignoring case). Returns whether it existed.
pub fn remove(list: &mut Vec<Profile>, name: &str) -> bool {
    let before = list.len();
    list.retain(|p| !p.name.eq_ignore_ascii_case(name.trim()));
    list.len() != before
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(name: &str, mode: u8, brightness: u8, speed: u8, color: u8) -> Profile {
        Profile { name: name.into(), mode, params: ModeParams { brightness, speed, color } }
    }

    #[test]
    fn roundtrip() {
        let list = vec![
            profile("Gaming", 3, 4, 2, RAINBOW),
            profile("Night mode", 1, 1, 0, 4),
            profile("Off", 0, 0, 0, 0),
            profile("Odd color", 2, 3, 3, 0x30),
        ];
        let text = serialize(&list);
        assert!(text.contains("Gaming\t3\t4\t2\trainbow\n"));
        assert!(text.contains("Night mode\t1\t1\t0\tblue\n"));
        assert!(text.contains("Odd color\t2\t3\t3\t48\n"));
        assert_eq!(parse(&text).unwrap(), list);
    }

    #[test]
    fn parses_hand_edited_files() {
        let text = "# comment\r\n\r\n  Work \t1\t4\t2\tWhite\r\nwork\t2\t3\t1\tred\n";
        // Trimmed names, any case for colors, CRLF line endings; a repeated name replaces
        // the earlier entry.
        assert_eq!(parse(text).unwrap(), vec![profile("work", 2, 3, 1, 0)]);
    }

    #[test]
    fn rejects_invalid_lines() {
        for line in [
            "Name\t3\t4\t2",            // missing field
            "Name\t3\t4\t2\trainbow\tx", // extra field
            "Name\t21\t4\t2\trainbow",   // effect out of range
            "Name\t3\t5\t2\trainbow",    // brightness out of range
            "Name\t3\t4\t9\trainbow",    // speed out of range
            "Name\t3\t4\t2\tpink",       // unknown color name
            "\t3\t4\t2\trainbow",        // empty name
        ] {
            let err = parse(&format!("# ok\n{line}\n")).unwrap_err();
            assert!(format!("{err:#}").contains("line 2"), "{line}: {err:#}");
        }
    }

    #[test]
    fn names() {
        assert_eq!(validate_name("  Gaming ").unwrap(), "Gaming");
        assert!(validate_name("   ").is_err());
        assert!(validate_name("a\tb").is_err());
        assert!(validate_name("a\nb").is_err());
        assert!(validate_name(&"x".repeat(MAX_NAME_LEN)).is_ok());
        assert!(validate_name(&"x".repeat(MAX_NAME_LEN + 1)).is_err());
    }

    #[test]
    fn upsert_find_remove() {
        let mut list = Vec::new();
        assert!(!upsert(&mut list, profile("Gaming", 3, 4, 2, RAINBOW)));
        assert!(upsert(&mut list, profile("GAMING", 1, 2, 2, 0)));
        assert_eq!(list.len(), 1);
        assert_eq!(find(&list, " gaming ").map(|p| p.mode), Some(1));
        assert!(find(&list, "work").is_none());
        assert!(!remove(&mut list, "work"));
        assert!(remove(&mut list, "Gaming"));
        assert!(list.is_empty());
    }
}
