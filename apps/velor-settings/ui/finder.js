import { $, cfg, t, tr, view } from "./model.js";
import { onPointerFrame } from "./controls.js";
import { shortcutTitle } from "./pages.js";
import { captureTitle } from "./appearance.js";

const SEARCH_KEYS = [
  ["appearance", "settings-tab-appearance", ["theme", "vibe", "тема", "вайб", "оформ", "squircle", "икон"]],
  ["wallpapers", "settings-tab-wallpapers", ["wall", "live", "aurora", "rain", "star", "обои", "аврора", "дождь", "космос", "волн", "bloom", "свеч", "яркост", "детал"]],
  ["dock", "settings-tab-dock", ["dock", "bar", "size", "ind", "док", "панел", "размер", "индик", "пилюл", "точк", "glass", "blur", "opacity", "стекл", "прозрач", "размыт", "преломл", "блик", "оттен"]],
  ["animations", "settings-tab-animations", ["anim", "glow", "ripple", "click", "audio", "свеч", "аним", "клик", "искр", "муз"]],
  ["display", "settings-tab-display", ["game", "oled", "mon", "игр", "монитор", "диспл", "экран", "hud"]],
  ["system", "settings-tab-system", ["lang", "sys", "reset", "язык", "сист", "сброс", "обнов"]],
];

const symbols={
  up:'<path d="M12 20V4m-7 7 7-7 7 7"/>',
  down:'<path d="M12 4v16m-7-7 7 7 7-7"/>',
  enter:'<path d="M20 5v8H4m5-5-5 5 5 5"/>',
  clear:'<path d="m6 6 12 12m0-12L6 18"/>'
};
const opticFor={lens:"lens",glass:"appearance",wave:"acoustic",switch:"panes",glow:"animations",speed:"dial",wall:"wallpapers",dock:"dock",display:"display",system:"system"};
export const glyph=key=>opticFor[key]?window.Prism.icon(opticFor[key]):'<svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">'+symbols[key]+'</svg>';

export function mountFinder({ openSection, renderPage, NAV_FLAT }) {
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
    ["dock",["win+v","буфер","история","clipboard","history"],t("settings-clipboard")],
    ["dock",["obs","live pill","источники","запись","sources","recording"],t("settings-sources")],
    ["dock",["колесо мыши","прокрутка","громкость","рабочие столы","mouse wheel","scroll","volume","virtual desktops"],t("settings-wheel-bar")],
    ["dock",["колесо мыши","прокрутка","громкость","смена трека","плеер","капсула","mouse wheel","scroll","volume","track","dynamic island","live pill"],t("settings-wheel-pill")],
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
    sInp.value="";$("searchClear").hidden=true;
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
    view.resetArmed=false;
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
    if(e.key==="Escape"&&view.resetArmed){view.resetArmed=false;renderPage(true);return;}
    if(e.target!==sInp)return;
    if(!finder.open&&["Enter","ArrowDown"].includes(e.key)){e.preventDefault();showFinder();return;}
    if(!finder.open)return;
    if(["ArrowDown","ArrowUp"].includes(e.key)){e.preventDefault();markResult(selectedResult+(e.key==="ArrowDown"?1:-1),true);}
    if(e.key==="Enter"){e.preventDefault();findList.querySelector('[aria-selected="true"]')?.click();}
  });


  return { finder, hideFinder, sInp };
}
