#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::{Deserialize, Serialize};
use std::env;
use std::fs::{self, File};
use std::io::{self, Cursor};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::windows::WindowExtWindows;
use tao::window::{Window, WindowBuilder};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
use winreg::RegKey;
use wry::http::{header, Response};
use wry::{WebContext, WebViewBuilder};
use zip::ZipArchive;

const CREATE_NO_WINDOW: u32 = 0x08000000;

const PRODUCT_NAME: &str = "PS5 Game Launcher";
const PUBLISHER: &str = "Kyze";
const EXE_NAME: &str = "PS5 Game Launcher.exe";
const UNINST_ROOT: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
const UNINST_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\PS5GameLauncher";

const PAYLOAD_ZIP: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload.zip"));
const DEPS_PS1: &str = include_str!("../../build/deps.ps1");

const UI_HTML: &str = include_str!("../ui/index.html");
const UI_CSS: &str = include_str!("../ui/style.css");
const UI_JS: &str = include_str!("../ui/app.js");
const UI_ICON: &[u8] = include_bytes!("../../renderer/assets/icon.png");

fn app_version() -> &'static str {
    option_env!("PS5_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}

#[derive(Debug)]
enum UserEvent {
    JsEval(String),
    ShowWindow,
    DragWindow,
    Minimize,
    Close,
    Finish { launch: bool, dir: String },
}

#[derive(Debug, Deserialize)]
struct IpcMessage {
    cmd: String,
    #[serde(default)]
    payload: serde_json::Value,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct InstallOptions {
    dir: String,
    #[serde(default = "default_true")]
    desktop_shortcut: bool,
    #[serde(default = "default_true")]
    start_menu_shortcut: bool,
    #[serde(default)]
    extras: ExtrasOptions,
}

#[derive(Debug, Default, Deserialize)]
struct ExtrasOptions {
    #[serde(default)]
    hidhide: bool,
    #[serde(default)]
    viiper: bool,
    #[serde(default)]
    obs: bool,
    #[serde(default)]
    ytdlp: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct InitInfo {
    mode: String,
    version: String,
    install_dir: String,
    payload_bytes: u64,
    extras_installed: ExtrasInstalled,
}

#[derive(Debug, Serialize)]
struct ExtrasInstalled {
    hidhide: bool,
    viiper: bool,
    obs: bool,
    ytdlp: bool,
}

fn default_true() -> bool {
    true
}

fn default_install_dir() -> PathBuf {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(key) = hkcu.open_subkey_with_flags(UNINST_KEY, KEY_READ) {
        if let Ok(loc) = key.get_value::<String, _>("InstallLocation") {
            let trimmed = loc.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed);
            }
        }
    }
    let local = env::var("LOCALAPPDATA").unwrap_or_else(|_| r"C:\Users\Public".into());
    PathBuf::from(local).join("Programs").join(PRODUCT_NAME)
}

fn detect_extras() -> ExtrasInstalled {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let hidhide = hklm
        .open_subkey_with_flags(r"SYSTEM\CurrentControlSet\Services\HidHide", KEY_READ)
        .and_then(|k| k.get_value::<String, _>("ImagePath"))
        .map(|s| !s.is_empty())
        .unwrap_or(false);
    let viiper = hkcu
        .open_subkey_with_flags(format!(r"{UNINST_ROOT}\VIIPER"), KEY_READ)
        .and_then(|k| k.get_value::<String, _>("DisplayVersion"))
        .map(|s| !s.is_empty())
        .unwrap_or(false);
    let obs = hklm
        .open_subkey_with_flags(r"SOFTWARE\OBS Studio", KEY_READ)
        .is_ok();
    let appdata = env::var("APPDATA").unwrap_or_default();
    let ytdlp = PathBuf::from(appdata)
        .join(PRODUCT_NAME)
        .join("tools")
        .join("yt-dlp.exe")
        .exists();
    ExtrasInstalled {
        hidhide,
        viiper,
        obs,
        ytdlp,
    }
}

fn run_hidden(program: &str, args: &[&str]) {
    let _ = Command::new(program)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

fn close_running_launcher() {
    run_hidden("taskkill", &["/IM", EXE_NAME, "/T"]);
    thread::sleep(std::time::Duration::from_millis(800));
    run_hidden("taskkill", &["/IM", EXE_NAME, "/T", "/F"]);
    run_hidden("taskkill", &["/IM", "syshelper.exe", "/T", "/F"]);
    thread::sleep(std::time::Duration::from_millis(300));
}

fn ps_escape(s: &str) -> String {
    s.replace('\'', "''")
}

fn create_shortcut(lnk_path: &Path, target: &Path, work_dir: &Path) {
    let script = format!(
        "$w = New-Object -ComObject WScript.Shell; $s = $w.CreateShortcut('{}'); $s.TargetPath = '{}'; $s.WorkingDirectory = '{}'; $s.IconLocation = '{},0'; $s.Save()",
        ps_escape(&lnk_path.to_string_lossy()),
        ps_escape(&target.to_string_lossy()),
        ps_escape(&work_dir.to_string_lossy()),
        ps_escape(&target.to_string_lossy()),
    );
    run_hidden(
        "powershell.exe",
        &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &script],
    );
}

fn write_uninstall_registry(install_dir: &Path, self_exe: &Path, approx_kb: u32) -> io::Result<()> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu.create_subkey(UNINST_KEY)?;
    let exe_path = install_dir.join(EXE_NAME);
    let uninst_exe = install_dir.join("Uninstall PS5 Game Launcher.exe");
    let _ = fs::copy(self_exe, &uninst_exe);

    key.set_value("DisplayName", &PRODUCT_NAME)?;
    key.set_value("DisplayVersion", &app_version())?;
    key.set_value("Publisher", &PUBLISHER)?;
    key.set_value("DisplayIcon", &format!("{},0", exe_path.display()))?;
    key.set_value("InstallLocation", &install_dir.to_string_lossy().to_string())?;
    key.set_value("UninstallString", &format!("\"{}\" --uninstall", uninst_exe.display()))?;
    key.set_value(
        "QuietUninstallString",
        &format!("\"{}\" --uninstall /S", uninst_exe.display()),
    )?;
    key.set_value("NoModify", &1u32)?;
    key.set_value("NoRepair", &1u32)?;
    key.set_value("EstimatedSize", &approx_kb)?;
    Ok(())
}

