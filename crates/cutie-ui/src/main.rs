// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 zickrian

//! `cutie-ui`: the command the desktop file and the keyboard run. The notch itself is drawn by the
//! panel built into cutefish-compositor, so this only speaks to that panel over D-Bus — it holds no
//! state, and starts nothing. Names come from cutie-core, so a rename lands in one place.

use anyhow::{Context, Result, bail};
use cutie_core::shell;
use zbus::Connection;

const HELP: &str = "cutie-ui: ask the Cutie notch in the Cutefish shell to do something

Usage: cutie-ui [--activate | --open | --close | --settings | --tab NAME | --status | --version | --help]
  --activate     show the notch if the shell hid it
  --open         expand it, as a hover or Super+I would
  --close        collapse it back to the resting pill
  --settings     open its settings page
  --tab NAME     jump to a tab: home, media, notifications, calendar, timer, clipboard,
                 shelf, devices, usage, system, assistant
  --status       say which of cutied and the panel answer on the session bus
  --version      print the version

Nothing here starts the notch: it appears when cutefish-compositor starts with Cutie built in.";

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
        Command::Activate => call(shell::ui::SHOW, &()).await,
        Command::Open(open) => call(shell::ui::SET_OPEN, &(open,)).await,
        Command::Settings => call(shell::ui::SHOW_SETTINGS, &()).await,
        Command::Tab(tab) => call(shell::ui::FOCUS_TAB, &(&tab,)).await,
    }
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
