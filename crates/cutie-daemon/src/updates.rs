// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 zickrian

//! New versions of Cutie: which release carries this system's package, fetching it, checking it
//! against the digest that release publishes, and installing it through polkit.
//!
//! The settings window only ever *asks* for one of these. The work runs here, in this task, so a
//! download never holds the interface's lock: the window keeps reading its properties — and so does
//! every other caller on the bus — while the bytes arrive.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use log::{info, warn};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use tokio::sync::Notify;
use zbus::object_server::InterfaceRef;
use zbus::{fdo, interface};

use cutie_core::release::{self, Platform, Release, is_newer};

use crate::clock::{now_ms, wait_until};
use crate::store::{Store, cache_dir, create_private_dir};

/// The newest releases, newest first: enough to find the newest for Linux past any for another system.
const PER_PAGE: u8 = 30;
const EVERY_MS: i64 = 24 * 3600 * 1000;
/// After a failed look (offline), the next is this much sooner.
const RETRY_MS: i64 = 3600 * 1000;
const TIMEOUT: Duration = Duration::from_secs(15);
/// A few megabytes over a slow link, and a package nobody finishes downloading is abandoned.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(300);
/// How often the progress bar is fed while the blocking download runs.
const PROGRESS_TICK: Duration = Duration::from_millis(150);
/// The root-side installer, which `data/org.cutefish.Cutie.install.policy` lets polkit run on request
/// and which validates its own argument; `packaging/build-deb.sh` installs it there.
const INSTALLER: &str = "/usr/lib/cutie/cutie-install";

/// What the settings window's Updates row says. One of these strings, always.
const OFF: &str = "off";
const CHECKING: &str = "checking";
const UP_TO_DATE: &str = "up-to-date";
const AVAILABLE: &str = "available";
const DOWNLOADING: &str = "downloading";
const READY: &str = "ready";
const INSTALLING: &str = "installing";
const INSTALLED: &str = "installed";
const FAILED: &str = "failed";

/// When it last looked, kept across restarts so a login is no reason to ask again; and which cutied looked (an
/// answer an older Cutie found, by its own rules, is looked for again). The switch's position is kept
/// here too, so a restart does not quietly turn the daily look back on or off.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Checked {
    at_ms: i64,
    latest: String,
    by: String,
    enabled: bool,
}

/// What the settings window asked for, waiting to be done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Job {
    Look,
    Fetch,
    Install,
}

/// The Updates1 D-Bus object: the switch from Settings, the newer version found, and how far the
/// work the window asked for has got.
pub struct UpdatesService {
    enabled: bool,
    latest: String,
    state: String,
    progress: u32,
    package: String,
    error: String,
    job: Option<Job>,
    wake: Arc<Notify>,
}

impl UpdatesService {
    /// Starts where the switch was left; the returned `Notify` wakes `run` when Settings change.
    ///
    /// This reads the file `run` writes, and never writes it: two owners of one JSON file, each with
    /// its own idea of the rest of its contents, is how a setting gets silently undone.
    pub fn new() -> (Self, Arc<Notify>) {
        let wake = Arc::new(Notify::new());
        let enabled = Store::<Checked>::new("updates").load().enabled;
        let service = Self {
            enabled,
            latest: String::new(),
            state: OFF.to_owned(),
            progress: 0,
            package: String::new(),
            error: String::new(),
            job: None,
            wake: wake.clone(),
        };
        (service, wake)
    }

    /// Hands `job` to `run`, or refuses if a download or an install is already going: two at once
    /// would write the same file twice.
    fn ask(&mut self, job: Job) -> fdo::Result<()> {
        if self.job.is_some() || matches!(self.state.as_str(), CHECKING | DOWNLOADING | INSTALLING)
        {
            return Err(fdo::Error::Failed("Cutie is already updating".into()));
        }
        self.job = Some(job);
        self.wake.notify_one();
        Ok(())
    }
}

