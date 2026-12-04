/**
 * Copy-to-clipboard support for declarative code-showcase blocks and Classic <pre><code>.
 */

export function extractCodeText(preElement) {
  if (!preElement) {
    return '';
  }
  const code = preElement.querySelector('code');
  return (code ? code.textContent : preElement.textContent) || '';
}

function attachCopyHandler(button, getText, liveRegion, signal) {
  const defaultLabel = button.textContent || 'Copy';
  const copiedLabel = button.dataset.copiedLabel || 'Copied';
  const failedLabel = button.dataset.failedLabel || 'Copy failed';

  button.addEventListener(
    'click',
    async () => {
      const value = getText().replace(/\n+$/, '');
      if (!value) {
        return;
      }
      try {
        if (navigator.clipboard && typeof navigator.clipboard.writeText === 'function') {
          await navigator.clipboard.writeText(value);
        } else {
          throw new Error('Clipboard API unavailable');
        }
        button.textContent = copiedLabel;
        if (liveRegion) {
          liveRegion.textContent = copiedLabel;
        }
      } catch {
        button.textContent = failedLabel;
        if (liveRegion) {
          liveRegion.textContent = failedLabel;
        }
      }
      window.setTimeout(() => {
        button.textContent = defaultLabel;
      }, 1800);
    },
    { signal },
  );
}

export function initCodeCopy(root = document, signal) {
  let liveRegion = root.querySelector('[data-odc-copy-status]');
  if (!liveRegion && root.body) {
    liveRegion = document.createElement('p');
    liveRegion.className = 'odc-sr-only';
    liveRegion.setAttribute('aria-live', 'polite');
    liveRegion.dataset.odcCopyStatus = '';
    root.body.appendChild(liveRegion);
  }

  for (const box of root.querySelectorAll('[data-odc-code]')) {
    const pre = box.querySelector('pre');
    const btn = box.querySelector('[data-odc-copy-code]');
    if (pre && btn) {
      attachCopyHandler(btn, () => extractCodeText(pre), liveRegion, signal);
    }
  }

  const proseContainers = root.querySelectorAll('[data-odc-doc-content], .odc-doc-content, .odc-prose');
  for (const container of proseContainers) {
    for (const pre of container.querySelectorAll('pre')) {
      if (pre.closest('[data-odc-code]')) {
        continue;
      }
      const wrapper = document.createElement('div');
      wrapper.className = 'odc-code-box';
      wrapper.style.marginBlock = '20px';

      const head = document.createElement('div');
      head.className = 'odc-code-head';
      const badge = document.createElement('span');
      badge.textContent = 'CODE';
      const btn = document.createElement('button');
      btn.type = 'button';
      btn.className = 'odc-copy-btn';
      btn.textContent = 'Copy';
      head.append(badge, btn);

      pre.parentNode.insertBefore(wrapper, pre);
      wrapper.append(head, pre);
      pre.style.margin = '0';
      attachCopyHandler(btn, () => extractCodeText(pre), liveRegion, signal);
    }
  }
}
