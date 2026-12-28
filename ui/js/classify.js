// How an item is classified, and the details a catalogue keeps of it: written by who knows them, or chosen one level at a time.
import { $, $$, day, field, genreTree, get, h, icon, put, suggest, t } from './lib.js';
import { outside } from './services.js';
import { genreDialog } from './genres.js';

/** What a library catalogue has and a shelf at home seldom needs: kept together, out of the way until something is in it. */
const DETAILS = () => [
  ['data_pubblicazione', t('Data di pubblicazione'), { ph: t('26 agosto 2025') }], ['physical_description', t('Descrizione fisica'), { ph: t('312 p. : ill. ; 21 cm') }],
  ['lc_classification', t('Classificazione LC'), { ph: 'PQ4835.I7' }], ['other_call_number', t('Altra segnatura'), {}], ['lccn', 'LCCN', {}], ['oclc', 'OCLC', {}], ['barcode', t('Codice a barre dell’etichetta'), {}], ['bcid', 'BCID', {}], ['work_id', 'LibraryThing Work ID', {}],
  ['source', t('Fornitore'), { ph: t('Chi te l’ha venduto') }], ['file_url', t('Indirizzo del file digitale'), { ph: 'https://' }], ['audio_url', t('Indirizzo dell’audio'), { ph: 'https://' }],
  ['comment', t('Commento pubblico'), { cls: 'due', area: 1 }], ['note_varie', t('Note varie'), { cls: 'due', area: 1 }],
];
export const detailNames = () => Object.fromEntries(DETAILS().map(([k, label]) => [k, label]));
export const detailFields = b => {
  const x = b.extra || {}, l = DETAILS();
  return h`<fieldset id="altri-dati" class="piega"><details id="dettagli" ${b.peso || l.some(([k]) => x[k]) ? h`open` : ''}><summary><span>${t('Altri dati di catalogo')}</span>${icon('sotto')}</summary><div class="griglia">${field('peso', t('Peso (kg)'), b.peso, { attrs: 'inputmode="decimal"' })}${l.map(([k, name, o]) => field('extra_' + k, name, x[k], o))}</div></details></fieldset>`;
};
/** Takes them out of the values of the form. */
export function takeDetails(v, b) {
  const x = {};
  for (const name of Object.keys(v).filter(k => k.startsWith('extra_'))) {
    const k = name.slice(6);
    // Keep details added by a background lookup since the editor opened.
    if (!b.id || v[name] !== (b.extra?.[k] ?? '')) x[k] = v[name];
    delete v[name];
  }
  return x;
}
export const detailRows = b => { const x = b.extra || {}; return DETAILS().filter(([k]) => x[k]).map(([k, name]) => [name, k.endsWith('_url') ? outside(x[k], t('Apri')) : k === 'data_pubblicazione' && /^\d{4}-\d\d-\d\d$/.test(x[k]) ? day(x[k]) : x[k]]); };

export const deweyFields = b => h`
  ${field('classificazione_dewey', t('Dewey'), b.classificazione_dewey, { sugg: 1, cls: 'due', attrs: 'dir="auto"', ph: t('Es. 599.9 o mammiferi'), help: h`<span id="dw"></span>` })}
  <details class="f due" id="sfoglia"><summary>${t('Sfoglia la classificazione Dewey')}</summary><div class="livelli" id="classi" role="group" aria-label="${t('Classificazione Dewey')}"></div></details>`;

export const classFields = (b, genre) => h`<fieldset id="categorie"><legend>${t('Classificazione')}</legend><div class="griglia">
  ${field('genere', t('Genere'), genre.label(b.genere_id), { sugg: 1, cls: 'due', ph: t('Scrivi per cercare') })}
  <div class="f due"><button type="button" class="b q" id="ngen">${icon('piu')}${t('Nuovo genere')}</button></div>
  <div class="f due livelli" id="rami" role="group" aria-label="${t('Scegli il genere un livello alla volta')}"></div>
  ${deweyFields(b)}
  ${field('collana', t('Collana'), b.collana, { sugg: 1 })}${field('numero_serie', t('Numero nella collana'), b.numero_serie)}
  ${field('parole_chiave', t('Parole chiave'), b.parole_chiave, { cls: 'due', help: t('Separate da virgole') })}</div></fieldset>`;

const choice = (n, label, list, on) => h`<label>${label}<select data-livello="${n}" aria-label="${label}"><option value="">${t('Nessuno')}</option>${list.map(([v, name]) => h`<option value="${v}" ${String(v) === String(on ?? '') ? h`selected` : ''}>${name}</option>`)}</select></label>`;
const LEVEL = () => [t('Primo livello'), t('Secondo livello'), t('Terzo livello')];

