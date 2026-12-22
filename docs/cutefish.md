# Porting Isle to Cutefish OS

What this fork changed, why, and what is knowingly left. Written for someone picking the port up, not
for someone installing it — [README.md](../README.md) does that.

## The premise that did not survive contact with the machine

The original plan was a Qt5/QML overlay window on X11: an attached frame anchored to the top-centre,
`_KDE_NET_WM_BLUR_BEHIND_REGION` for the frosted backdrop, and cooperation with `cutefish-statusbar`.
Measured on the target install, every one of those premises is false:

| assumed | actual |
| --- | --- |
| X11 session, KWin as the compositor | Wayland session: `cutefish-compositor --socket cutefish-0`, with Xwayland for X11 clients |
| `qtbase5-dev`, `qtdeclarative5-dev`, `libkf5windowsystem-dev` | none of them installed; the shell toolkit is Qt-free and Skia-painted |
| KWin's blur property to frost the notch | the compositor's own glass: `render::GlassParams`, `ShellWindow::setBackgroundBlur` |
| `cutefish-statusbar` to negotiate clearance with | the menu bar is `shell::MenuBar`, inside the compositor, and no separate process owns the strip |

Writing a QML overlay against headers that do not exist would have produced code nobody could build and
a blur region nothing would read. So the notch went where the bar, the dock, the OSD and the Control
Center already live: **inside `cutefish-compositor`, as a shell component**. That is the one structural
departure from the brief, and everything else in it — the geometry, the ears, the symmetric expansion,
the spring, both materials, the pages — carried over as written.

`xprop` verification of the blur property is therefore not applicable and was not attempted. The
equivalent check here is that the compositor's frame carries a backdrop region matching the shape,
which the panel recomputes every animation frame.

## What the panel is, mechanically

`shell-panel/cutie.h`, `shell-panel/cutie.cpp` — a `shell::Component` owning one `ShellWindow`
(`wm::WindowRole::Panel`, `PanelBehavior::StayAbove`, `FocusPolicy::NoFocus`, no exclusive zone, so the
desktop never moves for it) and a painted `CutieView`. It publishes `org.cutefish.CutieUi` with the
four methods `cutie-ui` calls, plus `Notify` and `SetMode`, and reads `Media1.NowPlaying` from the
daemon, following that name's owner so the island knows the moment cutied arrives or leaves. Wiring and
the CMake block: [shell-panel/README.md](../shell-panel/README.md).

## What the settings window is

`settings/` is a second shell-facing program, built with CMake against `cutefish-toolkit` — the same
Qt-free Skia toolkit the compositor's own UI is painted with, which is what gives it a real Cutefish
title bar (`ui::WindowHeader`) instead of a GTK one. It is deliberately *not* part of the compositor:

- it owns `org.cutefish.CutieSettings` and is D-Bus activatable, so the panel's gear either raises the
  window that exists or starts one, and a session whose compositor has no notch in it still has settings
- being a separate process it is also a separate authorized caller (`caller.rs`), which is how it gets
  past `ui_only` to `Updates1.SetEnabled/Check/Download/Install`
- the Updates page is where a newer Cutie is asked for, so it has to survive the failure mode it exists
  to fix — an install where the panel never came up

Its "The shape" preview draws the island with the panel's own numbers scaled into the card, which is the
fastest way to see the geometry until the compositor carrying the panel is the one on screen.

## Renames

`scripts/rebrand.sh`, idempotent and longest-rule-first:

- `isled` → `cutied`, `isle-shelf` → `cutie-shelf`, `isle-whisper` → `cutie-whisper`, plus the new
  `cutie-ui`
- bus name and interfaces: `io.github.zickrian.isle[.Daemon]` → `org.cutefish.Cutie`, object path
  `/io/github/zickrian/isle` → `/org/cutefish/Cutie`
