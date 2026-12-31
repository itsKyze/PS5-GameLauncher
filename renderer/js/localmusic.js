// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (c) 2026 Kyze — https://github.com/itsKyze/PS5-GameLauncher

// Local & USB Music player for the Quick Menu Music panel (PS5-style).
// Keeps playing in the background across launcher views and while gaming.

const api = () => window.api || {};

const MIME = {
  mp3: "audio/mpeg",
  mp2: "audio/mpeg",
  mp1: "audio/mpeg",
  flac: "audio/flac",
  wav: "audio/wav",
  m4a: "audio/mp4",
  m4b: "audio/mp4",
  m4p: "audio/mp4",
  mp4a: "audio/mp4",
  mp4: "audio/mp4",
  m4v: "audio/mp4",
  ogg: "audio/ogg",
  oga: "audio/ogg",
  opus: "audio/ogg; codecs=opus",
  spx: "audio/ogg",
  aac: "audio/aac",
  wma: "audio/x-ms-wma",
  webm: "audio/webm",
  weba: "audio/webm",
  mkv: "audio/x-matroska",
  mka: "audio/x-matroska",
  aiff: "audio/aiff",
  aif: "audio/aiff",
  aifc: "audio/aiff",
  amr: "audio/amr",
  "3gp": "audio/3gpp",
  "3g2": "audio/3gpp2",
  mov: "video/quicktime",
  avi: "video/x-msvideo",
  wmv: "video/x-ms-wmv",
  mid: "audio/midi",
  midi: "audio/midi",
};

const audio = new Audio();
audio.preload = "auto";
let blobUrl = null;

export const localMusic = {
  tracks: [],
  index: -1,
  sourceName: "",
  playing: false,
  current: null,
};

function revoke() {
  if (blobUrl) {
    URL.revokeObjectURL(blobUrl);
    blobUrl = null;
  }
}

export async function listSources() {
  if (!api().musicSources) return [];
  try {
    const res = await api().musicSources();
    return Array.isArray(res) ? res : [];
  } catch {
    return [];
  }
}

export async function listTracks(sourcePath) {
  if (!api().musicTracks) return [];
  try {
    const res = await api().musicTracks(sourcePath);
    return Array.isArray(res) ? res : [];
  } catch {
    return [];
  }
}

export async function playTrack(tracks, idx, sourceName = "") {
  if (!Array.isArray(tracks) || !tracks[idx]) return false;
  const track = tracks[idx];
  const bytes = api().musicAudio ? await api().musicAudio(track.path) : null;
  if (!bytes) return false;

  revoke();
  const mime = MIME[track.ext] || "audio/mpeg";
  blobUrl = URL.createObjectURL(new Blob([bytes], { type: mime }));
  audio.src = blobUrl;

  localMusic.tracks = tracks;
  localMusic.index = idx;
  localMusic.sourceName = sourceName;
  localMusic.current = track;

  try {
    await audio.play();
    localMusic.playing = true;
    return true;
  } catch {
    localMusic.playing = false;
    return false;
  }
}

export function toggleLocalPlay() {
  if (!localMusic.current) return false;
  if (audio.paused) {
    audio.play().catch(() => {});
    localMusic.playing = true;
  } else {
    audio.pause();
    localMusic.playing = false;
  }
  return localMusic.playing;
}

export function stopLocalMusic() {
  audio.pause();
  audio.src = "";
  revoke();
  localMusic.playing = false;
  localMusic.current = null;
  localMusic.index = -1;
}

export async function nextLocalTrack() {
  if (!localMusic.tracks.length) return false;
  const next = (localMusic.index + 1) % localMusic.tracks.length;
  return playTrack(localMusic.tracks, next, localMusic.sourceName);
}

export async function prevLocalTrack() {
  if (!localMusic.tracks.length) return false;
  const prev =
    (localMusic.index - 1 + localMusic.tracks.length) %
    localMusic.tracks.length;
  return playTrack(localMusic.tracks, prev, localMusic.sourceName);
}

audio.addEventListener("ended", () => {
  if (localMusic.tracks.length > 1) nextLocalTrack();
  else localMusic.playing = false;
});
audio.addEventListener("pause", () => {
  localMusic.playing = false;
});
audio.addEventListener("play", () => {
  localMusic.playing = true;
});

// ---------------------------------------------------------------------------
// Authentic PS5-style Music Sources & Tracklist Modal (matches PS5 Control Center)
// ---------------------------------------------------------------------------
const SVG_NOTE =
  '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M12 3v10.55A4 4 0 1 0 14 17V7h4V3h-6z"/></svg>';
