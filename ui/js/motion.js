// What moves in the area to look at things: the page takes the colour of a cover, a cover becomes its page, the covers find their new place.
import { $, $$, coverUrl } from './lib.js';

export const still = () => matchMedia('(prefers-reduced-motion: reduce)').matches;
const EASE = 'cubic-bezier(.16,1,.3,1)', known = new Map();

/** A colour taken from the cover, as light or as dark as the theme wants it (--lume), on which words are always readable; null when it has no colour to give. */
export function colourOf(b) {
  const key = `${b.id}/${b.copertina}`;
  if (!b.copertina) return Promise.resolve(null);
  if (!known.has(key)) known.set(key, new Promise(done => {
    const img = new Image();
    img.crossOrigin = 'anonymous';
    img.onerror = () => done(null);
    img.onload = () => {
      try {
        const N = 24, k = Object.assign(document.createElement('canvas'), { width: N, height: N }), x = k.getContext('2d', { willReadFrequently: true });
        x.drawImage(img, 0, 0, N, N);
        const d = x.getImageData(0, 0, N, N).data;
        let sin = 0, cos = 0, sum = 0;
        for (let i = 0; i < d.length; i += 4) {
          const [r, g, l] = [d[i], d[i + 1], d[i + 2]], hi = Math.max(r, g, l), c = hi - Math.min(r, g, l);
          if (!c) continue;
          const hue = (hi === r ? (g - l) / c : hi === g ? 2 + (l - r) / c : 4 + (r - g) / c) * Math.PI / 3, w = (c / 255) ** 1.5;
          sin += Math.sin(hue) * w; cos += Math.cos(hue) * w; sum += w;
        }
        const s = Math.min(58, Math.round(sum / (N * N) * 420));
        done(s < 5 ? null : `hsl(${Math.round(Math.atan2(sin, cos) * 180 / Math.PI + 360) % 360} ${s}% var(--lume))`);
      } catch { done(null); }
    };
    img.src = coverUrl(b, true) + '&colori=1'; // not the copy kept without leave to be read
  }));
  return known.get(key);
}
let asked = 0;
/** The top of the window takes the colour of this item, or goes back to white. */
export async function paint(b) {
  const mine = ++asked, c = b ? await colourOf(b) ?? 'hsl(300 8% calc(var(--lume) + 4%))' : null;
  if (mine !== asked) return;
  c ? document.body.style.setProperty('--tinta', c) : document.body.style.removeProperty('--tinta');
}

/** Where each cover is now; the answer puts the new ones in motion from there. */
export function covers(root) {
  if (still()) return () => {};
  const near = r => r.bottom > -200 && r.top < innerHeight + 200, was = new Map();
  $$('.corpo .volume', root).forEach(v => { const r = v.getBoundingClientRect(); if (near(r)) was.set($('a', v).hash, r); });
  return now => {
    let i = 0;
    for (const v of $$('.corpo .volume', now)) {
      const r = v.getBoundingClientRect();
      if (!near(r)) continue;
      const o = was.get($('a', v).hash);
      if (!o) v.animate([{ opacity: 0, transform: 'translateY(18px) scale(.94)' }, { opacity: 1, transform: 'none' }], { duration: 420, delay: Math.min(i++ * 18, 260), easing: EASE, fill: 'backwards' });
      else if (Math.abs(o.left - r.left) + Math.abs(o.top - r.top) > 2) v.animate([{ transform: `translate(${o.left - r.left}px,${o.top - r.top}px)` }, { transform: 'none' }], { duration: 480, easing: EASE });
    }
  };
}

/** Changes the page; the cover of `id`, on both sides, is one and the same object that travels. */
export async function turn(id, swap) {
  if (still() || !document.startViewTransition) return swap();
  const find = () => {
    if (!id) return null;
    const all = [$(`.tomo[data-id="${id}"]`), ...$$(`a[href="#/scheda/${id}"] .cop`)].filter(Boolean);
    return all.find(c => { const r = c.getBoundingClientRect(); return r.width && r.bottom > 0 && r.top < innerHeight; });
  };
  const mark = c => { if (c) c.style.viewTransitionName = 'copertina'; return c; };
  const old = mark(find());
  let fresh;
  const vt = document.startViewTransition(() => { swap(); fresh = mark(find()); });
  vt.ready.catch(() => {});
  vt.finished.catch(() => {}).then(() => [old, fresh].forEach(c => c && (c.style.viewTransitionName = '')));
  await vt.updateCallbackDone;
}

/** The covers stand facing the room: one in front, the others at its sides. */
let opened = false;
export function parade(root, items, start, told) {
  const stage = $('.giostra', root), all = $$('.giostra a', root);
  let on = start;
  const show = n => {
    on = Math.max(0, Math.min(all.length - 1, n));
    all.forEach((c, i) => {
      const d = i - on, far = Math.abs(d);
      c.style.setProperty('--d', d); c.style.setProperty('--lato', Math.sign(d)); c.style.setProperty('--via', far);
      c.style.zIndex = 30 - far;
      c.tabIndex = d ? -1 : 0;
      c.classList.toggle('lontana', far > 3);
      d ? c.setAttribute('aria-hidden', 'true') : c.removeAttribute('aria-hidden');
    });
    paint(items[on]);
    told(items[on], on);
  };
  all.forEach((c, i) => c.addEventListener('click', e => { if (i !== on) { e.preventDefault(); show(i); } }));
  // two fingers sideways on the trackpad: one cover at a time
  let run = 0, rest;
  stage.addEventListener('wheel', e => {
    if (Math.abs(e.deltaX) <= Math.abs(e.deltaY)) return;
    e.preventDefault();
    run += e.deltaX; clearTimeout(rest); rest = setTimeout(() => { run = 0; }, 160);
    if (Math.abs(run) > 60) { show(on + Math.sign(run)); run = 0; }
  }, { passive: false });
  if (!opened && !still()) { stage.classList.add('chiusa'); setTimeout(() => stage.classList.remove('chiusa'), 60); }
  opened = true;
  show(start);
  return by => show(on + by);
}

/** The book turns towards whoever looks at it, and follows the pointer. */
export function handle(root) {
  const area = $('.fronte', root), t = $('.tomo', root);
  setTimeout(() => t.classList.add('desto'), still() ? 0 : 360);
  if (still()) return;
  area.addEventListener('pointermove', e => {
    const r = area.getBoundingClientRect(), x = (e.clientX - r.left) / r.width - .5, y = (e.clientY - r.top) / r.height - .5;
    t.style.setProperty('--ry', `${(-16 + x * 26).toFixed(1)}deg`); t.style.setProperty('--rx', `${(-y * 14).toFixed(1)}deg`);
  });
  area.addEventListener('pointerleave', () => { t.style.removeProperty('--ry'); t.style.removeProperty('--rx'); });
}
