// A digital book, open: chapters in a frame where nothing can run, pages of a PDF or of a comic as pictures. The frame has
// no scripts, so in some windows nothing that happens in it is heard from here: it is looked at five times a second instead.
import { $, $$, api, ask, call, count, fail, field, get, h, icon, inBook, inside, native, openLink, put, sure, t, toast } from './lib.js';
import { back } from './app.js';

const KEEP = 'pinakes-lettore', COLOURS = { giallo: '#ffe58a', verde: '#bdebc0', azzurro: '#bfe0ff', rosa: '#ffc7dc' };
const WORDS = { giallo: 'Giallo', verde: 'Verde', azzurro: 'Azzurro', rosa: 'Rosa' };
const THEMES = { chiaro: ['#ffffff', '#1b1720'], seppia: ['#f6ecd9', '#3b2f22'], scuro: ['#17141a', '#ddd6dc'] };
const stored = (k, v) => { try { if (v === undefined) return JSON.parse(localStorage.getItem(k)) ?? {}; localStorage.setItem(k, JSON.stringify(v)); } catch { /* a window that keeps nothing starts as new */ } return {}; };
const BLANK = /[\s\u0085]/;
const wait = ms => new Promise(ok => setTimeout(ok, ms));

/** A chapter in a frame of its own, where nothing can run: a new one each time, since an old one that changes page would become a step of the way back. */
export async function frameOf(box, id, d, style, title, lang = '') {
  const f = document.createElement('iframe');
  f.setAttribute('sandbox', 'allow-same-origin'); f.title = title; f.tabIndex = -1;
  f.srcdoc = `<!doctype html><html lang="${lang}"><head><meta charset="utf-8"><style id="c"></style><style id="s">${style || 'body{margin:24px;font:16px/1.6 Georgia,serif}img{max-width:100%;height:auto}.vai>input{position:absolute;opacity:0}'}</style></head><body>${d.html.replaceAll('src="libro-dentro:', `src="${inBook(`digital/${id}/asset?p=`)}`)}</body></html>`;
  const ready = new Promise(ok => { f.onload = ok; });
  box.replaceChildren(f);
  await ready;
  // as words, never as a piece of the page
  if (f.contentDocument) $('#c', f.contentDocument).textContent = d.css;
  return f;
}