- `~/.config/isle`, `~/.local/share/isle`, `~/.cache/isle` → the `cutie` equivalents
- `github.com/zickrian/isle` → `github.com/mockifylab/cutie`, as `GITHUB_REPO` in
  `crates/cutie-core/src/release.rs`, which `updates.rs` and the Windows updater both read
- the authorized caller: `gnome-shell` → `org.cutefish.CutieUi` and `org.cutefish.MenuBar`, in
  `crates/cutie-daemon/src/caller.rs` (renamed `shell_only` → `ui_only` at its 24 call sites)

Upstream's `SPDX` lines and `Copyright (C) 2026 zickrian` headers are deliberately untouched: it is his
code. Cargo.lock, CHANGELOG, LICENSE and binary assets are excluded from the rewrite, as is the script
itself — it contains every pattern, so a second pass would corrupt its own rules.

## `reference/gnome-extension/`, and why it is still here

`crates/isle-windows` was isolated rather than deleted (kept in `members`, out of `default-members`) as
the non-GNOME native UI reference. The GNOME extension was moved to `reference/` rather than deleted
because three real things depend on it:

- `crates/cutie-daemon/src/assistant/tasks.rs` includes `actionRules.js`, and a test asserts the Rust
  policy and that file still agree — deleting it would delete the check, not the coupling
- `cutie-shelf` embeds `icons/cutie-shelf.svg`, and the Windows icons load from that directory
- it is the specification the remaining pages were built against

The tree there was rebranded along with the rest, so the parity assertion compares like with like.

## Verified

- `cargo build --release` and `cargo test` clean: 527 tests (22 core, 118 assistant, 382 daemon, 5 ui)
- on a private session bus (`dbus-run-session`): `cutied` owns `org.cutefish.Cutie`; introspection
  lists all fourteen `org.cutefish.Cutie.*1` interfaces; `Media1.NowPlaying` returns its JSON;
  `Updates1.SetEnabled` is accepted
- the caller guard bites, on the live session as well as in tests: an unnamed caller of `Updates1.SetEnabled`
  → `Access denied`; the same call from a name the guard recognises is accepted
- `cutie-settings` runs on the live Cutefish session as its own window — the toolkit's own
  `ui::WindowHeader`, not a GTK CSD — and both pages were read off screenshots: the glass switch, the
  shape preview, the panel note, and the Updates page driven by a daemon started on a private bus
- `Updates1.Enabled` is the one piece of the update flow with persistence: the daemon writes it to
  `~/.local/share/cutie/updates.json` as it is set, and a restarted daemon reads the switch back ON
- `packaging/build-deb.sh` → `cutie_<ver>_amd64.deb`: `cutied`, `cutie-ui`, `cutie-settings`,
  `/usr/lib/cutie/cutie-install`, the user service, three D-Bus activation files, the polkit action, both
  desktop entries, Inter, the icon, and the docs under `/usr/share/doc/cutie`
- the panel compiles and links into a real `cutefish-compositor` build (release tree, all 177 targets,
  no duplicate symbols in `cutefish::shell`), including the `ShowSettings` call the gear makes
- the panel runs: the same binary, started with `--no-drm --headless-outputs 1` on a private bus and a
  private home, maps the notch as `outer 810,0 300x32` on a 1920-wide output — Isle's resting box,
  centred — and answers its interface: `Open` false→true, `Tab` home→media, `Mode` glass→black,
  `Notify` accepted. `--no-drm` skips the shell's D-Bus service registrations, so nothing there can
  reach the real session; what it cannot do is show pixels, because the capture service is one of the
  things that mode does not start
- the update path reached a real release: the installed 1.0.0 daemon, asked over the bus by a caller
  holding `org.cutefish.CutieSettings`, went `up-to-date` → `available 1.0.1`, downloaded
  `cutie_1.0.1_amd64.deb` to `~/.cache/cutie/updates` with `Progress` climbing to 100 and reached
  `ready`, and the file's SHA-256 equals the `SHA256SUMS` attached to the release
