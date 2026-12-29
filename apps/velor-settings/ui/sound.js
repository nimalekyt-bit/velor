import { $, cfg, curTheme, fromHex, I, state, toHex, tr } from "./model.js";
import { makeSliderRow, makeToggleRow } from "./controls.js";

export function audioStatus(el,s){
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

export function soundPage(scheduleSave) {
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


  return buildSoundscape;
}
