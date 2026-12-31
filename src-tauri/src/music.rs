//! Local & USB Music sources for the Quick Menu Music panel (PS5-style).
//! Discovers %USERPROFILE%\Music and removable USB drives containing audio or
//! playable media files (40+ extensions plus magic-byte detection for renamed
//! or extensionless files), lists tracks, and streams bytes to WebView2.

use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

const MEDIA_EXTS: &[&str] = &[
    // Audio formats
    "mp3", "flac", "wav", "m4a", "m4b", "m4p", "mp4a", "ogg", "oga", "opus",
    "aac", "wma", "webm", "weba", "aiff", "aif", "aifc", "alac", "ape", "wv",
    "mka", "mid", "midi", "amr", "3ga", "caf", "au", "snd", "ac3", "eac3",
    "dts", "mp2", "mp1", "mpc", "spx", "ra", "ram", "tta", "dsf", "dff", "pcm",
    // Video/container formats with audio tracks playable in WebView2
    "mp4", "mkv", "avi", "mov", "m4v", "3gp", "3g2", "wmv", "ts", "mts",
    "m2ts", "flv",
];

const MAX_TRACKS: usize = 500;
const MAX_DEPTH: usize = 4;
const MAX_SOURCE_SCAN_ENTRIES: usize = 1500;
const MAX_TRACK_SCAN_ENTRIES: usize = 4000;
const MAX_AUDIO_BYTES: u64 = 200 * 1024 * 1024; // 200 MB safety guard

const SKIP_EXTS: &[&str] = &[
    "iso", "zip", "rar", "7z", "tar", "gz", "xz", "exe", "dll", "sys", "msi",
    "cer", "mod", "cfg", "ini", "log", "txt", "md", "json", "xml", "html",
    "css", "js", "py", "rs", "sql", "bat", "cmd", "ps1", "png", "jpg", "jpeg",
    "gif", "webp", "bmp", "ico", "svg", "pdf", "doc", "docx",
];

fn has_audio_magic(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    if meta.len() < 12 || meta.len() > MAX_AUDIO_BYTES {
        return false;
    }
    let Ok(mut f) = File::open(path) else {
        return false;
    };
    let mut hdr = [0u8; 16];
    let Ok(n) = f.read(&mut hdr) else {
        return false;
    };
    if n < 12 {
        return false;
    }
    // ID3v2 MP3 tag
    if &hdr[0..3] == b"ID3" {
        return true;
    }
    // MPEG ADTS / MP3 frame sync (0xFFE0 mask)
    if hdr[0] == 0xFF && (hdr[1] & 0xE0) == 0xE0 && (hdr[1] & 0x06) != 0x00 {
        return true;
    }
    // FLAC
    if &hdr[0..4] == b"fLaC" {
        return true;
    }
    // OGG / Opus / Vorbis
    if &hdr[0..4] == b"OggS" {
        return true;
    }
    // WAV (RIFF....WAVE)
    if &hdr[0..4] == b"RIFF" && &hdr[8..12] == b"WAVE" {
        return true;
    }
    // AIFF (FORM....AIFF / AIFC)
    if &hdr[0..4] == b"FORM" && (&hdr[8..12] == b"AIFF" || &hdr[8..12] == b"AIFC") {
        return true;
    }
    // MP4 / M4A / MOV (....ftyp)
    if &hdr[4..8] == b"ftyp" {
        return true;
    }
    // WebM / MKV / MKA (EBML)
    if hdr[0..4] == [0x1A, 0x45, 0xDF, 0xA3] {
        return true;
    }
    // ASF / WMA / WMV
    if hdr[0..8] == [0x30, 0x26, 0xB2, 0x75, 0x8E, 0x66, 0xCF, 0x11] {
        return true;
    }
    false
}

fn is_audio_ext_only(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| MEDIA_EXTS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

fn is_audio(path: &Path) -> bool {
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        let lower = ext.to_ascii_lowercase();
        if MEDIA_EXTS.contains(&lower.as_str()) {
            return true;
        }
        if SKIP_EXTS.contains(&lower.as_str()) {
            return false;
        }
    }
    // Extensionless or unknown extension: inspect file signature (magic bytes)
    has_audio_magic(path)
}

fn count_audio_fast(dir: &Path, depth: usize, limit: usize, scanned: &mut usize) -> usize {
    if depth > 3 || limit == 0 || *scanned >= MAX_SOURCE_SCAN_ENTRIES {
        return 0;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    let mut count = 0usize;
    for entry in entries.flatten() {
        if *scanned >= MAX_SOURCE_SCAN_ENTRIES || count >= limit {
            break;
        }
        *scanned += 1;
        let p = entry.path();
        if p.is_dir() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if matches!(name.as_str(), "system volume information" | "$recycle.bin" | "windows" | "efi" | "grub" | "ventoy") {
                continue;
            }
            count += count_audio_fast(&p, depth + 1, limit - count, scanned);
        } else if p.is_file() && is_audio_ext_only(&p) {
            count += 1;
        }
    }
    count
}

