(() => {
  document.documentElement.classList.toggle("dwm",!!window.__VELOR_GLASS__);
  const post = obj => window.ipc?.postMessage(JSON.stringify(obj));
  function send(msg) {
    if(msg.cmd==="close"){window.__velorRequestClose();return;}
    if (["apply_wallpaper", "pick_wallpaper", "restore_wallpaper", "reset_defaults"].includes(msg.cmd)) flush();
    post(msg);
  }
  let state = window.__VELOR_INIT__ || {};
  let cfg = state.config || {};
  let i18n = state.i18n || {};
  let activeTab = state.initial_tab || "appearance";
  let search = "";
  let saveTimer = null;
  let toastTimer = null;
  let resetArmed = false;
  let showThemes = false;
  let sent = structuredClone(cfg);
  let undo = null;
  let pending = null;
  let saveAgain = false;
  let retry = false;
  const ru = () => /[А-Яа-я]/.test(t("settings-tab-appearance"));
  const tr = (russian, english) => ru() ? russian : english;
  const $ = id => document.getElementById(id);
  const changed = (a, b) => Object.keys(a).filter(k => JSON.stringify(a[k]) !== JSON.stringify(b[k]));


  const I = window.VELOR_ICONS;
  const t = (k, fallback) => i18n[k] || fallback || k;

  const NAV_GROUPS = [
    {
      labelKey: "settings-nav-visual",
      label: "ВИЗУАЛ",
      items: [
        { id: "appearance", key: "settings-tab-appearance", sub: "vibes-desc", icon: "palette", stage: true, count: () => (state.themes || []).length || 12 },
        { id: "wallpapers", key: "settings-tab-wallpapers", sub: "live-bg-desc", icon: "image", stage: true, count: () => 4 },
      ],
    },
    {
      labelKey: "settings-nav-behavior",
      label: "ПОВЕДЕНИЕ",
      items: [
        { id: "dock", key: "settings-tab-dock", sub: "ind-desc", icon: "dock", stage: true, count: () => null },
        { id: "animations", key: "settings-tab-animations", sub: "click-fx-desc", icon: "sparkles", stage: true, count: () => null },
      ],
    },
    {
      labelKey: "settings-nav-system",
      label: "СИСТЕМА",
      items: [
        { id: "display", key: "settings-tab-display", sub: "settings-section-monitors", icon: "monitor", stage: false, count: () => null },
        { id: "system", key: "settings-tab-system", sub: "settings-telemetry", icon: "sliders", stage: false, count: () => null },
      ],
    },
  ];
  const NAV_FLAT = NAV_GROUPS.flatMap((g) => g.items);

  const VIBES = [
    { theme: "tahoe_sapphire", live: "liquid_mesh", anim: "mac_os", ind: "pill", glow: "liquid_flow", gmode: "theme", gi: 0.9, audio: true, key: "vibe-tahoe", icon: "waves", img: "assets/previews/live_mesh.png", tags: ["Mesh", "Pill"], bg: "linear-gradient(135deg,#1d5fd1 0%,#0f275c 60%,#0a1226 100%)" },
    { theme: "cyber_neon", live: "aurora_wave", anim: "jelly", ind: "glow_bar", glow: "neon_ring", gmode: "theme", gi: 1.15, audio: true, key: "vibe-cyber", icon: "sparkles", img: "assets/previews/live_aurora.png", tags: ["Aurora", "Jelly"], bg: "linear-gradient(135deg,#b026b8 0%,#1d6cb8 62%,#0c2c4a 100%)" },
    { theme: "sunset_amber", live: "glass_rain", anim: "airy", ind: "line", glow: "soft_bloom", gmode: "icon_adaptive", gi: 0.8, audio: true, key: "vibe-rain", icon: "rain", img: "assets/previews/live_rain.png", tags: ["Rain", "Airy"], bg: "linear-gradient(135deg,#c25d30 0%,#492848 65%,#191529 100%)" },
    { theme: "oled_stealth", live: "star_parallax", anim: "magnetic", ind: "dot", glow: "pulse_wave", gmode: "theme", gi: 0.55, audio: false, key: "vibe-studio", icon: "moon", img: "assets/previews/live_stars.png", tags: ["Cosmos", "OLED"], bg: "linear-gradient(135deg,#2a324a 0%,#151a2a 60%,#0c0f18 100%)" },
  ];

  const LIVE_NAMES = { off: "Static", liquid_mesh: "Mesh", aurora_wave: "Aurora", glass_rain: "Rain", star_parallax: "Cosmos" };
  const PHYS_NAMES = { airy: "Airy", mac_os: "macOS", snappy: "Snappy", jelly: "Jelly", magnetic: "Magnetic", reduce_motion: "Reduce" };
  const IND_NAMES = { pill: "Pill", dot: "Dot", line: "Line", ring: "Ring", glow_bar: "Glow" };

  const themeKind = (id) => {
    if (id.includes("light")) return "Light";
    if (id.includes("oled")) return "OLED";
    if (id.includes("neon") || id.includes("cyber")) return "Neon";
    if (id.includes("mica") || id.includes("frosted")) return "Mica";
    if (id.includes("minimal")) return "Flat";
    return "Glass";
  };

  const curTheme = () => (state.themes || []).find((x) => x.id === cfg.active_theme) || { name: "Liquid Glass", accent: [0.23, 0.51, 0.96], tint: [0.06, 0.08, 0.14, 0.65] };
  const rgbArr = (c) => [Math.round(c[0] * 255), Math.round(c[1] * 255), Math.round(c[2] * 255)];
  const toHex = (c) => "#" + rgbArr(c).map((v) => v.toString(16).padStart(2, "0")).join("");
  const fromHex = (h) => [parseInt(h.slice(1, 3), 16) / 255, parseInt(h.slice(3, 5), 16) / 255, parseInt(h.slice(5, 7), 16) / 255];

  function getGlowRgb() {
    if (cfg.glow_color_mode === "custom" && cfg.glow_custom_color) return rgbArr(cfg.glow_custom_color);
    return rgbArr(curTheme().accent);
  }

  function applyAccent() {
    window.Prism.syncGlass(cfg);
    const th = curTheme();
    const acc = rgbArr(th.accent);
    const gl = getGlowRgb();
    const root = document.documentElement.style;
    root.setProperty("--accent", `rgb(${acc.join(",")})`);
    root.setProperty("--accent-rgb", acc.join(","));
    root.setProperty("--glow-rgb", gl.join(","));
    document.documentElement.dataset.theme = cfg.active_theme || "liquid_glass_dark";
    document.documentElement.dataset.reactive = String(Boolean(cfg.audio_reactive_dock || cfg.live_wallpaper_audio));
    window.VelorStage.sync(cfg, th);
    $("sceneName").textContent=th.name || cfg.active_theme;
    document.documentElement.dataset.material=cfg.live_wallpaper_mode||"off";
    $("sceneHint").textContent=tr("Текущее оформление","Current appearance");
    $("compare").disabled=!undo;
    $("compare").hidden=activeTab!=="appearance";
    $("compare").textContent=tr("До","Before");
    $("compare").title=tr("Удерживайте для сравнения","Hold to compare");
    for(const [id,icon,label] of [["editBackground","wallpapers",tr("Фон","Wallpaper")],["editBar","dock",tr("Док","Dock")]]){
      const button=$(id);
      if(button.dataset.label!==label){
        button.dataset.label=label;
        button.setAttribute("aria-label",label);
        button.innerHTML=window.Prism.icon(icon)+"<span>"+label+"</span>";
      }
    }

    // Sync sidebar active profile mini-card
    const profile=$("activeProfile");
    profile.style.setProperty("--profile-art","url("+window.VelorStage.artwork(cfg)+")");
    profile.style.setProperty("--profile-accent",acc.join(","));
    const scene=tr({off:"Статичный фон",liquid_mesh:"Волны",aurora_wave:"Сияние",glass_rain:"Городской дождь",star_parallax:"Космос"}[cfg.live_wallpaper_mode]||"Статичный фон",LIVE_NAMES[cfg.live_wallpaper_mode]||"Wallpaper");
    $("apTheme").textContent=th.name||cfg.active_theme;
    $("apMeta").textContent=scene;
    profile.title=tr("Выбрать тему","Choose theme")+" · "+$("apTheme").textContent+" · "+scene;
    profile.setAttribute("aria-label",profile.title);
  }

  function openSection(id){
    if(!BUILDERS[id])return;
    if(finder.open)hideFinder();
    resetArmed=false;activeTab=id;showThemes=false;search="";sInp.value="";$("searchClear").hidden=true;
    renderNav();renderPage();$("content").scrollTop=0;
  }
  $("editBackground").onclick=()=>openSection("wallpapers");
  $("activeProfile").onclick=()=>{
    activeTab="appearance";showThemes=true;search="";sInp.value="";$("searchClear").hidden=true;
    renderNav();renderPage();$("content").scrollTop=0;
    requestAnimationFrame(()=>$("themePicker").focus({preventScroll:true}));
  };
  $("editBar").onclick=()=>openSection("dock");
  const comparison=$("compare");
  function compareScene(on){
    const previous=on && undo;
    const settings=previous||cfg;
    const theme=state.themes.find(x=>x.id===settings.active_theme)||curTheme();
    window.VelorStage.sync(settings,theme);
    document.documentElement.dataset.material=settings.live_wallpaper_mode;
    $("sceneHint").textContent=previous?tr("До изменения","Before"):tr("Предпросмотр","Preview");
    $("sceneName").textContent=theme.name;
    comparison.setAttribute("aria-pressed",String(!!previous));
  }
  comparison.onpointerdown=e=>{comparison.setPointerCapture(e.pointerId);compareScene(true);};
  comparison.onlostpointercapture=comparison.onblur=()=>compareScene(false);
  comparison.onkeydown=e=>{if([" ","Enter"].includes(e.key)){e.preventDefault();compareScene(true);}};
  comparison.onkeyup=()=>compareScene(false);
  let closing=false;
  window.__velorRequestClose=()=>{
    closing=true;
    flush();
    if(!pending){closing=false;post({cmd:"close"});}
  };
  function flush() {
    clearTimeout(saveTimer); saveTimer=null;
    if (pending) { saveAgain = true; return; }
    const keys = changed(cfg, sent);
    if (!keys.length) return;
    pending = structuredClone(cfg);
    post({ cmd: "save", config: pending, keys });
  }

  function scheduleSave() {
    if (!undo || !saveTimer) undo = structuredClone(pending || sent);
    $("undo").disabled = false;
    applyAccent();
    clearTimeout(saveTimer);
    saveTimer = setTimeout(() => { saveTimer = null; flush(); }, 220);
  }

  function notify(error) {
    const toast = $("saveToast");
    toast.classList.toggle("error", error);
    $("saveToastIcon").innerHTML = error ? "!" : I.check;
    $("saveToastText").textContent = error ? tr("Не удалось сохранить. Повторить", "Save failed. Retry") : t("settings-saved-badge");
    toast.classList.add("show");
    clearTimeout(toastTimer);
    if (!error) toastTimer = setTimeout(() => toast.classList.remove("show"), 1600);
  }
  window.__velorError = () => {
    closing=false; pending = null; retry = true; saveAgain = false; notify(true);
  };
  $("saveToast").onclick = () => { if (retry) flush(); };
  window.__velorToast = () => {
    if (pending) sent = pending;
    pending = null; retry = false; notify(false);
    if (saveAgain || closing) { saveAgain = false; flush(); }
    if(closing && !pending){closing=false;post({cmd:"close"});}
  };
  $("undo").onclick = () => {
    if (!undo) return;
    clearTimeout(saveTimer); saveTimer = null;
    cfg = undo; undo = null;
    $("undo").disabled = true;
    renderPage(true); flush();
  };
  $("themePicker").onclick = () => {
    showThemes = !showThemes;
    renderPage(true);
    $("content").scrollTop = 0;
  };

  let lastMetrics=0,awaitingStats=false;
  window.__velorStats = (s) => {
    awaitingStats=false;
    state.stats = s;
    if(window.__parked||document.hidden)return;
    audioStatus($("audioStatus"),s);
    if(showThemes)document.querySelectorAll(".theme-card:is(:hover,:focus-visible,.active) .card-wave i").forEach((bar,i)=>{
      bar.style.transform="scaleY("+Math.max(.08,s?.audio_bands?.[i%16]||0)+")";
    });
    const power=(cfg.audio_light?Math.min(1,(s?.audio_peak||0)*(cfg.spectrum_strength??1)):0).toFixed(2);
    const badge=$("navPill");
    if(badge&&badge.style.getPropertyValue("--music")!==power)badge.style.setProperty("--music",power);
    updateShortcutStatus($("shortcutStatus"));
    updatePanelStatus($("panelStatus"));
    window.VelorStage.setAudioPeak(s?.audio_peak || 0,s?.audio_bands,s?.audio_energy,s);
    const pill = document.getElementById("statusPill");
    const stText = document.getElementById("statusText");
    if (s) {
      pill.classList.add("live");
      if(stText.textContent!==t("settings-live-badge"))stText.textContent=t("settings-live-badge");
    } else {
      pill.classList.remove("live");
      if(stText.textContent!==t("settings-offline-badge"))stText.textContent=t("settings-offline-badge");
    }
    if (activeTab === "system" && !search.trim() && performance.now()-lastMetrics>950) {
      lastMetrics=performance.now();
      const box = document.getElementById("telemetryCard");
      if (box) box.innerHTML = telemetryHtml();
    }
  };

  window.__velorHydrate = (next) => {
    const edits = pending ? changed(cfg, pending) : [];
    const previous = cfg;
    state = next; cfg = next.config || {}; i18n = next.i18n || {};
    sent = structuredClone(cfg);
    for (const key of edits) cfg[key] = previous[key];
    if (!pending) { undo = null; $("undo").disabled = true; }
    pending = null;
    hydrateStatic(); renderNav(); renderPage(); window.__velorStats(next.stats); window.__velorToast();
  };

  function hydrateStatic() {
    document.getElementById("searchIcon").innerHTML = glyph("lens");
    document.getElementById("searchInput").placeholder = tr("Поиск", "Search");
    for (const [action, label] of [["close",tr("Закрыть","Close")],["minimize",tr("Свернуть","Minimize")],["toggle_max",tr("Развернуть или восстановить","Maximize or restore")]]) {
      const button = document.querySelector('[data-win="'+action+'"]');
      button.setAttribute("aria-label", label);
      button.title = label;
    }
    document.getElementById("searchInput").setAttribute("aria-label", t("settings-search"));
    $("searchClear").innerHTML = I.clear;
    $("searchClear").setAttribute("aria-label", tr("Очистить поиск", "Clear search"));
    $("searchClear").hidden = !search;
    document.getElementById("saveToastIcon").innerHTML = I.check;
    document.getElementById("saveToastText").textContent = t("settings-saved-badge");
    document.documentElement.lang = ru() ? "ru" : "en";
    $("undo").innerHTML = `<span class="quiet-glyph"><svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M7 4 2.5 8.5 7 13M3 8.5h8a6 6 0 0 1 6 6"/></svg></span><span>${tr("Отменить правку", "Undo change")}</span>`;
    $("undo").title = tr("Отменить последнее изменение", "Undo the last change");
  }

  function renderNav() {
    const nav = document.getElementById("nav");
    nav.querySelectorAll(".nav-item, .nav-group").forEach((n) => n.remove());
    NAV_GROUPS.forEach((grp) => {
      const gl = document.createElement("div");
      gl.className = "nav-group";
      gl.textContent = t(grp.labelKey, grp.label);
      nav.appendChild(gl);
      grp.items.forEach((item) => {
        const cnt = item.count();
        const btn = document.createElement("button");
        btn.className = "nav-item" + (activeTab === item.id && !search.trim() ? " active" : "");
        btn.dataset.tab = item.id;
        btn.innerHTML = `${window.Prism.icon(item.id)}<span>${t(item.key)}</span>${cnt ? `<span class="nav-count">${cnt}</span>` : ""}`;
        btn.addEventListener("click", () => {
          activeTab = item.id; search = ""; resetArmed = false; $("searchClear").hidden=true;
          document.getElementById("searchInput").value = "";
          $("content").scrollTop = 0; updateNavPill(item.id);
          renderPage();
        });
        nav.appendChild(btn);
      });
    });
    requestAnimationFrame(() => updateNavPill(search.trim() ? null : activeTab));
  }

  function updateNavPill(tabId) {
    const pill = document.getElementById("navPill");
    const items = Array.from(document.querySelectorAll(".nav-item"));
    let target = null;
    items.forEach((el) => {
      const match = el.dataset.tab === tabId;
      el.classList.toggle("active", match);
      if (match) el.setAttribute("aria-current", "page");
      else el.removeAttribute("aria-current");
      if (match) target = el;
    });
    if (!target) { pill.style.opacity = "0"; return; }
    const first=!pill.style.transform;
    if(first)pill.style.transition="none";
    pill.style.height=target.offsetHeight+"px";
    pill.style.opacity = "1";
    pill.style.transform = "translateY("+target.offsetTop+"px)";
    if(first)requestAnimationFrame(()=>pill.style.removeProperty("transition"));
  }

  new ResizeObserver(()=>updateNavPill(search.trim()?null:activeTab)).observe($("nav"));
  function onPointerFrame(node,draw){
    let latest=null;
    node.addEventListener("pointermove",event=>{
      if(!latest)requestAnimationFrame(()=>{
        const sample=latest;
        latest=null;
        if(sample&&node.isConnected)draw(sample);
      });
      latest=event;
    },{passive:true});
  }

  function bindSpotlights(root) {
    root.querySelectorAll(".spot:not(.theme-card)").forEach((el) => {
      onPointerFrame(el,ev=>{
        const r = el.getBoundingClientRect();
        el.style.setProperty("--mx", `${ev.clientX - r.left}px`);
        el.style.setProperty("--my", `${ev.clientY - r.top}px`);
      });
    });
  }

  function makeSeg(items, curVal, onPick) {
    const wrap = document.createElement("div"); wrap.className = "seg";
    const thumb = document.createElement("div"); thumb.className = "seg-thumb";
    wrap.appendChild(thumb);
    const btns = items.map(([label, val]) => {
      const b = document.createElement("button"); b.textContent = label;
      if (val === curVal) b.classList.add("active");
      b.addEventListener("click", () => {
        btns.forEach((x) => {x.classList.toggle("active",x===b);x.setAttribute("aria-pressed",String(x===b));});
        positionThumb(); onPick(val);
      });
      b.setAttribute("aria-pressed",String(b.classList.contains("active")));wrap.appendChild(b); return b;
    });
    const positionThumb = () => {
      const a = btns.find((x) => x.classList.contains("active")) || btns[0];
      if (!a) return;
      thumb.style.width = `${a.offsetWidth}px`;
      thumb.style.transform = `translateX(${a.offsetLeft - 3}px)`;
    };
    requestAnimationFrame(positionThumb);
    const observer=new ResizeObserver(()=>{if(!wrap.isConnected){observer.disconnect();return;}positionThumb();});
    observer.observe(wrap);
    return wrap;
  }

  function makeToggleRow(icon, label, hint, checked, onChange) {
    const row = document.createElement("div"); row.className = "row";
    row.innerHTML = `<div class="row-left"><span class="row-ico">${window.Prism.row(icon)}</span><div class="row-text"><span class="row-label">${label}</span>${hint ? `<span class="row-hint">${hint}</span>` : ""}</div></div><button class="switch${checked ? " on" : ""}" type="button"></button>`;
    const sw = row.querySelector(".switch");
    sw.setAttribute("role","switch"); sw.setAttribute("aria-label",label); sw.setAttribute("aria-checked",String(!!checked));
    sw.addEventListener("click", () => { const next = !sw.classList.contains("on"); sw.classList.toggle("on", next); sw.setAttribute("aria-checked",String(next)); onChange(next); });
    return row;
  }

  function makeSliderRow(icon, label, val, min, max, step, fmt, onChange) {
    const row = document.createElement("div"); row.className = "row";
    const pct = ((val - min) / (max - min)) * 100;
    row.innerHTML = `<div class="row-left"><span class="row-ico">${window.Prism.row(icon)}</span><div class="row-text"><span class="row-label">${label}</span></div></div><div class="slider-right"><div class="slider-track"><input type="range" min="${min}" max="${max}" step="${step}" value="${val}" style="--pct:${pct}%" /></div><span class="val-pill">${fmt(val)}</span></div>`;
    const inp = row.querySelector("input"); const pill = row.querySelector(".val-pill");
    inp.setAttribute("aria-label",label);
    inp.setAttribute("aria-valuetext",fmt(val));
    row.classList.add("range-row");
    const mark=document.createElement("span");
    mark.className="material-symbol";
    mark.setAttribute("aria-hidden","true");
    const glyph=label===tr("Непрозрачность","Opacity")?'<circle cx="10" cy="10" r="7"/><path d="M10 3a7 7 0 0 1 0 14Z" fill="currentColor"/>':
      label===tr("Скругление","Corners")?'<path d="M3 16V9a6 6 0 0 1 6-6h7M8 16V9h8"/>':
      '<circle cx="7" cy="10" r="5.5"/><circle cx="13" cy="10" r="5.5" opacity=".65"/>';
    mark.innerHTML='<svg width="17" height="17" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.55" stroke-linecap="round">'+glyph+'</svg>';
    row.querySelector(".row-label").prepend(mark);
    inp.addEventListener("input", () => {
      const v = parseFloat(inp.value);
      inp.style.setProperty("--pct", `${((v - min) / (max - min)) * 100}%`);
      inp.setAttribute("aria-valuetext",fmt(v));
      pill.textContent = fmt(v); onChange(v);
    });
    return row;
  }

  const card = () => { const c = document.createElement("div"); c.className = "glass-card"; return c; };
  const sec = (title, meta) => {
    const r = document.createElement("div"); r.className = "sec-row";
    r.innerHTML = `<span class="sec-title">${title}</span>${meta ? `<span class="sec-meta">${meta}</span>` : ""}`;
    return r;
  };
  const segCol = (label, items, cur, onPick) => {
    const d = document.createElement("div"); d.className = "row-col";
    if (label) { const l = document.createElement("span"); l.className = "row-caption"; l.textContent = label; d.appendChild(l); }
    const group = makeSeg(items, cur, onPick);
    group.setAttribute("role", "group");
    if (label) group.setAttribute("aria-label", label);
    d.appendChild(group); return d;
  };

  function audition(el, candidate) {
    const preview = () => {
      const next = candidate();
      const th = state.themes.find(x => x.id === next.active_theme) || curTheme();
      window.VelorStage.sync(next, th);
      document.documentElement.dataset.material=next.live_wallpaper_mode;
      $("sceneName").textContent=th.name;
      $("sceneHint").textContent=next.active_theme!==cfg.active_theme || next.live_wallpaper_mode!==cfg.live_wallpaper_mode
        ? tr("Примерка · нажмите для применения","Preview · click to apply")
        : tr("Текущее оформление","Current appearance");
    };
    const restore = () => {document.documentElement.dataset.material=cfg.live_wallpaper_mode;window.VelorStage.sync(cfg, curTheme());$("sceneName").textContent=curTheme().name;$("sceneHint").textContent=tr("Текущее оформление","Current appearance");};
    el.addEventListener("mouseenter", preview);
    el.addEventListener("mouseleave", restore);
    el.addEventListener("focus", preview);
    el.addEventListener("blur", restore);
  }

  const captureTitle=()=>tr("Фон дока и снимки экрана","Dock backdrop and screenshots");
  function captureSelector(){
    const hint=document.createElement("span");
    hint.className="row-hint";
    hint.setAttribute("role","status");
    const explain=()=>{
      hint.textContent=cfg.screenshot_friendly
        ?tr("Док виден на снимках. Стекло преломляет обои, включая живые.","The dock appears in screenshots. Glass refracts the wallpaper, including live scenes.")
        :tr("Стекло преломляет окна под доком. Windows исключает Velor из захвата экрана, чтобы избежать повторного отражения.","Glass refracts windows behind the dock. Windows excludes Velor from screen capture to prevent feedback.");
    };
    const row=segCol(captureTitle(),[
      [tr("Показывать на снимках","Show in screenshots"),true],
      [tr("Преломлять окна","Refract windows"),false]
    ],cfg.screenshot_friendly,v=>{
      if(v===cfg.screenshot_friendly)return;
      cfg.screenshot_friendly=v;explain();scheduleSave();
    });
    row.id="captureMode";
    explain();row.append(hint);return row;
  }

  function materialStudio(){
    const f=document.createDocumentFragment(), c=card();
    const label=tr("Оптика и свет","Optics and light");
    f.append(sec(label),c);
    c.append(segCol(tr("Материал","Material"),[[tr("Из темы","Theme"),"theme"],["Liquid Glass","liquid"],[tr("Иней","Frost"),"frost"],[tr("Опал","Opal"),"opal"],[tr("Матовый","Matte"),"matte"]], cfg.finish||"theme", v=>{cfg.finish=v;scheduleSave();renderPage(true);}));
    const percent=v=>Math.round(v*100)+"%";
    const slider=(key,title,max)=>makeSliderRow("droplet",title,cfg[key]??1,0,max,.05,percent,v=>{cfg[key]=v;scheduleSave();});
    if(!["matte","frost"].includes(cfg.finish)){
      c.append(slider("glass_refraction",tr("Преломление","Refraction"),2.5),slider("glass_chromatic",tr("Разделение цветов","Chromatic dispersion"),2.5));
    }
    if(cfg.finish!=="matte")c.append(slider("glass_specular",tr("Блики на гранях","Edge highlights"),2.5));
    c.append(captureSelector());
    c.append(makeToggleRow("tint",tr("Свой оттенок стекла","Custom glass tint"),"",!!cfg.dock_tint_enabled,v=>{cfg.dock_tint_enabled=v;scheduleSave();renderPage(true);}));
    if(cfg.dock_tint_enabled){
      const row=document.createElement("label");row.className="row";
      row.textContent=tr("Оттенок стекла","Glass tint");
      const pick=document.createElement("input");pick.type="color";pick.className="color-pick";pick.value=toHex(cfg.dock_tint_color);
      pick.oninput=()=>{cfg.dock_tint_color=fromHex(pick.value);scheduleSave();};row.append(pick);c.append(row);
    }
    c.append(slider("glow_intensity",t("settings-glow-intensity"),1.5));
    const controls=document.createElement("div");controls.className="btn-row";
    const go=document.createElement("button");go.className="btn";go.textContent=tr("Стиль и цвет свечения","Glow style and colour");
    go.onclick=()=>{openSection("animations");$("glowEditor").scrollIntoView({block:"center"});};
    const reset=document.createElement("button");reset.className="btn";reset.textContent=tr("Вернуть оптику темы","Restore theme optics");
    reset.onclick=()=>{Object.assign(cfg,{finish:"theme",glass_refraction:1,glass_chromatic:1,glass_specular:1,dock_blur:1,dock_opacity:1,dock_corner_radius:0,dock_tint_enabled:false});scheduleSave();renderPage(true);};
    controls.append(go,reset);f.append(controls);return f;
  }

  // Native icons arrive after the first paint. Keep their pin order even when
  // Windows can't extract one of the icons, and leave the cards themselves intact.
  function fillStyleDock(dock) {
    const pins = (cfg.pinned_apps || []).slice(0, 4);
    const items = document.createDocumentFragment();
    if (!pins.length) {
      dock.innerHTML = ["appearance", "wallpapers", "animations", "dock"].map(k => window.Prism.icon(k)).join("");
      return;
    }
    pins.forEach((path, index) => {
      const item = document.createElement("span");
      const name = String(path).split(/[\\/]/).pop();
      const fallback = () => { item.textContent = Array.from(name || "?")[0].toUpperCase(); };
      const src = state.app_icons?.[index];
      if (src) {
        const img = new Image();
        img.alt = "";
        img.draggable = false;
        img.onerror = fallback;
        img.src = src;
        item.append(img);
      } else fallback();
      items.append(item);
    });
    dock.replaceChildren(items);
  }

  function buildAppearance() {
    const frag = document.createDocumentFragment();
    if (!showThemes && !search) {
      frag.appendChild(sec(tr("Стили", "Looks"), tr("Наведите для просмотра", "Hover to preview")));
      const gallery = document.createElement("div");
      gallery.className = "styles";
      VIBES.forEach((v, i) => {
        const candidate = () => ({...cfg, active_theme:v.theme, live_wallpaper_mode:v.live,
          animation_preset:v.anim, indicator_style:v.ind, glow_effect:v.glow, glow_color_mode:v.gmode,
          glow_intensity:v.gi, click_ripple_enabled:true});
        const b = document.createElement("button");
        b.className = "style-option";
        // A custom dock material does not change the selected scene.
        b.setAttribute("aria-pressed", String(cfg.live_wallpaper_mode === v.live));
        const name = tr(["Жидкое стекло", "Северное сияние", "Городской дождь", "Тихий космос"], ["Liquid glass", "Northern glow", "City in rain", "Quiet cosmos"])[i];
        b.setAttribute("aria-label",name);
        b.dataset.scene=v.live;
        b.innerHTML = `<span class="swatch"><img alt="" src="${v.img}"><span class="style-check">${I.check}</span></span><span class="style-card-copy"><strong>${name}</strong><small>${tr(["Сапфир","Неон","Янтарь","Графит"],["Sapphire","Neon","Amber","Graphite"])[i]}</small></span>`;
        const miniature=document.createElement("span");
        miniature.className="sample-dock";
        miniature.setAttribute("aria-hidden","true");
        fillStyleDock(miniature);
        b.querySelector(".swatch").append(miniature);
        audition(b,candidate);
        b.onclick = () => {
          cfg = candidate();
          scheduleSave();
          gallery.querySelectorAll("button").forEach(x => x.setAttribute("aria-pressed",String(x === b)));
          $("currentTheme").textContent = curTheme().name;
        };
        gallery.append(b);
      });
      frag.append(gallery);
      const heading = sec(tr("Материал дока", "Dock material"),curTheme().name);
      heading.querySelector(".sec-meta").id = "currentTheme";
      const glass = card(); glass.classList.add("quick-glass");
      const percent = v => Math.round(v*100) + "%";
      const quick = (key, label, min, max, step, fmt) =>
        makeSliderRow("blur",label,cfg[key],min,max,step,fmt,v => {cfg[key] = v; scheduleSave();});
      glass.append(quick("dock_opacity",tr("Непрозрачность","Opacity"),.15,1,.01,percent),
        quick("dock_blur",tr("Размытие","Blur"),0,2,.05,percent),
        quick("dock_corner_radius",tr("Скругление","Corners"),0,36,1,v => v ? v + " px" : t("settings-opt-auto")));
      frag.append(heading,glass,materialStudio());
      return frag;
    }
    const thList = state.themes || [];
    frag.appendChild(sec(t("themes-heading"), String(thList.length)));
    const tg = document.createElement("div"); tg.className = "themes-grid";
    for (const th of thList) {
      const b=document.createElement("button");
      b.className="theme-card spot";
      b.dataset.look=th.id;
      b.style.setProperty("--ink",rgbArr(th.accent).join(","));
      b.style.setProperty("--film",rgbArr(th.tint).join(","));
      b.style.setProperty("--density",th.tint[3]);
      b.innerHTML='<span class="tc-scene"><span class="lens-art"></span><span class="check-badge">'+I.check+'</span><span class="mini-dock"></span></span><span class="tc-foot"><span class="theme-name"></span><span class="chips"></span></span>';
      const sample=b.querySelector(".mini-dock");

      const glyphs=["appearance","wallpapers","dock","animations","display","system"];
      const index=thList.indexOf(th);
      const pins=(state.app_icons||[]).slice(0,6);
      for(let j=0;j<5;j++){
        const item=document.createElement("span");
        const icon=pins[j];
        if(icon){
          const img=document.createElement("img");img.src=icon;img.alt="";img.draggable=false;item.append(img);
        }else item.innerHTML=window.Prism.icon(glyphs[(j+index)%glyphs.length]);
        item.style.setProperty("--j",j);
        sample.append(item);
      }
      const wave=document.createElement("span");wave.className="card-wave";
      for(let j=0;j<16;j++){const bar=document.createElement("i");bar.style.setProperty("--n",j);wave.append(bar);}
      sample.append(wave);
      const tiles=[...sample.querySelectorAll(":scope > span:not(.card-wave)")];
      onPointerFrame(b,e=>{
        const rect=b.getBoundingClientRect(), x=(e.clientX-rect.left)/rect.width;
        b.style.setProperty("--pointer",Math.round(x*100)+"%");
        b.style.setProperty("--mx",(e.clientX-rect.left)+"px");
        b.style.setProperty("--my",(e.clientY-rect.top)+"px");
        tiles.forEach((slot,j)=>slot.style.setProperty("--rise",Math.max(0,1-Math.abs(x-.18-j*.16)*6)));
      });
      b.querySelector(".theme-name").textContent=th.name;
      b.setAttribute("aria-label",th.name);
      const setSelected=(el,value)=>{el.classList.toggle("active",value);el.setAttribute("aria-pressed",String(value));};
      setSelected(b,cfg.active_theme===th.id);
      audition(b,()=>({...cfg,active_theme:th.id}));
      b.onclick=()=>{
        cfg.active_theme=th.id; scheduleSave();
        tg.querySelectorAll("button").forEach(el=>setSelected(el,el===b));
      };
      tg.append(b);
    }
    frag.appendChild(tg);

    if (!search.trim() && showThemes) {
      const extras = card(); extras.classList.add("appearance-extras");
      extras.append(
        makeToggleRow("shapes", t("settings-uniform-icons"), "", cfg.uniform_macos_icons, v => { cfg.uniform_macos_icons = v; scheduleSave(); }),
        makeToggleRow("sun", t("settings-auto-day-night"), "", cfg.auto_profiles.day_night_enabled, v => { cfg.auto_profiles.day_night_enabled = v; scheduleSave(); })
      );
      frag.append(extras,materialStudio());
    }
    return frag;
  }

  function audioStatus(el,s){
    if(!el)return;
    const [outputs,streams]=s?.audio_devices||[0,0];
    const selected=cfg.audio_light||cfg.audio_header||cfg.audio_reactive_dock||(cfg.live_wallpaper_audio&&cfg.live_wallpaper_mode!=="off");
    const raw=Number(s?.audio_raw_peak??s?.audio_peak)||0;
    const measured=raw>.001||s?.audio_peak>.002;
    const note=!s?tr("Запустите Velor для анализа звука.","Start Velor to analyse audio."):
      !selected?tr("Выберите зону отклика.","Select a response zone."):
      !outputs?tr("Поиск устройств вывода…","Looking for outputs…"):
      cfg.spectrum_strength===0?tr("Интенсивность отклика равна нулю.","Response intensity is zero."):
      !streams?tr("Доступен только общий уровень.","Only the output level is available."):
      measured&&!s.audio_peak?tr("Проверьте чувствительность и микс.","Check sensitivity and the band mix."):
      tr("Выходы Windows · ","Windows outputs · ")+outputs+tr("   /   Потоки · ","   /   Streams · ")+streams;
    if(el.textContent!==note)el.textContent=note;
    const source=$("paletteSource");
    if(source&&!source.hidden){
      const label=s?.sound_album?tr("Используется цвет обложки трека.","Using the current cover art."):tr("Пока нет обложки, используется цвет темы.","Using the theme colour until cover art is available.");
      if(source.textContent!==label)source.textContent=label;
    }
    const live=$("sound-live");
    if(live){
      const ok=!!s&&selected&&outputs>0&&measured;
      live.classList.toggle("receiving",ok);
      const status=!s?tr("Нет связи","Offline"):!selected?tr("Выключено","Disabled"):!outputs?tr("Поиск","Connecting"):ok?tr("Есть сигнал","Signal"):tr("Тишина","Silent");
      if(live.lastElementChild.textContent!==status)live.lastElementChild.textContent=status;
    }
    const meter=$("signalInput");
    if(meter)meter.style.transform="scaleX("+(selected?Math.min(1,Math.max(0,raw)):0)+")";
  }
  // A scene changes audio response only. Keep unrelated desktop preferences
  // and accessibility settings intact, even when switching profiles rapidly.
  const soundZones=["audio_reactive_dock","live_wallpaper_audio","audio_header","audio_light"];
  // Each entry defines a complete starting point. The effect picker below
  // only changes the surface, preserving a hand-tuned mix and routing.
  const scenes=()=>[
    ["liquid","Liquid Motion","droplet",tr("Бас мягко изгибает стекло, верхние частоты зажигают блики.","Bass bends the glass and high notes kindle highlights."),"silk",.92,1,1.4,[1.25,1,.8],.86,.9,.9,1.2,0,false,"theme"],
    ["flow","Light Flow","flow",tr("Свет скользит под значками и перетекает на верхнюю панель.","Light sweeps under the icons and flows into the menu bar."),"tide",1,1.05,1.55,[.85,1.25,1],1.1,.3,1.4,.32,0,false,"album"],
    ["gravity","Gravity","impact",tr("На сильной доле значки поднимаются волной и мягко опускаются.","Icons rise in a wave on a strong beat and settle gently."),"wings",1.1,1.15,.75,[1.4,.9,.7],1,.45,1,.5,1.4,false,"theme"],
    ["aurora","Aurora","veil",tr("Цвета обложки медленно смешиваются в глубине стекла.","Cover colours drift and blend inside the glass."),"halo",.86,1,1.85,[.8,1.15,1.1],.65,.2,.75,.22,0,false,"album"],
    ["stardust","Stardust","animations",tr("Высокие ноты рассыпают искры над доком. Их можно оставить внутри.","High notes scatter sparks above the dock. You can keep them inside."),"pearls",1.12,1,.85,[.8,1,1.45],1.22,1.55,1.2,.12,0,true,"theme"],
    ["mercury","Mercury","iridescent",tr("Капли с металлическими бликами сливаются и расходятся в ритме.","Silver droplets merge and separate with the rhythm."),"orbit",1.04,1,1.2,[1.1,.85,1.25],.9,1.2,.9,.8,0,false,"album"],
    ["echo","Echo","acoustic",tr("Импульсы расходятся от плеера. Если его нет в доке, свет идёт из центра.","Pulses spread from the player, or from the centre when it is absent."),"crystal",1.06,1.1,.8,[1.34,1,.9],1.15,.7,1.35,.35,.65,false,"album"]
  ];
  const surfaces=()=>[
    ...scenes().map(([id,title,,desc])=>[id,title,desc]),
    ["facets",tr("Грани","Facets"),tr("Блики на скошенных гранях.","Highlights on bevelled facets.")],
    ["water",tr("Рябь","Ripples"),tr("Круги на стекле.","Ripples on the glass.")],
    ["classic",tr("Спектр","Spectrum"),tr("Восемь классических рисунков.","Eight classic patterns.")],
    ["off",tr("Без света","No light"),tr("На панели и доке нет светового слоя. Другие зоны работают независимо.","No light layer on the bar or dock. Other zones work independently.")]
  ];
  const personalKey="velor.sound.v1";
  const fallbackSound=()=>({
    sound_surface:"aurora",sound_palette:"theme",sound_color:[.22,.83,1],sound_spill:false,
    sound_particles:1,sound_travel:1,sound_deform:0,sound_bounce:1,sound_tempo:1,sound_icon_motion:false,
    spectrum_style:"crystal",spectrum_strength:1,spectrum_gain:1,spectrum_decay:1,spectrum_mix:[1,1,1],
    ...Object.fromEntries(soundZones.map(k=>[k,true]))
  });
  function currentSound(){
    const defaults=fallbackSound();
    for(const key of Object.keys(defaults))defaults[key]=structuredClone(cfg[key]??defaults[key]);
    return defaults;
  }
  function readSound(text,legacy=false){
    if(!text||text.length>8192)return null;
    try{
      const c=JSON.parse(text);
      if(!c||typeof c!=="object"||Array.isArray(c))return null;
      const out=fallbackSound();
      if(legacy&&!c.sound_surface)out.sound_surface="classic";
      for(const key of Object.keys(out)){
        if(Object.hasOwn(c,key))out[key]=c[key];
        else if(!legacy||!key.startsWith("sound_"))return null;
      }
      const finite=(v,a,b)=>Number.isFinite(v)&&v>=a&&v<=b;
      const triplet=(v,max)=>Array.isArray(v)&&v.length===3&&v.every(n=>finite(n,0,max));
      if(!surfaces().some(([id])=>id===out.sound_surface)||
        !["theme","album","custom"].includes(out.sound_palette)||
        !["crystal","halo","pearls","wings","tide","prism","orbit","silk"].includes(out.spectrum_style)||
        ![...soundZones,"sound_icon_motion","sound_spill"].every(k=>typeof out[k]==="boolean")||
        !triplet(out.sound_color,1)||!triplet(out.spectrum_mix,2)||
        !finite(out.spectrum_strength,0,1.5)||!finite(out.spectrum_gain,.2,4)||
        !finite(out.spectrum_decay,.3,3)||!finite(out.sound_tempo,.4,2)||
        !["sound_bounce","sound_travel","sound_deform","sound_particles"].every(k=>finite(out[k],0,2)))return null;
      return out;
    }catch{return null;}
  }
  let customSound=null,restoreSound=null;
  try{customSound=readSound(localStorage.getItem(personalKey),true);}catch{}
  function soundPresets(){
    return [...scenes().map(([id,title,icon,desc,style,strength,gain,decay,mix,tempo,particles,travel,deform,bounce,spill,palette])=>[
      icon,title,desc,{...fallbackSound(),sound_surface:id,spectrum_style:style,spectrum_strength:strength,
        spectrum_gain:gain,spectrum_decay:decay,spectrum_mix:mix,sound_tempo:tempo,sound_particles:particles,
        sound_travel:travel,sound_deform:deform,sound_bounce:bounce||1,sound_icon_motion:bounce>0,
        sound_spill:spill,sound_palette:palette}
    ]),["customSound",tr("Свой","Custom"),tr("Ваши сохранённые параметры","Saved personal settings"),customSound]];
  }
  function buildSoundscape() {
    const wrap = document.createElement("section");
    wrap.className = "soundscape";
    wrap.setAttribute("aria-label", tr("Аудиореакция Velor", "Velor audio response"));
    const channel = (key, icon, label, detail) => `
      <button type="button" class="sound-channel" data-channel="${key}" aria-pressed="${cfg[key]}">
        <span class="sound-channel-icon">${window.Prism.row(icon)}</span><span class="sound-channel-text"><b>${label}</b><small>${detail}</small></span>
        <span class="sound-channel-state"></span>
      </button>`;
    const profiles = [
      ["crystal", tr("Кристалл","Crystal")], ["halo", tr("Аура","Aura")],
      ["pearls", tr("Пульс","Pulse")], ["wings", tr("Разлёт","Spread")],
      ["tide",tr("Прилив","Tide")],["prism",tr("Призма","Prism")],["orbit",tr("Орбита","Orbit")],["silk",tr("Шёлк","Silk")]
    ];
    const sample = mode => '<canvas class="style-signal" style="height:38px;max-width:136px;opacity:1" width="272" height="76" data-mode="'+mode+'" aria-hidden="true"></canvas>';
    wrap.innerHTML = `
      <header class="soundscape-head">
        <div class="soundscape-brand"><span class="soundscape-icon">${window.Prism.icon("melody")}</span><span><small>${tr("VELOR · АУДИОРЕАКЦИЯ", "VELOR · AUDIO RESPONSE")}</small><strong>${tr("Звуковая сцена", "Sound scene")}</strong></span></div>
        <div class="input-level" aria-hidden="true"><i id="signalInput"></i></div>
        <div id="sound-live" class="sound-live"><i></i><span>${tr("ТИШИНА", "NO SIGNAL")}</span></div>
      </header>
      <div class="soundscape-summary">
        <p>${tr("Пиковый уровень системного звука управляет движением дока и свечением живых обоев.", "The system audio peak drives dock motion and live-wallpaper glow.")}</p>
        <button class="sound-master" type="button" aria-pressed="${cfg.audio_reactive_dock && cfg.live_wallpaper_audio}"><span></span>${tr("Все зоны", "All zones")}</button>
      </div>
      <div class="scope-shell">
        <div class="resonance-mini" aria-hidden="true">
          <div class="mini-wall"></div>
          <div class="mini-menu"><b>Velor</b><span>◉　◔　12:08</span></div>
          <div class="mini-base"></div>
          <canvas class="signal-view" width="1100" height="264"></canvas>
          <div class="mini-apps"></div>
        </div>
        <div class="scope-tags">
          <strong class="scope-style"></strong>
          <span class="demo-label"></span>
          <button type="button" class="try-audio" aria-pressed="false"></button>
        </div>
        <div class="freq-bank"></div>
      </div>
      <div class="sound-channels">
        ${channel("audio_reactive_dock","dock",tr("Док и индикаторы","Dock & indicators"),tr("Отклик стекла дока","Dock glass response"))}
        <span class="sound-link" aria-hidden="true">${I.link || I.waves}</span>
        ${channel("live_wallpaper_audio","wallpapers",tr("Живые обои","Live wallpaper"),cfg.live_wallpaper_mode==="off"?tr("Включите живые обои","Enable a live wallpaper"):tr("Блики и движение сцены","Light and scene motion"))}
      </div>
      <div class="soundscape-foot">
        <span>${tr("СТИЛЬ РЕАКЦИИ", "RESPONSE STYLE")}</span>
        <span class="sound-source">${tr("Системный звук · микрофон не используется", "System audio · no microphone used")}</span>
      </div>
      <div class="sound-modes" role="group" aria-label="${tr("Стиль аудиореакции","Audio response style")}">
        ${profiles.map(([id,label]) => `<button type="button" data-spectrum="${id}"><span>${sample(id)}</span><b>${label}</b></button>`).join("")}
      </div>`;
    const destinations=soundZones;
    const surfaceBank=document.createElement("select");
    surfaceBank.className="surface-bank";
    for(const [id,title] of surfaces())surfaceBank.add(new Option(title,id));
    surfaceBank.onchange=()=>{restoreSound=currentSound();cfg.sound_surface=surfaceBank.value;scheduleSave();update();};
    for(const [key,icon,title,detail] of [
      ["audio_header","monitor",tr("Панель и плеер","Menu bar and player"),tr("Подсветка верхней панели","Top bar highlights")],
      ["audio_light","sparkles",tr("Свет и стекло","Light and glass"),tr("Грани окна и ореолы значков","Window edges and icon halos")]]){
      wrap.querySelector(".sound-channels").insertAdjacentHTML("beforeend",channel(key,icon,title,detail));
    }
    const miniature=wrap.querySelector(".resonance-mini");
    miniature.querySelector(".mini-wall").style.backgroundImage="url("+window.VelorStage.artwork(cfg)+")";
    const iconTray=miniature.querySelector(".mini-apps");
    const icons=state.app_icons||[];
    ["wallpapers","appearance","melody","velor","animations","dock","system"].forEach((id,i)=>{
      const app=document.createElement("span");
      const pin=icons[i>3?i-1:i];
      if(id==="velor"||pin){
        const image=document.createElement("img");image.src=id==="velor"?"assets/logo.png":pin;image.alt="";
        app.append(image);
      }else app.innerHTML=window.Prism.icon(id);
      iconTray.append(app);
    });
    const presets=document.createElement("section");
    presets.className="sound-presets";
    presets.innerHTML='<div class="preset-actions"><b>'+tr("Готовые сцены","Scene presets")+'</b><button type="button" class="sound-revert">'+tr("Вернуть","Revert")+'</button><button type="button" class="sound-store">'+tr("Сохранить свой","Save custom")+'</button></div><div class="preset-options" role="group"></div><p role="status" class="preset-info"></p>';
    const options=presets.querySelector(".preset-options");
    const storeButton=presets.querySelector(".sound-store"),resetButton=presets.querySelector(".sound-revert");
    const info=presets.querySelector(".preset-info");
    options.setAttribute("aria-label",tr("Характер отклика","Response presets"));
    const matches=(a,b)=>b&&Object.keys(a).every(key=>{
      const eq=(x,y)=>typeof x==="number"?Math.abs(x-y)<.001:x===y;
      return Array.isArray(a[key])?a[key].every((x,i)=>eq(x,b[key][i])):eq(a[key],b[key]);
    });
    const syncPresets=()=>{
      const snapshot=currentSound();
      const items=soundPresets();
      const chosen=items.find(item=>matches(snapshot,item[3]));
      for (const [i,b] of [...options.children].entries()){
        b.setAttribute("aria-pressed",String(chosen===items[i]));
        b.disabled=!items[i][3];
      }
      resetButton.disabled=!restoreSound||matches(snapshot,restoreSound);
      storeButton.disabled=!!matches(snapshot,customSound);
      const base=surfaces().find(entry=>entry[0]===snapshot.sound_surface);
      info.textContent=chosen?.[2]||base?.[2]||tr("Ручная настройка","Manual settings");
    };
    const applySound=values=>{
      if(!values||matches(currentSound(),values))return;
      restoreSound=currentSound();
      Object.assign(cfg,structuredClone(values));
      scheduleSave();
      for(const render of refreshers)render();
      window.VelorStage.sync(cfg,curTheme());
      update();
    };
    soundPresets().forEach(([icon,title,desc],i)=>{
      const b=document.createElement("button");b.type="button";b.title=desc;
      b.innerHTML=window.Prism.icon(icon)+"<span>"+title+"</span>";
      b.dataset.scene=scenes()[i]?.[0]||"custom";
      b.onclick=()=>applySound(soundPresets()[i][3]);
      options.append(b);
    });
    resetButton.onclick=()=>applySound(restoreSound);
    storeButton.onclick=()=>{
      customSound=currentSound();
      syncPresets();
      try{
        localStorage.setItem(personalKey,JSON.stringify(customSound));
        info.textContent=tr("Свой пресет сохранён","Custom preset saved");
      }catch{
        info.textContent=tr("Пресет доступен до закрытия окна","Available until this window closes");
      }
    };
    wrap.addEventListener("input",syncPresets);
    wrap.querySelector(".scope-shell").after(presets);
    const controls=document.createElement("section");
    controls.className="sound-tuning";
    const heading=(title,sub)=>{
      const el=document.createElement("header");el.className="tuning-title";
      const b=document.createElement("b");b.textContent=title;
      const note=document.createElement("small");note.textContent=sub;
      el.append(b,note);return el;
    };
    const picker=(title,input)=>{
      const el=document.createElement("label");el.className="tuning-pick";
      const span=document.createElement("span");span.textContent=title;
      el.append(span,input);input.setAttribute("aria-label",title);return el;
    };
    const palette=document.createElement("select");
    for(const [id,label] of [["theme",tr("Тема","Theme")],["album",tr("Обложка","Cover art")],["custom",tr("Свой цвет","Custom colour")]])palette.add(new Option(label,id));
    const color=document.createElement("input");color.type="color";color.className="color-pick";
    color.setAttribute("aria-label",tr("Цвет свечения","Lighting colour"));
    palette.onchange=()=>{restoreSound=currentSound();cfg.sound_palette=palette.value;scheduleSave();update();};
    color.onpointerdown=()=>{restoreSound=currentSound();};
    color.oninput=()=>{cfg.sound_color=fromHex(color.value);scheduleSave();syncPresets();};
    const pickers=document.createElement("div");pickers.className="tuning-selects";
    pickers.append(picker(tr("Эффект","Effect"),surfaceBank),picker(tr("Палитра","Palette"),palette),color);
    const diagPalette=document.createElement("p");diagPalette.id="paletteSource";
    controls.append(heading(tr("Свет и движение","Light and motion"),tr("Меняйте эффект, сохраняя свой микс.","Change the effect without changing the mix.")),pickers,diagPalette);
    const modes=wrap.querySelector(".sound-modes"),modesHead=wrap.querySelector(".soundscape-foot");
    controls.append(modesHead,modes);
    wrap.append(controls);
    const refreshers=[];
    const settings=(name,label,minimum,maximum,description,group=controls,index=null)=>{
      const value=()=>index===null?(cfg[name]??fallbackSound()[name]):(cfg[name]?.[index]??1);
      const fmt=name==="spectrum_strength"?v=>Math.round(100*v)+"%":v=>v.toFixed(2)+"×";
      const row=makeSliderRow("waves",label,value(),minimum,maximum,.05,fmt,v=>{
        if(index===null)cfg[name]=v;
        else{cfg[name]=[...(cfg[name]||[1,1,1])];cfg[name][index]=v;}
        scheduleSave();
      });
      const slider=row.querySelector("input");
      slider.addEventListener("pointerdown",()=>{restoreSound=currentSound();});
      slider.addEventListener("keydown",e=>{if(!e.repeat&&/^(Arrow|Home|End|Page)/.test(e.key))restoreSound=currentSound();});
      if(description){
        const hint=document.createElement("small");hint.className="row-hint";hint.textContent=description;
        row.querySelector(".row-text").append(hint);
      }
      refreshers.push(()=>{
        const n=value();slider.value=n;slider.style.setProperty("--pct",100*(n-minimum)/(maximum-minimum)+"%");
        row.querySelector(".val-pill").textContent=fmt(n);slider.setAttribute("aria-valuetext",fmt(n));
      });
      group.append(row);return row;
    };
    settings("spectrum_strength",tr("Интенсивность отклика","Response intensity"),0,1.5,tr("Яркость всех эффектов","Brightness of all effects"));
    settings("sound_tempo",tr("Темп","Tempo"),.4,2,tr("Скорость движения света","Speed of moving light"));
    const toggle=(key,icon,title,note)=>{
      const row=makeToggleRow(icon,title,note,!!cfg[key],v=>{restoreSound=currentSound();cfg[key]=v;scheduleSave();update();});
      row.classList.add("motion-control");
      refreshers.push(()=>{const b=row.querySelector("button");b.classList.toggle("on",!!cfg[key]);b.setAttribute("aria-checked",String(!!cfg[key]));});
      controls.append(row);return row;
    };
    const motion=toggle("sound_icon_motion","dock",tr("Волна значков","Icon wave"),tr("Плавный подъём в такт басу","Gentle lift on each beat"));
    const bounce=settings("sound_bounce",tr("Высота подъёма","Lift"),0,2,tr("Амплитуда движения значков","Range of icon movement"));
    toggle("sound_spill","sparkles",tr("Свет за краями дока","Spill beyond the dock"),tr("Разрешить блики и частицы за стеклом","Allow light and particles outside the glass"));
    settings("sound_deform",tr("Пластичность","Flex"),0,2,tr("Изменение формы стекла","How far the glass bends"));
    settings("sound_travel",tr("Размах","Travel"),0,2,tr("Дальность световых импульсов","How far pulses travel"));
    settings("sound_particles",tr("Частицы","Particles"),0,2,tr("Плотность световых искр","Density of sparks"));
    controls.append(heading(tr("Реакция на звук","Audio response"),tr("Громкость музыки не меняется.","Music volume stays the same.")));
    settings("spectrum_gain",tr("Чувствительность","Sensitivity"),.2,4,tr("Отклик на тихие звуки","Response to quiet sounds"));
    settings("spectrum_decay",tr("Затухание","Decay"),.3,3,tr("Время исчезновения света","How long light lingers"));
    tr(["Бас","Середина","Высокие"],["Bass","Midrange","Treble"]).forEach((title,i)=>settings("spectrum_mix",title,0,2,null,controls,i));
    const share=document.createElement("details");share.className="sound-share";
    share.innerHTML='<summary>'+tr("Поделиться сценой","Share a scene")+'</summary><p>'+tr("Скопируйте код или вставьте другой и нажмите «Применить».","Copy the code or paste another and select Apply.")+'</p><textarea rows="4" spellcheck="false" maxlength="8192" aria-label="JSON"></textarea><div><button type="button">'+tr("Выделить мой код","Select my code")+'</button><button type="button">'+tr("Применить","Apply")+'</button><span role="status"></span></div>';
    const area=share.querySelector("textarea"),msg=share.querySelector("span");
    const exportText=()=>{area.value=JSON.stringify(currentSound());msg.textContent="";};
    share.ontoggle=()=>{if(share.open)exportText();};
    share.querySelector("button").onclick=()=>{exportText();area.focus();area.select();};
    share.querySelector("button:last-of-type").onclick=()=>{
      const scene=readSound(area.value);
      if(!scene){msg.textContent=tr("Проверьте код сцены","Invalid scene code");return;}
      applySound(scene);msg.textContent=tr("Сцена применена","Scene applied");
    };
    controls.append(share);
    const test=wrap.querySelector(".try-audio");
    wrap.querySelector(".demo-label").textContent=tr("Демонстрация · без звука","Visual demo · silent");
    test.dataset.start=tr("Демо · 5 сек","Demo · 5s");
    test.dataset.stop=tr("Остановить","Stop");
    test.textContent=test.dataset.start;
    const bank=wrap.querySelector(".freq-bank");
    for(const label of tr(["Бас","Середина","Высокие"],["Bass","Midrange","Treble"])){
      const track=document.createElement("div");track.className="freq-track";
      track.innerHTML="<span>"+label+"</span><div><i></i></div><output aria-live='off'>0%</output>";
      bank.append(track);
    }
    const diag=document.createElement("p");diag.id="audioStatus";wrap.querySelector(".soundscape-summary p").replaceWith(diag);
    audioStatus(diag,state.stats);
    const update=()=>{
      syncPresets();
      const surface=surfaces().find(([id])=>id===cfg.sound_surface)||surfaces().find(([id])=>id==="aurora");
      const classic=surface[0]==="classic";
      surfaceBank.value=surface[0];palette.value=cfg.sound_palette||"theme";
      color.hidden=palette.value!=="custom";color.value=toHex(cfg.sound_color||fallbackSound().sound_color);
      diagPalette.hidden=palette.value!=="album";
      bounce.hidden=!cfg.sound_icon_motion;
      modes.hidden=modesHead.hidden=!classic;
      const paused=cfg.animation_preset==="reduce_motion"||matchMedia("(prefers-reduced-motion:reduce)").matches;
      if(paused)motion.querySelector(".row-hint").textContent=tr("Движение отключено в режиме уменьшенной анимации.","Motion is paused while reduced motion is on.");
      else if(!cfg.audio_reactive_dock)motion.querySelector(".row-hint").textContent=tr("Для движения включите зону «Док и индикаторы».","Enable Dock & indicators for icon movement.");
      else motion.querySelector(".row-hint").textContent=tr("Значки слегка приподнимаются на сильной доле.","Icons lift gently on a strong beat.");
      motion.querySelector("button").classList.toggle("on",!!cfg.sound_icon_motion);
      motion.querySelector("button").setAttribute("aria-checked",String(!!cfg.sound_icon_motion));
      wrap.querySelector(".scope-style").textContent=!classic?surface[1]:(profiles.find(([id])=>id===cfg.spectrum_style)||profiles[0])[1];
      audioStatus(diag,state.stats);
      const both = destinations.every(key=>cfg[key]??true);
      wrap.classList.toggle("active", both);
      wrap.querySelector(".sound-master").setAttribute("aria-pressed",String(both));
      wrap.querySelectorAll(".sound-channel").forEach(b => b.setAttribute("aria-pressed",String(cfg[b.dataset.channel]??true)));
      wrap.querySelectorAll(".sound-modes button").forEach(b => b.setAttribute("aria-pressed",String((cfg.spectrum_style ?? "crystal") === b.dataset.spectrum)));
    };
    wrap.querySelector(".sound-master").addEventListener("click",() => {
      restoreSound=currentSound();
      const on = !destinations.every(key=>cfg[key]??true);
      destinations.forEach(key=>cfg[key]=on);
      scheduleSave(); window.VelorStage.sync(cfg,curTheme()); update();
    });
    wrap.querySelectorAll(".sound-channel").forEach(b => b.addEventListener("click",() => {
      restoreSound=currentSound();
      const key = b.dataset.channel; cfg[key] = !(cfg[key]??true); scheduleSave(); window.VelorStage.sync(cfg,curTheme()); update();
    }));
    wrap.querySelectorAll(".sound-modes button").forEach(b => b.addEventListener("click",() => {
      restoreSound=currentSound();cfg.sound_surface="classic";cfg.spectrum_style = b.dataset.spectrum;
      scheduleSave(); update();
    }));
    update();
    return wrap;
  }

  function buildWallpapers() {
    const frag = document.createDocumentFragment();
    frag.appendChild(sec(t("live-bg-heading"), "Интерактивные шейдеры"));
    const lg = document.createElement("div"); lg.className = "live-grid";
    [["off", "live-bg-off", null], ["liquid_mesh", "live-bg-mesh", "assets/previews/live_mesh.png"], ["aurora_wave", "live-bg-aurora", "assets/previews/live_aurora.png"], ["glass_rain", "live-bg-rain", "assets/previews/live_rain.png"], ["star_parallax", "live-bg-stars", "assets/previews/live_stars.png"]].forEach(([id, key, src]) => {
      const b = document.createElement("button");
      b.className = "media-card" + (cfg.live_wallpaper_mode === id ? " active" : "");
      b.innerHTML = `<div class="media-thumb spot">${src ? `<img src="${src}" alt="" />` : I.ban}<span class="check-badge">${I.check}</span></div><span class="media-label">${t(key)}</span>`;
      b.addEventListener("click", () => {
        cfg.live_wallpaper_mode = id; updateWavePicker(); scheduleSave();
        lg.querySelectorAll(".media-card").forEach((x) => x.classList.remove("active")); b.classList.add("active");
      });
      audition(b, () => ({...cfg, live_wallpaper_mode:id}));
      lg.appendChild(b);
    });
    frag.appendChild(lg);
    const wave=card(),wavePicker=document.createElement("input"),reset=document.createElement("button");
    wavePicker.type="color";wavePicker.className="color-pick";
    const title=tr("Цвет волн","Wave colour");
    wavePicker.setAttribute("aria-label",title);
    reset.className="btn";reset.textContent=tr("Из темы","Use theme");
    wave.innerHTML='<div class="row"><span class="row-label">'+title+'</span></div>';
    wave.firstChild.append(wavePicker,reset);
    function updateWavePicker(){
      wave.style.display=cfg.live_wallpaper_mode==="liquid_mesh"?"":"none";
      wavePicker.value=toHex(cfg.waves_custom?cfg.waves_color:curTheme().accent.slice(0,3));
      reset.disabled=!cfg.waves_custom;
    }
    wavePicker.oninput=()=>{cfg.waves_color=fromHex(wavePicker.value);cfg.waves_custom=true;reset.disabled=false;scheduleSave();};
    reset.onclick=()=>{cfg.waves_custom=false;updateWavePicker();scheduleSave();};
    updateWavePicker();frag.append(wave);

    const c = card(); c.style.marginTop = "12px";
    c.appendChild(makeSliderRow("gauge", t("settings-live-speed"), cfg.live_wallpaper_speed, 0.2, 2.5, 0.05, (v) => `${v.toFixed(2)}×`, (v) => { cfg.live_wallpaper_speed = v; scheduleSave(); }));
    c.appendChild(makeSliderRow("sun", t("live-bg-intensity"), cfg.live_wallpaper_intensity ?? 1, 0.4, 2.0, 0.05, (v) => `${Math.round(v * 100)}%`, (v) => { cfg.live_wallpaper_intensity = v; scheduleSave(); }));
    c.appendChild(makeSliderRow("bloom", t("live-bg-bloom"), cfg.live_wallpaper_bloom ?? 1, 0, 1.5, 0.05, (v) => `${Math.round(v * 100)}%`, (v) => { cfg.live_wallpaper_bloom = v; scheduleSave(); }));
    c.appendChild(makeSliderRow("interact", t("live-bg-interactive"), cfg.live_wallpaper_interactive ?? 1, 0, 1.5, 0.05, (v) => `${Math.round(v * 100)}%`, (v) => { cfg.live_wallpaper_interactive = v; scheduleSave(); }));
    c.appendChild(segCol(tr("Предел частоты обоев, кадр/с","Wallpaper frame limit, FPS"),[30,60,90,120].map(v=>[String(v),v]),cfg.wallpaper_fps??60,v=>{cfg.wallpaper_fps=v;scheduleSave();}));
    c.appendChild(makeSliderRow("sparkles", t("live-bg-detail"), cfg.live_wallpaper_detail ?? 1, 0, 1.5, 0.05, (v) => `${Math.round(v * 100)}%`, (v) => { cfg.live_wallpaper_detail = v; scheduleSave(); }));
    c.appendChild(makeToggleRow("music", t("live-bg-audio"), "Мягкая реакция обоев на музыку и бит", cfg.live_wallpaper_audio, (v) => { cfg.live_wallpaper_audio = v; scheduleSave(); }));
    frag.appendChild(c);

    frag.appendChild(sec(t("wallpaper-section-desc"), `${(state.wallpapers || []).length} пресетов`));
    const wg = document.createElement("div"); wg.className = "wp-grid";
    (state.wallpapers || []).forEach((w) => {
      const b = document.createElement("button");
      b.className = "media-card" + (cfg.active_wallpaper === w.id ? " active" : "");
      b.innerHTML = `<div class="media-thumb spot"><img src="assets/wallpapers/${w.id}.jpg" alt="" /><span class="check-badge">${I.check}</span></div><span class="media-label">${w.label}</span>`;
      b.addEventListener("click", () => send({ cmd: "apply_wallpaper", id: w.id }));
      wg.appendChild(b);
    });
    frag.appendChild(wg);

    const br = document.createElement("div"); br.className = "btn-row";
    const pick = document.createElement("button"); pick.className = "btn spot"; pick.innerHTML = `${I.image}<span>${t("wallpaper-pick-custom")}</span>`;
    pick.addEventListener("click", () => send({ cmd: "pick_wallpaper" }));
    const rst = document.createElement("button"); rst.className = "btn spot"; rst.innerHTML = `${I.rotate}<span>${t("wallpaper-restore")}</span>`;
    rst.addEventListener("click", () => send({ cmd: "restore_wallpaper" }));
    br.append(pick, rst); frag.appendChild(br);
    return frag;
  }

  const shortcutTitle = () => tr("Поиск Spotlight", "Spotlight search");
  function updateShortcutStatus(el) {
    if (!el) return;
    const s = state.stats;
    const key = cfg.spotlight_shortcut ?? "alt_space";
    const outOfSync = s?.spotlight_shortcut !== key;
    const conflict = !outOfSync && key !== "disabled" && !s.spotlight_registered;
    const msg = !s ? tr("Запустите Velor для проверки сочетания.", "Start Velor to check the shortcut.")
      : outOfSync ? tr("Ожидаем подтверждения от Velor…", "Waiting for Velor to confirm…")
      : conflict ? tr("Сочетание недоступно. Выберите другое или освободите его в другой программе.", "Shortcut unavailable. Choose another or free it in the other app.")
      : key === "disabled" ? tr("Velor не перехватывает сочетание для поиска.", "Velor is not using a search shortcut.")
      : tr("Сочетание активно.", "Shortcut active.");
    el.style.color = conflict ? "#ffbc82" : "";
    if (el.textContent !== msg) el.textContent = msg;
  }

  function updatePanelStatus(el) {
    if (!el) return;
    const s = state.stats;
    const requested = cfg.taskbar_mode === "replace_windows";
    const msg = s?.replacement_ready == null
      ? tr("Режим проверяется при запуске Velor.", "The panel mode is checked when Velor starts.")
      : s.replacement_ready
      ? tr("Панель заменена. При выходе Velor вернёт панель Windows.", "Velor is active. The Windows taskbar returns on exit.")
      : s.safe_mode
      ? tr("В безопасном режиме остаётся панель Windows.", "Safe mode keeps the Windows taskbar.")
      : requested
      ? tr("Замена не подтверждена. Панель Windows остаётся доступной.", "Replacement is not confirmed. The Windows taskbar remains available.")
      : tr("Работает панель Windows. Клавиша Win открывает «Пуск» Windows.", "The Windows taskbar is active. Win opens Windows Start.");
    el.style.color = requested && s?.replacement_ready === false ? "#ffbc82" : "";
    if (el.textContent !== msg) el.textContent = msg;
  }

  function buildDock() {
    const frag = document.createDocumentFragment();
    const c1 = card();
    c1.appendChild(segCol(t("settings-dock-layout-row"), [[t("layout-short-dual-bar"), "dual_bar"], [t("layout-short-floating-dock"), "floating_dock"], [t("layout-short-split-islands"), "split_islands"], [t("layout-short-full-taskbar"), "full_taskbar"]], cfg.layout, (v) => { cfg.layout = v; scheduleSave(); }));
    c1.appendChild(segCol(t("settings-dock-pos-row"), [[t("pos-bottom"), "bottom"], [t("pos-top"), "top"], [t("pos-left"), "left"], [t("pos-right"), "right"]], cfg.position, (v) => { cfg.position = v; scheduleSave(); }));
    const panelStatus = document.createElement("span");
    panelStatus.id = "panelStatus";
    panelStatus.className = "row-hint";
    panelStatus.setAttribute("role","status");
    const panel = segCol(t("menu-taskbar-mode"), [[tr("Оставить панель Windows", "Keep Windows taskbar"), "keep_windows"], [tr("Заменить на Velor", "Replace with Velor"), "replace_windows"]], cfg.taskbar_mode, v => {
      cfg.taskbar_mode = v;
      updatePanelStatus(panelStatus);
      scheduleSave();
    });
    updatePanelStatus(panelStatus);
    panel.append(panelStatus);
    c1.append(panel);
    frag.appendChild(c1);
    frag.appendChild(sec(tr("Клавиатура", "Keyboard")));
    const keyboard = card();
    const status = document.createElement("span");
    status.id = "shortcutStatus";
    status.className = "row-hint";
    status.setAttribute("role", "status");
    const shortcuts = segCol(shortcutTitle(), [["Alt+Space", "alt_space"], ["Ctrl+Alt+Space", "ctrl_alt_space"], [tr("Выкл.", "Off"), "disabled"]], cfg.spotlight_shortcut ?? "alt_space", v => {
      cfg.spotlight_shortcut = v;
      updateShortcutStatus(status);
      scheduleSave();
    });
    shortcuts.append(status);
    updateShortcutStatus(status);
    keyboard.append(shortcuts);
    keyboard.appendChild(segCol(t("settings-win-key"), [[t("win-key-native"), "native_start"], [t("win-key-velor"), "velor_launcher"]], cfg.win_key_action, (v) => { cfg.win_key_action = v; scheduleSave(); }));
    keyboard.appendChild(makeToggleRow("monitor", tr("Переключатель Velor · Alt+Tab", "Velor switcher · Alt+Tab"), tr("Экспериментально. Удерживайте левый Alt для просмотра окон. Esc отменяет выбор.", "Experimental. Hold left Alt to preview windows. Esc cancels."), Boolean(cfg.velor_alt_tab), (v) => { cfg.velor_alt_tab = v; scheduleSave(); }));
    frag.appendChild(keyboard);

    frag.appendChild(sec(t("settings-dock-section"), tr("Размеры и отклик", "Size and response")));
    const c2 = card();
    c2.appendChild(makeSliderRow("shapes", t("settings-icon-size"), cfg.icon_size_dip, 32, 68, 1, (v) => `${Math.round(v)} px`, (v) => { cfg.icon_size_dip = v; scheduleSave(); }));
    c2.appendChild(makeSliderRow("layers", t("settings-spacing"), cfg.icon_spacing_dip, 2, 20, 1, (v) => `${Math.round(v)} px`, (v) => { cfg.icon_spacing_dip = v; scheduleSave(); }));
    c2.appendChild(makeSliderRow("cursor", t("settings-magnification"), cfg.magnification_scale, 1.0, 2.0, 0.05, (v) => `${v.toFixed(2)}×`, (v) => { cfg.magnification_scale = v; scheduleSave(); }));
    c2.appendChild(makeSliderRow("droplet", t("settings-mag-radius"), cfg.magnification_radius_dip, 70, 240, 5, (v) => `${Math.round(v)} px`, (v) => { cfg.magnification_radius_dip = v; scheduleSave(); }));
    frag.appendChild(c2);

    frag.appendChild(sec(t("settings-glass-section"), "Liquid Glass"));
    const cg = card();
    cg.appendChild(makeSliderRow("opacity", t("settings-dock-opacity"), cfg.dock_opacity ?? 1, 0.15, 1, 0.01, (v) => `${Math.round(v * 100)}%`, (v) => { cfg.dock_opacity = v; scheduleSave(); }));
    cg.appendChild(makeSliderRow("blur", t("settings-dock-blur"), cfg.dock_blur ?? 1, 0, 2, 0.05, (v) => `${Math.round(v * 100)}%`, (v) => { cfg.dock_blur = v; scheduleSave(); }));
    cg.appendChild(makeSliderRow("radius", t("settings-dock-radius"), cfg.dock_corner_radius ?? 0, 0, 36, 1, (v) => (v < 0.5 ? t("settings-opt-auto") : `${Math.round(v)} px`), (v) => { cfg.dock_corner_radius = v; scheduleSave(); }));
    cg.appendChild(makeSliderRow("prism", t("settings-glass-refraction"), cfg.glass_refraction ?? 1, 0, 2.5, 0.05, (v) => `${Math.round(v * 100)}%`, (v) => { cfg.glass_refraction = v; scheduleSave(); }));
    cg.appendChild(makeSliderRow("sparkles", t("settings-glass-chromatic"), cfg.glass_chromatic ?? 1, 0, 2.5, 0.05, (v) => `${Math.round(v * 100)}%`, (v) => { cfg.glass_chromatic = v; scheduleSave(); }));
    cg.appendChild(makeSliderRow("sun", t("settings-glass-specular"), cfg.glass_specular ?? 1, 0, 2.5, 0.05, (v) => `${Math.round(v * 100)}%`, (v) => { cfg.glass_specular = v; scheduleSave(); }));
    cg.appendChild(makeToggleRow("tint", t("settings-dock-tint"), "Заменить оттенок стекла активной темы своим цветом", cfg.dock_tint_enabled, (v) => { cfg.dock_tint_enabled = v; scheduleSave(); renderPage(true); }));
    if (cfg.dock_tint_enabled) {
      const r = document.createElement("div"); r.className = "row";
      r.innerHTML = `<div class="row-left"><span class="row-ico">${I.tint}</span><span class="row-label">${t("settings-dock-tint-color")}</span></div><input type="color" class="color-pick" value="${toHex(cfg.dock_tint_color || [0.1, 0.12, 0.18])}" />`;
      r.querySelector("input").addEventListener("input", (e) => { cfg.dock_tint_color = fromHex(e.target.value); scheduleSave(); });
      cg.appendChild(r);
    }
    frag.appendChild(cg);

    frag.appendChild(sec(t("ind-heading"), "5 стилей"));
    const ig = document.createElement("div"); ig.className = "ind-grid";
    [["pill", "ind-pill", `<div class="ind-pill"></div>`], ["dot", "ind-dot", `<div class="ind-dot"></div>`], ["line", "ind-line", `<div class="ind-line"></div>`], ["ring", "ind-ring", `<div class="ind-ring"></div>`], ["glow_bar", "ind-glow", `<div class="ind-glow"></div>`]].forEach(([id, key, html]) => {
      const b = document.createElement("button");
      b.className = "ind-card spot" + (cfg.indicator_style === id ? " active" : "");
      b.innerHTML = `<div class="ind-sample-icon"></div>${html}<span class="media-label">${t(key)}</span>`;
      b.addEventListener("click", () => {
        cfg.indicator_style = id; scheduleSave();
        ig.querySelectorAll(".ind-card").forEach((x) => x.classList.remove("active")); b.classList.add("active");
      });
      ig.appendChild(b);
    });
    frag.appendChild(ig);

    const c3 = card(); c3.style.marginTop = "14px";
    c3.appendChild(makeToggleRow("eye", t("settings-smart-autohide"), "Прячет док, когда окно развёрнуто", cfg.smart_autohide, (v) => { cfg.smart_autohide = v; scheduleSave(); }));
    c3.appendChild(makeToggleRow("layers", t("settings-window-previews"), "Живые миниатюры окон при наведении", cfg.window_previews_enabled, (v) => { cfg.window_previews_enabled = v; scheduleSave(); }));
    c3.appendChild(makeToggleRow("sparkles", t("settings-topbar-transparent"), "Чистое прозрачное стекло без подложки", cfg.top_bar_transparent, (v) => { cfg.top_bar_transparent = v; scheduleSave(); }));
    frag.appendChild(c3);
    return frag;
  }

  function buildAnimations() {
    const frag = document.createDocumentFragment();
    frag.appendChild(buildSoundscape());
    frag.appendChild(sec(t("settings-section-motion"), tr("Физика пружин","Spring motion")));
    const c1 = card();
    c1.appendChild(segCol(null, [["Airy", "airy"], ["macOS", "mac_os"], ["Snappy", "snappy"], ["Jelly", "jelly"], ["Magnetic", "magnetic"], ["Reduce", "reduce_motion"]], cfg.animation_preset, (v) => { cfg.animation_preset = v; scheduleSave(); }));
    frag.appendChild(c1);

    frag.appendChild(sec(t("settings-section-glow"), tr("Свечение и отклик","Glow and response")));
    const c2 = card();
    c2.id="glowEditor";
    c2.appendChild(segCol(null, [[t("glow-auto"), "auto"], [t("glow-bloom"), "soft_bloom"], [t("glow-flow"), "liquid_flow"], [t("glow-neon"), "neon_ring"], [t("glow-prism"), "aurora_prism"], [t("glow-pulse"), "pulse_wave"], [t("glow-off"), "off"]], cfg.glow_effect, (v) => { cfg.glow_effect = v; scheduleSave(); }));
    c2.appendChild(segCol(null, [[t("glow-color-theme"), "theme"], [t("glow-color-icon"), "icon_adaptive"], [t("glow-color-custom"), "custom"]], cfg.glow_color_mode, (v) => { cfg.glow_color_mode = v; scheduleSave(); renderPage(true); }));
    if (cfg.glow_color_mode === "custom") {
      const r = document.createElement("div"); r.className = "row";
      r.innerHTML = `<div class="row-left"><span class="row-ico">${I.palette}</span><span class="row-label">${t("settings-glow-color")}</span></div><input type="color" class="color-pick" value="${toHex(cfg.glow_custom_color || [0.3, 0.6, 1])}" />`;
      r.querySelector("input").addEventListener("input", (e) => { cfg.glow_custom_color = fromHex(e.target.value); scheduleSave(); });
      c2.appendChild(r);
    }
    c2.appendChild(makeSliderRow("zap", t("settings-glow-intensity"), cfg.glow_intensity, 0, 1.5, 0.05, (v) => `${Math.round(v * 100)}%`, (v) => { cfg.glow_intensity = v; scheduleSave(); }));
    c2.appendChild(makeSliderRow("droplet", t("settings-glow-radius"), cfg.glow_radius, 0.5, 1.6, 0.05, (v) => `${Math.round(v * 100)}%`, (v) => { cfg.glow_radius = v; scheduleSave(); }));
    c2.appendChild(makeSliderRow("gauge", t("settings-glow-speed"), cfg.glow_speed, 0.2, 2.5, 0.05, (v) => `${v.toFixed(2)}×`, (v) => { cfg.glow_speed = v; scheduleSave(); }));
    c2.appendChild(makeToggleRow("waves", t("settings-glow-idle-flow"), "Мягкое перетекание света в покое", cfg.glow_idle_flow, (v) => { cfg.glow_idle_flow = v; scheduleSave(); }));
    frag.appendChild(c2);

    frag.appendChild(sec(t("click-fx-heading"), "Реакция на клик"));
    const c3 = card();
    c3.appendChild(segCol(null, [[t("click-fx-ripple"), "ripple"], [t("click-fx-pulse"), "pulse_glow"], [t("click-fx-spark"), "spark_burst"], [t("glow-off"), "off"]], cfg.click_fx_style, (v) => { cfg.click_fx_style = v; scheduleSave(); }));
    c3.appendChild(makeToggleRow("cursor", t("settings-click-ripple"), "Волна и подсветка при нажатии на иконку", cfg.click_ripple_enabled, (v) => { cfg.click_ripple_enabled = v; scheduleSave(); }));

    frag.appendChild(c3);

    return frag;
  }

  function buildDisplay() {
    const frag = document.createDocumentFragment();
    frag.appendChild(sec(t("settings-section-monitors")));
    const c1 = card();
    c1.appendChild(makeToggleRow("dock",tr("Док на дополнительных экранах","Dock on additional displays"),tr("Общие приложения, отдельное наведение и скрытие на каждом экране","Shared apps with independent hover and hiding on each display"),!!cfg.display.multi_monitor_docks,v=>{cfg.display.multi_monitor_docks=v;scheduleSave();}));
    c1.appendChild(makeToggleRow("monitor", t("settings-multi-monitor"), tr("Верхняя панель на дополнительных дисплеях в режиме двух панелей","Show the upper bar on additional displays in Dual Bar mode"), cfg.display.multi_monitor_bars, (v) => { cfg.display.multi_monitor_bars = v; scheduleSave(); }));
    c1.appendChild(makeToggleRow("layers", t("settings-all-monitor-windows"), tr("Показывать окна со всех дисплеев","Include windows from all displays"), cfg.display.show_windows_all_monitors, (v) => { cfg.display.show_windows_all_monitors = v; scheduleSave(); }));
    c1.appendChild(makeToggleRow("shapes", t("settings-virtual-desktops"), tr("Фильтровать окна по активному рабочему столу","Limit windows to the current desktop"), cfg.virtual_desktop_filter, (v) => { cfg.virtual_desktop_filter = v; scheduleSave(); }));
    frag.appendChild(c1);

    frag.appendChild(sec(t("cc-game-guard")));
    const c2 = card();
    c2.appendChild(makeToggleRow("shield", t("cc-game-guard"), tr("Приостанавливает эффекты во время игр","Pause effects during games"), cfg.game_guard.enabled, (v) => { cfg.game_guard.enabled = v; scheduleSave(); }));
    c2.appendChild(makeToggleRow("display", t("settings-per-monitor-guard"), tr("Пауза только на мониторе с игрой","Pause only on the display running a game"), cfg.game_guard.per_monitor, (v) => { cfg.game_guard.per_monitor = v; scheduleSave(); }));
    frag.appendChild(c2);

    frag.appendChild(sec(t("settings-section-oled")));
    const c3 = card();
    c3.appendChild(makeToggleRow("moon", t("settings-oled-care"), tr("Защита пикселей сдвигом и мягким затуханием","Protect pixels with gentle dimming and shifting"), cfg.display.oled_care_enabled, (v) => { cfg.display.oled_care_enabled = v; scheduleSave(); renderPage(true); }));
    if (cfg.display.oled_care_enabled) {
      c3.appendChild(makeSliderRow("sun", t("settings-oled-dim"), cfg.display.oled_idle_dim, 0.4, 1.0, 0.02, (v) => `${Math.round(v * 100)}%`, (v) => { cfg.display.oled_idle_dim = v; scheduleSave(); }));
    }
    c3.appendChild(makeToggleRow("gauge", t("settings-perf-hud"), tr("Показывает FPS и время кадра в баре","Show FPS and frame time in the bar"), cfg.perf_hud_enabled, (v) => { cfg.perf_hud_enabled = v; scheduleSave(); }));
    frag.appendChild(c3);
    return frag;
  }

  function telemetryHtml() {
    const s = state.stats;
    if (!s) return `<div class="row"><span class="row-label" style="color:var(--text-3)">${t("settings-offline-badge")}</span></div>`;
    return `<div class="metrics-grid">
      <div class="metric-tile"><span class="metric-k">FPS</span><span class="metric-v">${Math.round(s.fps_estimate)}</span></div>
      <div class="metric-tile"><span class="metric-k">GPU</span><span class="metric-v">${s.gpu_frame_ms?.toFixed(2) ?? "—"} ms</span></div>
      <div class="metric-tile"><span class="metric-k">RAM</span><span class="metric-v">${Math.round(s.working_set_mb)} MB</span></div>
      <div class="metric-tile"><span class="metric-k">${tr("Окна","Windows")}</span><span class="metric-v">${s.window_count}</span></div>
    </div>`;
  }

  let releaseState=["idle"];
  window.__velorRelease=result=>{releaseState=result;paintRelease();};
  function paintRelease(){
    const button=$("checkRelease");if(!button)return;
    const [stage,version,zip]=releaseState;
    button.disabled=["checking","getting"].includes(stage);
    button.textContent=({checking:tr("Проверяем…","Checking…"),getting:tr("Загрузка…","Downloading…"),
      available:zip?tr("Скачать ZIP","Download ZIP"):tr("Открыть установщик","Open installer")})[stage]||tr("Проверить обновления","Check for updates");
    $("releaseNote").textContent=({available:"Velor "+version,current:tr("Установлена актуальная версия","Up to date"),
      failed:tr("Не удалось проверить выпуск или файл. Повторите попытку.","Could not verify release or file. Try again."),
      opened:tr("Файл проверен и открыт. Закройте Velor перед заменой файлов.","File verified and opened. Exit Velor before replacing files.")})[stage]||tr("Стабильный выпуск · GitHub","Stable release · GitHub");
  }
  function buildSystem() {
    const frag = document.createDocumentFragment();
    frag.appendChild(sec(t("settings-telemetry"), state.version ? "Velor " + state.version : ""));
    const c0 = card(); c0.id = "telemetryCard"; c0.innerHTML = telemetryHtml(); frag.appendChild(c0);

    const release=card();
    release.innerHTML='<div class="row"><span class="row-hint" id="releaseNote" role="status"></span><button class="btn" id="checkRelease"></button></div>';
    release.querySelector("button").onclick=()=>{
      const get=releaseState[0]==="available";
      window.__velorRelease([get?"getting":"checking"]);
      send({cmd:get?"get_release":"check_release"});
    };
    frag.append(release);requestAnimationFrame(paintRelease);
    frag.appendChild(sec(t("settings-language")));
    const c1 = card();
    const curLang = cfg.locale === "ru" ? "ru" : cfg.locale === "en" ? "en" : "auto";
    c1.appendChild(segCol(null, [["Русский", "ru"], ["English", "en"], ["Auto", "auto"]], curLang, (v) => { cfg.locale = v; scheduleSave(); }));
    c1.appendChild(segCol(t("settings-update-channel"), [["Stable", "stable"], ["Beta", "beta"], ["Nightly", "nightly"]], cfg.update_channel, (v) => { cfg.update_channel = v; scheduleSave(); }));
    frag.appendChild(c1);

    frag.appendChild(sec(t("settings-section-tools")));
    const br = document.createElement("div"); br.className = "btn-row";
    const open = document.createElement("button"); open.className = "btn spot"; open.innerHTML = `${I.folder}<span>${t("settings-open-config")}</span>`;
    open.addEventListener("click", () => send({ cmd: "open_config" }));
    const rst = document.createElement("button");
    rst.className = "btn spot" + (resetArmed ? " danger" : "");
    rst.innerHTML = `${I.rotate}<span>${t(resetArmed ? "settings-reset-confirm" : "settings-reset-defaults")}</span>`;
    rst.addEventListener("click", () => {
      if (resetArmed) { resetArmed = false; send({ cmd: "reset_defaults" }); }
      else { resetArmed = true; renderPage(true); }
    });
    br.append(open, rst); frag.appendChild(br);
    return frag;
  }

  const BUILDERS = { appearance: buildAppearance, wallpapers: buildWallpapers, dock: buildDock, animations: buildAnimations, display: buildDisplay, system: buildSystem };
  const SEARCH_KEYS = [
    ["appearance", "settings-tab-appearance", ["theme", "vibe", "тема", "вайб", "оформ", "squircle", "икон"]],
    ["wallpapers", "settings-tab-wallpapers", ["wall", "live", "aurora", "rain", "star", "обои", "аврора", "дождь", "космос", "волн", "bloom", "свеч", "яркост", "детал"]],
    ["dock", "settings-tab-dock", ["dock", "bar", "size", "ind", "док", "панел", "размер", "индик", "пилюл", "точк", "glass", "blur", "opacity", "стекл", "прозрач", "размыт", "преломл", "блик", "оттен"]],
    ["animations", "settings-tab-animations", ["anim", "glow", "ripple", "click", "audio", "свеч", "аним", "клик", "искр", "муз"]],
    ["display", "settings-tab-display", ["game", "oled", "mon", "игр", "монитор", "диспл", "экран", "hud"]],
    ["system", "settings-tab-system", ["lang", "sys", "reset", "язык", "сист", "сброс", "обнов"]],
  ];

  function renderPage(noAnim) {
    const body = document.getElementById("tabBody");
    const stageWrap = document.getElementById("stageWrap");
    const head = document.getElementById("pageHead");
    if (!noAnim) { body.style.animation = "none"; void body.offsetWidth; body.style.animation = ""; }
    body.innerHTML = "";

    {
      head.style.display = "";
      const meta = NAV_FLAT.find((x) => x.id === activeTab) || NAV_FLAT[0];
      $("pageTitle").textContent = t(meta.key);
      $("themePicker").hidden = activeTab !== "appearance";
      $("themePicker").setAttribute("aria-expanded",String(showThemes));
      $("themePicker").innerHTML = showThemes
        ? `<span class="quiet-glyph">${I.chevronRight}</span><span>${tr("К стилям", "Back to looks")}</span>`
        : `<span class="quiet-glyph">${I.palette}</span><span>${tr("Темы", "Themes")}</span><span class="quiet-count">${state.themes?.length || 12}</span>`;
      $("themePicker").setAttribute("aria-label",showThemes ? tr("Вернуться к вариантам оформления","Back to styles") : tr("Выбрать тему оформления","Choose a theme"));
      $("content").dataset.tab = activeTab;
      stageWrap.classList.toggle("hidden", !meta.stage);
      stageWrap.inert = !meta.stage;
      body.appendChild(BUILDERS[activeTab]());
    }
    window.VelorStage.bindScope(body.querySelector(".soundscape"));
    audioStatus($("audioStatus"),state.stats);
    bindSpotlights(body);
    applyAccent();
  }

  document.getElementById("titlebar").addEventListener("mousedown", (ev) => { if (ev.button === 0 && !ev.target.closest("button")) send({ cmd: "drag" }); });
  document.getElementById("titlebar").addEventListener("dblclick", (ev) => { if (!ev.target.closest("button")) send({ cmd: "toggle_max" }); });
  document.querySelectorAll("[data-win]").forEach((btn) => btn.addEventListener("click", () => send({ cmd: btn.dataset.win })));

  $("nav").addEventListener("keydown",e=>{
    const buttons=[...$("nav").querySelectorAll("button.nav-item")];
    const index=buttons.indexOf(e.target);
    if(index<0||!["ArrowUp","ArrowDown","Home","End"].includes(e.key))return;
    e.preventDefault();
    const next=e.key==="Home"?0:e.key==="End"?buttons.length-1:(index+(e.key==="ArrowDown"?1:-1)+buttons.length)%buttons.length;
    buttons[next].focus();
  });
  let priorScroll=0;
  const sInp = document.getElementById("searchInput");
  const jumps=()=>[
    ["appearance",["цвет стекла","оттенок стекла","glass tint"],tr("Свой оттенок стекла","Custom glass tint")],
    ["appearance",["размытие","blur"],tr("Размытие","Blur")],
    ["appearance",["прозрачность","opacity"],tr("Непрозрачность","Opacity")],
    ["appearance",["liquid glass","ликвид","стекло","оптика","материал","material","glass"],tr("Материал","Material")],
    ["animations",["свечение","glow","подсветка"],t("settings-glow-intensity")],
    ["animations",["чувствительность","звук","sensitivity","audio"],tr("Чувствительность","Sensitivity")],
    ["dock",["размер иконок","размер значков","icon size"],t("settings-icon-size")],
    ["dock",["интервал","отступ","spacing"],t("settings-spacing")],
    ["dock",["увеличение","magnification"],t("settings-magnification")],
    ["display",["рабочий стол","виртуаль","virtual desktop"],t("settings-virtual-desktops")],
    ["display",["защита oled","oled care"],t("settings-oled-care")],
    ["display",["game guard","игровой режим"],t("cc-game-guard")],
    ["wallpapers",["кадр","частота","fps"],tr("Предел частоты обоев","Wallpaper frame limit")],
    ["dock",["spotlight","поиск","горячие клавиши","сочетание","shortcut","alt+space","alt space","пробел"],shortcutTitle()],
    ["dock",["alt+tab","alt tab","альт"],"Alt+Tab"],
    ["dock",["win","пуск"],t("settings-win-key")],
    ["animations",["пресеты","пресет","характер отклика","preset","response presets"],tr("Характер отклика","Response presets")],
    ["animations",["спектр","эквалайзер","spectrum","equalizer","resonance","музыка","пресет","звук","палитра","sound","echo","gravity","stardust","mercury","aurora","liquid motion","light flow"],tr("Интенсивность отклика","Response intensity")],
    ["appearance",["снимки","снимок","скрин","скриншоты","захват","преломлять окна под доком","screenshots","screen capture","refract windows"],captureTitle()],
    ["display",["второй док","док на дополнительных","secondary dock"],tr("Док на дополнительных экранах","Dock on additional displays")],
    ["display",["монитор","monitor"],t("settings-multi-monitor")],
  ];
  const finder=document.createElement("dialog");
  finder.className="finder";
  finder.innerHTML='<div class="find-input"></div><div class="find-label" aria-live="polite"></div><div class="find-list" role="listbox" id="findOptions"></div><footer></footer>';
  const tray=document.createElement("div");
  tray.className="find-tray";
  tray.append(...Array.from(finder.children).slice(1));
  finder.append(tray);
  document.body.append(finder);
  if(!matchMedia("(forced-colors:active),(prefers-reduced-transparency:reduce)").matches){
    window.Prism.lens(finder.firstChild,56,13);
    window.Prism.lens(tray,56,19);
  }
  const quietPointer=matchMedia("(prefers-reduced-motion:reduce)");
  onPointerFrame(finder,e=>{
    if(!finder.open||quietPointer.matches||cfg.animation_preset==="reduce_motion")return;
    const r=finder.getBoundingClientRect();
    const offsets=Array.from(finder.children,pane=>e.clientY-pane.getBoundingClientRect().top);
    finder.style.setProperty("--shine-x",(e.clientX-r.left)+"px");
    offsets.forEach((offset,i)=>finder.children[i].style.setProperty("--shine-y",offset+"px"));
  });
  const symbols={
    up:'<path d="M12 20V4m-7 7 7-7 7 7"/>',
    down:'<path d="M12 4v16m-7-7 7 7 7-7"/>',
    enter:'<path d="M20 5v8H4m5-5-5 5 5 5"/>',
    clear:'<path d="m6 6 12 12m0-12L6 18"/>'
  };
  const opticFor={lens:"lens",glass:"appearance",wave:"acoustic",switch:"panes",glow:"animations",speed:"dial",wall:"wallpapers",dock:"dock",display:"display",system:"system"};
  const glyph=key=>opticFor[key]?window.Prism.icon(opticFor[key]):'<svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">'+symbols[key]+'</svg>';
  const glyphFor=(id,words)=>words.includes("fps")?"speed":words.includes("alt+tab")?"switch":words.includes("spotlight")?"lens":words.includes("glow")?"glow":({appearance:"glass",wallpapers:"wall",animations:"wave"})[id]||id;
  const displayLabel=(words,label)=>words.includes("liquid glass")?tr("Материал и оптика","Material and optics"):words.includes("эквалайзер")?tr("Звуковая сцена","Sound scene"):words.includes("alt+tab")?tr("Переключатель окон","Window switcher"):words.includes("fps")?tr("Частота обоев","Wallpaper frame rate"):words.includes("glow")?tr("Свечение значков","Icon glow"):label;
  const findList=$("findOptions"), trigger=$("searchBox");
  const boxHome=trigger.parentNode;
  const slot=document.createElement("div");slot.className="find-slot";
  let selectedResult=0;
  function markResult(n,scroll){
    const items=[...findList.querySelectorAll("button")];
    if(!items.length){sInp.removeAttribute("aria-activedescendant");return;}
    selectedResult=(n+items.length)%items.length;
    const selected=items[selectedResult];
    findList.style.setProperty("--pick-y",selected.offsetTop+"px");
    findList.style.setProperty("--pick-h",selected.offsetHeight+"px");
    items.forEach((btn,i)=>btn.setAttribute("aria-selected",String(i===selectedResult)));
    sInp.setAttribute("aria-activedescendant",items[selectedResult].id);
    if(scroll)items[selectedResult].scrollIntoView({block:"nearest"});
  }
  function hideFinder(){
    if(!finder.open)return;
    search="";sInp.value="";$("searchClear").hidden=true;
    sInp.setAttribute("aria-expanded","false");
    sInp.removeAttribute("aria-activedescendant");
    finder.close();
    slot.replaceWith(trigger);
    sInp.focus({preventScroll:true});
    trigger.querySelector(".kbd-hint").textContent="Ctrl K";
    sInp.placeholder=tr("Поиск","Search");
    findList.replaceChildren();
    $("content").scrollTop=priorScroll;
  }
  function findResults(){
    const q=sInp.value.toLowerCase().trim().replace(/ё/g,"е");
    $("searchClear").hidden=!sInp.value;
    const rows=jumps();
    const choices=q?[...rows,...SEARCH_KEYS.map(([id,key,words])=>[id,words,t(key),true])].filter(([,words,label])=>{
      const text=[label,...words].join(" ").toLowerCase().replace(/ё/g,"е");
      return q.split(/\s+/).every(token=>text.includes(token));
    }):["liquid glass","эквалайзер","alt+tab","glow","fps"].map(word=>rows.find(r=>r[1].includes(word)));
    findList.replaceChildren();findList.scrollTop=0;
    findList.classList.toggle("has-items",!!choices.length);
    finder.querySelector("footer").hidden=!choices.length;
    finder.querySelector(".find-label").textContent=q?tr("Результаты","Results")+"  ·  "+choices.length:tr("Быстрый переход","Quick access");
    if(!choices.length){
      const empty=document.createElement("div");empty.className="find-empty";
      empty.innerHTML=glyph("lens")+"<strong>"+tr("Совпадений нет","No matches")+"</strong><span>"+tr("Попробуйте «стекло», «свечение» или «док»","Try glass, glow or dock")+"</span>";
      findList.append(empty);
    }
    choices.forEach(([id,words,label,sectionOnly],i)=>{
      const section=NAV_FLAT.find(n=>n.id===id);
      const button=document.createElement("button");
      button.type="button";button.className="search-result-link";button.id="find-"+i;button.tabIndex=-1;button.setAttribute("role","option");
      const type=glyphFor(id,words);
      button.innerHTML='<span class="find-glyph" data-kind="'+type+'">'+glyph(type)+'</span><strong></strong><small></small><em>'+glyph("enter")+'</em>';
      button.querySelector("strong").textContent=displayLabel(words,label);
      button.querySelector("small").textContent=sectionOnly?"":t(section.key);
      button.onpointermove=()=>{if(i!==selectedResult)markResult(i,false);};
      button.onclick=()=>{
        hideFinder();openSection(id);
        const body=$("tabBody");
        const row=!sectionOnly&&[...body.querySelectorAll(".row,.row-col,.soundscape,.sound-presets")].reverse().find(el=>el.textContent.toLowerCase().includes(label.toLowerCase()));
        if(row){
          row.scrollIntoView({block:"center"});row.querySelector("input,button")?.focus({preventScroll:true});
          row.classList.add("located");setTimeout(()=>row.classList.remove("located"),1400);
        }else document.querySelector(".nav-item.active")?.focus();
      };
      findList.append(button);
    });
    markResult(0,false);
  }
  function showFinder(){
    if(finder.open)return;
    priorScroll=$("content").scrollTop;
    resetArmed=false;
    boxHome.insertBefore(slot,trigger);
    finder.querySelector(".find-input").append(trigger);
    sInp.placeholder=tr("Поиск по настройкам","Search settings");
    sInp.setAttribute("role","combobox");sInp.setAttribute("aria-controls","findOptions");sInp.setAttribute("aria-expanded","true");
    finder.setAttribute("aria-label",sInp.placeholder);
    trigger.querySelector(".kbd-hint").textContent="Esc";
    finder.querySelector("footer").innerHTML='<div class="key-guide"><kbd>'+glyph("up")+'</kbd><kbd>'+glyph("down")+'</kbd><span>'+tr("Выбрать","Select")+'</span></div><div class="key-guide"><kbd>'+glyph("enter")+'</kbd><span>'+tr("Открыть","Open")+'</span></div>';
    $("searchIcon").innerHTML=glyph("lens");$("searchClear").innerHTML=glyph("clear");
    finder.showModal();findResults();sInp.focus({preventScroll:true});
  }
  trigger.addEventListener("click",e=>{if(!finder.open)showFinder();else if(e.target.closest(".kbd-hint"))hideFinder();});
  finder.addEventListener("cancel",e=>{e.preventDefault();hideFinder();});
  finder.addEventListener("click",e=>{if(e.target===finder)hideFinder();});
  sInp.addEventListener("input",()=>{showFinder();findResults();});
  $("searchClear").onclick=()=>{sInp.value="";findResults();sInp.focus();};
  window.addEventListener("keydown",e=>{
    if(e.isComposing)return;
    if((e.ctrlKey||e.metaKey)&&(e.code==="KeyK"||e.key.toLowerCase()==="k")){e.preventDefault();showFinder();sInp.select();return;}
    if(e.key==="Escape"&&finder.open){e.preventDefault();hideFinder();return;}
    if(e.key==="Escape"&&resetArmed){resetArmed=false;renderPage(true);return;}
    if(e.target!==sInp)return;
    if(!finder.open&&["Enter","ArrowDown"].includes(e.key)){e.preventDefault();showFinder();return;}
    if(!finder.open)return;
    if(["ArrowDown","ArrowUp"].includes(e.key)){e.preventDefault();markResult(selectedResult+(e.key==="ArrowDown"?1:-1),true);}
    if(e.key==="Enter"){e.preventDefault();findList.querySelector('[aria-selected="true"]')?.click();}
  });

  // Resize from the inner perimeter. The native window has no outer frame.
  function resizeEdge(e){
    if(document.documentElement.classList.contains("maximized"))return "";
    const x=Math.min(e.clientX,innerWidth-e.clientX),y=Math.min(e.clientY,innerHeight-e.clientY);
    if(Math.min(x,y)>5)return "";
    return (y<22?(e.clientY<22?"n":"s"):"")+(x<22?(e.clientX<22?"w":"e"):"");
  }
  window.addEventListener("mousemove",e=>{
    const edge=resizeEdge(e);
    const cursor=edge?edge+"-resize":"";
    if(document.body.style.cursor!==cursor)document.body.style.cursor=cursor;
  },true);
  window.addEventListener("mousedown",e=>{
    const edge=resizeEdge(e);
    if(!edge||e.button!==0)return;
    e.preventDefault();e.stopImmediatePropagation();send({cmd:"edge_resize",edge});
  },true);
  window.VelorStage.init(() => cfg, () => rgbArr(curTheme().accent), getGlowRgb, () => state.app_icons || []);
  window.__velorIcons=list=>{
    state.app_icons=list;
    document.querySelectorAll(".style-option .sample-dock").forEach(fillStyleDock);
    list.forEach((src,i)=>{
      if(!src)return;
      const image=new Image(); image.alt=""; image.draggable=false;
      image.className="native-app-icon";image.src=src;
      document.querySelectorAll(".dock-slot .preview-glyph")[i]?.replaceChildren(image);
      document.querySelectorAll(".mini-apps>span")[i>=3?i+1:i]?.replaceChildren(image.cloneNode());
    });
  };
  $("tabBody").style.animation="none";
  hydrateStatic(); renderNav(); renderPage(true);
  window.__velorStats(state.stats);
  // Poll telemetry gently and skip while minimised/hidden so idle CPU stays near zero.
  let scrollEnd;
  $("content").addEventListener("scroll",()=>{
    window.__scrolling=true;
    clearTimeout(scrollEnd);scrollEnd=setTimeout(()=>{window.__scrolling=false;},110);
  },{passive:true});
  // Only one request may be outstanding. The transport and JSON work run
  // independently of the animation loop, including the first hit after silence.
  let requestedAt=-Infinity;
  function requestStats(){
    if(window.__parked||document.hidden||window.__scrolling)return;
    const now=performance.now();
    const active=!finder.open&&(cfg.audio_light||activeTab==="animations"||(["appearance","dock","wallpapers"].includes(activeTab)&&(cfg.audio_reactive_dock||cfg.live_wallpaper_audio)));
    const interval=!state.stats?550:active?(activeTab==="animations"?16:31):activeTab==="dock"?1100:2200;
    if(now-requestedAt<interval || (awaitingStats && now-requestedAt<800))return;
    requestedAt=now;awaitingStats=true;
    send({cmd:"get_stats"});
  }
  setInterval(requestStats,16);
  window.addEventListener("focus",()=>{requestedAt=-Infinity;requestStats();});
  // Reveal the native window only after the first painted frame (kills the white flash).
  let revealed=false;
  function reveal(){
    if(revealed)return;
    revealed=true;
    send({cmd:"ready"});
    requestAnimationFrame(()=>document.documentElement.classList.remove("starting"));
  }
  // Hidden WebView2 hosts can throttle animation frames until first show.
  requestAnimationFrame(()=>requestAnimationFrame(reveal));
  setTimeout(reveal,120);
})();
