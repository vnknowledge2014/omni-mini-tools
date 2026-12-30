const RELEASE_TAG = "v0.1.0";
const REPO_BASE = "https://github.com/vnknowledge2014/omni-mini-tools/releases/download";
const INITIAL_LIMIT = 12;

const INSTALL_SNIPPETS = {
  "aarch64-apple-darwin": `curl -fsSL \\
  ${REPO_BASE}/${RELEASE_TAG}/omni-utility-${RELEASE_TAG}-aarch64-apple-darwin.tar.gz \\
  -o omni-utility.tar.gz
tar -xzf omni-utility.tar.gz
./omni-utility doctor --config configs/gap.toml`,
  "x86_64-apple-darwin": `curl -fsSL \\
  ${REPO_BASE}/${RELEASE_TAG}/omni-utility-${RELEASE_TAG}-x86_64-apple-darwin.tar.gz \\
  -o omni-utility.tar.gz
tar -xzf omni-utility.tar.gz
./omni-utility doctor --config configs/gap.toml`,
  "x86_64-unknown-linux-gnu": `curl -fsSL \\
  ${REPO_BASE}/${RELEASE_TAG}/omni-utility-${RELEASE_TAG}-x86_64-unknown-linux-gnu.tar.gz \\
  -o omni-utility.tar.gz
tar -xzf omni-utility.tar.gz
./omni-utility doctor --config configs/gap.toml`,
  "x86_64-pc-windows-msvc": `Invoke-WebRequest \`
  -Uri "${REPO_BASE}/${RELEASE_TAG}/omni-utility-${RELEASE_TAG}-x86_64-pc-windows-msvc.zip" \`
  -OutFile "omni-utility.zip"
Expand-Archive -Path "omni-utility.zip" -DestinationPath ".\\omni-utility"
.\\omni-utility\\omni-utility.exe doctor --config .\\omni-utility\\configs\\gap.toml`,
  nixos: `# Run directly with Nix Flakes (tarball URL for SHA-256 Git repo)
nix run "tarball+https://github.com/vnknowledge2014/omni-mini-tools/archive/refs/heads/main.tar.gz" \\
  -- doctor

# Or enable the NixOS service in flake.nix:
# inputs.omni-utility.url = "tarball+https://github.com/vnknowledge2014/omni-mini-tools/archive/refs/heads/main.tar.gz";
# imports = [ inputs.omni-utility.nixosModules.default ];
# services.omni-utility.enable = true;`,
};

const HERO_SNIPPETS = {
  cli: {
    code: `omni-utility doctor --config configs/gap.toml
omni-utility run word-counter \\
  --input '{"text":"zero cloud"}'`,
    tag: "stdout · T0 local · 0 network",
    out: `{ "ok": true, "words": 2, "chars": 10 }`,
  },
  graphql: {
    code: `query {
  word_counter(input: { text: "zero cloud" }) {
    ok
    result
  }
}`,
    tag: "GAP v2.2.0 · omni_utility_text · allow_fs = false",
    out: `{ "data": { "word_counter": { "ok": true } } }`,
  },
  mcp: {
    code: `{
  "name": "gap_query",
  "arguments": {
    "query": "{ word_counter(input: { text: \\"zero cloud\\" }) { ok result } }"
  }
}`,
    tag: "MCP stdio · Cedar read:all verified",
    out: `{ "isError": false, "words": 2 }`,
  },
  a2a: {
    code: `{
  "method": "SendMessage",
  "params": {
    "message": { "parts": [{ "text": "run word-counter {\\"text\\":\\"zero cloud\\"}" }] }
  }
}`,
    tag: "A2A profile · allow_fs = false",
    out: `{ "state": "TASK_STATE_COMPLETED", "words": 2 }`,
  },
};

const FILMS = {
  launch: {
    title: "Omni Utility — Launch Film",
    src: "./assets/omni-launch-film.mp4",
    poster: "./assets/omni-launch-poster.jpg",
  },
  demo: {
    title: "Omni Utility — 4-Chapter Feature Demo",
    src: "./assets/omni-feature-demo.mp4",
    poster: "./assets/omni-demo-poster.jpg",
  },
};

