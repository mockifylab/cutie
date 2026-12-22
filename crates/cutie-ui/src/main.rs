// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 zickrian

//! `cutie-ui`: the command the desktop file and the keyboard run. The notch itself is drawn by the
//! panel built into cutefish-compositor, so this only speaks to that panel over D-Bus — except that
//! `--activate`, which the session runs at login, first asks the bus to start `cutied`. It holds no
//! state of its own. Names come from cutie-core, so a rename lands in one place.

use anyhow::{Context, Result, bail};
use cutie_core::shell;
use zbus::Connection;

const HELP: &str = "cutie-ui: ask the Cutie notch in the Cutefish shell to do something

Usage: cutie-ui [--activate | --open | --close | --settings | --tab NAME | --status | --version | --help]
  --activate     start cutied and show the notch, as the session's autostart entry does
  --open         expand it, as a hover or Super+I would
  --close        collapse it back to the resting pill
  --settings     open the settings window, starting it when it is not running
  --tab NAME     jump to a tab: home, media, notifications, calendar, timer, clipboard,
                 shelf, devices, usage, system, assistant
  --status       say which of cutied and the panel answer on the session bus
  --version      print the version

Only --activate starts anything, and only the daemon. The notch is drawn by cutefish-compositor: it
appears when that is built with Cutie's panel in (shell-panel/), not from here.";

/// What the command line asked for. Parsed apart from the bus work so it can be tested without one.
#[derive(Debug, PartialEq, Eq)]
enum Command {
    Help,
    Version,
    Status,
    Activate,
    Open(bool),
    Settings,
    Tab(String),
}

fn parse(args: &[String]) -> Result<Command> {
    let mut iter = args.iter();
    let Some(first) = iter.next() else {
        return Ok(Command::Activate);
    };
    // One flag only: two would mean the caller is unsure what it wants, and guessing helps nobody.
    if iter.next().is_some() {
        bail!("cutie-ui takes one option; try: cutie-ui --help");
    }
    let command = match first.as_str() {
        "--help" | "-h" => Command::Help,
        "--version" => Command::Version,
        "--status" => Command::Status,
        "--activate" => Command::Activate,
        "--open" => Command::Open(true),
        "--close" => Command::Open(false),
        "--settings" => Command::Settings,
        "--tab" | "-t" => bail!("--tab needs a name: cutie-ui --tab media"),
        other if other.starts_with("--tab=") => {
            let tab = other.trim_start_matches("--tab=").to_owned();
            if tab.is_empty() {
                bail!("--tab needs a name: cutie-ui --tab media");
            }
            Command::Tab(tab)
        }
        other => bail!("unknown option {other}; try: cutie-ui --help"),
    };
    Ok(command)
}

fn main() -> Result<()> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(run())
}