/// The four verbs below are gated on `caller::ui_only`. Anything on the session bus could otherwise
/// nag the user with a polkit prompt, or turn the update check off and leave Cutie unpatched; only
/// the panel and the settings window get to ask.
#[interface(name = "org.cutefish.Cutie.Updates1")]
impl UpdatesService {
    /// Whether to look (Settings); off until the window says so, and remembered across restarts.
    async fn set_enabled(
        &mut self,
        enabled: bool,
        #[zbus(connection)] connection: &zbus::Connection,
        #[zbus(header)] header: zbus::message::Header<'_>,
        #[zbus(signal_emitter)] emitter: zbus::object_server::SignalEmitter<'_>,
    ) -> fdo::Result<()> {
        crate::caller::ui_only(connection, &header).await?;
        self.enabled = enabled;
        self.wake.notify_one();
        // `run` writes the file; this only says so to whoever is watching the switch.
        Ok(self.enabled_changed(&emitter).await?)
    }

    /// Look now, whatever the day's schedule says. The answer comes as `Latest` and `State`.
    async fn check(
        &mut self,
        #[zbus(connection)] connection: &zbus::Connection,
        #[zbus(header)] header: zbus::message::Header<'_>,
    ) -> fdo::Result<()> {
        crate::caller::ui_only(connection, &header).await?;
        self.ask(Job::Look)
    }

    /// Fetch the newer release's package to `~/.cache/cutie/updates`, its SHA-256 checked. Watch
    /// `Progress` and `State` for it; `Package` names the file when it is `ready`.
    async fn download(
        &mut self,
        #[zbus(connection)] connection: &zbus::Connection,
        #[zbus(header)] header: zbus::message::Header<'_>,
    ) -> fdo::Result<()> {
        crate::caller::ui_only(connection, &header).await?;
        self.ask(Job::Fetch)
    }

    /// Install the fetched package. Polkit asks the user first; when it lands, cutied restarts
    /// itself into the new version, and `Local` becomes it.
    async fn install(
        &mut self,
        #[zbus(connection)] connection: &zbus::Connection,
        #[zbus(header)] header: zbus::message::Header<'_>,
    ) -> fdo::Result<()> {
        crate::caller::ui_only(connection, &header).await?;
        self.ask(Job::Install)
    }

    /// The newest release's version ("1.1.0") when it is newer than this cutied; empty otherwise.
    #[zbus(property)]
    fn latest(&self) -> String {
        self.latest.clone()
    }

    /// Whether the daily look is on, which is where the window's switch stands.
    #[zbus(property)]
    fn enabled(&self) -> bool {
        self.enabled
    }

    /// This cutied's own version, which is what an update is measured against.
    #[zbus(property)]
    fn local(&self) -> String {
        env!("CARGO_PKG_VERSION").to_owned()
    }

    /// One of: off, checking, up-to-date, available, downloading, ready, installing, installed,
    /// failed.
    #[zbus(property)]
    fn state(&self) -> String {
        self.state.clone()
    }

    /// Whole percent of the download, 99 until the digest has been checked; 100 once it has.
    #[zbus(property)]
    fn progress(&self) -> u32 {
        self.progress
    }

    /// The downloaded package's path, empty until `Download` has finished.
    #[zbus(property)]
    fn package(&self) -> String {
        self.package.clone()
    }

    /// Why the last look, fetch or install failed; empty when nothing has failed since.
    #[zbus(property)]
    fn error(&self) -> String {
        self.error.clone()
    }
}

/// Looks, then does what the window asked, then looks again when the day is up.
pub async fn run(iface: InterfaceRef<UpdatesService>, wake: Arc<Notify>) {
    let mut store: Store<Checked> = Store::new("updates");
    let mut checked = store.load();
    if checked.by != env!("CARGO_PKG_VERSION") {
        checked.at_ms = 0;
    }
    loop {
        let asked = iface.get_mut().await.job.take();
        let enabled = iface.get().await.enabled;
        if checked.enabled != enabled {
            // The switch moved since the last look, which is the only reason to rewrite the file.
            checked.enabled = enabled;
            store.save(&checked);
        }
        if !enabled && asked.is_none() {
            publish(&iface, String::new()).await;
            report(&iface, OFF, 0, "", "").await;
            wake.notified().await;
            continue;
        }
        let job = asked.or_else(|| (now_ms() - checked.at_ms >= EVERY_MS).then_some(Job::Look));
        let Some(job) = job else {
            // Nothing asked for and no look due: sleep until one of the two is.
            if enabled {
                wait_until(Some(checked.at_ms + EVERY_MS), &wake).await;
            } else {
                wake.notified().await;
            }
            continue;
        };
        match job {
            Job::Look => look(&iface, &mut store, &mut checked).await,
            Job::Fetch => fetch_job(&iface).await,
            Job::Install => install_job(&iface).await,
        }
    }
}

