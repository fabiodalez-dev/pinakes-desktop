// The lock of the window: the screen that asks for the password, the minutes after which the window shuts itself, and its
// section of the settings. It is the library that is shut (core/src/lock.rs): every answer is 423 until the password opens it,
// and here is only what the person sees of that. While the screen is up it is a modal dialog over a page whose other parts are
// not drawn at all; the title and the address say nothing, and no key of the program answers.
import { $, api, ask, checkbox, fail, field, frameTheme, get, h, icon, inside, LANGS, plural, put, setLocale, t, toast } from './lib.js';
import { command } from './palette.js';

const LOOKS = 'pinakes-aspetto', MOVED = 'pinakes-attivo';
let state = { impostato: false, dopo: 0 }, showing = null, last = Date.now(), told = 0, watch = 0;

/** The screen of the lock is up: nothing is drawn behind it. */
export const locked = () => !!showing;

// ---- the minutes without anybody at the window -------------------------------------
/** Somebody is here. The other windows of the program are told, every few seconds: the small one must not shut the large one while it is used. */
function moved() {
  last = Date.now();
  if (last - told < 5000) return;
  told = last;
  try { localStorage.setItem(MOVED, String(last)); } catch { /* a window that keeps nothing counts for itself */ }
}
function idle() {
  if (showing || !state.impostato || !state.dopo) return;
  let other = 0;
  try { other = +localStorage.getItem(MOVED) || 0; } catch { /* as above */ }
  if (Date.now() - Math.max(last, Math.min(other, Date.now())) >= state.dopo * 60_000) lockNow().catch(() => {});
}
for (const e of ['keydown', 'pointerdown', 'pointermove', 'wheel', 'touchstart']) addEventListener(e, moved, { capture: true, passive: true });
// a computer that slept counted nothing meanwhile: the minutes are looked at again as soon as somebody is back
document.addEventListener('visibilitychange', idle);
addEventListener('focus', idle);
/** What the library says of its lock, kept for the count and for «Blocca ora». */
function keep(l) {
  state = { impostato: !!l.impostato, dopo: +l.dopo || 0 };
  clearInterval(watch);
  if (state.impostato && state.dopo) { moved(); watch = setInterval(idle, 5000); }
}

