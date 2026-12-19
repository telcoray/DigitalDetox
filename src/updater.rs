//! Checks GitHub Releases for a newer version of Digital Detox and installs it on request.
//!
//! Uses Windows' built-in WinHTTP library (no extra TLS/HTTP crate) in a background thread.
//! - Installed copy (Inno Setup): downloads the setup `.exe` to `%TEMP%` and runs it silently
//!   (`/VERYSILENT /CLOSEAPPLICATIONS /NORESTART`), which closes, upgrades and relaunches the app.
//! - Portable copy (`.zip`): downloads the `.zip`, extracts `DigitalDetox.exe`, and spawns a
//!   hidden PowerShell helper that waits for this process to exit, replaces the `.exe`, and
//!   relaunches it.

use std::ffi::OsStr;
use std::io::Write;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Deserialize;
use windows::Win32::Networking::WinHttp::{
    INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect,
    WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable, WinHttpQueryHeaders,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
};
use windows::core::PCWSTR;

const RELEASES_URL: &str = "https://api.github.com/repos/telcoray/DigitalDetox/releases/latest";
const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// An available release newer than the running executable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateInfo {
    /// Tag name, e.g. "v2.12.0"
    pub version: String,
    /// Release notes formatted as clean plain text bullets (empty if none)
    pub notes: String,
    pub installer_url: Option<String>,
    pub zip_url: Option<String>,
}

/// Result of a background check or install attempt, delivered to the UI thread.
#[derive(Clone, Debug)]
pub enum Event {
    Available(UpdateInfo),
    Failed(String),
    ReadyToQuit,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    body: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

/// Checks GitHub Releases in a background thread; calls `on_event` only if a newer version exists.
pub fn check_in_background(on_event: impl Fn(Event) + Send + 'static) {
    std::thread::spawn(move || match check_latest() {
        Ok(Some(info)) => {
            log!("[updater] new version available: {}", info.version);
            on_event(Event::Available(info));
        }
        Ok(None) => log!("[updater] up to date (v{CURRENT_VERSION})"),
        Err(e) => log!("[updater] check skipped/failed: {e}"),
    });
}

/// Downloads and launches the update in a background thread.
pub fn install_in_background(info: UpdateInfo, on_event: impl Fn(Event) + Send + 'static) {
    std::thread::spawn(move || match download_and_launch(&info) {
        Ok(()) => on_event(Event::ReadyToQuit),
        Err(e) => {
            log!("[updater] update failed: {e}");
            on_event(Event::Failed(e));
        }
    });
}

fn check_latest() -> Result<Option<UpdateInfo>, String> {
    let body = http_get_bytes(RELEASES_URL)?;
    let release: Release = serde_json::from_slice(&body).map_err(|e| format!("bad release JSON: {e}"))?;
    if !is_newer(&release.tag_name, CURRENT_VERSION) {
        return Ok(None);
    }
    let installer_url = release
        .assets
        .iter()
        .find(|a| a.name.ends_with(".exe") && is_trusted_download_url(&a.browser_download_url))
        .map(|a| a.browser_download_url.clone());
    let zip_url = release
        .assets
        .iter()
        .find(|a| a.name.ends_with(".zip") && is_trusted_download_url(&a.browser_download_url))
        .map(|a| a.browser_download_url.clone());
    if installer_url.is_none() && zip_url.is_none() {
        return Ok(None);
    }
    let notes = format_notes(&release.body);
    Ok(Some(UpdateInfo { version: release.tag_name, notes, installer_url, zip_url }))
}

/// True when `saved_tag` (e.g. "v2.14.0") matches the running `current` version (e.g. "2.14.0").
pub fn version_matches(saved_tag: &str, current: &str) -> bool {
    matches!((parse_version(saved_tag), parse_version(current)), (Some(a), Some(b)) if a == b)
}

/// Turns GitHub Release Markdown into clean plain-text bullets for the post-update changelog card.
pub fn format_notes(raw: &str) -> String {
    let mut lines = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let body = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
            .map(|rest| format!("• {rest}"))
            .unwrap_or_else(|| trimmed.to_string());
        let cleaned = body.replace("**", "").replace('`', "");
        lines.push(cleaned);
    }
    lines.join("\n")
}

