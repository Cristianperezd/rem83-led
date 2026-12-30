<div align="center">

<img src="assets/icon.png" width="88" alt="">

<h1>REM83 LED</h1>

<p>Open-source RGB lighting control for the REM83 keyboard on Windows.<br>
No vendor software, no background services, no telemetry.<br>
The only network access is the optional update check against GitHub.</p>

<p>
<a href="https://github.com/Cristianperezd/rem83-led/releases/latest"><img src="https://img.shields.io/github/v/release/Cristianperezd/rem83-led?style=flat-square&label=release&color=6e56cf" alt="Latest release"></a>
<a href="https://github.com/Cristianperezd/rem83-led/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/Cristianperezd/rem83-led/ci.yml?branch=main&style=flat-square&label=CI" alt="CI status"></a>
<img src="https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078d4?style=flat-square" alt="Platform: Windows 10 and 11">
<img src="https://img.shields.io/badge/built%20with-Rust-b7410e?style=flat-square" alt="Built with Rust">
<a href="LICENSE"><img src="https://img.shields.io/github/license/Cristianperezd/rem83-led?style=flat-square&color=2ea043" alt="License"></a>
</p>

<p>
<a href="#installation"><b>Installation</b></a> ·
<a href="#usage"><b>Usage</b></a> ·
<a href="#how-it-works"><b>How it works</b></a> ·
<a href="#building-from-source"><b>Building</b></a> ·
<a href="#roadmap"><b>Roadmap</b></a>
</p>

<img src="docs/screenshot.png" width="760" alt="REM83 LED main window">

</div>

## Overview

REM83 LED is a small native application for configuring the backlight of the
REM83 keyboard. It talks to the keyboard directly over USB HID and writes the
settings to the keyboard's own memory, so they persist without the app running.

- **21 built-in effects**, including static, breathing, rainbow, ripples, waterfall and reactive.
- **Brightness, speed and color** control: five levels each, and the keyboard's seven colors or rainbow.
- **Live preview** of the selected effect on a rendered 75% layout before applying it.
- **Profiles**: save an effect with its settings under a name and switch back to it in one click.
- **Automatic backups** of the keyboard's original configuration, restorable at any time, and one-click undo of the last change.
- **Updates from the app**: checks GitHub for new releases and installs them with one click (can be turned off).
- **Command-line interface** for scripting and shortcuts.
- **Single executable** of a few megabytes with no runtime dependencies.

## Installation