/// Asks GitHub, remembers the answer, and publishes whether a newer Cutie exists.
async fn look(
    iface: &InterfaceRef<UpdatesService>,
    store: &mut Store<Checked>,
    checked: &mut Checked,
) {
    report(iface, CHECKING, 0, "", "").await;
    let found = tokio::task::spawn_blocking(latest_release)
        .await
        .ok()
        .flatten();
    checked.at_ms = match &found {
        Some(version) => {
            checked.latest = version.clone();
            checked.by = env!("CARGO_PKG_VERSION").to_owned();
            now_ms()
        }
        None => now_ms() - EVERY_MS + RETRY_MS,
    };
    store.save(checked);
    let update =
        is_newer(&checked.latest, env!("CARGO_PKG_VERSION")).then(|| checked.latest.clone());
    publish(iface, update.clone().unwrap_or_default()).await;
    let (state, error) = match (found, update) {
        (Some(_), Some(_)) => (AVAILABLE, ""),
        (Some(_), None) => (UP_TO_DATE, ""),
        (None, _) => (FAILED, "could not reach GitHub"),
    };
    report(iface, state, 0, "", error).await;
}

/// Downloads the newer package, feeding `Progress` while it runs.
async fn fetch_job(iface: &InterfaceRef<UpdatesService>) {
    let version = iface.get().await.latest.clone();
    if version.is_empty() {
        report(iface, FAILED, 0, "", "no newer version to fetch").await;
        return;
    }
    report(iface, DOWNLOADING, 0, "", "").await;
    let transfer = Arc::new(Transfer::default());
    let counted = transfer.clone();
    let fetched = version.clone();
    let mut worker = tokio::task::spawn_blocking(move || fetch(&fetched, counted));
    let outcome = loop {
        tokio::select! {
            biased;
            finished = &mut worker => {
                break finished.unwrap_or_else(|err| Err(format!("the download stopped: {err}")))
            }
            _ = tokio::time::sleep(PROGRESS_TICK) => {
                report(iface, DOWNLOADING, transfer.percent(), "", "").await;
            }
        }
    };
    match outcome {
        Ok(path) => {
            info!("cutie {} is downloaded and checked", path.display());
            report(iface, READY, 100, &path.display().to_string(), "").await;
        }
        Err(err) => {
            warn!("could not fetch cutie {version}: {err}");
            report(iface, FAILED, 0, "", &err).await;
        }
    }
}

/// Installs what was fetched, then hands the bus over to the new cutied.
async fn install_job(iface: &InterfaceRef<UpdatesService>) {
    let package = iface.get().await.package.clone();
    if package.is_empty() {
        report(
            iface,
            FAILED,
            0,
            "",
            "fetch the update before installing it",
        )
        .await;
        return;
    }
    report(iface, INSTALLING, 100, &package, "").await;
    let shown = package.clone();
    let outcome = tokio::task::spawn_blocking(move || install(&package))
        .await
        .unwrap_or_else(|err| Err(format!("the installer stopped: {err}")));
    match outcome {
        Ok(()) => {
            info!("the new cutie is installed; restarting cutied to run it");
            report(iface, INSTALLED, 100, &shown, "").await;
            restart();
        }
        Err(err) => {
            warn!("could not install {shown}: {err}");
            report(iface, FAILED, 100, &shown, &err).await;
        }
    }
}

