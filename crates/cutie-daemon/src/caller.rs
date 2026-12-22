// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 zickrian

use zbus::message::Header;
use zbus::names::BusName;
use zbus::proxy::CacheProperties;
use zbus::{Connection, fdo};

/// The shell surfaces allowed to drive the methods that draw on screen, start a share, or hand the
/// assistant a command: the Cutie panel in cutefish-compositor, the menu bar that shows its resting
/// state, and the settings window. A new surface that calls these needs its own name here.
const CALLERS: &[&str] = &[
    cutie_core::shell::UI_BUS,
    "org.cutefish.MenuBar",
    cutie_core::shell::SETTINGS_BUS,
];

/// Refuses the call unless it comes from one of the shell surfaces above.
pub async fn ui_only(connection: &Connection, header: &Header<'_>) -> fdo::Result<()> {
    let sender = header.sender().map(|s| s.as_str().to_owned());
    for caller in CALLERS {
        if let Some(owner) = name_owner(connection, caller).await
            && allowed(sender.as_deref(), Some(owner.as_str()))
        {
            return Ok(());
        }
    }
    Err(fdo::Error::AccessDenied(
        "only the Cutie shell surfaces may call this".into(),
    ))
}

/// The unique name `well_known` has on the bus, if the shell registered it.
async fn name_owner(connection: &Connection, well_known: &str) -> Option<String> {
    let dbus = fdo::DBusProxy::builder(connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await
        .ok()?;
    let owner = dbus
        .get_name_owner(BusName::try_from(well_known).ok()?)
        .await
        .ok()?;
    Some(owner.as_str().to_owned())
}

/// True when the sender is one of those names' own bus name; a caller the bus did not name never
/// passes, so an anonymous or spoofed sender cannot borrow a shell surface's privileges.
fn allowed(sender: Option<&str>, owner: Option<&str>) -> bool {
    matches!((sender, owner), (Some(sender), Some(owner)) if sender == owner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_shell_surfaces_get_in() {
        assert!(allowed(Some(":1.12"), Some(":1.12")));
        assert!(!allowed(Some(":1.40"), Some(":1.12")));
        // No shell (a test session), or a sender the bus did not name: no.
        assert!(!allowed(Some(":1.40"), None));
        assert!(!allowed(None, Some(":1.12")));
    }

    #[test]
    fn the_cutie_names_are_the_allowed_callers() {
        // Spelled out again rather than read from the constants: widening this list — to a window, a
        // menu bar, anything — has to be a choice made in two files, and one of them is the gate.
        assert_eq!(
            CALLERS,
            [
                "org.cutefish.CutieUi",
                "org.cutefish.MenuBar",
                "org.cutefish.CutieSettings"
            ]
        );
        // The settings window is in because it is where an update is asked for. It is a separate
        // program with a separate name, never a second owner of the panel's.
        assert_eq!(CALLERS[2], cutie_core::shell::SETTINGS_BUS);
        assert_ne!(cutie_core::shell::SETTINGS_BUS, cutie_core::shell::UI_BUS);
        // The panel's name must be distinct from the daemon's own bus name, or every program on the
        // session bus would be authorized by owning it.
        assert!(!CALLERS.contains(&crate::BUS_NAME));
    }
}
