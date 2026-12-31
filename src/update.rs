use std::cmp::Ordering;
use std::env;
use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use sha2::{Digest, Sha256};

const REPO: &str = "KyleDerZweite/discord-mcp-rs";
const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Deserialize)]
struct Release {
    tag_name: String,
    prerelease: bool,
    published_at: Option<String>,
    assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Deserialize)]
struct ReleaseAsset {
    name: String,
    browser_download_url: String,
}

fn target_asset_name() -> Result<&'static str> {
    match (env::consts::OS, env::consts::ARCH) {
        ("linux", "x86_64") => Ok("discord-mcp-rs-x86_64-unknown-linux-gnu.tar.gz"),
        ("linux", "aarch64") => Ok("discord-mcp-rs-aarch64-unknown-linux-gnu.tar.gz"),
        ("macos", "x86_64") => Ok("discord-mcp-rs-x86_64-apple-darwin.tar.gz"),
        ("macos", "aarch64") => Ok("discord-mcp-rs-aarch64-apple-darwin.tar.gz"),
        ("windows", "x86_64") => Ok("discord-mcp-rs-x86_64-pc-windows-msvc.zip"),
        (os, arch) => bail!("unsupported platform for self-update: {os}/{arch}"),
    }
}

/// Choose the release this build should update to.
///
/// Stable releases are always eligible. Prereleases are eligible when the
/// running version is itself a prerelease, or when the repository has not
/// published any stable release yet (early alpha-only projects). Among eligible
/// releases, the most recently published one wins.
fn select_release<'a>(releases: &'a [Release], current_version: &str) -> Option<&'a Release> {
    let current_is_prerelease = version_is_prerelease(current_version);
    let has_stable = releases.iter().any(|r| !r.prerelease);

    let mut eligible: Vec<&Release> = releases
        .iter()
        .filter(|r| !r.prerelease || current_is_prerelease || !has_stable)
        .collect();

    eligible.sort_by(|a, b| {
        b.published_at
            .cmp(&a.published_at)
            .then_with(|| b.tag_name.cmp(&a.tag_name))
    });

    eligible.into_iter().next()
}

fn version_is_prerelease(version: &str) -> bool {
    let without_build = version
        .trim()
        .trim_start_matches('v')
        .split('+')
        .next()
        .unwrap_or("");
    without_build.contains('-')
}

/// True when `candidate` has higher SemVer precedence than `current`.
fn version_is_newer(candidate: &str, current: &str) -> bool {
    compare_versions(candidate, current) == Ordering::Greater
}

fn compare_versions(a: &str, b: &str) -> Ordering {
    let va = parse_version(a);
    let vb = parse_version(b);
    match va.core.cmp(&vb.core) {
        Ordering::Equal => compare_prerelease(va.prerelease.as_deref(), vb.prerelease.as_deref()),
        other => other,
    }
}

#[derive(Debug)]
struct ParsedVersion {
    core: (u64, u64, u64),
    prerelease: Option<Vec<PrereleaseIdentifier>>,
}

#[derive(Debug)]
enum PrereleaseIdentifier {
    Numeric(u64),
    Text(String),
}

fn parse_version(input: &str) -> ParsedVersion {
    let without_build = input
        .trim()
        .trim_start_matches('v')
        .split('+')
        .next()
        .unwrap_or("");
    let (core_text, prerelease_text) = match without_build.split_once('-') {
        Some((core, prerelease)) => (core, Some(prerelease)),
        None => (without_build, None),
    };

    let mut core_parts = core_text
        .split('.')
        .map(|part| part.parse::<u64>().unwrap_or(0));
    let core = (
        core_parts.next().unwrap_or(0),
        core_parts.next().unwrap_or(0),
        core_parts.next().unwrap_or(0),
    );

    let prerelease = prerelease_text.map(|text| {
        text.split('.')
            .map(|identifier| match identifier.parse::<u64>() {
                Ok(number) => PrereleaseIdentifier::Numeric(number),
                Err(_) => PrereleaseIdentifier::Text(identifier.to_owned()),
            })
            .collect()
    });

    ParsedVersion { core, prerelease }
}

