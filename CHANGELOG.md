# Changelog

All notable changes to **PS5 Game Launcher** are documented in this file.

## [1.0.1] - 2026-12-29

### Changed
- Upgraded both the **Windows Setup installer** and **Uninstaller** (`src-tauri/installer/installer.nsi`) with branded PS5 × PS3 XMB artwork (`sidebar.bmp`, `header.bmp`), Welcome and Finish pages, a direct link to `ps5-launcher.zyron.site`, and clearer upgrade/uninstall copy.
- Refreshed launcher icons across all sizes: transparent floating `K` mark for the titlebar, docs, and `32x32` UI icon, and a rounded `Squircle` badge with a subtle glass rim for the desktop, taskbar, and installer icons (`icon.ico`, `128x128`, `256x256`, `512x512`).
- Redesigned the custom titlebar (`#drag-strip`) to be fully transparent and integrated with the wallpaper, adding the launcher icon on the left, a subtle `KYZE` label, and clean vertical spacing (`28px`) above the focused `Games` tab.
- Enabled game descriptions (`.hub-desc`) below the game logo on the home hub with adjusted vertical alignment and matching entrance animation.

### Fixed
- Fixed the **What’s New** card and modal (`patchnotes.js`), which showed `1.0.0` blank and froze on a blurred overlay when clicked; added full `1.0.1` patch notes.
- Fixed external links in **Settings › About** (`Community` and `Developer — kyze`: `github.com/itsKyze`, `kyze.zyron.site`, `ps5-launcher.zyron.site`, `x.com`, `tiktok.com`) so they open in the default browser (`ipc.rs` allowlist).
- Fixed a top wallpaper strip peeking behind the transparent `#drag-strip` titlebar on **Settings**, **About**, and other overlays while keeping `28px` clearance above the focused `Games` tab.
- Prevented the `Starting...` cover overlay from staying forced always-on-top (`set_topmost` / `move_top`), allowing game splash and shader-loading windows to display in front properly.
- Fixed a `TypeError` crash in `ExploreHub.buildNews` when a news entry is missing `notes` or `sections`.

## [1.0.0] - 2026-12-22

### Added
- Initial public release maintained by **kyze** ([github.com/itsKyze](https://github.com/itsKyze)).
- New custom `K` × PS5 app icon across all Windows and Tauri sizes.
- Developer links (`Website`, `GitHub`, `X`, `TikTok`) in **Settings → About** and on the project website footer.
- GitHub Actions workflows for automated CI checks and Windows release publishing (`latest`).
- Fresh screenshots and 1440p60 demo video (`launcher-demo.mp4` and `launcher-demo-av1.mp4`).

### Features
- Unified game library: Steam, Epic Games, Xbox / PC Game Pass, Ubisoft Connect, and shortcut folders.
- Controller-first PS5-style UI, Quick Menu, and in-game overlay.
- Built with Rust, Tauri 2 (WebView2), and native Windows helper (`syshelper.exe`).