// ---- the chapters of an EPUB -------------------------------------------------------
/** Places are counted in letters, spaces apart, from the beginning of a chapter: as the library counts them. */
function chapters(box, id, B, look, tell) {
  let frame, doc, part = -1, links = [], index = [], total = 0, turn = 0;
  const sum = B.parti.reduce((a, n) => a + n, 0), before = n => B.parti.slice(0, n).reduce((a, x) => a + x, 0);
  const root = () => doc.scrollingElement ?? doc.documentElement, high = () => frame.clientHeight;
  const style = () => {
    const [page, ink] = THEMES[look.tema];
    return `html{background:${page};color:${ink};color-scheme:${look.tema === 'scuro' ? 'dark' : 'light'}}body{margin:0 auto;padding:32px 24px 96px;max-width:${{ stretta: 30, media: 38, larga: 54 }[look.riga]}em;font:${Math.round(18 * look.corpo / 100)}px/1.65 ${look.lettera === 'bastoni' ? 'system-ui,sans-serif' : 'Georgia,serif'};overflow-wrap:break-word;hyphens:auto}
img{max-width:100%;height:auto}h1,h2,h3{line-height:1.25;text-wrap:balance}table{max-width:100%}pre{white-space:pre-wrap}.vai{text-decoration:underline;cursor:pointer}.vai>input{position:absolute;opacity:0}.vai:focus-within{outline:2px solid ${ink}}
mark{color:#1b1720}${Object.entries(COLOURS).map(([k, c]) => `mark.${k}{background:${c}}`).join('')}mark.qui{background:#ffb454}`;
  };
  const measure = () => {
    index = []; total = 0;
    const w = doc.createTreeWalker(doc.body, 4);
    while (w.nextNode()) { let n = 0; for (const c of w.currentNode.data) if (!BLANK.test(c)) n++; if (n) { index.push({ node: w.currentNode, from: total, n }); total += n; } }
  };
  /** The node that holds the letter `p`, and where in it. */
  const find = p => {
    const x = index.find(x => p < x.from + x.n) ?? index.at(-1);
    if (!x) return null;
    let n = Math.min(p, x.from + x.n - 1) - x.from, at = 0;
    for (const c of x.node.data) { if (!BLANK.test(c) && n-- === 0) break; at += c.length; }
    return [x.node, at];
  };
  const letters = (node, at) => { const x = index.find(x => x.node === node); if (!x) return null; let n = 0; for (const c of node.data.slice(0, at)) if (!BLANK.test(c)) n++; return x.from + n; };
  /** Colours the letters from `a` to `z`. */
  const wrap = (a, z, mark) => {
    for (const x of index.filter(x => x.from < z && x.from + x.n > a)) {
      let n = x.from, from = -1, to = 0, at = 0;
      for (const c of x.node.data) { if (!BLANK.test(c)) { if (n >= a && n < z) { if (from < 0) from = at; to = at + c.length; } n++; } at += c.length; }
      const r = doc.createRange(), m = doc.createElement('mark');
      r.setStart(x.node, from); r.setEnd(x.node, to); m.className = mark; r.surroundContents(m);
    }
    measure();
  };
  let marks = [], here = null;
  const paint = () => {
    if (!doc) return;
    for (const m of [...doc.querySelectorAll('mark')]) m.replaceWith(...m.childNodes);
    doc.body.normalize(); measure();
    for (const m of marks) if (m.tipo === 'evidenza' && m.punto.parte === part) wrap(m.punto.da, m.punto.a, m.colore);
    if (here?.parte === part) wrap(here.da, here.a, 'qui');
  };
  /** The first letter in sight. */
  const top = () => {
    let a = 0, z = index.length - 1;
    const under = i => { const r = doc.createRange(); r.selectNodeContents(index[i].node); return r.getBoundingClientRect().bottom > 4; };
    while (a < z) { const m = (a + z) >> 1; under(m) ? z = m : a = m + 1; }
    const x = index[a];
    if (!x) return 0;
    // inside a long paragraph, letter by letter
    let lo = 0, hi = x.n - 1;
    while (lo < hi) { const m = (lo + hi) >> 1, [node, at] = find(x.from + m), r = doc.createRange(); r.setStart(node, at); r.setEnd(node, Math.min(at + 1, node.length)); r.getBoundingClientRect().bottom > 4 ? hi = m : lo = m + 1; }
    return x.from + lo;
  };
  const scroll = y => { root().scrollTop = y; };
  const place = p => {
    if (p.ancora) { const e = doc.getElementById(p.ancora); if (e) return scroll(root().scrollTop + e.getBoundingClientRect().top - 16); }
    if (p.quanto != null) return scroll(p.quanto * root().scrollHeight - (p.quanto >= 1 ? 0 : high()));
    const f = p.da ? find(p.da) : null;
    if (!f) return scroll(0);
    const r = doc.createRange(); r.setStart(...f); r.setEnd(f[0], Math.min(f[1] + 1, f[0].length));
    scroll(root().scrollTop + r.getBoundingClientRect().top - (here ? high() / 3 : 16));
  };
  const load = async n => {
    const me = ++turn, d = await get(`/digital/${id}/part/${n}`);
    if (me !== turn) return false;
    const f = await frameOf(box, id, d, style(), t('Testo del libro'), B.codice);
    if (me !== turn) return false;
    frame = f; doc = f.contentDocument; part = n; links = d.vai; paint();
    return true;
  };
  const show = async (p, lit) => {
    const n = Math.max(0, Math.min(B.parti.length - 1, p.parte ?? 0));
    here = lit ? { parte: n, da: p.da, a: p.a } : null;
    if (n !== part) { if (!await load(n)) return; } else paint();
    place(p);
    // the pictures arrive later and move the words
    const at = root().scrollTop, now = doc;
    for (let i = 0; i < 15 && doc === now && [...doc.images].some(x => !x.complete); i++) await wait(100);
    if (doc === now && root().scrollTop === at) place(p);
    tell();
  };
  const ends = () => root().scrollTop + high() >= root().scrollHeight - 2;
  return {
    show, paint: m => { marks = m; paint(); },
    look: () => { const p = { parte: part, da: top() }; $('#s', doc).textContent = style(); place(p); },
    next: () => ends() ? part + 1 < B.parti.length && show({ parte: part + 1 }) : (scroll(root().scrollTop + high() * 0.9), tell()),
    prev: () => root().scrollTop <= 2 ? part > 0 && show({ parte: part - 1, quanto: 1 }) : (scroll(root().scrollTop - high() * 0.9), tell()),
    line: n => { scroll(root().scrollTop + n * 60); tell(); },
    edge: end => show(end ? { parte: B.parti.length - 1, quanto: 1 } : { parte: 0 }),
    seek: f => { let n = 0; while (n < B.parti.length - 1 && before(n + 1) <= f * sum) n++; return show({ parte: n, quanto: (f * sum - before(n)) / B.parti[n] || null }); },
    here: () => ({ parte: part, da: top() }),
    done: () => (before(part) + B.parti[part] * Math.min(1, (root().scrollTop + high()) / root().scrollHeight)) / sum,
    where: () => B.indice.filter(x => x.parte <= part).at(-1)?.titolo ?? t('Sezione {n}', { n: count(part + 1) }),
    moved: (() => { let y = -1; return () => { const now = part + ':' + (doc ? root().scrollTop : 0), was = y; y = now; return was !== now; }; })(),
    /** What has been chosen with the mouse or the finger. */
    chosen() {
      const s = doc?.getSelection();
      if (!s || s.isCollapsed || !s.rangeCount) return null;
      const r = s.getRangeAt(0), a = r.startContainer.nodeType === 3 ? letters(r.startContainer, r.startOffset) : index.find(x => r.intersectsNode(x.node))?.from;
      const last = index.filter(x => r.intersectsNode(x.node)).at(-1), z = r.endContainer.nodeType === 3 ? letters(r.endContainer, r.endOffset) ?? (last && last.from + last.n) : last && last.from + last.n;
      const text = String(s).trim();
      return text && a != null && z > a ? { punto: { parte: part, da: a, a: z }, testo: text } : null;
    },
    unchoose: () => doc?.getSelection()?.removeAllRanges(),
    /** A link ticked in the frame. */
    link() { const x = doc?.querySelector('.vai>input:checked'); if (!x) return null; x.checked = false; return links[+x.value]; },
    /** The keys are heard outside: the frame does not keep them, unless one is on a link of it. */
    release: () => { if (document.activeElement === frame && (!doc.activeElement || doc.activeElement === doc.body)) { frame.blur(); return true; } return false; },
    async words(from) { return { parte: part, testo: [...index.map(x => x.node.data)].join(' '), da: from ?? top(), piu: part + 1 < B.parti.length }; },
    excerpt: () => { const f = find(top()); return f ? f[0].data.slice(f[1]).replace(/\s+/g, ' ').trim().slice(0, 90) : ''; },
  };
}

