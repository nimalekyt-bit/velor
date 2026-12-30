import { $, cfg, curTheme, getGlowRgb, hydrate, I, rgbArr, ru, setConfig, state, t, tr, view } from "./model.js";
import { appearancePages, fillStyleDock } from "./appearance.js";
import { systemPages, updatePanelStatus, updateShortcutStatus, telemetryHtml } from "./pages.js";
import { audioStatus, soundPage } from "./sound.js";
import { bindSpotlights } from "./controls.js";
import { glyph, mountFinder } from "./finder.js";
import { watchStats } from "./telemetry.js";
import "./live-stage.js";

document.documentElement.classList.toggle("dwm",!!window.__VELOR_GLASS__);
const post = obj => window.ipc?.postMessage(JSON.stringify(obj));
function send(msg) {
  if(msg.cmd==="close"){window.__velorRequestClose();return;}
  if (["apply_wallpaper", "pick_wallpaper", "restore_wallpaper", "reset_defaults"].includes(msg.cmd)) flush();
  post(msg);
}
let activeTab = state.initial_tab || "appearance";
let saveTimer = null;
let toastTimer = null;
let sent = structuredClone(cfg);
let undo = null;
let pending = null;
let saveAgain = false;
let retry = false;
const changed = (a, b) => Object.keys(a).filter(k => JSON.stringify(a[k]) !== JSON.stringify(b[k]));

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

const LIVE_NAMES = { off: "Static", liquid_mesh: "Mesh", aurora_wave: "Aurora", glass_rain: "Rain", star_parallax: "Cosmos", sakura_bloom: "Sakura", winter_glow: "Winter" };

const { buildAppearance, buildWallpapers } = appearancePages({ scheduleSave, openSection, renderPage, send });
const { buildDock, buildAnimations, buildDisplay, buildSystem } =
  systemPages({ scheduleSave, renderPage, send, buildSoundscape: soundPage(scheduleSave) });
const { finder, hideFinder, sInp } = mountFinder({ openSection, renderPage, NAV_FLAT });
const BUILDERS = { appearance: buildAppearance, wallpapers: buildWallpapers, dock: buildDock, animations: buildAnimations, display: buildDisplay, system: buildSystem };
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
  const scene=tr({off:"Статичный фон",liquid_mesh:"Волны",aurora_wave:"Сияние",glass_rain:"Городской дождь",star_parallax:"Космос",sakura_bloom:"Сакура",winter_glow:"Зимний вечер"}[cfg.live_wallpaper_mode]||"Статичный фон",LIVE_NAMES[cfg.live_wallpaper_mode]||"Wallpaper");
  $("apTheme").textContent=th.name||cfg.active_theme;
  $("apMeta").textContent=scene;
  profile.title=tr("Выбрать тему","Choose theme")+" · "+$("apTheme").textContent+" · "+scene;
  profile.setAttribute("aria-label",profile.title);
}

function openSection(id){
  if(!BUILDERS[id])return;
  if(finder.open)hideFinder();
  view.resetArmed=false;activeTab=id;view.showThemes=false;sInp.value="";$("searchClear").hidden=true;
  renderNav();renderPage();$("content").scrollTop=0;
}
$("editBackground").onclick=()=>openSection("wallpapers");
$("activeProfile").onclick=()=>{
  activeTab="appearance";view.showThemes=true;sInp.value="";$("searchClear").hidden=true;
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
  setConfig(undo); undo = null;
  $("undo").disabled = true;
  renderPage(true); flush();
};
$("themePicker").onclick = () => {
  view.showThemes = !view.showThemes;
  renderPage(true);
  $("content").scrollTop = 0;
};

let lastMetrics=0;
function updateStats(s) {
  state.stats = s;
  if(window.__parked||document.hidden)return;
  audioStatus($("audioStatus"),s);
  if(view.showThemes)document.querySelectorAll(".theme-card:is(:hover,:focus-visible,.active) .card-wave i").forEach((bar,i)=>{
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
  if (activeTab === "system" && performance.now()-lastMetrics>950) {
    lastMetrics=performance.now();
    const box = document.getElementById("telemetryCard");
    if (box) box.innerHTML = telemetryHtml();
  }
}

window.__velorHydrate = (next) => {
  const edits = pending ? changed(cfg, pending) : [];
  const previous = cfg;
  hydrate(next);
  sent = structuredClone(cfg);
  for (const key of edits) cfg[key] = previous[key];
  if (!pending) { undo = null; $("undo").disabled = true; }
  pending = null;
  hydrateStatic(); renderNav(); renderPage(); updateStats(next.stats); window.__velorToast();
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
  $("searchClear").hidden = true;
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
      btn.className = "nav-item" + (activeTab === item.id ? " active" : "");
      btn.dataset.tab = item.id;
      btn.innerHTML = `${window.Prism.icon(item.id)}<span>${t(item.key)}</span>${cnt ? `<span class="nav-count">${cnt}</span>` : ""}`;
      btn.addEventListener("click", () => {
        activeTab = item.id; view.resetArmed = false; $("searchClear").hidden=true;
        document.getElementById("searchInput").value = "";
        $("content").scrollTop = 0; updateNavPill(item.id);
        renderPage();
      });
      nav.appendChild(btn);
    });
  });
  requestAnimationFrame(() => updateNavPill(activeTab));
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

new ResizeObserver(()=>updateNavPill(activeTab)).observe($("nav"));
function renderPage(noAnim) {
  const body = document.getElementById("tabBody");
  const stageWrap = document.getElementById("stageWrap");
  const head = document.getElementById("pageHead");
  if (!noAnim) {
    // Compositor-only tab transition without forced synchronous reflow (offsetWidth).
    body.classList.remove("tab-enter");
    requestAnimationFrame(() => body.classList.add("tab-enter"));
  }
  body.innerHTML = "";

  {
    head.style.display = "";
    const meta = NAV_FLAT.find((x) => x.id === activeTab) || NAV_FLAT[0];
    $("pageTitle").textContent = t(meta.key);
    $("themePicker").hidden = activeTab !== "appearance";
    $("themePicker").setAttribute("aria-expanded",String(view.showThemes));
    $("themePicker").innerHTML = view.showThemes
      ? `<span class="quiet-glyph">${I.chevronRight}</span><span>${tr("К стилям", "Back to looks")}</span>`
      : `<span class="quiet-glyph">${I.palette}</span><span>${tr("Темы", "Themes")}</span><span class="quiet-count">${state.themes?.length || 12}</span>`;
    $("themePicker").setAttribute("aria-label",view.showThemes ? tr("Вернуться к вариантам оформления","Back to styles") : tr("Выбрать тему оформления","Choose a theme"));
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
updateStats(state.stats);

watchStats(send, finder, () => activeTab, updateStats);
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
