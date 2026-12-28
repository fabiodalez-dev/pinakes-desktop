// The libraries of others who gave a way in: searched together with this one, and asked for a loan.
import { $, $$, api, ask, copy, count, day, fail, field, get, h, icon, openLink, native, put, sure, t, toast, waitFocus } from './lib.js';
import { go, render } from './app.js';

const by = x => [x.autori, x.editore, x.anno].filter(Boolean).join(', ');

export async function friends(el, _m, q) {
  const { items } = await get('/friends'), text = (q.get('q') ?? '').trim();
  put(el, h`<div class="testa"><div><h1>${t('Biblioteche di amici')}</h1><p>${t('La ricerca riguarda insieme questa biblioteca e quelle aggiunte qui. Alle altre arrivano solo le parole cercate e le richieste di prestito.')}</p></div>
      <div class="azioni"><button type="button" class="b p" id="nuova">${icon('piu')}${t('Aggiungi una biblioteca')}</button></div></div>
    ${items.length ? h`<form class="barra" id="cerco" role="search"><label class="cerca">${icon('cerca')}<span class="sr">${t('Titolo, autore o ISBN')}</span><input type="search" name="q" value="${text}" placeholder="${t('Titolo, autore o ISBN')}"></label><button class="b p">${t('Cerca')}</button></form><div id="esito" aria-live="polite"></div>
      <section class="blocco"><h2>${t('Biblioteche aggiunte')}</h2><ul class="letti" id="amici">${items.map(f => h`<li><div><b>${f.nome}</b><p class="indirizzo">${f.indirizzo}</p><p>${f.tipo === 'pagina' ? t('Pagina pubblica: si cerca, e per un prestito si prepara un messaggio.') : f.manca ? t('Il collegamento non è su questo computer: va incollato di nuovo.') : t('Collegamento personale: si cerca e si chiede un prestito.')}</p></div>
        <div class="azioni">${f.tipo === 'collegamento' && !f.manca ? h`<button type="button" class="b" data-stato="${f.id}" aria-label="${t('Prestiti e richieste')}: ${f.nome}">${t('Prestiti e richieste')}</button>` : ''}<button type="button" class="b" data-togli="${f.id}" aria-label="${t('Togli')}: ${f.nome}">${t('Togli')}</button></div></li>`)}</ul></section>`
    : h`<section class="blocco"><h2>${t('Come si aggiunge')}</h2><p>${t('Con il collegamento personale: chi possiede l’altra biblioteca lo crea dalla scheda della persona, in Prestiti, con «La sua pagina». Funziona quando i due computer sono nella stessa rete e l’altra biblioteca è aperta.')}</p><br>
      <p>${t('Con l’indirizzo della pagina pubblica: funziona da ovunque, anche a computer spento, ma mostra i titoli del giorno in cui è stata scritta.')}</p></section>`}`);
  $('#nuova', el).onclick = () => ask({ title: t('Aggiungi una biblioteca'), ok: t('Aggiungi'), body: h`${field('indirizzo', t('Collegamento o indirizzo della pagina'), '', { ph: 'https://' })}${field('nome', t('Nome'), '', { attrs: 'maxlength="100"', help: t('Vuoto: viene usato quello della biblioteca.') })}`,
    submit: async v => { await api('POST', '/friends', v); toast(t('Biblioteca aggiunta.')); render(); } });
  // the same words again are a new search (the other library may have come back), and the field stays the place to write
  $('#cerco', el)?.addEventListener('submit', e => { e.preventDefault(); waitFocus('#cerco [name=q]'); go('/amici?q=' + encodeURIComponent(e.target.q.value.trim())); });
  $$('[data-togli]', el).forEach((b, i) => b.onclick = async () => { if (await sure(t('Togliere «{t}»?', { t: items[i].nome }), t('Non viene più cercata da qui. Per aggiungerla di nuovo serve il collegamento o l’indirizzo.'), t('Togli'))) { try { await api('DELETE', '/friends/' + b.dataset.togli); render(); } catch (x) { fail(x); } } });
  $$('[data-stato]', el).forEach(b => b.onclick = async () => { b.disabled = true; try { state(items.find(f => f.id == b.dataset.stato), await get('/friends/' + b.dataset.stato)); } catch (x) { fail(x); } b.disabled = false; });
  // the page is there at once: another library may take its time
  if (items.length && text) results($('#esito', el), text).catch(x => { put($('#esito', el), ''); fail(x); });
}

