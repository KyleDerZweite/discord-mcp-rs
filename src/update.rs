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

pub async fn run_update(check_only: bool) -> Result<()> {
    let client = reqwest::Client::builder()
        .user_agent(format!("discord-mcp-rs/{CURRENT_VERSION}"))
        .build()
        .context("failed to build HTTP client")?;

    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let release: Release = client
        .get(&url)
        .send()
        .await
        .context("failed to query GitHub Releases")?
        .error_for_status()
        .context("GitHub Releases API returned an error")?
        .json()
        .await
        .context("failed to parse GitHub Release JSON")?;

    let latest = release.tag_name.trim_start_matches('v');
    if latest == CURRENT_VERSION {
        eprintln!("discord-mcp-rs v{CURRENT_VERSION} is already up to date.");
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
