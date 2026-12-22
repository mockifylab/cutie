// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 zickrian

//! The D-Bus names Cutie's parts answer on, in one place, because three programs have to agree:
//! `cutied`, the panel built into cutefish-compositor, and the `cutie-ui` command. The C++ side
//! mirrors these as literals in its own header; changing one here means changing it there.

/// The daemon: every page's data (media, notifications, calendar, clipboard, devices...) and its
/// signals. cutied owns this name, so any program may reach it by name alone.
pub const DAEMON_BUS: &str = "org.cutefish.Cutie";

/// The object the daemon's interfaces live under, and the shelf window's own bus name and path.
pub const DAEMON_PATH: &str = "/org/cutefish/Cutie/Daemon";
pub const SHELF_BUS: &str = "org.cutefish.Cutie.ShelfWindow";
pub const SHELF_PATH: &str = "/org/cutefish/Cutie/ShelfWindow";

/// The panel inside the shell. It owns this name so `cutied` knows the calls that draw on screen,
/// start a phone share, or hand over a command came from the shell and not from some other program;
/// see cutie-daemon's `caller.rs`, which only lets through names listed there.
pub const UI_BUS: &str = "org.cutefish.CutieUi";
pub const UI_PATH: &str = "/org/cutefish/Cutie/Ui";

/// What `cutie-ui` calls on the panel, and what the panel sends when its state changes.
pub const UI_INTERFACE: &str = "org.cutefish.Cutie.Ui1";

/// The panel's methods: `cutie-ui --activate` and `--settings` are thin calls over two of them.
pub mod ui {
    pub const SHOW: &str = "Show";
    pub const SET_OPEN: &str = "SetOpen";
    pub const SHOW_SETTINGS: &str = "ShowSettings";
    pub const FOCUS_TAB: &str = "FocusTab";
    pub const STATE_CHANGED: &str = "StateChanged";
}

/// The settings window (`cutie-settings`). It owns this name so `cutied` lets it through the same
/// gate the panel passes: asking to download and install a package is a shell action, not something
/// any program on the session bus gets to do.
pub const SETTINGS_BUS: &str = "org.cutefish.CutieSettings";

/// What the window answers on, and the one call anyone may make on it: `Raise` shows the window that
/// is already running, which is what a second click on the desktop entry, or the notch's gear, means.
/// The name is D-Bus-activatable, so when nobody owns it the bus starts the program instead.
pub const SETTINGS_PATH: &str = "/org/cutefish/Cutie/Settings";
pub const SETTINGS_INTERFACE: &str = "org.cutefish.Cutie.Settings1";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_are_distinct_and_well_formed() {
        // The panel authorizes itself by name, so it must never share the daemon's: one program
        // owning both would let any caller pass as the shell.
        assert_ne!(UI_BUS, DAEMON_BUS);
        assert_ne!(SHELF_BUS, DAEMON_BUS);
        // The settings window is a separate program with the shell's privileges, so it needs a name
        // of its own rather than borrowing the panel's.
        assert_ne!(SETTINGS_BUS, DAEMON_BUS);
        assert_ne!(SETTINGS_BUS, UI_BUS);
        for name in [
            DAEMON_BUS,
            SHELF_BUS,
            UI_BUS,
            SETTINGS_BUS,
            UI_INTERFACE,
            SETTINGS_INTERFACE,
        ] {
            assert!(
                name.starts_with("org.cutefish."),
                "{name} is not under the Cutefish namespace"
            );
            assert!(
                name.split('.').all(|part| !part.is_empty()),
                "{name} has an empty element"
            );
        }
        // Interface elements may not start with a lower-case letter's underscore tricks, and paths
        // must be absolute and unmangled.
        let tail = UI_INTERFACE.rsplit('.').next().unwrap();
        assert!(tail.starts_with(char::is_uppercase), "{UI_INTERFACE}");
        for path in [DAEMON_PATH, SHELF_PATH, UI_PATH, SETTINGS_PATH] {
            assert!(
                path.starts_with('/') && !path.ends_with('/') && !path.contains("//"),
                "{path}"
            );
        }
    }
}
