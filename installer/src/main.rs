#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::Duration;

use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use wry::WebViewBuilder;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

const APP_EXE_BYTES: &[u8] = include_bytes!("../../target/release/phoenix-discord.exe");
const APP_ICON_BYTES: &[u8] = include_bytes!("../../assets/phoenix.ico");
const UI_HTML: &str = include_str!("ui.html");
const APP_NAME: &str = "Phoenix Discord";
const APP_VERSION: &str = "0.2.0";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

enum UiEvent {
    Progress(u32, String, bool),
    Done(String),
    Uninstalled,
    Error(String),
}

fn install_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("Programs").join("PhoenixDiscord")
}

fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join("PhoenixDiscord")
}

fn desktop_shortcut() -> PathBuf {
    let user = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    user.join("Desktop").join(format!("{APP_NAME}.lnk"))
}

fn startmenu_shortcut() -> PathBuf {
    let appdata = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    appdata
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .join(format!("{APP_NAME}.lnk"))
}

fn ps_escape(s: &str) -> String {
    s.replace('\'', "''")
}

#[cfg(target_os = "windows")]
fn run_hidden(cmd: &mut Command) {
    cmd.creation_flags(CREATE_NO_WINDOW);
    let _ = cmd.output();
}

#[cfg(not(target_os = "windows"))]
fn run_hidden(cmd: &mut Command) {
    let _ = cmd.output();
}

fn stop_running_app() {
    run_hidden(Command::new("taskkill").args(["/IM", "phoenix-discord.exe", "/F"]));
}

fn create_shortcut(lnk: &Path, target: &Path, icon: &Path, workdir: &Path) {
    if let Some(parent) = lnk.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let script = format!(
        "$ws = New-Object -ComObject WScript.Shell; \
         $s = $ws.CreateShortcut('{}'); \
         $s.TargetPath = '{}'; \
         $s.WorkingDirectory = '{}'; \
         $s.IconLocation = '{},0'; \
         $s.Description = 'Ultra-light native Rust shell for Discord'; \
         $s.Save()",
        ps_escape(&lnk.to_string_lossy()),
        ps_escape(&target.to_string_lossy()),
        ps_escape(&workdir.to_string_lossy()),
        ps_escape(&icon.to_string_lossy()),
    );
    run_hidden(Command::new("powershell").args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script]));
}

fn register_uninstaller(dir: &Path, exe: &Path, icon: &Path, uninstaller: &Path) {
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\PhoenixDiscord";
    let size_kb = (APP_EXE_BYTES.len() / 1024).to_string();
    let entries = [
        ("DisplayName", "REG_SZ", APP_NAME.to_string()),
        ("DisplayVersion", "REG_SZ", APP_VERSION.to_string()),
        ("Publisher", "REG_SZ", "Phoenix Discord (Local Rust Build)".to_string()),
        ("InstallLocation", "REG_SZ", dir.to_string_lossy().into_owned()),
        ("DisplayIcon", "REG_SZ", format!("{},0", icon.to_string_lossy())),
        (
            "UninstallString",
            "REG_SZ",
            format!("\"{}\" --uninstall", uninstaller.to_string_lossy()),
        ),
        ("NoModify", "REG_DWORD", "1".to_string()),
        ("NoRepair", "REG_DWORD", "1".to_string()),
        ("EstimatedSize", "REG_DWORD", size_kb),
    ];
    for (name, ty, val) in entries {
        run_hidden(Command::new("reg").args(["add", key, "/v", name, "/t", ty, "/d", &val, "/f"]));
    }
    let _ = exe;
}

fn set_autostart(enabled: bool, exe: &Path) {
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    if enabled {
        let val = format!("\"{}\"", exe.to_string_lossy());
        run_hidden(Command::new("reg").args(["add", key, "/v", "PhoenixDiscord", "/t", "REG_SZ", "/d", &val, "/f"]));
    } else {
        run_hidden(Command::new("reg").args(["delete", key, "/v", "PhoenixDiscord", "/f"]));
    }
}

