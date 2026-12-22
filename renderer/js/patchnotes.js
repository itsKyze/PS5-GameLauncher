// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 Kyze — https://github.com/itsKyze/PS5-GameLauncher

// What changed in each version, for the full-screen What's New after an
// update (ui/whatsnew.js; app.js shows it once per version, after the cold
// boot, to someone who updated). Only versions with notes here get one.
// The text is English, translated like the rest of the interface (t()).

export const NOTES = {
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

export function latestNotes() {
  const keys = Object.keys(NOTES);
  return keys.length ? { version: keys[0], ...NOTES[keys[0]] } : null;
}
