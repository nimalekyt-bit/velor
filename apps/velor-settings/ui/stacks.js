import { cfg, t } from "./model.js";
import { card, makeToggleRow, sec, segCol } from "./controls.js";

export function buildStacks(save, render) {
  const fragment = document.createDocumentFragment();
  const stacks = cfg.stacks ??= { folders: [{kind:"downloads"},{kind:"screenshots"},{kind:"desktop"}], view:"fan" };
  fragment.append(sec(t("settings-stacks")));
  const box = card();
  box.append(segCol(null, [[t("stack-fan"),"fan"],[t("stack-grid"),"grid"]], stacks.view, value => {
    stacks.view=value; save();
  }));
  for (const [kind,key] of [["downloads","stack-downloads"],["screenshots","stack-screenshots"],["desktop","stack-desktop"]]) {
    box.append(makeToggleRow("folder", t(key), "", stacks.folders.some(f=>f.kind===kind), on=>{
      stacks.folders=stacks.folders.filter(f=>f.kind!==kind);
      if(on) stacks.folders.push({kind});
      save();
    }));
  }
  const row=document.createElement("div"); row.className="row-col";
  const label=document.createElement("label"); label.className="row-caption"; label.textContent=t("settings-stack-custom");
  const input=document.createElement("textarea"); input.rows=3; input.placeholder=t("settings-stack-paths");
  input.value=stacks.folders.filter(f=>f.kind==="custom").map(f=>f.path).join("\n");
  input.setAttribute("aria-label",t("settings-stack-custom"));
  input.addEventListener("change",()=>{
    const paths=[...new Set(input.value.split(/\r?\n/).map(p=>p.trim()).filter(Boolean))];
    if(paths.some(p=>!/^([a-z]:[\\/]|\\\\)/i.test(p))) {
      input.setCustomValidity(t("settings-stack-paths")); input.reportValidity(); return;
    }
    input.setCustomValidity("");
    stacks.folders=[...stacks.folders.filter(f=>f.kind!=="custom"),...paths.slice(0,13).map(path=>({kind:"custom",path}))];
    save();
  });
  row.append(label,input); box.append(row); fragment.append(box); return fragment;
}
