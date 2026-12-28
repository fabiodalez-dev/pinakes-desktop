// A library of Calibre: chosen, looked at, then brought in a few books at a time.
import { $, api, checkbox, chooseFolder, count, fail, field, h, native, put, t, toast, values } from './lib.js';
import { go } from './app.js';
import { complete } from './books.js';
import { weight } from './digital.js';

const KIND = { testo: 'Testo', numero: 'Numero', data: 'Data', si_no: 'Sì o no', scelta: 'Scelta' };
// the import in hand and the page that shows it: the first outlives the second, as the search in the catalogues does
let job = null, shown = null;

export async function fromCalibre(el) {
  put(el, h`<div data-sopra="/scambio" class="testa"><div><h1>${t('Importa da Calibre')}</h1><p>${t('Libri, collane, tag, voti, colonne personali, copertine e file. La biblioteca di Calibre viene solo letta.')}</p></div></div>
    <form id="dove" class="riquadro">${field('cartella', t('Cartella della biblioteca di Calibre'), '', { help: t('La cartella che contiene il file metadata.db.'), attrs: 'required' })}<div class="azioni">${native ? h`<button type="button" class="b" id="scegli">${t('Scegli la cartella')}</button>` : ''}<button class="b p">${t('Leggi la biblioteca')}</button></div></form><div id="esito" class="sez" aria-live="polite"></div>`);
  const box = $('#esito', el), form = $('#dove', el);
  shown = { box, form }; el.dispose = () => { if (shown?.box === box) shown = null; };
  $('#scegli', el)?.addEventListener('click', async () => { try { const d = await chooseFolder(); if (d) { $('[name=cartella]', form).value = d; form.requestSubmit(); } } catch (x) { fail(x); } });
  form.onsubmit = async e => {
    e.preventDefault();
    const b = $('.p', form); b.disabled = true;
    put(box, h`<p class="attesa">${t('Lettura in corso…')}</p>`);
    try { found(await api('POST', '/import/calibre/look', { cartella: values(form).cartella.trim() })); } catch (x) { put(box, h`<p class="avviso male">${x.message}</p>`); }
    b.disabled = false;
  };
  const found = s => {
    const others = Object.entries(s.altri);
    put(box, h`<h2>${s.nome}</h2><br><ul class="cifre"><li><b>${count(s.libri)}</b>${t('libri')}</li><li><b>${count(s.nuovi)}</b>${t('nuovi')}</li><li><b>${count(s.libri - s.nuovi)}</b>${t('già presenti')}</li><li><b>${count(s.file)}</b>${t('file')}, ${weight(s.byte)}</li></ul>
      <p>${t('Nei libri già presenti vengono aggiunti solo i dati mancanti.')}</p>
      ${s.mancanti ? h`<p class="avviso">${t('File indicati da Calibre ma assenti dalla cartella: {n}.', { n: count(s.mancanti) })}</p>` : ''}${others.length ? h`<p class="avviso">${t('Formati non supportati, esclusi: {l}.', { l: others.map(([f, n]) => `${f} (${count(n)})`).join(', ') })}</p>` : ''}
      <form>${s.file ? h`<fieldset><legend>${t('File')}</legend>${[['copia', t('Copia i file nella biblioteca'), s.spazio ? t('Spazio necessario: {n}.', { n: weight(s.byte) }) : t('Spazio su disco insufficiente: servono {n}.', { n: weight(s.byte) })], ['collega', t('Lascia i file nella cartella di Calibre'), t('Se Calibre sposta o rinomina un file, il collegamento va aggiornato.')], ['no', t('Non importare i file'), '']].map(([k, l, d]) => h`<label class="check"><input type="radio" name="file" value="${k}" ${k === (s.spazio ? 'copia' : 'collega') ? h`checked` : ''} ${k === 'copia' && !s.spazio ? h`disabled` : ''}> <span><b>${l}</b>${d ? h`<br><small>${d}</small>` : ''}</span></label>`)}</fieldset>` : ''}
        ${s.colonne.length ? h`<fieldset><legend>${t('Colonne personali')}</legend><p>${t('Diventano campi personali.')}</p>${s.colonne.map(c => checkbox(`c${c.id}`, `${c.nome} (${t(KIND[c.tipo])})`, true))}</fieldset>` : ''}
        ${checkbox('completa', t('Completa i dati mancanti dai cataloghi'), false)}<br><button class="b p" ${s.libri ? '' : h`disabled`}>${t('Importa')}</button></form>`);
    $('form', box).onsubmit = e => {
      e.preventDefault();
      const v = values(e.target);
      bring({ s, body: { cartella: s.cartella, arrivo: s.arrivo, file: v.file ?? 'no', colonne: s.colonne.filter(c => v[`c${c.id}`]).map(c => c.id), da: 0 }, fill: v.completa, read: 0, sum: { nuovi: 0, completati: 0, uguali: 0, file: 0 }, ids: [], wrong: [] });
    };
  };
  const said = j => `${j.broken ? j.broken.message : j.end ? t('Importazione finita.') : t('Importazione ferma.')} ${t('Nuovi: {n}', { n: count(j.sum.nuovi) })}, ${t('completati: {n}', { n: count(j.sum.completati) })}, ${t('già a posto: {n}', { n: count(j.sum.uguali) })}, ${t('file aggiunti: {n}', { n: count(j.sum.file) })}.`;
  // both draw on the page that is on the screen now, which may not be the one the import began on
  const going = j => {
    shown.form.hidden = true;
    put(shown.box, h`<p role="status">${j.read ? t('Libri letti: {n} di {m}', { n: count(j.read), m: count(j.s.libri) }) : t('Importazione in corso…')}</p><progress max="${j.s.libri}" value="${j.read}" aria-label="${t('Importazione in corso…')}"></progress><br><button class="b" ${j.stop ? h`disabled` : ''}>${t('Ferma')}</button>`);
    $('button', shown.box).onclick = e => { j.stop = true; e.currentTarget.disabled = true; };
  };
  const ended = j => {
    shown.form.hidden = !j.end;
    put(shown.box, h`<p class="avviso ${j.broken ? 'male' : ''}">${said(j)} <a href="#/libri">${t('Vedi i libri')}</a></p>
      ${j.wrong.length ? h`<details class="avviso male"><summary>${t('Non importati: {n}', { n: count(j.wrong.length) })}</summary><ul>${j.wrong.slice(0, 200).map(x => h`<li>${x.titolo}: ${t(x.errore)}</li>`)}</ul></details>` : ''}${j.end ? '' : h`<button class="b p">${t('Riprendi')}</button>`}`);
    if (!j.end) return void ($('button', shown.box).onclick = () => bring(j));
    job = null;
    if (j.fill && j.ids.length) complete(j.ids, true).catch(fail);
  };
  /** Some books at a time; stopped or interrupted, it goes on from where it was. Leaving the page does not stop it. */
  async function bring(j) {
    job = j; Object.assign(j, { stop: false, broken: null, going: true });
    going(j);
    while (!j.end && !j.stop) {
      try {
        const r = await api('POST', '/import/calibre', j.body);
        for (const k in j.sum) j.sum[k] += r[k];
        j.ids.push(...r.ids); j.wrong.push(...r.errori); j.body.da = r.da; j.read += r.letti; j.end = r.finito;
        if (shown) { $('p', shown.box).textContent = t('Libri letti: {n} di {m}', { n: count(j.read), m: count(j.s.libri) }); $('progress', shown.box).value = j.read; }
      } catch (x) { j.broken = x; break; }
    }
    j.going = false;
    // away from its page it says how it ended wherever one is, and the page keeps the rest for when one comes back
    if (shown) ended(j); else if (!j.stop) toast(said(j), !!j.broken, [t('Apri la pagina'), () => go('/aggiungi/calibre')]);
  }
  if (job) job.going ? going(job) : ended(job);
}
