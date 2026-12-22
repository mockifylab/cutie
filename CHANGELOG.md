# Changelog

All notable changes to Cutie are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

Cutie is a fork of [Isle](https://github.com/zickrian/isle). Everything below **1.0.0 (Cutie)** is
Isle's own history under its own numbering, kept for attribution and reachable through the links at
the foot of this file; the fork's versions start again at 1.0.0 because its releases come from
[mockifylab/cutie](https://github.com/mockifylab/cutie), which `cutied` checks for updates.

## [Unreleased]

## [1.0.0] - 2026-12-22

The first Cutie release: Isle 1.9.0's daemon, complete, running on **Cutefish OS** instead of GNOME,
with the island itself rewritten as a component of `cutefish-compositor`.

### Added

- **`shell-panel/`** — the notch as a `shell::Component` of `cutefish-compositor`, painted with Skia
  like the menu bar, the Control Center and the OSD: the resting black pill with its concave ears,
  spring-damped open and close, symmetric expansion from the middle of the screen (the window is
  re-centred from its own width every frame), the backdrop blur recomputed to the same path each
  frame, and Pitch Black beside the desktop's own glass. Home, Media and Alerts pages, with the
  menu bar's clearance respected and the notch leaving when a fullscreen window has the bar.
  **Built and linked into a real compositor build, not yet shipped**: it needs a rebuild of
  `cutefish-compositor` to appear. See [shell-panel/README.md](shell-panel/README.md).
- **`cutie-ui`** — the command a shortcut or the desktop file runs (`--activate`, `--open`,
  `--close`, `--settings`, `--tab NAME`, `--status`). It holds no state and starts nothing; it asks
  the panel, over `org.cutefish.CutieUi`.
- **`org.cutefish.CutieUi`** on the session bus from the panel: `Show`, `SetOpen`, `ShowSettings`,
  `FocusTab`, `Notify`, `SetMode`, the `Open`/`Tab`/`Mode`/`Daemon` properties, and `StateChanged`.
- **`packaging/build-deb.sh`** — `dist/cutie_1.0.0_amd64.deb`: `cutied` and `cutie-ui` (plus
  `cutie-shelf` and `cutie-whisper` when the machine has GTK 4 and `glslc`/`cmake`), the systemd user
  service, two D-Bus activation files, both desktop entries, Inter, the icon and the docs.
- **`.github/workflows/build.yml`** — format, lint, test, package and attach to a GitHub Release on
  every `v*` tag, all inside a Debian 13 (Trixie) container so the artifact matches its target.

### Changed

- **Names, throughout** (`scripts/rebrand.sh`, idempotent): `isled`→`cutied`,
  `isle-shelf`→`cutie-shelf`, `isle-whisper`→`cutie-whisper`; the bus
  `io.github.zickrian.isle`→`org.cutefish.Cutie` and its fourteen interfaces with it; the object path
  `/io/github/zickrian/isle`→`/org/cutefish/Cutie`; `~/.config/isle`, `~/.local/share/isle` and
  `~/.cache/isle`→the `cutie` equivalents; the update channel→`mockifylab/cutie`.
- **The authorized callers** are the Cutefish shell surfaces `org.cutefish.CutieUi` and
  `org.cutefish.MenuBar` in place of `gnome-shell`, and the guard is named for them (`shell_only`→
  `ui_only`).
- **Linux updates are looked for as the .deb** (`cutie_<version>_<arch>.deb`) rather than the
  tarball Isle shipped, since that is what this package installs.
- **`reference/gnome-extension/`** — the GNOME extension is out of the build and kept as what the
  daemon's parity test and the remaining pages are specified against.

### Removed

- Isle's GNOME-era distribution machinery, which cannot work here: the Shell extension's install and
  uninstall scripts, the Nix flake and NixOS module, the AUR packaging, the RPM and tarball builders,
  the GNOME smoke test, and the upstream CI and release workflows. `packaging/build-deb.sh` and
  `.github/workflows/build.yml` replace them.

### Known gaps

First run of the notch has not happened yet, so its geometry and contrast are reasoned from the
toolkit rather than measured; `crates/cutie-windows` was renamed and edited but cannot be compiled on
Linux; the calendar has no Cutefish-backed source yet; the app-usage page sees X11 clients only under
Xwayland. All of it, with what is verified, is written down in [docs/cutefish.md](docs/cutefish.md).

<!-- Links -->

[Unreleased]: https://github.com/mockifylab/cutie/compare/v1.0.0...HEAD
[1.0.0]: https://github.com/mockifylab/cutie/releases/tag/v1.0.0
