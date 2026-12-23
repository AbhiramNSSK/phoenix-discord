#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod browser_engine;
mod icon;
mod splash;

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use tao::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::{Icon as WindowIcon, Theme, Window, WindowBuilder};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon as TrayIconImage, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use wry::{NewWindowResponse, PageLoadEvent, WebContext, WebView, WebViewBuilder};

#[cfg(target_os = "windows")]
use tao::platform::windows::WindowExtWindows;
#[cfg(target_os = "windows")]
use wry::{MemoryUsageLevel, WebViewExtWindows};

const APP_TITLE: &str = "Phoenix Discord";
const DISCORD_URL: &str = "https://discord.com/app";
const DEFAULT_W: f64 = 1280.0;
const DEFAULT_H: f64 = 820.0;

/// Domains kept inside the native Discord shell (app, CDN, media, OAuth, and captcha).
const ALLOWED_DOMAINS: &[&str] = &[
    "discord.com",
    "discordapp.com",
    "discordapp.net",
    "discord.gg",
    "discord.media",
    "discordstatus.com",
    "discordcdn.com",
    "hcaptcha.com",
    "challenges.cloudflare.com",
    "accounts.google.com",
    "gstatic.com",
    "appleid.apple.com",
    "stripe.com",
];

enum UserEvent {
    PageLoaded(String, u128),
    TitleChanged(String),
    RevealMain,
}

#[derive(Clone, Copy)]
struct SavedBounds {
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    maximized: bool,
}

fn data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);

    #[cfg(target_os = "macos")]
    let base = std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join("Library").join("Application Support"))
        .unwrap_or_else(std::env::temp_dir);

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        .unwrap_or_else(std::env::temp_dir);

    let dir = base.join("PhoenixDiscord");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn log_line(log_path: &Path, msg: &str) {
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(log_path) {
        let _ = writeln!(f, "{msg}");
    }
}

fn load_bounds(path: &Path) -> Option<SavedBounds> {
    let text = fs::read_to_string(path).ok()?;
    let mut parts = text.trim().split(',');
    let width = parts.next()?.parse::<u32>().ok()?;
    let height = parts.next()?.parse::<u32>().ok()?;
    let x = parts.next()?.parse::<i32>().ok()?;
    let y = parts.next()?.parse::<i32>().ok()?;
    let maximized = parts.next().unwrap_or("0") == "1";
    if width < 640 || height < 480 || width > 8000 || height > 5000 {
        return None;
    }
    Some(SavedBounds {
        width,
        height,
        x,
        y,
        maximized,
    })
}

fn save_bounds(path: &Path, window: &Window) {
    let maximized = window.is_maximized();
    let size = window.inner_size();
    let pos = window.outer_position().unwrap_or(PhysicalPosition::new(100, 100));
    if size.width < 640 || size.height < 480 {
        return;
    }
    let data = format!(
        "{},{},{},{},{}",
        size.width,
        size.height,
        pos.x,
        pos.y,
        if maximized { 1 } else { 0 }
    );
    let _ = fs::write(path, data);
}

fn is_allowed_in_app(url: &str) -> bool {
    if url == "about:blank" || url.starts_with("data:") || url.starts_with("blob:") {
        return true;
    }
    let Some(rest) = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")) else {
        return false;
    };
    let host = rest
        .split(['/', '?', '#', ':'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    ALLOWED_DOMAINS
        .iter()
        .any(|d| host == *d || host.ends_with(&format!(".{d}")))
}

fn open_external(url: &str) {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return;
    }
    #[cfg(target_os = "windows")]
    {
        // Uses rundll32 directly (no cmd.exe shell parsing) so URLs cannot inject commands.
        let _ = Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(url).spawn();
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = Command::new("xdg-open").arg(url).spawn();
    }
}

fn open_log_file(path: &Path) {
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("notepad.exe").arg(path).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").args(["-t", &path.to_string_lossy()]).spawn();
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = Command::new("xdg-open").arg(path).spawn();
    }
}

#[cfg(target_os = "windows")]
fn apply_dark_titlebar(window: &Window) {
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
    let hwnd = window.hwnd() as _;
    let enabled: i32 = 1;
    let round: i32 = 2; // DWMWCP_ROUND on Windows 11
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            &enabled as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        );
        let _ = DwmSetWindowAttribute(hwnd, 33, &round as *const _ as *const _, 4);
    }
}