// ---- the pages of a PDF, the plates of a comic ---------------------------------------
function pages(box, id, B, look, tell) {
  const pdf = B.formato === 'pdf', N = Math.max(1, B.pagine);
  let part = -1, want = 0, W = { testo: '', punti: [] }, letters = [], marks = [], here = null, turn = 0;
  const url = n => inBook(`digital/${id}/page/${n}?w=${Math.min(2400, Math.ceil(box.clientWidth * (devicePixelRatio || 1) * (look.zoom === 'grande' ? 1.6 : 1) / 400) * 400)}`);
  put(box, h`<div class="foglio"><img alt=""><div class="lettere"></div><div class="tinte" aria-hidden="true"></div></div>`);
  const sheet = $('.foglio', box), img = $('img', box), text = $('.lettere', box), over = $('.tinte', box);
  const span = (a, z, kind) => {
    // one box for each line
    const v = []; let b = null;
    for (let i = a; i < z; i++) { const p = W.punti[i]; if (!p || !p[2]) continue; if (b && Math.abs(b[1] - p[1]) < 0.004 && p[0] - b[2] < 0.1) b[2] = Math.max(b[2], p[2]); else v.push(b = [...p]); }
    return v.map(p => h`<i class="${kind}" style="left:${p[0] * 100}%;top:${p[1] * 100}%;width:${(p[2] - p[0]) * 100}%;height:${(p[3] - p[1]) * 100}%"></i>`);
  };
  const paint = () => put(over, h`${marks.filter(m => m.tipo === 'evidenza' && m.punto.parte === part).map(m => span(m.punto.da, m.punto.a, m.colore))}${here ? span(here.da, here.a, 'qui') : ''}`);
  const lay = () => {
    // the words stand over their picture, not seen, to be chosen and read
    letters = [...W.testo]; const v = []; let i = 0;
    while (i < letters.length) {
      if (BLANK.test(letters[i])) { v.push(h`<span data-i="${i}">${letters[i] === '\n' ? '\n' : ' '}</span>`); i++; continue; }
      let z = i; while (z < letters.length && !BLANK.test(letters[z])) z++;
      const a = W.punti[i], b = W.punti[z - 1];
      v.push(h`<span class="w" data-i="${i}" style="left:${a[0] * 100}%;top:${a[1] * 100}%;width:${(b[2] - a[0]) * 100}%;height:${(a[3] - a[1]) * 100}%;font-size:${(a[3] - a[1]) * 85}cqh">${letters.slice(i, z).join('')}</span>`);
      i = z;
    }
    put(text, h`${v}`);
  };
  const show = async (p, lit) => {
    const n = Math.max(0, Math.min(N - 1, p.parte ?? 0)), me = ++turn;
    here = lit ? { da: p.da, a: p.a } : null;
    want = n;
    if (n !== part) {
      const next = new Image(); next.src = url(n);
      const [, w] = await Promise.all([next.decode().catch(() => {}), pdf ? get(`/digital/${id}/words/${n}`).catch(() => W) : W]);
      if (me !== turn) return;
      part = n; W = pdf ? w : W; img.src = next.src;
      img.alt = t('Pagina {n} di {m}', { n: count(n + 1), m: count(N) });
      sheet.style.aspectRatio = next.naturalWidth ? `${next.naturalWidth}/${next.naturalHeight}` : '3/4'; sheet.style.setProperty('--r', next.naturalWidth / next.naturalHeight || 0.75);
      lay(); box.scrollTop = p.quanto === 1 ? box.scrollHeight : 0;
      if (n + 1 < N) new Image().src = url(n + 1);
    }
    paint(); $('.qui', over)?.scrollIntoView({ block: 'center' }); tell();
  };
  const at = (node, off) => { const s = (node.nodeType === 3 ? node.parentElement : node).closest?.('[data-i]'); return s ? +s.dataset.i + (node.nodeType === 3 ? [...node.data.slice(0, off)].length : 0) : null; };
  const room = () => box.scrollHeight - box.clientHeight;
  return {
    show, paint: m => { marks = m; paint(); }, look: () => { const p = part; box.dataset.zoom = look.zoom; if (look.zoom === 'grande') { part = -1; show({ parte: p }); } },
    next: () => box.scrollTop < room() - 2 ? void box.scrollBy(0, box.clientHeight * 0.9) : want + 1 < N && show({ parte: want + 1 }),
    prev: () => box.scrollTop > 2 ? void box.scrollBy(0, -box.clientHeight * 0.9) : want > 0 && show({ parte: want - 1, quanto: 1 }),
    line: n => box.scrollBy(0, n * 60), edge: end => show({ parte: end ? N - 1 : 0 }),
    seek: f => show({ parte: Math.min(N - 1, Math.floor(f * N)) }),
    here: () => ({ parte: part }), done: () => (part + 1) / N,
    where: () => t('Pagina {n} di {m}', { n: count(part + 1), m: count(N) }),
    moved: (() => { let y = -1; return () => { const was = y; y = part; return was !== y; }; })(),
    chosen() {
      const s = getSelection();
      if (!s || s.isCollapsed || !s.rangeCount || !text.contains(s.anchorNode) || !text.contains(s.focusNode)) return null;
      const r = s.getRangeAt(0), a = at(r.startContainer, r.startOffset), z = at(r.endContainer, r.endOffset);
      const w = a != null && z > a ? letters.slice(a, z).join('').replace(/\s+/g, ' ').trim() : '';
      return w ? { punto: { parte: part, da: a, a: z }, testo: w } : null;
    },
    unchoose: () => getSelection()?.removeAllRanges(), link: () => null, release: () => false,
    async words() { return { parte: part, testo: W.testo, da: null, piu: part + 1 < N }; },
    excerpt: () => W.testo.replace(/\s+/g, ' ').trim().slice(0, 90),
  };
}

