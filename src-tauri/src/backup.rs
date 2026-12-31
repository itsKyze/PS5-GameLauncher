//! Full backup & restore as a single .zip archive.
//! Stores settings.json, library.json, avatars/, and optional artwork/ along
//! with a manifest.json header so imports can be validated safely.

use crate::launcher;
use crate::util::{now_ms, send};
use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use tauri::AppHandle;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

const DATA_FILES: &[&str] = &["settings.json", "library.json"];

/// Suggested destination path on the user's Desktop.
pub fn default_path() -> PathBuf {
    let base = dirs_desktop();
    let stamp = now_ms() / 1000;
    base.join(format!("PS5-Game-Launcher-Backup-{stamp}.zip"))
}

fn dirs_desktop() -> PathBuf {
    if let Some(p) = std::env::var_os("USERPROFILE") {
        let d = PathBuf::from(p).join("Desktop");
        if d.is_dir() {
            return d;
        }
    }
    std::env::temp_dir()
}

fn is_safe_rel(name: &str) -> bool {
    let p = Path::new(name);
    if p.is_absolute() {
        return false;
    }
    p.components().all(|c| matches!(c, Component::Normal(_)))
}

fn add_dir_to_zip(
    zip: &mut ZipWriter<File>,
    root: &Path,
    prefix: &str,
    opts: SimpleFileOptions,
    files: &mut Vec<String>,
) -> Result<(), String> {
    let Ok(entries) = fs::read_dir(root) else {
        return Ok(());
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.ends_with(".bak") || name.ends_with(".tmp") {
            continue;
        }
        let rel = format!("{prefix}/{name}");
        if path.is_dir() {
            add_dir_to_zip(zip, &path, &rel, opts, files)?;
        } else if path.is_file() {
            let mut f = File::open(&path).map_err(|e| e.to_string())?;
            let mut buf = Vec::new();
            f.read_to_end(&mut buf).map_err(|e| e.to_string())?;
            zip.start_file(&rel, opts).map_err(|e| e.to_string())?;
            zip.write_all(&buf).map_err(|e| e.to_string())?;
            files.push(rel);
        }
    }
    Ok(())
}

/// Export launcher settings, library, avatars, and optionally artwork to a .zip file.
pub fn export(app: &AppHandle, dest: Option<PathBuf>, include_artwork: bool) -> Result<Value, String> {
    let l = launcher(app);
    let data_dir = &l.dirs.data;
    let out_path = dest.unwrap_or_else(default_path);
    if let Some(parent) = out_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    // Flush in-memory JSON stores so the backup reflects the latest state.
    {
        let s = l.settings.lock().unwrap();
        let _ = fs::write(data_dir.join("settings.json"), serde_json::to_string_pretty(&s.data).unwrap_or_default());
    }
    {
        let lib = l.library.lock().unwrap();
        let _ = fs::write(data_dir.join("library.json"), serde_json::to_string_pretty(&lib.data).unwrap_or_default());
    }

    let file = File::create(&out_path).map_err(|e| e.to_string())?;
    let mut zip = ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut files = Vec::new();

    for name in DATA_FILES {
        let p = data_dir.join(name);
        if p.is_file() {
            let mut f = File::open(&p).map_err(|e| e.to_string())?;
            let mut buf = Vec::new();
            f.read_to_end(&mut buf).map_err(|e| e.to_string())?;
            zip.start_file(*name, opts).map_err(|e| e.to_string())?;
            zip.write_all(&buf).map_err(|e| e.to_string())?;
            files.push((*name).to_string());
        }
    }

    add_dir_to_zip(&mut zip, &l.dirs.avatars, "avatars", opts, &mut files)?;
    if include_artwork {
        add_dir_to_zip(&mut zip, &l.dirs.art, "artwork", opts, &mut files)?;
    }

    let manifest = json!({
        "format": "ps5-game-launcher-backup",
        "version": 1,
        "appVersion": env!("CARGO_PKG_VERSION"),
        "createdAt": now_ms(),
        "includeArtwork": include_artwork,
        "fileCount": files.len(),
        "files": files,
    });
    zip.start_file("manifest.json", opts).map_err(|e| e.to_string())?;
    zip.write_all(serde_json::to_string_pretty(&manifest).unwrap_or_default().as_bytes())
        .map_err(|e| e.to_string())?;
    zip.finish().map_err(|e| e.to_string())?;

    let size = fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
    Ok(json!({
        "path": out_path.to_string_lossy(),
        "size": size,
        "fileCount": manifest["fileCount"],
        "includeArtwork": include_artwork,
    }))
}

/// Restore launcher settings, library, avatars, and artwork from a validated .zip backup.
pub fn import(app: &AppHandle, src: PathBuf) -> Result<Value, String> {
    if !src.is_file() {
        return Err("Backup file not found.".into());
    }
    let file = File::open(&src).map_err(|e| e.to_string())?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("Invalid zip archive: {e}"))?;

    // Validate manifest first so unrelated zip files cannot overwrite user data.
    let manifest: Value = {
        let mut mf = archive
            .by_name("manifest.json")
            .map_err(|_| "Missing manifest.json — not a valid PS5 Game Launcher backup.".to_string())?;
        let mut text = String::new();
        mf.read_to_string(&mut text).map_err(|e| e.to_string())?;
        serde_json::from_str(&text).map_err(|e| format!("Invalid manifest.json: {e}"))?
    };
    if manifest["format"].as_str() != Some("ps5-game-launcher-backup") {
        return Err("This archive is not a PS5 Game Launcher backup.".into());
    }

    let l = launcher(app);
    let data_dir = &l.dirs.data;
    let mut restored = 0usize;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let name = entry.name().replace('\\', "/");
        if name == "manifest.json" || !is_safe_rel(&name) {
            continue;
        }
        let allowed = DATA_FILES.contains(&name.as_str())
            || name.starts_with("avatars/")
            || name.starts_with("artwork/");
        if !allowed {
            continue;
        }
        let dest = data_dir.join(&name);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out = File::create(&dest).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
        restored += 1;
    }

    // Reload in-memory stores from restored JSON files.
    if let Ok(text) = fs::read_to_string(data_dir.join("settings.json")) {
        if let Ok(val) = serde_json::from_str::<Value>(&text) {
            let mut s = l.settings.lock().unwrap();
            s.data = val;
            send(app, "settings:changed", &s.data);
        }
    }
    if let Ok(text) = fs::read_to_string(data_dir.join("library.json")) {
        if let Ok(val) = serde_json::from_str::<Value>(&text) {
            let mut lib = l.library.lock().unwrap();
            lib.data = val;
            send(app, "library:changed", &lib.data);
        }
    }

    Ok(json!({
        "restored": restored,
        "appVersion": manifest["appVersion"],
        "includeArtwork": manifest["includeArtwork"],
    }))
}