const FLAGSHIP_SLUGS = [
  "pro-qr-generator",
  "merge-pdf",
  "code-snapshot",
  "svg-to-png",
  "vietqr",
  "word-counter",
  "http-request",
  "hash-generator",
  "markdown-to-html",
  "regex-tester",
  "compress-pdf",
  "color-palette-generator",
];

const FLAGSHIP_BLURBS = {
  "pro-qr-generator": "Studio QR codes with 12 presets, 13 payload types, 9 dot styles, custom frames, and SVG/PNG/PDF/EPS export.",
  "merge-pdf": "Combine multiple PDF files in native Rust without uploading documents to external servers.",
  "code-snapshot": "Render syntax-highlighted source code into crisp PNG images for docs, slides, and release notes.",
  "svg-to-png": "Rasterize vector diagrams and icons at exact pixel dimensions with embedded Noto Sans fonts.",
  "vietqr": "Generate NAPAS-compatible VietQR bank transfer codes locally with amount and memo validation.",
  "word-counter": "Count Unicode words, characters, sentences, lines, and reading time across languages offline.",
  "http-request": "Isolated T1 network request guarded by EgressGuard SSRF checks and Cedar four-eyes approval.",
  "hash-generator": "Compute SHA-256, SHA-512, BLAKE3, and legacy checksums deterministically in pure Rust.",
  "markdown-to-html": "Convert Markdown documents to clean semantic HTML offline with zero third-party API calls.",
  "regex-tester": "Test regular expressions, inspect capture groups, and verify matches locally.",
  "compress-pdf": "Shrink PDF file size locally while keeping text and embedded vector structures intact.",
  "color-palette-generator": "Build balanced, contrast-checked color palettes and export tokens locally.",
};

function normalizeText(value) {
  return String(value || "")
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "")
    .toLowerCase()
    .trim();
}

function cleanCardDescription(slug, rawDesc) {
  if (FLAGSHIP_BLURBS[slug]) return FLAGSHIP_BLURBS[slug];
  const text = String(rawDesc || "");
  const trimmed = text.replace(
    /^[^.]+\([^)]+\) tool in Omni Utility by Infinite Agent Labs\.\s*/i,
    ""
  );
  return trimmed || text;
}

function wireTablistKeys(tabs, onSelect) {
  tabs.forEach((tab, index) => {
    tab.addEventListener("click", () => onSelect(tab));
    tab.addEventListener("keydown", (event) => {
      let nextIndex = -1;
      if (event.key === "ArrowRight") nextIndex = (index + 1) % tabs.length;
      else if (event.key === "ArrowLeft") nextIndex = (index - 1 + tabs.length) % tabs.length;
      else if (event.key === "Home") nextIndex = 0;
      else if (event.key === "End") nextIndex = tabs.length - 1;
      if (nextIndex >= 0) {
        event.preventDefault();
        const target = tabs[nextIndex];
        target.focus();
        onSelect(target);
      }
    });
  });
}

function setCopyButtonState(btn, label) {
  const span = btn.querySelector("span");
  if (span) span.textContent = label;
  else btn.textContent = label;
}

function formatTime(seconds) {
  const s = Math.max(0, Math.floor(seconds || 0));
  const m = Math.floor(s / 60);
  const rem = s % 60;
  return `${String(m).padStart(2, "0")}:${String(rem).padStart(2, "0")}`; /* taste-skill-ignore: video clock */
}

function attachDialogLightDismissFallback(dialog) {
  if ("closedBy" in HTMLDialogElement.prototype) return;
  const isOutside = (event) => {
    const rect = dialog.getBoundingClientRect();
    return (
      event.clientX < rect.left ||
      event.clientX > rect.right ||
      event.clientY < rect.top ||
      event.clientY > rect.bottom
    );
  };
  let pressedOutside = false;
  dialog.addEventListener("pointerdown", (event) => {
    pressedOutside = isOutside(event);
  });
  dialog.addEventListener("pointerup", (event) => {
    if (pressedOutside && isOutside(event)) {
      dialog.close();
    }
  });
}