const SVG_NOTE_PLAY =
  '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M12 3v9.28a4 4 0 1 0 2 3.47V7h4V3h-6zm-2 15a2 2 0 1 1 0-4 2 2 0 0 1 0 4zm6-5v6l5-3-5-3z"/></svg>';
const SVG_USB =
  '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">' +
  '<path d="M7.5 3.5h8.5v2.2H9.2v7.6a2.8 2.8 0 1 1-1.7-2.58V3.5zm8.5 3.7v4.1a2.7 2.7 0 0 1-1.7-.6V7.2H16z"/>' +
  '<rect x="10.8" y="13.5" width="7.2" height="5.2" rx="1"/>' +
  '<path d="M18.6 14.5h2.6a.6.6 0 0 1 .6.6v2a.6.6 0 0 1-.6.6h-2.6v-3.2zm.9.95v.45h1v-.45h-1zm0 .9v.45h1v-.45h-1z"/>' +
  '</svg>';
const SVG_FOLDER =
  '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M10 4H4a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-8l-2-2zm5 6v5.28a2 2 0 1 1-1-1.73V10h4v1.5h-3z"/></svg>';
const SVG_SPOTIFY =
  '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zm4.58 14.42a.62.62 0 0 1-.86.21c-2.36-1.44-5.33-1.77-8.83-.97a.62.62 0 1 1-.28-1.22c3.83-.87 7.11-.5 9.76 1.12a.62.62 0 0 1 .21.86zm1.22-2.72a.78.78 0 0 1-1.07.26c-2.7-1.66-6.82-2.14-10.01-1.17a.78.78 0 1 1-.45-1.49c3.65-1.11 8.19-.57 11.27 1.33a.78.78 0 0 1 .26 1.07zm.1-2.83C14.67 8.95 9.33 8.77 6.24 9.71a.93.93 0 1 1-.54-1.79c3.55-1.08 9.45-.87 13.17 1.34a.93.93 0 0 1-.97 1.61z"/></svg>';

const SVG_HEART =
  '<svg viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M12 21.35l-1.45-1.32C5.4 15.36 2 12.28 2 8.5 2 5.42 4.42 3 7.5 3c1.74 0 3.41.81 4.5 2.09C13.09 3.81 14.76 3 16.5 3 19.58 3 22 5.42 22 8.5c0 3.78-3.4 6.86-8.55 11.54L12 21.35z"/></svg>';
const LIKED_KEY = "ps5gl_liked_tracks_v1";

function loadLiked() {
  try {
    const raw = localStorage.getItem(LIKED_KEY);
    const list = raw ? JSON.parse(raw) : [];
    return Array.isArray(list) ? list : [];
  } catch {
    return [];
  }
}

function saveLiked(list) {
  try {
    localStorage.setItem(LIKED_KEY, JSON.stringify(list));
  } catch {
    // ignore quota/private storage errors
  }
}

function isLiked(path) {
  return loadLiked().some((t) => t.path === path);
}

function toggleLiked(track) {
  const list = loadLiked();
  const idx = list.findIndex((t) => t.path === track.path);
  if (idx >= 0) list.splice(idx, 1);
  else list.unshift(track);
  saveLiked(list);
  return idx < 0;
}

function el(tag, cls, text) {
  const n = document.createElement(tag);
  if (cls) n.className = cls;
  if (text !== undefined) n.textContent = text;
  return n;
}

