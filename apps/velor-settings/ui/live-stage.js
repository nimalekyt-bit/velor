import { stageAudio } from "./stage-audio.js";

// Keep the last full-quality frame on screen while the user is idle.
window.VelorStage = (() => {
  const stage = document.getElementById("stage");
  const stageWrap = document.getElementById("stageWrap");
  const bg = document.getElementById("stageBg");
  const fxCanvas = document.getElementById("stageFx");
  const fxCtx = fxCanvas.getContext("2d", { alpha: true });
  const iconsEl = document.getElementById("dockIcons");
  const rippleLayer = document.getElementById("rippleLayer");
  const capsule = document.getElementById("dockCapsule");
  const tooltip = document.getElementById("dockTooltip");
  let sample = null;
  let visible = true;
  let selected = 1;
  let lastTheme;

  let hoverX = null;
  let hoveredIdx = -1;
  let slots = [];
  let centers = [];
  let needsLayout = true;
  let getCfg = () => null;
  let getAccent = () => [59, 130, 246];
  let getGlowRgb = () => [59, 130, 246];
  let getAppIcons = () => [];
  // Do not advance the preview clock by the time it spent parked.
  let sceneTime = 0, lastTick = performance.now();
  function tick(now) {
    sceneTime += Math.min(80, Math.max(0, now - lastTick));
    lastTick = now;
    return sceneTime * .001;
  }
  let lastAmbient = 0;

  const LIVE_MAP = {
    liquid_mesh: ["assets/previews/live_mesh.png", "Liquid Mesh"],
    aurora_wave: ["assets/previews/live_aurora.png", "Aurora Wave"],
    glass_rain: ["assets/previews/live_rain.png", "Glass Rain"],
    star_parallax: ["assets/previews/live_stars.png", "Deep Cosmos"],
    sakura_bloom: ["assets/previews/live_sakura.png", "Sakura Twilight"],
    winter_glow: ["assets/previews/live_winter.png", "Winter Snow"],
  };

  const audio = stageAudio({
    stage, capsule, invalidate,
    getCfg: () => getCfg(), getAccent: () => getAccent(), getGlowRgb: () => getGlowRgb(),
  });
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  reduced.addEventListener("change", () => { if (sample) sync(sample, lastTheme); });

  function buildSlots() {
    iconsEl.innerHTML = "";
    const catalog = window.VELOR_APP_TILES;
    const pins = getCfg()?.pinned_apps || [];
    const tiles = pins.slice(0,6).map(path => {
      const leaf = String(path).split(/[\\/]/).pop() || "Application";
      const key = leaf.replace(/\.lnk$|\.exe$|\.app$/i, "").toLowerCase();
      const match = catalog.find(item => item.match.some(part => key.includes(part)));
      return match ? {...match} : {...catalog.at(-1),name:key.replace(/[_.-]+/g," ").replace(/\b\w/g,c=>c.toUpperCase())};
    });
    if (!tiles.length) tiles.push(...catalog.slice(0,5));
    tiles.push({ name:"Velor", color:"#c1e8ff", glyph:"velorMark" });
    slots = tiles.map((tile, idx) => {
      const el = document.createElement("button"); el.setAttribute("aria-label",tile.name);
      el.className = "dock-slot";
      const glyph = tile.glyph==="velorMark" ? '<img class="native-app-icon" src="assets/logo.png" alt="">' : window.Prism.icon(["appearance","wallpapers","animations","dock","display","system"][idx%6]);
      const nativeIcon = idx < Math.min(pins.length,6) ? getAppIcons()[idx] : null;
      el.style.setProperty("--icon-rgb",tile.color.match(/\w\w/g)?.slice(-3).map(x=>parseInt(x,16)).join(",") || "190,220,240");
      el.innerHTML = `<div class="dock-glow" style="background:${tile.color}"></div><span class="preview-glyph">${nativeIcon ? `<img class="native-app-icon" src="${nativeIcon}" alt="" draggable="false">` : glyph}</span><div class="dock-ind"></div>`;
      el.addEventListener("mouseenter", () => { hoveredIdx = idx; });
      el.addEventListener("mouseleave", () => { if (hoveredIdx === idx) hoveredIdx = -1; });
      el.addEventListener("click", (ev) => {
        const cfg = sample || getCfg();
        selected = idx;
        sync(cfg, lastTheme);
        if (!cfg || !cfg.click_ripple_enabled || cfg.click_fx_style === "off") return;
        const r = stage.getBoundingClientRect();
        const box = el.getBoundingClientRect();
        spawnFx(box.left + box.width/2 - r.left, box.top + box.height/2 - r.top, tile.color, cfg);
      });
      iconsEl.appendChild(el);
      return { el, idx, tile, ind: el.querySelector(".dock-ind"), glow: el.querySelector(".dock-glow") };
    });
    needsLayout = true;
  }

  function measureSlots() {
    const sr = stage.getBoundingClientRect();
    const vertical=["left","right"].includes(stage.dataset.edge);
    centers = slots.map(({ el }) => {
      const br = el.getBoundingClientRect();
      return vertical ? br.top-sr.top+br.height*.5 : br.left - sr.left + br.width * 0.5;
    });
    needsLayout = false;
  }

  function spawnFx(x, y, iconColor, cfg) {
    const grgb = cfg.glow_color_mode === "icon_adaptive" ? iconColor : `rgb(${getGlowRgb().join(",")})`;
    const style = cfg.click_fx_style;
    if (style === "ripple") {
      const d = document.createElement("div");
      d.className = "fx-ripple";
      d.style.left = `${x}px`; d.style.top = `${y}px`;
      d.style.borderColor = grgb;
      rippleLayer.appendChild(d);
      setTimeout(() => d.remove(), 600);
    } else if (style === "pulse_glow") {
      const d = document.createElement("div");
      d.className = "fx-pulse";
      d.style.left = `${x}px`; d.style.top = `${y}px`;
      rippleLayer.appendChild(d);
      setTimeout(() => d.remove(), 620);
    } else if (style === "spark_burst") {
      for (let i = 0; i < 12; i++) {
        const a = (i / 12) * Math.PI * 2 + Math.random() * 0.25;
        const dist = 30 + Math.random() * 26;
        const s = document.createElement("div");
        s.className = "fx-spark";
        s.style.left = `${x}px`; s.style.top = `${y}px`;
        s.style.setProperty("--dx", `${Math.cos(a) * dist}px`);
        s.style.setProperty("--dy", `${Math.sin(a) * dist}px`);
        s.style.background = i % 2 === 0 ? "#fff" : grgb;
        rippleLayer.appendChild(s);
        setTimeout(() => s.remove(), 560);
      }
    }
  }

  function indHtml(style, focused, multi) {
    if (style === "dot") return multi ? `<div class="ind-dots"><i></i><i></i></div>` : `<div class="ind-dot"></div>`;
    if (style === "line") return `<div class="ind-line${focused ? "" : " idle"}"></div>`;
    if (style === "ring") return `<div class="ind-ring"></div>`;
    if (style === "glow_bar") return `<div class="ind-glow"${focused ? "" : ' style="opacity:.52"'}></div>`;
    return `<div class="ind-pill${focused ? "" : " idle"}"></div>`;
  }

  function artwork(cfg){
    const entry = LIVE_MAP[cfg.live_wallpaper_mode];
    const bundled = ["sonoma_horizon","sequoia_sunrise","sequoia_midnight","monterey_prism","ventura_wave","obsidian_glass"];
    return entry ? entry[0] : bundled.includes(cfg.active_wallpaper)
      ? "assets/wallpapers/" + cfg.active_wallpaper + ".jpg" : "assets/sonoma.jpg";
  }
  function sync(cfg, theme) {
    if (!cfg) return;
    const nextKey=JSON.stringify([reduced.matches,cfg.live_wallpaper_mode,cfg.waves_custom,cfg.waves_color,cfg.active_theme,cfg.live_wallpaper_speed,cfg.live_wallpaper_intensity,cfg.live_wallpaper_detail,cfg.live_wallpaper_bloom,cfg.animation_preset]);
    if(nextKey!==sceneKey){fxCtx.clearRect(0,0,fxCanvas.width,fxCanvas.height);sceneKey=nextKey;renderedKey="";nativeFrame.style.opacity="0";nextRender=0;}
    sample = cfg;
    lastTheme = theme;
    const src=artwork(cfg);
    if (bg.getAttribute("src") !== src) {
      const old = bg.cloneNode();
      old.removeAttribute("id");
      bg.after(old);
      bg.src = src;
      if(reduced.matches || cfg.animation_preset === "reduce_motion" || document.documentElement.classList.contains("starting"))old.remove();
      else old.animate([{opacity:1},{opacity:0}],{duration:240}).finished.then(()=>old.remove());
    }
    const reduce = cfg.animation_preset === "reduce_motion" || reduced.matches;
    stage.classList.toggle("reduced",reduce);
    stage.style.setProperty("--tile", Math.min(68,Math.max(32,cfg.icon_size_dip))+"px");
    stage.style.setProperty("--gap", (cfg.icon_spacing_dip+3)+"px");
    stage.style.setProperty("--timing", ({jelly:320, airy:250, snappy:95, magnetic:160, reduce_motion:0}[cfg.animation_preset] ?? 185)+"ms");
    bg.style.filter = LIVE_MAP[cfg.live_wallpaper_mode] ? "brightness("+Math.sqrt(cfg.live_wallpaper_intensity || 1)+") saturate("+(0.82+0.18*cfg.live_wallpaper_bloom)+")" : "";
    stage.dataset.edge=cfg.position||"bottom";
    const side=["left","right"].includes(stage.dataset.edge);
    const span=side?stage.clientHeight-52:stage.clientWidth-72;
    const gap=side?5:Math.max(4,cfg.icon_spacing_dip);
    const tile=Math.max(14,Math.min(68,cfg.icon_size_dip,(span-40-gap*(slots.length-1))/Math.max(1,slots.length)));
    stage.style.setProperty("--tile",tile+"px");
    stage.style.setProperty("--preview-gap",gap+"px");
    stage.dataset.wall = cfg.live_wallpaper_mode;
    stage.dataset.theme = cfg.active_theme || "";
    needsLayout = true;
    if (theme && theme.tint) {
      const src = cfg.dock_tint_enabled && cfg.dock_tint_color ? cfg.dock_tint_color : theme.tint;
      const tintVal = `${Math.round(src[0] * 255)}, ${Math.round(src[1] * 255)}, ${Math.round(src[2] * 255)}`;
      if (document.documentElement.dataset.glassTint !== tintVal) {
        document.documentElement.dataset.glassTint = tintVal;
        document.documentElement.style.setProperty("--glass-tint", tintVal);
      }
    }
    // Dock appearance sliders reflected live inside the preview capsule.
    const finish=cfg.finish||"theme";
    const density=({liquid:.23,frost:.58,opal:.39,matte:.96})[finish]??theme?.tint?.[3]??.52;
    capsule.dataset.finish=finish;
    capsule.style.setProperty("--spec",String(Math.min(.95,(cfg.glass_specular??1)*.38)));
    capsule.style.setProperty("--bend",((cfg.glass_refraction??1)*3)+"px");
    capsule.style.setProperty("--split",((cfg.glass_chromatic??1)*1.4)+"px");
    const op = cfg.dock_opacity == null ? 1 : cfg.dock_opacity;
    capsule.style.background = `rgba(var(--glass-tint), ${(density * op).toFixed(3)})`;
    capsule.style.borderRadius = `${Math.max(10, 21 * (cfg.dock_corner_radius > 0 ? Math.min(1.6, cfg.dock_corner_radius / 14) : 1))}px`;
    const blur = cfg.dock_blur == null ? 1 : cfg.dock_blur;
    capsule.style.backdropFilter = `blur(${Math.round((({liquid:5,frost:22,opal:12,matte:0})[finish]??14)*blur)}px) saturate(160%)`;
    capsule.style.webkitBackdropFilter = capsule.style.backdropFilter;

    audio.dirty();
    if (LIVE_MAP[cfg.live_wallpaper_mode] &&
        document.getElementById("content").dataset.tab === "wallpapers") interact(3000);
    slots.forEach(({ ind, glow, idx, tile }) => {
      ind.innerHTML = idx === selected || idx === 2 ? indHtml(cfg.indicator_style, idx === selected, idx === 2) : "";
      const gCol = cfg.glow_color_mode === "icon_adaptive" ? tile.color : `rgb(${getGlowRgb().join(",")})`;
      glow.style.background = gCol;
      glow.style.opacity = cfg.glow_effect !== "off" && idx === selected ? String(Math.min(0.8, 0.28 + cfg.glow_intensity * 0.35)) : "0";
    });
  }

  function drawAmbient(now, fw, fh) {
    if (now - lastAmbient < 45) return;
    lastAmbient = now;
    const t = tick(now) * (sample?.live_wallpaper_speed ?? 1);
    fxCtx.clearRect(0, 0, fw, fh);
    const rgb = getAccent().join(",");
    const x1 = fw * (0.24 + 0.16 * Math.sin(t * 0.55));
    const y1 = fh * (0.38 + 0.14 * Math.cos(t * 0.44));
    const g = fxCtx.createRadialGradient(x1, y1, 0, x1, y1, fw * 0.36);
    g.addColorStop(0, `rgba(${rgb}, 0.22)`);
    g.addColorStop(1, "rgba(0,0,0,0)");
    fxCtx.fillStyle = g;
    fxCtx.fillRect(0, 0, fw, fh);
    if (stage.dataset.wall === "star_parallax" || stage.dataset.wall === "aurora_wave" || stage.dataset.wall === "winter_glow") {
      for (let i = 1; i <= 42*(sample.live_wallpaper_detail ?? 1); i++) {
        fxCtx.fillStyle = "rgba(255,255,255,"+(0.36+0.33*Math.sin(t*1.2+i*18))+")";
        fxCtx.beginPath();
        fxCtx.arc((fw*(i*0.618%1)+t*(1+i%3))%fw,fh*(i*0.413%1),i%6 ? 0.75 : 1.4,0,Math.PI*2);
        fxCtx.fill();
      }
    } else if (stage.dataset.wall === "sakura_bloom") {
      for (let i = 1; i <= 26*(sample.live_wallpaper_detail ?? 1); i++) {
        fxCtx.fillStyle = "rgba(255,190,215,"+(0.34+0.30*Math.sin(t*1.1+i*9))+")";
        fxCtx.beginPath();
        fxCtx.ellipse((fw*(i*0.573%1)+t*(6+i%4))%fw,(fh*(i*0.389%1)+t*(9+i%5))%fh,2.4,1.3,t*.8+i,0,Math.PI*2);
        fxCtx.fill();
      }
    }
  }

  const nativeFrame=document.createElement("canvas");
  nativeFrame.width=640;nativeFrame.height=256;
  nativeFrame.className="stage-bg";
  nativeFrame.style.cssText="opacity:0;pointer-events:none;transition:opacity .18s ease";
  bg.after(nativeFrame);
  const nativeContext=nativeFrame.getContext("2d",{alpha:false});
  let inFlight=false, nextRender=0, sceneKey="", renderedKey="", pointer=[.5,.5];
  const contacts=[];
  let prevPointer=[.5,.5],velocity=[0,0],lastSceneFrame=0,click=[0,0,-10000];
  stage.addEventListener("pointerdown",e=>{
    if(e.button!==0||e.target.closest("button")||stage.classList.contains("reduced"))return;
    const r=stage.getBoundingClientRect();
    interact(2450);
    click=[(e.clientX-r.left)/r.width,(e.clientY-r.top)/r.height,performance.now()];
  });
  function drawNative(now,cfg){
    const mode=Object.keys(LIVE_MAP).indexOf(cfg.live_wallpaper_mode);
    if (renderedKey === sceneKey && now >= interactiveUntil &&
        !(audio.playing && cfg.live_wallpaper_audio && (stage.matches(":hover") ||
          document.getElementById("content").dataset.tab === "wallpapers"))) return true;
    if(mode<0||!nativeContext||location.hostname!=="velor.localhost")return false;
    const still=stage.classList.contains("reduced");
    if(inFlight||now<nextRender||(still&&renderedKey===sceneKey))return renderedKey===sceneKey;
    const key=sceneKey;
    const custom=mode===0&&cfg.waves_custom&&cfg.waves_color?.length===3;
    const args=[mode,still?7:tick(now),cfg.live_wallpaper_speed,cfg.live_wallpaper_intensity,
      cfg.live_wallpaper_bloom,cfg.live_wallpaper_detail,cfg.live_wallpaper_interactive,
      cfg.live_wallpaper_audio?Math.min(1,audio.target*(cfg.spectrum_strength??1)):0,...pointer,...(custom?cfg.waves_color:lastTheme.accent).slice(0,3),...lastTheme.tint.slice(0,3)];
    const dt=Math.max(.008,(now-lastSceneFrame)*.001);
    velocity=velocity.map((v,i)=>v+(Math.max(-3,Math.min(3,(pointer[i]-prevPointer[i])/dt))-v)*(1-Math.exp(-dt*9)));
    prevPointer=pointer;lastSceneFrame=now;
    if(!still){
      args.push(...velocity,click[0],click[1],(now-click[2])*.001);
      args.push(...audio.energy.map(x=>cfg.live_wallpaper_audio?Math.min(1,x*(cfg.spectrum_strength??1)):0));
      for(const [x,y,at] of contacts)if(now-at<1400)args.push(x,y,Math.max(0,now-at)*.001,1);
    }
    inFlight=true;nextRender=now+1000/20-1;
    fetch("/scene.rgba?"+(custom?"custom,":"")+args.map(n=>Number(n??1).toFixed(4)).join(","),{cache:"no-store",signal:AbortSignal.timeout(4500)})
      .then(r=>{if(!r.ok)throw Error("preview");return r.arrayBuffer()})
      .then(data=>{
        if(key!==sceneKey||window.__parked||document.hidden)return;
        if(data.byteLength!==640*256*4)throw Error("size");
        nativeContext.putImageData(new ImageData(new Uint8ClampedArray(data),640,256),0,0);
        nativeFrame.style.opacity="1";renderedKey=key;
        fxCtx.clearRect(0,0,fxCanvas.width,fxCanvas.height);
      }).catch(()=>{
        if (key !== sceneKey) return;
        nextRender=performance.now()+10000;
        nativeFrame.style.opacity="0";
        renderedKey="";
      }).finally(()=>{
        inFlight=false;
        // A superseded request must not strand its successor in idle mode.
        if (key !== sceneKey) invalidate();
      });
    return renderedKey===sceneKey;
  }

  // One coalesced request on a change. Continue only for a gesture, a
  // visible wallpaper preview, a demo or the audio release tail.
  let raf = 0, interactiveUntil = 0;
  function paused() {
    return window.__parked || document.hidden || window.__scrolling ||
      document.querySelector(".finder[open]");
  }
  function invalidate() {
    if (!raf && !paused()) raf = requestAnimationFrame(frame);
  }
  function interact(duration = 1450) {
    if (!stage.classList.contains("reduced")) {
      interactiveUntil = Math.max(interactiveUntil, performance.now() + duration);
    }
    invalidate();
  }
  function frame(now) {
    raf = 0;
    if (paused()) return;
    const cfg = sample || getCfg();
    if (!cfg) return;
    const showing = visible && !stageWrap.classList.contains("hidden");
    audio.drawAudio(now, cfg, showing);
    if (audio.animating) invalidate();
    if (!showing) return;
    const moving = !stage.classList.contains("reduced") && now < interactiveUntil;
    if (moving && (LIVE_MAP[cfg.live_wallpaper_mode] || cfg.glow_effect !== "off")) invalidate();
    const { smooth, phase } = audio;
    const t = moving ? tick(now) : 0;
    if (needsLayout) measureSlots();

    const rad = Math.max(58, cfg.magnification_radius_dip * 0.85);
    const maxMag = stage.classList.contains("reduced") ? 1 : Math.min(1.7, Math.max(1.0, cfg.magnification_scale));
    const glowOn = cfg.glow_effect !== "off";
    for (let i = 0; i < slots.length; i++) {
      const { el, glow, idx } = slots[i];
      if (hoverX === null) {
        const sway=cfg.sound_icon_motion&&cfg.audio_reactive_dock&&!stage.classList.contains("reduced")&&audio.playing;
        const amplitude=sway?(1+Math.cos(i*.87-phase*2.3))*.5*(smooth[0]*2+smooth[3]*2):0;
        const edge=stage.dataset.edge;
        const wave=amplitude>0?"translate"+(edge==="left"||edge==="right"?"X":"Y")+"("+((edge==="top"||edge==="left")?amplitude:-amplitude).toFixed(2)+"px) scale(1)":"translateY(0px) scale(1)";
        if(el.style.transform!==wave)el.style.transform=wave;
        if (glowOn && idx !== selected) glow.style.opacity = "0";
        if (glowOn && idx === selected) {
          glow.style.opacity = String(Math.min(0.78, (0.30 + 0.14 * Math.sin(t * 2.4 * cfg.glow_speed)) * cfg.glow_intensity));
        }
        continue;
      }
      const d = Math.abs(hoverX - (centers[i] || 0)) / rad;
      const k = Math.max(0, 1 - d);
      const curve = (1-Math.cos(k*Math.PI))*.5;
      const s = 1 + curve * (maxMag - 1);
      const lift=stage.classList.contains("reduced")?0:curve*9;
      const edge=stage.dataset.edge;
      const axis=edge==="left"||edge==="right"?"X":"Y";
      el.style.transform="translate"+axis+"("+((edge==="top"||edge==="left")?lift:-lift)+"px) scale("+s.toFixed(3)+")";
      if (glowOn) {
        glow.style.opacity = idx === selected || curve > 0.08 ? String(Math.min(0.88, (0.24 + curve * 0.54) * cfg.glow_intensity)) : "0";
      }
    }

    if (hoveredIdx >= 0 && slots[hoveredIdx]) {
      const br = slots[hoveredIdx].el.getBoundingClientRect();
      const sr = stage.getBoundingClientRect();
      if(tooltip.textContent!==slots[hoveredIdx].tile.name)tooltip.textContent=slots[hoveredIdx].tile.name;
      const tx=br.left-sr.left+br.width*.5;
      tooltip.style.left=Math.max(68,Math.min(sr.width-68,tx))+"px";
      tooltip.style.top=(stage.dataset.edge==="top"?br.bottom-sr.top+38:Math.max(36,br.top-sr.top-10))+"px";
      tooltip.classList.add("show");
    } else if (tooltip.classList.contains("show")) {
      tooltip.classList.remove("show");
    }

    const fw = stage.clientWidth;
    const fh = stage.clientHeight;
    if (fw > 0 && (fxCanvas.width !== fw || fxCanvas.height !== fh)) { fxCanvas.width = fw; fxCanvas.height = fh; }
    if(fw>0 && LIVE_MAP[cfg.live_wallpaper_mode] && !drawNative(now,cfg) && !stage.classList.contains("reduced")) drawAmbient(now,fw,fh);
  }

  new ResizeObserver(()=>{if(stage.clientWidth && getCfg && sample)sync(sample,lastTheme);}).observe(stage);
  new IntersectionObserver(([entry]) => { visible = entry.isIntersecting; if (visible) invalidate(); }).observe(stage);
  bg.onerror = () => { if (bg.getAttribute("src") !== "assets/sonoma.jpg") bg.src = "assets/sonoma.jpg"; };
  let panRaf = 0, panX = 0, panY = 0;
  stage.addEventListener("pointermove", ev => {
    if (stage.classList.contains("reduced")) return;
    const box = stage.getBoundingClientRect();
    interact();
    pointer=[(ev.clientX-box.left)/box.width,(ev.clientY-box.top)/box.height];
    const now=performance.now();
    if(contacts.length && now-contacts[0][2]>350)contacts.length=0;
    if(!contacts.length||now-contacts[0][2]>=60){contacts.unshift([...pointer,now]);contacts.length=Math.min(12,contacts.length);}
    const strength = sample?.live_wallpaper_interactive ?? 1;
    panX = (0.5 - pointer[0]) * 12 * strength;
    panY = (0.5 - pointer[1]) * 8 * strength;
    if (!panRaf) {
      panRaf = requestAnimationFrame(() => {
        panRaf = 0;
        stage.style.setProperty("--pan-x", panX.toFixed(1) + "px");
        stage.style.setProperty("--pan-y", panY.toFixed(1) + "px");
      });
    }
  }, { passive: true });
  capsule.addEventListener("mousemove", (ev) => {
    const r = stage.getBoundingClientRect();
    hoverX = ["left","right"].includes(stage.dataset.edge)?ev.clientY-r.top:ev.clientX-r.left;
    invalidate();
  }, { passive: true });
  capsule.addEventListener("mouseleave", () => { hoverX = null; hoveredIdx = -1; tooltip.classList.remove("show"); invalidate(); });
  window.addEventListener("resize", () => { needsLayout = true; invalidate(); }, { passive: true });

  return {
    artwork,
    rebuildIcons(){hoveredIdx=-1;selected=0;buildSlots();if(sample&&lastTheme)sync(sample,lastTheme);},
    init(cfgFn, accentFn, glowFn, appIconsFn) {
      getCfg = cfgFn; getAccent = accentFn; getGlowRgb = glowFn;
      getAppIcons = appIconsFn || (() => []);
      buildSlots();
      invalidate();
    },
    invalidate,
    bindScope: audio.bindScope,
    setAudioPeak: audio.packet,
    sync,
  };
})();