/* Signature motion: header colour by chapter + reveals + Lenis/GSAP cinema expand + count-up */
function initMotion() {
  const prefersReduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const header = document.getElementById("site-header");
  const chapters = [...document.querySelectorAll(".chapter[data-chapter]")];

  if (header && chapters.length) {
    const syncHeaderTone = () => {
      const probeY = 48;
      let active = chapters[0];
      for (const section of chapters) {
        const rect = section.getBoundingClientRect();
        if (rect.top <= probeY && rect.bottom > probeY) {
          active = section;
          break;
        }
      }
      header.dataset.tone = active.dataset.chapter || "bg";
    };
    window.addEventListener("scroll", syncHeaderTone, { passive: true });
    window.addEventListener("resize", syncHeaderTone, { passive: true });
    syncHeaderTone();
  }

  const revealTargets = [...document.querySelectorAll(".reveal")];
  if (prefersReduced || !("IntersectionObserver" in window)) {
    revealTargets.forEach((el) => el.classList.add("is-in"));
    return;
  }

  document.documentElement.classList.add("has-motion");
  const observer = new IntersectionObserver(
    (entries) => {
      for (const entry of entries) {
        if (entry.isIntersecting) {
          entry.target.classList.add("is-in");
          observer.unobserve(entry.target);
        }
      }
    },
    { threshold: 0.05, rootMargin: "120px 0px 120px 0px" }
  );

  for (const el of revealTargets) {
    const rect = el.getBoundingClientRect();
    if (rect.top < window.innerHeight * 0.96) {
      requestAnimationFrame(() => el.classList.add("is-in"));
    } else {
      observer.observe(el);
    }
  }

  /* Numeric count-up on Compare and Metrics */
  const counters = [...document.querySelectorAll("[data-count-target]")];
  if (counters.length) {
    const counterObserver = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (!entry.isIntersecting) continue;
          const el = entry.target;
          counterObserver.unobserve(el);
          const target = Number(el.dataset.countTarget);
          const decimals = Number(el.dataset.decimals || 0);
          const suffix = el.dataset.suffix || "";
          if (!Number.isFinite(target)) continue;
          const start = performance.now();
          const duration = 500;
          const tick = (now) => {
            const p = Math.min(1, (now - start) / duration);
            const eased = 1 - Math.pow(1 - p, 3);
            const val = target * eased;
            el.textContent = (decimals ? val.toFixed(decimals) : String(Math.round(val))) + suffix;
            if (p < 1) requestAnimationFrame(tick);
          };
          requestAnimationFrame(tick);
        }
      },
      { threshold: 0.35 }
    );
    counters.forEach((c) => counterObserver.observe(c));
  }

  /* Optional Apple-smooth Lenis + GSAP ScrollTrigger cinema expand (desktop pointer only) */
  const isTouch = window.matchMedia("(pointer: coarse)").matches;
  const setupSmoothAndScroll = () => {
    if (typeof window.gsap !== "undefined" && typeof window.ScrollTrigger !== "undefined") {
      window.gsap.registerPlugin(window.ScrollTrigger);
      const cinema = document.getElementById("launch-cinema");
      if (cinema && window.innerWidth >= 900) {
        window.gsap.fromTo(
          cinema,
          { scale: 0.94, y: 12 },
          {
            scale: 1,
            y: 0,
            ease: "none",
            scrollTrigger: {
              trigger: cinema,
              start: "top 92%",
              end: "center 52%",
              scrub: 0.4,
            },
          }
        );
      }
    }

    if (!isTouch && typeof window.Lenis !== "undefined") {
      const lenis = new window.Lenis({ lerp: 0.11, smoothWheel: true });
      if (typeof window.ScrollTrigger !== "undefined") {
        lenis.on("scroll", window.ScrollTrigger.update);
      }
      const raf = (time) => {
        lenis.raf(time);
        requestAnimationFrame(raf);
      };
      requestAnimationFrame(raf);
    }
  };

  if (document.readyState === "complete") {
    setupSmoothAndScroll();
  } else {
    window.addEventListener("load", setupSmoothAndScroll, { once: true });
  }
}

