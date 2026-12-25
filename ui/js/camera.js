// Reads barcodes with the camera, or from photographs. The library itself finds the code in the picture: nothing goes elsewhere.
import { $, $$, count, fail, h, icon, put, t, upload } from './lib.js';

/** What was found in several photographs, for the page that adds many. */
export const waiting = [];
const canvas = document.createElement('canvas');
/** A picture as a small JPEG: a frame of the camera, or a photograph in a format only this page can open. */
async function light(from, w, h_, most) {
  const k = Math.min(1, most / Math.max(w, h_));
  canvas.width = Math.round(w * k); canvas.height = Math.round(h_ * k);
  canvas.getContext('2d').drawImage(from, 0, 0, canvas.width, canvas.height);
  return new Promise(ok => canvas.toBlob(ok, 'image/jpeg', .88));
}
/** A photograph no larger than `most`, and turned as it was taken. */
export async function picture(f, most) {
  try { const b = await createImageBitmap(f), pic = await light(b, b.width, b.height, most); b.close(); return pic; } catch { return f; /* as it is: the library says what is wrong with it */ }
}
/** Every code in some photographs, each once. */
export async function inPhotos(files) {
  const all = [];
  for (const f of files) {
    for (const c of (await upload('/scan?molti=1', await picture(f, 3200))).codici) if (!all.includes(c)) all.push(c);
  }
  return all;
}

