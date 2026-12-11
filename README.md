<div align="center">

<img src="assets/icon.png" width="96" alt="REM83 LED icon">

# REM83 LED

**Control the RGB lighting of your REM83 keyboard without the vendor software.**

[![Release](https://img.shields.io/github/v/release/Cristianperezd/rem83-led?label=download&color=845eff)](https://github.com/Cristianperezd/rem83-led/releases/latest)
[![CI](https://github.com/Cristianperezd/rem83-led/actions/workflows/ci.yml/badge.svg)](https://github.com/Cristianperezd/rem83-led/actions/workflows/ci.yml)
![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011-0078d4)
![Rust](https://img.shields.io/badge/made%20with-Rust-dea584)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)

<img src="docs/screenshot.png" width="760" alt="REM83 LED screenshot">

</div>

---

## ✨ Features

- **21 lighting effects**: static, breathing, rainbow, ripples, stars, waterfall, and more.
- **Brightness and speed** in 5 levels each, plus a choice of **rainbow** or **fixed color**.
- **Animated preview** of a 75% keyboard that mimics the effect before you apply it.
- **Automatic backups** of the original settings, with a one-click restore.
- **Command-line interface** for scripts and shortcuts.
- A single `.exe` of a few MB. No background services and no telemetry.

## 📥 Installation

1. Go to **[Releases](https://github.com/Cristianperezd/rem83-led/releases/latest)**.
2. Download one of:
   - `rem83-led-setup-x.y.z.exe`: the **installer**. It adds a Start menu entry, and optionally a desktop shortcut and launch at Windows startup.
   - `rem83-led-portable-x.y.z.exe`: the **portable** version, no installation needed.
3. Plug the keyboard in over USB and open **REM83 LED**.

> Windows SmartScreen may warn you because the executable is not code-signed. Click **More info → Run anyway**.

## ⌨️ Supported keyboards

| Keyboard | USB ID | Reported name | Status |
|---|---|---|---|
| REM83 | `258A:0049` | `R83-Niemi101` | ✅ Tested |

The app only connects if the keyboard exposes **exactly** the expected HID reports. It sends nothing to any other device.

## 🖥️ Command line

```text
rem83-led                         Open the graphical interface
rem83-led dump                    Read and print the current settings (read-only)
rem83-led modes                   List the effects and their numbers
rem83-led set <mode> [brightness 0-4] [speed 0-4] [fixed|rainbow]
rem83-led restore <file.bin>      Restore a backup
```

Example, rainbow at full brightness and medium speed:

```powershell
rem83-led set 3 4 2 rainbow
```

## 🛡️ Safety

The protocol is unofficial. It is based on OpenRGB's [`SinowealthKeyboardController`](https://gitlab.com/CalcProgrammer1/OpenRGB), written for the FL Esports F11, which uses the same chip and USB ID. OpenRGB keeps that controller disabled because some **Redragon** keyboards reuse the same ID with different firmware, and writing to them bricked them. That is why REM83 LED is conservative:

1. **It checks the HID descriptors**: a 5-byte feature report 5 and a 1031-byte feature report 6.
2. **It reads, modifies and writes back.** It never sends a fixed template. It reads the keyboard's lighting block and changes only the effect byte and the brightness/speed byte.
3. **It validates the firmware.** If the `5A A5` marker is not where it should be, nothing is written.
4. **It makes a backup** before the first write, in `%APPDATA%\rem83-led\`. `original.bin` is never overwritten.

Use it at your own risk; see the [license](LICENSE).

## 🔧 Building from source

You need [Rust](https://rustup.rs) (stable).

```powershell
git clone https://github.com/Cristianperezd/rem83-led
cd rem83-led
cargo run --release
```

To build the installer locally, install [Inno Setup 6](https://jrsoftware.org/isinfo.php) and run:

```powershell
cargo build --release
iscc /DAppVersion=0.1.0 installer\rem83-led.iss   # creates dist\rem83-led-setup-0.1.0.exe
```

`cargo run --bin probe` lists the keyboard's HID interfaces and dumps their descriptors. It sends nothing to the keyboard.

### Publishing a release

1. Bump the version in `Cargo.toml`.
2. Tag it and push the tag: `git tag v0.2.0 && git push --tags`.
3. GitHub Actions builds the installer and the portable version and publishes them under Releases.

## 🧬 Protocol

The lighting block `B6` is 1032 bytes. To read it, send feature report `05 83 B6 00 00 00` and then read feature report `06`. To write it, send feature report `06 03 B6 …`.

| Offset | Meaning |
|---|---|
| `0x00` | report ID (`06`) |
| `0x01` | command: `83` read / `03` write |
| `0x02` | block (`B6`) |
| `0x0E–0x0F` | `5A A5` marker |
| `0x15` | active effect (`00` off … `14`) |
| `0x25 + 2·effect` | high nibble = speed (0–4), low nibble = brightness (0–4) |
| `0x24 + 2·effect` | `07` = rainbow, `00` = fixed color |

## 🗺️ Roadmap

- [ ] Choose the fixed color (block `B8`)
- [ ] Per-key lighting (block `BC`)
- [ ] System tray icon and profiles

## 🙏 Credits

- The protocol is based on the work of [OpenRGB](https://gitlab.com/CalcProgrammer1/OpenRGB).
- The UI is built with [egui](https://github.com/emilk/egui), and USB communication uses [hidapi](https://github.com/ruabmbua/hidapi-rs).

## 📄 License

[MIT](LICENSE) © Cristianperezd
