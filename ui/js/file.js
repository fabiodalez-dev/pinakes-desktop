// One digital file of an item: what it says of itself beside what the library says, and which of the two is right.
import { $, $$, api, get, h, put, save, sure, t, toast } from './lib.js';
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

export async function filePage(el, m) {
  const [, book, id] = m, b = await get('/books/' + book), f = b.digitali.find(x => x.id == id);
  if (!f) throw new Error(t('Elemento non trovato.'));
  const d = await get(`/digital/${id}/data`);
  put(el, h`<div data-sopra="/libro/${book}" class="testa"><div><h1>${f.nome}</h1><p><a href="#/libro/${book}">${b.titolo}</a><br>${line(f)}</p>${cannot(f) ? h`<p class="avviso">${cannot(f)}</p>` : ''}</div>${d.modificabile ? h`<div class="azioni"><a class="b" href="#/libro/${book}/file/${id}/modifica">${t('Modifica EPUB')}</a></div>` : ''}</div>
    ${d.originale ? h`<section class="sez" id="originale"><h2>${t('File originale')}</h2><p>${t('Il file è stato modificato qui. L’originale è conservato com’era.')}</p><div class="azioni"><button type="button" class="b" data-orig="POST">${t('Ripristina l’originale')}</button><button type="button" class="b" data-orig="DELETE">${t('Non conservare l’originale')}</button></div></section>` : ''}
    <section class="sez" id="confronto"><h2>${t('Dati nel file e nella scheda')}</h2>${differ(d)}
      <p><button type="button" class="link" id="opf">${t('Salva i dati della scheda in un file OPF')}</button><br><small>${t('Un file OPF si mette accanto al libro: Calibre e altri programmi lo leggono.')}</small></p></section>`);
  const again = () => filePage(el, m), sorry = e => toast(e.message, true);
  $('#opf', el).onclick = () => save(`/digital/${id}/opf`).catch(sorry);
  $$('[data-orig]', el).forEach(x => { x.onclick = async () => {
    const back = x.dataset.orig === 'POST';
    if (await sure(back ? t('Ripristinare il file originale?') : t('Non conservare più il file originale?'), back ? t('Le modifiche fatte al file vengono eliminate.') : t('Nella biblioteca resta solo il file modificato. Un originale collegato rimane nella sua cartella.'), back ? t('Ripristina') : t('Non conservare'))) api(x.dataset.orig, `/digital/${id}/original`).then(() => { toast(t('Salvato.')); return again(); }).catch(sorry);
  }; });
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