async function results(box, q) {
  put(box, h`<p class="attesa">${t('Ricerca in corso…')}</p>`);
  const [here, there] = await Promise.all([get('/books', { q, per: 10 }), get('/friends/search', { q })]);
  const group = (title, total, rows, none, shown) => h`<section class="blocco"><h2>${title}</h2>${none ? h`<p class="avviso">${none}</p>` : total ? h`<p>${t('Titoli: {n}.', { n: count(total) })}${total > shown ? ' ' + t('Mostrati i primi {n}.', { n: shown }) : ''}</p><ul class="letti">${rows}</ul>` : h`<p>${t('Nessun titolo trovato.')}</p>`}</section>`;
  put(box, h`${group(t('Questa biblioteca'), here.total, here.items.map(b => h`<li><div><a class="link" href="#/scheda/${b.id}">${b.titolo}</a><p>${b.autori.map(a => a.nome).join(', ')}</p></div>${b.is_desiderata ? h`<span>${t('Desiderato')}</span>` : ''}</li>`), '', here.items.length)}
    ${there.items.map((g, n) => group(g.amico.nome, g.total, g.items.map((x, i) => h`<li><div>${x.pagina ? h`<a class="link" href="${x.pagina}" target="_blank" rel="noopener">${x.titolo}</a>` : h`<b>${x.titolo}</b>`}<p>${by(x)}</p>${x.disponibile === false ? h`<p>${t('Non disponibile adesso')}</p>` : ''}</div>
      <button type="button" class="b" data-chiedi="${n}/${i}" aria-label="${t('Chiedi in prestito')}: ${x.titolo}">${t('Chiedi in prestito')}</button></li>`), g.errore && t(g.errore), g.items.length))}`);
  if (native) $$('a[target]', box).forEach(a => a.onclick = e => { e.preventDefault(); openLink(a.href).catch(fail); });
  $$('[data-chiedi]', box).forEach(b => b.onclick = () => {
    const [g, x] = (([n, i]) => [there.items[n], there.items[n].items[i]])(b.dataset.chiedi.split('/'));
    if (g.amico.tipo === 'pagina') return message(g.amico, x);
    ask({ title: t('Chiedi in prestito'), ok: t('Invia la richiesta'), body: h`<p>${t('La richiesta per «{t}» arriva a {p}, che risponde dalla sua biblioteca.', { t: x.titolo, p: g.amico.nome })}</p><br>${field('testo', t('Messaggio (facoltativo)'), '', { area: 1, attrs: 'maxlength="500"' })}`,
      submit: async v => { await api('POST', `/friends/${g.amico.id}/ask`, { libro: x.id, testo: v.testo }); toast(t('Richiesta inviata.')); b.disabled = true; } });
  });
}

function dialog(body) {
  const d = put(document.createElement('dialog'), body);
  d.setAttribute('aria-labelledby', 'da');
  document.body.append(d);
  $('[data-no]', d).onclick = () => d.close();
  d.onclose = () => d.remove();
  d.showModal();
  return d;
}
/** A page cannot receive anything: the words are ready, and the person sends them as they like. */
function message(f, x) {
  const d = dialog(h`<h2 id="da">${t('Chiedi in prestito')}</h2><p>${t('La pagina di {p} non riceve richieste: il messaggio va inviato con la posta o con un’app.', { p: f.nome })}</p><br>
    ${field('testo', t('Messaggio'), t('Ciao! Potresti prestarmi «{t}»? Grazie!', { t: x.titolo }), { area: 1 })}<div class="azioni"><button type="button" class="b" data-no>${t('Chiudi')}</button><button type="button" class="b p" data-copia>${icon('foglio')}${t('Copia')}</button></div>`);
  const a = $('textarea', d), p = document.createElement('p');
  p.hidden = true; d.append(p);
  $('[data-copia]', d).onclick = () => { p.textContent = a.value; p.hidden = false; copy(p, t('Copiato.')); p.hidden = true; };
}
const SAID = { aperta: 'In attesa di risposta', accolta: 'Accolta', rifiutata: 'Rifiutata' };
function state(f, s) {
  dialog(h`<h2 id="da">${f.nome}</h2><h3>${t('Prestiti in corso')}</h3>${s.prestiti.length ? h`<ul class="letti">${s.prestiti.map(x => h`<li><div><b>${x.titolo}</b><p>${x.autori}</p></div><span>${x.data_scadenza ? t('Da restituire entro il {d}', { d: day(x.data_scadenza) }) : ''}</span></li>`)}</ul>` : h`<p>${t('Nessun prestito in corso.')}</p>`}
    <br><h3>${t('Richieste')}</h3>${s.richieste.length ? h`<ul class="letti">${s.richieste.map(x => h`<li><div><b>${x.titolo}</b>${x.risposta ? h`<p>${x.risposta}</p>` : ''}</div><span>${t(SAID[x.stato] ?? '')}</span></li>`)}</ul>` : h`<p>${t('Nessuna richiesta.')}</p>`}
    <div class="azioni"><button type="button" class="b p" data-no>${t('Chiudi')}</button></div>`);
}
