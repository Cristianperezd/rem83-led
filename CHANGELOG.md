# Changelog

All notable changes to this project are documented here.
Versions follow [Semantic Versioning](https://semver.org/) and the format is based on
[Keep a Changelog](https://keepachangelog.com/).

## [0.1.2] - 2026-12-11

### Added
- `THIRD_PARTY_LICENSES.txt`, generated with `cargo-about`, plus the notices for the bundled
  HIDAPI C library and the fonts embedded by egui. It ships with every release and is
  installed next to the executable.

### Changed
- README rewritten: release assets table, protocol reference, build and release instructions,
  and a trademark notice.

## [0.1.1] - 2026-12-11

### Changed
- The application, command-line interface, installer and README are in English.

## [0.1.0] - 2026-12-11

First public release.

### Added
- Graphical interface with the 21 built-in effects, brightness and speed (0–4) and
  rainbow or single-color style, with an animated preview on a 75% layout.
- Command-line interface: `dump`, `modes`, `set` and `restore`.
- Safe writes: exact HID descriptor check, read-modify-write of block `B6`, `5A A5` marker
  check, and a backup of the original configuration before the first write.
- `probe` binary that lists the keyboard's HID interfaces without sending anything.
- Inno Setup installer and portable executable, built and published by GitHub Actions.

[0.1.2]: https://github.com/Cristianperezd/rem83-led/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/Cristianperezd/rem83-led/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/Cristianperezd/rem83-led/releases/tag/v0.1.0
