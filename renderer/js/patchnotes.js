// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 Kyze — https://github.com/itsKyze/PS5-GameLauncher

// What changed in each version, for the full-screen What's New after an
// update (ui/whatsnew.js; app.js shows it once per version, after the cold
// boot, to someone who updated). Only versions with notes here get one.
// The text is English, translated like the rest of the interface (t()).

export const NOTES = {
  "1.1.0": {
    from: "1.0.1",
    summary: [
      [
        "Backup & Restore (.zip)",
        "Export full or compact backups of your settings, library, avatars, and optional artwork straight from System Settings.",
      ],
      [
        "Playtime Stats & Quick Update Check",
        "View total library count, tracked playtime, and your most-played game, plus one-click update checks.",
      ],
      [
        "Refined Installer & Theme Catalog",
        "Hardened dark Rust/WebView2 uninstall error handling and added a remote GitHub themes.json catalog with offline fallback.",
      ],
    ],
    sections: [
      {
        id: "features",
        icon: "sparkle",
        title: "New Features",
        items: [
          [
            "Backup & Restore (.zip)",
            "New Rust backup module (backup.rs) exports validated .zip archives with settings.json, library.json, avatars, and optional artwork, and safely restores them with path-traversal protection.",
          ],
          [
            "Playtime Stats",
            "Live library count, total tracked playtime, and most-played game summary inside Settings › System › Playtime Stats.",
          ],
          [
            "Themes Catalog (GitHub JSON)",
            "Supports fetching theme metadata from docs/themes.json on GitHub with seamless fallback to the built-in PS1–PS5 designs when offline.",
          ],
          [
            "Quick Update Check",
            "Check for new GitHub Releases immediately from Settings › System › Backup & Restore.",
          ],
        ],
      },
      {
        id: "improvements",
        icon: "wrench",
        title: "Improvements & Fixes",
        items: [
          [
            "Installer & Uninstaller Resilience",
            "Added proper error handling and status reporting inside the Rust/WebView2 uninstaller UI so failed removals never report false success.",
          ],
          [
            "Verified Controller & Renderer Suites",
            "Passed all 15 JavaScript unit tests and native C# PadLayoutTests controller checks.",
          ],
        ],
      },
    ],
  },
  "1.0.1": {
    from: "1.0.0",
    summary: [
      [
        "Refreshed App & UI Icons",
        "Transparent floating K mark inside the titlebar and rounded Squircle badge for desktop and taskbar.",
      ],
      [
        "Transparent Integrated Titlebar",
        "Seamless top drag bar with the launcher icon, subtle KYZE badge, and clean spacing above the navigation tabs.",
      ],
      [
        "Home Hub & Launch Fixes",
        "Enabled game descriptions under the logo, fixed Explore news crashes, and stopped the launch cover from blocking shader loaders.",
      ],
    ],
    sections: [
      {
        id: "highlights",
        icon: "sparkle",
        title: "Highlights",
        items: [
          [
            "Hybrid Transparent & Squircle Icons",
            "Replaced the square-background icon with a transparent floating K mark for the UI, docs, and 32×32 icon, and a rounded Squircle badge with a subtle glass rim for the desktop, taskbar, and installer.",
          ],
          [
            "Transparent Integrated Titlebar",
            "Redesigned the top drag strip to blend seamlessly with the wallpaper, showing the launcher icon on the left, a subtle KYZE label, and clean spacing above the focused Games tab.",
          ],
          [
            "Game Descriptions on Home Hub",
            "Game descriptions now display directly beneath the logo with improved alignment and matching entrance animation.",
          ],
        ],
      },
      {
        id: "fixes",
        icon: "wrench",
        title: "Fixes",
        items: [
          [
            "What’s New & Explore News",
            "Fixed a crash when opening What’s New or rendering Explore news cards, and added full release notes for 1.0.1.",
          ],
          [
            "Cleaner Game Launching",
            "Stopped the Starting… cover overlay from staying forced always-on-top so game splash and shader-loading windows appear in front.",
          ],
          [
            "External Links in Settings › About",
            "Fixed Community and Developer links (GitHub, Website, X, TikTok) so they open properly in your default browser.",
          ],
        ],
      },
    ],
  },
  "1.0.0": {
    from: null,
    summary: [
      [
        "Initial Release by kyze",
        "First public release of PS5 Game Launcher maintained by kyze.",
      ],
      [
        "Unified Game Library",
        "Steam, Epic Games, Xbox / PC Game Pass, Ubisoft Connect and shortcut folders in one console-style interface.",
      ],
      [
        "Controller-First Experience",
        "Full gamepad navigation, in-game Quick Menu overlay, and customizable controller layouts.",
      ],
    ],
    sections: [
      {
        id: "highlights",
        icon: "sparkle",
        title: "Highlights",
        items: [
          [
            "Initial Release (1.0.0)",
            "Fresh start maintained by kyze with updated branding, icons, and GitHub Actions automated Windows releases.",
          ],
          [
            "Unified Library & Artwork",
            "Automatically detects Steam, Epic, Xbox, Ubisoft and shortcut-folder games and fetches artwork from Steam / SteamGridDB.",
          ],
          [
            "Quick Menu & Overlay",
            "Control audio, brightness, Bluetooth, media, notifications and Discord directly from a controller-friendly overlay.",
          ],
        ],
      },
    ],
  },
};

export function notesFor(version) {
  return NOTES[version] || null;
}

export function latestNotes(version) {
  if (version && NOTES[version]) return { version, notes: NOTES[version] };
  const keys = Object.keys(NOTES);
  return keys.length ? { version: keys[0], notes: NOTES[keys[0]] } : null;
}
