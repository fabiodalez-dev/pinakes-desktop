// The copies of the library: which of them read back, the passphrase of the sealed ones, and what the first page says of them.
import { $, $$, api, ask, backup, checkbox, chooseFolder, count, day, fail, field, get, h, locale, moment, native, plural, put, restoreFrom, sure, t, toast, today } from './lib.js';
import { weight } from './digital.js';
import { render, restart } from './app.js';

/** Why the program made a copy by itself. */
const WHY = { giornaliera: 'Prima modifica del giorno', importazione: 'Importazione', modifica: 'Modifica di più libri', unione: 'Unione', eliminazione: 'Eliminazione', cestino: 'Cestino svuotato', ripristino: 'Ripristino', trasloco: 'Trasloco chiuso', aggiornamento: 'Aggiornamento del programma', verifica: 'Verifica non riuscita' };
/** What is counted in a copy, in the words of the page. */
const HOLDS = { libri: 'Libri', autori: 'Autori', editori: 'Editori', collane: 'Collane', posizioni: 'Scaffali', raccolte: 'Raccolte', letture: 'Letture', appunti: 'Note e citazioni', prestiti: 'Prestiti', persone: 'Persone', foto: 'Foto', archivio_unita: 'Carte d’archivio' };
/** A passphrase shorter than this is not taken: the library refuses it too. */
const SHORTEST = 8;

const titles = n => plural(n, '{n} titolo', '{n} titoli');
/** A moment of today or of yesterday is said as one says it. */
const when = s => {
  const d = new Date(s), days = Math.round((new Date(today() + 'T12:00') - new Date(s.slice(0, 10) + 'T12:00')) / 864e5);
  const hour = d.toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' });
  return days === 0 ? t('oggi {h}', { h: hour }) : days === 1 ? t('ieri {h}', { h: hour }) : day(s);
};

/** What the verifications found, in one line: for the first page and for the page of the copies. Nothing when there is nothing to say. */
const told = (state, id) => {
  const last = state.ultima, open = h`<a href="#/scambio?s=copie">${t('Apri le copie')}</a>`;
  if (state.stato === 'fallita') return h`<p class="avviso male" id="${id}">${t(state.avviso)}${state.errore ? ' ' + t(state.errore) : ''} ${id === 'copie-stato' ? open : ''}</p>`;
  if (state.stato === 'vecchia') return h`<p class="avviso" id="${id}">${t('L’ultima copia verificata è del {d}. Giorni trascorsi: {n}.', { d: day(last.fatta), n: count(state.giorni) })} ${id === 'copie-stato' ? open : ''}</p>`;
  if (state.stato !== 'ok') return '';
  return h`<p class="nota" id="${id}"><a class="stato letto" style="min-block-size:24px" href="#/scambio?s=copie">${t('Ultima copia: {d} · verificata', { d: when(last.fatta) })}</a></p>`;
};

let asked = false;
/** The line of the first page. When the last good copy is old, or the last one failed, or none was verified yet, a copy is first made and verified: only what stays wrong after that is said. */
export async function line() {
  try {
    let state = await get('/copies/health');
    if (state.stato !== 'ok' && !asked) {
      const done = await api('POST', '/copies/verify', {}).catch(() => null);
      // a library with nothing in it has no copy to make: it is asked again when there is something
      asked = !done || !!done.nome;
      // whether it went well or not, what is said is what the library knows after it
      state = done?.salute ?? await get('/copies/health');
    }
    return told(state, 'copie-stato');
  } catch { return ''; }
}

/** Beside a copy: when it was read back, or what failed. */
const said = v => !v ? h`<span class="stato">${t('Non ancora verificata')}</span>`
  : v.ok ? h`<span class="stato letto">${t('Verificata il {d}', { d: day(v.quando) })}</span>` : h`<span class="stato scaduto">${t(v.errore)}</span>`;

/** A dialog that only says, and is closed. */
function say(title, body) {
  return new Promise(done => {
    const d = put(document.createElement('dialog'), h`<h2 id="dt">${title}</h2>${body}<div class="azioni"><button type="button" class="b p">${t('Chiudi')}</button></div>`);
    d.setAttribute('aria-labelledby', 'dt');
    d.id = 'esito';
    document.body.append(d);
    $('.azioni .b', d).onclick = () => d.close();
    d.addEventListener('close', () => { d.remove(); done(); });
    d.showModal();
  });
}