Download the latest version from the [Releases](https://github.com/Cristianperezd/rem83-led/releases/latest) page.

| Asset | Description |
| :--- | :--- |
| `rem83-led-setup-<version>.exe` | Installer. Adds a Start menu entry and, optionally, a desktop shortcut. No administrator rights required. |
| `rem83-led-portable-<version>.exe` | Portable executable. Runs without installation. |
| `SHA256SUMS.txt` | Checksums for verifying the downloads. |
| `THIRD_PARTY_LICENSES.txt` | License notices for the open-source components included in the executable. |

> [!NOTE]
> The executables are not code-signed, so Windows SmartScreen may show a warning on first launch.
> Select **More info → Run anyway** to continue.

### Requirements

- Windows 10 or 11 (x64)
- A supported keyboard connected over USB

### Supported hardware

| Keyboard | USB ID | Product string | Status |
| :--- | :--- | :--- | :--- |
| REM83 | `258A:0049` | `R83-Niemi101` | Tested |

The application only connects to a device whose HID report layout matches the
expected one exactly. Other devices sharing the same USB ID are ignored.

## Usage

### Graphical interface

Launch **REM83 LED**, choose an effect, adjust brightness, speed and color
style, and select **Apply changes** (or press `Ctrl+Enter`). The keyboard stores the
setting internally, so the application can be closed afterwards.

**Discard** drops the changes you have not applied. **Undo last** writes back the
settings the keyboard had before the last change, taken from its automatic backup, also
after closing and reopening the application; using it again brings the change back.
**Restore original** goes back to the settings from before the first change.

The application notices when the keyboard is unplugged or connected, and keeps your
unapplied changes meanwhile. `Tab` and `Space` reach and select every effect and
setting, and `Ctrl` with `+`, `-` or `0` changes the text size.

To keep a setting for later, select **Save as profile** and give it a name. Saved
profiles appear as chips under the preview: click one to select it and then
**Apply changes**, or right-click it to update it with the current settings or
delete it. Profiles are stored in `%APPDATA%\rem83-led\profiles.txt`.

### Command line

The same executable provides a command-line interface when called with arguments.

| Command | Description |
| :--- | :--- |
| `rem83-led` | Open the graphical interface. |
| `rem83-led status` | Show the active effect, brightness, speed and color on one line (read-only). Shows `Off` when lighting is off. |
| `rem83-led brightness <0-4>` | Change just the active effect's brightness. If lighting is off, select an effect first. |
| `rem83-led dump` | Print the current lighting configuration (read-only). |
| `rem83-led modes` | List the available effects and their numbers. |
| `rem83-led set <mode> [brightness] [speed] [color]` | Apply an effect, given by number or name (`6`, `rainbow-wheel`). Brightness and speed range from `0` to `4`; color is `red`, `yellow`, `green`, `cyan`, `blue`, `magenta`, `white` or `rainbow`. |
| `rem83-led restore <file.bin>` | Write a previously saved backup back to the keyboard. |
| `rem83-led profile` | List the saved profiles. |
| `rem83-led profile save <name> [<mode> <brightness> <speed> <color>]` | Save the keyboard's current effect as a profile, or the given settings. |
| `rem83-led profile apply <name>` | Apply a saved profile. |
| `rem83-led profile delete <name>` | Delete a saved profile. |
| `rem83-led update [--check]` | Install the latest release, or only check for one. |
| `rem83-led version` | Print the installed version. |
| `rem83-led help` | List the commands. |

```powershell
# Check the current effect and dim it without changing speed or color
rem83-led status
rem83-led brightness 1

# Rainbow effect at full brightness and medium speed
rem83-led set rainbow 4 2 rainbow

# Static blue at full brightness
rem83-led set static 4 2 blue

# Save a dim static blue as "Night" and apply it later
rem83-led profile save Night static 1 0 blue
rem83-led profile apply Night
```

Quote names containing spaces, for example `rem83-led profile apply "Night mode"`.
Use `rem83-led set off` without brightness, speed or color.

## How it works

The keyboard's lighting protocol is undocumented. This project is based on the
protocol research behind OpenRGB's `SinowealthKeyboardController`, originally
written for the FL Esports F11, which uses the same Sinowealth controller and
USB ID.

> [!WARNING]
> OpenRGB ships that controller disabled because some Redragon keyboards reuse
> the same USB ID with incompatible firmware, and writing to them rendered them
> unusable. REM83 LED is designed defensively for this reason, but it is
> unofficial software: use it at your own risk.

Every write goes through the following safeguards:

1. **Device verification.** The HID descriptors must match exactly: a 5-byte feature report `5` and a 1031-byte feature report `6`.
2. **Read-modify-write.** The current configuration block is read from the keyboard and only the known effect, brightness and speed bytes are changed. Fixed templates are never sent.
3. **Firmware validation.** The block must contain the `5A A5` marker at the expected offset; otherwise nothing is written.
4. **Backup before first write.** The original block is saved to `%APPDATA%\rem83-led\original.bin`, which is never overwritten. Each later write also saves a timestamped `backup-*.bin` in the same folder.

<details>
<summary><b>Protocol reference</b></summary>
<br>

The lighting configuration lives in block `B6`, a 1032-byte feature report
(including the report ID). The REM83 only returns the first 262 bytes; the rest
is written back as zeros, as OpenRGB does. A shorter answer is refused.

- **Read:** send feature report `05 83 B6 00 00 00`, then get feature report `06`.
- **Write:** send feature report `06 03 B6 …` with the full block.

| Offset | Size | Description |
| :--- | :--- | :--- |
| `0x00` | 1 | Report ID (`06`) |
| `0x01` | 1 | Command: `83` read, `03` write |
| `0x02` | 1 | Block ID (`B6`) |
| `0x0E` | 2 | Marker `5A A5` |
| `0x15` | 1 | Active effect, `00` (off) to `14` |
| `0x24 + 2·n` | 1 | Color for effect *n*: `00`–`06` palette (red, yellow, green, cyan, blue, magenta, white), `07` rainbow |
| `0x25 + 2·n` | 1 | Effect *n* settings: high nibble speed (`0`–`4`), low nibble brightness (`0`–`4`) |

</details>

## Building from source

Requires the stable [Rust toolchain](https://rustup.rs).

```powershell
git clone https://github.com/Cristianperezd/rem83-led
cd rem83-led
cargo run --release
```

`cargo run --bin probe` lists the keyboard's HID interfaces and dumps their
report descriptors without sending anything to the device.

<details>
<summary><b>Building the installer</b></summary>
<br>

Requires [Inno Setup 6](https://jrsoftware.org/isinfo.php) and
[`cargo-about`](https://github.com/EmbarkStudios/cargo-about)
(`cargo install cargo-about --locked --features cli`).

```powershell
cargo build --release
.\scripts\third-party-licenses.ps1                    # generates THIRD_PARTY_LICENSES.txt
iscc /DAppVersion=0.1.0 installer\rem83-led.iss       # outputs dist\rem83-led-setup-0.1.0.exe
```

</details>

<details>
<summary><b>Publishing a release</b></summary>
<br>

`main` only changes through pull requests, which need the CI check to pass.
Commit messages and pull request titles follow
[Conventional Commits](https://www.conventionalcommits.org/).

1. In the pull request, add the changes to [`CHANGELOG.md`](CHANGELOG.md), update
   `version` in `Cargo.toml` and finish with a `chore(release): vX.Y.Z` commit.
2. After merging, tag the merged commit on `main` and push the tag:
   `git tag -a v0.2.0 -m "v0.2.0" && git push origin v0.2.0`.
3. The [Release workflow](.github/workflows/release.yml) builds the installer,
   the portable executable, the license notices and checksums, and publishes
   them as a GitHub release.

</details>

## Roadmap

- [x] Effect, brightness and speed control
- [x] Automatic backups and restore
- [x] Installer and portable builds
- [x] Palette color per effect
- [ ] Custom RGB color (block `B8`)
- [ ] Per-key lighting (block `BC`)
- [x] Profiles
- [ ] System tray integration

Bug reports and hardware compatibility reports are welcome in
[Issues](https://github.com/Cristianperezd/rem83-led/issues).

## Acknowledgements

- [OpenRGB](https://gitlab.com/CalcProgrammer1/OpenRGB), whose reverse-engineering work documented the Sinowealth lighting protocol.
- [egui](https://github.com/emilk/egui) for the user interface and [hidapi](https://github.com/ruabmbua/hidapi-rs) for USB HID access.

## License

Distributed under the [MIT License](LICENSE). Third-party components included
in the executable are listed, with their licenses, in `THIRD_PARTY_LICENSES.txt`,
which ships with every release and installation.

This is an independent project. It is not affiliated with, endorsed by, or
sponsored by OpenRGB or by the manufacturers of the REM83, FL Esports or Redragon
keyboards. All product names and trademarks are the property of their
respective owners.