fn compare_prerelease(
    a: Option<&[PrereleaseIdentifier]>,
    b: Option<&[PrereleaseIdentifier]>,
) -> Ordering {
    match (a, b) {
        (None, None) => Ordering::Equal,
        // A stable release outranks a prerelease for the same core version.
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(a_ids), Some(b_ids)) => {
            for (left, right) in a_ids.iter().zip(b_ids) {
                match (left, right) {
                    (PrereleaseIdentifier::Numeric(x), PrereleaseIdentifier::Numeric(y)) => {
                        match x.cmp(y) {
                            Ordering::Equal => continue,
                            other => return other,
                        }
                    }
                    // Numeric identifiers have lower precedence than text ones.
                    (PrereleaseIdentifier::Numeric(_), PrereleaseIdentifier::Text(_)) => {
                        return Ordering::Less;
                    }
                    (PrereleaseIdentifier::Text(_), PrereleaseIdentifier::Numeric(_)) => {
                        return Ordering::Greater;
                    }
                    (PrereleaseIdentifier::Text(x), PrereleaseIdentifier::Text(y)) => {
                        match x.cmp(y) {
                            Ordering::Equal => continue,
                            other => return other,
                        }
                    }
                }
            }
            a_ids.len().cmp(&b_ids.len())
        }
    }
}

pub async fn run_update(check_only: bool) -> Result<()> {
    let client = reqwest::Client::builder()
        .user_agent(format!("discord-mcp-rs/{CURRENT_VERSION}"))
        .build()
        .context("failed to build HTTP client")?;

    // `/releases/latest` excludes prereleases and 404s while a project only has
    // alpha builds, so list releases and apply channel selection ourselves.
    let url = format!("https://api.github.com/repos/{REPO}/releases?per_page=100");
    let releases: Vec<Release> = client
        .get(&url)
        .send()
        .await
        .context("failed to query GitHub Releases")?
        .error_for_status()
        .context("GitHub Releases API returned an error")?
        .json()
        .await
        .context("failed to parse GitHub Release JSON")?;

    let release = select_release(&releases, CURRENT_VERSION)
        .context("no published GitHub Release was found for this repository")?;

    let latest = release.tag_name.trim_start_matches('v');
    if !version_is_newer(latest, CURRENT_VERSION) {
        eprintln!(
            "discord-mcp-rs v{CURRENT_VERSION} is already up to date (newest applicable release: v{latest})."
        );
        return Ok(());
    }

    eprintln!("Update available: v{CURRENT_VERSION} -> v{latest}");
    if check_only {
        return Ok(());
    }

    let asset_name = target_asset_name()?;
    let asset = release
        .assets
        .iter()
        .find(|a| a.name == asset_name)
        .with_context(|| format!("release v{latest} does not contain asset '{asset_name}'"))?;

    let archive_bytes = client
        .get(&asset.browser_download_url)
        .send()
        .await
        .context("failed to download release archive")?
        .error_for_status()
        .context("archive download failed")?
        .bytes()
        .await
        .context("failed to read archive bytes")?;

    // Verify SHA-256 against checksums.txt if published with the release.
    if let Some(checksum_asset) = release.assets.iter().find(|a| a.name == "checksums.txt") {
        let checksums = client
            .get(&checksum_asset.browser_download_url)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;

        let expected = checksums
            .lines()
            .find_map(|line| {
                let mut parts = line.split_whitespace();
                let hash = parts.next()?;
                let name = parts.next()?.trim_start_matches('*');
                (name == asset_name).then_some(hash)
            })
            .with_context(|| format!("checksums.txt missing entry for {asset_name}"))?;

        let digest = Sha256::digest(&archive_bytes);
        let actual: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        if !actual.eq_ignore_ascii_case(expected) {
            bail!("checksum mismatch for {asset_name}: expected {expected}, got {actual}");
        }
        eprintln!("Verified SHA-256 checksum for {asset_name}.");
    }

    let current_exe = env::current_exe().context("failed to locate current executable")?;
    let parent = current_exe
        .parent()
        .context("current executable has no parent directory")?;

    let tmp_dir = parent.join(format!(".discord-mcp-rs-update-{latest}"));
    if tmp_dir.exists() {
        fs::remove_dir_all(&tmp_dir)?;
    }
    fs::create_dir_all(&tmp_dir)?;

    let archive_path = tmp_dir.join(asset_name);
    fs::write(&archive_path, &archive_bytes)?;

    let extracted_bin = extract_binary(&archive_path, &tmp_dir, asset_name)?;
    let backup_path = current_exe.with_extension("old");
    if backup_path.exists() {
        let _ = fs::remove_file(&backup_path);
    }

    fs::rename(&current_exe, &backup_path).context("failed to back up current binary")?;
    if let Err(err) = fs::rename(&extracted_bin, &current_exe) {
        let _ = fs::rename(&backup_path, &current_exe);
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err(err).context("failed to install updated binary");
    }

    let _ = fs::remove_file(&backup_path);
    let _ = fs::remove_dir_all(&tmp_dir);
    eprintln!("Updated discord-mcp-rs to v{latest}.");
    Ok(())
}