/** In plain words what a verification did and what it found. `again`: a bad copy was made anew, or could not be. */
function outcome(title, v, again = {}) {
  const n = v.conteggi ?? {}, more = Object.keys(n).filter(k => n[k] && HOLDS[k]);
  const read = v.voci ? h`<li>${t('Il file è stato letto fino in fondo: {n} file, {p}.', { n: count(v.voci), p: weight(v.byte) })}</li>` : '';
  const steps = v.ok ? h`<ul>${v.cifrata ? h`<li>${t('La copia è cifrata: è stata aperta con la sua parola.')}</li>` : ''}${read}
      <li>${t('La biblioteca al suo interno è stata aperta su un file di prova, come in un ripristino, e ha superato il controllo di integrità.')}</li>
      ${v.aggiornata ? h`<li>${t('Era di una versione precedente del programma: è stata aggiornata senza errori.')}</li>` : ''}
      ${v.voci ? h`<li>${t('Immagini trovate: {n}.', { n: count(v.immagini) })}${v.digitali ? ' ' + t('File da leggere e ascoltare: {n}.', { n: count(v.digitali) }) : ''}</li>` : ''}
      <li>${t('La biblioteca in uso non è stata toccata.')}</li></ul>`
    : h`<p class="avviso male">${t(v.errore)}${v.mancanti ? ` (${count(v.mancanti)})` : ''} ${t('Questa copia non va usata per un ripristino.')}</p>`;
  const notes = h`${v.immagini_assenti ? h`<p class="avviso">${t('Immagini che la biblioteca nomina ma non ha più, assenti anche dalla copia: {n}.', { n: count(v.immagini_assenti) })}</p>` : ''}
    ${v.digitali_accanto ? h`<p>${t('File da leggere e ascoltare nella cartella «digitali» accanto alla copia: {n}.', { n: count(v.digitali_accanto) })}</p>` : ''}
    ${v.digitali_fuori ? h`<p class="avviso">${t('File da leggere e ascoltare assenti dalla copia: {n}.', { n: count(v.digitali_fuori) })}</p>` : ''}`;
  const made = again.rifatta ? h`<p class="avviso">${t('Ne è stata fatta subito una nuova, che si rilegge.')}</p>` : again.non_rifatta ? h`<p class="avviso male">${t('Non è stato possibile farne una nuova.')} ${t(again.non_rifatta)}</p>` : '';
  return say(title, h`${steps}${more.length ? h`<h3>${t('Che cosa contiene')}</h3><ul>${more.map(k => h`<li>${t(HOLDS[k])}: ${count(n[k])}</li>`)}</ul>` : ''}${notes}${made}`);
}

/** How strong a passphrase is, said soberly: its length counts more than its symbols. */
const strength = w => {
  const n = [...w].length, kinds = new Set(w).size;
  return n < SHORTEST ? ['scaduto', t('La parola deve avere almeno 8 caratteri.')] : n < 12 || kinds < 6 ? ['fuori', t('Debole: si indovina con pochi tentativi.')]
    : n < 20 ? ['', t('Discreta. Più lunga regge meglio.')] : ['letto', t('Buona.')];
};
/** Asks twice for a passphrase to seal copies with. Resolves to it, or to null. `more`: what else there is to know. */
function chooseWord(more = '') {
  return ask({
    title: t('Proteggi con una parola'),
    body: h`<p>${t('La copia viene cifrata: si apre solo con questa parola. Quattro o cinque parole a caso sono meglio di una parola con simboli.')}</p>${more}
      ${field('parola', t('Parola'), '', { type: 'password', attrs: 'autocomplete="new-password" required' })}<p class="nota" id="forza" aria-live="polite"></p>
      ${field('ancora', t('Ripeti la parola'), '', { type: 'password', attrs: 'autocomplete="new-password" required' })}
      <p class="avviso">${t('Senza questa parola la copia non si apre, e nessuno può recuperarla: nemmeno chi ha scritto il programma. Conservala in un posto sicuro.')}</p>`,
    ready: d => { $('[name=parola]', d).oninput = e => { const [c, s] = strength(e.target.value); put($('#forza', d), e.target.value ? h`<span class="stato ${c}">${s}</span>` : ''); }; },
    submit: v => {
      if ([...v.parola].length < SHORTEST) throw new Error(t('La parola deve avere almeno 8 caratteri.'));
      if (v.parola !== v.ancora) throw new Error(t('Le due parole non coincidono.'));
      return v.parola;
    },
  });
}
/** Runs `run`, and when the copy says it is sealed asks for its passphrase and runs again, until it opens or the person gives up (null). */
async function opened(run) {
  try { return await run(); } catch (e) {
    if (!e.data?.parola) throw e;
    return ask({ title: t('Copia cifrata'), ok: t('Apri'), body: h`<p>${e.message}</p>${field('parola', t('Parola'), '', { type: 'password', attrs: 'autocomplete="off" required' })}`, submit: v => run(v.parola) });
  }
}