/* Cinema Lightbox, Launch Film HUD & 4-Chapter Demo Theater */
function initVideoTheater() {
  const prefersReduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const launchVideo = document.getElementById("launch-video");
  const launchToggle = document.getElementById("launch-toggle-btn");
  const launchToggleLabel = document.getElementById("launch-toggle-label");
  const launchToggleIcon = document.getElementById("launch-toggle-icon");
  const launchReplay = document.getElementById("launch-replay-btn");
  const launchProgress = document.getElementById("launch-progress");
  const openLightboxBtn = document.getElementById("open-launch-lightbox");
  const launchTheaterBtn = document.getElementById("launch-theater-btn");

  const demoVideo = document.getElementById("demo-video");
  const demoToggle = document.getElementById("demo-toggle-btn");
  const demoToggleLabel = document.getElementById("demo-toggle-label");
  const demoToggleIcon = document.getElementById("demo-toggle-icon");
  const demoSeek = document.getElementById("demo-seek");
  const demoTime = document.getElementById("demo-time");
  const demoTheaterBtn = document.getElementById("demo-theater-btn");
  const demoChapters = [...document.querySelectorAll(".demo-chapter")];

  const cinemaDialog = document.getElementById("cinema-dialog");
  const cinemaClose = document.getElementById("cinema-close-btn");
  const cinemaTitle = document.getElementById("cinema-dialog-title");
  const cinemaVideo = document.getElementById("cinema-video");
  const cinemaSrc = document.getElementById("cinema-video-src");
  const cinemaTabs = [...document.querySelectorAll('#cinema-tabs [role="tab"]')];

  const playSvg = '<path d="M7 5l12 7-12 7V5z"></path>';
  const pauseSvg = '<rect x="6" y="5" width="4" height="14"></rect><rect x="14" y="5" width="4" height="14"></rect>';

  const syncPlayBtn = (video, labelEl, iconEl, btn, labelText) => {
    const paused = video.paused;
    if (labelEl) labelEl.textContent = paused ? "Play" : "Pause";
    if (iconEl) iconEl.innerHTML = paused ? playSvg : pauseSvg;
    if (btn) btn.setAttribute("aria-label", `${paused ? "Play" : "Pause"} ${labelText}`);
  };

  /* Launch film */
  if (launchVideo) {
    if (prefersReduced) {
      launchVideo.removeAttribute("autoplay");
      launchVideo.pause();
    }
    syncPlayBtn(launchVideo, launchToggleLabel, launchToggleIcon, launchToggle, "launch film");

    launchVideo.addEventListener("play", () =>
      syncPlayBtn(launchVideo, launchToggleLabel, launchToggleIcon, launchToggle, "launch film")
    );
    launchVideo.addEventListener("pause", () =>
      syncPlayBtn(launchVideo, launchToggleLabel, launchToggleIcon, launchToggle, "launch film")
    );
    launchVideo.addEventListener("timeupdate", () => {
      if (launchProgress && launchVideo.duration > 0) {
        launchProgress.style.width = `${(launchVideo.currentTime / launchVideo.duration) * 100}%`;
      }
    });

    if (launchToggle) {
      launchToggle.addEventListener("click", () => {
        if (launchVideo.paused) launchVideo.play().catch(() => {});
        else launchVideo.pause();
      });
    }
    if (launchReplay) {
      launchReplay.addEventListener("click", () => {
        launchVideo.currentTime = 0;
        launchVideo.play().catch(() => {});
      });
    }

    if ("IntersectionObserver" in window && !prefersReduced) {
      const visObs = new IntersectionObserver(
        (entries) => {
          for (const entry of entries) {
            if (!entry.isIntersecting && !launchVideo.paused) {
              launchVideo.pause();
            }
          }
        },
        { threshold: 0.1 }
      );
      visObs.observe(launchVideo);
    }
  }

  /* 4-Chapter feature demo */
  if (demoVideo) {
    const syncChapters = () => {
      const t = demoVideo.currentTime || 0;
      const d = demoVideo.duration || 22;
      if (demoSeek) demoSeek.value = String(t);
      if (demoTime) demoTime.textContent = `${formatTime(t)} / ${formatTime(d)}`;

      demoChapters.forEach((btn) => {
        const start = Number(btn.dataset.seek || 0);
        const end = Number(btn.dataset.end || 22);
        const active = t >= start && (t < end || (end >= d - 0.1 && t >= start));
        btn.classList.toggle("is-active", active);
        const fill = btn.querySelector(".demo-ch-fill");
        if (fill) {
          const pct = t <= start ? 0 : t >= end ? 100 : ((t - start) / (end - start)) * 100;
          fill.style.width = `${pct}%`;
        }
      });
    };

    demoVideo.addEventListener("play", () =>
      syncPlayBtn(demoVideo, demoToggleLabel, demoToggleIcon, demoToggle, "feature demo")
    );
    demoVideo.addEventListener("pause", () =>
      syncPlayBtn(demoVideo, demoToggleLabel, demoToggleIcon, demoToggle, "feature demo")
    );
    demoVideo.addEventListener("timeupdate", syncChapters);
    demoVideo.addEventListener("loadedmetadata", syncChapters);

    if (demoToggle) {
      demoToggle.addEventListener("click", () => {
        if (demoVideo.paused) demoVideo.play().catch(() => {});
        else demoVideo.pause();
      });
    }
    if (demoSeek) {
      demoSeek.addEventListener("input", () => {
        demoVideo.currentTime = Number(demoSeek.value || 0);
        syncChapters();
      });
    }
    demoChapters.forEach((btn) => {
      btn.addEventListener("click", () => {
        const target = Number(btn.dataset.seek || 0);
        if (demoVideo.readyState === 0) {
          demoVideo.load();
          demoVideo.addEventListener(
            "loadedmetadata",
            () => {
              demoVideo.currentTime = target;
              demoVideo.play().catch(() => {});
            },
            { once: true }
          );
        } else {
          demoVideo.currentTime = target;
          demoVideo.play().catch(() => {});
        }
        syncChapters();
      });
    });
  }

  /* Cinema Lightbox Dialog */
  if (cinemaDialog && cinemaVideo && cinemaSrc) {
    attachDialogLightDismissFallback(cinemaDialog);

    const loadFilm = (key, autoplay = true) => {
      const film = FILMS[key] || FILMS.launch;
      cinemaTitle.textContent = film.title;
      cinemaVideo.poster = film.poster;
      if (cinemaSrc.getAttribute("src") !== film.src) {
        cinemaSrc.setAttribute("src", film.src);
        cinemaVideo.load();
      }
      cinemaTabs.forEach((tab) => {
        tab.setAttribute("aria-selected", String(tab.dataset.film === key));
      });
      if (autoplay) cinemaVideo.play().catch(() => {});
    };

    const openTheater = (key) => {
      if (launchVideo) launchVideo.pause();
      if (demoVideo) demoVideo.pause();
      loadFilm(key, !prefersReduced);
      cinemaDialog.showModal();
    };

    if (openLightboxBtn) openLightboxBtn.addEventListener("click", () => openTheater("launch"));
    if (launchTheaterBtn) launchTheaterBtn.addEventListener("click", () => openTheater("launch"));
    if (demoTheaterBtn) demoTheaterBtn.addEventListener("click", () => openTheater("demo"));
    if (cinemaClose) cinemaClose.addEventListener("click", () => cinemaDialog.close());

    wireTablistKeys(cinemaTabs, (tab) => loadFilm(tab.dataset.film || "launch", true));

    cinemaDialog.addEventListener("close", () => {
      cinemaVideo.pause();
      cinemaDialog.returnValue = "";
    });
  }
}

