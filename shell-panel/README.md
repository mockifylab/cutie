# Cutie's notch: the shell panel

The notch itself is not a program. It is a component of `cutefish-compositor`, drawn by the same
Skia painter as the menu bar, the Control Center and the OSD, which is the only thing on a Cutefish
session that can put pixels at the middle of the screen's top edge above every window. So these
sources build into the desktop, not into `cutie_1.0.0_amd64.deb`; the .deb ships `cutied`,
`cutie-ui`, `cutie-shelf` and `cutie-whisper` and Suggests a compositor that carries this.

Why not Qt5/QML over X11: this session is Wayland (`cutefish-compositor --socket cutefish-0`, with
Xwayland for X11 clients), there is no KWin and no Qt5/KF5 windowsystem on the image, so
`_KDE_NET_WM_BLUR_BEHIND_REGION` has nothing to read it and a QML overlay window would be one more
client guessing at the compositor's own blur. The glass here is the compositor's real material.

## Files

| File | Goes to |
| --- | --- |
| `cutie.h`, `cutie.cpp` | `src/shell/cutie/` |

## 1. Add the component to the shell

Append to `src/shell/components.cmake` (the block below is what it looks like for its neighbours):

```cmake
add_library(cutefish-shell-cutie STATIC
    src/shell/cutie/cutie.cpp
    src/shell/cutie/cutie.h
)
target_link_libraries(cutefish-shell-cutie PUBLIC cutefish-shell)
target_link_libraries(cutefish-compositor PRIVATE cutefish-shell-cutie)
```

## 2. Build it

In `src/CMakeLists.txt` (or wherever the other `add_subdirectory(src/shell/...)` lines are) nothing
is needed: `components.cmake` lists the sources directly. Then

```sh
cmake --build build -j"$(nproc)" -- cutefish-compositor
```

## 3. Put it on the screen

In `src/core/compositor_shell.cpp`, after the menu bar exists (the notch hangs from the bar's strip
and needs `m_dockLayout` for the fullscreen test), beside the other `addComponent` calls:

```cpp
    auto *cutie = m_shell->addComponent(
            std::make_unique<shell::Cutie>(m_shell.get(), preferencesFile("shell")));
    cutie->barCovered = [this] {
        const shell::Shell::Output *output = m_shell->output({});
        return output && m_dockLayout.workspaceStateFor(output->bounds) == wm::WorkspaceState::Fullscreen;
    };
```

`shell::Cutie` takes the path to the shell's own preferences file because that is where
`Cutie/Glass` lives, exactly as the dock and the menu bar take it.

Add `#include "shell/cutie/cutie.h"` to that file's includes.

## What it puts on the bus

`org.cutefish.CutieUi` at `/org/cutefish/Cutie/Ui`, interface `org.cutefish.Cutie.Ui1` — the names
`cutie-core`'s `shell` module gives, and the one `cutied` accepts as the shell when it authorizes a
call (see `crates/cutie-daemon/src/caller.rs`).

- Methods: `Show`, `SetOpen(b)`, `ShowSettings`, `FocusTab(s)`, `Notify(s app, s summary, s body)`,
  `SetMode(s glass|black)`
- Properties: `Open`, `Tab`, `Mode`, `Daemon`
- Signal: `StateChanged(s)` with `open`, `resting`, or `tab <name>`

It reads `org.cutefish.Cutie` → `Media1.NowPlaying` (JSON) and follows that name's owner, so the
island says what it knows the moment cutied arrives or leaves.

## The shape

One closed path, flat on the screen's top edge: horizontal along `y = 0`, out through a concave
quadratic ear on each side, down the sides, and around the bottom corners with 17 logical pixel
radii. Quadratics rather than arcs because the sign convention of an arc is exactly how a shoulder
becomes a bulge.

The window is re-centred from its own width on every frame of the spring
(`x = (outputWidth - width) / 2`), never nudged, which is why opening and closing cannot drift to one
side. The spring is the look's own `GlassPresenceAnimator`, and the blur region is recomputed to the
same path each frame so the glass edge never lags the shape.

## Seeing it without rebuilding the desktop

```sh
dbus-send --session --print-reply --dest=org.cutefish.CutieUi /org/cutefish/Cutie/Ui \
    org.cutefish.Cutie.Ui1.FocusTab string:media
busctl --user set-property org.cutefish.CutieUi /org/cutefish/Cutie/Ui org.cutefish.Cutie.Ui1 Mode s black
```
