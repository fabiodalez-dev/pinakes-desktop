// One digital file of an item: what it says of itself beside what the library says, and which of the two is right.
import { $, $$, api, ask, call, count, field, get, h, inside, native, put, save, sure, t, toast } from './lib.js';
import { cannot, line } from './digital.js';

const NAMES = () => ({ titolo: t('Titolo'), sottotitolo: t('Sottotitolo'), autori: t('Autori'), editori: t('Editori'), anno_pubblicazione: t('Anno di pubblicazione'), lingua: t('Lingua'), collana: t('Collana'), parole_chiave: t('Parole chiave'), isbn: 'ISBN', descrizione: t('Descrizione'), copertina: t('Copertina') });
const PARTS = () => ({ traduttore: t('Traduttore'), illustratore: t('Illustratore'), curatore: t('Curatore') });
const shown = v => Array.isArray(v) ? v.map(a => a.nome + (PARTS()[a.ruolo] ? ` (${PARTS()[a.ruolo].toLowerCase()})` : '')).join(', ') : v;
const value = (k, v) => k === 'copertina' ? v ? h`<img class="miniatura" src="${v}" alt="">` : h`<small>${t('Nessuna copertina')}</small>` : shown(v) ? h`<span class="testo">${shown(v)}</span>` : h`<small>${t('Non indicato')}</small>`;

/** The fields that differ, each with the two values and which one to keep. */
function differ(d) {
  const rows = [...d.campi, { campo: 'copertina', ...d.copertine, nel_file: !!d.copertine.biblioteca, nella_biblioteca: !!d.copertine.file }].filter(r => !r.uguale);
  if (!rows.length) return h`<p>${t('Il file e la scheda contengono gli stessi dati.')}</p>`;
  const one = (r, where, title, on) => { const inner = h`<b>${title}</b><br>${value(r.campo, r[where])}`; return on ? h`<label class="check"><input type="radio" name="${r.campo}" value="${where}"><span>${inner}</span></label>` : h`<div>${inner}</div>`; };
  return h`<p>${d.modificabile ? t('Per ogni dato diverso scegli il valore giusto: viene scritto dove manca.') : d.protetto ? t('Il file è protetto da DRM e non può essere modificato. I dati del file possono essere copiati nella scheda.') : t('Solo gli EPUB possono essere modificati. I dati del file possono essere copiati nella scheda.')}</p>
    <form id="dati" class="sez">${rows.map(r => h`<fieldset class="confronto"><legend>${NAMES()[r.campo]}</legend>${one(r, 'biblioteca', t('Nella scheda'), d.modificabile && r.nel_file)}${one(r, 'file', t('Nel file'), r.nella_biblioteca)}<label class="check"><input type="radio" name="${r.campo}" value="" checked><span>${t('Lascia diversi')}</span></label></fieldset>`)}
      <div class="azioni"><button class="b p">${t('Applica')}</button>${d.modificabile ? h`<button type="button" class="b" data-tutti="biblioteca">${t('Scegli tutti i dati della scheda')}</button>` : ''}<button type="button" class="b" data-tutti="file">${t('Scegli tutti i dati del file')}</button></div></form>`;
}

/** The tools of another program: what it does, or how to have it. */
function calibre(f, d, c) {
  const epub = f.formato === 'epub', into = c.formati.filter(k => k !== f.formato);
  if (f.protetto) return '';
  if (!c.trovato) return h`<section class="sez" id="calibre"><h2>${t('Converti e modifica con Calibre')}</h2><p>${t('Calibre non è stato trovato su questo computer. È un programma gratuito: dopo averlo installato, qui si può convertire il file in un altro formato e aprire un EPUB nel suo editor.')}</p><div class="azioni"><button type="button" class="b" id="dove">${t('Indica dove si trova Calibre')}</button></div></section>`;
  return h`<section class="sez" id="calibre"><h2>${t('Converti con Calibre')}</h2><p>${t('Il nuovo file si aggiunge alla scheda. Quello di partenza resta com’è.')}</p>
      <form class="griglia" id="converti">${field('formato', t('Formato'), into[0], { options: into.map(k => [k, k.toUpperCase()]) })}<div class="azioni"><button class="b">${t('Converti')}</button><button type="button" class="b" id="ferma" hidden>${t('Interrompi')}</button></div></form><p role="status" id="quanto"></p></section>
    <section class="sez" id="editor">${epub && c.editor ? h`<h2>${t('Editor di Calibre')}</h2>${d.in_modifica ? h`<p>${t('Una copia del file è aperta nell’editor. Dopo averla salvata in Calibre, riporta qui le modifiche: l’originale viene conservato.')}</p><div class="azioni"><button type="button" class="b p" data-ed="PUT">${t('Riporta le modifiche')}</button><button type="button" class="b" data-ed="POST">${t('Apri di nuovo')}</button><button type="button" class="b" data-ed="DELETE">${t('Scarta la copia')}</button></div>` : h`<p>${t('Calibre lavora su una copia: il file della biblioteca cambia solo quando riporti qui le modifiche.')}</p><div class="azioni"><button type="button" class="b" data-ed="POST">${t('Apri nell’editor di Calibre')}</button></div>`}` : ''}
      <p><small>${t('Calibre si trova in: {p}', { p: c.percorso })}</small> <button type="button" class="link" id="dove">${t('Indica un’altra posizione')}</button></p></section>`;
}
function wireCalibre(el, id, f, again, sorry) {
  $('#dove', el)?.addEventListener('click', async () => {
    const set = percorso => api('PUT', '/program', { percorso }).then(again);
    try {
      if (!native || !/Mac/.test(navigator.platform)) return void await ask({ title: t('Dove si trova Calibre'), body: field('percorso', t('Cartella di Calibre'), '', { help: t('La cartella che contiene il programma ebook-convert.') }), submit: v => set(v.percorso) });
      const [p] = await call('choose_files', { kinds: ['app'] }); if (p) await set(p);
    } catch (e) { sorry(e); }
  });
  $$('[data-ed]', el).forEach(b => { b.onclick = async () => {
    const m = b.dataset.ed;
    if (m === 'DELETE' && !await sure(t('Scartare la copia?'), t('Le modifiche fatte in Calibre vengono eliminate.'), t('Scarta'))) return;
    b.disabled = true;
    try { await api(m, `/digital/${id}/editor`); if (m === 'PUT') toast(t('Salvato.')); await again(); } catch (e) { sorry(e); b.disabled = false; }
  }; });
  const form = $('#converti', el), say = $('#quanto', el);
  if (!form) return;
  const go = $('button', form), stop = $('#ferma', form);
  // also when the page is opened again while it works
  const follow = async () => {
    for (;;) {
      const { lavoro: w } = await get('/program');
      if (!el.isConnected) return false;
      if (!w) return true;
      go.disabled = true; stop.hidden = w.id != id;
      say.textContent = w.id == id ? t('Conversione in {k}: {n}%', { k: w.formato.toUpperCase(), n: count(w.percento) }) : t('Un’altra conversione è in corso.');
      await new Promise(ok => setTimeout(ok, 700));
    }
  };
  stop.onclick = () => api('DELETE', `/digital/${id}/convert`).catch(sorry);
  form.onsubmit = async e => {
    e.preventDefault(); go.disabled = true; say.textContent = t('Conversione in corso…');
    const job = api('POST', `/digital/${id}/convert`, { formato: form.formato.value });
    setTimeout(() => follow().catch(() => {}), 300);
    try { const n = await job; toast(t('Aggiunto alla scheda: {n}', { n: n.nome })); if (el.isConnected) location.hash = `#/libro/${f.libro_id}`; } catch (x) { sorry(x); if (el.isConnected) again().catch(sorry); }
  };
  setTimeout(() => follow().then(over => { if (over && go.disabled) return again(); }).catch(() => {}));
}

