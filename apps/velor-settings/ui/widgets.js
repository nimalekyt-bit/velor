import { cfg, t } from "./model.js";
import { card, makeToggleRow, sec } from "./controls.js";
export function buildWidgets(save) {
  const fragment=document.createDocumentFragment();
  const note=(cfg.widgets ??= {note:{enabled:false,text:""}}).note;
  const box=card();
  box.append(makeToggleRow("layers",t("widget-note"),t("widget-note-detail"),note.enabled,on=>{note.enabled=on;save();}));
  const row=document.createElement("div"); row.className="row-col";
  const input=document.createElement("input"); input.type="text"; input.maxLength=80;
  input.value=note.text; input.placeholder=t("widget-note-placeholder"); input.setAttribute("aria-label",t("widget-note"));
  input.addEventListener("change",()=>{note.text=input.value;save();});
  row.append(input);box.append(row);fragment.append(sec(t("widget-heading")),box);return fragment;
}
