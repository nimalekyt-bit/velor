// Interactive preview. Idle animation is throttled independently of pointer input.
window.VelorStage = (() => {
  const stage = document.getElementById("stage");
  const stageWrap = document.getElementById("stageWrap");
  const bg = document.getElementById("stageBg");
  const fxCanvas = document.getElementById("stageFx");
  const fxCtx = fxCanvas.getContext("2d", { alpha: true });
  const audioCanvas = document.getElementById("dockAudio");
  const audioCtx = audioCanvas.getContext("2d", { alpha: true });
  const iconsEl = document.getElementById("dockIcons");
  const rippleLayer = document.getElementById("rippleLayer");
  const capsule = document.getElementById("dockCapsule");
  const tooltip = document.getElementById("dockTooltip");
  let sample = null;
  let visible = true;
  let selected = 1;
  let lastTheme;
  let audioTarget = 0;
  let bands=Array(16).fill(0);
  let audioLevel = 0;

  let hoverX = null;
  let hoveredIdx = -1;
  let slots = [];
  let centers = [];
  let needsLayout = true;
  let audioDirty = true;
  let getCfg = () => null;
  let getAccent = () => [59, 130, 246];
  let getGlowRgb = () => [59, 130, 246];
  let getAppIcons = () => [];
  const t0 = performance.now();
  let lastFrame = 0;
  let lastAmbient = 0;
  let lastAudio = 0;

  const LIVE_MAP = {
    liquid_mesh: ["assets/previews/live_mesh.png", "Liquid Mesh"],
    aurora_wave: ["assets/previews/live_aurora.png", "Aurora Wave"],
    glass_rain: ["assets/previews/live_rain.png", "Glass Rain"],
    star_parallax: ["assets/previews/live_stars.png", "Deep Cosmos"],
  };
  const PHYS_LABELS = {
    airy: "Airy",
    mac_os: "macOS",
    snappy: "Snappy",
    jelly: "Jelly",
    magnetic: "Magnetic",
    reduce_motion: "Reduce",
  };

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
    const nextKey=JSON.stringify([cfg.live_wallpaper_mode,cfg.active_theme,cfg.live_wallpaper_speed,cfg.live_wallpaper_intensity,cfg.live_wallpaper_detail,cfg.live_wallpaper_bloom,cfg.animation_preset]);
    if(nextKey!==sceneKey){fxCtx.clearRect(0,0,fxCanvas.width,fxCanvas.height);sceneKey=nextKey;renderedKey="";nativeFrame.style.opacity="0";nextRender=0;}
    sample = cfg;
    lastTheme = theme;
    const src=artwork(cfg);
    if (bg.getAttribute("src") !== src) {
      const old = bg.cloneNode();
      old.removeAttribute("id");
      bg.after(old);
      bg.src = src;
      old.animate([{opacity:1},{opacity:0}],{duration:240}).finished.then(()=>old.remove());
    }
    const reduce = cfg.animation_preset === "reduce_motion" || matchMedia("(prefers-reduced-motion: reduce)").matches;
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
      const r = Math.round(src[0] * 255);
      const g = Math.round(src[1] * 255);
      const b = Math.round(src[2] * 255);
      document.documentElement.style.setProperty("--glass-tint", `${r}, ${g}, ${b}`);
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

    audioDirty = true;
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
    const t = (now - t0) * 0.001 * (sample?.live_wallpaper_speed ?? 1);
    fxCtx.clearRect(0, 0, fw, fh);
    const rgb = getAccent().join(",");
    const x1 = fw * (0.24 + 0.16 * Math.sin(t * 0.55));
    const y1 = fh * (0.38 + 0.14 * Math.cos(t * 0.44));
    const g = fxCtx.createRadialGradient(x1, y1, 0, x1, y1, fw * 0.36);
    g.addColorStop(0, `rgba(${rgb}, 0.22)`);
    g.addColorStop(1, "rgba(0,0,0,0)");
    fxCtx.fillStyle = g;
    fxCtx.fillRect(0, 0, fw, fh);
    if (stage.dataset.wall === "star_parallax" || stage.dataset.wall === "aurora_wave") {
      for (let i = 1; i <= 42*(sample.live_wallpaper_detail ?? 1); i++) {
        fxCtx.fillStyle = "rgba(255,255,255,"+(0.36+0.33*Math.sin(t*1.2+i*18))+")";
        fxCtx.beginPath();
        fxCtx.arc((fw*(i*0.618%1)+t*(1+i%3))%fw,fh*(i*0.413%1),i%6 ? 0.75 : 1.4,0,Math.PI*2);
        fxCtx.fill();
      }
    }
  }

  // Canvas strokes share the same measured envelope on the scope and dock.
  const unit=v=>Number.isFinite(v)?Math.max(0,Math.min(1,v)):0;
  const energy=new Float32Array(4), smooth=new Float32Array(4);
  const lights=Array.from({length:3},(_,i)=>{
    const el=document.createElement("i");
    el.className="audio-reflection audio-edge-"+i;
    el.setAttribute("aria-hidden","true");
    document.getElementById("shell").append(el);
    return el;
  });
  const reduced=matchMedia("(prefers-reduced-motion: reduce)");
  let lastPacket=0,lastGain=0,phase=0,studio=null,scopeVisible=false;
  let demoStart=0,previousStyle="",idle=true;
  const scopeObserver=new IntersectionObserver(entries=>{
    for(const entry of entries)if(entry.target===studio?.canvas)scopeVisible=entry.isIntersecting;
  });
  function bindScope(root) {
    scopeObserver.disconnect();scopeVisible=false;demoStart=0;studio=null;
    if(!root)return;
    const canvas=root.querySelector(".signal-view");
    const button=root.querySelector(".try-audio");
    studio={root,canvas,ctx:canvas.getContext("2d"),button,
      tracks:[...root.querySelectorAll(".freq-track i")],numbers:[...root.querySelectorAll(".freq-track output")]};
    scopeObserver.observe(canvas);
    const pattern=[.19,.38,.65,.54,.82,.48,.72,.55,.32,.48,.69,.34,.2,.43,.56,.14];
    for(const thumb of root.querySelectorAll(".style-signal")){
      visual(thumb.getContext("2d"),thumb.dataset.mode,pattern,[.76,.53,.61,.15],1.5,getGlowRgb().join(","),false);
    }
    for(const thumb of root.querySelectorAll(".surface-sample")){
      const mode=thumb.parentNode.dataset.surface;
      surface(thumb.getContext("2d"),mode,"silk",pattern,[.78,.63,.85,.3],1.23,"91,161,255",false,false);
    }
    button.onclick=()=>{
      demoStart=demoStart?0:performance.now();
      button.setAttribute("aria-pressed",String(!!demoStart));
      button.textContent=demoStart?button.dataset.stop:button.dataset.start;
      root.classList.toggle("demoing",!!demoStart);
      audioDirty=true;
    };
    audioDirty=true;
  }
  function visual(ctx,style,levels,metrics,clock,color,reducedMotion) {
    const width=ctx.canvas.width,height=ctx.canvas.height;
    ctx.clearRect(0,0,width,height);
    const strength=metrics[0]+metrics[1]+metrics[2]+metrics[3];
    if(strength<.002)return;
    const v=Math.min(1,strength*.68);
    const beat=metrics[3];
    const big=height>60;
    const center=height*(big?.5:.61),amp=height*(big?.39:.32);
    const rgb="rgb("+color+")";
    const paint=ctx.createLinearGradient(0,0,width,0);
    const colors=style==="prism"?["#ff7ab6","#ffbb73","#70fcc8","#65ceff","#c88fff"]:[rgb,"#92fcde","#ebfcff","#aaadff",rgb];
    colors.forEach((color,i)=>paint.addColorStop(i/4,color));
    ctx.save();ctx.lineCap="round";ctx.lineJoin="round";ctx.strokeStyle=paint;ctx.fillStyle=paint;
    const level=i=>reducedMotion?.5:unit(levels[i]);
    const t=reducedMotion?0:clock;
    const amount=reducedMotion?.55:v;
    const alpha=.25+.75*v;
    const stroke=(a,w)=>{
      ctx.globalAlpha=alpha*a;ctx.lineWidth=w;ctx.stroke();
    };
    const shine=(a,w)=>{stroke(.09*a,w*5);stroke(.21*a,w*2.3);stroke(a,w);};
    const ease=x=>Math.sin(Math.PI*x);
    const m=width*.025,span=width-2*m;
    if(style==="halo"||style==="orbit"){
      const n=style==="orbit"?3:5;
      for(let j=0;j<n;j++){
        const angle=t*(.8+j*.19)+j*2.1;
        const rx=span*(.29+.042*j);
        const ry=amp*(.14+.16*j+.28*(reducedMotion?.5:metrics[j%3]))*amount;
        ctx.beginPath();
        ctx.ellipse(width*.5,center,rx,ry,style==="orbit"?Math.sin(angle)*amp*.6/rx:0,0,Math.PI*2);
        shine(.68-j*.07,big?2.3:1.2);
        if(style==="orbit"){
          const dx=rx*Math.cos(angle);
          ctx.beginPath();ctx.arc(width*.5+dx,center+ry*Math.sin(angle)+dx*Math.sin(angle)*amp*.6/rx,(big?4:1.4)*(1+(reducedMotion?.5:metrics[j])),0,Math.PI*2);
          ctx.globalAlpha=alpha;ctx.fill();
        }
      }
    }else if(style==="pearls"){
      for(let i=0;i<16;i++){
        const a=level(i),x=m+span*(i+.5)/16,y=center+amp*(.18+a*.65)*Math.sin(t+i*.59);
        ctx.beginPath();ctx.arc(x,y,(big?2:.8)+(big?8:2.6)*a,0,Math.PI*2);
        ctx.globalAlpha=alpha*(.36+a*.64);ctx.fill();stroke(.2,3);
      }
    }else if(style==="crystal"||style==="prism"){
      const n=style==="prism"?3:1;
      for(let j=0;j<n;j++){
        ctx.beginPath();
        for(let i=0;i<16;i++){
          const a=level(i);
          const x=m+span*(i+.5)/16,y=center+Math.sin(t+i*.63+j)*amp*.25;
          const size=(.09+.7*a)*amp;
          const side=span/34*(.35+.65*a);
          const lean=(j-1)*side*.46;
          ctx.moveTo(x-side,y);ctx.lineTo(x+lean,y-size);ctx.lineTo(x+side,y);ctx.lineTo(x-lean,y+size);ctx.closePath();
        }
        ctx.globalAlpha=alpha*(n===1?.26:.12);ctx.fill();shine(.68/n+.22,big?1.8:1.1);
      }
    }else{
      const count=style==="tide"?4:6;
      for(let j=0;j<count;j++){
        ctx.beginPath();
        for(let i=0;i<=80;i++){
          const u=i/80,x=m+u*span;
          const index=(style==="wings"?Math.abs(2*u-1):u)*15;
          const k=Math.floor(index),f=index-k;
          const a=level(k)*(1-f)+level(Math.min(15,k+1))*f;
          const shape=style==="wings"?Math.sin(index*.48-t+j*.31)*(j%2?1:-1):
            style==="silk"?Math.sin(13*u+t+j*.46)*Math.cos(u*5-j*.18):Math.sin(9*u-t+j*.24);
          const y=center+amp*ease(u)*shape*(reducedMotion?.56:.1+.56*a+.26*metrics[j%3]+.08*beat);
          if(i===0)ctx.moveTo(x,y);else ctx.lineTo(x,y);
        }
        shine(.94-j*.13,big?2.3:1.25);
      }
    }
    ctx.restore();
  }
  function surface(ctx,mode,style,vals,mix,clock,color,quiet,move) {
    if(mode==="classic")return visual(ctx,style,vals,mix,clock,color,quiet);
    const w=ctx.canvas.width,h=ctx.canvas.height,t=quiet?0:clock;
    ctx.clearRect(0,0,w,h);
    const thumb=w===200;
    const brightness=Math.max(...mix);
    if(mode==="off"||brightness<.002){
      if(thumb){
        ctx.beginPath();ctx.arc(w/2,h/2,15,0,Math.PI*2);
        ctx.moveTo(w/2-11,h/2+11);ctx.lineTo(w/2+11,h/2-11);
        ctx.lineWidth=3.5;ctx.strokeStyle="#cbdcf490";ctx.stroke();
      }
      return;
    }
    const [bass,mid,air,hit]=quiet?[.55,.55,.55,0]:mix;
    ctx.save();ctx.globalCompositeOperation="lighter";
    const pool=(x,y,width,height,c,opacity)=>{
      ctx.save();ctx.translate(x*w,y*h);ctx.scale(width*w,height*h);
      const g=ctx.createRadialGradient(0,0,0,0,0,1);
      g.addColorStop(0,c);g.addColorStop(.5,c+"88");g.addColorStop(1,c+"00");
      ctx.fillStyle=g;ctx.globalAlpha=unit(opacity*brightness);ctx.fillRect(-1,-1,2,2);ctx.restore();
    };
    if(mode==="water"){
      pool(.38,.52,.46,.63,"#1cb9d8",.3+mid*.4);
      pool(.79,.57,.32,.65,"#586aff",.28+air*.38);
      for(let i=0;i<3;i++){
        const x=w*(.22+i*.28),y=h*(.49+Math.sin(t*.53+i*4.4)*.13);
        for(let k=0;k<3;k++){
          const age=(t*.35+i*.47+k/3)%1;
          const radius=.02+.22*age;
          ctx.beginPath();ctx.ellipse(x,y,w*radius,h*radius*1.65,0,0,Math.PI*2);
          ctx.strokeStyle=i===2?"#b9bcff":"#8ef8ff";
          ctx.lineWidth=1+2.2*(1-age);ctx.globalAlpha=brightness*(1-age)*(.55+mix[i]*.4);
          ctx.stroke();
        }
      }
    }else if(mode==="facets"){
      const palette=["#895aff","#3c9bfc","#28dfd6","#df76ff"];
      const n=thumb?6:11;
      for(let i=-1;i<n+1;i++){
        const x=(i+.35*Math.cos(t*.73+i))/n;
        const c=palette[(i+5)%4];
        const k=(1+Math.sin(i*1.6+t*1.13))*.5;
        const tip=h*(.48+.24*Math.sin(t*.7+i*2.4));
        const g=ctx.createLinearGradient(x*w,0,(x+1/n)*w,h);
        g.addColorStop(0,c+"00");g.addColorStop(.54,c);g.addColorStop(.56,"#deffff");g.addColorStop(.58,c);g.addColorStop(1,c+"00");
        ctx.fillStyle=g;ctx.globalAlpha=brightness*(.2+.65*k+.15*hit);
        ctx.beginPath();ctx.moveTo(x*w,0);ctx.lineTo((x+1.6/n)*w,tip);
        ctx.lineTo(x*w,h);ctx.lineTo((x+.58/n)*w,tip);ctx.closePath();ctx.fill();
      }
      pool(.46,.5,.35,.56,"#237acf",.55);
    }else{
      for(let j=0;j<5;j++){
        const x=.1+.2*j+.075*Math.sin(t*.77+j*3.3);
        const y=.5+.2*Math.cos(t+j*1.46);
        const v=mix[j%3];
        pool(x,y,.27+.055*v,.48+.21*v,["#6343fd","#00b1e6","#19e9af","#5a9cfa","#a850ff"][j],.28+.52*v);
      }
      for(let j=0;j<3;j++){
        const x=.24+.25*j+.11*Math.cos(t*.52+j*2.03);
        pool(x,.52+.11*Math.sin(t+j*.75),.15,.21+.12*bass,"#89ffe4",.47+.2*hit);
      }
    }
    if(!thumb&&move&&h>60){
      for(let i=0;i<7;i++){
        const x=w*(.5+(i-3)*.082);
        const lift=quiet?0:(.5+.5*Math.cos(i*.85-t*2.3))*h*.16*(bass+hit*.5);
        ctx.beginPath();ctx.roundRect(x-21,h*.38-lift,42,42,12);
        ctx.globalAlpha=.8;ctx.lineWidth=2;ctx.strokeStyle="#dfffff";ctx.stroke();
        ctx.globalAlpha=.25;ctx.fillStyle="#8eeaff";ctx.fill();
      }
    }
    ctx.restore();
  }
  // Demo frames never enter the app's telemetry or the wallpaper signal.
  function drawAudio(now,cfg,drawDock) {
    if(!cfg)return;
    if(now-lastPacket>700 && (audioTarget>0||energy.some(Boolean))){audioTarget=0;energy.fill(0);bands.fill(0);audioDirty=true;}
    const style=cfg.spectrum_style||"crystal",mode=cfg.sound_surface||"aurora",speed=cfg.sound_tempo??1;
    const gain=cfg.spectrum_strength??1;
    const quiet=reduced.matches||cfg.animation_preset==="reduce_motion";
    if(idle&&!audioDirty&&!demoStart&&previousStyle===style+mode&&lastGain===gain)return;
    if(now-lastAudio<(quiet?78:28)&&!audioDirty)return;
    const dt=Math.min(.1,(now-lastAudio)*.001);lastAudio=now;lastGain=gain;previousStyle=style+mode;
    const smoothStep=(v,to)=>v+(to-v)*(1-Math.exp(-dt*(to>v?30:15)));
    audioLevel=smoothStep(audioLevel,audioTarget);
    let peak=0;
    for(let i=0;i<4;i++){
      smooth[i]=smoothStep(smooth[i],unit(energy[i]*gain));peak=Math.max(peak,smooth[i]);
    }
    idle=peak<.002&&audioLevel<.002&&audioTarget===0&&!energy.some(x=>x>.001);
    if(idle)smooth.fill(0);
    if(!quiet)phase+=dt*speed*(.8+smooth[0]*2+smooth[2]*.8);
    const [bass,mid,treble,hit]=smooth;
    const light=cfg.audio_light&&!idle;
    const power=[bass*.87+hit*.22,mid*.89,treble*.95+hit*.12];
    const direction=style==="wings"?-1:1;
    for(let i=0;i<3;i++){
      const el=lights[i];
      const v=unit(power[i]);
      el.style.opacity=light?Math.min(quiet?.42:.85,v*(quiet?.65:1.3)).toFixed(3):"0";
      if(light&&!quiet){
        const drift=Math.sin(phase*.48+i*1.93)*20*direction;
        el.style.transform=i===0?"translate3d("+drift+"%,0,0) scaleY("+(1+v*.83)+")":
          i===1?"translate3d(0,"+drift+"%,0) scaleX("+(1+v*.69)+")":
          "translate3d("+(-drift)+"%,0,0) scaleY("+(1+v*.65)+")";
      }else el.style.transform="";
    }
    const meters=bands.map(v=>unit(v*gain));
    const glow=getGlowRgb().join(",");
    if(drawDock||idle){
      const side=["left","right"].includes(stage.dataset.edge);
      const aw=(side?capsule.clientHeight:capsule.clientWidth)-24;
      if(aw>0&&audioCanvas.width!==aw*2){
        audioCanvas.width=aw*2;audioCanvas.height=48;audioCanvas.style.setProperty("--vertical-length",aw+"px");
      }
      if(cfg.audio_reactive_dock&&aw>0&&!idle)surface(audioCtx,mode,style,meters,smooth,phase,glow,quiet,false);
      else audioCtx.clearRect(0,0,audioCanvas.width,audioCanvas.height);
      stage.style.setProperty("--sound-level",String(light?peak:0));
    }
    if(studio&&studio.root.isConnected){
      const {button,root,tracks,numbers,ctx}=studio;
      const elapsed=(now-demoStart)*.001;
      if(demoStart&&elapsed>=5){
        demoStart=0;button.textContent=button.dataset.start;button.setAttribute("aria-pressed","false");root.classList.remove("demoing");
      }
      if(scopeVisible||audioDirty||demoStart||idle){
        const vals=demoStart?meters.map((_,i)=>unit(gain*(.48+.31*Math.sin(elapsed*5+i*.6)+.18*Math.cos(i+elapsed*3)))):meters;
        const mix=demoStart?[vals[2],vals[7],vals[13],vals[0]]:smooth;
        surface(ctx,mode,style,vals,mix,demoStart?elapsed*2*speed:phase,glow,quiet,cfg.sound_icon_motion);
        tracks.forEach((track,i)=>{
          track.style.transform="scaleX("+unit(smooth[i])+")";
          const percent=Math.round(smooth[i]*100)+"%";
          if(numbers[i].textContent!==percent)numbers[i].textContent=percent;
        });

      }
    }
    audioDirty=false;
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
    click=[(e.clientX-r.left)/r.width,(e.clientY-r.top)/r.height,performance.now()];
  });
  function drawNative(now,cfg){
    const mode=Object.keys(LIVE_MAP).indexOf(cfg.live_wallpaper_mode);
    if(mode<0||!nativeContext||location.hostname!=="velor.localhost")return false;
    const still=stage.classList.contains("reduced");
    if(inFlight||now<nextRender||(still&&renderedKey===sceneKey))return renderedKey===sceneKey;
    const key=sceneKey;
    const args=[mode,still?7:(now-t0)/1000,cfg.live_wallpaper_speed,cfg.live_wallpaper_intensity,
      cfg.live_wallpaper_bloom,cfg.live_wallpaper_detail,cfg.live_wallpaper_interactive,
      cfg.live_wallpaper_audio?Math.min(1,audioTarget*(cfg.spectrum_strength??1)):0,...pointer,...lastTheme.accent.slice(0,3),...lastTheme.tint.slice(0,3)];
    const dt=Math.max(.008,(now-lastSceneFrame)*.001);
    velocity=velocity.map((v,i)=>v+(Math.max(-3,Math.min(3,(pointer[i]-prevPointer[i])/dt))-v)*(1-Math.exp(-dt*9)));
    prevPointer=pointer;lastSceneFrame=now;
    if(!still){
      args.push(...velocity,click[0],click[1],(now-click[2])*.001);
      args.push(...energy.map(x=>cfg.live_wallpaper_audio?Math.min(1,x*(cfg.spectrum_strength??1)):0));
      for(const [x,y,at] of contacts)if(now-at<1400)args.push(x,y,Math.max(0,now-at)*.001,1);
    }
    inFlight=true;nextRender=now+1000/30-1;
    fetch("/scene.rgba?"+args.map(n=>Number(n??1).toFixed(4)).join(","),{cache:"no-store",signal:AbortSignal.timeout(4500)})
      .then(r=>{if(!r.ok)throw Error("preview");return r.arrayBuffer()})
      .then(data=>{
        if(key!==sceneKey||document.hidden)return;
        if(data.byteLength!==640*256*4)throw Error("size");
        nativeContext.putImageData(new ImageData(new Uint8ClampedArray(data),640,256),0,0);
        nativeFrame.style.opacity="1";renderedKey=key;
        fxCtx.clearRect(0,0,fxCanvas.width,fxCanvas.height);
      }).catch(()=>{nextRender=performance.now()+10000;nativeFrame.style.opacity="0";renderedKey="";})
      .finally(()=>{inFlight=false;});
    return renderedKey===sceneKey;
  }

  function frame(now) {
    requestAnimationFrame(frame);
    if (document.hidden || document.querySelector(".finder[open]")) return;
    if (!visible || stageWrap.classList.contains("hidden")) {
      drawAudio(now,sample||getCfg(),false);
      return;
    }
    if (hoverX === null && now - lastFrame < 1000/60-1) return;
    lastFrame = now;
    const cfg = sample || getCfg();
    if (!cfg) return;
    const t = (now - t0) * 0.001;
    if (needsLayout) measureSlots();

    const rad = Math.max(58, cfg.magnification_radius_dip * 0.85);
    const maxMag = stage.classList.contains("reduced") ? 1 : Math.min(1.7, Math.max(1.0, cfg.magnification_scale));
    const glowOn = cfg.glow_effect !== "off";
    for (let i = 0; i < slots.length; i++) {
      const { el, glow, idx } = slots[i];
      if (hoverX === null) {
        const sway=cfg.sound_icon_motion&&cfg.audio_reactive_dock&&!stage.classList.contains("reduced")&&!idle;
        const amplitude=sway?(1+Math.cos(i*.87-phase*2.3))*.5*(smooth[0]*2+smooth[3]*2):0;
        const edge=stage.dataset.edge;
        const wave=amplitude>0?"translate"+(edge==="left"||edge==="right"?"X":"Y")+"("+((edge==="top"||edge==="left")?amplitude:-amplitude).toFixed(2)+"px) scale(1)":"translateY(0px) scale(1)";
        if(el.style.transform!==wave)el.style.transform=wave;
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

    drawAudio(now,cfg,true);
    const fw = stage.clientWidth;
    const fh = stage.clientHeight;
    if (fw > 0 && (fxCanvas.width !== fw || fxCanvas.height !== fh)) { fxCanvas.width = fw; fxCanvas.height = fh; }
    if(fw>0 && LIVE_MAP[cfg.live_wallpaper_mode] && !drawNative(now,cfg) && !stage.classList.contains("reduced")) drawAmbient(now,fw,fh);
  }

  new ResizeObserver(()=>{if(stage.clientWidth && getCfg && sample)sync(sample,lastTheme);}).observe(stage);
  new IntersectionObserver(([entry]) => { visible = entry.isIntersecting; }).observe(stage);
  bg.onerror = () => { if (bg.getAttribute("src") !== "assets/sonoma.jpg") bg.src = "assets/sonoma.jpg"; };
  stage.addEventListener("pointermove", ev => {
    if (stage.classList.contains("reduced")) return;
    const box = stage.getBoundingClientRect();
    pointer=[(ev.clientX-box.left)/box.width,(ev.clientY-box.top)/box.height];
    const now=performance.now();
    if(contacts.length && now-contacts[0][2]>350)contacts.length=0;
    if(!contacts.length||now-contacts[0][2]>=60){contacts.unshift([...pointer,now]);contacts.length=Math.min(12,contacts.length);}
    const strength = sample?.live_wallpaper_interactive ?? 1;
    stage.style.setProperty("--pan-x", (0.5-(ev.clientX-box.left)/box.width)*12*strength+"px");
    stage.style.setProperty("--pan-y", (0.5-(ev.clientY-box.top)/box.height)*8*strength+"px");
  });
  capsule.addEventListener("mousemove", (ev) => {
    const r = stage.getBoundingClientRect();
    hoverX = ["left","right"].includes(stage.dataset.edge)?ev.clientY-r.top:ev.clientX-r.left;
  });
  capsule.addEventListener("mouseleave", () => { hoverX = null; hoveredIdx = -1; tooltip.classList.remove("show"); });
  window.addEventListener("resize", () => { needsLayout = true; }, { passive: true });

  return {
    artwork,
    init(cfgFn, accentFn, glowFn, appIconsFn) {
      getCfg = cfgFn; getAccent = accentFn; getGlowRgb = glowFn;
      getAppIcons = appIconsFn || (() => []);
      buildSlots();
      requestAnimationFrame(frame);
    },
    bindScope,
    setAudioPeak(peak,values,mix) {
      lastPacket=performance.now();audioTarget=unit(peak);
      bands=values?.length===16?values.map(unit):Array(16).fill(0);
      if(mix?.length===4)energy.set(mix.map(unit));
      else energy.set([Math.max(...bands.slice(0,5)),Math.max(...bands.slice(5,11)),Math.max(...bands.slice(11)),0]);
      if(!energy.some(Boolean)&&audioTarget>0&&!bands.some(Boolean))energy[1]=audioTarget;
      audioDirty=audioDirty||!idle||audioTarget>0||energy.some(Boolean);
    },
    sync,
  };
})();
