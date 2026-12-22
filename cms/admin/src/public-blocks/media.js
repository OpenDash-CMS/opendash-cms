// Registered before the blocks entrypoint. A re-init aborts all previous listeners.
import { MEDIA_RE, qsa } from './dom.js';
window.__odMedia = (signal) => {
  document.addEventListener('click', activatePlayer, { signal });
  if (document.querySelector('[data-od-editable="1"]')) return;
  function poster(v) {
    const path = v.dataset.odPoster;
    if (path && v.paused && !v.currentTime && !v.error && !v.poster && /^\/(?![\/\\])/.test(path)
        && new URL(path, location.href).origin === location.origin) {
      // Once near, native lazy loading can suppress a dynamically assigned poster.
      v.removeAttribute('loading');
      v.poster = path;
    }
    delete v.dataset.odPoster;
  }
  for (const v of qsa(document, 'video[data-od-poster]')) {
    const cancel = () => { delete v.dataset.odPoster; };
    v.addEventListener('play', cancel, { signal, once: true });
    v.addEventListener('error', cancel, { signal, once: true });
    if (!window.IntersectionObserver) poster(v);
  }
  if (!window.IntersectionObserver) return;
  const mobile = matchMedia('(max-width: 767px)');
  const reduced = matchMedia('(prefers-reduced-motion: reduce)');
  const clips = new Map();
  const visible = new IntersectionObserver((entries) => {
    for (const { target, isIntersecting } of entries) {
      const c = clips.get(target);
      if (c) {
        c.visible = isIntersecting;
        sync(target, c);
      }
    }
  });
  const near = new IntersectionObserver(
    (entries) => {
      for (const { target, isIntersecting } of entries) {
        if (!isIntersecting || signal.aborted) continue;
        near.unobserve(target);
        if (target.dataset.odPoster) poster(target);
        const c = clips.get(target);
        if (c) {
          c.near = true;
          sync(target, c);
        } else if (target.paused && !target.currentTime) target.preload = 'metadata';
      }
    },
    { rootMargin: '300px' },
  );
  function sync(v, c) {
    if (signal.aborted) return;
    const blocked = (mobile.matches && c.mobile) || (reduced.matches && c.motion);
    if (blocked && v.hasAttribute('src')) {
      v.pause();
      v.removeAttribute('src');
      v.load();
    }
    if (!blocked && c.near && !document.hidden && !v.hasAttribute('src')) {
      v.src = c.src;
      if (!c.none) v.preload = 'metadata';
    }
    const play = !blocked && !document.hidden && !reduced.matches && c.near && (c.visible || !c.pause);
    if (play === c.playing) return;
    c.playing = play;
    if (!play) v.pause();
    else {
      v.muted = true;
      v.play()
        ?.then(() => {
          if (!c.playing && !signal.aborted) v.pause();
        })
        .catch(() => {});
    }
  }
  for (const video of qsa(document, 'video[data-od-bg-policy]')) {
    const d = video.dataset;
    if (!MEDIA_RE.test(d.odSrc || '') || !video.muted || video.controls) continue;
    const clip = {
      src: d.odSrc,
      mobile: d.odMobile === 'true',
      motion: d.odMotion === 'true',
      pause: d.odPause === 'true',
      none: d.odNone === 'true',
      near: d.odLazy !== 'true',
      visible: false,
      playing: false,
    };
    clips.set(video, clip);
    visible.observe(video);
    if (!clip.near) near.observe(video);
    sync(video, clip);
  }
  for (const v of qsa(document, 'video[data-od-near]')) near.observe(v);
  const refresh = () => clips.forEach((c, v) => sync(v, c));
  for (const q of [mobile, reduced]) q.addEventListener('change', refresh, { signal });
  document.addEventListener('visibilitychange', refresh, { signal });
  window.addEventListener('pageshow', refresh, { signal });
  signal.addEventListener(
    'abort',
    () => {
      near.disconnect();
      visible.disconnect();
      clips.forEach((_, v) => v.pause());
      clips.clear();
    },
    { once: true },
  );
};

function activatePlayer(event) {
  const button = event.target.closest?.('.od-embed button[data-od-player]');
  if (!button || !button.isConnected) return;
  let url;
  try {
    url = new URL(button.dataset.odPlayer);
  } catch {
    return;
  }
  if (url.protocol !== 'https:' || url.port || url.username || url.password || url.search || url.hash) return;
  if (
    !(url.hostname === 'www.youtube-nocookie.com' && /^\/embed\/[\w-]{6,32}$/.test(url.pathname)) &&
    !(url.hostname === 'player.vimeo.com' && /^\/video\/\d+$/.test(url.pathname))
  )
    return;
  const frame = document.createElement('iframe');
  frame.title = button.dataset.odEmbedTitle;
  frame.setAttribute('sandbox', 'allow-scripts allow-same-origin allow-presentation allow-popups');
  frame.allow = 'autoplay; encrypted-media; picture-in-picture; fullscreen';
  frame.referrerPolicy = 'strict-origin-when-cross-origin';
  frame.allowFullscreen = true;
  frame.className = 'h-full w-full border-0';
  frame.src = url.href;
  button.replaceWith(frame);
  frame.focus();
}