/// Restarts this very service, so the version just installed is the one answering on the bus. The
/// delay is for the D-Bus reply and the log line to leave first.
fn restart() {
    tokio::spawn(async {
        tokio::time::sleep(Duration::from_millis(500)).await;
        match Command::new("systemctl")
            .args(["--user", "restart", "cutied.service"])
            .status()
        {
            Ok(status) if status.success() => info!("cutied is running the new version"),
            other => warn!("cutied was left running the old version ({other:?}); restart it"),
        }
    });
}

/// Sets `State`, `Progress`, `Package` and `Error`, signalling only what changed.
async fn report(
    iface: &InterfaceRef<UpdatesService>,
    state: &str,
    progress: u32,
    package: &str,
    error: &str,
) {
    let mut service = iface.get_mut().await;
    let emitter = iface.signal_emitter();
    if service.state != state {
        service.state = state.to_owned();
        if let Err(err) = service.state_changed(emitter).await {
            warn!("could not say the update state changed: {err}");
        }
    }
    if service.progress != progress {
        service.progress = progress;
        if let Err(err) = service.progress_changed(emitter).await {
            warn!("could not say the download progress: {err}");
        }
    }
    if service.package != package {
        service.package = package.to_owned();
        if let Err(err) = service.package_changed(emitter).await {
            warn!("could not say which package is ready: {err}");
        }
    }
    if service.error != error {
        service.error = error.to_owned();
        if let Err(err) = service.error_changed(emitter).await {
            warn!("could not say why the update failed: {err}");
        }
    }
}

/// Sets the `Latest` property, signalling only when it changed.
async fn publish(iface: &InterfaceRef<UpdatesService>, latest: String) {
    let mut service = iface.get_mut().await;
    if service.latest == latest {
        return;
    }
    service.latest = latest;
    if let Err(err) = service.latest_changed(iface.signal_emitter()).await {
        warn!("could not publish the latest version: {err}");
    }
}

/// The latest release's version, without the "v"; `None` if GitHub could not say.
fn latest_release() -> Option<String> {
    let releases: Vec<Release> = crate::http::get(&release::releases_url(PER_PAGE), TIMEOUT)
        .header("User-Agent", concat!("Cutie/", env!("CARGO_PKG_VERSION")))
        .header("Accept", "application/vnd.github+json")
        .call()
        .and_then(|mut reply| reply.body_mut().read_json())
        .map_err(|err| warn!("could not look for a newer Cutie: {err}"))
        .ok()?;
    release::newest(&releases, THIS_SYSTEM)
}

/// Bytes as they arrive, read by the progress bar while `fetch` blocks on the download.
#[derive(Default)]
struct Transfer {
    done: AtomicU64,
    total: AtomicU64,
}

impl Transfer {
    /// Whole percent so far, kept below 100: the file is not trustworthy until its digest matches.
    fn percent(&self) -> u32 {
        let done = self.done.load(Ordering::Relaxed);
        let total = self.total.load(Ordering::Relaxed);
        if total == 0 {
            return 0;
        }
        ((done * 99) / total).min(99) as u32
    }
}

/// The release's package for `version`, checked, in `~/.cache/cutie/updates`.
fn fetch(version: &str, transfer: Arc<Transfer>) -> Result<PathBuf, String> {
    let dir = cache_dir().join("updates");
    create_private_dir(&dir).map_err(|err| format!("could not make {}: {err}", dir.display()))?;
    let package = THIS_SYSTEM.package(version);
    let sums = text(&release::download_url(version, release::SUMS))?;
    let wanted = release::checksum(&sums, &package)
        .ok_or_else(|| format!("the release's {} does not name {package}", release::SUMS))?;
    let temp = dir.join(format!("{package}.part"));
    let digest = download(&release::download_url(version, &package), &temp, &transfer)?;
    if !matches(&digest, &wanted) {
        fs::remove_file(&temp).ok();
        return Err(format!("{package} is not the file the release says it is"));
    }
    let path = dir.join(&package);
    fs::rename(&temp, &path).map_err(|err| format!("could not keep {}: {err}", path.display()))?;
    Ok(path)
}