fn perform_uninstall<F: Fn(u32, &str, &str)>(progress: F) {
    let dir = default_install_dir();
    progress(15, "Closing running launcher instances...", "Stopping PS5 Game Launcher & syshelper.exe");
    close_running_launcher();
    if dir.exists() {
        progress(42, "Removing application files...", &format!("Removing files in {}", dir.display()));
        let _ = fs::remove_file(dir.join(EXE_NAME));
        let _ = fs::remove_file(dir.join("syshelper.exe"));
        let _ = fs::remove_file(dir.join("libVIIPER.dll"));
        let _ = fs::remove_file(dir.join("Concentus.dll"));
        let _ = fs::remove_dir_all(dir.join("licenses"));
        let _ = fs::remove_dir_all(dir.join("icons"));
        let _ = fs::remove_dir_all(dir.join("ps5assets"));
    }
    progress(72, "Removing shortcuts...", "Removing Desktop & Start Menu shortcuts");
    if let Ok(profile) = env::var("USERPROFILE") {
        let _ = fs::remove_file(PathBuf::from(profile).join("Desktop").join(format!("{PRODUCT_NAME}.lnk")));
    }
    if let Ok(appdata) = env::var("APPDATA") {
        let _ = fs::remove_file(
            PathBuf::from(appdata)
                .join(r"Microsoft\Windows\Start Menu\Programs")
                .join(format!("{PRODUCT_NAME}.lnk")),
        );
    }
    progress(88, "Cleaning uninstall registry entry...", &format!("Deleting HKCU\\{UNINST_KEY}"));
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let _ = hkcu.delete_subkey_all(UNINST_KEY);
    progress(100, "Uninstall complete.", "Done - %APPDATA% settings and library kept safe.");
}