fn download_and_launch(info: &UpdateInfo) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
    let installed = is_inno_install(&exe);
    let safe_ver: String = info.version.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '.').collect();

    if installed
        && let Some(url) = &info.installer_url
    {
        let dest = std::env::temp_dir().join(format!("DigitalDetox-update-{safe_ver}.exe"));
        log!("[updater] downloading installer to {}", dest.display());
        http_download_to_file(url, &dest)?;
        Command::new(&dest)
            .args(["/VERYSILENT", "/CLOSEAPPLICATIONS", "/NORESTART"])
            .spawn()
            .map_err(|e| format!("couldn't launch installer: {e}"))?;
        return Ok(());
    }

    if let Some(url) = &info.zip_url {
        let zip_path = std::env::temp_dir().join(format!("DigitalDetox-update-{safe_ver}.zip"));
        let extract_dir = std::env::temp_dir().join(format!("DigitalDetox-update-{safe_ver}"));
        log!("[updater] downloading portable zip to {}", zip_path.display());
        http_download_to_file(url, &zip_path)?;
        let pid = std::process::id();
        let script = format!(
            "Wait-Process -Id {pid} -ErrorAction SilentlyContinue; \
             Start-Sleep -Milliseconds 300; \
             Expand-Archive -LiteralPath '{zip}' -DestinationPath '{dir}' -Force; \
             $newExe = Join-Path '{dir}' 'DigitalDetox.exe'; \
             if (Test-Path -LiteralPath $newExe) {{ \
               Copy-Item -LiteralPath $newExe -Destination '{target}' -Force; \
               Start-Process -FilePath '{target}'; \
             }}; \
             Remove-Item -LiteralPath '{zip}' -Force -ErrorAction SilentlyContinue; \
             Remove-Item -LiteralPath '{dir}' -Recurse -Force -ErrorAction SilentlyContinue",
            zip = ps_escape(&zip_path),
            dir = ps_escape(&extract_dir),
            target = ps_escape(&exe),
        );
        Command::new("powershell.exe")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("couldn't start updater helper: {e}"))?;
        return Ok(());
    }

    if let Some(url) = &info.installer_url {
        let dest = std::env::temp_dir().join(format!("DigitalDetox-update-{safe_ver}.exe"));
        http_download_to_file(url, &dest)?;
        Command::new(&dest)
            .args(["/VERYSILENT", "/CLOSEAPPLICATIONS", "/NORESTART"])
            .spawn()
            .map_err(|e| format!("couldn't launch installer: {e}"))?;
        return Ok(());
    }

    Err("no compatible download asset found".into())
}

fn is_inno_install(exe: &Path) -> bool {
    exe.parent().is_some_and(|dir| dir.join("unins000.exe").exists())
}

fn ps_escape(path: &Path) -> String {
    path.to_string_lossy().replace('\'', "''")
}

/// True when `latest` (e.g. "v2.12.0") is strictly greater than `current` (e.g. "2.11.0").
pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

