<div align="center">

# Cutie

**A notch for Cutefish OS.**

The middle of the top bar becomes a black pill. Rest the pointer on it and it opens, with spring
physics, into an island: the song and its synced lyrics, the timer, the calendar, the clipboard, the
files you dropped, your devices, your machine's load, and the assistant — one hover away, and gone
when you move on.

[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue.svg)](LICENSE)
[![Build](https://github.com/mockifylab/cutie/actions/workflows/build.yml/badge.svg)](https://github.com/mockifylab/cutie/actions/workflows/build.yml)
![Cutefish OS](https://img.shields.io/badge/Cutefish%20OS-13-2f6fed.svg)
![Debian 13](https://img.shields.io/badge/Debian-13%20Trixie-a80030.svg)
![Rust 1.88+](https://img.shields.io/badge/Rust-1.88%2B-orange.svg)
[![upstream: Isle](https://img.shields.io/badge/forked%20from-Isle-6e56cf.svg)](https://github.com/zickrian/isle)

</div>

Cutie is a fork of **[Isle](https://github.com/zickrian/isle)** by
[zickrian](https://github.com/zickrian), ported from GNOME Shell to **Cutefish OS**. The daemon, its
D-Bus API and everything it knows are upstream's; the shell UI is not. On GNOME the island is a Shell
extension written in JavaScript. On Cutefish the session is Wayland and the shell is
`cutefish-compositor`, which paints its own bar, dock and Control Center with Skia — so the notch is
a component of the compositor too, drawn with the desktop's own glass, and the D-Bus names are
`org.cutefish.*`.

```
   ┌─────────────────────── cutefish-compositor ────────────────────────┐
   │  menu bar   dock   control center   osd   widgets   ▸ Cutie's notch │
   └───────────────────────────────┬────────────────────────────────────┘
                                   │ org.cutefish.CutieUi   (the shell panel)
                                   │ D-Bus, session bus
   cutie-ui ──asks──▶  cutied  ◀──reads──┘
   (a command)         org.cutefish.Cutie
                       media · lyrics · timer · calendar · clipboard · devices · usage
                       · updates · reminders · todo · share · shelf · agents · assistant
        │                       │
   Super+I, autostart     cutie-shelf (GTK 4, optional)
                          cutie-whisper (speech, optional)
```

## What 1.0 does

| | |
| --- | --- |
| **`cutied`** | Complete, and the heart of it. All fourteen interfaces of upstream Isle, published on the session bus as `org.cutefish.Cutie`: media with synced lyrics and cover art, notifications and calls, calendar and meetings, a focus timer, reminders, a to-do list, clipboard history with thumbnails, the file shelf with QR phone sharing, app usage, device batteries, system monitor, updates, AI agents and the voice assistant. |
| **`cutie-ui`** | The command the desktop file and your keyboard run: `--activate`, `--open`, `--close`, `--settings`, `--tab NAME`, `--status`. It holds no state. `--activate` starts `cutied` and asks the shell for its notch; the rest are calls on the panel. |
| **`cutie-settings`** | The window, and it is Cutefish's own: the desktop's title bar, the desktop's theme, the desktop's widgets, painted with Skia through `cutefish-toolkit` — no Qt, no web view. Three pages: the notch's material, its updates, and what is running. |
| **In-app updates** | Settings → Updates reads the release, and `cutied` does the work: `Check` asks GitHub, `Download` fetches `cutie_<version>_<arch>.deb` and checks its SHA-256 against the release's own `SHA256SUMS`, `Install` asks polkit and installs as root, then restarts itself into the new version. |
| **The notch** | Built, not yet shipped. `shell-panel/` is the compositor component — the resting pill with its concave ears, the spring open and close, the blur following the shape, Home, Media and Alerts pages, Pitch Black and glass. It compiles and links into `cutefish-compositor` and needs a rebuild of the desktop to appear on your screen; see [shell-panel/README.md](shell-panel/README.md). |
| **`cutie-shelf`, `cutie-whisper`** | Ported, optional, and left out of the .deb when the machine lacks GTK 4 or `glslc`. |
| **`cutie-windows`** | Upstream's native Windows UI, kept in the tree out of the default build as the reference for a non-GNOME port. |

Everything else upstream Isle does — the assistant's rules, the lyric providers, the privacy
guarantees — is the daemon's, and still applies. Read [docs/upstream-readme.md](docs/upstream-readme.md)
for the long version of those pages.

## Requirements

- **Cutefish OS / Debian 13 (Trixie)**, x86-64 or arm64.
- **Rust 1.88 or newer** to build (edition 2024).
- **`cutefish-compositor`** built with `shell-panel/` for the notch to appear; without it the daemon
  runs and every page's data is on the bus, but there is nothing to draw.

## Install

```sh
sudo apt install ./dist/cutie_1.0.2_amd64.deb   # or the same file, from the Releases page
```

The [latest release](https://github.com/mockifylab/cutie/releases/latest) carries that .deb, the
source archive and their `SHA256SUMS`. `cutied` looks for the .deb by exactly that name when it
decides a newer version exists, so the file is never renamed.

That puts `cutied`, `cutie-ui` and `cutie-settings` in `/usr/bin`, a systemd user service, three
D-Bus activation files, an autostart entry limited to `OnlyShowIn=Cutefish;`, the settings launcher,
the polkit action the install asks for, the Inter font and the icon. **There is no daemon to start**:
D-Bus activation and the session's autostart bring `cutied` up, and the notch appears when the
compositor draws it.

To build the package yourself:

```sh
cargo build --release            # or packaging/build-deb.sh, which does this and the packaging
packaging/build-deb.sh           # → dist/cutie_<version>_<arch>.deb
```

`build-deb.sh` skips `cutie-shelf` when GTK 4 development files are absent and `cutie-whisper` when
`cmake`/`glslc` are, so a bare build machine still produces a useful package. `cutie-settings` is the
one part that is not optional-looking: it needs `cutefish-toolkit`'s headers, and the script says so
and stops rather than shipping a settings launcher with nothing behind it (`--no-settings` is there for
a machine that is not a Cutefish one).

## Using it

```sh
cutie-ui                  # show the notch
cutie-ui --open           # expand it, as a hover would
cutie-ui --tab media      # jump to a page: home, media, notifications, calendar, timer,
                          #                  clipboard, shelf, devices, usage, system, assistant
cutie-ui --status         # which of cutied and the panel answer on the session bus
cutie-ui --settings       # the settings window, started if it is not running
cutied --doctor           # speech, each AI's install and sign-in, and the alert hooks
cutied --report           # versions, the doctor's findings and recent logs, to paste whole
```

Bind `cutie-ui` to a shortcut (Super+I upstream) in the desktop's keyboard settings: the panel takes
`FocusTab`, so a key can open straight onto a page.

**If nothing appears after installing**, run `cutie-ui --status`: it names which of `cutied` and the
panel answer on the session bus. `cutied` starting and no notch showing means this session's
`cutefish-compositor` was built without `shell-panel/` in it — the notch is part of the desktop, not
of this package, and the settings window opens regardless, because it never goes through the panel.

## Talking to it

The full contract is [docs/dbus-api.md](docs/dbus-api.md); the names live in one place,
`crates/cutie-core/src/shell.rs`, which the C++ panel mirrors:

| | |
| --- | --- |
| daemon | `org.cutefish.Cutie` at `/org/cutefish/Cutie/Daemon`, interfaces `org.cutefish.Cutie.<Name>1` |
| shell panel | `org.cutefish.CutieUi` at `/org/cutefish/Cutie/Ui`, interface `org.cutefish.Cutie.Ui1` — `Show`, `SetOpen`, `ShowSettings`, `FocusTab`, `Notify`, `SetMode` |
| settings window | `org.cutefish.CutieSettings` at `/org/cutefish/Cutie/Settings`, interface `org.cutefish.Cutie.Settings1` — one method, `Raise`, and the name is what the bus activates |
| file shelf | `org.cutefish.Cutie.ShelfWindow` at `/org/cutefish/Cutie/ShelfWindow` |

Some calls — starting a phone share, handing a command to an AI, and every one of the four update
verbs — are refused unless the caller owns one of the desktop's own names (`org.cutefish.CutieUi`,
`org.cutefish.MenuBar`, `org.cutefish.CutieSettings`), so another program on the session cannot
masquerade as the shell or nag you with a polkit prompt
([crates/cutie-daemon/src/caller.rs](crates/cutie-daemon/src/caller.rs)).

State lives under `~/.local/share/cutie`, settings in `~/.config/cutie`, art and lyrics in
`~/.cache/cutie`. Nothing leaves the machine except what a feature is for: lyrics and cover art from
the providers you use, releases from GitHub, and whatever the AI you picked is told.

## How the notch is drawn

One `ui::Path`, flat along the screen's top edge: out through a concave ear on each side, down the
sides, around the bottom corners — 300×32 resting, 600×202 open, the corners from 16 to 32 and the
ears from 10 to 22, all of it Isle's own numbers rather than a guess at them. The window is re-centred
from its own width on every frame of the spring, so it grows out of the middle of the screen rather
than creeping right, and the compositor's blur region is recomputed to that same path each frame, so
the glass never lags the shape. It wears the menu bar's own material from the active look, or Pitch Black when told to, and it
leaves when a fullscreen window has the bar. Details and the wiring steps are in
[shell-panel/README.md](shell-panel/README.md).

## What changed in the port

`scripts/rebrand.sh` is the whole mapping, and it is idempotent: `isled`→`cutied`,
`isle-shelf`→`cutie-shelf`, `isle-whisper`→`cutie-whisper`, `io.github.zickrian.isle`→
`org.cutefish.Cutie`, `/io/github/zickrian/isle`→`/org/cutefish/Cutie`, and the config, cache and
data directories with it. Upstream's copyright lines are untouched, because the code is still his.
[docs/cutefish.md](docs/cutefish.md) records the deviations — no Qt5 or QML, no X11 blur property,
`reference/gnome-extension/` kept as the behaviour the daemon's tests still check against — and what
is left to do.

## Read further

| | |
| --- | --- |
| [docs/cutefish.md](docs/cutefish.md) | the port's record: what was assumed, what is verified, what has never been seen running, and what is still GNOME-coupled |
| [shell-panel/README.md](shell-panel/README.md) | the notch's two files, where they go in `cutefish-compositor`, and how it is built in |
| [docs/dbus-api.md](docs/dbus-api.md) | the whole contract of `org.cutefish.Cutie`, interface by interface |
| [docs/product-spec.md](docs/product-spec.md) | how the island is specified to look and behave |
| [docs/upstream-readme.md](docs/upstream-readme.md), [docs/upstream-changelog.md](docs/upstream-changelog.md) | Isle's own README and history, kept for reference and attribution |
| [CONTRIBUTING.md](CONTRIBUTING.md) | building, the checks [.github/workflows/build.yml](.github/workflows/build.yml) runs, and how a release is cut |

## Contributing

Issues and pull requests are welcome on the two things 1.0 is about: finishing the shell panel's
remaining pages, and the GNOME-coupled corners still named in [docs/cutefish.md](docs/cutefish.md).
`cargo test` covers the daemon and its logic (519 tests); run it before sending anything.

## License and attribution

GPL-3.0-or-later, as upstream. **Isle is zickrian's project** and he remains the copyright holder of
the code he wrote, which this repository carries with his headers intact; the fork adds the Cutefish
port. Nothing here is affiliated with Apple, and the notch, the ears and the island describe a shape,
not an endorsement.