fn perform_install(
    desktop: bool,
    startmenu: bool,
    autostart: bool,
    report: impl Fn(u32, &str, bool),
) -> Result<PathBuf, String> {
    report(0, "Checking running instances…", true);
    thread::sleep(Duration::from_millis(380));
    stop_running_app();

    let dir = install_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("Could not create install folder: {e}"))?;

    report(28, "Extracting native Rust binary…", false);
    let exe_path = dir.join("phoenix-discord.exe");
    fs::write(&exe_path, APP_EXE_BYTES).map_err(|e| format!("Failed writing app binary: {e}"))?;
    thread::sleep(Duration::from_millis(260));

    report(52, "Writing application icon & uninstaller…", false);
    let icon_path = dir.join("phoenix.ico");
    fs::write(&icon_path, APP_ICON_BYTES).map_err(|e| format!("Failed writing icon: {e}"))?;
    let uninst_path = dir.join("phoenix-discord-uninstall.exe");
    if let Ok(self_exe) = std::env::current_exe() {
        if self_exe != uninst_path {
            let _ = fs::copy(&self_exe, &uninst_path);
        }
    }
    thread::sleep(Duration::from_millis(240));

    if desktop || startmenu {
        report(74, "Creating shortcuts…", false);
        if desktop {
            create_shortcut(&desktop_shortcut(), &exe_path, &icon_path, &dir);
        }
        if startmenu {
            create_shortcut(&startmenu_shortcut(), &exe_path, &icon_path, &dir);
        }
    }

    report(90, "Registering with Windows…", false);
    set_autostart(autostart, &exe_path);
    register_uninstaller(&dir, &exe_path, &icon_path, &uninst_path);
    thread::sleep(Duration::from_millis(200));

    report(100, "Finalizing installation…", false);
    thread::sleep(Duration::from_millis(180));
    Ok(exe_path)
}

fn perform_uninstall(wipe_data: bool, report: impl Fn(u32, &str, bool)) {
    report(0, "Closing Phoenix Discord…", true);
    stop_running_app();
    thread::sleep(Duration::from_millis(320));

    report(35, "Removing shortcuts and startup entry…", false);
    let _ = fs::remove_file(desktop_shortcut());
    let _ = fs::remove_file(startmenu_shortcut());
    run_hidden(Command::new("reg").args([
        "delete",
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
        "/v",
        "PhoenixDiscord",
        "/f",
    ]));
    run_hidden(Command::new("reg").args([
        "delete",
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\PhoenixDiscord",
        "/f",
    ]));

    report(70, "Removing program files…", false);
    let dir = install_dir();
    let _ = fs::remove_file(dir.join("phoenix-discord.exe"));
    let _ = fs::remove_file(dir.join("phoenix.ico"));
    if wipe_data {
        let _ = fs::remove_dir_all(data_dir());
    }

    // Schedule removal of the uninstaller itself after exit.
    let uninst_dir = dir.to_string_lossy().into_owned();
    let _ = Command::new("cmd")
        .args(["/C", &format!("ping 127.0.0.1 -n 3 > nul & rmdir /s /q \"{uninst_dir}\"")])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();

    report(100, "Done", false);
}

#[cfg(target_os = "windows")]
fn apply_win11_chrome(window: &tao::window::Window) {
    use tao::platform::windows::WindowExtWindows;
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
    let hwnd = window.hwnd() as _;
    let dark: i32 = 1;
    let round: i32 = 2; // DWMWCP_ROUND
    unsafe {
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE as u32, &dark as *const _ as *const _, 4);
        let _ = DwmSetWindowAttribute(hwnd, 33, &round as *const _ as *const _, 4); // DWMWA_WINDOW_CORNER_PREFERENCE
    }
}

#[cfg(not(target_os = "windows"))]
fn apply_win11_chrome(_window: &tao::window::Window) {}

