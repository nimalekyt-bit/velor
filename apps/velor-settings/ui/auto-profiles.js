import {cfg,state,t} from "./model.js";
import {card,sec,makeToggleRow} from "./controls.js";
export function buildAutoProfiles(save,render) {
  const fragment=document.createDocumentFragment();
  const profiles=(cfg.auto_profiles ??= {day_night_enabled:false,day_start_hour:7,night_start_hour:20,day_theme:"liquid_glass_light",night_theme:"liquid_glass_dark",app_rules:[]});
  fragment.append(sec(t("auto-heading"),t("auto-note")));
  const box=card();
  box.append(makeToggleRow("sun",t("auto-day-night"),"",profiles.day_night_enabled,value=>{profiles.day_night_enabled=value;save();}));
  function row(title,control){const row=document.createElement("label");row.className="row";const text=document.createElement("span");text.className="row-label";text.textContent=title;row.append(text,control);return row;}
  function theme(value,change){const select=document.createElement("select");select.className="select";
    const themes=[...(state.themes||[])];if(!themes.some(x=>x.id===value))themes.push({id:value,name:value});
    for(const entry of themes){const option=document.createElement("option");option.value=entry.id;option.textContent=entry.name||entry.id;select.append(option);}
    select.value=value;select.onchange=()=>{change(select.value);save();};return select;}
  for(const [key,label] of [["day_theme","auto-day"],["night_theme","auto-night"]])box.append(row(t(label),theme(profiles[key],value=>profiles[key]=value)));
  for(const [key,label] of [["day_start_hour","auto-day-hour"],["night_start_hour","auto-night-hour"]]) {
    const hour=document.createElement("input");hour.type="number";hour.min="0";hour.max="23";hour.step="1";hour.value=profiles[key];
    hour.onchange=()=>{if(hour.checkValidity()){profiles[key]=Number(hour.value);save();}};box.append(row(t(label),hour));
  }
  fragment.append(box,sec(t("auto-rules")));
  const rules=card();
  profiles.app_rules.forEach((rule,index)=>{
    const line=document.createElement("div");line.className="row";
    const process=document.createElement("input");process.type="text";process.maxLength=128;process.value=rule.process_name;process.placeholder=t("auto-process");process.setAttribute("aria-label",t("auto-process"));
    process.onchange=()=>{rule.process_name=process.value.trim();save();};
    const remove=document.createElement("button");remove.className="btn";remove.textContent=t("auto-remove");remove.onclick=()=>{profiles.app_rules.splice(index,1);save();render();};
    line.append(process,theme(rule.theme_id,value=>rule.theme_id=value),remove);rules.append(line);
  });
  const add=document.createElement("button");add.className="btn";add.textContent=t("auto-add");add.disabled=profiles.app_rules.length>=32;
  add.onclick=()=>{profiles.app_rules.push({process_name:"",theme_id:cfg.active_theme});save();render();};rules.append(add);fragment.append(rules);return fragment;
}
