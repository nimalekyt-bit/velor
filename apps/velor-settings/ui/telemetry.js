import { $, cfg, state } from "./model.js";

// A single reply-driven timer. Native "ready" supplies the first sample.
// While music plays, count IPC time towards the original frame budget.
export function watchStats(send, finder, currentTab, updateStats) {
  let timer, scrollEnd, requestedAt = 0, pending = false, lastSound = -Infinity;
  const paused = () => window.__parked || document.hidden || window.__scrolling || finder.open;

  function delay(now) {
    const tab = currentTab();
    const sound = tab === "animations";
    if (!state.stats) return sound ? 550 : 2000;
    const reactive = cfg.audio_light || sound ||
      (["appearance", "dock", "wallpapers"].includes(tab) &&
       (cfg.audio_reactive_dock || cfg.live_wallpaper_audio));
    if (!reactive) return tab === "dock" ? 1100 : 2200;
    // Hold the fast path across gaps between beats, then back off in silence.
    if (now - lastSound < 1200) return sound ? 16 : 31;
    return sound ? 48 : 120;
  }

  function schedule(ms) {
    clearTimeout(timer);
    if (!paused()) timer = setTimeout(request, ms);
  }
  function request() {
    if (paused()) return;
    const now = performance.now();
    if (pending && now - requestedAt < 800) {
      schedule(800 - (now - requestedAt));
      return;
    }
    pending = true;
    requestedAt = now;
    schedule(800);
    send({cmd: "get_stats"});
  }

  window.__velorStats = data => {
    const now = performance.now();
    if (data?.audio_peak > .001 || data?.audio_energy?.some(x => x > .001)) lastSound = now;
    const elapsed = pending ? now - requestedAt : 0;
    pending = false;
    updateStats(data);
    schedule(Math.max(1, delay(now) - elapsed));
  };

  function resume() {
    window.VelorStage.invalidate();
    schedule(0);
  }
  $("content").addEventListener("scroll", () => {
    window.__scrolling = true;
    clearTimeout(scrollEnd);
    scrollEnd = setTimeout(() => {
      window.__scrolling = false;
      resume();
    }, 110);
  }, {passive: true});

  finder.addEventListener("close", resume);
  document.addEventListener("visibilitychange", resume);
  window.addEventListener("velor-park", () => clearTimeout(timer));
  window.addEventListener("velor-reopen", resume);
  window.addEventListener("focus", resume);
  $("nav").addEventListener("click", resume);
  schedule(800);
}