fn parse_version(text: &str) -> Option<(u32, u32, u32)> {
    let clean = text.trim().trim_start_matches(['v', 'V']);
    // Ignore pre-release tags like 2.12.0-beta.1
    if clean.contains('-') {
        return None;
    }
    let mut parts = clean.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

fn is_trusted_download_url(url: &str) -> bool {
    let Some((host, _)) = split_https_url(url) else { return false };
    host == "github.com" || host.ends_with(".githubusercontent.com")
}

fn split_https_url(url: &str) -> Option<(&str, &str)> {
    let rest = url.strip_prefix("https://")?;
    let (host, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    if host.is_empty() || host.contains('@') {
        return None;
    }
    Some((host, path))
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

struct WinHttpHandle(*mut core::ffi::c_void);
impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn http_get_bytes(url: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    http_get_into(url, |chunk| {
        out.extend_from_slice(chunk);
        Ok(())
    })?;
    Ok(out)
}

fn http_download_to_file(url: &str, dest: &PathBuf) -> Result<(), String> {
    let mut file = std::fs::File::create(dest).map_err(|e| format!("create file: {e}"))?;
    http_get_into(url, |chunk| file.write_all(chunk).map_err(|e| format!("write file: {e}")))?;
    file.flush().map_err(|e| format!("flush file: {e}"))?;
    Ok(())
}

fn http_get_into(url: &str, mut sink: impl FnMut(&[u8]) -> Result<(), String>) -> Result<(), String> {
    let (host, path) = split_https_url(url).ok_or_else(|| "invalid HTTPS URL".to_string())?;
    let agent = to_wide(&format!("DigitalDetox/{CURRENT_VERSION}"));
    let host_w = to_wide(host);
    let verb_w = to_wide("GET");
    let path_w = to_wide(path);

    unsafe {
        let session = WinHttpOpen(
            PCWSTR(agent.as_ptr()),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            return Err("WinHttpOpen failed".into());
        }
        let _session = WinHttpHandle(session);

        let connect = WinHttpConnect(session, PCWSTR(host_w.as_ptr()), INTERNET_DEFAULT_HTTPS_PORT, 0);
        if connect.is_null() {
            return Err("WinHttpConnect failed".into());
        }
        let _connect = WinHttpHandle(connect);

        let request = WinHttpOpenRequest(
            connect,
            PCWSTR(verb_w.as_ptr()),
            PCWSTR(path_w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if request.is_null() {
            return Err("WinHttpOpenRequest failed".into());
        }
        let _request = WinHttpHandle(request);

        WinHttpSendRequest(request, None, None, 0, 0, 0)
            .map_err(|e| format!("WinHttpSendRequest: {e}"))?;
        WinHttpReceiveResponse(request, std::ptr::null_mut())
            .map_err(|e| format!("WinHttpReceiveResponse: {e}"))?;

        let mut status: u32 = 0;
        let mut status_len = size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            request,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status as *mut u32 as *mut _),
            &mut status_len,
            std::ptr::null_mut(),
        )
        .map_err(|e| format!("WinHttpQueryHeaders: {e}"))?;
        if status != 200 {
            return Err(format!("HTTP {status}"));
        }

        let mut buf = vec![0u8; 64 * 1024];
        loop {
            let mut available: u32 = 0;
            WinHttpQueryDataAvailable(request, &mut available)
                .map_err(|e| format!("WinHttpQueryDataAvailable: {e}"))?;
            if available == 0 {
                break;
            }
            let to_read = (available as usize).min(buf.len()) as u32;
            let mut read: u32 = 0;
            WinHttpReadData(request, buf.as_mut_ptr() as *mut _, to_read, &mut read)
                .map_err(|e| format!("WinHttpReadData: {e}"))?;
            if read == 0 {
                break;
            }
            sink(&buf[..read as usize])?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semver_tags() {
        assert!(is_newer("v2.12.0", "2.11.0"));
        assert!(is_newer("v3.0.0", "2.11.0"));
        assert!(is_newer("2.11.1", "2.11.0"));
        assert!(!is_newer("v2.11.0", "2.11.0"));
        assert!(!is_newer("v2.10.9", "2.11.0"));
        assert!(!is_newer("v2.12.0-beta.1", "2.11.0"));
    }

    #[test]
    fn trusts_only_github_https_downloads() {
        assert!(is_trusted_download_url("https://github.com/telcoray/DigitalDetox/releases/download/v2.12.0/DigitalDetox.exe"));
        assert!(is_trusted_download_url("https://objects.githubusercontent.com/some/path"));
        assert!(!is_trusted_download_url("http://github.com/telcoray/DigitalDetox/releases/download/v2.12.0/DigitalDetox.exe"));
        assert!(!is_trusted_download_url("https://evil.example.com/DigitalDetox.exe"));
    }

    #[test]
    fn matches_saved_release_tag_with_running_version() {
        assert!(version_matches("v2.14.0", "2.14.0"));
        assert!(version_matches("2.14.0", "2.14.0"));
        assert!(!version_matches("v2.14.0", "2.13.0"));
        assert!(!version_matches("", "2.14.0"));
    }

    #[test]
    fn formats_release_markdown_into_plain_bullets() {
        let md = "### What's new\n\n- **Windows**: `Win+L` pauses Pomodoro\n* **Android**: Wi-Fi drop\n";
        assert_eq!(format_notes(md), "• Windows: Win+L pauses Pomodoro\n• Android: Wi-Fi drop");
    }
}
