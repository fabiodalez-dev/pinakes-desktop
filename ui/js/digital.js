// The files one reads or listens to: with an item, copied into the library or left where they are.
import { $, $$, api, ask, call, count, day, fail, field, h, icon, locale, native, save, sure, t, toast, upload } from './lib.js';

/** What the program takes in: the endings, for the window that chooses. */
export const KINDS = ['epub', 'pdf', 'mobi', 'azw', 'azw3', 'cbz', 'cbr', 'fb2', 'mp3', 'm4b', 'm4a', 'ogg', 'flac', 'wav', 'aac'];
export const ACCEPT = KINDS.map(k => '.' + k).join(',');
export const weight = n => n >= 1073741824 ? `${count(Math.round(n / 107374182.4) / 10)} GB` : n < 1048576 ? `${count(Math.max(1, Math.round(n / 1024)))} KB` : `${count(Math.round(n / 104857.6) / 10)} MB`;
export const long = s => { const m = Math.round(s / 60); return m < 60 ? t('{n} min', { n: count(m) }) : t('{o} h {n} min', { o: count(Math.floor(m / 60)), n: m % 60 }); };
export const percent = x => new Intl.NumberFormat(locale, { style: 'percent' }).format(x);

/** Carries a file into the library a piece at a time, however large; gives the number by which it is called there. */
export async function carry(file, tell) {
  const PIECE = 8 << 20, { id } = await api('POST', '/digital/arrivals');
  try {
    for (let at = 0; at < file.size; at += PIECE) { tell?.(at / file.size); await upload(`/digital/arrivals/${id}?da=${at}`, file.slice(at, at + PIECE)); }
  } catch (e) { api('DELETE', '/digital/arrivals/' + id).catch(() => {}); throw e; }
  return id;
}

const line = f => [f.formato.toUpperCase(), weight(f.dimensione), f.durata && long(f.durata), f.fatto > 0 && t('letto: {n}', { n: percent(f.fatto) }), f.letto_il && t('aperto il {d}', { d: day(f.letto_il) })].filter(Boolean).join(' · ');
/** Said beside a file that cannot be read here. */
export const cannot = f => f.manca ? t('File non trovato: è stato spostato o il disco non è collegato.') : f.protetto ? t('Protetto da DRM: si apre solo con il programma del venditore.') : '';
export const files = (b, more) => h`<ul class="righe">${(b.digitali ?? []).map(f => h`<li data-file="${f.id}"><div><b>${f.nome}</b><br><small>${line(f)}</small>${f.percorso ? h`<br><small class="indirizzo">${f.percorso}</small>` : ''}${cannot(f) ? h`<br><small>${cannot(f)}</small>` : ''}</div><div class="azioni">${native && !f.manca ? h`<button type="button" class="b" data-dig="apri" aria-label="${t('Apri con un altro programma')}: ${f.nome}" title="${t('Apri con un altro programma')}">${t('Apri')}</button>` : ''}${f.manca ? '' : h`<button type="button" class="b ico" data-dig="salva" aria-label="${t('Salva una copia')}: ${f.nome}" title="${t('Salva una copia')}">${icon('file')}</button>`}${more?.(f) ?? ''}</div></li>`)}</ul>`;
const tools = f => h`${f.collegato && !f.manca ? h`<button type="button" class="b" data-dig="tieni" aria-label="${t('Copia nella biblioteca')}: ${f.nome}">${t('Copia nella biblioteca')}</button>` : ''}<button type="button" class="b ico" data-dig="nome" aria-label="${t('Cambia nome')}: ${f.nome}" title="${t('Cambia nome')}">${icon('matita')}</button><button type="button" class="b ico" data-dig="togli" aria-label="${t('Togli')}: ${f.nome}" title="${t('Togli')}">${icon('cestino')}</button>`;
export const digitalSection = b => h`<section class="blocco" id="digitali"><div class="testa"><h2>${t('File da leggere e ascoltare')}</h2><div class="azioni">${native ? h`<button type="button" class="b" id="copia-file">${icon('piu')}${t('Aggiungi un file')}</button><button type="button" class="b q" id="collega-file">${t('Collega senza copiare')}</button>` : h`<label class="b">${icon('piu')}${t('Aggiungi un file')}<input type="file" class="sr" multiple accept="${ACCEPT}"></label>`}</div></div>
  ${b.digitali.length ? files(b, tools) : h`<p>${t('Nessun file. Formati: EPUB, PDF, MOBI, AZW3, CBZ, CBR, FB2 e audio.')}</p>`}<p role="status" id="arrivo"></p></section>`;

export function wireDigital(el, b, redraw) {
  const act = {
    apri: f => call('open_digital', { id: f.id }).catch(e => fail(new Error(t(String(e.message ?? e))))),
    salva: f => save(`/digital/${f.id}/file`).catch(fail),
    tieni: f => api('POST', `/digital/${f.id}/keep`).then(() => { toast(t('File aggiunto.')); redraw(); }, fail),
    nome: async f => { if (await ask({ title: t('Nome del file'), body: field('nome', t('Nome'), f.nome), submit: v => api('PUT', `/digital/${f.id}`, v) })) redraw(); },
    togli: async f => {
      const what = f.collegato ? t('Il file originale non viene toccato. Vengono eliminati il collegamento e il punto di lettura.') : t('Il file viene tolto dalla biblioteca. Si recupera solo ripristinando una copia precedente.');
      if (await sure(t('Togliere «{t}»?', { t: f.nome }), what, t('Togli'))) api('DELETE', `/digital/${f.id}`).then(redraw, fail);
    },
  };
  $$('[data-dig]', el).forEach(x => { x.onclick = () => act[x.dataset.dig](b.digitali.find(f => f.id == x.closest('[data-file]').dataset.file)); });
  const box = $('#digitali', el);
  if (!box) return;
  const bring = async (list, name, one) => {
    const wrong = [], at = $('#arrivo', box); let n = 0;
    for (const f of list) { try { await one(f, p => { at.textContent = t('Copia in corso: {n}', { n: name(f) }) + (p ? ' ' + percent(p) : ''); }); n++; } catch (x) { wrong.push(`${name(f)}: ${x.message}`); } }
    at.textContent = '';
    if (wrong.length) toast(wrong.join(' '), true);
    if (n) { toast(n === 1 ? t('File aggiunto.') : t('File aggiunti: {n}', { n: count(n) })); redraw(); }
  };
  const choose = async collega => bring(await call('choose_files', { kinds: KINDS }), p => p.split(/[/\\]/).pop(), (percorso, tell) => { tell(0); return api('POST', '/digital', { libro_id: b.id, percorso, collega }); });
  $('#copia-file', box)?.addEventListener('click', () => choose(false).catch(fail));
  $('#collega-file', box)?.addEventListener('click', () => choose(true).catch(fail));
  $('input[type=file]', box)?.addEventListener('change', e => bring([...e.target.files], f => f.name, async (f, tell) => api('POST', '/digital', { libro_id: b.id, arrivo: await carry(f, tell), nome: f.name })));
}
