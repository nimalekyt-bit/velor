export let state = window.__VELOR_INIT__ || {};
export let cfg = state.config || {};
let i18n = state.i18n || {};
export const ru = () => /[А-Яа-я]/.test(t("settings-tab-appearance"));
export const tr = (russian, english) => ru() ? russian : english;
export const $ = id => document.getElementById(id);
export const I = window.VELOR_ICONS;
export const t = (k, fallback) => i18n[k] || fallback || k;
export const curTheme = () => (state.themes || []).find((x) => x.id === cfg.active_theme) || { name: "Liquid Glass", accent: [0.23, 0.51, 0.96], tint: [0.06, 0.08, 0.14, 0.65] };
export const rgbArr = (c) => [Math.round(c[0] * 255), Math.round(c[1] * 255), Math.round(c[2] * 255)];
export const toHex = (c) => "#" + rgbArr(c).map((v) => v.toString(16).padStart(2, "0")).join("");
export const fromHex = (h) => [parseInt(h.slice(1, 3), 16) / 255, parseInt(h.slice(3, 5), 16) / 255, parseInt(h.slice(5, 7), 16) / 255];

export function getGlowRgb() {
  if (cfg.glow_color_mode === "custom" && cfg.glow_custom_color) return rgbArr(cfg.glow_custom_color);
  return rgbArr(curTheme().accent);
}

// Pages import live bindings. Replacing the whole configuration on Undo or
// native hydration must also update callbacks attached before the change.
export const view = { showThemes: false, resetArmed: false };
export function setConfig(next) {
  cfg = next;
}
export function hydrate(next) {
  state = next;
  setConfig(next.config || {});
  i18n = next.i18n || {};
}
