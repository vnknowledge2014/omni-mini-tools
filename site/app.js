const RELEASE_TAG = "v0.1.0";
const REPO_BASE = "https://github.com/vnknowledge2014/omni-mini-tools/releases/download";
const INITIAL_LIMIT = 12;

const INSTALL_SNIPPETS = {
  "aarch64-apple-darwin": `curl -fsSL ${REPO_BASE}/${RELEASE_TAG}/omni-utility-${RELEASE_TAG}-aarch64-apple-darwin.tar.gz -o omni-utility.tar.gz
tar -xzf omni-utility.tar.gz
./omni-utility doctor --config configs/gap.toml`,
  "x86_64-apple-darwin": `curl -fsSL ${REPO_BASE}/${RELEASE_TAG}/omni-utility-${RELEASE_TAG}-x86_64-apple-darwin.tar.gz -o omni-utility.tar.gz
tar -xzf omni-utility.tar.gz
./omni-utility doctor --config configs/gap.toml`,
  "x86_64-unknown-linux-gnu": `curl -fsSL ${REPO_BASE}/${RELEASE_TAG}/omni-utility-${RELEASE_TAG}-x86_64-unknown-linux-gnu.tar.gz -o omni-utility.tar.gz
tar -xzf omni-utility.tar.gz
./omni-utility doctor --config configs/gap.toml`,
  "x86_64-pc-windows-msvc": `Invoke-WebRequest -Uri "${REPO_BASE}/${RELEASE_TAG}/omni-utility-${RELEASE_TAG}-x86_64-pc-windows-msvc.zip" -OutFile "omni-utility.zip"
Expand-Archive -Path "omni-utility.zip" -DestinationPath ".\\omni-utility"
.\\omni-utility\\omni-utility.exe doctor --config .\\omni-utility\\configs\\gap.toml`,
};

function normalizeText(value) {
  return String(value || "")
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "")
    .toLowerCase()
    .trim();
}

/* Signature motion: header colour by chapter + staggered reveals */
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
      header.dataset.tone = active.dataset.chapter || "sand";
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
}

/* Modern Web Guidance 3-state theme picker synced with meta[name="color-scheme"] */
function initThemePicker() {
  const meta = document.querySelector('meta[name="color-scheme"]');
  const buttons = [...document.querySelectorAll(".theme-btn")];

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
  };

  applyTheme(getStored());

  for (const btn of buttons) {
    btn.addEventListener("click", () => {
      const mode = btn.dataset.themeValue || "system";
      try {
        if (mode === "system") {
          localStorage.removeItem("color-scheme");
        } else {
          localStorage.setItem("color-scheme", mode);
        }
      } catch {}
      applyTheme(mode);
    });
  }

  window.addEventListener("storage", (event) => {
    if (event.key === "color-scheme") {
      applyTheme(getStored());
    }
  });
}

/* Full-bleed capability switch bands */
function initSwitchBands() {
  for (const btn of document.querySelectorAll(".toggle-btn")) {
    const band = btn.closest(".switch-band");
    btn.addEventListener("click", () => {
      const next = btn.getAttribute("aria-checked") !== "true";
      btn.setAttribute("aria-checked", String(next));
      if (band) band.classList.toggle("is-on", next);
    });
  }
}

/* Inline release platform selector and copy action */
function initInstallSelector() {
  const select = document.getElementById("platform-select");
  const codeEl = document.getElementById("install-command");
  const copyBtn = document.getElementById("copy-install-btn");
  const statusEl = document.getElementById("install-status");

  if (!select || !codeEl || !copyBtn) return;

  const update = () => {
    codeEl.textContent = INSTALL_SNIPPETS[select.value] || INSTALL_SNIPPETS["aarch64-apple-darwin"];
  };
  select.addEventListener("change", update);
  update();

  copyBtn.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(codeEl.textContent || "");
      copyBtn.textContent = "copied";
      if (statusEl) {
        statusEl.textContent = `Copied install command for ${select.options[select.selectedIndex].text}.`;
      }
      window.setTimeout(() => {
        copyBtn.textContent = "copy";
      }, 1800);
    } catch {
      if (statusEl) {
        statusEl.textContent = "Copy failed. Select the command block below manually.";
      }
    }
  });
}

/* Native <dialog closedby="any"> + Safari light-dismiss fallback */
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

function buildSnippet(slug, meta, proto) {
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
    codeEl.textContent = buildSnippet(activeTool.slug, activeTool.meta, activeProto);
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
    descEl.textContent = meta.description;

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
        desc.textContent = meta.description;

        const slugEl = document.createElement("code");
        slugEl.className = "tool-row-slug";
        slugEl.textContent = slug;

        btn.append(top, desc, slugEl);
        fragment.append(btn);
      }
      listEl.append(fragment);
    }

    if (countEl) {
      countEl.textContent = `Showing ${visible.length} of ${filtered.length} matching tools (${entries.length} total)`;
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

  const wireTablistKeys = (tabs, onSelect) => {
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
  };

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
        copyBtn.textContent = "Copied";
        window.setTimeout(() => {
          copyBtn.textContent = "Copy snippet";
        }, 1600);
      } catch {
        copyBtn.textContent = "Select manually";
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
initThemePicker();
initSwitchBands();
initInstallSelector();
initExplorer();
