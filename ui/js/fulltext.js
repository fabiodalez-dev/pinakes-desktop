// Words looked for inside the digital books: the line that says in how many records they are, the page of the passages
// and, in the settings, how far the reading of the files is.
import { $, api, checkbox, count, fail, get, h, icon, inside, mini, pager, put, t } from './lib.js';
import { weight } from './digital.js';

/** Fewer letters than these are not looked for: the answer would be every book. */
const MIN = 3;
const wait = ms => new Promise(r => setTimeout(r, ms));

/** Under a search of the catalogue: in how many records the files say these words. `base`: "/catalogo" where one only looks. */
export async function inBooks(q, base) {
  const words = (q ?? '').trim();
  // the words are looked for at the computer of the library only
  if (inside.is || words.length < MIN) return '';
  const r = await get('/digital/search', { q: words, conta: 1 }).catch(() => null);
  return r?.total ? h`<p id="nel-testo"><a class="link" href="#${base}/testo?q=${encodeURIComponent(words)}">${t('Nel testo dei libri: {n}', { n: count(r.total) })}</a></p>` : '';
}

/** Reads the files that are left, a few at a time, while `el` is on the page; `tell` hears each state. */
async function follow(el, tell) {
  let v = await get('/digital/index');
  for (;;) {
    if (!el.isConnected) return v;
    tell(v);
    if (v.finito || !v.acceso) return v;
    v = await api('POST', '/digital/index/step');
    // somebody else is reading (the window does, by itself): the files are the same, so it is enough to wait
    if (!v.finito && !v.letti) await wait(1500);
  }
}
const left = v => v.acceso && !v.finito ? t('Lettura dei file in corso: ne restano {n} di {m}.', { n: count(v.restano), m: count(v.totale) }) : '';

export async function textSearch(el, _m, q) {
  const front = location.hash.startsWith('#/catalogo'), base = front ? '/catalogo' : '', words = (q.get('q') ?? '').trim(), page = Math.max(1, +q.get('page') || 1);
  const head = h`<div data-sopra="${(front ? '/catalogo' : '/libri') + (words ? '?q=' + encodeURIComponent(words) : '')}" class="testa"><div><h1>${t('Nel testo dei libri')}</h1><p>${t('Parole e frasi cercate dentro i libri digitali non protetti: EPUB, PDF e FB2.')}</p></div></div>`;
  // where one only looks the pages give themselves their margins
  const draw = inner => put(el, front ? h`<div class="corpo">${inner}</div>` : inner);
  let r;
  try { r = words.length >= MIN ? await get('/digital/search', { q: words, page }) : { total: 0, items: [], acceso: true, page: 1, per: 1 }; } catch (e) { return void draw(h`${head}<p class="avviso male">${e.message}</p>`); }
  if (!el.current()) return;
  const where = p => p.formato === 'pdf' ? t('Pagina {n}', { n: count(p.parte + 1) }) : p.formato === 'epub' ? t('Sezione {n}', { n: count(p.parte + 1) }) : p.formato.toUpperCase();
  // what a book says is written as text, piece by piece: only the marks are of the program
  const passage = (p, named) => {
    const body = h`<q>${p.testo.map(([lit, s]) => lit ? h`<mark>${s}</mark>` : s)}</q><small>${[where(p), named && p.nome].filter(Boolean).join(' · ')}</small>`;
    return h`<li>${p.si_legge ? h`<a href="#/leggi/${p.file}?parte=${p.parte}&cerca=${encodeURIComponent(p.trova)}">${body}</a>` : h`<div>${body}</div>`}</li>`;
  };
  const record = b => h`<li><a class="di" href="#${front ? '/scheda/' : '/libro/'}${b.id}">${mini(b)}<span><b>${b.titolo}</b>${b.autore ? h`<small>${b.autore}</small>` : ''}</span></a>
    <ul>${b.passi.map(p => passage(p, new Set(b.passi.map(x => x.file)).size > 1))}</ul></li>`;
  const none = !r.acceso ? h`<p class="vuoto">${t('La ricerca nel testo dei libri è spenta.')} ${front || inside.is ? '' : h`<a class="link" href="#/impostazioni?s=testi">${t('Apri le impostazioni')}</a>`}</p>`
    : words.length < MIN ? h`<p class="vuoto">${t('Scrivi almeno tre lettere. Una frase tra virgolette viene cercata così com’è.')}</p>`
      : h`<p class="vuoto">${t('Nessun libro digitale contiene queste parole.')}</p>`;
  draw(h`${head}<form class="barra" role="search" aria-label="${t('Nel testo dei libri')}"><label class="cerca">${icon('cerca')}<input type="search" name="q" value="${words}" aria-label="${t('Cerca nel testo dei libri')}" placeholder="${t('Parole, o una frase tra virgolette')}"></label><button class="b">${t('Cerca')}</button></form>
    <p role="status" id="lettura-testi"></p>
    ${r.items.length ? h`<p class="esiti">${r.altri ? t('Primi risultati: {n}', { n: count(r.total) }) : t('Risultati: {n}', { n: count(r.total) })}</p><ol class="brani">${r.items.map(record)}</ol>${pager(r)}` : none}`);
  const to = (words, n) => { location.hash = `${base}/testo?` + new URLSearchParams({ q: words, ...(n > 1 ? { page: n } : {}) }); };
  $('form', el).onsubmit = e => { e.preventDefault(); to($('[name=q]', el).value.trim(), 1); };
  $('.pagine', el)?.addEventListener('click', e => { const b = e.target.closest('[data-p]'); if (b) to(words, +b.dataset.p); });
  if (!r.acceso || inside.is) return;
  // files that came after the last reading are read now, and the answer is asked again when they are all in
  const out = $('#lettura-testi', el);
  let read = 0;
  follow(el, v => { out.textContent = left(v); read += v.letti ?? 0; }).then(v => { if (read && v.finito && el.isConnected && el.current()) textSearch(el, _m, q); }, () => {});
}

