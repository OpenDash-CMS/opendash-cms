import { ga, qs, qsa } from "./dom.js";

export function initCountdowns(signal) {
  const roots = qsa(document, "[data-od-countdown]");
  if (!roots.length) return;

  roots.forEach((root) => {
    const targetMs = Date.parse(ga(root, "data-od-cd-target") || "");
    if (!Number.isFinite(targetMs)) return;
    const grid = qs(root, "[data-od-cd-grid]");
    const exp = qs(root, "[data-od-cd-expired]");
    const uD = qs(root, '[data-od-cd-unit="d"]');
    const uH = qs(root, '[data-od-cd-unit="h"]');
    const uM = qs(root, '[data-od-cd-unit="m"]');
    const uS = qs(root, '[data-od-cd-unit="s"]');

    const render = () => {
      const diff = targetMs - Date.now();
      if (diff <= 0) {
        grid?.classList.add("hidden");
        exp?.classList.remove("hidden");
        return true;
      }
      const sec = Math.floor(diff / 1000);
      const pad = (n) => String(n).padStart(2, "0");
      if (uD) uD.textContent = pad(Math.floor(sec / 86400));
      if (uH) uH.textContent = pad(Math.floor((sec % 86400) / 3600));
      if (uM) uM.textContent = pad(Math.floor((sec % 3600) / 60));
      if (uS) uS.textContent = pad(sec % 60);
      return false;
    };

    if (render()) return;
    const id = setInterval(() => {
      if (signal?.aborted || render()) clearInterval(id);
    }, 1000);
    signal?.addEventListener("abort", () => clearInterval(id), { once: true });
  });
}