/* Synced 3-state theme picker */
function initThemePicker() {
  const meta = document.querySelector('meta[name="color-scheme"]');
  const buttons = [...document.querySelectorAll(".theme-btn")];
  const headerBtn = document.getElementById("header-theme-btn");
  const headerIcon = document.getElementById("header-theme-icon");
  const order = ["system", "light", "dark"];

  const iconMarkup = {
    system: '<rect x="3" y="4" width="18" height="12" rx="2"></rect><path d="M8 20h8M12 16v4"></path>',
    light: '<circle cx="12" cy="12" r="4"></circle><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M4.93 19.07l1.41-1.41M17.66 6.34l1.41-1.41"></path>',
    dark: '<path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z"></path>',
  };

  const getStored = () => {
    try {
      const val = localStorage.getItem("color-scheme");
      return val === "light" || val === "dark" ? val : "system";
    } catch {
      return "system";
    }
  };

  const applyTheme = (mode) => {
    if (meta) {
      meta.content = mode === "system" ? "light dark" : mode;
    }
    for (const btn of buttons) {
      btn.setAttribute("aria-pressed", String(btn.dataset.themeValue === mode));
    }
    if (headerBtn) {
      const label = mode.charAt(0).toUpperCase() + mode.slice(1);
      headerBtn.setAttribute("aria-label", `Color theme: ${label}. Click to switch.`);
    }
    if (headerIcon && iconMarkup[mode]) {
      headerIcon.innerHTML = iconMarkup[mode];
    }
  };

  const setAndPersist = (mode) => {
    try {
      if (mode === "system") {
        localStorage.removeItem("color-scheme");
      } else {
        localStorage.setItem("color-scheme", mode);
      }
    } catch {}
    applyTheme(mode);
  };

  applyTheme(getStored());

  for (const btn of buttons) {
    btn.addEventListener("click", () => {
      setAndPersist(btn.dataset.themeValue || "system");
    });
  }

  if (headerBtn) {
    headerBtn.addEventListener("click", () => {
      const cur = getStored();
      const next = order[(order.indexOf(cur) + 1) % order.length];
      setAndPersist(next);
    });
  }

  window.addEventListener("storage", (event) => {
    if (event.key === "color-scheme") {
      applyTheme(getStored());
    }
  });
}