// ---- the screen ---------------------------------------------------------------------
const address = x => history.replaceState(history.state, '', x || location.pathname + location.search);
/** `cold`: the program is starting, and nothing has been drawn or chosen yet. */
function screen(l, cold) {
  showing ??= draw(l, cold).finally(() => { showing = null; }).then(() => {
    // what was asked while shut was refused: the page asks again, now that it may draw
    if (!cold) dispatchEvent(new Event('pinakes-aperto'));
  });
  return showing;
}
async function draw(l, cold) {
  // nothing stays on the screen while the library says how it is; this question is always answered
  document.body.classList.add('chiusa');
  try { l ??= await get('/lock'); } catch (e) { document.body.classList.remove('chiusa'); throw e; }
  if (!l.chiuso) { document.body.classList.remove('chiusa'); return keep(l); }
  clearInterval(watch);
  // the address may hold what was being looked for: it comes back with the page. One asked for meanwhile (a notice of the system) is where one goes
  const was = { title: document.title, at: document.activeElement };
  let wanted = location.hash;
  const asked = () => { wanted = location.hash; address('#/'); };
  address('#/'); addEventListener('hashchange', asked);
  document.title = 'Pinakes';
  if (cold) {
    // in the colours and in the language of the library, which is all it says of itself while shut. A language that came with an extension is inside: English until then
    let kept = {};
    try { kept = JSON.parse(localStorage.getItem(LOOKS)) || {}; } catch { /* a window that keeps nothing starts as new */ }
    window.aspetto({ ...kept, tema: l.tema, accento: l.accento });
    Promise.resolve(frameTheme(l.tema || '')).catch(() => {});
    const own = k => LANGS.some(x => x[0] === k), guess = [...navigator.languages, navigator.language].map(x => x.split('-')[0].toLowerCase()).find(own) || 'en';
    await setLocale(own(l.lingua) ? l.lingua : l.lingua ? 'en' : guess);
  }
  $('#toasts')?.replaceChildren();
  const d = put(document.createElement('dialog'), h`<div class="benvenuto"><img src="logo.png" alt="Pinakes"><h1 id="lucchetto-t">${t('Pinakes è bloccato')}</h1><p class="sotto">${t('Scrivi la password per aprire la biblioteca.')}</p>
    <form novalidate>${field('password', t('Password'), '', { type: 'password', attrs: 'autocomplete="current-password" autocapitalize="off" spellcheck="false"' })}<p class="avviso male" role="alert" hidden></p><button class="b p">${icon('lucchetto')}${t('Apri')}</button></form>
    <p class="nota">${t('Una password dimenticata non si recupera. Il file README di Pinakes Desktop spiega come togliere il blocco.')}</p></div>`);
  d.id = 'lucchetto'; d.setAttribute('aria-labelledby', 'lucchetto-t');
  document.body.append(d);
  const f = $('form', d), say = $('[role=alert]', f), button = $('button', f);
  let open, out = false, tick = 0;
  const opened = new Promise(done => { open = () => { out = true; done(); }; });
  // Esc closes a dialog; this one opens with its password alone
  d.addEventListener('cancel', e => e.preventDefault());
  d.addEventListener('close', () => { if (!out && d.isConnected) d.showModal(); });
  d.showModal();
  /** Too many wrong ones: the library does not listen for a while, and the screen says for how long. */
  const wait = seconds => {
    const until = Date.now() + seconds * 1000;
    const show = () => {
      const left = Math.ceil((until - Date.now()) / 1000);
      if (left <= 0) { clearInterval(tick); button.disabled = false; say.hidden = true; say.textContent = ''; return; }
      const text = plural(Math.ceil(left / 60), 'Troppi tentativi sbagliati. Riprova tra un minuto.', 'Troppi tentativi sbagliati. Riprova tra {n} minuti.');
      button.disabled = true;
      // said again only when the minutes change
      if (say.textContent !== text) { say.textContent = text; say.hidden = false; }
    };
    clearInterval(tick); tick = setInterval(show, 1000); show();
  };
  f.onsubmit = async e => {
    e.preventDefault();
    if (button.disabled) return;
    if (!f.password.value) return f.password.focus();
    button.disabled = true; say.hidden = true;
    try { await api('POST', '/lock/open', { password: f.password.value }); open(); }
    catch (x) {
      // the wrong one that starts a wait is said as wrong: how long the wait is, the library says when asked how its lock is
      const left = x.status === 429 ? x.data?.attesa : (await get('/lock').catch(() => ({}))).attesa;
      if (left) wait(left); else { say.textContent = x.message; say.hidden = false; button.disabled = false; }
      f.password.select(); f.password.focus();
    }
  };
  if (l.attesa) wait(l.attesa);
  f.password.focus();
  // opened from another window of the program, or with the lock taken away from a terminal
  const peek = () => get('/lock').then(x => { if (!x.chiuso) open(); }, () => {});
  const poll = setInterval(peek, 15000);
  addEventListener('pinakes-sblocco', peek); addEventListener('focus', peek);
  await opened;
  clearInterval(poll); clearInterval(tick);
  removeEventListener('pinakes-sblocco', peek); removeEventListener('focus', peek); removeEventListener('hashchange', asked);
  d.close(); d.remove();
  document.body.classList.remove('chiusa');
  document.title = was.title; address(wanted);
  keep(await get('/lock'));
  if (!cold && was.at?.isConnected) was.at.focus?.({ preventScroll: true });
}
/** Before anything else, when the program starts: a shut library is opened here, and nothing is asked of it until then. */
export async function door() {
  let l;
  // a phone at home has another door, and none of this
  try { l = await get('/lock'); } catch { return; }
  if (l.chiuso) await screen(l, true); else keep(l);
}
/** «Blocca ora»: the library shuts, and with it every window of the program. Without a lock nothing happens. */
export async function lockNow() {
  if ((await api('POST', '/lock/close')).chiuso) await screen();
}
// shut from elsewhere: the minutes, the menu of the icon, another window, or an answer that was refused
addEventListener('pinakes-blocco', () => { if (!showing) screen().catch(e => console.error(e)); });
command({ id: 'blocca', title: () => t('Blocca ora'), hint: () => t('Blocco'), words: () => t('password chiudi nascondi lucchetto'), when: () => state.impostato && !inside.is, run: () => lockNow().catch(fail) });

