import { $, cfg, fromHex, I, state, t, toHex, tr, view } from "./model.js";
import { buildStacks } from "./stacks.js";
import { buildWidgets } from "./widgets.js";
import { card, makeSliderRow, makeToggleRow, sec, segCol } from "./controls.js";

export const shortcutTitle = () => tr("Поиск Spotlight", "Spotlight search");
export function updateShortcutStatus(el) {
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

export function updatePanelStatus(el) {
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

export function telemetryHtml() {
  const s = state.stats;
  if (!s) return `<div class="row"><span class="row-label" style="color:var(--text-3)">${t("settings-offline-badge")}</span></div>`;
  return `${s.software_renderer ? `<div class="row" role="status"><span class="row-hint">${t("settings-warp-warning")}</span></div>` : ""}<div class="metrics-grid">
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
  const [stage,version,inApp,pct]=releaseState;
  const progress=$("releaseProgress"),fill=$("releaseProgressFill");
  button.disabled=["checking","getting","applying"].includes(stage);
  button.textContent=({
    checking:tr("Проверяем…","Checking…"),
    getting:pct!=null?tr(`Загрузка ${pct}%…`,`Downloading ${pct}%…`):tr("Загрузка…","Downloading…"),
    applying:tr("Перезапуск…","Restarting…"),
    available:inApp?tr("Обновить сейчас","Update now"):tr("Установить (UAC)","Install (UAC)")
  })[stage]||tr("Проверить обновления","Check for updates");
  if(progress&&fill){
    const show=stage==="getting"||stage==="applying";
    progress.hidden=!show;
    fill.style.width=(stage==="applying"?100:(pct??0))+"%";
  }
  $("releaseNote").textContent=({
    available:inApp
      ?tr(`Доступна Velor v${version} · обновление внутри приложения`,`Velor v${version} available · in-app update`)
      :tr(`Доступна Velor v${version} · системная установка`,`Velor v${version} available · system install`),
    getting:tr("Скачиваем и проверяем контрольную сумму SHA-256…","Downloading and verifying SHA-256 checksum…"),
    applying:tr(`Применяем Velor v${version} и перезапускаемся…`,`Applying Velor v${version} and restarting…`),
    current:tr("Установлена актуальная версия","Up to date"),
    failed:tr("Не удалось проверить выпуск или файл. Повторите попытку.","Could not verify release or file. Try again."),
    opened:tr("Запущен тихий установщик. Velor перезапустится автоматически.","Silent installer started. Velor will restart automatically.")
  })[stage]||tr("Стабильный выпуск · GitHub","Stable release · GitHub");
}

export function systemPages({ scheduleSave, renderPage, send, buildSoundscape }) {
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
    frag.append(buildStacks(scheduleSave, () => renderPage(true)));
    frag.append(buildWidgets(scheduleSave));
    const shell=card();
    for(const [key,label] of [["snap_overlay_enabled","settings-snap-overlay"],["desktop_pill_enabled","settings-desktop-pill"],["notifications_button_enabled","settings-notifications-button"]]) {
      shell.append(makeToggleRow("layers",t(label),"",cfg[key]!==false,value=>{cfg[key]=value;scheduleSave();}));
    }
    frag.append(shell);

    const wheel = card();
    const volume = [t("settings-wheel-volume"), "volume"];
    const off = [t("settings-wheel-off"), "off"];
    wheel.append(
      segCol(t("settings-wheel-bar"), [volume, [t("settings-wheel-desktops"), "desktops"], off],
        cfg.top_bar_wheel ?? "volume", action => { cfg.top_bar_wheel = action; scheduleSave(); }),
      segCol(t("settings-wheel-pill"), [volume, [t("settings-wheel-track"), "track"], off],
        cfg.island_wheel ?? "track", action => { cfg.island_wheel = action; scheduleSave(); }),
    );
    frag.append(sec(t("settings-wheel")), wheel);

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
    keyboard.append(
      makeToggleRow("monitor", t("settings-clipboard"), t("settings-clipboard-detail"), Boolean(cfg.clipboard_history), on => { cfg.clipboard_history = on; scheduleSave(); }),
      makeToggleRow("layers", t("settings-sources"), t("settings-sources-detail"), Boolean(cfg.island_sources), on => { cfg.island_sources = on; scheduleSave(); }),
    );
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
    cg.appendChild(makeToggleRow("tint", t("settings-dock-tint"), tr("Заменить оттенок стекла активной темы своим цветом", "Override the theme’s glass tint"), cfg.dock_tint_enabled, (v) => { cfg.dock_tint_enabled = v; scheduleSave(); renderPage(true); }));
    if (cfg.dock_tint_enabled) {
      const r = document.createElement("div"); r.className = "row";
      r.innerHTML = `<div class="row-left"><span class="row-ico">${I.tint}</span><span class="row-label">${t("settings-dock-tint-color")}</span></div><input type="color" class="color-pick" value="${toHex(cfg.dock_tint_color || [0.1, 0.12, 0.18])}" />`;
      r.querySelector("input").addEventListener("input", (e) => { cfg.dock_tint_color = fromHex(e.target.value); scheduleSave(); });
      cg.appendChild(r);
    }
    frag.appendChild(cg);

    frag.appendChild(sec(t("ind-heading"), tr("5 стилей", "5 styles")));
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
    c3.appendChild(makeToggleRow("eye", t("settings-smart-autohide"), tr("Прячет док, когда окно развёрнуто", "Hide the dock when a window is maximised"), cfg.smart_autohide, (v) => { cfg.smart_autohide = v; scheduleSave(); }));
    c3.appendChild(makeToggleRow("layers", t("settings-window-previews"), tr("Живые миниатюры окон при наведении", "Show live window thumbnails on hover"), cfg.window_previews_enabled, (v) => { cfg.window_previews_enabled = v; scheduleSave(); }));
    c3.appendChild(makeToggleRow("sparkles", t("settings-topbar-transparent"), tr("Чистое прозрачное стекло без подложки", "Clear glass with no background layer"), cfg.top_bar_transparent, (v) => { cfg.top_bar_transparent = v; scheduleSave(); }));
    c3.appendChild(makeToggleRow("opacity", t("settings-topbar-scrim"), tr("Мягкая подложка под кнопками на контрастном фоне (выкл. — только адаптивный цвет текста)", "Subtle pill backing on busy wallpapers (off uses pure adaptive white/black text)"), cfg.top_bar_scrim !== false, (v) => { cfg.top_bar_scrim = v; scheduleSave(); }));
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
    c2.appendChild(makeToggleRow("waves", t("settings-glow-idle-flow"), tr("Мягкое перетекание света в покое", "A gentle flow of light while idle"), cfg.glow_idle_flow, (v) => { cfg.glow_idle_flow = v; scheduleSave(); }));
    frag.appendChild(c2);

    frag.appendChild(sec(t("click-fx-heading"), tr("Реакция на клик", "Click response")));
    const c3 = card();
    c3.appendChild(segCol(null, [[t("click-fx-ripple"), "ripple"], [t("click-fx-pulse"), "pulse_glow"], [t("click-fx-spark"), "spark_burst"], [t("glow-off"), "off"]], cfg.click_fx_style, (v) => { cfg.click_fx_style = v; scheduleSave(); }));
    c3.appendChild(makeToggleRow("cursor", t("settings-click-ripple"), tr("Волна и подсветка при нажатии на иконку", "Ripple and highlight when clicking an icon"), cfg.click_ripple_enabled, (v) => { cfg.click_ripple_enabled = v; scheduleSave(); }));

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

  function buildSystem() {
    const frag = document.createDocumentFragment();
    frag.appendChild(sec(t("settings-telemetry"), state.version ? "Velor " + state.version : ""));
    const c0 = card(); c0.id = "telemetryCard"; c0.innerHTML = telemetryHtml(); frag.appendChild(c0);

    const release=card();
    release.innerHTML='<div class="row"><span class="row-hint" id="releaseNote" role="status"></span><button class="btn" id="checkRelease"></button></div><div class="release-progress" id="releaseProgress" hidden><div class="release-progress-fill" id="releaseProgressFill"></div></div>';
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
    rst.className = "btn spot" + (view.resetArmed ? " danger" : "");
    rst.innerHTML = `${I.rotate}<span>${t(view.resetArmed ? "settings-reset-confirm" : "settings-reset-defaults")}</span>`;
    rst.addEventListener("click", () => {
      if (view.resetArmed) { view.resetArmed = false; send({ cmd: "reset_defaults" }); }
      else { view.resetArmed = true; renderPage(true); }
    });
    br.append(open, rst); frag.appendChild(br);
    return frag;
  }

  return { buildDock, buildAnimations, buildDisplay, buildSystem };
}