/** The box of the copy saved by hand. `own`: the files to read and listen to. */
export function box(s, own, { mano }) {
  const withFiles = own.file ? checkbox('digitali', t('Includi i file da leggere e ascoltare: {n}, {p}', { n: count(own.file), p: weight(own.byte) }), s.copia_digitali !== 'no') : '';
  return h`<div class="riquadro" id="sicurezza"><h2>${t('Copia di sicurezza')}</h2><p>${t('Un solo file con libri, copertine e prestiti. Tienilo su un altro disco.')} ${s.ultimo_backup ? t('Ultima copia: {d}', { d: day(s.ultimo_backup) }) : t('Non ne hai ancora fatta una.')}</p>
    ${mano ? h`<p id="mano">${mano.ok ? h`<span class="stato letto">${t('L’ultima copia salvata è stata riletta dal disco: {n}.', { n: titles(mano.conteggi.libri) })}</span>` : h`<span class="stato scaduto">${t(mano.errore)}</span>`}</p>` : ''}
    ${withFiles}${own.collegati ? h`<p>${t('File collegati, non inclusi nella copia: {n}.', { n: count(own.collegati) })}</p>` : ''}${checkbox('proteggi', t('Proteggi con una parola'), false)}
    <div class="azioni"><button class="b p" id="bk">${t('Salva una copia')}</button>${native ? h`<button class="b" id="rip">${t('Ripristina una copia')}</button><button class="b" id="prova">${t('Prova di ripristino')}</button>`
    : h`<label class="b" id="rip"><input type="file" class="sr" accept=".zip,.age">${t('Ripristina una copia')}</label><label class="b" id="prova"><input type="file" class="sr" accept=".zip,.age">${t('Prova di ripristino')}</label>`}</div></div>`;
}

/** A copy in its table. `what`: why it was made, or the name of its file. `n`: how many titles it holds. Only a copy beside the library is put back from here. */
const row = (c, i, what, n) => h`<tr ${i > 4 ? h`hidden` : ''}><td style="white-space:nowrap">${moment(c.quando)}</td><td>${what}</td><td class="num">${n}</td><td>${said(c.verifica)}</td>
  <td><div class="azioni" style="justify-content:flex-end"><button class="b" data-verifica="${c.nome}" aria-label="${t('Verifica la copia del {d}', { d: moment(c.quando) })}">${t('Verifica')}</button>${c.motivo ? h`<button class="b" data-copia="${c.nome}" aria-label="${t('Ripristina la copia del {d}', { d: moment(c.quando) })}">${t('Ripristina')}</button>` : ''}</div></td></tr>`;

