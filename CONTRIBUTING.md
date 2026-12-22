# Contributing to Cutie

Thanks for helping! This guide covers how to build, test and send changes.
By taking part you agree to the [Code of Conduct](CODE_OF_CONDUCT.md).
Security problems go privately to the maintainer; see [SECURITY.md](SECURITY.md).

Cutie is a fork of [Isle](https://github.com/zickrian/isle): the daemon is upstream's, the shell UI
is this port's. [docs/cutefish.md](docs/cutefish.md) says what changed and what is left open — read
it first, and [docs/product-spec.md](docs/product-spec.md) for how the island is meant to behave.

## Ground rules

- **The spec leads.** [`docs/product-spec.md`](docs/product-spec.md) defines how the island looks and
  behaves. If a change alters behaviour, update the spec in the same pull request.
- **The daemon owns the knowing, the shell owns the drawing.** Rules that can be unit tested belong in
  `crates/cutie-core` and `crates/cutie-daemon`; the compositor panel (`shell-panel/`) reads the bus and
  paints. A new page is usually both: an interface on `org.cutefish.Cutie`, then the panel's side of it.
- **Stay light.** No polling, no timers that run while nothing is visible, and animations that stop
  when they settle. Nothing on the bus is asked for twice when it can be followed instead.
- **Nothing goes online unasked.** A feature that uses the network says so in
  [SECURITY.md](SECURITY.md#what-leaves-your-computer) in the same pull request, and can be turned off.
- **Cutie's own words.** Describe Cutie, its look and its settings in their own terms: no other
  operating system's names or comparisons in code, settings keys, UI text or docs.

## Building

```sh
cargo build                              # cutie-core, cutie-assistant, cutied and cutie-ui
cargo build -p cutie-shelf               # needs libgtk-4-dev
cargo build -p cutie-whisper             # needs cmake, g++, libclang-dev; libvulkan-dev and glslc for the GPU
packaging/build-deb.sh                   # → dist/cutie_<version>_amd64.deb
```

The notch is not in that package: it is a component of `cutefish-compositor`, and
[`shell-panel/README.md`](shell-panel/README.md) gives the files, the CMake block and the
`compositor_shell.cpp` wiring. Building it needs a checkout of the desktop's own sources and its
toolkit headers; `cutefish-compositor` then carries it, not the .deb.

## Checks

Run these before sending a pull request; CI (`.github/workflows/build.yml`) runs the same, on Debian 13.

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test                                # 519 tests: core, assistant, daemon, ui
shellcheck packaging/*.sh scripts/*.sh
cargo deny check                          # advisories and licences (deny.toml)
```

`cutie-shelf` needs GTK 4 and `cutie-whisper` needs `cmake`/`glslc`, so they are outside
`default-members`; add `--workspace` to include them when those are installed. `cutie-windows` builds
on Windows (`--target x86_64-pc-windows-msvc`); on Linux its platform-free parts are not built at all,
which is why the release channel's own tests are the check there.

The daemon's tests need no session: they run against in-memory fakes. Anything that touches D-Bus for
real runs on a private bus:

```sh
dbus-run-session -- ./target/debug/cutied --doctor
```

## Trying it without logging out

```sh
cutie-ui --status          # which of cutied and the panel answer on this session bus
cutie-ui --open            # expand the island, as a hover would
cutie-ui --tab media       # jump to a page
journalctl --user -u cutied -f
```

The panel lives inside the compositor, so seeing a change to it means rebuilding `cutefish-compositor`
and restarting the session — nothing can be hot-loaded. To watch the bus instead, drive the panel with
`dbus-send`, as at the foot of [`shell-panel/README.md`](shell-panel/README.md).

`reference/gnome-extension/` is upstream's JavaScript extension, kept because the daemon's parity test
reads `src/actionRules.js` from it and because it is the specification the remaining pages were built
against. It is not built, installed or shipped here.

## Code style

- Rust: `rustfmt` defaults, `clippy` clean, doc comments on public items. Comments explain *why*, not
  *what*.
- C++ (the panel): the compositor's own style — 4 spaces, `m_` members, camelCase functions, and
  `Cutie`-prefixed class names, because the shell's libraries collide on duplicate symbols at link.
- Names are Cutefish's: `org.cutefish.*` on the bus, `cutie` under `~/.config`, `~/.local/share` and
  `~/.cache`. `crates/cutie-core/src/shell.rs` is the one place those names are written; the panel
  mirrors them, and a change there goes in both.
- Every source file starts with `SPDX-License-Identifier: GPL-3.0-or-later`. Upstream's copyright lines
  stay on the code he wrote.

## Commits and pull requests

- One topic per pull request: two fixes are two pull requests, so each can be reviewed, tested and
  taken on its own. Describe what changed and how you tested it.
- When `main` moves on, rebase on it rather than merging it in.
- For visual changes, include a screenshot from a real session. The notch has never been seen running
  (see [docs/cutefish.md](docs/cutefish.md)), so the first pull request that carries pictures of it is
  worth extra review. `docs/images/` are upstream Isle's, on GNOME, and stay labelled as such.

## Releasing

1. Move the `[Unreleased]` notes in `CHANGELOG.md` under a new version and date, and set the same
   version in `Cargo.toml`.
2. Commit, then tag and push: `git tag -a v1.2.3 -m "Cutie 1.2.3"` and `git push origin main v1.2.3`.
3. `.github/workflows/build.yml` checks the tag against `Cargo.toml`, builds
   `cutie_1.2.3_amd64.deb` and `cutie-1.2.3-source.tar.gz` with their `SHA256SUMS`, and attaches them
   to a release whose notes are that version's changelog section.

Keep the .deb's name exactly as `packaging/build-deb.sh` writes it: `crates/cutie-core/src/release.rs`
looks for `cutie_<version>_<arch>.deb`, and that is how `cutied` decides a newer release exists for
this system.
