import { cl, ga, qsa, qs, sa } from "./dom.js";

const slugify = (raw) =>
  raw
    .trim()
    .toLowerCase()
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .replace(/[\u0111\u0110]/g, "d")
    .replace(/[^a-z0-9\s-]/g, "")
    .trim()
    .replace(/\s+/g, "-") || "section";

export function initToc() {
  const navs = qsa(document, "[data-od-toc]");
  if (!navs.length) return;
  const used = new Set(qsa(document, "[id]").map((el) => el.id).filter(Boolean));

  navs.forEach((nav) => {
    const list = qs(nav, "[data-od-toc-list]");
    if (!list) return;
    const max = parseInt((ga(nav, "data-od-toc-max") || "h3").slice(1), 10) || 3;
    const sel = max >= 4 ? "h2, h3, h4" : max === 3 ? "h2, h3" : "h2";
    const pick = (root) =>
      qsa(root, sel).filter((h) => !cl(h, "dialog, nav, header, footer, .od-toc") && (h.textContent || "").trim());
    const entries = qsa(document, ".od-entry-content").map(pick).find((arr) => arr.length);
    const headings = entries || pick(qs(document, "main") || qs(document, "article") || document.body);
    if (!headings.length) {
      nav.style.display = "none";
      return;
    }
    nav.style.display = "";
    list.textContent = "";
    headings.forEach((h) => {
      if (!h.id) {
        const base = slugify(h.textContent || "");
        let id = base;
        let i = 2;
        while (used.has(id)) id = `${base}-${i++}`;
        used.add(id);
        h.id = id;
      }
      const lvl = parseInt((h.tagName || "H2").slice(1), 10) || 2;
      const li = document.createElement("li");
      if (lvl === 3) li.className = "pl-3";
      else if (lvl >= 4) li.className = "pl-6";
      const a = document.createElement("a");
      sa(a, "href", `#${h.id}`);
      a.className = "block hover:text-od-primary transition-colors";
      a.textContent = (h.textContent || "").trim();
      li.appendChild(a);
      list.appendChild(li);
    });
  });
}