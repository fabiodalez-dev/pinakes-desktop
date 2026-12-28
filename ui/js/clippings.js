// What was highlighted and noted on a Kindle or a Kobo: read from the reader or from its file, shown book by book, and only
// then written in the diary of who is reading. Nothing is matched without being shown, and what came in can be taken back.
import { $, $$, api, by, count, fail, get, h, icon, put, suggest, t, toast, undoWord } from './lib.js';
import { carry } from './digital.js';

const SURE = { gia: 'Già importato in questa scheda', isbn: 'Stesso ISBN', titolo_autore: 'Stesso titolo e autore', da_controllare: 'Da controllare: il titolo o l’autore non coincidono del tutto' };
const percent = p => new Intl.NumberFormat(document.documentElement.lang || 'it', { style: 'percent' }).format(p);
const named = b => [b.titolo, b.autore, b.anno_pubblicazione].filter(Boolean).join(' · ');

export async function fromReaders(el) {
  const { lettori } = await get('/import/clippings');
  if (!el.current()) return;
  put(el, h`<div data-sopra="/scambio" class="testa"><div><h1>${t('Evidenziazioni da Kindle o Kobo')}</h1><p>${t('Le evidenziazioni e le note prese sul lettore diventano citazioni del diario di lettura, con pagina, data e nota. Il file del lettore viene solo letto.')}</p></div></div>
    <div id="fonte">${lettori.length ? h`<div class="azioni">${lettori.map(r => h`<button type="button" class="b p" data-lettore="${r.id}">${icon('libri')}<span>${t('Leggi le evidenziazioni dal lettore collegato')} <span>· ${r.nome}</span></span></button>`)}</div>` : ''}
      <label class="carica"><input type="file" class="sr" accept=".txt,.sqlite"><b>${t('Scegli il file')}</b>${t('oppure trascinalo qui')}<small>${t('Kindle: «My Clippings.txt», nella cartella «documents». Kobo: «KoboReader.sqlite», nella cartella nascosta «.kobo».')}</small></label></div>
    <p role="status" id="leggo"></p><div id="esito" class="sez" aria-live="polite"></div>`);
  const box = $('#esito', el), from = $('#fonte', el), say = $('#leggo', el), door = $('.carica', el);
  // a file sent here waits to be imported: left alone, or with nothing new in it, it is thrown away
  let waits = null;
  const drop = () => { if (waits) api('DELETE', '/digital/arrivals/' + waits).catch(() => {}); waits = null; };
  el.dispose = drop;
  const wrong = x => put(box, h`<p class="avviso male">${x.message}</p>`);

  async function look(body) {
    drop(); from.hidden = true;
    put(box, h`<p class="attesa">${t('Lettura in corso…')}</p>`);
    try { const s = await api('POST', '/import/clippings/look', body); waits = s.fonte.arrivo ?? null; if (!s.totali.nuove) drop(); preview(s); } catch (x) { waits = null; wrong(x); from.hidden = false; }
  }
  async function take(f) {
    if (!f) return;
    try { look({ arrivo: await carry(f, p => { say.textContent = t('Lettura in corso: {n}', { n: f.name }) + (p ? ' ' + percent(p) : ''); }), nome: f.name }); } catch (x) { wrong(x); }
    say.textContent = '';
  }
  $('input[type=file]', el).onchange = e => { const f = e.target.files[0]; e.target.value = ''; take(f); };
  door.ondragover = e => { e.preventDefault(); door.classList.add('sopra'); };
  door.ondragleave = () => door.classList.remove('sopra');
  door.ondrop = e => { e.preventDefault(); door.classList.remove('sopra'); take(e.dataTransfer.files[0]); };
  $$('[data-lettore]', el).forEach(b => b.onclick = () => look({ lettore: b.dataset.lettore }));

  function preview(s) {
    const T = s.totali, alone = s.libri.filter(b => b.nuove && !b.scheda && !b.candidate.length);
    const notice = (n, text) => n ? h`<li>${text}</li>` : '';
    const row = (b, i) => {
      const list = [b.scheda, ...b.candidate].filter(Boolean), open = b.scheda ? b.scheda.id : 'salta';
      const state = b.scheda ? t(SURE[b.certezza]) : b.candidate.length ? t('Più schede possibili: scegli quella giusta') : t('Nessuna scheda trovata');
      return h`<li data-k="${b.chiave}"><div><b>${b.titolo}</b>${b.autore ? h`<br>${b.autore}` : ''}
        <br><small>${[t('Evidenziazioni: {n}', { n: count(b.evidenziazioni) }), b.note && t('Note: {n}', { n: count(b.note) }), t('Da importare: {n}', { n: count(b.nuove) }), b.presenti && t('Già presenti: {n}', { n: count(b.presenti) }), b.senza_data && t('Senza data leggibile: {n}', { n: count(b.senza_data) })].filter(Boolean).join(' · ')}</small>
        ${b.esempio ? h`<blockquote class="testo">${b.esempio}</blockquote>` : ''}</div>
        ${b.nuove ? h`<div class="dove"><label for="ev${i}">${t('Scheda')}</label><select id="ev${i}" data-scelta>${list.map(x => h`<option value="${x.id}" ${x.id === open ? h`selected` : ''}>${named(x)}</option>`)}<option value="nuova">${t('Nuova scheda con titolo e autore')}</option><option value="salta" ${open === 'salta' ? h`selected` : ''}>${t('Non importare')}</option></select>
          <small class="${b.scheda && b.certezza !== 'da_controllare' ? '' : 'attento'}">${state}</small>
          <span class="sugg"><input type="search" aria-label="${t('Cerca un’altra scheda')}: ${b.titolo}" placeholder="${t('Cerca un’altra scheda')}"></span></div>`
    : h`<div class="dove"><small>${t('Tutto già importato')}</small>${b.scheda ? h`<a class="link" href="#/libro/${b.scheda.id}">${b.scheda.titolo}</a>` : ''}</div>`}</li>`;
    };
    put(box, h`<h2>${s.nome}</h2><br><ul class="cifre"><li><b>${count(s.libri.length)}</b>${t('libri')}</li><li><b>${count(T.evidenziazioni)}</b>${t('evidenziazioni')}</li><li><b>${count(T.note)}</b>${t('note')}</li><li><b>${count(T.nuove)}</b>${t('da importare')}</li><li><b>${count(T.presenti)}</b>${t('già presenti')}</li></ul>
      ${T.senza_data || T.limite || T.doppie || T.segnalibri || T.illeggibili ? h`<ul class="avviso">${notice(T.senza_data, t('Date non riconosciute: {n}. Per queste viene usata la data di oggi.', { n: count(T.senza_data) }))}${notice(T.limite, t('Evidenziazioni che il lettore ha sostituito con un avviso sul limite dell’editore, escluse: {n}.', { n: count(T.limite) }))}${notice(T.doppie, t('Versioni precedenti di evidenziazioni poi corrette, escluse: {n}.', { n: count(T.doppie) }))}${notice(T.segnalibri, t('Segnalibri, non importati: {n}.', { n: count(T.segnalibri) }))}${notice(T.illeggibili, t('Voci non leggibili, escluse: {n}.', { n: count(T.illeggibili) }))}</ul>` : ''}
      ${T.nuove ? h`<form><div class="testa"><h3>${t('A quale scheda vanno')}</h3><div class="azioni">${alone.length ? h`<button type="button" class="b" id="tutte-nuove">${t('Nuova scheda per i libri senza scheda: {n}', { n: count(alone.length) })}</button>` : ''}</div></div>
        <ul class="righe evidenze">${s.libri.map(row)}</ul><div class="azioni"><button class="b p" id="importa">${t('Importa nel diario')}</button><button type="button" class="b" id="altro">${t('Scegli un altro file')}</button></div></form>`
    : h`<p class="avviso">${s.libri.length ? t('Non c’è niente di nuovo: tutte le evidenziazioni di questo file sono già nel diario.') : t('Nel file non ci sono evidenziazioni.')}</p><div class="azioni"><button type="button" class="b" id="altro">${t('Scegli un altro file')}</button></div>`}`);
    $('#altro', box).onclick = () => { drop(); put(box, ''); from.hidden = false; };
    const form = $('form', box);
    if (!form) return;
    const picks = () => $$('[data-k]', form).map(li => [li.dataset.k, $('[data-scelta]', li)?.value]).filter(([, v]) => v && v !== 'salta');
    const ready = () => { $('#importa', form).disabled = !picks().length; };
    form.onchange = ready; ready();
    // another record, looked for by title, author or code: it joins the choices of its row
    for (const li of $$('[data-k]', form)) {
      const find = $('.sugg input', li), pick = $('[data-scelta]', li);
      if (find) suggest(find, async q => q ? (await get('/books', { q, per: 12 })).items.map(x => ({ label: x.titolo, note: by(x), id: x.id })) : [], x => {
        if (![...pick.options].some(o => o.value === String(x.id))) pick.prepend(new Option([x.label, x.note].filter(Boolean).join(' · '), x.id));
        pick.value = x.id; find.value = ''; li.querySelector('small.attento')?.remove(); ready();
      });
    }
    $('#tutte-nuove', form)?.addEventListener('click', () => { for (const b of alone) $(`[data-k="${b.chiave}"] [data-scelta]`, form).value = 'nuova'; ready(); });
    form.onsubmit = async e => {
      e.preventDefault();
      const b = $('#importa', form); b.disabled = true;
      try {
        const r = await api('POST', '/import/clippings', { fonte: s.fonte, scelte: Object.fromEntries(picks().map(([k, v]) => [k, v === 'nuova' ? { nuova: true } : { scheda: +v }])) });
        waits = null; done(r);
      } catch (x) { fail(x); b.disabled = false; }
    };
  }

  function done(r) {
    const said = [t('Citazioni e note aggiunte al diario: {n}.', { n: count(r.aggiunte) }), r.presenti ? t('Già presenti: {n}.', { n: count(r.presenti) }) : '', r.schede ? t('Schede create: {n}.', { n: count(r.schede) }) : ''].filter(Boolean).join(' ');
    let undone = false;
    const undo = async () => {
      if (undone) return;
      undone = true;
      try {
        const u = await api('POST', '/import/clippings/undo', r.annulla);
        if (box.isConnected) put(box, h`<p class="avviso">${t('Importazione annullata. Voci tolte dal diario: {n}.', { n: count(u.tolte) })}</p>`);
        toast(t('Importazione annullata.'));
      } catch (x) { undone = false; fail(x); }
    };
    put(box, h`<p class="avviso">${said} <a href="#/catalogo/citazioni">${t('Vedi le citazioni')}</a></p>${r.aggiunte || r.schede ? h`<div class="azioni"><button type="button" class="b" id="annulla">${t('Annulla l’importazione')}</button></div>` : ''}`);
    from.hidden = false;
    if (!(r.aggiunte || r.schede)) return;
    $('#annulla', box).onclick = undo;
    toast(said, false, [undoWord(), undo]);
  }
}