async fn run() -> Result<()> {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    match parse(&args)? {
        Command::Help => {
            print!("{HELP}");
            Ok(())
        }

        Command::Version => {
            println!("cutie-ui {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Command::Status => status().await,
        Command::Activate => activate().await,
        Command::Open(open) => call(shell::ui::SET_OPEN, &(open,)).await,
        Command::Settings => settings().await,
        Command::Tab(tab) => call(shell::ui::FOCUS_TAB, &(&tab,)).await,
    }
}

/// What the session's autostart entry runs: bring `cutied` up, and ask the shell for its notch.
///
/// Starting the daemon is the part that must not be skipped. Until now `cutie-ui` began by looking
/// for the panel and gave up without it, so a session whose compositor was built without Cutie had
/// no daemon either: no media tracking, no notifications, no update check — and the .deb installed
/// looked, from the outside, like an app that would not open.
async fn activate() -> Result<()> {
    let connection = Connection::session().await.context("no session bus")?;
    start_service(&connection, shell::DAEMON_BUS).await?;
    if owner(&connection, shell::UI_BUS).await?.is_none() {
        println!(
            "cutied is running. The notch itself is drawn by cutefish-compositor, and this session's \
             build has no Cutie panel in it (cutie-ui --status shows what answers)."
        );
        return Ok(());
    }
    show(&connection, shell::ui::SHOW, &()).await
}

/// Asks the bus to start `name`, which its activation file answers with the program itself; already
/// running counts as success, since that is what the ask was for.
async fn start_service(connection: &Connection, name: &str) -> Result<()> {
    let dbus = zbus::fdo::DBusProxy::builder(connection)
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()
        .await
        .context("the session bus would not talk")?;
    // Both names are well-known by construction; a rename in cutie-core has to still parse here.
    let wanted: zbus::names::WellKnownName = name
        .try_into()
        .with_context(|| format!("{name} is not a well-known bus name"))?;
    match dbus.start_service_by_name(wanted, 0).await {
        Ok(_) => Ok(()),
        // The package's activation file is missing: this program was never installed here.
        Err(zbus::fdo::Error::FileNotFound(_)) | Err(zbus::fdo::Error::ServiceUnknown(_)) => {
            anyhow::bail!(
                "{name} is not on the session bus and nothing can start it: install the Cutie \
                 package (its programs are activated by /usr/share/dbus-1/services)"
            )
        }
        Err(err) => Err(err).with_context(|| format!("{name} would not start")),
    }
}

/// The settings window: raise the one that is already open, or have the bus start it. Deliberately not
/// a call on the panel — a session whose compositor has no Cutie panel still has settings, and the
/// window is where an update is asked for.
async fn settings() -> Result<()> {
    let connection = Connection::session().await.context("no session bus")?;
    if owner(&connection, shell::SETTINGS_BUS).await?.is_some() {
        let proxy = zbus::Proxy::new(
            &connection,
            shell::SETTINGS_BUS,
            shell::SETTINGS_PATH,
            shell::SETTINGS_INTERFACE,
        )
        .await?;
        return proxy
            .call::<_, _, ()>("Raise", &())
            .await
            .context("the settings window would not raise");
    }
    start_service(&connection, shell::SETTINGS_BUS).await
}

/// `Show` on the panel, whose owner the caller has just checked for.
async fn show(connection: &Connection, method: &str, body: &()) -> Result<()> {
    let proxy = zbus::Proxy::new(
        connection,
        shell::UI_BUS,
        shell::UI_PATH,
        shell::UI_INTERFACE,
    )
    .await?;
    proxy
        .call::<_, _, ()>(method, body)
        .await
        .with_context(|| format!("the panel refused {method}"))
}

/// The panel's proxy, or a plain word about the shell not having it. Reaching a name nobody owns is
/// otherwise a zbus message that reads like a bug in Cutie rather than in the session.
async fn panel(connection: &Connection) -> Result<zbus::Proxy<'_>> {
    if owner(connection, shell::UI_BUS).await?.is_none() {
        bail!(
            "the Cutie panel is not running: it is part of cutefish-compositor, so start a Cutefish \
             session with Cutie built in (cutie-ui --status shows what answers)"
        );
    }
    Ok(zbus::Proxy::new(
        connection,
        shell::UI_BUS,
        shell::UI_PATH,
        shell::UI_INTERFACE,
    )
    .await?)
}

async fn call<B>(method: &str, body: &B) -> Result<()>
where
    B: serde::ser::Serialize + zbus::zvariant::DynamicType,
{
    let connection = Connection::session().await.context("no session bus")?;
    let proxy = panel(&connection).await?;
    // Every one of these answers with nothing but whether the panel took the request; a reply is what
    // proves it, so waiting is not waste.
    proxy
        .call::<_, _, ()>(method, body)
        .await
        .with_context(|| format!("the panel refused {method}"))?;
    Ok(())
}

/// Who owns `name`, as a unique bus name; `None` when nobody does.
async fn owner(connection: &Connection, name: &str) -> Result<Option<String>> {
    let dbus = zbus::fdo::DBusProxy::builder(connection)
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()
        .await?;
    let owned = dbus
        .get_name_owner(name.try_into()?)
        .await
        .ok()
        .map(|name| name.as_str().to_owned());
    Ok(owned)
}

/// Which parts are up, and their process ids, since a stale cutied under another name is the usual
/// reason a notch shows nothing.
async fn status() -> Result<()> {
    let connection = Connection::session().await.context("no session bus")?;
    for (label, name) in [
        ("cutied", shell::DAEMON_BUS),
        ("the shell's panel", shell::UI_BUS),
        ("the files shelf", shell::SHELF_BUS),
    ] {
        match owner(&connection, name).await? {
            Some(unique) => {
                let pid = pid(&connection, &unique).await;
                println!(
                    "{label}: {name} held by {unique}{}",
                    match pid {
                        Some(pid) => format!(" (pid {pid})"),
                        None => String::new(),
                    }
                );
            }
            None => println!("{label}: {name} is not on the session bus"),
        }
    }
    Ok(())
}

/// The process behind a unique name, when the bus will say (it does not for another user's).
async fn pid(connection: &Connection, unique: &str) -> Option<u32> {
    let dbus = zbus::fdo::DBusProxy::builder(connection)
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()
        .await
        .ok()?;
    let name: zbus::names::BusName<'_> = unique.try_into().ok()?;
    dbus.get_connection_unix_process_id(name).await.ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn no_option_shows_the_notch() {
        assert_eq!(parse(&[]).unwrap(), Command::Activate);
    }

    #[test]
    fn each_option_means_one_thing() {
        assert_eq!(parse(&args(&["--open"])).unwrap(), Command::Open(true));
        assert_eq!(parse(&args(&["--close"])).unwrap(), Command::Open(false));
        assert_eq!(parse(&args(&["--settings"])).unwrap(), Command::Settings);
        assert_eq!(
            parse(&args(&["--tab=clipboard"])).unwrap(),
            Command::Tab("clipboard".into())
        );
        assert_eq!(parse(&args(&["--status"])).unwrap(), Command::Status);
        assert_eq!(parse(&args(&["--help"])).unwrap(), Command::Help);
    }

    #[test]
    fn a_tab_alone_is_not_a_command() {
        // "--tab" without its name would otherwise be read as no tab, and quietly do nothing.
        assert!(parse(&args(&["--tab"])).is_err());
        assert!(parse(&args(&["--tab="])).is_err());
    }

    #[test]
    fn two_options_are_refused() {
        assert!(parse(&args(&["--open", "--close"])).is_err());
    }

    #[test]
    fn an_unknown_option_says_so() {
        assert!(parse(&args(&["--launch"])).is_err());
    }
}
