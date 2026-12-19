use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

/// Target GitHub repository (`"owner/repo"`) for automatic release checks.
/// Replace `"OWNER"` with your GitHub username or organization before publishing.
pub const GITHUB_REPO: &str = "Clarnc/Awakened-Warframe-Trade";

const UPDATER_USER_AGENT: &str = "AwakenedWarframeTrade-Updater/0.1.0";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub configured: bool,
    pub repo: String,
    pub release_url: String,
    pub release_notes: String,
    pub asset_name: Option<String>,
    pub asset_url: Option<String>,
    pub asset_size_bytes: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Debug, Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

fn active_repo() -> String {
    std::env::var("AWT_GITHUB_REPO")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| s.contains('/'))
        .unwrap_or_else(|| GITHUB_REPO.to_string())
}

fn is_repo_configured(repo: &str) -> bool {
    !repo.starts_with("OWNER/") && !repo.contains("YOUR_USERNAME") && repo.contains('/')
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let clean = raw 
        .trim()
        .trim_start_matches('v')
        .trim_start_matches('V')
        .split('-')
        .next()?;
    let mut parts = clean.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

fn pick_installer_asset(assets: &[GitHubAsset]) -> Option<&GitHubAsset> {
    let lower_assets: Vec<(&GitHubAsset, String)> =
        assets.iter().map(|a| (a, a.name.to_lowercase())).collect();

    lower_assets
        .iter()
        .find(|(_, n)| n.ends_with("-setup.exe") || n.ends_with("_x64-setup.exe"))
        .or_else(|| lower_assets.iter().find(|(_, n)| n.ends_with(".exe")))
        .or_else(|| lower_assets.iter().find(|(_, n)| n.ends_with(".msi")))
        .map(|(a, _)| *a)
}

#[tauri::command]
pub async fn check_for_updates() -> Result<UpdateCheckResult, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let repo = active_repo();

    if !is_repo_configured(&repo) {
        return Ok(UpdateCheckResult {
            current_version: current.clone(),
            latest_version: current,
            update_available: false,
            configured: false,
            repo,
            release_url: String::new(),
            release_notes: String::new(),
            asset_name: None,
            asset_url: None,
            asset_size_bytes: None,
        });
    }

    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|e| format!("Failed to initialize HTTP client: {e}"))?;

    let resp = client
        .get(&url)
        .header(reqwest::header::USER_AGENT, UPDATER_USER_AGENT)
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Update check failed: {e}"))?;

    let status = resp.status();
    if status.as_u16() == 404 {
        return Ok(UpdateCheckResult {
            current_version: current.clone(),
            latest_version: current,
            update_available: false,
            configured: true,
            repo: repo.clone(),
            release_url: format!("https://github.com/{repo}/releases"),
            release_notes: "No releases published yet.".to_string(),
            asset_name: None,
            asset_url: None,
            asset_size_bytes: None,
        });
    }
    if !status.is_success() {
        return Err(format!("GitHub API returned HTTP {}", status.as_u16()));
    }

    let release: GitHubRelease = resp
        .json()
        .await
        .map_err(|e| format!("Failed to parse GitHub release metadata: {e}"))?;

    let latest_clean = release
        .tag_name
        .trim()
        .trim_start_matches('v')
        .trim_start_matches('V')
        .to_string();
    let available = is_newer_version(&current, &latest_clean);
    let asset = pick_installer_asset(&release.assets);

    Ok(UpdateCheckResult {
        current_version: current,
        latest_version: latest_clean,
        update_available: available,
        configured: true,
        repo,
        release_url: release.html_url,
        release_notes: release.body.unwrap_or_default().trim().to_string(),
        asset_name: asset.map(|a| a.name.clone()),
        asset_url: asset.map(|a| a.browser_download_url.clone()),
        asset_size_bytes: asset.map(|a| a.size),
    })
}

fn is_allowed_github_url(url: &str) -> bool {
    url.starts_with("https://github.com/")
        || url.starts_with("https://objects.githubusercontent.com/")
        || url.starts_with("https://release-assets.githubusercontent.com/")
}

#[tauri::command]
pub async fn download_and_install_update(
    asset_url: String,
    asset_name: String,
    app: AppHandle,
) -> Result<(), String> {
    if !is_allowed_github_url(&asset_url) {
        return Err("Refused to download update from non-GitHub URL".to_string());
    }

    let safe_name: String = asset_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    if safe_name.is_empty() || (!safe_name.ends_with(".exe") && !safe_name.ends_with(".msi")) {
        return Err("Unsupported installer filename".to_string());
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(180))
        .build()
        .map_err(|e| format!("Failed to initialize download client: {e}"))?;

    let resp = client
        .get(&asset_url)
        .header(reqwest::header::USER_AGENT, UPDATER_USER_AGENT)
        .send()
        .await
        .map_err(|e| format!("Failed to download installer: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Download failed with HTTP {}", resp.status().as_u16()));
    }

    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Failed to read installer bytes: {e}"))?;

    let dir: PathBuf = std::env::temp_dir().join("awt-updates");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Failed to create temp dir: {e}"))?;
    let installer_path = dir.join(&safe_name);
    std::fs::write(&installer_path, &bytes)
        .map_err(|e| format!("Failed to write installer to disk: {e}"))?;

    #[cfg(target_os = "windows")]
    {
        if safe_name.ends_with(".msi") {
            std::process::Command::new("msiexec")
                .args(["/i", &installer_path.to_string_lossy()])
                .spawn()
                .map_err(|e| format!("Failed to launch MSI installer: {e}"))?;
        } else {
            std::process::Command::new(&installer_path)
                .spawn()
                .map_err(|e| format!("Failed to launch installer: {e}"))?;
        }
    }

    app.exit(0);
    Ok(())
}

#[tauri::command]
pub fn open_release_url(url: String) -> Result<(), String> {
    if !url.starts_with("https://github.com/") {
        return Err("Only GitHub release URLs can be opened".to_string());
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("cmd")
            .args(["/C", "start", "", &url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed to open release page: {e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&url)
            .spawn()
            .map_err(|e| format!("Failed to open release page: {e}"))?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(&url)
            .spawn()
            .map_err(|e| format!("Failed to open release page: {e}"))?;
    }
    Ok(())
}
