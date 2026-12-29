import { tr } from "./model.js";

export function onPointerFrame(node,draw){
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

export function bindSpotlights(root) {
  root.querySelectorAll(".spot:not(.theme-card)").forEach((el) => {
    onPointerFrame(el,ev=>{
      const r = el.getBoundingClientRect();
      el.style.setProperty("--mx", `${ev.clientX - r.left}px`);
      el.style.setProperty("--my", `${ev.clientY - r.top}px`);
    });
  });
}

export function makeSeg(items, curVal, onPick) {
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

export function makeToggleRow(icon, label, hint, checked, onChange) {
  const row = document.createElement("div"); row.className = "row";
  row.innerHTML = `<div class="row-left"><span class="row-ico">${window.Prism.row(icon)}</span><div class="row-text"><span class="row-label">${label}</span>${hint ? `<span class="row-hint">${hint}</span>` : ""}</div></div><button class="switch${checked ? " on" : ""}" type="button"></button>`;
  const sw = row.querySelector(".switch");
  sw.setAttribute("role","switch"); sw.setAttribute("aria-label",label); sw.setAttribute("aria-checked",String(!!checked));
  sw.addEventListener("click", () => { const next = !sw.classList.contains("on"); sw.classList.toggle("on", next); sw.setAttribute("aria-checked",String(next)); onChange(next); });
  return row;
}

export function makeSliderRow(icon, label, val, min, max, step, fmt, onChange) {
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

export const card = () => { const c = document.createElement("div"); c.className = "glass-card"; return c; };
export const sec = (title, meta) => {
  const r = document.createElement("div"); r.className = "sec-row";
  r.innerHTML = `<span class="sec-title">${title}</span>${meta ? `<span class="sec-meta">${meta}</span>` : ""}`;
  return r;
};
export const segCol = (label, items, cur, onPick) => {
  const d = document.createElement("div"); d.className = "row-col";
  if (label) { const l = document.createElement("span"); l.className = "row-caption"; l.textContent = label; d.appendChild(l); }
  const group = makeSeg(items, cur, onPick);
  group.setAttribute("role", "group");
  if (label) group.setAttribute("aria-label", label);
  d.appendChild(group); return d;
};
