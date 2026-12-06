import { cl, ga, sa } from "./dom.js";

export function initEmbeds(signal) {
  document.addEventListener("click", (e) => {
    const btn = cl(e.target, ".od-embed [data-od-embed-trigger]");
    if (!btn) return;
    const src = ga(btn, "data-od-embed-src") || "";
    let ok = false;
    try {
      ok = new URL(src).protocol === "https:";
    } catch {}
    if (!ok) return;
    const fr = document.createElement("iframe");
    sa(fr, "src", src);
    sa(fr, "title", ga(btn, "data-od-embed-title") || "Embedded media");
    sa(fr, "sandbox", "allow-scripts allow-same-origin allow-presentation allow-popups");
    sa(fr, "allow", "autoplay; encrypted-media; picture-in-picture; fullscreen");
    sa(fr, "loading", "eager");
    sa(fr, "referrerpolicy", "strict-origin-when-cross-origin");
    sa(fr, "allowfullscreen", "");
    fr.className = "h-full w-full border-0";
    btn.parentElement?.replaceChild(fr, btn);
  }, { signal });
}