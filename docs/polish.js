// PS5 Game Launcher — Production polish interactions (scroll-spy, progress bar,
// cursor-tracking specular spotlight, and smooth scroll-reveal animations).
(() => {
  const prefersReduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const topbar = document.querySelector(".topbar");
  const navLinks = Array.from(document.querySelectorAll(".topnav a[href^='#']"));
  const sections = navLinks
    .map((a) => document.querySelector(a.getAttribute("href")))
    .filter(Boolean);

  // Scroll-reactive navbar + top progress line
  let ticking = false;
  const updateScroll = () => {
    const y = window.scrollY || 0;
    const max = Math.max(1, document.documentElement.scrollHeight - window.innerHeight);
    const p = Math.min(1, Math.max(0, y / max));
    if (topbar) {
      topbar.classList.toggle("is-scrolled", y > 24);
      topbar.style.setProperty("--scroll-p", p.toFixed(4));
    }

    // Active section highlight (scroll-spy)
    let current = sections[0];
    const probe = y + window.innerHeight * 0.3;
    for (const sec of sections) {
      if (sec.offsetTop <= probe) current = sec;
    }
    if (current) {
      const id = `#${current.id}`;
      for (const a of navLinks) {
        a.classList.toggle("is-active", a.getAttribute("href") === id);
      }
    }
    ticking = false;
  };

  window.addEventListener(
    "scroll",
    () => {
      if (!ticking) {
        ticking = true;
        requestAnimationFrame(updateScroll);
      }
    },
    { passive: true }
  );
  updateScroll();

  // Cursor spotlight disabled per user preference for a calmer, distraction-free surface

  // Prevent browser ghost-dragging on all images & videos
  document.querySelectorAll("img, video").forEach((el) => {
    el.setAttribute("draggable", "false");
    el.addEventListener("dragstart", (e) => e.preventDefault());
  });

  // Sections render immediately visible with zero jump/flicker on page refresh

  // Authentic PlayStation 3 XMB Wave (silky layered monochrome sine ribbons)
  const stage = document.querySelector(".ambient-stage");
  if (stage) {
    const waveCanvas = document.createElement("canvas");
    waveCanvas.id = "xmb-wave-canvas";
    waveCanvas.setAttribute("aria-hidden", "true");
    waveCanvas.style.cssText =
      "position:absolute;inset:0;width:100%;height:100%;pointer-events:none;opacity:0.95;";
    stage.insertBefore(waveCanvas, stage.firstChild);

    const ctx = waveCanvas.getContext("2d");
    let w = 0;
    let h = 0;
    let dpr = 1;

    const resize = () => {
      dpr = Math.min(window.devicePixelRatio || 1, 2);
      w = window.innerWidth;
      h = window.innerHeight;
      waveCanvas.width = Math.max(1, Math.floor(w * dpr));
      waveCanvas.height = Math.max(1, Math.floor(h * dpr));
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    };
    resize();
    window.addEventListener("resize", resize, { passive: true });

    const ribbons = [
      { yBase: 0.44, amp: 0.088, freq: 1.55, speed: 0.48, phase: 0.0, thick: 0.17, alpha: 0.095 },
      { yBase: 0.49, amp: 0.075, freq: 1.95, speed: 0.38, phase: 1.6, thick: 0.14, alpha: 0.078 },
      { yBase: 0.54, amp: 0.065, freq: 1.28, speed: 0.30, phase: 3.1, thick: 0.12, alpha: 0.065 },
      { yBase: 0.41, amp: 0.098, freq: 1.12, speed: 0.24, phase: 4.4, thick: 0.20, alpha: 0.055 },
    ];

    // Authentic PS5 login-screen bokeh dust & starlight band (extracted from launcher-demo.mp4 / ps5particles.js)
    const BOKEH_PALETTES = {
      ps5: {
        left:  ["238,186,158", "244,214,186", "218,148,142", "255,232,216"],
        right: ["64,218,236",  "118,234,255", "188,244,255", "255,255,255"],
      },
      ps1: {
        left:  ["215,220,228", "180,188,200", "240,242,246"],
        right: ["230,234,240", "168,176,190", "255,255,255"],
      },
      ps2: {
        left:  ["54,126,214",  "96,158,236",  "180,214,255"],
        right: ["112,174,255", "186,218,255", "255,255,255"],
      },
      ps3: {
        left:  ["141,102,255", "178,148,255", "220,206,255"],
        right: ["196,170,255", "130,98,255",  "255,255,255"],
      },
      ps4: {
        left:  ["85,188,245",  "138,214,255", "205,238,255"],
        right: ["60,165,235",  "180,232,255", "255,255,255"],
      },
    };

    const ORB_COUNT = 135;
    const orbs = [];
    const spawnOrb = (initial = false) => {
      const side = Math.random(); // 0..1 across width (warm left -> cool cyan right)
      const isSoftBokeh = Math.random() < 0.24;
      const isRight = side > 0.44 + (Math.random() - 0.5) * 0.24;
      const yBias = Math.pow(Math.random(), 0.72); // denser near lower band
      return {
        x: initial ? side : Math.random(),
        // Lower-band arc matching PS5 Welcome Back: slightly higher on the left, sweeping down center-right
        y: 0.60 + yBias * 0.40 - (1 - side) * 0.08 + (Math.random() - 0.5) * 0.07,
        r: isSoftBokeh ? 7 + Math.random() * 14 : 1.1 + Math.random() * 2.8,
        soft: isSoftBokeh,
        isRight,
        ci: Math.floor(Math.random() * 4),
        vx: (Math.random() - 0.42) * 0.0085,
        vy: -(0.004 + Math.random() * 0.011),
        twinkleSpd: 0.9 + Math.random() * 2.2,
        twinkleOff: Math.random() * Math.PI * 2,
        baseA: isSoftBokeh ? 0.14 + Math.random() * 0.22 : 0.35 + Math.random() * 0.55,
      };
    };
    for (let i = 0; i < ORB_COUNT; i++) orbs.push(spawnOrb(true));

    const drawBokeh = (timeSec, dt, theme) => {
      const pal = BOKEH_PALETTES[theme] || BOKEH_PALETTES.ps5;
      ctx.save();
      ctx.globalCompositeOperation = "lighter";
      for (let i = 0; i < orbs.length; i++) {
        const o = orbs[i];
        o.x += o.vx * dt;
        o.y += o.vy * dt + Math.sin(timeSec * 0.7 + o.twinkleOff) * 0.002 * dt;
        if (o.y < 0.42 || o.x < -0.04 || o.x > 1.04) {
          orbs[i] = spawnOrb(false);
          orbs[i].y = 0.98 + Math.random() * 0.06;
          continue;
        }
        const px = o.x * w;
        const py = o.y * h;
        const tw = 0.62 + 0.38 * Math.sin(timeSec * o.twinkleSpd + o.twinkleOff);
        const fadeEdge = Math.min(1, Math.max(0, (o.y - 0.44) / 0.22));
        const a = o.baseA * tw * fadeEdge;
        if (a <= 0.01) continue;

        const list = o.isRight ? pal.right : pal.left;
        const rgb = list[o.ci % list.length];
        if (o.soft) {
          const g = ctx.createRadialGradient(px, py, 0, px, py, o.r);
          g.addColorStop(0, `rgba(${rgb}, ${a.toFixed(3)})`);
          g.addColorStop(0.55, `rgba(${rgb}, ${(a * 0.55).toFixed(3)})`);
          g.addColorStop(1, `rgba(${rgb}, 0)`);
          ctx.fillStyle = g;
          ctx.beginPath();
          ctx.arc(px, py, o.r, 0, Math.PI * 2);
          ctx.fill();
        } else {
          ctx.fillStyle = `rgba(${rgb}, ${a.toFixed(3)})`;
          ctx.beginPath();
          ctx.arc(px, py, o.r, 0, Math.PI * 2);
          ctx.fill();
        }
      }
      ctx.restore();
    };

    const THEME_RGB = {
      ps5: [235, 238, 245],
      ps1: [215, 220, 228],
      ps2: [54, 126, 214],
      ps3: [141, 102, 255],
      ps4: [85, 188, 245],
    };

    const renderWave = (timeSec) => {
      ctx.clearRect(0, 0, w, h);
      const theme = document.documentElement.dataset.theme || "ps5";
      const [tr, tg, tb] = THEME_RGB[theme] || THEME_RGB.ps5;

      // Subtle deep obsidian PS3 vertical gradient
      const bg = ctx.createLinearGradient(0, 0, 0, h);
      bg.addColorStop(0, "rgba(18, 20, 26, 0.35)");
      bg.addColorStop(0.5, "rgba(9, 10, 14, 0.15)");
      bg.addColorStop(1, "rgba(4, 5, 8, 0.45)");
      ctx.fillStyle = bg;
      ctx.fillRect(0, 0, w, h);

      const step = Math.max(16, Math.floor(w / 72));
      for (const r of ribbons) {
        const topPts = [];
        const botPts = [];
        const baseY = h * r.yBase;
        const ampPx = h * r.amp;
        const halfThick = h * r.thick * 0.5;

        for (let x = -step; x <= w + step * 2; x += step) {
          const u = x / w;
          const wave =
            Math.sin(u * Math.PI * r.freq + timeSec * r.speed + r.phase) * 0.65 +
            Math.sin(u * Math.PI * (r.freq * 0.55) - timeSec * (r.speed * 0.7) + r.phase * 1.4) * 0.35;
          const twist = Math.cos(u * Math.PI * 1.1 + timeSec * (r.speed * 0.6) + r.phase) * 0.48 + 0.52;
          const cy = baseY + wave * ampPx;
          const th = halfThick * (0.35 + twist * 0.95);
          topPts.push([x, cy - th]);
          botPts.push([x, cy + th]);
        }

        // Translucent silky ribbon fill tinted by active PS generation
        ctx.beginPath();
        ctx.moveTo(topPts[0][0], topPts[0][1]);
        for (let i = 1; i < topPts.length; i++) {
          const xc = (topPts[i - 1][0] + topPts[i][0]) * 0.5;
          const yc = (topPts[i - 1][1] + topPts[i][1]) * 0.5;
          ctx.quadraticCurveTo(topPts[i - 1][0], topPts[i - 1][1], xc, yc);
        }
        for (let i = botPts.length - 1; i >= 0; i--) {
          if (i === botPts.length - 1) ctx.lineTo(botPts[i][0], botPts[i][1]);
          else {
            const xc = (botPts[i + 1][0] + botPts[i][0]) * 0.5;
            const yc = (botPts[i + 1][1] + botPts[i][1]) * 0.5;
            ctx.quadraticCurveTo(botPts[i + 1][0], botPts[i + 1][1], xc, yc);
          }
        }
        ctx.closePath();

        const grad = ctx.createLinearGradient(0, baseY - ampPx - halfThick, 0, baseY + ampPx + halfThick);
        grad.addColorStop(0, `rgba(${tr}, ${tg}, ${tb}, 0)`);
        grad.addColorStop(0.28, `rgba(${tr}, ${tg}, ${tb}, ${r.alpha * 1.25})`);
        grad.addColorStop(0.55, `rgba(${tr}, ${tg}, ${tb}, ${r.alpha * 0.5})`);
        grad.addColorStop(1, `rgba(${tr}, ${tg}, ${tb}, 0)`);
        ctx.fillStyle = grad;
        ctx.fill();

        // Razor-thin specular crest highlight (signature PS3 XMB silk edge)
        ctx.beginPath();
        ctx.moveTo(topPts[0][0], topPts[0][1]);
        for (let i = 1; i < topPts.length; i++) {
          const xc = (topPts[i - 1][0] + topPts[i][0]) * 0.5;
          const yc = (topPts[i - 1][1] + topPts[i][1]) * 0.5;
          ctx.quadraticCurveTo(topPts[i - 1][0], topPts[i - 1][1], xc, yc);
        }
        ctx.strokeStyle = `rgba(${Math.min(255, tr + 55)}, ${Math.min(255, tg + 55)}, ${Math.min(255, tb + 55)}, ${r.alpha * 2.2})`;
        ctx.lineWidth = 1.1;
        ctx.stroke();
      }

      // Layer authentic PS5 bottom bokeh dust & starlight band right over the PS3 XMB Wave
      drawBokeh(timeSec, frameDt, theme);
    };

    // Always run the gentle PS3 XMB wave + PS5 bokeh particle loop smoothly
    const start = performance.now();
    let prev = start;
    let frameDt = 0.016;
    const loop = (now) => {
      frameDt = Math.min(0.05, Math.max(0.001, (now - prev) * 0.001));
      prev = now;
      renderWave((now - start) * 0.001);
      requestAnimationFrame(loop);
    };
    requestAnimationFrame(loop);
  }

  // Click-to-zoom Image Lightbox for showcase screenshots & media
  const zoomable = document.querySelectorAll(
    ".editorial-media img, .framed-proof img, .deck-screen.is-visible, .deck-screen"
  );
  if (zoomable.length) {
    const lb = document.createElement("div");
    lb.className = "img-lightbox";
    lb.setAttribute("role", "dialog");
    lb.setAttribute("aria-modal", "true");
    lb.setAttribute("aria-label", "Image preview");
    lb.innerHTML =
      '<button type="button" class="img-lightbox-close" aria-label="Close preview">&times;</button>' +
      '<img class="img-lightbox-img" alt="" />' +
      '<div class="img-lightbox-caption"></div>';
    document.body.appendChild(lb);

    const lbImg = lb.querySelector(".img-lightbox-img");
    const lbCap = lb.querySelector(".img-lightbox-caption");
    const lbClose = lb.querySelector(".img-lightbox-close");

    const openLb = (src, alt) => {
      if (!src) return;
      lbImg.src = src;
      lbImg.alt = alt || "";
      lbCap.textContent = alt || "";
      lbCap.style.display = alt ? "block" : "none";
      lb.classList.add("is-open");
      document.body.classList.add("has-video-lightbox");
    };

    const closeLb = () => {
      lb.classList.remove("is-open");
      document.body.classList.remove("has-video-lightbox");
    };

    for (const img of zoomable) {
      img.style.cursor = "zoom-in";
      img.addEventListener("click", (e) => {
        if (img.classList.contains("deck-screen") && !img.classList.contains("is-visible")) return;
        e.stopPropagation();
        openLb(img.currentSrc || img.src, img.alt || "");
      });
    }

    // Also allow clicking anywhere on the Interactive Explorer screen (except hotspot buttons)
    const deckWrap = document.querySelector(".deck-screen-wrap");
    if (deckWrap) {
      deckWrap.style.cursor = "zoom-in";
      deckWrap.addEventListener("click", (e) => {
        if (e.target.closest("button, a, .hotspot, .deck-hotspot")) return;
        const activeImg = deckWrap.querySelector(".deck-screen.is-visible") || deckWrap.querySelector(".deck-screen");
        if (activeImg) openLb(activeImg.currentSrc || activeImg.src, activeImg.alt || "");
      });
    }

    lbClose.addEventListener("click", closeLb);
    lb.addEventListener("click", (e) => {
      if (e.target === lb) closeLb();
    });
    document.addEventListener("keydown", (e) => {
      if (e.key === "Escape" && lb.classList.contains("is-open")) closeLb();
    });
  }
})();
