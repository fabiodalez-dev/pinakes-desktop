// How the pages look. Not a module: it runs before the first drawing, or a dark window would open white. The window keeps
// what was chosen last; the library has the last word, as soon as it answers.
(() => {
  const KEEP = 'pinakes-aspetto', KEYS = ['tema', 'testo', 'copertine', 'densita', 'accento', 'sotto_copertina', 'colori'], root = document.documentElement, dark = matchMedia('(prefers-color-scheme: dark)');
  const TEXT = { piccolo: 0.92, grande: 1.15, enorme: 1.3 }, COVERS = { piccole: 0.75, grandi: 1.4 };
  let now = {};
  try { now = JSON.parse(localStorage.getItem(KEEP)) || {}; } catch { /* a window that keeps nothing starts as new */ }

  const light = rgb => rgb.map(v => v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4).reduce((a, v, i) => a + v * [0.2126, 0.7152, 0.0722][i], 0);
  /** The colours an extension gives to the page, light or dark. */
  const paint = black => now.colori?.[black ? 'scuro' : 'chiaro'] ?? {};
  const parts = hex => [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16) / 255);
  /** The colour chosen, made darker or lighter until it is read: 4.5 to 1 on the least favourable ground of the theme. */
  function readable(hex, black) {
    const c = parts(hex), l0 = ['--page', '--nav', '--soft', '--card'].map(k => paint(black)[k]).filter(Boolean).map(v => light(parts(v))), to = black ? 1 : 0;
    const ground = black ? Math.max(0.042, ...l0) : Math.min(0.855, ...l0);
    for (let k = 0; k <= 1; k += 0.02) {
      const m = c.map(v => v + (to - v) * k), l = light(m), ratio = black ? (l + 0.05) / (ground + 0.05) : (ground + 0.05) / (l + 0.05);
      if (ratio >= 4.55) return `rgb(${m.map(v => Math.round(v * 255)).join(' ')})`;
    }
    return black ? '#fff' : '#000';
  }
  function draw() {
    const black = now.tema === 'scuro' || (now.tema !== 'chiaro' && dark.matches), set = (k, v) => v ? root.style.setProperty(k, v) : root.style.removeProperty(k);
    root.dataset.tema = black ? 'scuro' : 'chiaro';
    root.dataset.densita = now.densita || '';
    for (const k of ['page', 'nav', 'soft', 'card', 'line', 'field', 'ink', 'ink2', 'text', 'muted', 'magenta']) set('--' + k, paint(black)['--' + k]);
    set('--t', TEXT[now.testo]); set('--c', COVERS[now.copertine]);
    set('--colonne-catalogo', { piccole: 8, grandi: 4 }[now.copertine]);
    set('--magenta', /^#[0-9a-f]{6}$/i.test(now.accento || '') ? readable(now.accento, black) : paint(black)['--magenta']);
  }
  dark.addEventListener('change', draw);
  draw();
  /** Takes the settings of the library, and keeps them for the next opening. */
  window.aspetto = s => {
    // the box of the looks does not know of the extensions: what it does not say stays
    now = Object.fromEntries(KEYS.map(k => [k, s[k] || (k === 'colori' && !(k in s) && now[k]) || '']));
    try { localStorage.setItem(KEEP, JSON.stringify(now)); } catch { /* as above */ }
    draw();
  };
  /** Whether a piece of data goes under a cover; at first, what there has always been. */
  window.aspetto.sotto = k => (now.sotto_copertina || 'autore,stato,voto').split(',').includes(k);
})();