fn extract_binary(archive_path: &PathBuf, tmp_dir: &PathBuf, asset_name: &str) -> Result<PathBuf> {
    let bin_name = if cfg!(windows) {
        "discord-mcp-rs.exe"
    } else {
        "discord-mcp-rs"
    };

    let status = if asset_name.ends_with(".tar.gz") {
        std::process::Command::new("tar")
            .arg("-xzf")
            .arg(archive_path)
            .arg("-C")
            .arg(tmp_dir)
            .status()
            .context("failed to invoke `tar` to extract update archive")?
    } else {
        std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                &format!(
                    "Expand-Archive -Path '{}' -DestinationPath '{}' -Force",
                    archive_path.display(),
                    tmp_dir.display()
                ),
            ])
            .status()
            .context("failed to invoke PowerShell Expand-Archive")?
    };

    if !status.success() {
        bail!("failed to extract {asset_name}");
    }

    let bin_path = tmp_dir.join(bin_name);
    if !bin_path.exists() {
        bail!("extracted archive did not contain {bin_name}");
    }
    Ok(bin_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag_name: &str, prerelease: bool, published_at: &str) -> Release {
        Release {
            tag_name: tag_name.to_owned(),
            prerelease,
            published_at: Some(published_at.to_owned()),
            assets: Vec::new(),
        }
    }

    #[test]
    fn stable_build_ignores_prereleases_when_a_stable_exists() {
        let releases = vec![
            release("v0.1.0", false, "2026-01-01T00:00:00Z"),
            release("v0.2.0", false, "2026-02-01T00:00:00Z"),
            release("v0.3.0-alpha.1", true, "2026-03-01T00:00:00Z"),
        ];
        let chosen = select_release(&releases, "0.1.0").expect("a stable release");
        assert_eq!(chosen.tag_name, "v0.2.0");
    }

    #[test]
    fn falls_back_to_prerelease_when_no_stable_release_exists() {
        let releases = vec![release("v0.1.0-alpha.1", true, "2026-12-13T02:49:12Z")];
        let chosen = select_release(&releases, "0.1.0").expect("prerelease fallback");
        assert_eq!(chosen.tag_name, "v0.1.0-alpha.1");
    }

    #[test]
    fn prerelease_build_sees_newer_prereleases() {
        let releases = vec![
            release("v0.1.0-alpha.1", true, "2026-12-01T00:00:00Z"),
            release("v0.1.0-alpha.2", true, "2026-12-20T00:00:00Z"),
        ];
        let chosen = select_release(&releases, "0.1.0-alpha.1").expect("newer alpha");
        assert_eq!(chosen.tag_name, "v0.1.0-alpha.2");
    }

    #[test]
    fn picks_newest_by_publish_date_independent_of_list_order() {
        let releases = vec![
            release("v1.0.0", false, "2026-01-01T00:00:00Z"),
            release("v1.2.0", false, "2026-03-01T00:00:00Z"),
            release("v1.1.0", false, "2026-02-01T00:00:00Z"),
        ];
        let chosen = select_release(&releases, "0.9.0").expect("newest stable");
        assert_eq!(chosen.tag_name, "v1.2.0");
    }

    #[test]
    fn version_ordering_follows_semver_precedence() {
        assert!(version_is_newer("0.2.0", "0.1.9"));
        assert!(version_is_newer("1.0.0", "1.0.0-rc.1"));
        assert!(version_is_newer("0.1.0-alpha.2", "0.1.0-alpha.1"));
        assert!(version_is_newer("0.1.0-alpha.10", "0.1.0-alpha.2"));
        assert!(version_is_newer("v1.2.3+build.5", "1.2.2"));

        assert!(!version_is_newer("0.1.0-alpha.1", "0.1.0"));
        assert!(!version_is_newer("0.1.0", "0.1.0"));
        assert!(!version_is_newer("v0.1.0-alpha.1", "0.1.0"));
        assert!(!version_is_newer("1.2.3+build.5", "1.2.3"));
    }
}
