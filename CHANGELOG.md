# Changelog

All notable changes to this project are documented here.
Versions follow [Semantic Versioning](https://semver.org/) and the format is based on
[Keep a Changelog](https://keepachangelog.com/).

## [Unreleased]

### Added
- `rem83-led status` shows the current effect and its settings on one line.
- `rem83-led brightness 0` through `4` changes the active effect's brightness while keeping
  its speed and color. The command leaves the keyboard alone when lighting is off.
- **Undo last** in the app writes back the settings the keyboard had before the last change,
  from its automatic backup. It goes through the same read, check and backup steps, so using
  it again brings the change back. It also works after reopening the app.
- **Discard** drops the changes that have not been applied.
- `Ctrl+Enter` applies the changes.
- The app notices when the keyboard is unplugged or connected, and connects by itself. It
  asks Windows for the list of devices once a second; that sends nothing to the keyboard.

### Changed
- The window can be as small as 640 × 480. The preview shrinks and then disappears to leave
  room for the settings, and at start-up the window is shortened if the screen is too low for
  it, as with display scaling.
- The start-up check for updates only shows its button, and no longer replaces the message in
  the status bar.

### Fixed
- **Apply changes** was cut off in a low window or with larger text. It is now always visible.
- Long error messages were drawn under the buttons of the status bar. They now wrap.
- **Reconnect** no longer drops the changes that have not been applied, and choosing the
  selected effect again no longer resets its settings.
- After a failed read or write the app no longer says "Connected".
- With lighting off, settings left over from another effect no longer count as changes.
- Keyboard focus is visible on effects, colors and profiles, and the lists scroll to it.
  Screen readers get their names.
- The effect in use is scrolled into view when the app opens.
- A profile name that is not valid stays in its field to be corrected.
- A bare `set` no longer switches to Static. Extra arguments to `set`, `restore`,
  `profile apply` and `profile delete` are rejected, as are settings after `set off`.
- A misspelled `update --check` option now fails before checking for or installing an update.

## [0.3.0] - 2026-12-21

### Added
- Effects by name on the command line: `rem83-led set rainbow-wheel 4 2` does the same as
  `rem83-led set 6 4 2`. Upper or lower case, spaces, `-` and `_` make no difference, and it
  also works in `rem83-led profile save`.
- `rem83-led help` (also `--help` and `-h`).

### Changed
- An unknown command is now an error with a non-zero exit code, so a typo in a script no
  longer looks like a success. It used to print the help and exit normally.

### Fixed
- The app now saves a backup before every **Apply changes**, as the README says and as the
  command line already did. It only saved one before the first change after opening.

## [0.2.0] - 2026-12-16

### Added
- Profiles: save the selected effect, brightness, speed and color under a name and switch back
  to it later. In the app they appear as chips under the preview (click to select, right-click
  to update or delete, **Save as profile** to add one); on the command line there are
  `rem83-led profile`, `profile save`, `profile apply` and `profile delete`. Applying a profile
  goes through the same read, check and backup steps as any other change, and only the bytes
  that `set` already writes in block `B6` change. Profiles are kept in
  `%APPDATA%\rem83-led\profiles.txt`; the app and the command line reload it under a lock
  before every change, so neither overwrites the other's edits, and a file that cannot be read
  is never overwritten.

### Changed
- The "Approximate preview" caption is now inside the preview panel.
- Effects and settings line up: both sit on panels of the same style that start and end at
  the same height, with their labels outside, at any window size. The apply button stays at
  the bottom of the settings panel, and its note always keeps its line so the button no longer
  jumps when there are unapplied changes.
- New screenshot in the README.

## [0.1.5] - 2026-12-11

### Added
- Color choice for every effect: red, yellow, green, cyan, blue, magenta, white or rainbow,
  as swatches in the app and as names in `rem83-led set` (for example `set 1 4 2 blue`). These
  are the keyboard's own seven colors plus rainbow, the same ones its Fn shortcuts cycle
  through, so only the effect's color byte in block `B6` changes; block `B8` is never written.
- `rem83-led dump` shows each effect's color by name.

### Changed
- The preview uses the chosen color. `fixed` is still accepted in `set` and keeps the current
  single color.

## [0.1.4] - 2026-12-11

### Added
- Updates from the app. At start-up it checks GitHub for a newer release and shows an
  **Update to x.y.z** button with a link to what's new. The download is checked against the
  release's `SHA256SUMS.txt`; an installed copy runs the new installer silently, a portable copy
  replaces its own exe. Then the app restarts.
- Version menu in the status bar: check now, turn the start-up check off, open the releases.
- `rem83-led update` (install the latest release) and `rem83-led update --check`, `rem83-led version`.

Only GitHub is contacted, and nothing about you or the keyboard is sent.

## [0.1.3] - 2026-12-11

### Fixed
- A short or unexpected answer from the keyboard is refused instead of being padded with zeros
  and written back. The REM83 returns 262 bytes of block `B6`; anything shorter, or an answer
  for another block, now stops the write.
- **Apply changes** reads the block from the keyboard again before writing, so an effect changed
  with the keyboard's own Fn shortcuts after opening the app is no longer reverted.
- Backups no longer overwrite each other when several writes happen within the same second.
- `rem83-led set` rejects brightness or speed above 4 and color styles other than `fixed` or
  `rainbow` (any case), instead of clamping or treating them as a single color.

### Changed
- **Restore** (in the app and with `rem83-led restore`) saves the current settings as a backup
  first, so a restore can be undone.
- The window redraws at about 30 frames per second, and not at all while minimized, instead of
  as fast as possible.
- The installer no longer offers to launch the app at Windows startup, and removes that shortcut
  if an earlier version added it: the keyboard keeps its settings without the app running.
- Release notes are taken from this changelog, and the release fails if the tag does not match
  the version in `Cargo.toml`.

### Documentation
- README: the keyboard returns 262 bytes for block `B6`.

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

[Unreleased]: https://github.com/Cristianperezd/rem83-led/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/Cristianperezd/rem83-led/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/Cristianperezd/rem83-led/compare/v0.1.5...v0.2.0
[0.1.5]: https://github.com/Cristianperezd/rem83-led/compare/v0.1.4...v0.1.5
[0.1.4]: https://github.com/Cristianperezd/rem83-led/compare/v0.1.3...v0.1.4
[0.1.3]: https://github.com/Cristianperezd/rem83-led/compare/v0.1.2...v0.1.3
[0.1.2]: https://github.com/Cristianperezd/rem83-led/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/Cristianperezd/rem83-led/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/Cristianperezd/rem83-led/releases/tag/v0.1.0