/* Interactive protocol preview terminal */
function initProtocolTerminal() {
  const tabs = [...document.querySelectorAll('#hero-proto-tabs [role="tab"]')];
  const codeEl = document.getElementById("hero-proto-code");
  const tagEl = document.getElementById("hero-proto-tag");
  const outEl = document.getElementById("hero-proto-out");
  const copyBtn = document.getElementById("hero-copy-btn");

  if (!tabs.length || !codeEl || !tagEl || !outEl) return;

  const selectProto = (selected) => {
    const key = selected.dataset.heroProto || "cli";
    const data = HERO_SNIPPETS[key] || HERO_SNIPPETS.cli;
    for (const tab of tabs) {
      tab.setAttribute("aria-selected", String(tab === selected));
    }
    codeEl.textContent = data.code;
    tagEl.textContent = data.tag;
    outEl.textContent = data.out;
  };

  wireTablistKeys(tabs, selectProto);

  if (copyBtn) {
    copyBtn.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(codeEl.textContent || "");
        setCopyButtonState(copyBtn, "Copied");
        window.setTimeout(() => setCopyButtonState(copyBtn, "Copy"), 1600);
      } catch {
        setCopyButtonState(copyBtn, "Failed");
      }
    });
  }
}

/* Controls configurator with live gap.toml profile readout */
function initSwitchBands() {
  const rows = [...document.querySelectorAll(".control-row")];
  const preview = document.getElementById("live-config-preview");

  const syncPreview = () => {
    if (!preview) return;
    const active = rows
      .filter((r) => r.classList.contains("is-on"))
      .map((r) => r.dataset.flag)
      .filter(Boolean);
    preview.textContent = active.length ? active.join(" | ") : "custom defaults (review Cedar policies)";
  };

  for (const row of rows) {
    const btn = row.querySelector(".toggle-btn");
    if (!btn) continue;
    btn.addEventListener("click", () => {
      const next = btn.getAttribute("aria-checked") !== "true";
      btn.setAttribute("aria-checked", String(next));
      row.classList.toggle("is-on", next);
      syncPreview();
    });
  }
  syncPreview();
}

/* 5-platform segmented terminal install selector */
function initInstallSelector() {
  const tabs = [...document.querySelectorAll('#platform-tabs [role="tab"]')];
  const codeEl = document.getElementById("install-command");
  const copyBtn = document.getElementById("copy-install-btn");
  const statusEl = document.getElementById("install-status");

  if (!tabs.length || !codeEl || !copyBtn) return;

  let activePlatform = "aarch64-apple-darwin";
  const selectPlatform = (selected) => {
    activePlatform = selected.dataset.platform || "aarch64-apple-darwin";
    for (const tab of tabs) {
      tab.setAttribute("aria-selected", String(tab === selected));
    }
    codeEl.textContent = INSTALL_SNIPPETS[activePlatform] || INSTALL_SNIPPETS["aarch64-apple-darwin"];
  };

  wireTablistKeys(tabs, selectPlatform);

  copyBtn.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(codeEl.textContent || "");
      setCopyButtonState(copyBtn, "Copied");
      const label = tabs.find((t) => t.dataset.platform === activePlatform)?.textContent || activePlatform;
      if (statusEl) {
        statusEl.textContent =
          activePlatform === "nixos"
            ? "Copied NixOS Flake command. Pin a release tag tarball for reproducible deploys."
            : `Copied install command for ${label}. Verify SHA256SUMS.txt after download.`;
      }
      window.setTimeout(() => setCopyButtonState(copyBtn, "Copy"), 1800);
    } catch {
      if (statusEl) {
        statusEl.textContent = "Copy failed. Select the command block below manually.";
      }
    }
  });
}

