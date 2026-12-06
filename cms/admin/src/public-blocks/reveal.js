import { prefersReduced, qs, qsa, ra, sa } from "./dom.js";

export function initReveal(signal) {
  const reduced = prefersReduced();
  if (!reduced) {
    qsa(document, 'video[data-od-bg-video="1"]').forEach((v) => {
      sa(v, "autoplay", "");
      try {
        v.play?.()?.catch?.(() => {});
      } catch {}
    });
  }

  const items = qsa(document, "[data-od-reveal]");
  if (!items.length) return;
  if (reduced || qs(document, '[data-od-editable="1"]')) {
    items.forEach((el) => ra(el, "data-od-reveal-pending"));
    return;
  }

  const vh = () => window.innerHeight || document.documentElement?.clientHeight || 800;
  const pending = [];
  items.forEach((el) => {
    const r = el.getBoundingClientRect?.();
    if (!r || r.top < vh()) {
      ra(el, "data-od-reveal-pending");
    } else {
      sa(el, "data-od-reveal-pending", "1");
      pending.push(el);
    }
  });
  if (!pending.length) return;

  if (typeof window.IntersectionObserver === "function") {
    const io = new window.IntersectionObserver((entries) => {
      entries.forEach((entry) => {
        if (entry.isIntersecting) {
          ra(entry.target, "data-od-reveal-pending");
          io.unobserve(entry.target);
        }
      });
    }, { threshold: 0 });
    pending.forEach((el) => io.observe(el));
    signal?.addEventListener("abort", () => io.disconnect(), { once: true });
    return;
  }

  const scan = () => {
    const h = vh();
    pending.forEach((el) => {
      if (el.getBoundingClientRect?.().top < h) ra(el, "data-od-reveal-pending");
    });
  };
  window.addEventListener("scroll", scan, { passive: true, signal });
}