fn perform_install<F: Fn(u32, &str, &str)>(opts: &InstallOptions, progress: F) -> Result<(), String> {
    let install_dir = PathBuf::from(opts.dir.trim());
    if install_dir.as_os_str().is_empty() {
        return Err("Install folder cannot be empty.".into());
    }

    progress(5, "Closing running launcher instances...", "Stopping PS5 Game Launcher & syshelper.exe");
    close_running_launcher();

    fs::create_dir_all(&install_dir).map_err(|e| format!("Failed to create folder: {e}"))?;

    // Clean stale ps5assets before unpacking
    let _ = fs::remove_dir_all(install_dir.join("ps5assets"));

    let mut total_bytes: u64 = 0;
    if !PAYLOAD_ZIP.is_empty() {
        let reader = Cursor::new(PAYLOAD_ZIP);
        let mut archive = ZipArchive::new(reader).map_err(|e| format!("Invalid payload archive: {e}"))?;
        let count = archive.len().max(1);
        for i in 0..archive.len() {
            let mut file = archive.by_index(i).map_err(|e| format!("Zip read error: {e}"))?;
            let Some(enclosed) = file.enclosed_name().map(|p| p.to_path_buf()) else {
                continue;
            };
            let out_path = install_dir.join(&enclosed);
            if file.is_dir() {
                fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
            } else {
                if let Some(parent) = out_path.parent() {
                    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                }
                let mut out_file = File::create(&out_path).map_err(|e| format!("Cannot write {}: {e}", enclosed.display()))?;
                let written = io::copy(&mut file, &mut out_file).map_err(|e| e.to_string())?;
                total_bytes = total_bytes.saturating_add(written);
            }
            let pct = 10 + ((i + 1) as u32 * 64 / count as u32);
            if i % 4 == 0 || i + 1 == count {
                progress(pct, &format!("Extracting {}...", enclosed.display()), &format!("Extract: {}", enclosed.display()));
            }
        }
    } else {
        progress(74, "No embedded payload (dev preview build).", "Skipped extraction (PS5_PAYLOAD_ZIP not set).");
    }

    let target_exe = install_dir.join(EXE_NAME);
    if opts.desktop_shortcut {
        progress(80, "Creating Desktop shortcut...", "Shortcut: Desktop");
        if let Ok(profile) = env::var("USERPROFILE") {
            let lnk = PathBuf::from(profile).join("Desktop").join(format!("{PRODUCT_NAME}.lnk"));
            create_shortcut(&lnk, &target_exe, &install_dir);
        }
    }
    if opts.start_menu_shortcut {
        progress(85, "Creating Start Menu shortcut...", "Shortcut: Start Menu");
        if let Ok(appdata) = env::var("APPDATA") {
            let lnk = PathBuf::from(appdata)
                .join(r"Microsoft\Windows\Start Menu\Programs")
                .join(format!("{PRODUCT_NAME}.lnk"));
            create_shortcut(&lnk, &target_exe, &install_dir);
        }
    }

    progress(90, "Registering uninstall entry...", &format!("Registry: HKCU\\{UNINST_KEY}"));
    if let Ok(self_exe) = env::current_exe() {
        let kb = (total_bytes / 1024).min(u32::MAX as u64) as u32;
        let _ = write_uninstall_registry(&install_dir, &self_exe, kb);
    }

    // Optional extras via existing build/deps.ps1
    let mut deps_args: Vec<String> = Vec::new();
    if opts.extras.hidhide {
        deps_args.push("-HidHide".into());
    }
    if opts.extras.viiper {
        deps_args.push("-Viiper".into());
    }
    if opts.extras.obs {
        deps_args.push("-Obs".into());
    }
    if opts.extras.ytdlp {
        let tools = PathBuf::from(env::var("APPDATA").unwrap_or_default())
            .join(PRODUCT_NAME)
            .join("tools");
        deps_args.push("-YtDlp".into());
        deps_args.push("-ToolsDir".into());
        deps_args.push(tools.to_string_lossy().to_string());
    }
    if !deps_args.is_empty() {
        progress(95, "Installing selected extras...", &format!("Running deps.ps1 {}", deps_args.join(" ")));
        let temp_script = env::temp_dir().join("ps5gl_deps.ps1");
        if fs::write(&temp_script, DEPS_PS1).is_ok() {
            let mut cmd = Command::new("powershell.exe");
            cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
                .arg(&temp_script)
                .args(&deps_args)
                .creation_flags(CREATE_NO_WINDOW);
            let _ = cmd.status();
            let _ = fs::remove_file(&temp_script);
        }
    }

    progress(100, "Installation complete.", "Done - settings and library in %APPDATA% preserved.");
    Ok(())
}

fn pick_folder_dialog() -> Option<String> {
    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-Command",
            "Add-Type -AssemblyName System.Windows.Forms; $d = New-Object System.Windows.Forms.FolderBrowserDialog; $d.Description = 'Choose install folder for PS5 Game Launcher'; if ($d.ShowDialog() -eq 'OK') { [Console]::Write($d.SelectedPath) }",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

fn launch_installed(dir: &str) {
    let exe = PathBuf::from(dir).join(EXE_NAME);
    if exe.exists() {
        let _ = Command::new(&exe).current_dir(dir).spawn();
    }
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: isize,
        dw_attribute: u32,
        pv_attribute: *const std::ffi::c_void,
        cb_attribute: u32,
    ) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateRoundRectRgn(x1: i32, y1: i32, x2: i32, y2: i32, w: i32, h: i32) -> isize;
}

