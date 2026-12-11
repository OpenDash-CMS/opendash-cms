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
function copy(text, fallback, announce, onCopied) {
  if (navigator.clipboard?.writeText) {
    navigator.clipboard.writeText(text).then(() => {
      announce('Copied.');
      if (onCopied) onCopied();
    }).catch(() => fallback());
  } else fallback();
}
export function initReader(root, signal, announce) {
  const article = root.querySelector('[data-ods-article-content]');
  if (article) {
    const headings = [...article.querySelectorAll('h2,h3')];
    const ids = buildHeadingIds(headings.map(h => h.textContent), [...document.querySelectorAll('[id]')].map(n => n.id));
    headings.forEach((h,i) => { if (!h.id || document.querySelectorAll(`[id="${CSS.escape(h.id)}"]`).length > 1) h.id = ids[i]; });
    article.querySelectorAll('pre > code').forEach(code => {
      const pre = code.parentElement;
      if (pre.querySelector('[data-ods-copy-code]')) return;
      const button = document.createElement('button'); button.type = 'button'; button.className = 'ods-code-copy'; button.dataset.odsCopyCode = ''; button.textContent = 'Copy code';
      let resetTimer = 0;
      button.addEventListener('click', () => copy(codeText(code), () => { const range = document.createRange(); range.selectNodeContents(code); const sel = window.getSelection(); sel.removeAllRanges(); sel.addRange(range); announce('Select the code and press copy.'); }, announce, () => {
        window.clearTimeout(resetTimer);
        button.textContent = 'Copied!';
        button.dataset.odsCopied = 'true';
        resetTimer = window.setTimeout(() => {
          button.textContent = 'Copy code';
          delete button.dataset.odsCopied;
        }, 2000);
      }), {signal});
      pre.prepend(button); signal.addEventListener('abort', () => { window.clearTimeout(resetTimer); button.remove(); }, {once:true});
    });
  }
}