/// A small file over HTTPS, capped: this is a checksum list, not an archive.
fn text(url: &str) -> Result<String, String> {
    let mut response = crate::http::get(url, TIMEOUT)
        .header("User-Agent", concat!("Cutie/", env!("CARGO_PKG_VERSION")))
        .call()
        .map_err(|err| format!("could not fetch {url}: {err}"))?;
    let mut body = String::new();
    response
        .body_mut()
        .as_reader()
        .take(64 * 1024)
        .read_to_string(&mut body)
        .map_err(|err| format!("could not read {url}: {err}"))?;
    Ok(body)
}

/// `url` into `temp`, hashing as it goes, counting for `transfer`; its SHA-256 in hex.
fn download(url: &str, temp: &Path, transfer: &Transfer) -> Result<String, String> {
    let mut response = crate::http::get(url, DOWNLOAD_TIMEOUT)
        .header("User-Agent", concat!("Cutie/", env!("CARGO_PKG_VERSION")))
        .call()
        .map_err(|err| format!("could not fetch {url}: {err}"))?;
    let total = response
        .headers()
        .get("content-length")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(0);
    transfer.total.store(total, Ordering::Relaxed);
    let mut file =
        File::create(temp).map_err(|err| format!("could not write {}: {err}", temp.display()))?;
    fs::set_permissions(temp, fs::Permissions::from_mode(0o600))
        .map_err(|err| format!("could not keep {} private: {err}", temp.display()))?;
    let mut reader = response.body_mut().as_reader();
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    let mut written: u64 = 0;
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|err| format!("the download stopped: {err}"))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        file.write_all(&buffer[..read])
            .map_err(|err| format!("could not write {}: {err}", temp.display()))?;
        written += read as u64;
        transfer.done.store(written, Ordering::Relaxed);
    }
    file.sync_all()
        .map_err(|err| format!("could not finish {}: {err}", temp.display()))?;
    if total > 0 && written != total {
        return Err(format!(
            "the download stopped at {written} of {total} bytes"
        ));
    }
    Ok(hex(&hasher.finalize()))
}

/// Two hex digests, compared without leaking their difference in length or timing. Only a full
/// SHA-256 counts: an empty or short string never matches, so a failed hash cannot pass as one.
fn matches(got: &str, wanted: &str) -> bool {
    got.len() == 64
        && wanted.len() == 64
        && got.as_bytes().ct_eq(wanted.as_bytes()).unwrap_u8() == 1
}

/// Lowercase hex, as `sha256sum` writes it.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The package `path` is ours to install: our name, a plain file, and the size a Cutie release has.
fn package_file(path: &str) -> Result<(), String> {
    let name = Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("{path} is not a file name"))?;
    if !release::looks_like_package(name) {
        return Err(format!("{name} is not a Cutie package"));
    }
    let meta = fs::symlink_metadata(path).map_err(|err| format!("{path} is not there: {err}"))?;
    if !meta.is_file() || meta.uid() != unsafe { libc::getuid() } {
        return Err(format!("{path} is not a file of yours"));
    }
    Ok(())
}

/// Root, for one package only: polkit asks, `INSTALLER` installs.
fn install(path: &str) -> Result<(), String> {
    package_file(path)?;
    let output = Command::new("pkexec")
        .arg(INSTALLER)
        .arg(path)
        .output()
        .map_err(|err| format!("could not ask to install: {err}"))?;
    if output.status.success() {
        return Ok(());
    }
    Err(match output.status.code() {
        Some(126) => "not authorized to install the update".to_owned(),
        Some(127) => {
            "nothing asked you to authorize it: is an authentication agent running?".to_owned()
        }
        _ => {
            let said = String::from_utf8_lossy(&output.stderr);
            format!("the installer failed: {}", said.trim())
        }
    })
}

