import { $, cfg, curTheme, fromHex, I, rgbArr, setConfig, state, t, toHex, tr, view } from "./model.js";
import { buildAutoProfiles } from "./auto-profiles.js";
import { card, makeSliderRow, makeToggleRow, onPointerFrame, sec, segCol } from "./controls.js";

const VIBES = [
  { theme: "tahoe_sapphire", live: "liquid_mesh", anim: "mac_os", ind: "pill", glow: "liquid_flow", gmode: "theme", gi: 0.9, audio: true, key: "vibe-tahoe", icon: "waves", img: "assets/previews/live_mesh.png", tags: ["Mesh", "Pill"], bg: "linear-gradient(135deg,#1d5fd1 0%,#0f275c 60%,#0a1226 100%)" },
  { theme: "cyber_neon", live: "aurora_wave", anim: "jelly", ind: "glow_bar", glow: "neon_ring", gmode: "theme", gi: 1.15, audio: true, key: "vibe-cyber", icon: "sparkles", img: "assets/previews/live_aurora.png", tags: ["Aurora", "Jelly"], bg: "linear-gradient(135deg,#b026b8 0%,#1d6cb8 62%,#0c2c4a 100%)" },
  { theme: "sunset_amber", live: "glass_rain", anim: "airy", ind: "line", glow: "soft_bloom", gmode: "icon_adaptive", gi: 0.8, audio: true, key: "vibe-rain", icon: "rain", img: "assets/previews/live_rain.png", tags: ["Rain", "Airy"], bg: "linear-gradient(135deg,#c25d30 0%,#492848 65%,#191529 100%)" },
  { theme: "oled_stealth", live: "star_parallax", anim: "magnetic", ind: "dot", glow: "pulse_wave", gmode: "theme", gi: 0.55, audio: false, key: "vibe-studio", icon: "moon", img: "assets/previews/live_stars.png", tags: ["Cosmos", "OLED"], bg: "linear-gradient(135deg,#2a324a 0%,#151a2a 60%,#0c0f18 100%)" },
  { theme: "rose_quartz", live: "sakura_bloom", anim: "airy", ind: "pill", glow: "soft_bloom", gmode: "theme", gi: 0.9, audio: true, key: "vibe-sakura", icon: "sparkles", img: "assets/previews/live_sakura.png", tags: ["Sakura", "Airy"], bg: "linear-gradient(135deg,#f08bb0 0%,#63254b 62%,#1e0d24 100%)" },
  { theme: "tahoe_sapphire", live: "winter_glow", anim: "airy", ind: "glow_bar", glow: "soft_bloom", gmode: "theme", gi: 0.95, audio: true, key: "vibe-winter", icon: "sparkles", img: "assets/previews/live_winter.png", tags: ["Winter", "Glow"], bg: "linear-gradient(135deg,#2e5f9c 0%,#0f274c 62%,#071024 100%)" },
];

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

export const captureTitle=()=>tr("Фон дока и снимки экрана","Dock backdrop and screenshots");
// Native icons arrive after the first paint. Keep their pin order even when
// Windows can't extract one of the icons, and leave the cards themselves intact.
export function fillStyleDock(dock) {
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

export function appearancePages({ scheduleSave, openSection, renderPage, send }) {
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

  function buildAppearance() {
    const frag = document.createDocumentFragment();
    if (!view.showThemes) {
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
        const name = tr(["Жидкое стекло", "Северное сияние", "Городской дождь", "Тихий космос", "Сакура", "Зимняя сказка"], ["Liquid glass", "Northern glow", "City in rain", "Quiet cosmos", "Sakura twilight", "Winter holiday"])[i];
        b.setAttribute("aria-label",name);
        b.dataset.scene=v.live;
        b.innerHTML = `<span class="swatch"><img alt="" src="${v.img}"><span class="style-check">${I.check}</span></span><span class="style-card-copy"><strong>${name}</strong><small>${tr(["Сапфир","Неон","Янтарь","Графит","Розовый кварц","Снег и огни"],["Sapphire","Neon","Amber","Graphite","Rose quartz","Snow & lights"])[i]}</small></span>`;
        const miniature=document.createElement("span");
        miniature.className="sample-dock";
        miniature.setAttribute("aria-hidden","true");
        fillStyleDock(miniature);
        b.querySelector(".swatch").append(miniature);
        audition(b,candidate);
        b.onclick = () => {
          setConfig(candidate());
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
      frag.append(heading,glass,materialStudio(),buildAutoProfiles(scheduleSave,()=>renderPage(true)));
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

    if (view.showThemes) {
      const extras = card(); extras.classList.add("appearance-extras");
      extras.append(
        makeToggleRow("shapes", t("settings-uniform-icons"), "", cfg.uniform_macos_icons, v => { cfg.uniform_macos_icons = v; scheduleSave(); })
      );
      frag.append(extras,materialStudio());
    }
    frag.append(buildAutoProfiles(scheduleSave,()=>renderPage(true)));
    return frag;
  }

  function buildWallpapers() {
    const frag = document.createDocumentFragment();
    frag.appendChild(sec(t("live-bg-heading"), tr("Интерактивные шейдеры", "Interactive shaders")));
    const lg = document.createElement("div"); lg.className = "live-grid";
    [["off", "live-bg-off", null], ["liquid_mesh", "live-bg-mesh", "assets/previews/live_mesh.png"], ["aurora_wave", "live-bg-aurora", "assets/previews/live_aurora.png"], ["glass_rain", "live-bg-rain", "assets/previews/live_rain.png"], ["star_parallax", "live-bg-stars", "assets/previews/live_stars.png"], ["sakura_bloom", "live-bg-sakura", "assets/previews/live_sakura.png"], ["winter_glow", "live-bg-winter", "assets/previews/live_winter.png"]].forEach(([id, key, src]) => {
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
    c.appendChild(segCol(tr("Режим на нескольких мониторах","Multi-monitor mode"),[[tr("На каждом мониторе","Per monitor"),false],[tr("На два сразу","Span all"),true]],!!cfg.live_wallpaper_span,v=>{cfg.live_wallpaper_span=v;scheduleSave();}));
    c.appendChild(segCol(tr("Предел частоты обоев, кадр/с","Wallpaper frame limit, FPS"),[30,60,90,120].map(v=>[String(v),v]),cfg.wallpaper_fps??60,v=>{cfg.wallpaper_fps=v;scheduleSave();}));
    c.appendChild(makeSliderRow("sparkles", t("live-bg-detail"), cfg.live_wallpaper_detail ?? 1, 0, 1.5, 0.05, (v) => `${Math.round(v * 100)}%`, (v) => { cfg.live_wallpaper_detail = v; scheduleSave(); }));
    c.appendChild(makeToggleRow("music", t("live-bg-audio"), tr("Мягкая реакция обоев на музыку и бит", "Wallpaper responds to music and beats"), cfg.live_wallpaper_audio, (v) => { cfg.live_wallpaper_audio = v; scheduleSave(); }));
    frag.appendChild(c);

    frag.appendChild(sec(t("wallpaper-section-desc"), `${(state.wallpapers || []).length} ${tr("пресетов","presets")}`));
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

  return { buildAppearance, buildWallpapers };
}
