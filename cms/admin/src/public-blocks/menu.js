import { cl, focusNoScroll, ga, qsa, qs, ra } from "./dom.js";

const SUB = "details.od-menu-sub";
const OPEN = SUB + "[open]";
const DLG = "dialog[open]";
const closeSub = (d, focus) => {
  d.open = false;
  ra(d, "open");
  if (focus) focusNoScroll(qs(d, "summary"));
};
const closeOther = (target) => {
  const openSubs = qsa(document, OPEN);
  if (!openSubs.length) return;
  const inside = cl(target, SUB);
  openSubs.forEach((d) => {
    if (d !== inside && !(inside && d.contains(inside))) closeSub(d);
  });
};

export function initMenuSubmenus(signal) {
  const on = (t, fn, opt) => document.addEventListener(t, fn, opt);
  on("click", (e) => {
    const link = cl(e.target, "summary a[href]");
    if (link && (ga(link, "href") || "") === "#") e.preventDefault();
    closeOther(e.target);
  }, { signal });
  on("focusin", (e) => closeOther(e.target), { signal });
  on("keydown", (e) => {
    if (e.key !== "Escape") return;
    const dlg = cl(e.target, DLG) || cl(document.activeElement, DLG) || qs(document, DLG);
    const openSubs = qsa(dlg || document, OPEN);
    if (!openSubs.length) return;
    e.preventDefault();
    e.stopPropagation();
    const targetSub = openSubs.find((d) => d.contains(document.activeElement) || d.contains(e.target)) || openSubs[openSubs.length - 1];
    for (let i = openSubs.length - 1; i >= 0; i -= 1) closeSub(openSubs[i], openSubs[i] === targetSub);
  }, { capture: true, signal });
}