export async function filePage(el, m) {
  const [, book, id] = m, b = await get('/books/' + book), f = b.digitali.find(x => x.id == id);
  if (!f) throw new Error(t('Elemento non trovato.'));
  const [d, c] = await Promise.all([get(`/digital/${id}/data`), inside.is || f.ascolto ? null : get('/program')]);
  put(el, h`<div data-sopra="/libro/${book}" class="testa"><div><h1>${f.nome}</h1><p><a href="#/libro/${book}">${b.titolo}</a><br>${line(f)}</p>${cannot(f) ? h`<p class="avviso">${cannot(f)}</p>` : ''}</div>${d.modificabile ? h`<div class="azioni"><a class="b" href="#/libro/${book}/file/${id}/modifica">${t('Modifica EPUB')}</a></div>` : ''}</div>
    ${d.originale ? h`<section class="sez" id="originale"><h2>${t('File originale')}</h2><p>${t('Il file è stato modificato qui. L’originale è conservato com’era.')}</p><div class="azioni"><button type="button" class="b" data-orig="POST">${t('Ripristina l’originale')}</button><button type="button" class="b" data-orig="DELETE">${t('Non conservare l’originale')}</button></div></section>` : ''}
    <section class="sez" id="confronto"><h2>${t('Dati nel file e nella scheda')}</h2>${differ(d)}
      <p><button type="button" class="link" id="opf">${t('Salva i dati della scheda in un file OPF')}</button><br><small>${t('Un file OPF si mette accanto al libro: Calibre e altri programmi lo leggono.')}</small></p></section>${c ? calibre(f, d, c) : ''}`);
  const again = () => filePage(el, m), sorry = e => toast(e.message, true);
  $('#opf', el).onclick = () => save(`/digital/${id}/opf`).catch(sorry);
  $$('[data-orig]', el).forEach(x => { x.onclick = async () => {
    const back = x.dataset.orig === 'POST';
    if (await sure(back ? t('Ripristinare il file originale?') : t('Non conservare più il file originale?'), back ? t('Le modifiche fatte al file vengono eliminate.') : t('Nella biblioteca resta solo il file modificato. Un originale collegato rimane nella sua cartella.'), back ? t('Ripristina') : t('Non conservare'))) api(x.dataset.orig, `/digital/${id}/original`).then(() => { toast(t('Salvato.')); return again(); }).catch(sorry);
  }; });
  if (c) wireCalibre(el, id, f, again, sorry);
  const form = $('#dati', el);
  if (!form) return;
  $$('[data-tutti]', form).forEach(x => { x.onclick = () => $$(`input[value=${x.dataset.tutti}]`, form).forEach(i => { i.checked = true; }); });
  form.onsubmit = async e => {
    e.preventDefault();
    const pick = v => $$(`input[value=${v}]:checked`, form).map(i => i.name), nel_file = pick('biblioteca'), nella_biblioteca = pick('file');
    if (!nel_file.length && !nella_biblioteca.length) return void toast(t('Scegli almeno un dato.'));
    const go = $('.p', form); go.disabled = true;
    try { await api('POST', `/digital/${id}/data`, { nel_file, nella_biblioteca }); toast(t('Salvato.')); await again(); } catch (x) { sorry(x); go.disabled = false; }
  };
}