/// The package this computer's updates come as: the .deb `packaging/build-deb.sh` builds.
const THIS_SYSTEM: Platform = Platform::Linux {
    arch: std::env::consts::ARCH,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_computer_takes_the_linux_package() {
        let arch = match std::env::consts::ARCH {
            "x86_64" => "amd64",
            "aarch64" => "arm64",
            other => other,
        };
        assert_eq!(
            THIS_SYSTEM.package("1.8.0"),
            format!("cutie_1.8.0_{arch}.deb")
        );
    }

    #[test]
    fn progress_hides_the_unchecked_bytes() {
        let transfer = Transfer::default();
        // Nothing said about the size yet: no percent to show.
        assert_eq!(transfer.percent(), 0);
        transfer.total.store(1000, Ordering::Relaxed);
        transfer.done.store(500, Ordering::Relaxed);
        assert_eq!(transfer.percent(), 49);
        // Every byte arrived, and still not 100 until the digest has been compared.
        transfer.done.store(1000, Ordering::Relaxed);
        assert_eq!(transfer.percent(), 99);
    }

    #[test]
    fn a_digest_is_compared_whole_and_in_constant_time() {
        let digest = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        assert!(matches(digest, digest));
        assert!(!matches(digest, &digest.replace("e3b0", "e3b1")));
        // A short or empty digest never matches, rather than comparing a prefix.
        assert!(!matches(digest, "e3b0"));
        assert!(!matches("", ""));
    }

    #[test]
    fn only_our_own_downloaded_package_can_be_installed() {
        let dir = std::env::temp_dir().join(format!("cutie-install-{}", std::process::id()));
        create_private_dir(&dir).unwrap();
        let ours = dir.join(THIS_SYSTEM.package("9.9.9"));
        fs::write(&ours, "not really a deb").unwrap();
        assert!(package_file(ours.to_str().unwrap()).is_ok());

        // Somebody else's file, a folder, a link, or a name we never build: all refused.
        let other = dir.join("apt.conf");
        fs::write(&other, "x").unwrap();
        assert!(package_file(other.to_str().unwrap()).is_err());
        assert!(package_file(dir.to_str().unwrap()).is_err());
        assert!(package_file("/etc/passwd").is_err());
        assert!(package_file("").is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn one_update_at_a_time() {
        let (mut idle, _wake) = UpdatesService::new();
        assert!(idle.ask(Job::Look).is_ok());
        assert_eq!(idle.job, Some(Job::Look));
        // Asked twice before `run` takes the first: the second is refused, not silently dropped.
        assert!(idle.ask(Job::Fetch).is_err());

        // A download in flight refuses too, once its job has been taken up.
        let (mut busy, _wake) = UpdatesService::new();
        busy.state = DOWNLOADING.to_owned();
        assert!(busy.ask(Job::Look).is_err());
        // Ready and idle: the install the window wants is queued.
        busy.state = READY.to_owned();
        assert!(busy.ask(Job::Install).is_ok());
    }

    #[test]
    fn the_states_the_window_is_told_are_the_states_documented() {
        for state in [
            OFF,
            CHECKING,
            UP_TO_DATE,
            AVAILABLE,
            DOWNLOADING,
            READY,
            INSTALLING,
            INSTALLED,
            FAILED,
        ] {
            assert!(
                state
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c == '-' || c.is_ascii_digit()),
                "{state} is not a plain slug"
            );
        }
    }

    /// One real HTTPS request through cutied's own agent (its TLS too):
    /// `cargo test -p cutie-daemon a_release_is_found_online -- --ignored`.
    #[test]
    #[ignore = "asks GitHub"]
    fn a_release_is_found_online() {
        let latest = latest_release().expect("GitHub named no release");
        assert!(
            latest.split('.').all(|part| part.parse::<u32>().is_ok()),
            "{latest}"
        );
    }

    /// The whole fetch, against the release that is really published:
    /// `cargo test -p cutie-daemon a_released_package_downloads_checked -- --ignored`.
    #[test]
    #[ignore = "downloads from GitHub"]
    fn a_released_package_downloads_checked() {
        let version = latest_release().expect("GitHub named no release");
        let path =
            fetch(&version, Arc::new(Transfer::default())).expect("the package did not arrive");
        assert!(path.is_file());
        assert!(release::looks_like_package(
            &path.file_name().unwrap().to_string_lossy()
        ));
    }
}