- `.github/workflows/build.yml` ran green on Debian 13 (Trixie) for v1.0.0: format, `clippy -D warnings`,
  the tests then numbered, then `cutie_1.0.0_amd64.deb`, `cutie-1.0.0-source.tar.gz` and their
  `SHA256SUMS` as one artifact
- the .deb's name is what `release::Platform::package` asks GitHub for, so a release published from CI
  is the release `cutied` can find

## Not verified, and what that costs

- **Nobody has seen the notch.** It needs a compositor rebuild and a session restart, which was not
  done here. The rebuilt binary — release tree, with `shell::Cutie` and the `ShowSettings` hand-off —
  sits at `build-release/cutefish-compositor` while `/usr/local/bin/cutefish-compositor`, the one the
  session runs, still contains no Cutie string at all. Geometry, glass and the spring are reasoned from
  the toolkit's headers and the shell's own precedents, and the settings window's preview of them is
  drawn from the same numbers, not from a screenshot of the real thing. The first run should watch for:
  the resting pill's height against the bar's 28px, the ear flare at small heights, and text contrast in
  light mode.
- The root half of an update has never run. `packaging/cutie-install`'s guards and the polkit action are
  written, and the daemon's own path validation is tested
  (`updates.rs::only_our_own_downloaded_package_can_be_installed`), but no `dpkg` has been driven through
  it: that needs a release newer than the installed version, a download, and an administrator password.
- The `cutefish-toolkit` install step in `build.yml` is new and has not run on a runner. Locally the
  headers were already there from the desktop image, so only the failure path — the message that names
  `--no-settings` — has been read.
- `crates/cutie-windows` was edited for `release::download_url`/`releases_url` but cannot be compiled on
  Linux. Treat those three call sites as unverified.
- Hover-to-open is immediate and close-on-leave has no delay; the 600ms grace upstream's extension uses
  for crossing from the pill into the island is not implemented.
- `StateChanged` is emitted, and `Tab`/`Mode`/`Daemon` are readable, but nothing subscribes to them yet.
- The release half of `build.yml` has never run. v1.0.0 was published by hand from a development
  machine with the same asset names, and `SHA256SUMS` was checked against those files only; the first
  tag push is the first time `gh release create` reads a changelog section and attaches CI's own
  artifacts.

## Still coupled to GNOME, in the daemon

Small, and all of them real:

- `assistant/check.rs` (and `assistant/mod.rs`) allow-list the assistant's own shell commands, and the
  list still contains `gnome-extensions` and `gsettings`. On Cutefish those fail harmlessly, but the
  policy should name `cutefish-*` tools instead.
- `calendar/eds.rs` talks to GNOME Evolution Data Server by its well-known names. With no EDS on the
  session the calendar page reads empty rather than erroring; a Cutefish-backed source is not written.
- `usage.rs` finds the active window through X11 `_NET_ACTIVE_WINDOW` via `x11rb`. Under Xwayland that
  sees X11 clients only, so Wayland-native apps are missing from the app-usage page. The compositor
  already knows the answer; it should be asked over `org.cutefish.CutieUi` or the shell's own bus.
- Media controls: upstream relied on the extension watching MPRIS. Here `cutied` owns the MPRIS watch
  already, and the panel reads it — no change needed, but the menu bar keeps its own MPRIS listener, so
  two processes now watch the same players.

## Versioning

The fork's version is its own: `1.0.0`, reset from upstream's `1.9.0`, because the release channel is
`mockifylab/cutie` and its tags have no relation to Isle's numbering. `cutied --doctor` and
`Updates1` compare against this repository's releases only.

`1.0.1` is the version that answers the first install report: the .deb installed and nothing appeared.
The cause was in the update path's own precondition — `cutie-ui --activate` asked the bus for the panel,
and with no compositor carrying the panel the daemon was never started either, so the desktop entry
launched a program that decided to do nothing and said so nowhere. Now the daemon cold-starts, and the
window that says what is missing (`cutie-settings`) exists independently of the compositor, so an update
can always be asked for.