const said = (el, n) => $(`[data-livello="${n}"]`, el)?.focus();

export function wireClass(form, genres, genre) {
  const F = form.elements, rami = $('#rami', form);
  let kids, by;
  const read = l => { const x = genreTree(l); kids = x.kids; by = new Map(x.flat.map(g => [g.id, g])); return l; };
  read(genres);
  const chosen = () => { try { return genre.id(F.genere.value); } catch { return null; } };
  /** The boxes follow the field, and the field follows the boxes. */
  const branches = focus => {
    // what is not a genre yet leaves the boxes empty: saving says so
    const path = []; for (let g = by.get(chosen()); g; g = by.get(g.parent_id)) path.unshift(g.id);
    const lists = []; for (let n = 0, p = 0; n < 3 && kids[p]?.length; p = path[n++] ?? -1) lists.push(kids[p]);
    put(rami, lists.map((l, n) => choice(n, LEVEL()[n], l.map(g => [g.id, g.nome]), path[n])));
    if (focus != null) said(rami, focus);
  };
  rami.addEventListener('change', e => {
    e.stopPropagation();
    const n = +e.target.dataset.livello, id = e.target.value || $$('select', rami)[n - 1]?.value;
    F.genere.value = id ? genre.label(+id) : '';
    F.genere.dispatchEvent(new Event('change', { bubbles: true }));
    branches(n);
  });
  F.genere.addEventListener('change', () => branches());
  $('#ngen', form).onclick = async () => {
    // what was written and is not there yet is most likely the name of the new one
    const at = chosen(), all = [...by.values()], g = await genreDialog(all, null, at && by.get(at).path.length < 3 ? at : at && by.get(at).parent_id, at ? '' : F.genere.value.trim());
    if (!g) return;
    genre.renew(read((await get('/genres')).items));
    F.genere.value = genre.label(g.id); F.genere.dispatchEvent(new Event('change', { bubbles: true }));
  };
  branches();

  wireDewey(form);
}

export function wireDewey(form) {
  const code = form.elements.classificazione_dewey, classi = $('#classi', form);
  // Keep the stored notation portable across keyboards and language changes.
  code.addEventListener('input', () => {
    if (!/^[\d٠-٩۰-۹０-９,.٫．]+$/u.test(code.value)) return;
    const value = code.value.normalize('NFKC').replace(/[٠-٩۰-۹]/gu, c => String(c.charCodeAt(0) & 15)).replace(/[,٫]/gu, '.');
    if (value === code.value) return;
    const { selectionStart, selectionEnd } = code;
    code.value = value;
    code.setSelectionRange(selectionStart, selectionEnd);
  });
  const browse = $('#sfoglia', form);
  let round = 0, timer;
  const refresh = async focus => {
    clearTimeout(timer);
    const me = ++round, c = code.value.trim();
    const items = /^\d{3}(?:\.\d{1,12})?$/.test(c) ? (await get('/dewey/' + c).catch(() => ({ items: [] }))).items.filter(x => x.nome) : [];
    if (me !== round || c !== code.value.trim()) return;
    $('#dw', form).textContent = items.map(x => x.nome).join(' › ') || t('Codice o argomento');
    if (!browse.open) return;
    const path = items.map(x => x.codice), lists = [];
    for (let n = 0, p = ''; n < 8; p = path[n++]) {
      const { items } = await get('/dewey', { dentro: p });
      if (!items.length) break;
      lists.push(items);
      if (!path[n]) break;
    }
    if (me !== round || c !== code.value.trim()) return;
    put(classi, lists.map((l, n) => choice(n, [t('Classe'), t('Divisione'), t('Sezione')][n] ?? t('Suddivisione'), l.map(x => [x.codice, `${x.codice} ${x.nome}`]), path[n])));
    if (focus != null) said(classi, focus);
  };
  let focusLevel;
  classi.addEventListener('change', e => {
    e.stopPropagation();
    const n = +e.target.dataset.livello;
    code.value = e.target.value || $$('select', classi)[n - 1]?.value || '';
    focusLevel = n;
    code.dispatchEvent(new Event('change', { bubbles: true }));
    focusLevel = undefined;
  });
  browse.ontoggle = () => { if (browse.open) refresh(); };
  suggest(code, async q => (await get('/dewey', { q })).items.map(x => ({ label: `${x.codice} ${x.nome}`, value: x.codice })));
  // WebKit can skip change after the input handler normalizes digits.
  code.addEventListener('input', () => { clearTimeout(timer); timer = setTimeout(refresh, 180); });
  code.addEventListener('change', () => refresh(focusLevel));
  refresh();
}
