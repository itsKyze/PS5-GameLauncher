// PS5 Game Launcher — Setup UI (browser preview + Rust/WebView2 IPC)
(() => {
  const bridge = window.__PS5_INSTALLER__ || null;
  let step = 0;
  let installing = false;

  const pages = Array.from(document.querySelectorAll(".page"));
  const railSteps = Array.from(document.querySelectorAll(".step"));
  const btnBack = document.getElementById("btn-back");
  const btnNext = document.getElementById("btn-next");
  const btnCancel = document.getElementById("btn-cancel");
  const btnBrowse = document.getElementById("btn-browse");
  const btnMin = document.getElementById("btn-min");
  const btnClose = document.getElementById("btn-close");
  const quitModal = document.getElementById("quit-modal");
  const quitNo = document.getElementById("quit-no");
  const quitYes = document.getElementById("quit-yes");
  const modeLabel = document.getElementById("mode-label");
  const installPath = document.getElementById("install-path");
  const progressFill = document.getElementById("progress-fill");
  const installPct = document.getElementById("install-pct");
  const installFile = document.getElementById("install-file");
  const installStatus = document.getElementById("install-status");
  const installLog = document.getElementById("install-log");
  const btnLogToggle = document.getElementById("btn-log-toggle");
  const logArrow = document.getElementById("log-arrow");

  if (bridge && modeLabel) modeLabel.textContent = "Native Rust Installer";

  // Populate live system values injected by the Rust installer (window.__PS5_INIT__)
  const initData = window.__PS5_INIT__ || null;
  const isUninstall = Boolean(initData && initData.mode === "uninstall");
  if (initData) {
    if (initData.version) {
      const vp = document.getElementById("ver-pill");
      const dv = document.getElementById("done-ver");
      if (vp) vp.textContent = `v${initData.version}`;
      if (dv) dv.textContent = `v${initData.version}`;
    }
    if (initData.installDir) {
      installPath.value = initData.installDir;
    }
    if (initData.extrasInstalled) {
      for (const key of ["hidhide", "viiper", "obs", "ytdlp"]) {
        const installed = Boolean(initData.extrasInstalled[key]);
        const card = document.querySelector(`.extra-card[data-extra="${key}"]`);
        const chk = document.getElementById(`extra-${key}`);
        const badge = card ? card.querySelector(".extra-badge") : null;
        if (card && chk && badge) {
          card.classList.toggle("is-installed", installed);
          chk.disabled = installed;
          if (installed) {
            chk.checked = false;
            badge.textContent = "Installed";
            badge.classList.add("badge-done");
          } else if (badge.classList.contains("badge-done")) {
            badge.classList.remove("badge-done");
            badge.textContent = key === "hidhide" || key === "viiper" ? "Driver" : "Optional";
          }
        }
      }
    }
  }

  // Enable real frameless window dragging in WebView2
  const dragBar = document.querySelector("[data-drag-region]");
  if (dragBar && bridge && bridge.drag) {
    dragBar.addEventListener("mousedown", (e) => {
      if (e.button === 0 && !e.target.closest("button, a, input")) {
        bridge.drag();
      }
    });
  }

  function render() {
    pages.forEach((p, i) => p.classList.toggle("is-active", i === step));
    railSteps.forEach((s, i) => {
      s.classList.toggle("is-active", i === step);
      s.classList.toggle("is-done", i < step);
    });

    if (isUninstall) {
      btnBack.hidden = true;
      btnCancel.hidden = step === 4;
      btnCancel.disabled = installing;
      if (step === 0) {
        btnNext.textContent = "Uninstall";
        btnNext.disabled = false;
      } else if (step === 3) {
        btnNext.textContent = "Removing...";
        btnNext.disabled = true;
      } else if (step === 4) {
        btnNext.textContent = "Close";
        btnNext.disabled = false;
      }
      return;
    }

    btnBack.hidden = step === 0 || step >= 3;
    btnCancel.hidden = step === 4;
    btnCancel.disabled = installing;

    if (step === 0) btnNext.textContent = "Get Started";
    else if (step === 1) btnNext.textContent = "Next";
    else if (step === 2) btnNext.textContent = "Install";
    else if (step === 3) {
      btnNext.textContent = "Installing...";
      btnNext.disabled = true;
    } else if (step === 4) {
      btnNext.textContent = "Finish";
      btnNext.disabled = false;
    }

    if (step !== 3) btnNext.disabled = false;
  }

  // Configure matching sleek Uninstall view using the exact same PS5 x PS3 XMB UI
  if (isUninstall) {
    if (modeLabel) modeLabel.textContent = "Uninstaller";
    const railLbl = document.querySelector(".rail-label");
    if (railLbl) railLbl.textContent = "Uninstall";
    // Show only 3 clean steps: Confirm -> Remove -> Done
    railSteps[0].querySelector(".step-text").textContent = "Confirm";
    railSteps[1].hidden = true;
    railSteps[2].hidden = true;
    railSteps[3].querySelector(".step-num").textContent = "2";
    railSteps[3].querySelector(".step-text").textContent = "Remove";
    railSteps[4].querySelector(".step-num").textContent = "3";
    railSteps[4].querySelector(".step-text").textContent = "Done";

    const p0 = pages[0];
    p0.querySelector(".kicker").textContent = "Remove Application";
    p0.querySelector("h1").textContent = "Uninstall PS5 Game Launcher";
    p0.querySelector(".lead").textContent =
      "This will remove the launcher executable, shortcuts, and uninstall entry from your computer.";
    p0.querySelector(".feature-strip").innerHTML = `
      <div class="feat-card"><strong>Data Preserved</strong><span>Your library, artwork, and settings in <code>%APPDATA%</code> remain completely safe.</span></div>
      <div class="feat-card"><strong>Clean Removal</strong><span>Removes installed binaries, shortcuts, and registry entries only.</span></div>
      <div class="feat-card"><strong>Reinstall Anytime</strong><span>Download the latest build again whenever you want to return.</span></div>
    `;

    const p3 = pages[3];
    p3.querySelector(".kicker").textContent = "Removing";
    p3.querySelector("h1").textContent = "Removing PS5 Game Launcher";

    const p4 = pages[4];
    p4.querySelector("h1").textContent = "Removed successfully.";
    p4.querySelector(".lead").innerHTML =
      "PS5 Game Launcher has been removed. Your settings and library in <code>%APPDATA%</code> remain safe.";
    const doneLaunch = p4.querySelector(".done-launch");
    if (doneLaunch) doneLaunch.hidden = true;
  }

  function appendLog(line) {
    installLog.textContent += `${line}\n`;
    installLog.scrollTop = installLog.scrollHeight;
  }

  function runPreviewInstall() {
    installing = true;
    installLog.textContent = "";
    const tasks = [
      [8, "Closing running launcher instances...", "taskkill /IM PS5 Game Launcher.exe"],
      [22, "Extracting PS5 Game Launcher.exe...", "Extract: PS5 Game Launcher.exe (7.9 MB)"],
      [40, "Extracting syshelper.exe & native libraries...", "Extract: syshelper.exe, Concentus.dll, libVIIPER.dll"],
      [58, "Installing icon & PS5 assets...", "Extract: icons\\icon.ico, ps5assets\\*"],
      [74, "Creating shortcuts...", "Shortcut: Desktop & Start Menu"],
      [88, "Registering uninstall entry...", "HKCU\\...\\Uninstall\\PS5GameLauncher"],
      [100, "Installation complete.", "Done — settings in %APPDATA% preserved."],
    ];
    const extras = [];
    if (document.getElementById("extra-hidhide").checked) extras.push("HidHide");
    if (document.getElementById("extra-viiper").checked) extras.push("VIIPER");
    if (document.getElementById("extra-obs").checked) extras.push("OBS Studio");
    if (extras.length) {
      tasks.splice(tasks.length - 1, 0, [94, `Installing extras: ${extras.join(", ")}...`, `deps.ps1: ${extras.join(", ")}`]);
    }

    let idx = 0;
    const tick = () => {
      const [pct, label, log] = tasks[idx];
      progressFill.style.width = `${pct}%`;
      installPct.textContent = `${pct}%`;
      installFile.textContent = label;
      installStatus.textContent = pct === 100 ? "Finished installing PS5 Game Launcher." : "Please wait while files are installed...";
      appendLog(`[${String(pct).padStart(3, " ")}%] ${log}`);
      idx++;
      if (idx < tasks.length) {
        setTimeout(tick, 420);
      } else {
        installing = false;
        setTimeout(() => {
          step = 4;
          render();
        }, 420);
      }
    };
    tick();
  }

  async function startInstall() {
    step = 3;
    render();
    const opts = {
      dir: installPath.value.trim(),
      desktopShortcut: document.getElementById("opt-desktop").checked,
      startMenuShortcut: document.getElementById("opt-startmenu").checked,
      extras: {
        hidhide: document.getElementById("extra-hidhide").checked,
        viiper: document.getElementById("extra-viiper").checked,
        obs: document.getElementById("extra-obs").checked,
        ytdlp: document.getElementById("extra-ytdlp").checked,
      },
    };
    if (bridge && bridge.install) {
      try {
        await bridge.install(opts, (p) => {
          progressFill.style.width = `${p.percent}%`;
          installPct.textContent = `${p.percent}%`;
          installFile.textContent = p.message;
          appendLog(p.log || p.message);
        });
        step = 4;
        render();
      } catch (err) {
        installStatus.textContent = `Installation failed: ${err}`;
        installing = false;
        btnCancel.disabled = false;
      }
      return;
    }
    runPreviewInstall();
  }

  async function startUninstall() {
    step = 3;
    installing = true;
    installLog.textContent = "";
    installStatus.textContent = "Please wait while PS5 Game Launcher is removed...";
    render();
    try {
      if (bridge && bridge.uninstall) {
        await bridge.uninstall((p) => {
          progressFill.style.width = `${p.percent}%`;
          installPct.textContent = `${p.percent}%`;
          installFile.textContent = p.message;
          appendLog(p.log || p.message);
        });
      }
      installing = false;
      installStatus.textContent = "Removal complete.";
      step = 4;
      render();
    } catch (err) {
      installStatus.textContent = `Uninstall failed: ${err}`;
      appendLog(`[ERR] ${err}`);
      installing = false;
      btnCancel.disabled = false;
      render();
    }
  }

  btnNext.addEventListener("click", () => {
    if (isUninstall) {
      if (step === 0) startUninstall();
      else if (step === 4) {
        if (bridge && bridge.close) bridge.close();
        else window.close();
      }
      return;
    }
    if (step < 2) {
      step++;
      render();
    } else if (step === 2) {
      startInstall();
    } else if (step === 4) {
      if (bridge && bridge.finish) {
        bridge.finish({ launch: document.getElementById("opt-launch").checked });
      } else {
        window.close();
      }
    }
  });

  btnBack.addEventListener("click", () => {
    if (step > 0 && step < 3) {
      step--;
      render();
    }
  });

  btnBrowse.addEventListener("click", async () => {
    if (bridge && bridge.pickFolder) {
      const picked = await bridge.pickFolder(installPath.value);
      if (picked) installPath.value = picked;
    }
  });

  btnLogToggle.addEventListener("click", () => {
    const show = installLog.hidden;
    installLog.hidden = !show;
    logArrow.textContent = show ? "▴" : "▾";
    btnLogToggle.firstElementChild.textContent = show ? "Hide installation details" : "Show installation details";
  });

  const openQuit = () => {
    if (step === 4) {
      if (bridge && bridge.close) bridge.close();
      else window.close();
      return;
    }
    quitModal.hidden = false;
  };

  btnCancel.addEventListener("click", openQuit);
  btnClose.addEventListener("click", openQuit);
  btnMin.addEventListener("click", () => bridge && bridge.minimize && bridge.minimize());
  quitNo.addEventListener("click", () => { quitModal.hidden = true; });
  quitYes.addEventListener("click", () => {
    if (bridge && bridge.close) bridge.close();
    else {
      quitModal.hidden = true;
      step = 0;
      render();
    }
  });

  // Live PlayStation 3 XMB silk wave background (always smooth at 60fps)
  const canvas = document.getElementById("wave-canvas");
  const ctx = canvas.getContext("2d");
  let w = 0, h = 0;
  const resize = () => {
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const rect = canvas.getBoundingClientRect();
    w = Math.max(1, rect.width);
    h = Math.max(1, rect.height);
    canvas.width = Math.floor(w * dpr);
    canvas.height = Math.floor(h * dpr);
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  };
  resize();
  window.addEventListener("resize", resize);

  const ribbons = [
    { yBase: 0.56, amp: 0.085, freq: 1.5, speed: 0.45, phase: 0.0, thick: 0.19, alpha: 0.08 },
    { yBase: 0.62, amp: 0.072, freq: 1.9, speed: 0.34, phase: 1.8, thick: 0.15, alpha: 0.06 },
    { yBase: 0.68, amp: 0.058, freq: 1.3, speed: 0.28, phase: 3.3, thick: 0.12, alpha: 0.05 },
  ];

  const start = performance.now();
  const draw = (now) => {
    const t = (now - start) * 0.001;
    ctx.clearRect(0, 0, w, h);
    const stepX = Math.max(14, Math.floor(w / 56));
    for (const r of ribbons) {
      const top = [], bot = [];
      for (let x = -stepX; x <= w + stepX * 2; x += stepX) {
        const u = x / w;
        const cy = h * r.yBase + Math.sin(u * Math.PI * r.freq + t * r.speed + r.phase) * h * r.amp;
        const th = h * r.thick * (0.42 + 0.58 * (Math.cos(u * Math.PI + t * r.speed * 0.6 + r.phase) * 0.5 + 0.5)) * 0.5;
        top.push([x, cy - th]);
        bot.push([x, cy + th]);
      }
      ctx.beginPath();
      ctx.moveTo(top[0][0], top[0][1]);
      for (let i = 1; i < top.length; i++) ctx.lineTo(top[i][0], top[i][1]);
      for (let i = bot.length - 1; i >= 0; i--) ctx.lineTo(bot[i][0], bot[i][1]);
      ctx.closePath();
      const grad = ctx.createLinearGradient(0, h * 0.35, 0, h);
      grad.addColorStop(0, "rgba(255,255,255,0)");
      grad.addColorStop(0.5, `rgba(235,238,245,${r.alpha})`);
      grad.addColorStop(1, "rgba(255,255,255,0)");
      ctx.fillStyle = grad;
      ctx.fill();

      ctx.beginPath();
      ctx.moveTo(top[0][0], top[0][1]);
      for (let i = 1; i < top.length; i++) ctx.lineTo(top[i][0], top[i][1]);
      ctx.strokeStyle = `rgba(255,255,255,${r.alpha * 1.9})`;
      ctx.lineWidth = 1;
      ctx.stroke();
    }
    requestAnimationFrame(draw);
  };
  requestAnimationFrame(draw);

  render();

  // Signal Rust once the dark UI & first wave frame have painted (zero white flash on startup)
  if (bridge && bridge.ready) {
    requestAnimationFrame(() => requestAnimationFrame(() => bridge.ready()));
  }
})();