fn js_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\'', "\\'").replace('\n', " ")
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let uninstall_mode = args.iter().any(|a| a == "--uninstall");
    let silent_mode = args.iter().any(|a| a == "--silent");

    if silent_mode {
        if uninstall_mode {
            perform_uninstall(false, |_, _, _| {});
        } else {
            let _ = perform_install(true, true, false, |_, _, _| {});
        }
        return;
    }

    let event_loop = EventLoopBuilder::<UiEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("Phoenix Discord Setup")
        .with_inner_size(LogicalSize::new(560.0, 420.0))
        .with_resizable(false)
        .with_decorations(false)
        .build(&event_loop)
        .expect("failed to create installer window");

    apply_win11_chrome(&window);

    let init_script = if uninstall_mode {
        "window.addEventListener('DOMContentLoaded', () => window.__setMode('uninstall'));"
    } else {
        ""
    };

    let ipc_proxy = proxy.clone();
    let webview = WebViewBuilder::new()
        .with_html(UI_HTML)
        .with_background_color((10, 10, 15, 255))
        .with_initialization_script(init_script)
        .with_ipc_handler(move |req| {
            let body = req.body().as_str();
            if body == "drag" {
                let _ = ipc_proxy.send_event(UiEvent::Progress(999, "__DRAG__".into(), false));
            } else if body == "minimize" {
                let _ = ipc_proxy.send_event(UiEvent::Progress(998, "__MIN__".into(), false));
            } else if body == "close" {
                let _ = ipc_proxy.send_event(UiEvent::Progress(997, "__CLOSE__".into(), false));
            } else if body == "launch" {
                let exe = install_dir().join("phoenix-discord.exe");
                let _ = Command::new(&exe).spawn();
                let _ = ipc_proxy.send_event(UiEvent::Progress(997, "__CLOSE__".into(), false));
            } else if let Some(json) = body.strip_prefix("install:") {
                let desktop = json.contains("\"desktop\":true");
                let startmenu = json.contains("\"startmenu\":true");
                let autostart = json.contains("\"autostart\":true");
                let p = ipc_proxy.clone();
                thread::spawn(move || {
                    let p_rep = p.clone();
                    match perform_install(desktop, startmenu, autostart, move |pct, msg, indet| {
                        let _ = p_rep.send_event(UiEvent::Progress(pct, msg.to_string(), indet));
                    }) {
                        Ok(path) => {
                            let _ = p.send_event(UiEvent::Done(path.to_string_lossy().into_owned()));
                        }
                        Err(e) => {
                            let _ = p.send_event(UiEvent::Error(e));
                        }
                    }
                });
            } else if let Some(json) = body.strip_prefix("uninstall:") {
                let wipe = json.contains("\"wipe_data\":true");
                let p = ipc_proxy.clone();
                thread::spawn(move || {
                    let p_rep = p.clone();
                    perform_uninstall(wipe, move |pct, msg, indet| {
                        let _ = p_rep.send_event(UiEvent::Progress(pct, msg.to_string(), indet));
                    });
                    let _ = p.send_event(UiEvent::Uninstalled);
                });
            }
        })
        .build(&window)
        .expect("failed to create installer WebView");

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::UserEvent(UiEvent::Progress(999, ref s, _)) if s == "__DRAG__" => {
                let _ = window.drag_window();
            }
            Event::UserEvent(UiEvent::Progress(998, ref s, _)) if s == "__MIN__" => {
                window.set_minimized(true);
            }
            Event::UserEvent(UiEvent::Progress(997, ref s, _)) if s == "__CLOSE__" => {
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(UiEvent::Progress(pct, msg, indet)) => {
                let js = format!("window.__progress({pct}, '{}', {indet});", js_escape(&msg));
                let _ = webview.evaluate_script(&js);
            }
            Event::UserEvent(UiEvent::Done(path)) => {
                let js = format!("window.__done('{}');", js_escape(&path));
                let _ = webview.evaluate_script(&js);
            }
            Event::UserEvent(UiEvent::Uninstalled) => {
                let _ = webview.evaluate_script("window.__uninstalled();");
            }
            Event::UserEvent(UiEvent::Error(err)) => {
                let js = format!("window.__error('{}');", js_escape(&err));
                let _ = webview.evaluate_script(&js);
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}
