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
use tao::window::WindowBuilder;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
use winreg::RegKey;
use wry::http::{header, Response};
use wry::WebViewBuilder;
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

fn perform_uninstall(silent: bool) {
    let dir = default_install_dir();
    close_running_launcher();
    if dir.exists() {
        let _ = fs::remove_file(dir.join(EXE_NAME));
        let _ = fs::remove_file(dir.join("syshelper.exe"));
        let _ = fs::remove_file(dir.join("libVIIPER.dll"));
        let _ = fs::remove_file(dir.join("Concentus.dll"));
        let _ = fs::remove_dir_all(dir.join("licenses"));
        let _ = fs::remove_dir_all(dir.join("icons"));
        let _ = fs::remove_dir_all(dir.join("ps5assets"));
    }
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
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let _ = hkcu.delete_subkey_all(UNINST_KEY);
    if !silent {
        let _ = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-Command",
                "Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.MessageBox]::Show('PS5 Game Launcher has been removed. Your settings and library in %APPDATA% remain safe.', 'PS5 Game Launcher Uninstall') | Out-Null",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }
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

#[derive(Debug, Serialize)]
struct DirEntryInfo {
    name: String,
    path: String,
}

#[derive(Debug, Serialize)]
struct DirListing {
    current: String,
    parent: Option<String>,
    drives: Vec<String>,
    folders: Vec<DirEntryInfo>,
}

fn list_drives() -> Vec<String> {
    let mut out = Vec::new();
    for letter in b'A'..=b'Z' {
        let root = format!("{}:\\", letter as char);
        if Path::new(&root).exists() {
            out.push(root);
        }
    }
    out
}

fn list_folders(path_str: &str) -> DirListing {
    let drives = list_drives();
    let trimmed = path_str.trim();
    let mut cur = if trimmed.is_empty() {
        default_install_dir()
    } else {
        PathBuf::from(trimmed)
    };
    while !cur.exists() {
        if let Some(p) = cur.parent() {
            cur = p.to_path_buf();
        } else {
            cur = PathBuf::from(drives.first().map(|s| s.as_str()).unwrap_or(r"C:\"));
            break;
        }
    }
    let parent = cur.parent().map(|p| p.to_string_lossy().to_string());
    let mut folders = Vec::new();
    if let Ok(rd) = fs::read_dir(&cur) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                    if !name.starts_with('$') && !name.eq_ignore_ascii_case("System Volume Information") {
                        folders.push(DirEntryInfo {
                            name: name.to_string(),
                            path: p.to_string_lossy().to_string(),
                        });
                    }
                }
            }
        }
    }
    folders.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    DirListing {
        current: cur.to_string_lossy().to_string(),
        parent,
        drives,
        folders,
    }
}

fn make_folder(parent: &str, name: &str) -> Result<String, String> {
    let clean = name.trim();
    if clean.is_empty() || clean.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|']) {
        return Err("Invalid folder name.".into());
    }
    let target = PathBuf::from(parent.trim()).join(clean);
    fs::create_dir_all(&target).map_err(|e| e.to_string())?;
    Ok(target.to_string_lossy().to_string())
}

fn launch_installed(dir: &str) {
    let exe = PathBuf::from(dir).join(EXE_NAME);
    if exe.exists() {
        let _ = Command::new(&exe).current_dir(dir).spawn();
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let silent = args.iter().any(|a| a.eq_ignore_ascii_case("/S") || a.eq_ignore_ascii_case("--silent"));
    let force_run = args.iter().any(|a| a.eq_ignore_ascii_case("--force-run"));
    let uninstall = args.iter().any(|a| a.eq_ignore_ascii_case("--uninstall"));

    if uninstall {
        perform_uninstall(silent);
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

    let window = WindowBuilder::new()
        .with_title("PS5 Game Launcher Setup")
        .with_inner_size(LogicalSize::new(820.0, 520.0))
        .with_resizable(false)
        .with_decorations(false)
        .with_transparent(true)
        .build(&event_loop)
        .expect("failed to create installer window");

    let init_info = InitInfo {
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
  minimize: () => window.ipc.postMessage(JSON.stringify({{ cmd: "minimize" }})),
  close: () => window.ipc.postMessage(JSON.stringify({{ cmd: "close" }})),
  drag: () => window.ipc.postMessage(JSON.stringify({{ cmd: "drag" }})),
  listFolders: (path) => new Promise((resolve) => {{
    window.__ps5ListCb = resolve;
    window.ipc.postMessage(JSON.stringify({{ cmd: "listFolders", payload: {{ path }} }}));
  }}),
  makeFolder: (parent, name) => new Promise((resolve) => {{
    window.__ps5MkdirCb = resolve;
    window.ipc.postMessage(JSON.stringify({{ cmd: "makeFolder", payload: {{ parent, name }} }}));
  }}),
  install: (opts, onProgress) => new Promise((resolve, reject) => {{
    window.__ps5ProgCb = onProgress;
    window.__ps5DoneCb = resolve;
    window.__ps5ErrCb = reject;
    window.ipc.postMessage(JSON.stringify({{ cmd: "install", payload: opts }}));
  }}),
  finish: (opts) => window.ipc.postMessage(JSON.stringify({{ cmd: "finish", payload: opts || {{}} }})),
}};
"#
    );

    let last_dir = std::sync::Arc::new(std::sync::Mutex::new(init_info.install_dir.clone()));
    let last_dir_ipc = last_dir.clone();
    let ipc_proxy = proxy.clone();

    let webview = WebViewBuilder::new()
        .with_transparent(true)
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
                "minimize" => { let _ = ipc_proxy.send_event(UserEvent::Minimize); }
                "close" => { let _ = ipc_proxy.send_event(UserEvent::Close); }
                "drag" => { let _ = ipc_proxy.send_event(UserEvent::DragWindow); }
                "listFolders" => {
                    let path = parsed.payload.get("path").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let p = ipc_proxy.clone();
                    thread::spawn(move || {
                        let listing = list_folders(&path);
                        let val = serde_json::to_string(&listing).unwrap_or_else(|_| "null".into());
                        let _ = p.send_event(UserEvent::JsEval(format!(
                            "if (window.__ps5ListCb) {{ window.__ps5ListCb({val}); window.__ps5ListCb = null; }}"
                        )));
                    });
                }
                "makeFolder" => {
                    let parent = parsed.payload.get("parent").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let name = parsed.payload.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
                    let p = ipc_proxy.clone();
                    thread::spawn(move || {
                        let res = make_folder(&parent, &name);
                        let val = match res {
                            Ok(path) => serde_json::json!({ "ok": true, "path": path }),
                            Err(err) => serde_json::json!({ "ok": false, "error": err }),
                        };
                        let _ = p.send_event(UserEvent::JsEval(format!(
                            "if (window.__ps5MkdirCb) {{ window.__ps5MkdirCb({val}); window.__ps5MkdirCb = null; }}"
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

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                *control_flow = ControlFlow::Exit;
            }
            Event::UserEvent(UserEvent::JsEval(code)) => {
                let _ = webview.evaluate_script(&code);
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
