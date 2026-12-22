// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 zickrian

use serde::Deserialize;

/// The GitHub repository whose Releases carry Cutie's packages, as `<owner>/<repo>`. A fork looks
/// for its own updates by changing this one line; nothing else reads the upstream repository.
pub const GITHUB_REPO: &str = "mockifylab/cutie";

/// Where GitHub's API lists this repository's releases, newest first.
pub fn releases_url(per_page: u8) -> String {
    format!("https://api.github.com/repos/{GITHUB_REPO}/releases?per_page={per_page}")
}

/// Where version `version`'s `package` file is downloaded from.
pub fn download_url(version: &str, package: &str) -> String {
    format!("https://github.com/{GITHUB_REPO}/releases/download/v{version}/{package}")
}

/// The file a release carries with the SHA-256 of every package in it, as the release workflow
/// writes it (`(cd dist && sha256sum …)`). An updater that installs as root trusts nothing else.
pub const SUMS: &str = "SHA256SUMS";

/// Whether `version` ("1.10.0") is a plain three-part number, as this project's tags are
/// ("windows-v1.8.0" and "v1.8" are not).
fn numbered(version: &str) -> bool {
    version.split('.').count() == 3
        && version
            .split('.')
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
}

/// Whether `name` is a package this project would have built: `cutie_1.0.0_amd64.deb`. The
/// installer run as root checks its argument against this, so a stray path is never fed to dpkg.
pub fn looks_like_package(name: &str) -> bool {
    let Some(stem) = name
        .strip_prefix("cutie_")
        .and_then(|rest| rest.strip_suffix(".deb"))
    else {
        return false;
    };
    let Some((version, arch)) = stem.rsplit_once('_') else {
        return false;
    };
    numbered(version)
        && !arch.is_empty()
        && arch
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
}

/// The 64 hex digits `name`'s line holds in a `SHA256SUMS` file, as `sha256sum` writes them
/// (`<digest>  <file>`, the file prefixed with `*` for binary mode); `None` when the list does not
/// name it or its digest is malformed.
pub fn checksum(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (digest, file) = line.split_once(char::is_whitespace)?;
        let file = file.trim_start_matches([' ', '*']);
        (file == name && digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .then(|| digest.to_ascii_lowercase())
    })
}

/// A system Cutie runs on, as its packages are named.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// Linux on `arch` ("x86_64", "aarch64"), as the .deb that Cutefish OS installs.
    Linux { arch: &'static str },
    /// Windows 11 on x64.
    Windows,
}

/// The kernel's architecture name as Debian spells it, which is how `packaging/build-deb.sh`
/// (`dpkg --print-architecture`) names the file it builds.
fn debian_arch(arch: &str) -> &str {
    match arch {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        other => other,
    }
}

impl Platform {
    /// The name of version `version`'s package for this system, as the release workflow names it.
    pub fn package(self, version: &str) -> String {
        match self {
            Self::Linux { arch } => format!("cutie_{version}_{}.deb", debian_arch(arch)),
            Self::Windows => format!("cutie-{version}-windows-x64-setup.exe"),
        }
    }
}

/// A release, as GitHub's API lists it (only what is needed).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Release {
    pub tag_name: String,
    pub draft: bool,
    pub prerelease: bool,
    pub assets: Vec<Asset>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Asset {
    pub name: String,
}

/// The version of the newest release in `releases` (GitHub's list, newest first) that is out (no draft, no
/// pre-release), tagged `v<major>.<minor>.<patch>`, and has `platform`'s package.
pub fn newest(releases: &[Release], platform: Platform) -> Option<String> {
    releases.iter().find_map(|release| {
        if release.draft || release.prerelease {
            return None;
        }
        let version = release.tag_name.strip_prefix('v')?;
        let package = platform.package(version);
        (numbered(version) && release.assets.iter().any(|asset| asset.name == package))
            .then(|| version.to_owned())
    })
}

/// Whether version `a` ("1.10.0") is newer than `b` ("1.9.3"), as semantic versions order them: number by number, and a
/// test version below its own release ("1.9.0-beta.1" before "1.9.0").
pub fn is_newer(a: &str, b: &str) -> bool {
    !a.is_empty() && order(a, b) == std::cmp::Ordering::Greater
}