/** In the settings: the switch, how many files were read, and the button to read them all again. */
export function indexBox(box, c) {
  const s = c.s;
  put(box, h`<p>${t('Le parole dei libri digitali non protetti (EPUB, PDF, FB2) sono lette e tenute in un indice su questo computer. L’indice sta fuori dalla biblioteca e dalle copie di sicurezza: si può sempre ricostruire dai file.')}</p>
    ${checkbox('indice_testi', t('Cerca anche nel testo dei libri digitali'), s.indice_testi !== '0')}
    <p role="status" id="stato-testi"></p><p id="esclusi-testi"></p>
    <div class="azioni"><button type="button" class="b" id="ricostruisci">${t('Ricostruisci')}</button><a class="b" href="#/testo">${t('Cerca nel testo dei libri')}</a></div>`);
  const out = $('#stato-testi', box), again = $('#ricostruisci', box);
  const tell = v => {
    out.textContent = v.acceso ? `${t('{n} di {m} file', { n: count(v.fatti), m: count(v.totale) })}, ${weight(v.byte)}` : t('La ricerca nel testo dei libri è spenta: l’indice non viene tenuto.');
    again.hidden = !v.acceso;
    const kept = (n, said) => n ? said : '';
    $('#esclusi-testi', box).textContent = v.acceso ? [kept(v.protetti, t('Protetti, non letti: {n}', { n: count(v.protetti) })), kept(v.senza_testo, t('Senza testo da leggere: {n}', { n: count(v.senza_testo) })), kept(v.illeggibili, t('Danneggiati o non leggibili: {n}', { n: count(v.illeggibili) })), kept(v.mancanti, t('File non trovati: {n}', { n: count(v.mancanti) })), kept(v.altri_formati, t('In formati non ancora cercabili (MOBI, AZW3, fumetti): {n}', { n: count(v.altri_formati) }))].filter(Boolean).join(' · ') : '';
    c.chip(v.acceso ? v.finito ? '' : t('Lettura in corso…') : t('Spenta'));
  };
  // one reading at a time, also when the switch is moved while the files are being read
  let turn = 0;
  const run = () => { const me = ++turn; follow(box, v => { if (me === turn) tell(v); }).catch(fail); };
  c.instant($('[name=indice_testi]', box), async on => { await api('PUT', '/settings', { indice_testi: on ? '1' : '0' }); s.indice_testi = on ? '1' : '0'; run(); });
  again.onclick = async () => { again.disabled = true; try { await api('POST', '/digital/index/rebuild'); run(); } catch (e) { fail(e); } again.disabled = false; };
  run();
}