fn collect_tracks(dir: &Path, depth: usize, out: &mut Vec<Value>, scanned: &mut usize) {
    if depth > MAX_DEPTH || out.len() >= MAX_TRACKS || *scanned >= MAX_TRACK_SCAN_ENTRIES {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut items: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    items.sort();
    for p in items {
        if out.len() >= MAX_TRACKS || *scanned >= MAX_TRACK_SCAN_ENTRIES {
            break;
        }
        *scanned += 1;
        if p.is_dir() {
            let name = p
                .file_name()
                .map(|n| n.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            if matches!(name.as_str(), "system volume information" | "$recycle.bin" | "windows" | "efi" | "grub" | "ventoy") {
                continue;
            }
            collect_tracks(&p, depth + 1, out, scanned);
        } else if p.is_file() && is_audio(&p) {
            let stem = p
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "Track".into());
            let (artist, title) = match stem.split_once(" - ") {
                Some((a, t)) if !a.trim().is_empty() && !t.trim().is_empty() => {
                    (a.trim().to_string(), t.trim().to_string())
                }
                _ => {
                    let folder = p
                        .parent()
                        .and_then(|d| d.file_name())
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "Local Music".into());
                    (folder, stem)
                }
            };
            let ext = p
                .extension()
                .map(|e| e.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            let size = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            out.push(json!({
                "path": p.to_string_lossy(),
                "title": title,
                "artist": artist,
                "ext": ext,
                "size": size,
            }));
        }
    }
}

#[cfg(windows)]
fn volume_label(root: &str) -> String {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::GetVolumeInformationW;

    let wide: Vec<u16> = OsStr::new(root).encode_wide().chain(std::iter::once(0)).collect();
    let mut buf = [0u16; 261];
    let ok = unsafe {
        GetVolumeInformationW(
            PCWSTR(wide.as_ptr()),
            Some(&mut buf),
            None,
            None,
            None,
            None,
        )
    };
    if ok.is_ok() {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(0);
        let name = String::from_utf16_lossy(&buf[..len]).trim().to_string();
        if !name.is_empty() {
            return name;
        }
    }
    String::new()
}

#[cfg(windows)]
fn removable_drives() -> Vec<(String, PathBuf)> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::GetDriveTypeW;

    const DRIVE_REMOVABLE: u32 = 2;
    let mut found = Vec::new();
    for letter in b'D'..=b'Z' {
        let root_str = format!("{}:\\", letter as char);
        let wide: Vec<u16> = OsStr::new(&root_str).encode_wide().chain(std::iter::once(0)).collect();
        let dtype = unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) };
        if dtype == DRIVE_REMOVABLE {
            let root = PathBuf::from(&root_str);
            if root.exists() {
                let lbl = volume_label(&root_str);
                let display = if !lbl.is_empty() {
                    format!("{} ({}:)", lbl, letter as char)
                } else {
                    format!("USB Drive ({}:)", letter as char)
                };
                found.push((display, root));
            }
        }
    }
    found
}

#[cfg(not(windows))]
fn removable_drives() -> Vec<(String, PathBuf)> {
    Vec::new()
}

/// List available local music sources: %USERPROFILE%\Music and any removable USB drives.
pub fn sources() -> Value {
    let mut list = Vec::new();

    if let Some(profile) = std::env::var_os("USERPROFILE") {
        let music_dir = PathBuf::from(profile).join("Music");
        if music_dir.is_dir() {
            let mut scanned = 0usize;
            let count = count_audio_fast(&music_dir, 0, MAX_TRACKS, &mut scanned);
            list.push(json!({
                "id": "pc-music",
                "name": "My Music",
                "kind": "folder",
                "path": music_dir.to_string_lossy(),
                "count": count,
            }));
        }
    }

    for (label, root) in removable_drives() {
        let music_sub = root.join("Music");
        let mut sub_scanned = 0usize;
        let sub_count = if music_sub.is_dir() {
            count_audio_fast(&music_sub, 0, MAX_TRACKS, &mut sub_scanned)
        } else {
            0
        };
        let (scan_root, count) = if sub_count > 0 {
            (music_sub, sub_count)
        } else {
            let mut root_scanned = 0usize;
            let c = count_audio_fast(&root, 0, MAX_TRACKS, &mut root_scanned);
            (root, c)
        };
        list.push(json!({
            "id": format!("usb-{}", scan_root.to_string_lossy()),
            "name": label,
            "kind": "usb",
            "path": scan_root.to_string_lossy(),
            "count": count,
        }));
    }

    json!(list)
}

/// List playable audio tracks inside a selected source folder.
pub fn tracks(source_path: &str) -> Result<Value, String> {
    let dir = PathBuf::from(source_path);
    if !dir.is_dir() {
        return Err("Music folder not found.".into());
    }
    let mut out = Vec::new();
    let mut scanned = 0usize;
    collect_tracks(&dir, 0, &mut out, &mut scanned);
    Ok(json!(out))
}

/// Read raw audio bytes for a single validated audio/media file.
pub fn audio(file_path: &str) -> Option<Vec<u8>> {
    let p = PathBuf::from(file_path);
    if !p.is_file() || !is_audio(&p) {
        return None;
    }
    let size = fs::metadata(&p).ok()?.len();
    if size > MAX_AUDIO_BYTES {
        return None;
    }
    fs::read(&p).ok()
}