// ---- the section of the settings -----------------------------------------------------
const after = n => plural(n, 'Dopo un minuto senza usare il programma', 'Dopo {n} minuti senza usare il programma');
export async function lockBox(box, c) {
  const again = async () => { await draw_(await get('/lock')); $('.azioni .b', box)?.focus(); };
  const secret = (name, label, o = {}) => field(name, label, '', { type: 'password', attrs: `autocomplete="${name === 'attuale' ? 'current-password' : 'new-password'}" autocapitalize="off" spellcheck="false"`, ...o });
  /** The new password, twice: nobody sees what they type. */
  const twice = () => h`${secret('password', t('Nuova password'), { help: t('Almeno 8 caratteri.') })}${secret('ripeti', t('Ripeti la password'))}`;
  const same = v => { if (v.password !== v.ripeti) throw new Error(t('Le due password non sono uguali.')); };
  const draw_ = async l => {
    keep(l);
    c.chip(l.impostato ? t('Attivo') : '', 'letto');
    const n = +l.dopo || 0, minutes = [...new Set([1, 5, 15, 30, 60, ...(n ? [n] : [])])].sort((a, b) => a - b);
    put(box, h`<p>${t('Il blocco chiede una password quando Pinakes Desktop si apre e, se vuoi, dopo un po’ che nessuno lo usa. Tiene le altre persone di casa fuori da questa finestra.')}</p>
      <p class="avviso">${t('Non è una cifratura: il file della biblioteca resta leggibile sul disco per chi usa questo computer. La biblioteca sui telefoni di casa e le chiavi per i programmi hanno password proprie, e continuano a funzionare a finestra bloccata.')}</p>
      ${l.impostato ? h`<div class="azioni"><button type="button" class="b p" id="blocca-ora">${icon('lucchetto')}${t('Blocca ora')}</button><button type="button" class="b" id="blocco-cambia">${t('Cambia la password')}</button><button type="button" class="b" id="blocco-togli">${t('Togli il blocco')}</button></div>
        <div class="griglia">${field('blocco_dopo', t('Blocco automatico'), n || '', { options: [['', t('Mai: solo all’apertura')], ...minutes.map(m => [m, after(m)])] })}</div>
        ${checkbox('blocco_nascosta', t('Blocca quando la finestra viene nascosta dietro l’icona'), l.nascosta)}`
      : h`<div class="azioni"><button type="button" class="b p" id="blocco-imposta">${icon('lucchetto')}${t('Imposta una password')}</button></div>`}
      <p class="nota">${t('Una password dimenticata non si recupera. Il file README di Pinakes Desktop spiega come togliere il blocco.')}</p>`);
    const on = (id, f) => $(id, box)?.addEventListener('click', f);
    on('#blocco-imposta', async () => {
      if (await ask({ title: t('Password del blocco'), ok: t('Imposta'), body: twice(), submit: async v => { same(v); await api('PUT', '/lock', { password: v.password }); } })) { toast(t('Blocco impostato.')); again(); }
    });
    on('#blocco-cambia', async () => {
      if (await ask({ title: t('Cambia la password'), body: h`${secret('attuale', t('Password attuale'))}${twice()}`, submit: async v => { same(v); await api('PUT', '/lock', { password: v.password, attuale: v.attuale }); } })) { toast(t('Password cambiata.')); again(); }
    });
    on('#blocco-togli', async () => {
      if (await ask({ title: t('Togliere il blocco?'), ok: t('Togli il blocco'), danger: true, body: h`<p>${t('Pinakes Desktop si aprirà senza chiedere niente.')}</p>${secret('attuale', t('Password attuale'))}`, submit: v => api('POST', '/lock/remove', { attuale: v.attuale }) })) { toast(t('Blocco tolto.')); again(); }
    });
    on('#blocca-ora', () => lockNow().catch(fail));
    if (!l.impostato) return;
    c.instant($('[name=blocco_dopo]', box), async v => { await api('PUT', '/settings', { blocco_dopo: v }); keep(await get('/lock')); });
    c.instant($('[name=blocco_nascosta]', box), v => api('PUT', '/settings', { blocco_nascosta: v ? '1' : '' }));
  };
  await draw_(await get('/lock'));
}
