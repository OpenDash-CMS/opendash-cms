export function buildHeadingIds(texts, occupied = []) {
  const used = new Set(occupied);
  return texts.map(text => {
    const base = text.normalize('NFD').replace(/\p{M}/gu, '').replace(/[đĐ]/g, 'd').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'section';
    let id = base, suffix = 1;
    while (used.has(id)) id = `${base}-${++suffix}`;
    used.add(id); return id;
  });
}
export function codeText(code) { return code.textContent || ''; }
function copy(text, fallback, announce) {
  if (navigator.clipboard?.writeText) navigator.clipboard.writeText(text).then(() => announce('Đã sao chép.')).catch(() => fallback());
  else fallback();
}
export function initReader(root, signal, announce) {
  const article = root.querySelector('[data-ods-article-content]');
  if (article) {
    const headings = [...article.querySelectorAll('h2,h3')];
    const ids = buildHeadingIds(headings.map(h => h.textContent), [...document.querySelectorAll('[id]')].map(n => n.id));
    headings.forEach((h,i) => { if (!h.id || document.querySelectorAll(`[id="${CSS.escape(h.id)}"]`).length > 1) h.id = ids[i]; });
    root.querySelectorAll('[data-ods-toc]').forEach(toc => {
      if (headings.length < 2) { toc.hidden = true; return; }
      const list = toc.querySelector('ol'); list.replaceChildren();
      headings.forEach(h => { const li = document.createElement('li'), a = document.createElement('a'); a.href = `#${encodeURIComponent(h.id)}`; a.textContent = h.textContent; if (h.tagName === 'H3') li.className = 'ods-toc-sub'; li.append(a); list.append(li); });
      toc.hidden = false;
    });
    article.querySelectorAll('pre > code').forEach(code => {
      const pre = code.parentElement;
      if (pre.querySelector('[data-ods-copy-code]')) return;
      const button = document.createElement('button'); button.type = 'button'; button.className = 'ods-code-copy'; button.dataset.odsCopyCode = ''; button.textContent = 'Sao chép mã';
      button.addEventListener('click', () => copy(codeText(code), () => { const range = document.createRange(); range.selectNodeContents(code); const sel = window.getSelection(); sel.removeAllRanges(); sel.addRange(range); announce('Chọn mã và dùng phím sao chép.'); }, announce), {signal});
      pre.prepend(button); signal.addEventListener('abort', () => button.remove(), {once:true});
    });
  }
  root.querySelectorAll('[data-ods-copy-link]').forEach(button => {
    const canonical = document.querySelector('link[rel="canonical"]')?.href || root.querySelector('[data-ods-permalink]')?.href;
    if (!canonical) return;
    const url = new URL(canonical);
    if (url.origin !== location.origin || url.search || /\/(api|admin)\//.test(url.pathname)) return;
    button.hidden = false;
    button.removeAttribute('aria-disabled');
    button.addEventListener('click', () => copy(url.href, () => { announce('Đường dẫn bài viết: ' + url.href); }, announce), {signal});
  });
}
