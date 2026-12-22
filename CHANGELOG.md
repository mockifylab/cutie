# Changelog

All notable changes to Cutie are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

Cutie is a fork of [Isle](https://github.com/zickrian/isle). Everything below **1.0.0 (Cutie)** is
Isle's own history under its own numbering, kept for attribution and reachable through the links at
the foot of this file; the fork's versions start again at 1.0.0 because its releases come from
[mockifylab/cutie](https://github.com/mockifylab/cutie), which `cutied` checks for updates.

## [Unreleased]

## [1.0.2] - 2026-12-22

### Fixed

- **The .deb could not be installed on an older Cutefish OS image.** `dpkg-shlibdeps` names the newest
  `cutefish-toolkit` it can see in the apt lists rather than the one the binary was linked against, and
  the toolkit's version is a nightly timestamp — so 1.0.1 asked for `cutefish-toolkit (>= 1.0~git2026…)`
  and apt refused, on the build machine included. The dependency now names the package, not the day: the
  window uses `Window`, `WindowHeader`, the widgets and the `sd_bus` wrappers, which are the same across
  nightlies.

## [1.0.1] - 2026-12-22

The release that makes an installed Cutie open, and gives it a window of its own.

### Fixed

- **An installed Cutie that opened nothing.** `cutie-ui --activate` began by looking for the panel and
  gave up without it, so a session whose `cutefish-compositor` was built without `shell-panel/` had no
  `cutied` either — no media tracking, no notifications, no update check — and the package looked, from
  the outside, like an app that would not start. It now activates `org.cutefish.Cutie` over the bus
  first, and says plainly when the half that is missing is the one drawn by the compositor.
  `cutie-ui --status` names what answers, and with which process id.
- **The notch's gear could freeze the desktop.** `showSettings` asked the bus for the window
  synchronously; with no window running, the bus starts one, and the compositor's event loop — which is
  every window's — waited for it, up to the bus's 25-second timeout. The call is asynchronous now, with
  its reply kept in the component, and the island's own page still answers when the window cannot start.
- **A row's detail line read a string it had already moved**, so the first row of every page could show
  nothing where its explanation belongs.

### Added

- **`cutie-settings`** — the window, in C++ on `cutefish-toolkit`: the desktop's own title bar, theme,
  switches, segmented control and progress bar, drawn on the same Skia canvas the shell draws the notch
  on. No Qt, no web view, nothing embedded. Three pages: the notch's material with a preview of opening
  and collapse, its updates, and what is running. It owns `org.cutefish.CutieSettings` and answers
  `Raise`, so a second click on the desktop entry brings the one window forward instead of opening a
  second; the name is D-Bus-activatable, so `cutie-ui --settings` and the notch's gear start it when
  nothing is running.
- **In-app updates, asked for by hand.** Settings → Updates reads `Local` and `Latest` from
  `org.cutefish.Cutie.Updates1` and offers Check, Download and Install; `Download` fetches
  `cutie_<version>_<arch>.deb` and checks its SHA-256 against the `SHA256SUMS` that release publishes,
  and `Install` asks polkit (`org.cutefish.Cutie.install` → `/usr/lib/cutie/cutie-install`, which
  validates its own argument) before installing as root and restarting cutied into the new version.
- **`Updates1.Enabled`** — where the switch stands, kept in `~/.local/share/cutie/updates.json`, so a
  restart neither turns the daily check back on nor quietly off.
- **The four update verbs are gated on the desktop's own surfaces**, as the other privileged calls
  already were: anything on the session bus could otherwise raise a polkit prompt at the user, or
  switch the check off and leave Cutie unpatched.
- **`packaging/build-deb.sh`** builds the window against `cutefish-toolkit` and installs it with its
  activation file, and [`.github/workflows/build.yml`](.github/workflows/build.yml) installs that
  toolkit from Cutefish OS's own archive — checked against its vendored public key — so the released
  .deb contains the thing its desktop entry launches.

### Changed

- **The notch now wears Isle's numbers rather than approximations of them**, read out of
  `reference/gnome-extension/` instead of judged off a picture: 300×32 resting and 600×202 open, the
  bottom corners 16→32 and the ears 10→22, and one critically damped spring both ways
  (`{stiffness: 155, damping: 25}`: no overshoot, √155 ≈ 12.4 per second, 740 ms of settling). The
  corners and ears travel with the box instead of switching once it lands, which is what makes the
  shape read as one object rather than two pictures.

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

[Unreleased]: https://github.com/mockifylab/cutie/compare/v1.0.2...HEAD
[1.0.2]: https://github.com/mockifylab/cutie/releases/tag/v1.0.2
[1.0.1]: https://github.com/mockifylab/cutie/releases/tag/v1.0.1
[1.0.0]: https://github.com/mockifylab/cutie/releases/tag/v1.0.0