export async function openMusicBrowser({
  openExternal,
  notify,
  glyphFn,
  optionsMenuFn,
  sfxFn,
} = {}) {
  // Close any previously open music browser
  document.querySelector(".ps5-music-backdrop")?.remove();

  const playSfx = (name) => {
    try {
      if (sfxFn && typeof sfxFn[name] === "function") sfxFn[name]();
    } catch {
      // ignore audio errors
    }
  };

  // Transparent click-catcher so the real Quick Menu dock stays visible underneath
  const backdrop = el("div", "ps5-music-backdrop");
  const shell = el("div", "ps5-music-shell");
  const card = el("div", "ps5-music-card qm-panel");
  card.setAttribute("role", "dialog");
  card.setAttribute("aria-modal", "true");
  card.setAttribute("aria-label", "Music");

  const hintBar = el("div", "ps5-music-hint-bar");
  const optionsBtn = el("button", "ps5-music-opt-hint");
  optionsBtn.type = "button";
  if (typeof glyphFn === "function") {
    optionsBtn.innerHTML = `${glyphFn("options")} <span>Options</span>`;
  } else {
    optionsBtn.textContent = "≡ Options";
  }
  hintBar.appendChild(optionsBtn);

  shell.append(card, hintBar);
  backdrop.appendChild(shell);
  document.body.appendChild(backdrop);
  // Hide the underlying Quick Menu card & hints so there is zero double-card overlap
  document.body.classList.add("ps5-music-open");

  let mode = "sources"; // "sources" | "tracks"
  let activeSource = null;
  let focusIdx = 0;
  let rows = [];
  let trackData = [];
  let menuOpen = false;
  let ignoreHoverUntil = 0;
  let lastAction = { name: "", at: 0 };

  const close = () => {
    playSfx("back");
    document.body.classList.remove("ps5-music-open");
    delete window.__ps5MusicHandleAction;
    window.removeEventListener("keydown", onKey, true);
    backdrop.remove();
  };

  const scrollRowIntoView = (row) => {
    if (!row || !card) return;
    const cRect = card.getBoundingClientRect();
    const rRect = row.getBoundingClientRect();
    const pad = 12;
    if (rRect.top < cRect.top + pad) {
      card.scrollTop -= cRect.top + pad - rRect.top;
    } else if (rRect.bottom > cRect.bottom - pad) {
      card.scrollTop += rRect.bottom - (cRect.bottom - pad);
    }
  };

  const applyFocus = (fromKey = false) => {
    rows.forEach((r, i) => {
      const focused = i === focusIdx;
      r.classList.toggle("focused", focused);
      r.classList.toggle("is-focused", focused);
      if (mode === "tracks") {
        const ico = r.querySelector(".ps5-track-ico");
        const isPlaying = r.classList.contains("is-playing");
        if (ico) ico.innerHTML = focused || isPlaying ? SVG_NOTE_PLAY : SVG_NOTE;
      }
    });
    if (fromKey && rows[focusIdx]) {
      ignoreHoverUntil = performance.now() + 260;
      scrollRowIntoView(rows[focusIdx]);
    }
  };

  const openOptionsMenu = async ({ anchor = null, at = null } = {}) => {
    if (menuOpen) return;
    const items = [];
    if (mode === "tracks" && trackData[focusIdx]) {
      const tr = trackData[focusIdx];
      const liked = isLiked(tr.path);
      items.push({
        id: "toggle-like",
        icon: "heart",
        label: liked ? "Remove from Liked Songs" : "Add to Liked Songs",
      });
      items.push({ id: "back-sources", icon: "music", label: "Music Sources" });
    } else {
      items.push({ id: "refresh", icon: "refresh", label: "Refresh USB & Folders" });
      items.push({ id: "liked", icon: "music", label: "Liked Songs" });
    }
    if (localMusic.current) {
      items.push({
        id: "play-toggle",
        icon: localMusic.playing ? "pause" : "play",
        label: localMusic.playing ? "Pause" : "Resume",
      });
      items.push({ id: "stop", icon: "stop", label: "Stop Music" });
    }
    items.push({ id: "close", icon: "close", label: "Close" });

    if (typeof optionsMenuFn !== "function") return;
    menuOpen = true;
    let choice = null;
    try {
      choice = await optionsMenuFn({
        items,
        anchor: at ? null : anchor || optionsBtn,
        at,
        side: "right",
      });
    } finally {
      menuOpen = false;
    }
    if (!choice) return;
    if (choice === "toggle-like" && trackData[focusIdx]) {
      toggleLiked(trackData[focusIdx]);
      await renderTracks(activeSource);
    } else if (choice === "back-sources") {
      await renderSources();
    } else if (choice === "refresh") {
      await renderSources();
    } else if (choice === "liked") {
      await renderTracks({ name: "Liked Songs", isLikedList: true });
    } else if (choice === "play-toggle") {
      toggleLocalPlay();
      if (mode === "sources") await renderSources();
      else await renderTracks(activeSource);
    } else if (choice === "stop") {
      stopLocalMusic();
      if (mode === "sources") await renderSources();
      else await renderTracks(activeSource);
    } else if (choice === "close") {
      close();
    }
  };

  optionsBtn.addEventListener("click", (e) => {
    e.stopPropagation();
    openOptionsMenu({ anchor: optionsBtn });
  });

  const handleAction = (action) => {
    if (menuOpen) return false;
    const now = performance.now();
    if (lastAction.name === action && now - lastAction.at < 35) return true;
    lastAction = { name: action, at: now };

    if (action === "options") {
      openOptionsMenu({ anchor: rows[focusIdx] || optionsBtn });
      return true;
    }
    if (action === "back") {
      if (mode === "tracks") {
        playSfx("back");
        renderSources();
      } else {
        close();
      }
      return true;
    }
    if (action === "down" && rows.length) {
      if (focusIdx < rows.length - 1) {
        focusIdx += 1;
        playSfx("move");
        applyFocus(true);
      } else {
        playSfx("bump");
      }
    } else if (action === "up" && rows.length) {
      if (focusIdx > 0) {
        focusIdx -= 1;
        playSfx("move");
        applyFocus(true);
      } else {
        playSfx("bump");
      }
    } else if (action === "confirm" && rows[focusIdx]) {
      playSfx("ok");
      rows[focusIdx].click();
    } else {
      playSfx("bump");
    }
    return true;
  };
  window.__ps5MusicHandleAction = handleAction;

  const renderSources = async () => {
    mode = "sources";
    activeSource = null;
    trackData = [];
    card.innerHTML = "";
    const head = el("div", "ps5-music-head qp-head");
    head.appendChild(el("div", "ps5-music-title", "Music"));
    card.appendChild(head);

    const body = el("div", "ps5-music-body qp-rows");
    card.appendChild(body);
    rows = [];

    const addRow = (opts) => {
      const btn = el("button", `ps5-music-row qp-row fx${opts.active ? " is-playing" : ""}`);
      btn.type = "button";
      const ico = el("span", `ps5-music-ico ${opts.icoClass || ""}`);
      ico.innerHTML = opts.svg;
      const copy = el("span", "ps5-music-copy");
      copy.appendChild(el("strong", "qp-label", opts.title));
      if (opts.sub) copy.appendChild(el("small", "qp-sub", opts.sub));
      btn.append(ico, copy);
      if (opts.right) btn.appendChild(el("span", "ps5-music-right", opts.right));
      const idx = rows.length;
      btn.addEventListener("mousemove", () => {
        if (performance.now() < ignoreHoverUntil) return;
        if (focusIdx !== idx) {
          focusIdx = idx;
          playSfx("move");
          applyFocus(false);
        }
      });
      btn.addEventListener("click", (e) => {
        e.stopPropagation();
        opts.run();
      });
      rows.push(btn);
      body.appendChild(btn);
    };

    if (localMusic.current) {
      body.appendChild(el("div", "ps5-music-sec", "Now playing"));
      addRow({
        icoClass: "ico-playing",
        svg: localMusic.playing ? SVG_NOTE_PLAY : SVG_NOTE,
        title: localMusic.current.title,
        sub: `${localMusic.current.artist} · ${localMusic.playing ? "Playing" : "Paused"}`,
        right: localMusic.playing ? "Pause" : "Resume",
        active: true,
        run: () => {
          toggleLocalPlay();
          renderSources();
        },
      });
    }

    const liked = loadLiked();
    body.appendChild(el("div", "ps5-music-sec", "Your library"));
    addRow({
      icoClass: "ico-liked",
      svg: SVG_HEART,
      title: "Liked Songs",
      sub: liked.length ? `${liked.length} ${liked.length === 1 ? "track" : "tracks"}` : "",
      run: () =>
        renderTracks({
          name: "Liked Songs",
          isLikedList: true,
        }),
    });

    body.appendChild(el("div", "ps5-music-sec", "Music sources"));
    addRow({
      icoClass: "ico-spotify",
      svg: SVG_SPOTIFY,
      title: "Spotify",
      right: "Open",
      run: () => {
        if (openExternal) openExternal("https://open.spotify.com");
      },
    });

    const sources = await listSources();
    for (const s of sources) {
      addRow({
        icoClass: s.kind === "usb" ? "ico-usb" : "ico-folder",
        svg: s.kind === "usb" ? SVG_USB : SVG_FOLDER,
        title: s.name,
        sub: `${s.count} ${s.count === 1 ? "track" : "tracks"}`,
        run: () => renderTracks(s),
      });
    }

    focusIdx = 0;
    applyFocus();
  };

  const renderTracks = async (source) => {
    mode = "tracks";
    activeSource = source;
    card.innerHTML = "";
    const head = el("div", "ps5-music-head qp-head is-tracks");
    head.appendChild(el("div", "ps5-music-title", "Music"));
    head.appendChild(el("div", "ps5-music-sub", source.name));
    card.appendChild(head);

    const body = el("div", "ps5-music-body qp-rows is-tracks");
    card.appendChild(body);
    rows = [];

    const tracks = source.isLikedList ? loadLiked() : await listTracks(source.path);
    trackData = tracks;
    if (!tracks.length) {
      body.appendChild(
        el(
          "div",
          "ps5-music-empty",
          source.isLikedList
            ? "No liked tracks yet. Open My Music or a USB drive and click the heart icon on any song."
            : `No playable audio or media files found in ${source.name}.`
        )
      );
    } else {
      tracks.forEach((tr, i) => {
        const isNow = localMusic.current && localMusic.current.path === tr.path;
        const liked = isLiked(tr.path);
        const btn = el("button", `ps5-track-row qp-row fx${isNow ? " is-playing" : ""}`);
        btn.type = "button";
        const ico = el("span", "ps5-track-ico");
        ico.innerHTML = isNow ? SVG_NOTE_PLAY : SVG_NOTE;
        const copy = el("span", "ps5-music-copy");
        copy.appendChild(el("strong", "qp-label", tr.title));
        copy.appendChild(el("small", "qp-sub", tr.artist));
        const heart = el("span", `ps5-track-heart${liked ? " is-liked" : ""}`);
        heart.innerHTML = SVG_HEART;
        heart.title = liked ? "Remove from Liked Songs" : "Add to Liked Songs";
        heart.addEventListener("click", (e) => {
          e.stopPropagation();
          const nowLiked = toggleLiked(tr);
          heart.classList.toggle("is-liked", nowLiked);
          if (source.isLikedList) renderTracks(source);
        });
        btn.append(ico, copy, heart);
        btn.addEventListener("mousemove", () => {
          if (performance.now() < ignoreHoverUntil) return;
          if (focusIdx !== i) {
            focusIdx = i;
            playSfx("move");
            applyFocus(false);
          }
        });
        btn.addEventListener("click", async (e) => {
          e.stopPropagation();
          const ok = await playTrack(tracks, i, source.name);
          if (notify) {
            notify(ok ? `Playing: ${tr.title}` : `Can't play: ${tr.title}`);
          }
          renderTracks(source);
        });
        rows.push(btn);
        body.appendChild(btn);
      });
    }

    focusIdx = 0;
    applyFocus();
  };

  const onKey = (e) => {
    if (menuOpen) return;
    const k = e.key;
    if (k === "Escape" || k === "Backspace") {
      e.preventDefault();
      e.stopPropagation();
      handleAction("back");
    } else if (k === "o" || k === "O" || k === "ContextMenu") {
      e.preventDefault();
      e.stopPropagation();
      handleAction("options");
    } else if (k === "ArrowDown") {
      e.preventDefault();
      e.stopPropagation();
      handleAction("down");
    } else if (k === "ArrowUp") {
      e.preventDefault();
      e.stopPropagation();
      handleAction("up");
    } else if (k === "Enter" || k === " ") {
      e.preventDefault();
      e.stopPropagation();
      handleAction("confirm");
    } else if (
      k === "ArrowLeft" ||
      k === "ArrowRight" ||
      k === "Tab" ||
      k === "Home" ||
      k === "End" ||
      k === "PageUp" ||
      k === "PageDown"
    ) {
      e.preventDefault();
      e.stopPropagation();
    }
  };

  // Native PS5 optionsMenu on right-click at cursor position
  backdrop.addEventListener("contextmenu", (e) => {
    e.preventDefault();
    e.stopPropagation();
    if (menuOpen) return;
    const rowEl = e.target.closest?.(".ps5-music-row, .ps5-track-row");
    if (rowEl) {
      const idx = rows.indexOf(rowEl);
      if (idx >= 0) {
        focusIdx = idx;
        applyFocus();
      }
    }
    openOptionsMenu({ at: { x: e.clientX, y: e.clientY } });
  });

  backdrop.addEventListener("wheel", (e) => e.stopPropagation(), { passive: true });
  backdrop.addEventListener("mousedown", (e) => e.stopPropagation());
  backdrop.addEventListener("pointerdown", (e) => e.stopPropagation());
  backdrop.addEventListener("click", (e) => {
    e.stopPropagation();
    if (e.target === backdrop && !menuOpen) close();
  });
  window.addEventListener("keydown", onKey, true);
  await renderSources();
}