function buildSnippet(slug, proto) {
  const field = slug.replace(/-/g, "_");
  if (proto === "graphql") {
    return `query {\n  ${field}(input: {}) {\n    ok\n    slug\n    result\n  }\n}`;
  }
  if (proto === "a2a") {
    return JSON.stringify(
      {
        jsonrpc: "2.0",
        id: "1",
        method: "SendMessage",
        params: {
          message: {
            messageId: "msg-1",
            role: "ROLE_USER",
            parts: [{ text: `run ${slug} {}` }],
          },
        },
      },
      null,
      2
    );
  }
  if (proto === "mcp") {
    return JSON.stringify(
      {
        name: "gap_query",
        arguments: {
          query: `{ ${field}(input: {}) { ok result } }`,
        },
      },
      null,
      2
    );
  }
  return `omni-utility describe ${slug}\nomni-utility run ${slug} --input '{}' --out ./out`;
}

function initExplorer() {
  const searchInput = document.getElementById("tool-search");
  const countEl = document.getElementById("tool-count");
  const listEl = document.getElementById("tool-list");
  const showMoreBtn = document.getElementById("show-more-btn");
  const categoryTabs = [...document.querySelectorAll('#category-tabs [role="tab"]')];

  const dialog = document.getElementById("tool-dialog");
  const closeBtn = document.getElementById("dialog-close-btn");
  const titleEl = document.getElementById("tool-dialog-title");
  const metaEl = document.getElementById("tool-dialog-meta");
  const descEl = document.getElementById("tool-dialog-desc");
  const codeEl = document.getElementById("tool-dialog-code");
  const copyBtn = document.getElementById("dialog-copy-btn");
  const stepsEl = document.getElementById("tool-dialog-steps");
  const faqEl = document.getElementById("tool-dialog-faq");
  const protoTabs = [...document.querySelectorAll('#protocol-tabs [role="tab"]')];

  if (!listEl || !dialog) return;
  attachDialogLightDismissFallback(dialog);

  let toolsMap = {};
  let entries = [];
  let activeCategory = "all";
  let showAll = false;
  let activeTool = null;
  let activeProto = "cli";

  const syncDialogSnippet = () => {
    if (!activeTool || !codeEl) return;
    codeEl.textContent = buildSnippet(activeTool.slug, activeProto);
  };

  const openToolDialog = (slug) => {
    const meta = toolsMap[slug];
    if (!meta) return;
    activeTool = { slug, meta };
    activeProto = "cli";
    const field = slug.replace(/-/g, "_");
    const tier = slug === "http-request" ? "T1 (approval required)" : "T0 (local compute)";

    titleEl.textContent = meta.name;
    metaEl.textContent = `${slug} · GAP field: ${field} · ${tier}`;
    descEl.textContent = cleanCardDescription(slug, meta.description);

    for (const tab of protoTabs) {
      tab.setAttribute("aria-selected", String(tab.dataset.proto === "cli"));
    }
    syncDialogSnippet();

    stepsEl.replaceChildren();
    for (const step of meta.steps || []) {
      const li = document.createElement("li");
      li.textContent = step;
      stepsEl.append(li);
    }

    faqEl.replaceChildren();
    for (const pair of meta.faq || []) {
      if (!Array.isArray(pair) || pair.length < 2) continue;
      const dt = document.createElement("dt");
      dt.textContent = pair[0];
      const dd = document.createElement("dd");
      dd.textContent = pair[1];
      faqEl.append(dt, dd);
    }

    dialog.showModal();
  };

  const renderList = () => {
    const query = normalizeText(searchInput ? searchInput.value : "");
    const filtered = entries.filter(({ slug, meta, haystack }) => {
      const inCat =
        activeCategory === "all" ||
        meta.category === activeCategory ||
        (Array.isArray(meta.categories) && meta.categories.includes(activeCategory));
      if (!inCat) return false;
      if (!query) return true;
      return haystack.includes(query) || slug.includes(query);
    });

    if (activeCategory === "all" && !query) {
      filtered.sort((a, b) => {
        const ia = FLAGSHIP_SLUGS.indexOf(a.slug);
        const ib = FLAGSHIP_SLUGS.indexOf(b.slug);
        if (ia >= 0 && ib >= 0) return ia - ib;
        if (ia >= 0) return -1;
        if (ib >= 0) return 1;
        return a.slug.localeCompare(b.slug);
      });
    }

    const visible = showAll ? filtered : filtered.slice(0, INITIAL_LIMIT);
    listEl.replaceChildren();

    if (!filtered.length) {
      const empty = document.createElement("p");
      empty.className = "tool-empty";
      empty.textContent = "No matching tools found. Try another keyword or switch back to All.";
      listEl.append(empty);
    } else {
      const fragment = document.createDocumentFragment();
      for (const { slug, meta } of visible) {
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "tool-row";
        btn.dataset.slug = slug;

        const top = document.createElement("span");
        top.className = "tool-row-top";
        const name = document.createElement("span");
        name.className = "tool-row-name";
        name.textContent = meta.name;
        const cat = document.createElement("span");
        cat.className = "tool-row-cat";
        cat.textContent = slug === "http-request" ? `${meta.category} · T1` : meta.category;
        top.append(name, cat);

        const desc = document.createElement("span");
        desc.className = "tool-row-desc";
        desc.textContent = cleanCardDescription(slug, meta.description);

        const slugEl = document.createElement("code");
        slugEl.className = "tool-row-slug";
        slugEl.textContent = slug;

        btn.append(top, desc, slugEl);
        fragment.append(btn);
      }
      listEl.append(fragment);
    }

    if (countEl) {
      countEl.textContent = `Showing ${visible.length} of ${filtered.length} matching (${entries.length} total)`;
    }
    if (showMoreBtn) {
      const hasMore = filtered.length > visible.length;
      showMoreBtn.hidden = !hasMore;
      if (hasMore) {
        showMoreBtn.textContent = `Show all ${filtered.length} matching`;
      }
    }
  };

  listEl.addEventListener("click", (event) => {
    const row = event.target.closest(".tool-row[data-slug]");
    if (!row) return;
    openToolDialog(row.dataset.slug);
  });

  if (searchInput) {
    searchInput.addEventListener("input", () => {
      showAll = false;
      renderList();
    });
  }

  if (showMoreBtn) {
    showMoreBtn.addEventListener("click", () => {
      showAll = true;
      renderList();
    });
  }

  wireTablistKeys(categoryTabs, (selected) => {
    activeCategory = selected.dataset.category || "all";
    showAll = false;
    for (const tab of categoryTabs) {
      tab.setAttribute("aria-selected", String(tab === selected));
    }
    selected.scrollIntoView({ block: "nearest", inline: "nearest" });
    renderList();
  });

  wireTablistKeys(protoTabs, (selected) => {
    activeProto = selected.dataset.proto || "cli";
    for (const tab of protoTabs) {
      tab.setAttribute("aria-selected", String(tab === selected));
    }
    syncDialogSnippet();
  });

  if (closeBtn) {
    closeBtn.addEventListener("click", () => dialog.close());
  }

  dialog.addEventListener("close", () => {
    dialog.returnValue = "";
  });

  if (copyBtn) {
    copyBtn.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(codeEl.textContent || "");
        setCopyButtonState(copyBtn, "Copied");
        window.setTimeout(() => setCopyButtonState(copyBtn, "Copy snippet"), 1600);
      } catch {
        setCopyButtonState(copyBtn, "Select manually");
      }
    });
  }

  fetch("./data/tools.json")
    .then((res) => {
      if (!res.ok) throw new Error(`HTTP ${res.status}`);
      return res.json();
    })
    .then((data) => {
      toolsMap = data;
      entries = Object.keys(data)
        .sort()
        .map((slug) => {
          const meta = data[slug];
          const cats = Array.isArray(meta.categories) ? meta.categories.join(" ") : meta.category;
          return {
            slug,
            meta,
            haystack: normalizeText(`${slug} ${meta.name} ${meta.category} ${cats} ${meta.description}`),
          };
        });
      renderList();
    })
    .catch(() => {
      if (countEl) {
        countEl.textContent = "Showing 6 featured tools (full catalog loads over HTTP)";
      }
    });
}

initMotion();
initVideoTheater();
initThemePicker();
initProtocolTerminal();
initSwitchBands();
initInstallSelector();
initExplorer();
