//! Dedicated standalone app-window fallback engine (Chrome / Brave / Opera / Opera GX / Vivaldi / Edge).
//!
//! When Microsoft Edge WebView2 Runtime is missing, broken (e.g. HRESULT 0x80070002),
//! or the user selects `--engine=browser`, Phoenix Discord runs Discord inside an
//! isolated `--app=https://discord.com/app` window hosted by an installed Chromium
//! browser while keeping the native Rust tray host and Gaming Mode RAM trimming active.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Child;
#[cfg(target_os = "windows")]
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EngineMode {
    Auto,
    WebView2,
    Browser,
}

impl EngineMode {
    pub fn as_str(self) -> &'static str {
        match self {
            EngineMode::Auto => "auto",
            EngineMode::WebView2 => "webview2",
            EngineMode::Browser => "browser",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(EngineMode::Auto),
            "webview2" | "webview" | "edge" => Some(EngineMode::WebView2),
            "browser" | "app" | "chromium" => Some(EngineMode::Browser),
            _ => None,
        }
    }
}

pub fn load_engine_mode(data_dir: &Path) -> EngineMode {
    // CLI flag overrides persisted choice for this launch.
    let args: Vec<String> = std::env::args().collect();
    for (i, arg) in args.iter().enumerate() {
        if let Some(val) = arg.strip_prefix("--engine=") {
            if let Some(m) = EngineMode::parse(val) {
                return m;
            }
        } else if arg == "--engine" {
            if let Some(val) = args.get(i + 1) {
                if let Some(m) = EngineMode::parse(val) {
                    return m;
                }
            }
        }
    }
    if let Ok(raw) = fs::read_to_string(data_dir.join("engine.conf")) {
        if let Some(m) = EngineMode::parse(&raw) {
            return m;
        }
    }
    EngineMode::Auto
}

pub fn save_engine_mode(data_dir: &Path, mode: EngineMode) {
    let _ = fs::write(data_dir.join("engine.conf"), mode.as_str());
}

#[derive(Debug, Clone)]
pub struct DetectedBrowser {
    pub name: &'static str,
    pub path: PathBuf,
    pub is_opera: bool,
}

#[cfg(target_os = "windows")]
pub fn find_chromium_browser() -> Option<DetectedBrowser> {
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let pf = std::env::var_os("ProgramFiles").map(PathBuf::from);
    let pf86 = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from);

    let mut candidates: Vec<(&'static str, PathBuf, bool)> = Vec::new();
    let push_opt = |list: &mut Vec<(&'static str, PathBuf, bool)>,
                    name: &'static str,
                    base: &Option<PathBuf>,
                    rel: &str,
                    is_opera: bool| {
        if let Some(b) = base {
            list.push((name, b.join(rel), is_opera));
        }
    };

    // Prioritize Google Chrome, Brave, Opera GX, Opera, Vivaldi, then Microsoft Edge.
    push_opt(&mut candidates, "Google Chrome", &pf, r"Google\Chrome\Application\chrome.exe", false);
    push_opt(&mut candidates, "Google Chrome", &pf86, r"Google\Chrome\Application\chrome.exe", false);
    push_opt(&mut candidates, "Google Chrome", &local, r"Google\Chrome\Application\chrome.exe", false);

    push_opt(&mut candidates, "Brave", &pf, r"BraveSoftware\Brave-Browser\Application\brave.exe", false);
    push_opt(&mut candidates, "Brave", &pf86, r"BraveSoftware\Brave-Browser\Application\brave.exe", false);
    push_opt(&mut candidates, "Brave", &local, r"BraveSoftware\Brave-Browser\Application\brave.exe", false);

    push_opt(&mut candidates, "Opera GX", &local, r"Programs\Opera GX\opera.exe", true);
    push_opt(&mut candidates, "Opera GX", &local, r"Programs\Opera GX\launcher.exe", true);
    push_opt(&mut candidates, "Opera GX", &pf, r"Opera GX\opera.exe", true);
    push_opt(&mut candidates, "Opera", &local, r"Programs\Opera\opera.exe", true);
    push_opt(&mut candidates, "Opera", &local, r"Programs\Opera\launcher.exe", true);
    push_opt(&mut candidates, "Opera", &pf, r"Opera\opera.exe", true);

    push_opt(&mut candidates, "Vivaldi", &local, r"Vivaldi\Application\vivaldi.exe", false);
    push_opt(&mut candidates, "Vivaldi", &pf, r"Vivaldi\Application\vivaldi.exe", false);

    push_opt(&mut candidates, "Microsoft Edge", &pf86, r"Microsoft\Edge\Application\msedge.exe", false);
    push_opt(&mut candidates, "Microsoft Edge", &pf, r"Microsoft\Edge\Application\msedge.exe", false);

    candidates
        .into_iter()
        .find(|(_, p, _)| p.is_file())
        .map(|(name, path, is_opera)| DetectedBrowser {
            name,
            path,
            is_opera,
        })
}

#[cfg(not(target_os = "windows"))]
pub fn find_chromium_browser() -> Option<DetectedBrowser> {
    None
}

#[cfg(target_os = "windows")]
pub fn launch_app_window(
    browser: &DetectedBrowser,
    url: &str,
    data_dir: &Path,
) -> std::io::Result<Child> {
    let profile = data_dir.join("browser-profile");
    let _ = fs::create_dir_all(&profile);

    let mut cmd = Command::new(&browser.path);
    cmd.arg(format!("--app={url}"))
        .arg(format!("--user-data-dir={}", profile.to_string_lossy()))
        .arg("--window-size=1280,820")
        .arg("--no-first-run")
        .arg("--no-default-browser-check")
        .arg("--disable-sync")
        .arg("--disable-background-networking")
        .arg("--disable-component-update")
        .arg("--enable-gpu-rasterization")
        .arg("--enable-zero-copy")
        .arg("--disk-cache-size=268435456");

    if browser.is_opera {
        cmd.arg("--new-window");
    }

    // Detached app window; keep stderr/stdout null so no console pops up.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.spawn()
}

#[cfg(not(target_os = "windows"))]
pub fn launch_app_window(
    _browser: &DetectedBrowser,
    _url: &str,
    _data_dir: &Path,
) -> std::io::Result<Child> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "Dedicated browser app engine is Windows-only",
    ))
}