#[cfg(not(target_os = "windows"))]
fn apply_dark_titlebar(_window: &Window) {}

#[cfg(target_os = "windows")]
fn show_msg_id() -> u32 {
    use windows_sys::Win32::UI::WindowsAndMessaging::RegisterWindowMessageW;
    let name: Vec<u16> = "PhoenixDiscordShowWindowMsg\0".encode_utf16().collect();
    unsafe { RegisterWindowMessageW(name.as_ptr()) }
}

#[cfg(target_os = "windows")]
fn write_instance_hwnd(path: &Path, window: &Window) {
    let hwnd = window.hwnd() as isize;
    let _ = fs::write(path, hwnd.to_string());
}

#[cfg(not(target_os = "windows"))]
fn write_instance_hwnd(_path: &Path, _window: &Window) {}

#[cfg(target_os = "windows")]
fn show_error_dialog(title: &str, text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let t: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let m: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        MessageBoxW(std::ptr::null_mut(), m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONERROR);
    }
}

#[cfg(not(target_os = "windows"))]
fn show_error_dialog(title: &str, text: &str) {
    eprintln!("{title}: {text}");
}

#[cfg(target_os = "windows")]
fn ensure_single_instance(hwnd_path: &Path) -> Option<windows_sys::Win32::Foundation::HANDLE> {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsWindow, PostMessageW, SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };

    let name: Vec<u16> = "Local\\PhoenixDiscordRustInstance\0".encode_utf16().collect();
    let handle = unsafe { CreateMutexW(std::ptr::null(), 1, name.as_ptr()) };
    if handle.is_null() {
        return None;
    }
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        // Restore by saved HWND (works even when hidden to tray or when unread counts change title).
        if let Ok(raw) = fs::read_to_string(hwnd_path) {
            if let Ok(hwnd_val) = raw.trim().parse::<isize>() {
                let hwnd = hwnd_val as windows_sys::Win32::Foundation::HWND;
                if unsafe { IsWindow(hwnd) } != 0 {
                    let msg = show_msg_id();
                    unsafe {
                        ShowWindow(hwnd, SW_SHOW);
                        ShowWindow(hwnd, SW_RESTORE);
                        SetForegroundWindow(hwnd);
                        if msg != 0 {
                            PostMessageW(hwnd, msg, 0, 0);
                        }
                    }
                }
            }
        }
        unsafe { CloseHandle(handle) };
        return None;
    }
    Some(handle)
}

#[cfg(target_os = "windows")]
fn process_working_set_mb() -> f64 {
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    let mut counters: PROCESS_MEMORY_COUNTERS = unsafe { std::mem::zeroed() };
    let ok = unsafe {
        K32GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut counters,
            std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        )
    };
    if ok != 0 {
        counters.WorkingSetSize as f64 / (1024.0 * 1024.0)
    } else {
        0.0
    }
}

#[cfg(not(target_os = "windows"))]
fn process_working_set_mb() -> f64 {
    0.0
}

#[cfg(target_os = "windows")]
fn collect_descendant_pids(root_pid: u32) -> Vec<u32> {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    let mut pairs: Vec<(u32, u32)> = Vec::new();
    let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snap == INVALID_HANDLE_VALUE {
        return Vec::new();
    }
    let mut entry: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
    entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
    if unsafe { Process32FirstW(snap, &mut entry) } != 0 {
        loop {
            pairs.push((entry.th32ProcessID, entry.th32ParentProcessID));
            if unsafe { Process32NextW(snap, &mut entry) } == 0 {
                break;
            }
        }
    }
    unsafe { CloseHandle(snap) };

    let mut result = Vec::new();
    let mut stack = vec![root_pid];
    while let Some(parent) = stack.pop() {
        for &(pid, ppid) in &pairs {
            if ppid == parent && pid != root_pid && !result.contains(&pid) {
                result.push(pid);
                stack.push(pid);
            }
        }
    }
    result
}

