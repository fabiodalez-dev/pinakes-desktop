import { $, $$, count, cover, day, fail, field, get, h, kindOptions, put, t, today } from './lib.js';
import { go } from './app.js';
import { reviewImage } from './share.js';

const iso = d => d.toISOString().slice(0, 10);
const utc = s => new Date(s + 'T00:00:00Z');
const span = ({ dal, al }) => day(dal) + ' – ' + day(al);

// Whole months, quarters and years compare with the preceding calendar period.
// A custom interval compares with the same number of days immediately before it.
function period(start, end, size, offset = 0) {
  const d = utc(start);
  if (!size) {
    const z = utc(end), shift = offset * (z - d + 86400000);
    return { dal: iso(new Date(+d + shift)), al: iso(new Date(+z + shift)) };
  }
  const m = Math.floor(d.getUTCMonth() / size) * size + offset * size;
  d.setUTCMonth(m, 1);
  const dal = iso(d);
  d.setUTCMonth(d.getUTCMonth() + size, 0);
  return { dal, al: iso(d) };
}

export async function review(el, q, tabs) {
  const size = [0, 1, 3, 12].includes(Number(q.get('mesi') ?? 12)) ? Number(q.get('mesi') ?? 12) : 12;
  const start = q.get('dal') || today(), end = q.get('al') || today();
  if (![start, end].every(s => /^\d{4}-\d{2}-\d{2}$/.test(s) && Number.isFinite(+utc(s)) && iso(utc(s)) === s && s >= '0002-01-01') || !size && start > end) throw new Error(t('Data non valida.'));
  const range = at => period(start, end, size, at);
  const now = range(0), last = range(-1), media = q.get('media') || '';
  const valid = dates => [dates.dal, dates.al].every(d => d.length === 10 && d >= '0002-01-01');
  const [data, before] = await Promise.all([get('/stats/review', { ...now, media }), valid(last) ? get('/stats/review', { ...last, media, solo_totali: 1 }) : null]);
  const groups = [['letti', t('Titoli letti')], ['arrivi', t('Nuovi titoli')], ['citazioni', t('Citazioni')]];
  const metrics = [['titoli', groups[0][1]], ['letture', t('Letture')], ['arrivi', groups[1][1]], ['pagine', t('Pagine lette')], ['minuti', t('Minuti')]];
  const route = (dates, months = size, type = media) => '#/statistiche/resoconto?' + new URLSearchParams({ ...dates, mesi: months, media: type });
  put(el, h`<div class="testa"><h1>${t('Statistiche')}</h1></div>${tabs}
    <section class="resoconto">
    <form class="barra">
      ${field('mesi', t('Periodo'), size, { options: [[1, t('Mese')], [3, t('Trimestre')], [12, t('Anno')], [0, t('Intervallo libero')]] })}
      ${field('dal', t('Dal'), now.dal, { type: 'date', attrs: 'required min="0002-01-01" max="9999-12-31"' })}
      ${field('al', t('Al'), now.al, { type: 'date', attrs: 'required min="0002-01-01" max="9999-12-31"' })}
      ${field('media', t('Tipo'), media, { options: [['', t('Tutti')], ...kindOptions()] })}
      <button class="b p">${t('Applica')}</button>
    </form>
    <div class="testa"><div><h2>${span(now)}</h2>${before ? h`<p>${t('Periodo precedente')} · ${span(last)}</p>` : ''}</div>
      <div class="azioni">${before ? h`<a class="b" href="${route(last)}">${t('Precedente')}</a>` : ''}${valid(range(1)) ? h`<a class="b" href="${route(range(1))}">${t('Successivo')}</a>` : ''}</div>
    </div>
    <dl>${metrics.map(([k, label]) => h`<div><dt>${label}</dt><dd>${count(data.totali[k])} ${before ? h`<small>${t('Prima: {n}', { n: count(before.totali[k]) })}</small>` : ''}</dd></div>`)}</dl>
    <p class="criteri">${t('Ogni rilettura conta come lettura. Pagine e minuti provengono dalle sessioni. Sono esclusi i desideri e i titoli non pubblicabili.')}</p>
    <div class="chips">${groups.map(([k, label]) => h`<button type="button" class="b" data-gruppo="${k}">${label} · ${count(data[k].length)}</button>`)}</div>
    <div data-periodo></div></section>`);
  const form = $('.resoconto form', el), f = form.elements;
  f.mesi.onchange = () => {
    f.al.setCustomValidity('');
    if (!+f.mesi.value || !f.dal.value || !f.dal.validity.valid) return;
    const dates = period(f.dal.value, f.al.value, +f.mesi.value);
    f.dal.value = dates.dal;
    f.al.value = dates.al;
  };
  f.dal.onchange = f.al.onchange = () => { f.mesi.value = '0'; f.al.setCustomValidity(''); };
  form.onsubmit = e => {
    e.preventDefault();
    f.al.setCustomValidity(f.dal.value > f.al.value ? t('Data non valida.') : '');
    if (form.reportValidity()) go(route({ dal: f.dal.value, al: f.al.value }, f.mesi.value, f.media.value).slice(1));
  };
  const box = $('[data-periodo]', el);
  function show(key, page = 0, used) {
    for (const b of $$('[data-gruppo]', el)) {
      const active = b.dataset.gruppo === key;
      b.classList.toggle('p', active);
      b.setAttribute('aria-pressed', String(active));
      b.onclick = () => show(b.dataset.gruppo);
    }
    const list = data[key], take = 24, part = list.slice(page * take, (page + 1) * take);
    const title = groups.find(([k]) => k === key)[1], quotes = key === 'citazioni';
    if (!list.length) return put(box, h`<p>${t('Nessun risultato')}</p>`);
    put(box, h`<div class="azioni">
        ${page ? h`<button class="b" data-prima>${t('Precedente')}</button>` : ''}
        <span role="status">${count(page * take + 1)}–${count(page * take + part.length)} / ${count(list.length)}</span>
        ${(page + 1) * take < list.length ? h`<button class="b" data-dopo>${t('Successivo')}</button>` : ''}
        ${quotes ? '' : h`<button class="b" data-mosaico>${t('Crea mosaico della pagina')}</button>`}
      </div>
      ${quotes ? h`<ul class="frasi">${part.map((b, i) => h`<li><blockquote>${b.testo}</blockquote><a href="#/scheda/${b.id}">${b.titolo}</a> · ${day(b.data)} <button class="link" data-frase="${i}">${t('Anteprima dell’immagine')}</button></li>`)}</ul>` :
      h`<ul class="scaffale">${part.map(b => h`<li class="volume"><a href="#/scheda/${b.id}">${cover(b)}<b>${b.titolo}</b><span class="a">${b.autore}</span><span class="a">${day(b.data)}${b.volte > 1 ? ' × ' + count(b.volte) : ''}</span></a></li>`)}</ul>`}`);
    $('[data-prima]', box)?.addEventListener('click', () => show(key, page - 1, '[data-prima]'));
    $('[data-dopo]', box)?.addEventListener('click', () => show(key, page + 1, '[data-dopo]'));
    // the redraw takes away the button that was pressed: focus goes to the one in its place, or to the other at either end
    if (used) ($(used, box) ?? $('[data-prima],[data-dopo]', box))?.focus();
    $('[data-mosaico]', box)?.addEventListener('click', () => reviewImage(part, title, span(now)).catch(fail));
    for (const b of $$('[data-frase]', box)) b.onclick = () => reviewImage([], t('Citazione'), span(now), part[b.dataset.frase]).catch(fail);
  }
  show(groups.find(([k]) => data[k].length)?.[0] || 'letti');
}