// ---- read aloud ------------------------------------------------------------------------
/** The voices are those of the system: nothing leaves this computer, as long as the system has some of its own. */
function voice(view, B, say) {
  const S = window.speechSynthesis;
  let run = 0, on = false;
  const voices = () => (S?.getVoices() ?? []).filter(v => v.localService !== false);
  /** Sentences, each with its letters counted as the pages count them. */
  const cut = (w, count) => { const v = []; let n = 0; for (const m of w.matchAll(/[^.!?…\n]+[.!?…»”"'’)]*\s*|\s+|[.!?…]+/g)) { let k = 0; for (const c of m[0]) if (count || !BLANK.test(c)) k++; if (/[\p{L}\p{N}]/u.test(m[0])) v.push({ s: m[0].trim(), da: n, a: n + k }); n += k; } return v; };
  const stop = () => { run++; on = false; S?.cancel(); say(); };
  async function start(rate, name) {
    if (!S || !voices().length) await wait(400); // some systems list them only when asked twice
    if (!voices().length) return void toast(t('Nessuna voce installata nel sistema: aggiungila dalle impostazioni del computer.'), true);
    const me = ++run; on = true; say(); S.cancel();
    let w = await view.words();
    for (;;) {
      for (const x of cut(w.testo, B.formato === 'pdf')) {
        if (w.da != null && x.a <= w.da) continue;
        if (me !== run) return;
        await view.show({ parte: w.parte, da: x.da, a: x.a }, true);
        if (me !== run) return;
        const ok = await new Promise(done => {
          const u = new SpeechSynthesisUtterance(x.s), all = voices();
          u.voice = all.find(v => v.name === name) ?? all.find(v => B.codice && v.lang.toLowerCase().startsWith(B.codice.toLowerCase().slice(0, 2))) ?? null;
          u.lang = u.voice?.lang ?? B.codice ?? ''; u.rate = rate();
          u.onend = () => done(true); u.onerror = () => done(false);
          S.speak(u);
        });
        if (me !== run) return;
        if (!ok) { stop(); return void toast(t('Lettura ad alta voce interrotta dal sistema.'), true); }
      }
      if (!w.piu) return stop();
      await view.show({ parte: w.parte + 1 });
      if (me !== run) return;
      w = { ...await view.words(), da: null };
    }
  }
  return { start, stop, on: () => on, voices };
}

// ---- the page ----------------------------------------------------------------------------
export async function reader(el, m, q) {
  const id = +m[1], paper = id < 0, only = inside.looks, bare = only || paper, mine = `${KEEP}-${id}`;
  let B, S;
  try { [B, S] = await Promise.all([get(`/digital/${id}/book`), only ? { ...stored(mine), segni: [] } : get(`/digital/${id}/marks`)]); } catch (e) {
    put(el, h`<div class="vuoto"><h1>${t('Lettura')}</h1><p>${e.message}</p><button type="button" class="b" data-via>${t('Indietro')}</button></div>`);
    $('[data-via]', el).onclick = back;
    return;
  }
  const epub = B.formato === 'epub', comic = B.formato === 'cbz';
  const look = { tema: document.documentElement.dataset.tema === 'scuro' ? 'scuro' : 'chiaro', corpo: 100, lettera: 'grazie', riga: 'media', zoom: 'pagina', passo: 1, voce: '', ...stored(KEEP) };
  if (!THEMES[look.tema]) look.tema = 'chiaro';
  const tool = (k, i, name, on = true) => on ? h`<button type="button" class="b q ico" data-l="${k}" aria-label="${name}" title="${name}">${icon(i)}</button>` : '';
  el.className = 'leggio'; el.dataset.tema = look.tema; el.dataset.sopra = paper ? '/notizie' : `${only ? '/scheda' : '/libro'}/${B.libro_id}`;
  put(el, h`<header><button type="button" class="b q" data-l="via" aria-label="${t('Indietro')}">${icon('su')}<span>${t('Indietro')}</span></button><h1>${B.titolo}</h1>
      <div class="azioni" role="toolbar" aria-label="${t('Strumenti di lettura')}">${tool('indice', 'lista', t('Indice'), B.indice.length || epub)}${tool('cerca', 'cerca', t('Cerca nel libro'), !comic)}${tool('segno', 'segnalibro', t('Aggiungi un segnalibro'), !bare)}${tool('segni', 'matita', t('Segnalibri ed evidenziazioni'), !bare)}${tool('voce', 'voce', t('Leggi ad alta voce'), !comic)}${tool('aspetto', 'lettera', t('Aspetto'))}${tool('intero', 'intero', t('Schermo intero'), native || !!document.documentElement.requestFullscreen)}</div></header>
    <div class="pagina-libro" data-zoom="${look.zoom}"></div><aside hidden></aside><div class="scelta" role="toolbar" aria-label="${t('Testo selezionato')}" hidden></div>
    <footer><button type="button" class="b q ico" data-l="prima" aria-label="${t('Pagina precedente')}">${icon('su')}</button><div><input type="range" min="0" max="1000" value="0" aria-label="${t('Posizione nel libro')}"><p><span data-dove></span><span data-quanto></span></p></div><button type="button" class="b q ico" data-l="dopo" aria-label="${t('Pagina successiva')}">${icon('giu')}</button></footer>`);
  const box = $('.pagina-libro', el), side = $('aside', el), pick = $('.scelta', el), bar = $('input[type=range]', el), button = k => $(`[data-l=${k}]`, el);
  let marks = S.segni, open = '', secs = 0, busy = Date.now(), sent = '', due = 0, found = '', aim = null, started = false, sending = Promise.resolve();
  const alive = () => { busy = Date.now(); };

  // a page taken out of the window measures nothing any more: what counts is the last place seen in it
  let spot = null;
  const tell = () => {
    const f = Math.min(1, view.done());
    if (el.isConnected) spot = { punto: view.here(), fatto: f };
    if (document.activeElement !== bar) bar.value = Math.round(f * 1000);
    bar.setAttribute('aria-valuetext', `${view.where()}, ${Math.round(f * 100)}%`);
    $('[data-dove]', el).textContent = view.where(); $('[data-quanto]', el).textContent = `${Math.round(f * 100)}%`;
  };
  const view = (epub ? chapters : pages)(box, id, B, look, tell), speech = voice(view, B, () => { button('voce')?.setAttribute('aria-pressed', String(speech.on())); if (open === 'voce') panel('voce'); });
  /** Where one is goes to the library: a little after every move, and while one reads. */
  const send = last => {
    due = 0;
    if (!started) return sending;
    if (el.isConnected) spot = { punto: view.here(), fatto: view.done() };
    if (!spot) return sending;
    const p = { ...spot, secondi: Math.min(120, Math.round(secs)) }, now = JSON.stringify([p.punto, p.fatto]);
    if (now === sent && !p.secondi) return sending;
    sent = now; secs = 0;
    if (only) { stored(mine, p); return sending; }
    // a page that closes waits for nobody
    if (last) { api('PUT', `/digital/${id}/place`, p, true).catch(() => {}); return sending; }
    sending = sending.then(() => api('PUT', `/digital/${id}/place`, p)).catch(fail);
    return sending;
  };
  const leave = async () => { speech.stop(); if (document.fullscreenElement) await document.exitFullscreen().catch(() => {}); if (native && whole) await call('full_screen', { on: false }).catch(() => {}); await send(); };
  let whole = false;
  const full = async () => { if (native) { whole = !whole; await call('full_screen', { on: whole }); } else if (document.fullscreenElement) await document.exitFullscreen(); else await document.documentElement.requestFullscreen(); };
  const to = (p, lit) => { alive(); if (speech.on()) speech.stop(); return view.show(p, lit).catch(fail); };
  const remark = s => { marks = s; view.paint(marks); if (open === 'segni') panel('segni'); };
  const mark = async body => { try { remark((await api('POST', `/digital/${id}/marks`, body)).segni); return true; } catch (e) { fail(e); return false; } };

  function panel(k) {
    const was = open; open = k;
    $$('header [aria-expanded]', el).forEach(b => b.setAttribute('aria-expanded', String(b.dataset.l === k)));
    side.hidden = !k;
    if (!k) return void button(was)?.focus();
    // the same panel drawn again takes away the control that was used: what it was is remembered, to give the focus to the one in its place
    const held = was === k && side.contains(document.activeElement) && [...document.activeElement.attributes].find(a => a.name.startsWith('data-'));
    const seg = (name, now, list) => h`<fieldset class="gamma" data-k="${name}"><legend>${list[0]}</legend><div>${list[1].map(([v, l]) => h`<button type="button" class="chip" data-v="${v}" aria-pressed="${String(String(now) === String(v))}">${l}</button>`)}</div></fieldset>`;
    const title = { indice: t('Indice'), cerca: t('Cerca nel libro'), segni: t('Segnalibri ed evidenziazioni'), voce: t('Leggi ad alta voce'), aspetto: t('Aspetto') }[k];
    const body = {
      indice: () => h`<ul class="righe">${(B.indice.length ? B.indice : B.parti.map((_, i) => ({ titolo: t('Sezione {n}', { n: count(i + 1) }), parte: i, livello: 0 }))).map((x, i) => h`<li><button type="button" class="link" data-vai="${i}" style="padding-left:${x.livello * 16}px">${x.titolo}</button></li>`)}</ul>`,
      cerca: () => h`<form role="search"><label class="cerca">${icon('cerca')}<span class="sr">${t('Cerca nel libro')}</span><input type="search" name="q" value="${found}" autocomplete="off"></label></form><div role="status" id="esito"></div><ul class="righe" id="trovati"></ul>`,
      segni: () => marks.length ? h`<ul class="righe">${marks.map((x, i) => h`<li data-m="${x.id}"><div>${x.tipo === 'evidenza' ? h`<button type="button" class="link" data-segno="${i}"><mark class="${x.colore}">${x.testo}</mark></button>${x.nota ? h`<p>${x.nota}</p>` : ''}` : h`<button type="button" class="link" data-segno="${i}">${icon('segnalibro')} ${x.testo || (epub ? t('Sezione {n}', { n: count(x.punto.parte + 1) }) : t('Pagina {n}', { n: count(x.punto.parte + 1) }))}</button>`}</div>
        <div class="azioni">${x.tipo === 'evidenza' ? h`<button type="button" class="b q ico" data-nota="${i}" aria-label="${t('Nota')}: ${x.testo.slice(0, 40)}" title="${t('Nota')}">${icon('matita')}</button>` : ''}<button type="button" class="b q ico" data-togli="${i}" aria-label="${t('Elimina')}: ${x.testo.slice(0, 40)}" title="${t('Elimina')}">${icon('cestino')}</button></div></li>`)}</ul>` : h`<p>${comic ? t('Nessun segnalibro.') : t('Nessun segno. Seleziona un testo per evidenziarlo: diventa una citazione nel diario.')}</p>`,
      voce: () => h`<div class="azioni"><button type="button" class="b p" data-parla>${speech.on() ? t('Ferma') : t('Leggi da qui')}</button></div>${seg('passo', look.passo, [t('Velocità'), [0.75, 1, 1.25, 1.5, 2].map(n => [n, `${count(n)}×`])])}${field('voce', t('Voce'), look.voce, { options: [['', t('Quella della lingua del libro')], ...speech.voices().map(v => [v.name, `${v.name} (${v.lang})`])] })}<small>${t('Le voci sono quelle installate nel sistema.')}</small>`,
      aspetto: () => h`${seg('tema', look.tema, [t('Colori'), [['chiaro', t('Chiaro')], ['seppia', t('Seppia')], ['scuro', t('Scuro')]]])}${epub ? h`<fieldset class="gamma"><legend>${t('Grandezza del testo')}</legend><div><button type="button" class="chip" data-corpo="-10" aria-label="${t('Testo più piccolo')}">${icon('meno')}</button><output>${look.corpo}%</output><button type="button" class="chip" data-corpo="10" aria-label="${t('Testo più grande')}">${icon('piu')}</button></div></fieldset>
        ${seg('lettera', look.lettera, [t('Carattere'), [['grazie', t('Con grazie')], ['bastoni', t('Senza grazie')]]])}${seg('riga', look.riga, [t('Larghezza della riga'), [['stretta', t('Stretta')], ['media', t('Media')], ['larga', t('Larga')]]])}` : seg('zoom', look.zoom, [t('Pagina'), [['pagina', t('Intera')], ['larghezza', t('A tutta larghezza')], ['grande', t('Ingrandita')]]])}`,
    }[k]();
    put(side, h`<div class="testa"><h2>${title}</h2><button type="button" class="b q ico" data-chiudi aria-label="${t('Chiudi')}">${icon('x')}</button></div>${body}`);
    $('[data-chiudi]', side).onclick = () => panel('');
    const narrow = matchMedia('(max-width:900px)').matches, jump = (p, lit) => { if (narrow) panel(''); return to(p, lit); };
    $$('[data-vai]', side).forEach(b => b.onclick = () => jump(B.indice[b.dataset.vai] ?? { parte: +b.dataset.vai }));
    $$('[data-segno]', side).forEach(b => b.onclick = () => { const x = marks[b.dataset.segno]; jump(x.punto, x.tipo === 'evidenza'); });
    $$('[data-togli]', side).forEach(b => b.onclick = async () => {
      const x = marks[b.dataset.togli];
      if (x.tipo === 'evidenza' && !await sure(t('Eliminare questa evidenziazione?'), t('Vengono eliminate anche la citazione e la nota nel diario.'), t('Elimina'))) return;
      try { remark((await api('DELETE', `/digital/${id}/marks/${x.id}`)).segni); } catch (e) { fail(e); }
    });
    $$('[data-nota]', side).forEach(b => b.onclick = () => note(marks[b.dataset.nota]));
    $$('[data-k] [data-v]', side).forEach(b => b.onclick = () => { const n = b.closest('[data-k]').dataset.k; look[n] = n === 'passo' ? +b.dataset.v : b.dataset.v; dress(); $$('[data-v]', b.closest('[data-k]')).forEach(x => x.setAttribute('aria-pressed', String(x === b))); });
    $$('[data-corpo]', side).forEach(b => b.onclick = () => size(+b.dataset.corpo));
    $('[data-parla]', side)?.addEventListener('click', () => speech.on() ? speech.stop() : speech.start(() => look.passo, look.voce).catch(e => { speech.stop(); fail(e); }));
    $('[name=voce]', side)?.addEventListener('change', e => { look.voce = e.target.value; stored(KEEP, look); });
    const form = $('form', side);
    if (form) form.onsubmit = async e => {
      e.preventDefault(); found = form.q.value.trim();
      const out = $('#esito', side); out.textContent = t('Ricerca in corso…'); put($('#trovati', side), h``);
      try {
        const r = await get(`/digital/${id}/find`, { q: found });
        out.textContent = r.altri ? t('Primi risultati: {n}', { n: count(r.items.length) }) : t('Risultati: {n}', { n: count(r.items.length) });
        put($('#trovati', side), h`${r.items.map((x, i) => h`<li><button type="button" class="link" data-hit="${i}">…${x.prima}<b>${x.trovato}</b>${x.dopo}…</button></li>`)}`);
        const hit = aim != null && r.items.find(x => x.parte === aim); aim = null;
        if (hit) to(hit, true);
        $$('[data-hit]', side).forEach(b => b.onclick = () => jump(r.items[b.dataset.hit], true));
      } catch (x) { out.textContent = x.message; }
    };
    if (was !== k || form) (form?.q ?? $('[data-chiudi]', side)).focus();
    else if (held) ($(`[${held.name}="${held.value}"]`, side) ?? $$(`[${held.name}]`, side).at(-1) ?? $('[data-chiudi]', side)).focus();
  }
  const dress = () => { el.dataset.tema = look.tema; stored(KEEP, look); view.look(); tell(); };
  const size = n => { look.corpo = Math.max(60, Math.min(240, look.corpo + n)); dress(); const o = $('output', side); if (o) o.textContent = `${look.corpo}%`; };
  const note = async (x, fresh) => {
    const r = await ask({ title: t('Nota'), body: h`<blockquote class="testo">${x.testo.slice(0, 300)}</blockquote>${field('nota', t('Nota'), x.nota, { area: 1 })}`, submit: v => fresh ? api('POST', `/digital/${id}/marks`, { ...x, tipo: 'evidenza', nota: v.nota }) : api('PUT', `/digital/${id}/marks/${x.id}`, { nota: v.nota }) });
    if (r) { remark(r.segni); if (fresh) toast(t('Aggiunto alle citazioni.')); }
  };
  let last = '';
  /** What can be done with the words chosen. */
  function choose(c) {
    const now = c ? JSON.stringify(c.punto) : '';
    if (now === last || pick.contains(document.activeElement)) return;
    last = now; pick.hidden = !c;
    if (!c) return;
    put(pick, h`${bare ? '' : h`${Object.keys(COLOURS).map(k => h`<button type="button" class="colore ${k}" data-c="${k}" aria-label="${t('Evidenzia')}: ${t(WORDS[k])}" title="${t('Evidenzia')}: ${t(WORDS[k])}"></button>`)}<button type="button" class="b q" data-annota>${t('Nota')}</button>`}<button type="button" class="b q" data-copia>${t('Copia')}</button>`);
    // the words may have changed since the bar was drawn
    const end = () => { c = view.chosen() ?? c; view.unchoose(); last = ''; pick.hidden = true; box.focus({ preventScroll: true }); };
    $$('[data-c]', pick).forEach(b => b.onclick = async () => { end(); if (await mark({ ...c, tipo: 'evidenza', colore: b.dataset.c })) toast(t('Aggiunto alle citazioni.')); });
    $('[data-annota]', pick)?.addEventListener('click', () => { end(); note(c, true).catch(fail); });
    $('[data-copia]', pick).onclick = async () => { end(); try { await navigator.clipboard.writeText(c.testo); toast(t('Copiato.')); } catch { toast(t('Copia non riuscita.'), true); } };
  }
  const act = {
    via: async () => { await leave(); back(); }, prima: () => { alive(); if (speech.on()) speech.stop(); view.prev(); }, dopo: () => { alive(); if (speech.on()) speech.stop(); view.next(); },
    segno: async () => { if (await mark({ tipo: 'segnalibro', punto: view.here(), testo: view.excerpt() })) toast(t('Segnalibro aggiunto.')); }, intero: () => full().catch(fail),
  };
  $$('[data-l]', el).forEach(b => { const k = b.dataset.l; if (!act[k]) b.setAttribute('aria-expanded', 'false'); b.onclick = () => act[k] ? act[k]() : panel(open === k ? '' : k); });
  bar.oninput = () => { alive(); $('[data-quanto]', el).textContent = `${Math.round(bar.value / 10)}%`; };
  bar.onchange = () => { alive(); if (speech.on()) speech.stop(); view.seek(bar.value / 1000).catch(fail); bar.blur(); };
  box.tabIndex = 0; box.setAttribute('role', 'region'); box.setAttribute('aria-label', t('Pagina')); box.dataset.primo = '';
  const keys = e => {
    if (!el.isConnected || $('dialog[open]')) return;
    alive();
    const typing = e.target.closest?.('input,textarea,select'), press = e.target.closest?.('button,a');
    if (e.key === 'Escape') { if (open) panel(''); else if (whole) full(); return; }
    if ((e.metaKey || e.ctrlKey) && e.key === 'f' && !comic) { e.preventDefault(); return panel('cerca'); }
    if (typing || e.metaKey || e.ctrlKey || e.altKey) return;
    const does = { ArrowRight: act.dopo, PageDown: act.dopo, ArrowLeft: act.prima, PageUp: act.prima, ArrowDown: () => view.line(1), ArrowUp: () => view.line(-1), Home: () => view.edge(false), End: () => view.edge(true), '+': () => epub && size(10), '-': () => epub && size(-10), f: act.intero, b: bare ? null : act.segno, ' ': press ? null : e.shiftKey ? act.prima : act.dopo }[e.key];
    if (does) { e.preventDefault(); e.stopPropagation(); does(); }
  };
  const hidden = () => { if (document.hidden) send(true); };
  document.addEventListener('keydown', keys, true); document.addEventListener('visibilitychange', hidden); addEventListener('pointermove', alive);
  let was = Date.now(), seen = false;
  const beat = setInterval(() => {
    // the page is put in the window only when it is ready
    if (!el.isConnected) { if (!seen && Date.now() - was < 20_000) return; clearInterval(beat); document.removeEventListener('keydown', keys, true); document.removeEventListener('visibilitychange', hidden); removeEventListener('pointermove', alive); leave(); return; }
    const now = Date.now();
    if (!seen) { seen = true; was = now; begin().catch(fail); return; }
    if (!started) { was = now; return; }
    if (view.moved()) { alive(); tell(); due = now + 1500; }
    // who has gone away from the page is not reading it
    if (!document.hidden && (now - busy < 120_000 || speech.on())) secs += Math.min(2, (now - was) / 1000);
    was = now;
    const l = view.link();
    if (l) { alive(); if (l.fuori) ask({ title: t('Aprire questo indirizzo nel browser?'), body: h`<p class="indirizzo">${l.fuori}</p>`, ok: t('Apri') }).then(ok => ok && openLink(l.fuori)); else to({ parte: l.parte, ancora: l.ancora }); }
    const c = view.chosen();
    choose(c); if (c) alive(); else if (view.release()) box.focus({ preventScroll: true });
    if (due && now > due || secs >= 30) send();
  }, 200);
  async function begin() {
    const wanted = marks.find(x => x.id === +q.get('segno'));
    // from the search inside the books (fulltext.js): the chapter or page of the passage, then its words, lit where the find of the reader has them
    const part = /^\d+$/.test(q.get('parte') ?? '') ? +q.get('parte') : null, words = !comic && part != null ? (q.get('cerca') ?? '').trim() : '';
    await view.show(part != null ? { parte: part } : wanted?.punto ?? S.punto ?? {}, !!wanted && wanted.tipo === 'evidenza');
    view.paint(marks); view.moved(); tell(); started = true;
    if (words.length < 2) return;
    found = words; aim = part;
    if (!matchMedia('(max-width:900px)').matches) { panel('cerca'); return $('form', side).requestSubmit(); }
    // on a narrow window the panel would cover the page: only the words are lit
    const hit = (await get(`/digital/${id}/find`, { q: words }).catch(() => null))?.items.find(x => x.parte === part); aim = null;
    if (hit) to(hit, true);
  }
}