/// `a` and `b` in semantic versions' order (a build's "+…" not counted).
fn order(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let split = |v: &str| -> (Vec<u64>, Option<String>) {
        let v = v.split('+').next().unwrap_or("");
        let (core, test) = match v.split_once('-') {
            Some((core, test)) => (core, Some(test.to_owned())),
            None => (v, None),
        };
        (
            core.split('.').map(|p| p.parse().unwrap_or(0)).collect(),
            test,
        )
    };
    let ((a_core, a_test), (b_core, b_test)) = (split(a), split(b));
    a_core.cmp(&b_core).then_with(|| match (a_test, b_test) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        // Part by part: numbers as numbers and below words; more parts after the same ones are later.
        (Some(a), Some(b)) => {
            let (a, b): (Vec<&str>, Vec<&str>) = (a.split('.').collect(), b.split('.').collect());
            for (x, y) in a.iter().zip(&b) {
                let by = match (x.parse::<u64>(), y.parse::<u64>()) {
                    (Ok(x), Ok(y)) => x.cmp(&y),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => x.cmp(y),
                };
                if by != Ordering::Equal {
                    return by;
                }
            }
            a.len().cmp(&b.len())
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINUX: Platform = Platform::Linux { arch: "x86_64" };

    fn release(tag: &str, assets: &[&str], prerelease: bool) -> Release {
        Release {
            tag_name: tag.into(),
            draft: false,
            prerelease,
            assets: assets
                .iter()
                .map(|name| Asset {
                    name: (*name).into(),
                })
                .collect(),
        }
    }

    #[test]
    fn each_system_takes_the_newest_release_with_its_own_package() {
        let releases = [
            release("v1.8.2", &["cutie-1.8.2-windows-x64-setup.exe"], false),
            release(
                "v1.9.0",
                &["cutie_1.9.0_amd64.deb", "cutie-1.9.0-windows-x64-setup.exe"],
                true,
            ),
            release("v1.8.1", &["cutie_1.8.1_amd64.deb"], false),
            release(
                "v1.8.0",
                &["cutie_1.8.0_amd64.deb", "cutie-1.8.0-windows-x64-setup.exe"],
                false,
            ),
        ];
        assert_eq!(newest(&releases, LINUX).as_deref(), Some("1.8.1"));
        assert_eq!(
            newest(&releases, Platform::Windows).as_deref(),
            Some("1.8.2")
        );
        assert_eq!(newest(&releases, Platform::Linux { arch: "aarch64" }), None);
    }

    #[test]
    fn odd_tags_and_unfinished_releases_are_passed_over() {
        let releases = [
            release("v1.8.1", &[], false),
            release(
                "windows-v1.8.0",
                &["cutie-1.8.0-windows-x64-setup.exe"],
                false,
            ),
            release("v1.8", &["cutie_1.8_amd64.deb"], false),
            release("v1.7.3", &["cutie_1.7.3_amd64.deb"], false),
        ];
        assert_eq!(newest(&releases, LINUX).as_deref(), Some("1.7.3"));
        assert_eq!(newest(&releases, Platform::Windows), None);
        assert_eq!(newest(&[], LINUX), None);
    }

    #[test]
    fn versions_compare_by_number() {
        assert!(is_newer("0.10.0", "0.9.3"));
        assert!(is_newer("1.0.0", "0.99.0"));
        assert!(!is_newer("0.7.0", "0.7.0"));
        assert!(!is_newer("0.6.9", "0.7.0"));
        assert!(!is_newer("", "0.7.0"));
        // A test version comes before its release, and after the one before.
        assert!(is_newer("1.9.0", "1.9.0-beta.1"));
        assert!(!is_newer("1.9.0-beta.1", "1.9.0"));
        assert!(is_newer("1.9.0-beta.1", "1.8.3"));
        assert!(is_newer("1.9.0-beta.2", "1.9.0-beta.1"));
        assert!(is_newer("1.9.0-beta.10", "1.9.0-beta.9"));
        assert!(is_newer("1.9.0-rc.1", "1.9.0-beta.3"));
        assert!(is_newer("1.9.0-beta.1.1", "1.9.0-beta.1"));
        assert!(!is_newer("1.9.0+build.5", "1.9.0"));
    }

    #[test]
    fn package_names_are_the_release_workflow_s() {
        assert_eq!(LINUX.package("1.8.0"), "cutie_1.8.0_amd64.deb");
        assert_eq!(
            Platform::Windows.package("1.8.0"),
            "cutie-1.8.0-windows-x64-setup.exe"
        );
        // The .deb is named with Debian's architecture, not the kernel's.
        let arm = Platform::Linux { arch: "aarch64" };
        assert_eq!(arm.package("1.8.0"), "cutie_1.8.0_arm64.deb");
    }

    #[test]
    fn only_this_projects_own_packages_look_like_packages() {
        assert!(looks_like_package("cutie_1.0.0_amd64.deb"));
        assert!(looks_like_package("cutie_10.0.0_arm64.deb"));
        // Not ours at all: another project's, an unfinished version, a stray suffix, a path.
        assert!(!looks_like_package("cutie_1.0_amd64.deb"));
        assert!(!looks_like_package("cutie_1.0.0.deb"));
        assert!(!looks_like_package("cutie_1.0.0_amd64.deb.tmp"));
        assert!(!looks_like_package("cutie_1.0.0_amd64/../evil.deb"));
        assert!(!looks_like_package("/tmp/cutie_1.0.0_amd64.deb"));
        assert!(!looks_like_package("isle_1.0.0_amd64.deb"));
        assert!(!looks_like_package(""));
    }

    #[test]
    fn a_release_sums_name_each_package_it_ships() {
        let deb = "a".repeat(63) + "1";
        let source = "b".repeat(63) + "2";
        let sums = format!("{deb}  cutie_1.0.0_amd64.deb\n{source} *cutie-1.0.0-source.tar.gz\n");
        assert_eq!(
            checksum(&sums, "cutie_1.0.0_amd64.deb").as_deref(),
            Some(deb.as_str())
        );
        // Binary-mode markers and the double space sha256sum writes are both tolerated.
        assert_eq!(
            checksum(&sums, "cutie-1.0.0-source.tar.gz").as_deref(),
            Some(source.as_str())
        );
        assert_eq!(checksum(&sums, "SHA256SUMS"), None);
        // Something too short to be a digest is not read as one either.
        assert_eq!(
            checksum("3f3f  cutie_1.0.0_amd64.deb", "cutie_1.0.0_amd64.deb"),
            None
        );
        assert_eq!(checksum("", "SHA256SUMS"), None);
    }

    #[test]
    fn the_sums_file_is_the_name_the_workflow_writes() {
        // packaging/build-deb.sh and .github/workflows/build.yml both write dist/SHA256SUMS.
        assert_eq!(SUMS, "SHA256SUMS");
    }
}