/** The copies the program makes by itself, beside the library and every week in another folder. */
export function section(s, own, { items, esterne, raggiungibile, cifrate, salute }) {
  return h`<section class="sez" id="copie-sez"><h2>${t('Copie automatiche')}</h2><p>${t('Una copia viene creata prima della prima modifica di ogni giorno e prima di importare, unire, eliminare o modificare più libri insieme.')} ${t('Ogni copia viene riletta appena fatta, come in un ripristino.')}</p>${salute.stato === 'ok' ? '' : told(salute, 'copie-salute')}<br>
    ${items.length ? h`<div class="tabw"><table class="tab" id="copie"><thead><tr><th>${t('Quando')}</th><th>${t('Prima di che cosa')}</th><th class="num">${t('Libri')}</th><th>${t('Verifica')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>${items.map((c, i) => row(c, i, t(WHY[c.motivo] ?? c.motivo), c.libri == null ? t('non si legge') : count(c.libri)))}</tbody></table></div>${items.length > 5 ? h`<p id="resto"><button class="link" id="altre">${t('Mostra tutte: {n}', { n: items.length })}</button></p>` : ''}` : h`<p>${t('Nessuna copia presente. La prima viene creata alla prima modifica.')}</p>`}<br>
    <div class="riquadro" id="settimana"><h3>${t('Ogni settimana in un’altra cartella')}</h3><p style="overflow-wrap:anywhere">${s.cartella_copie ? h`${t('Salvataggio della copia completa in {d}.', { d: s.cartella_copie })} ${s.ultima_copia_esterna ? t('Ultima copia: {d}', { d: day(s.ultima_copia_esterna) }) : t('Non ne hai ancora fatta una.')}` : t('Scegli un disco esterno o una cartella sincronizzata. La copia completa, copertine comprese, viene salvata lì; restano disponibili le ultime quattro. Chi ha accesso alla cartella può leggere la biblioteca.')}</p>
      ${s.cartella_copie && !raggiungibile ? h`<p class="avviso male">${t('La cartella delle copie non è raggiungibile.')}</p>` : ''}
      ${s.cartella_copie && own.file ? h`<p>${s.copia_digitali === 'no' ? t('I file da leggere e ascoltare sono esclusi, come nella copia di sicurezza.') : cifrate ? t('Con le copie cifrate i file da leggere e ascoltare entrano in ogni copia, e non una sola volta nella cartella «digitali»: {p} ogni settimana.', { p: weight(own.byte) }) : t('I file da leggere e ascoltare vengono salvati una sola volta nella cartella «digitali», accanto alle copie. La cartella serve per il ripristino.')}</p>` : ''}
      ${esterne.length ? h`<div class="tabw"><table class="tab" id="esterne"><thead><tr><th>${t('Quando')}</th><th>${t('File')}</th><th class="num">${t('Libri')}</th><th>${t('Verifica')}</th><th><span class="sr">${t('Azioni')}</span></th></tr></thead><tbody>${esterne.map(c => row(c, 0, h`<span style="white-space:nowrap">${c.nome}</span>${c.cifrata ? h` <span class="stato">${t('cifrata')}</span>` : ''}`, c.verifica?.ok ? count(c.verifica.conteggi.libri) : ''))}</tbody></table></div>` : ''}
      ${s.cartella_copie ? h`<p id="cifra">${cifrate ? t('Le copie in questa cartella vengono cifrate.') + ' ' + t('La parola resta su questo computer: protegge da chi legge la cartella, non da chi usa questo computer.') : t('Le copie in questa cartella sono in chiaro: chi la legge, legge la biblioteca.')} ${t('Il file della biblioteca su questo computer non è cifrato.')}</p>` : ''}
      <div class="azioni"><button class="b" id="dove">${s.cartella_copie ? t('Cambia cartella') : t('Scegli la cartella')}</button>${s.cartella_copie ? h`<button class="b" id="ora">${t('Fai una copia adesso')}</button>${cifrate ? h`<button class="b" id="parola">${t('Cambia la parola')}</button><button class="link" id="chiaro">${t('Non cifrarle più')}</button>` : h`<button class="b" id="parola">${t('Cifra le copie')}</button>`}<button class="link" id="basta">${t('Non farla più')}</button>` : ''}</div></div></section>`;
}

/** What the buttons of the two do. `q`: what the address asks, to arrive at the copies from the first page. */
export function wire(el, s, own, q) {
  $('[name=digitali]', el)?.addEventListener('change', async e => { try { await api('PUT', '/settings', { copia_digitali: e.target.checked ? 'si' : 'no' }); render(); } catch (x) { fail(x); } });
  $('#bk', el).onclick = async () => {
    try {
      const word = $('[name=proteggi]', el).checked ? await chooseWord() : undefined;
      if (word === null) return;
      if (await backup(own.file && s.copia_digitali !== 'no', word)) { await api('PUT', '/settings', { ultimo_backup: today() }); toast(t('Copia salvata.')); render(); }
    } catch (e) { fail(e); }
  };
  const back = async run => { try { const r = await opened(run); if (!r) return; toast(t('Biblioteca ripristinata. Libri: {n}', { n: count(r.libri) }) + (r.digitali_mancanti ? ' ' + t('File da leggere e ascoltare assenti dalla copia: {n}.', { n: count(r.digitali_mancanti) }) : '')); await restart(); } catch (x) { fail(x); } };
  const agree = () => sure(t('Ripristinare questa copia?'), t('Sostituisce tutta la biblioteca attuale. Prima del ripristino viene creata una copia, disponibile tra quelle automatiche.'), t('Ripristina'));
  const trial = async run => { try { const v = await opened(run); if (v) await outcome(t('Prova di ripristino'), v); } catch (x) { fail(x); } };
  if (native) {
    $('#rip', el).onclick = async () => { if (await agree()) await back(parola => restoreFrom(null, parola ? { parola } : {})); };
    $('#prova', el).onclick = () => trial(parola => restoreFrom(null, { prova: true, ...(parola ? { parola } : {}) }));
  } else {
    $('#rip input', el).onchange = async e => { const f = e.target.files[0]; e.target.value = ''; if (f && await agree()) await back(parola => restoreFrom(f, parola ? { parola } : {})); };
    $('#prova input', el).onchange = e => { const f = e.target.files[0]; e.target.value = ''; if (f) trial(parola => restoreFrom(f, { prova: true, ...(parola ? { parola } : {}) })); };
  }
  $$('[data-copia]', el).forEach(b => b.onclick = async () => { if (await agree()) await back(() => api('POST', '/copies/restore', { nome: b.dataset.copia })); });
  $$('[data-verifica]', el).forEach(b => b.onclick = async () => {
    b.disabled = true;
    try {
      const r = await opened(parola => api('POST', '/copies/verify', { nome: b.dataset.verifica, parola }));
      if (r) { await outcome(t('Verifica della copia'), r.esito, r); render(); }
    } catch (x) { fail(x); }
    b.disabled = false;
  });
  $('#altre', el)?.addEventListener('click', () => { $$('#copie tr[hidden]', el).forEach(r => { r.hidden = false; }); $('#resto', el).hidden = true; });
  const folder = async cartella_copie => { await api('PUT', '/settings', { cartella_copie }); if (cartella_copie) await api('POST', '/copies/external', { ora: true }); toast(cartella_copie ? t('Copia salvata.') : t('Salvato.')); render(); };
  $('#dove', el).onclick = async () => {
    try {
      if (!native) return void await ask({ title: t('Scegli la cartella'), body: field('cartella_copie', t('Cartella'), s.cartella_copie), submit: v => folder(v.cartella_copie) });
      const d = await chooseFolder(); if (d) await folder(d);
    } catch (x) { fail(x); }
  };
  $('#ora', el)?.addEventListener('click', async e => { e.currentTarget.disabled = true; try { await api('POST', '/copies/external', { ora: true }); toast(t('Copia salvata.')); } catch (x) { fail(x); } render(); });
  $('#basta', el)?.addEventListener('click', () => folder('').catch(fail));
  $('#parola', el)?.addEventListener('click', async () => {
    try {
      const word = await chooseWord(h`<p>${t('La parola resta su questo computer: protegge da chi legge la cartella, non da chi usa questo computer.')} ${t('Le copie già scritte restano come sono.')}</p>`);
      if (!word) return;
      await api('PUT', '/copies/secret', { parola: word });
      await api('POST', '/copies/external', { ora: true });
      toast(t('Copia salvata.')); render();
    } catch (x) { fail(x); render(); }
  });
  $('#chiaro', el)?.addEventListener('click', async () => { try { await api('PUT', '/copies/secret', { parola: '' }); toast(t('Salvato.')); render(); } catch (x) { fail(x); } });
  if (q?.get('s') === 'copie') $('#copie-sez', el)?.scrollIntoView();
}