/// Soft memory reduction for tray/minimize: keeps pages hot for instant reopen (no page-fault stutter).
#[cfg(target_os = "windows")]
fn set_idle_memory(webview: &WebView) {
    let _ = webview.set_memory_usage_level(MemoryUsageLevel::Low);
}

#[cfg(not(target_os = "windows"))]
fn set_idle_memory(_webview: &WebView) {}

/// Trim working sets for an arbitrary root PID + all descendant processes (used by both WebView2 & Browser App modes).
#[cfg(target_os = "windows")]
fn trim_process_tree(root_pid: u32) -> usize {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA,
    };

    let mut trimmed = 0usize;
    let mut pids = vec![root_pid];
    pids.extend(collect_descendant_pids(root_pid));
    for pid in pids {
        let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA, 0, pid) };
        if !h.is_null() {
            unsafe {
                if K32EmptyWorkingSet(h) != 0 {
                    trimmed += 1;
                }
                CloseHandle(h);
            }
        }
    }
    trimmed
}

#[cfg(not(target_os = "windows"))]
#[allow(dead_code)]
fn trim_process_tree(_root_pid: u32) -> usize {
    0
}

/// Aggressive Gaming Mode trim (manual tray button & Hibernate only): Low + EmptyWorkingSet.
#[cfg(target_os = "windows")]
fn trim_memory_for_gaming(webview: &WebView) -> usize {
    let _ = webview.set_memory_usage_level(MemoryUsageLevel::Low);
    trim_process_tree(std::process::id())
}

#[cfg(not(target_os = "windows"))]
fn trim_memory_for_gaming(_webview: &WebView) -> usize {
    0
}

#[cfg(target_os = "windows")]
fn relaunch_with_engine(app_dir: &Path, mode: browser_engine::EngineMode) {
    browser_engine::save_engine_mode(app_dir, mode);
    if let Ok(exe) = std::env::current_exe() {
        let _ = Command::new(exe)
            .arg(format!("--engine={}", mode.as_str()))
            .spawn();
    }
}

#[cfg(target_os = "windows")]
fn run_browser_engine_host(
    app_dir: PathBuf,
    log_path: PathBuf,
    hwnd_path: PathBuf,
    browser: browser_engine::DetectedBrowser,
    tray_icon_img: TrayIconImage,
) {
    let child = match browser_engine::launch_app_window(&browser, DISCORD_URL, &app_dir) {
        Ok(c) => c,
        Err(e) => {
            let msg = format!("Failed to launch {} app window: {e}", browser.name);
            log_line(&log_path, &format!("FATAL: {msg}"));
            show_error_dialog("Phoenix Discord Error", &msg);
            return;
        }
    };
    let mut child_opt = Some(child);
    let child_pid = child_opt.as_ref().map(|c| c.id()).unwrap_or(0);
    log_line(
        &log_path,
        &format!(
            "--- launch v{} --- engine=browser browser=\"{}\" child_pid={child_pid}",
            env!("CARGO_PKG_VERSION"),
            browser.name
        ),
    );

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let tray_menu = Menu::new();
    let item_open = MenuItem::new("Open / Focus Phoenix Discord", true, None);
    let item_trim = MenuItem::new("Gaming Mode: Trim RAM Now", true, None);
    let item_switch = MenuItem::new("Switch Engine: Try Native WebView2", true, None);
    let item_log = MenuItem::new("Open Startup Log", true, None);
    let item_quit = MenuItem::new("Quit", true, None);
    let sep1 = PredefinedMenuItem::separator();
    let sep2 = PredefinedMenuItem::separator();
    let _ = tray_menu.append_items(&[
        &item_open,
        &sep1,
        &item_trim,
        &item_switch,
        &item_log,
        &sep2,
        &item_quit,
    ]);

    let id_open = item_open.id().clone();
    let id_trim = item_trim.id().clone();
    let id_switch = item_switch.id().clone();
    let id_log = item_log.id().clone();
    let id_quit = item_quit.id().clone();

    let _tray = TrayIconBuilder::new()
        .with_tooltip(&format!("{APP_TITLE} ({})", browser.name))
        .with_icon(tray_icon_img)
        .with_menu(Box::new(tray_menu))
        .build()
        .expect("failed to create system tray icon");

    let tray_event_rx = TrayIconEvent::receiver();
    let menu_event_rx = MenuEvent::receiver();
    let _ = fs::remove_file(&hwnd_path);

    event_loop.run(move |_event, _, control_flow| {
        *control_flow = ControlFlow::WaitUntil(
            Instant::now() + std::time::Duration::from_millis(500),
        );

        // If the user closed the standalone browser app window directly, exit cleanly.
        if let Some(c) = child_opt.as_mut() {
            if let Ok(Some(_)) = c.try_wait() {
                child_opt.take();
                *control_flow = ControlFlow::Exit;
                return;
            }
        }

        while let Ok(tray_ev) = tray_event_rx.try_recv() {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = tray_ev
            {
                if child_opt.is_none() {
                    child_opt = browser_engine::launch_app_window(&browser, DISCORD_URL, &app_dir).ok();
                } else {
                    let _ = browser_engine::launch_app_window(&browser, DISCORD_URL, &app_dir);
                }
            }
        }

        while let Ok(menu_ev) = menu_event_rx.try_recv() {
            if menu_ev.id == id_open {
                let _ = browser_engine::launch_app_window(&browser, DISCORD_URL, &app_dir);
            } else if menu_ev.id == id_trim {
                let mut n = trim_process_tree(std::process::id());
                if let Some(c) = child_opt.as_ref() {
                    n += trim_process_tree(c.id());
                }
                log_line(&log_path, &format!("browser_gaming_trim procs={n}"));
            } else if menu_ev.id == id_switch {
                if let Some(mut c) = child_opt.take() {
                    let _ = c.kill();
                }
                relaunch_with_engine(&app_dir, browser_engine::EngineMode::WebView2);
                *control_flow = ControlFlow::Exit;
            } else if menu_ev.id == id_log {
                open_log_file(&log_path);
            } else if menu_ev.id == id_quit {
                if let Some(mut c) = child_opt.take() {
                    let _ = c.kill();
                }
                *control_flow = ControlFlow::Exit;
            }
        }
    });
}

