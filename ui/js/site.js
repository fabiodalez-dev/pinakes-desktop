// The library as pages for whoever has the address: what goes in is chosen here, the pages are written in a folder.
import { $, api, checkbox, chooseFolder, count, fail, field, get, h, icon, native, openSite, put, showError, t, toast, values } from './lib.js';

export async function site(el) {
  const [s, { items: tags }] = await Promise.all([get('/site'), get('/tags')]), o = s.opzioni;
  put(el, h`<div class="testa"><div><h1>${t('La pagina pubblica')}</h1><p>${t('La biblioteca come sito di sole pagine, con ricerca e copertine, da mettere su qualunque spazio web. Il programma scrive i file in una cartella e non pubblica niente.')}</p></div></div>
    <form class="blocco" novalidate>
      <fieldset><legend>${t('Che cosa contiene')}</legend><p>${t('Titolo, autori, editore, anno, collana, genere, lingua, pagine e ISBN. Prezzi, prestiti, voti, note e persone non ci sono mai.')}</p>
        ${checkbox('copertine', t('Copertine'), o.copertine)}${checkbox('descrizioni', t('Descrizioni'), o.descrizioni)}${checkbox('posizioni', t('Stanza e scaffale'), o.posizioni)}${checkbox('desideri', t('Anche i desideri'), o.desideri)}
        <p>${t('Copertine e descrizioni possono essere protette dal diritto d’autore: chi pubblica la pagina ne risponde.')}</p></fieldset>
      <fieldset><legend>${t('Che cosa resta fuori')}</legend><p>${t('Un titolo alla volta: nella scheda, in Modifica, «Fuori dalla pagina pubblica». Titoli esclusi così: {n}.', { n: count(s.esclusi) })}</p>
        ${tags.length ? h`<p>${t('Oppure tutti quelli con questi tag:')}</p><div class="spunte">${tags.map(x => checkbox('tag_' + x.id, x.nome, o.tag.includes(x.id)))}</div>` : ''}
        <p>${t('Restano fuori anche i titoli nascosti a qualcuno di casa: {n}.', { n: count(s.nascosti) })}</p>${s.nascosti || o.nascosti ? checkbox('nascosti', t('Pubblica anche i titoli nascosti a qualcuno di casa'), o.nascosti) : ''}</fieldset>
      <fieldset><legend>${t('Come si presenta')}</legend>${field('testo', t('Testo in cima (facoltativo)'), o.testo, { area: 1, attrs: 'maxlength="2000"', help: t('Per esempio chi sei e come chiedere un libro in prestito. Lo legge chiunque apra la pagina.') })}
        ${checkbox('nascosta', t('Chiedi ai motori di ricerca di non mostrarla'), o.nascosta)}</fieldset>
      <fieldset><legend>${t('Dove')}</legend>${field('cartella', t('Cartella'), s.cartella, { help: t('Vuota, oppure quella dell’ultima volta: vengono riscritti solo i file cambiati.') })}${native ? h`<button type="button" class="b" id="scegli">${t('Scegli la cartella')}</button>` : ''}</fieldset>
      <p role="status" id="quanti"></p><br><div class="azioni"><button class="b p">${icon('file')}${t('Scrivi le pagine')}</button></div></form><section id="fatto" aria-live="polite"></section>`);
  const f = $('form', el);
  const said = x => { $('#quanti', el).textContent = t('Titoli nella pagina: {n} su {m}.', { n: count(x.titoli), m: count(x.totale) }); };
  const read = () => { const v = values(f); return { ...v, tag: tags.filter(x => v['tag_' + x.id]).map(x => x.id) }; };
  said(s);
  f.onchange = () => api('PUT', '/site', read()).then(said, fail);
  $('#scegli', el)?.addEventListener('click', async () => { try { const d = await chooseFolder(); if (d) f.cartella.value = d; } catch (x) { fail(x); } });
  f.onsubmit = async e => {
    e.preventDefault();
    const b = $('button.p', f); b.disabled = true;
    try {
      const r = await api('POST', '/site', read());
      put($('#fatto', el), h`<section class="blocco"><h2>${t('Pagine scritte')}</h2><p>${t('Titoli: {n}.', { n: count(r.titoli) })} ${t('File nuovi: {n}, cambiati: {m}, uguali: {k}, tolti: {x}.', { n: count(r.nuovi), m: count(r.aggiornati), k: count(r.uguali), x: count(r.tolti) })}</p><p class="indirizzo">${r.cartella}</p>
        <br><p>${t('Per vederle si apre index.html. Per pubblicarle si copia tutta la cartella nello spazio web scelto. A ogni modifica della biblioteca le pagine vanno scritte e copiate di nuovo.')}</p>${native ? h`<br><button type="button" class="b" id="guarda">${t('Apri la pagina')}</button>` : ''}</section>`);
      $('#guarda', el)?.addEventListener('click', () => openSite().catch(fail));
      toast(t('Pagine scritte'));
    } catch (x) { showError(f, x); }
    b.disabled = false;
  };
}