const KEY = 'pinakes-fotocamera';
/** Opens the camera. `got` receives each code, and may answer with what to say of it; without `many` the first one closes the window. */
export function scan({ many, got }) {
  const back = document.activeElement;
  const d = put(document.createElement('dialog'), h`<h2 id="dc">${many ? t('Leggi i codici') : t('Leggi il codice')}</h2>
    <div class="mirino" hidden><video playsinline muted></video></div><p role="status"></p>
    <div class="f" hidden><label for="quale">${t('Fotocamera')}</label><select id="quale"></select></div>
    <div class="azioni"><label class="b">${icon('foto')}<span>${t('Usa una foto')}</span><input type="file" class="sr" accept="image/*" ${many ? h`multiple` : ''}></label><button type="button" class="b p" data-no>${many ? t('Ho finito') : t('Chiudi')}</button></div>`);
  d.className = 'lettore'; d.setAttribute('aria-labelledby', 'dc');
  document.body.append(d);
  const video = $('video', d), say = m => { $('[role=status]', d).textContent = m; }, pick = $('select', d);
  let stream = null, open = true, n = 0, turn = 0;
  const stop = () => { stream?.getTracks().forEach(x => x.stop()); stream = null; };
  const take = c => {
    n++;
    if (!many) d.close(); else say(t('Letti: {n}. Ultimo: {c}', { n: count(n), c }));
    // a square code of ours holds an address: here only what comes after it counts
    Promise.resolve(got(c.replace(/^https?:\/\/[^#]*#\/c\//, ''))).then(m => { if (m && open) say(m); }, x => { if (open) say(x.message); });
  };
  d.addEventListener('close', () => { open = false; stop(); d.remove(); if (back?.isConnected) back.focus(); });
  $('[data-no]', d).onclick = () => d.close();
  $('[type=file]', d).onchange = async e => {
    const files = [...e.target.files]; e.target.value = '';
    if (!files.length) return;
    say(t('Ricerca dei codici nella foto…'));
    try {
      const all = await inPhotos(files);
      if (!open) return;
      if (!all.length) return say(t('Nessun codice trovato in questa foto. Prova più da vicino, con le barre a fuoco.'));
      for (const c of many ? all : all.slice(0, 1)) take(c);
    } catch (x) { say(x.message); }
  };
  // the same code twice in a row, or it is not believed; the one just taken is not taken again while it stays there
  async function look(me) {
    let last = '', done = '', gone = 0;
    while (open && stream && me === turn) {
      if (video.videoWidth) {
        try {
          const [c = ''] = (await upload('/scan', await light(video, video.videoWidth, video.videoHeight, 1280))).codici;
          if (!open || me !== turn) return;
          if (c && c === last && c !== done) { done = c; gone = 0; take(c); }
          if (!c && ++gone > 6) done = '';
          last = c;
        } catch (x) { say(x.message); return; }
      }
      await new Promise(ok => setTimeout(ok, 120));
    }
  }
  async function start(id) {
    const me = ++turn; stop();
    // away from home, over a plain address, a browser keeps the camera shut
    if (!navigator.mediaDevices?.getUserMedia) return say(t('Qui la fotocamera non si può aprire dal vivo: scatta o scegli una foto del codice.'));
    try {
      const s = await navigator.mediaDevices.getUserMedia({ audio: false, video: { width: { ideal: 1920 }, height: { ideal: 1080 }, ...(id ? { deviceId: { exact: id } } : { facingMode: 'environment' }) } });
      if (!open || me !== turn) return s.getTracks().forEach(x => x.stop());
      stream = s; video.srcObject = s; await video.play();
      $('.mirino', d).hidden = false; say(t('Tieni il codice davanti alla fotocamera, a fuoco e ben illuminato.'));
      const now = s.getVideoTracks()[0].getSettings().deviceId, all = (await navigator.mediaDevices.enumerateDevices()).filter(x => x.kind === 'videoinput');
      put(pick, all.map((x, i) => h`<option value="${x.deviceId}" ${x.deviceId === now ? h`selected` : ''}>${x.label || t('Fotocamera {n}', { n: i + 1 })}</option>`));
      pick.parentNode.hidden = all.length < 2;
      look(me);
    } catch (e) {
      if (!open || me !== turn) return;
      // the one used last time may have been unplugged
      if (id) { localStorage.removeItem(KEY); return start(); }
      $('.mirino', d).hidden = true;
      say(e.name === 'NotAllowedError' ? t('Accesso alla fotocamera non consentito. Abilitalo nelle impostazioni del sistema, oppure scegli una foto del codice.')
        : e.name === 'NotFoundError' ? t('Nessuna fotocamera disponibile. Puoi scegliere una foto del codice.')
          : t('La fotocamera non si apre: forse la usa un altro programma. Puoi scegliere una foto del codice.'));
    }
  }
  pick.onchange = () => { localStorage.setItem(KEY, pick.value); start(pick.value); };
  d.showModal();
  start(localStorage.getItem(KEY) || undefined);
}

document.addEventListener('click', e => {
  const b = e.target.closest?.('[data-scan]'); if (!b) return;
  const how = b.dataset.scan, form = b.closest('form');
  scan({ many: how === 'molti', got: c => {
    // the page may have been drawn again meanwhile
    const f = form.isConnected ? form : $$('form').find(x => x.elements[b.dataset.nome] && x.id === form.id), i = f?.elements[b.dataset.nome]; if (!i) return;
    i.value = c; i.dispatchEvent(new Event('change', { bubbles: true }));
    if (how !== 'scrivi') f.dispatchEvent(new Event('submit', { bubbles: true, cancelable: true })); else i.focus();
  } });
});

/** Photographs dropped on a page, or chosen from a button. `found` receives every code. */
export function dropPhotos(el, found) {
  const read = async files => {
    const pics = [...files].filter(f => f.type.startsWith('image/')); if (!pics.length) return;
    el.classList.add('leggo');
    try { found(await inPhotos(pics)); } catch (x) { fail(x); } finally { el.classList.remove('leggo'); }
  };
  el.addEventListener('dragover', e => { if (e.dataTransfer.types.includes('Files')) { e.preventDefault(); el.classList.add('sopra'); } });
  el.addEventListener('dragleave', e => { if (!el.contains(e.relatedTarget)) el.classList.remove('sopra'); });
  el.addEventListener('drop', e => { e.preventDefault(); el.classList.remove('sopra'); read(e.dataTransfer.files); });
}