#[cfg(target_os = "windows")]
fn restore_normal_memory(webview: &WebView) {
    let _ = webview.set_memory_usage_level(MemoryUsageLevel::Normal);
}

#[cfg(not(target_os = "windows"))]
fn restore_normal_memory(_webview: &WebView) {}

#[cfg(target_os = "windows")]
fn configure_webview2_flags() {
    if std::env::var_os("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").is_none() {
        // Tuned for fastest startup + instant reopen while letting MemoryUsageLevel::Low
        // reclaim idle caches when hidden to tray (no V8 --optimize-for-size slowdown).
        std::env::set_var(
            "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
            concat!(
                "--enable-gpu-rasterization ",
                "--enable-zero-copy ",
                "--enable-features=BackForwardCache,ParallelDownloading ",
                "--disable-background-networking ",
                "--disable-component-update ",
                "--disable-breakpad ",
                "--disable-features=Translate,msEdgeSidebarV2,msSmartScreenProtection,OptimizationHints,MediaRouter,CalculateNativeWinOcclusion ",
                "--disk-cache-size=268435456 ",
                "--js-flags=--max-old-space-size=1024"
            ),
        );
    }
}

#[cfg(not(target_os = "windows"))]
fn configure_webview2_flags() {}

fn show_and_restore(window: &Window, webview: &WebView, hibernated: &mut bool) {
    if *hibernated {
        let _ = webview.load_url(DISCORD_URL);
        *hibernated = false;
    }
    restore_normal_memory(webview);
    window.set_visible(true);
    window.set_minimized(false);
    window.set_focus();
}