#[repr(C)]
#[derive(Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
#[derive(Default)]
struct Point {
    x: i32,
    y: i32,
}

#[link(name = "user32")]
extern "system" {
    fn SetWindowRgn(hwnd: isize, hrgn: isize, redraw: i32) -> i32;
    fn GetWindowRect(hwnd: isize, lp_rect: *mut Rect) -> i32;
    fn GetClientRect(hwnd: isize, lp_rect: *mut Rect) -> i32;
    fn ClientToScreen(hwnd: isize, lp_point: *mut Point) -> i32;
}

fn is_windows_11() -> bool {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    hklm.open_subkey_with_flags(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", KEY_READ)
        .ok()
        .and_then(|k| k.get_value::<String, _>("CurrentBuildNumber").ok())
        .and_then(|s| s.parse::<u32>().ok())
        .map(|b| b >= 22000)
        .unwrap_or(false)
}

fn apply_rounded_region(window: &Window) {
    let hwnd = window.hwnd() as isize;
    let mut win_rect = Rect::default();
    let mut client_rect = Rect::default();
    let mut origin = Point::default();

    unsafe {
        if GetWindowRect(hwnd, &mut win_rect) == 0
            || GetClientRect(hwnd, &mut client_rect) == 0
            || ClientToScreen(hwnd, &mut origin) == 0
        {
            return;
        }
    }

    // Clip strictly to the WebView2 client rect so the OS non-client border/frame never peeks through
    let left = origin.x - win_rect.left;
    let top = origin.y - win_rect.top;
    let right = left + (client_rect.right - client_rect.left);
    let bottom = top + (client_rect.bottom - client_rect.top);
    if right <= left || bottom <= top {
        return;
    }

    let scale = window.scale_factor();
    let diameter = (28.0 * scale).round() as i32; // matches CSS border-radius: 14px
    unsafe {
        let rgn = CreateRoundRectRgn(left, top, right + 1, bottom + 1, diameter, diameter);
        if rgn != 0 {
            let _ = SetWindowRgn(hwnd, rgn, 1);
        }
    }
}

fn apply_dwm_frame(window: &Window) {
    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWA_BORDER_COLOR: u32 = 34;
    const DWMWCP_ROUND: u32 = 2;
    // COLORREF is 0x00BBGGRR -> #1e232e (subtle dark graphite hairline matching the UI)
    const BORDER_DARK_GRAPHITE: u32 = 0x002E231E;

    let hwnd = window.hwnd() as isize;
    let dark_mode: i32 = 1;
    let corner_pref: u32 = DWMWCP_ROUND;
    let border_color: u32 = BORDER_DARK_GRAPHITE;

    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark_mode as *const _ as *const std::ffi::c_void,
            std::mem::size_of::<i32>() as u32,
        );
        if is_windows_11() {
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner_pref as *const _ as *const std::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            );
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR,
                &border_color as *const _ as *const std::ffi::c_void,
                std::mem::size_of::<u32>() as u32,
            );
        }
    }

    if !is_windows_11() {
        apply_rounded_region(window);
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let silent = args.iter().any(|a| a.eq_ignore_ascii_case("/S") || a.eq_ignore_ascii_case("--silent"));
    let force_run = args.iter().any(|a| a.eq_ignore_ascii_case("--force-run"));
    let exe_is_uninstaller = env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()))
        .map(|n| n.starts_with("uninstall"))
        .unwrap_or(false);
    let uninstall = exe_is_uninstaller || args.iter().any(|a| a.eq_ignore_ascii_case("--uninstall"));

    if uninstall && silent {
        perform_uninstall(|_, _, _| {});
        return;
    }

    // Headless silent auto-update path (100% compatible with src-tauri/src/updater.rs)
    if silent {
        let dir = default_install_dir();
        let desktop_lnk = env::var("USERPROFILE")
            .map(|p| PathBuf::from(p).join("Desktop").join(format!("{PRODUCT_NAME}.lnk")).exists())
            .unwrap_or(false);
        let sm_lnk = env::var("APPDATA")
            .map(|p| {
                PathBuf::from(p)
                    .join(r"Microsoft\Windows\Start Menu\Programs")
                    .join(format!("{PRODUCT_NAME}.lnk"))
                    .exists()
            })
            .unwrap_or(false);
        let opts = InstallOptions {
            dir: dir.to_string_lossy().to_string(),
            desktop_shortcut: desktop_lnk,
            start_menu_shortcut: sm_lnk,
            extras: ExtrasOptions::default(),
        };
        let _ = perform_install(&opts, |_, _, _| {});
        if force_run {
            launch_installed(&opts.dir);
        }
        return;
    }

    // Interactive frameless WebView2 Setup Wizard
    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    // Start hidden until WebView2 paints our dark UI — eliminates the white startup flash completely
    let window = WindowBuilder::new()
        .with_title(if uninstall { "PS5 Game Launcher Uninstall" } else { "PS5 Game Launcher Setup" })
        .with_inner_size(LogicalSize::new(820.0, 520.0))
        .with_resizable(false)
        .with_decorations(false)
        .with_transparent(false)
        .with_visible(false)
        .build(&event_loop)
        .expect("failed to create installer window");

    apply_dwm_frame(&window);

    let init_info = InitInfo {
        mode: if uninstall { "uninstall".into() } else { "install".into() },
        version: app_version().to_string(),
        install_dir: default_install_dir().to_string_lossy().to_string(),
        payload_bytes: PAYLOAD_ZIP.len() as u64,
        extras_installed: detect_extras(),
    };
    let init_json = serde_json::to_string(&init_info).unwrap_or_else(|_| "{}".into());

    let bridge_js = format!(
        r#"
window.__PS5_INIT__ = {init_json};
window.__PS5_INSTALLER__ = {{
  ready: () => window.ipc.postMessage(JSON.stringify({{ cmd: "ready" }})),
  minimize: () => window.ipc.postMessage(JSON.stringify({{ cmd: "minimize" }})),
  close: () => window.ipc.postMessage(JSON.stringify({{ cmd: "close" }})),
  drag: () => window.ipc.postMessage(JSON.stringify({{ cmd: "drag" }})),
  pickFolder: () => new Promise((resolve) => {{
    window.__ps5FolderCb = resolve;
    window.ipc.postMessage(JSON.stringify({{ cmd: "pickFolder" }}));
  }}),
  install: (opts, onProgress) => new Promise((resolve, reject) => {{
    window.__ps5ProgCb = onProgress;
    window.__ps5DoneCb = resolve;
    window.__ps5ErrCb = reject;
    window.ipc.postMessage(JSON.stringify({{ cmd: "install", payload: opts }}));
  }}),
  uninstall: (onProgress) => new Promise((resolve) => {{
    window.__ps5ProgCb = onProgress;
    window.__ps5DoneCb = resolve;
    window.ipc.postMessage(JSON.stringify({{ cmd: "uninstall" }}));
  }}),
  finish: (opts) => window.ipc.postMessage(JSON.stringify({{ cmd: "finish", payload: opts || {{}} }})),
}};
"#
    );

    let last_dir = std::sync::Arc::new(std::sync::Mutex::new(init_info.install_dir.clone()));
    let last_dir_ipc = last_dir.clone();
    let ipc_proxy = proxy.clone();

    // Keep WebView2 user-data folder in %TEMP% so nothing is ever created next to Setup.exe
    let wv_data_dir = env::temp_dir().join("ps5gl-setup-webview2");
    let _ = fs::create_dir_all(&wv_data_dir);
    let mut web_context = WebContext::new(Some(wv_data_dir));

    let webview = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_background_color((7, 8, 12, 255))
        .with_initialization_script(&bridge_js)
        .with_custom_protocol("ps5setup".into(), |_id, req| {
            let path = req.uri().path();
            let (bytes, mime): (&[u8], &str) = match path {
                "/style.css" => (UI_CSS.as_bytes(), "text/css; charset=utf-8"),
                "/app.js" => (UI_JS.as_bytes(), "application/javascript; charset=utf-8"),
                "/icon.png" | "/renderer/assets/icon.png" => (UI_ICON, "image/png"),
                _ => (UI_HTML.as_bytes(), "text/html; charset=utf-8"),
            };
            Response::builder()
                .header(header::CONTENT_TYPE, mime)
                .body(std::borrow::Cow::Borrowed(bytes))
                .unwrap()
        })
        .with_url("ps5setup://localhost/index.html")
        .with_ipc_handler(move |msg| {
            let Ok(parsed) = serde_json::from_str::<IpcMessage>(msg.body()) else {
                return;
            };
            match parsed.cmd.as_str() {
                "ready" => { let _ = ipc_proxy.send_event(UserEvent::ShowWindow); }
                "minimize" => { let _ = ipc_proxy.send_event(UserEvent::Minimize); }
                "close" => { let _ = ipc_proxy.send_event(UserEvent::Close); }
                "drag" => { let _ = ipc_proxy.send_event(UserEvent::DragWindow); }
                "pickFolder" => {
                    let p = ipc_proxy.clone();
                    thread::spawn(move || {
                        let chosen = pick_folder_dialog();
                        let val = serde_json::to_string(&chosen).unwrap_or_else(|_| "null".into());
                        let _ = p.send_event(UserEvent::JsEval(format!(
                            "if (window.__ps5FolderCb) {{ window.__ps5FolderCb({val}); window.__ps5FolderCb = null; }}"
                        )));
                    });
                }
                "install" => {
                    let Ok(opts) = serde_json::from_value::<InstallOptions>(parsed.payload) else {
                        return;
                    };
                    if let Ok(mut d) = last_dir_ipc.lock() {
                        *d = opts.dir.clone();
                    }
                    let p = ipc_proxy.clone();
                    thread::spawn(move || {
                        let res = perform_install(&opts, |percent, message, log| {
                            let ev = serde_json::json!({
                                "percent": percent,
                                "message": message,
                                "log": log,
                            });
                            let _ = p.send_event(UserEvent::JsEval(format!(
                                "if (window.__ps5ProgCb) window.__ps5ProgCb({ev});"
                            )));
                        });
                        match res {
                            Ok(()) => {
                                let _ = p.send_event(UserEvent::JsEval(
                                    "if (window.__ps5DoneCb) { window.__ps5DoneCb(); window.__ps5DoneCb = null; }".into(),
                                ));
                            }
                            Err(err) => {
                                let j = serde_json::to_string(&err).unwrap_or_else(|_| "\"Error\"".into());
                                let _ = p.send_event(UserEvent::JsEval(format!(
                                    "if (window.__ps5ErrCb) {{ window.__ps5ErrCb({j}); window.__ps5ErrCb = null; }}"
                                )));
                            }
                        }
                    });
                }
                "uninstall" => {
                    let p = ipc_proxy.clone();
                    thread::spawn(move || {
                        perform_uninstall(|percent, message, log| {
                            let ev = serde_json::json!({
                                "percent": percent,
                                "message": message,
                                "log": log,
                            });
                            let _ = p.send_event(UserEvent::JsEval(format!(
                                "if (window.__ps5ProgCb) window.__ps5ProgCb({ev});"
                            )));
                        });
                        let _ = p.send_event(UserEvent::JsEval(
                            "if (window.__ps5DoneCb) { window.__ps5DoneCb(); window.__ps5DoneCb = null; }".into(),
                        ));
                    });
                }
                "finish" => {
                    let launch = parsed.payload.get("launch").and_then(|v| v.as_bool()).unwrap_or(false);
                    let dir = last_dir_ipc.lock().map(|d| d.clone()).unwrap_or_default();
                    let _ = ipc_proxy.send_event(UserEvent::Finish { launch, dir });
                }
                _ => {}
            }
        })
        .build(&window)
        .expect("failed to build WebView2 installer");

    // Safety fallback so window always appears even if WebView2 init is slow
    let fallback_proxy = proxy.clone();
    thread::spawn(move || {
        thread::sleep(std::time::Duration::from_millis(1800));
        let _ = fallback_proxy.send_event(UserEvent::ShowWindow);
    });

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                *control_flow = ControlFlow::Exit;
            }
            Event::WindowEvent { event: WindowEvent::Resized(_), .. } => {
                if !is_windows_11() {
                    apply_rounded_region(&window);
                }
            }
            Event::UserEvent(UserEvent::JsEval(code)) => {
                let _ = webview.evaluate_script(&code);
            }
            Event::UserEvent(UserEvent::ShowWindow) => {
                if !is_windows_11() {
                    apply_rounded_region(&window);
                }
                window.set_visible(true);
                window.set_focus();
            }
            Event::UserEvent(UserEvent::DragWindow) => {
                let _ = window.drag_window();
            }
            Event::UserEvent(UserEvent::Minimize) => {
                window.set_minimized(true);
            }
            Event::UserEvent(UserEvent::Close) => {
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(UserEvent::Finish { launch, dir }) => {
                if launch {
                    launch_installed(&dir);
                }
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}
