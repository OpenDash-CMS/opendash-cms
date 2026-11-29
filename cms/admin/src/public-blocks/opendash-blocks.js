import { initTabs } from "./tabs.js";
import { initSliders } from "./slider.js";
import { initGalleries } from "./gallery.js";
import { initShare } from "./share.js";
import { initPopups } from "./popup.js";

let lifecycle;
function boot() {
  lifecycle?.abort();
  lifecycle = new AbortController();
  const signal = lifecycle.signal;
  initTabs(signal);
  initSliders(signal);
  initGalleries(signal);
  initShare(signal);
  initPopups(signal);
}

if (typeof window !== "undefined" && !window.__odBlocksInit) {
  window.__odBlocksInit = boot;
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", boot, { once: true });
  } else { boot(); }
}