fn main() {
    let start = Instant::now();
    configure_webview2_flags();

    let app_dir = data_dir();
    let hwnd_path = app_dir.join("instance.hwnd");

    #[cfg(target_os = "windows")]
    let _instance_mutex = match ensure_single_instance(&hwnd_path) {
        Some(h) => h,
        None => return,
    };

    let profile_dir = app_dir.join("webview2");
    let _ = fs::create_dir_all(&profile_dir);
    let log_path = app_dir.join("startup.log");
    let bounds_path = app_dir.join("window.state");

    let (rgba, iw, ih) = icon::app_icon_rgba(32);
    let win_icon = WindowIcon::from_rgba(rgba.clone(), iw, ih).ok();
    let tray_icon_img =
        TrayIconImage::from_rgba(rgba, iw, ih).expect("valid procedural tray icon RGBA");

    let _engine_mode = browser_engine::load_engine_mode(&app_dir);

    #[cfg(target_os = "windows")]
    if _engine_mode == browser_engine::EngineMode::Browser {
        if let Some(browser) = browser_engine::find_chromium_browser() {
            run_browser_engine_host(app_dir, log_path, hwnd_path, browser, tray_icon_img);
            return;
        }
        log_line(&log_path, "WARN: --engine=browser requested, no Chromium browser found; trying WebView2");
    }

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let mut wb = WindowBuilder::new()
        .with_title(APP_TITLE)
        .with_inner_size(LogicalSize::new(DEFAULT_W, DEFAULT_H))
        .with_min_inner_size(LogicalSize::new(800.0, 540.0))
        .with_theme(Some(Theme::Dark))
        .with_visible(false)
        .with_window_icon(win_icon.clone());

    if let Some(b) = load_bounds(&bounds_path) {
        wb = wb
            .with_inner_size(PhysicalSize::new(b.width, b.height))
            .with_position(PhysicalPosition::new(b.x, b.y))
            .with_maximized(b.maximized);
    }

    let window = wb.build(&event_loop).expect("failed to create main window");
    apply_dark_titlebar(&window);
    write_instance_hwnd(&hwnd_path, &window);

    // Share ONE WebContext inside %LOCALAPPDATA%\PhoenixDiscord\webview2 between the
    // splash screen and the main Discord WebView so we never spawn a second WebView2
    // environment in the executable's directory (which can fail/crash in protected folders).
    let mut web_context = WebContext::new(Some(profile_dir));

    // Sleek instant Phoenix splash screen shown while discord.com/app loads in parallel.
    let mut splash_window = WindowBuilder::new()
        .with_title("Phoenix Discord Loading")
        .with_inner_size(LogicalSize::new(320.0, 260.0))
        .with_resizable(false)
        .with_decorations(false)
        .with_always_on_top(true)
        .with_theme(Some(Theme::Dark))
        .with_window_icon(win_icon)
        .build(&event_loop)
        .ok();

    let splash_webview = splash_window.as_ref().and_then(|sw| {
        apply_dark_titlebar(sw);
        WebViewBuilder::new_with_web_context(&mut web_context)
            .with_html(splash::splash_html())
            .with_background_color((10, 10, 15, 255))
            .build(sw)
            .ok()
    });
    if splash_webview.is_none() {
        splash_window.take();
    }

    // Safety fallback: reveal main window even if offline or slow CDN takes >6s.
    let fallback_proxy = proxy.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(6));
        let _ = fallback_proxy.send_event(UserEvent::RevealMain);
    });

    let window_created_ms = start.elapsed().as_millis();

    let first_load_logged = Arc::new(AtomicBool::new(false));
    let first_load_flag = Arc::clone(&first_load_logged);
    let proxy_load = proxy.clone();
    let proxy_title = proxy.clone();

    let webview = match WebViewBuilder::new_with_web_context(&mut web_context)
        .with_url(DISCORD_URL)
        .with_background_color((18, 18, 20, 255))
        .with_autoplay(true)
        .with_clipboard(true)
        .with_hotkeys_zoom(true)
        .with_navigation_handler(|url| {
            if is_allowed_in_app(&url) {
                true
            } else {
                open_external(&url);
                false
            }
        })
        .with_new_window_req_handler(|url, _features| {
            if is_allowed_in_app(&url) {
                NewWindowResponse::Allow
            } else {
                open_external(&url);
                NewWindowResponse::Deny
            }
        })
        .with_document_title_changed_handler(move |title| {
            let _ = proxy_title.send_event(UserEvent::TitleChanged(title));
        })
        .with_on_page_load_handler(move |event, url| {
            if matches!(event, PageLoadEvent::Finished)
                && !first_load_flag.swap(true, Ordering::SeqCst)
            {
                let _ = proxy_load.send_event(UserEvent::PageLoaded(url, start.elapsed().as_millis()));
            }
        })
        .build(&window)
    {
        Ok(wv) => wv,
        Err(e) => {
            let msg = format!("Failed to initialize WebView runtime: {e}");
            log_line(&log_path, &format!("WARN: {msg}"));
            drop(splash_webview);
            drop(splash_window);
            drop(window);
            drop(event_loop);

            #[cfg(target_os = "windows")]
            if _engine_mode != browser_engine::EngineMode::WebView2 {
                if let Some(browser) = browser_engine::find_chromium_browser() {
                    log_line(
                        &log_path,
                        &format!("FALLBACK: Switching automatically to dedicated {} app window", browser.name),
                    );
                    run_browser_engine_host(app_dir, log_path, hwnd_path, browser, tray_icon_img);
                    return;
                }
            }

            log_line(&log_path, &format!("FATAL: No working engine available ({msg})"));
            show_error_dialog(
                "Phoenix Discord Error",
                &format!(
                    "{msg}\n\nNo compatible Chromium browser (Chrome, Brave, Opera, Vivaldi, or Edge) was found for fallback.\nInstall Microsoft Edge WebView2 Runtime or Chrome/Brave/Opera.\nLog: {}",
                    log_path.display()
                ),
            );
            return;
        }
    };

    let webview_ready_ms = start.elapsed().as_millis();
    let host_ram_mb = process_working_set_mb();
    log_line(
        &log_path,
        &format!(
            "--- launch v{} --- engine=webview window_created_ms={window_created_ms} webview_ready_ms={webview_ready_ms} host_ram_mb={host_ram_mb:.1}",
            env!("CARGO_PKG_VERSION")
        ),
    );

    // Cross-platform system tray / macOS menu bar
    let tray_menu = Menu::new();
    let item_open = MenuItem::new("Open Phoenix Discord", true, None);
    let item_trim = MenuItem::new("Gaming Mode: Trim RAM Now", true, None);
    let item_hibernate = MenuItem::new("Gaming Mode: Hibernate (Near-Zero RAM)", true, None);
    let item_reload = MenuItem::new("Reload Discord", true, None);
    #[cfg(target_os = "windows")]
    let item_switch_browser = MenuItem::new("Switch Engine: Standalone Browser Window", true, None);
    let item_log = MenuItem::new("Open Startup Log", true, None);
    let item_quit = MenuItem::new("Quit", true, None);
    let sep1 = PredefinedMenuItem::separator();
    let sep2 = PredefinedMenuItem::separator();
    let _ = tray_menu.append_items(&[
        &item_open,
        &sep1,
        &item_trim,
        &item_hibernate,
        &item_reload,
        #[cfg(target_os = "windows")]
        &item_switch_browser,
        &item_log,
        &sep2,
        &item_quit,
    ]);

    let id_open = item_open.id().clone();
    let id_trim = item_trim.id().clone();
    let id_hibernate = item_hibernate.id().clone();
    let id_reload = item_reload.id().clone();
    #[cfg(target_os = "windows")]
    let id_switch_browser = item_switch_browser.id().clone();
    let id_log = item_log.id().clone();
    let id_quit = item_quit.id().clone();

    let _tray = TrayIconBuilder::new()
        .with_tooltip(APP_TITLE)
        .with_icon(tray_icon_img)
        .with_menu(Box::new(tray_menu))
        .build()
        .expect("failed to create system tray icon");

    let tray_event_rx = TrayIconEvent::receiver();
    let menu_event_rx = MenuEvent::receiver();
    let log_path_loop = log_path.clone();
    let bounds_path_loop = bounds_path.clone();
    let hwnd_path_loop = hwnd_path.clone();
    let mut hibernated = false;
    let mut was_minimized = false;
    let mut splash_opt = splash_window;
    let mut splash_wv_opt = splash_webview;
    let mut revealed = false;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        while let Ok(tray_ev) = tray_event_rx.try_recv() {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = tray_ev
            {
                let t0 = Instant::now();
                show_and_restore(&window, &webview, &mut hibernated);
                was_minimized = false;
                log_line(
                    &log_path_loop,
                    &format!("tray_reopen_ms={} host_ram_mb={:.1}", t0.elapsed().as_millis(), process_working_set_mb()),
                );
            }
        }

        while let Ok(menu_ev) = menu_event_rx.try_recv() {
            if menu_ev.id == id_open {
                let t0 = Instant::now();
                show_and_restore(&window, &webview, &mut hibernated);
                was_minimized = false;
                log_line(
                    &log_path_loop,
                    &format!("menu_reopen_ms={} host_ram_mb={:.1}", t0.elapsed().as_millis(), process_working_set_mb()),
                );
            } else if menu_ev.id == id_trim {
                let n = trim_memory_for_gaming(&webview);
                log_line(
                    &log_path_loop,
                    &format!("manual_gaming_trim procs={n} host_ram_mb={:.1}", process_working_set_mb()),
                );
            } else if menu_ev.id == id_hibernate {
                save_bounds(&bounds_path_loop, &window);
                window.set_visible(false);
                // Unloads Discord's DOM/JS heap while preserving login cookies/session on disk.
                let _ = webview.load_url("about:blank");
                hibernated = true;
                let n = trim_memory_for_gaming(&webview);
                log_line(
                    &log_path_loop,
                    &format!("gaming_hibernate procs={n} host_ram_mb={:.1}", process_working_set_mb()),
                );
            } else if menu_ev.id == id_reload {
                hibernated = false;
                restore_normal_memory(&webview);
                let _ = webview.load_url(DISCORD_URL);
            } else if menu_ev.id == id_log {
                open_log_file(&log_path_loop);
            } else if menu_ev.id == id_quit {
                save_bounds(&bounds_path_loop, &window);
                let _ = fs::remove_file(&hwnd_path_loop);
                *control_flow = ControlFlow::Exit;
            }
            #[cfg(target_os = "windows")]
            if menu_ev.id == id_switch_browser {
                save_bounds(&bounds_path_loop, &window);
                let _ = fs::remove_file(&hwnd_path_loop);
                relaunch_with_engine(&app_dir, browser_engine::EngineMode::Browser);
                *control_flow = ControlFlow::Exit;
            }
        }

        match event {
            Event::NewEvents(StartCause::Init) => {}
            Event::UserEvent(UserEvent::PageLoaded(url, ms)) => {
                log_line(
                    &log_path_loop,
                    &format!(
                        "first_page_loaded_ms={ms} host_ram_mb={:.1} url={url}",
                        process_working_set_mb()
                    ),
                );
                if !revealed {
                    revealed = true;
                    window.set_visible(true);
                    window.set_focus();
                    splash_wv_opt.take();
                    if let Some(sw) = splash_opt.take() {
                        sw.set_visible(false);
                    }
                }
            }
            Event::UserEvent(UserEvent::RevealMain) => {
                if !revealed {
                    revealed = true;
                    window.set_visible(true);
                    window.set_focus();
                    splash_wv_opt.take();
                    if let Some(sw) = splash_opt.take() {
                        sw.set_visible(false);
                    }
                }
            }
            Event::UserEvent(UserEvent::TitleChanged(title)) => {
                if title.is_empty() || title == "about:blank" {
                    window.set_title(APP_TITLE);
                } else {
                    window.set_title(&format!("{title} — {APP_TITLE}"));
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                save_bounds(&bounds_path_loop, &window);
                window.set_visible(false);
                // Soft low-memory target only — keeps pages warm for instant reopen!
                set_idle_memory(&webview);
                log_line(
                    &log_path_loop,
                    &format!("auto_tray_low host_ram_mb={:.1}", process_working_set_mb()),
                );
            }
            Event::WindowEvent {
                event: WindowEvent::Focused(true),
                ..
            } => {
                if !hibernated {
                    restore_normal_memory(&webview);
                }
                was_minimized = false;
            }
            Event::WindowEvent {
                event: WindowEvent::Resized(_),
                ..
            } => {
                let is_min = window.is_minimized();
                if is_min && !was_minimized {
                    set_idle_memory(&webview);
                    log_line(
                        &log_path_loop,
                        &format!("auto_minimize_low host_ram_mb={:.1}", process_working_set_mb()),
                    );
                }
                was_minimized = is_min;
            }
            _ => {}
        }
    });
}
