// What is being listened to: one bar for the whole program, that goes on while one looks at something else.
import { $, $$, api, count, fail, field, get, h, icon, inBook, inside, put, t, toast } from './lib.js';

const KEEP = 'pinakes-ascolto', FAST = [0.75, 1, 1.25, 1.5, 1.75, 2, 2.5, 3];
const stored = (k, v) => { try { if (v === undefined) return JSON.parse(localStorage.getItem(k)) ?? {}; localStorage.setItem(k, JSON.stringify(v)); } catch { /* a window that keeps nothing starts as new */ } return {}; };
export const clock = s => { s = Math.max(0, Math.floor(s || 0)); const m = Math.floor(s / 60) % 60, o = Math.floor(s / 3600), z = n => String(n).padStart(2, '0'); return o ? `${o}:${z(m)}:${z(s % 60)}` : `${m}:${z(s % 60)}`; };
/** The file one goes on from: the last listened to, or the one after it when it is over. */
export const resume = b => {
  const v = b.digitali.filter(f => f.ascolto && !f.manca && !f.da_confermare && !f.protetto), last = v.reduce((a, f) => f.letto_il && (!a || f.letto_il > a.letto_il) ? f : a, null);
  return last ? last.fatto >= 0.995 ? v[v.indexOf(last) + 1] ?? v[0] : last : v[0];
};

// a format this system does not know is not a defect of the program
const sorry = e => toast(e.message, true);
let stop = null;
/** Stops what is playing, once the place it got to is saved: for when who listens is about to change. */
export const hush = () => stop?.();
/** Listens to the file `id` of an item, and then to those that come after it. */
export async function listen(b, id) {
  await stop?.();
  const only = inside.looks, look = { passo: 1, ...stored(KEEP) }, all = b.digitali.filter(f => f.ascolto);
  const bar = put(document.createElement('section'), h`<div class="cassetto" hidden></div><div class="riga"><div class="cosa"><a href="#/${only ? 'scheda' : 'libro'}/${b.id}">${b.titolo}</a><small data-cap></small></div>
    <div class="azioni"><button type="button" class="b q" data-a="indietro" aria-label="${t('Indietro di {n} secondi', { n: 15 })}">−15</button><button type="button" class="b p ico" data-a="via"></button><button type="button" class="b q" data-a="avanti" aria-label="${t('Avanti di {n} secondi', { n: 30 })}">+30</button></div>
    <div class="corsa"><input type="range" min="0" max="1" step="1" value="0" aria-label="${t('Posizione')}"><p><span data-ora></span><span data-resta></span></p></div>
    <div class="azioni"><button type="button" class="b q ico" data-a="altro" aria-expanded="false" aria-label="${t('Capitoli e opzioni')}" title="${t('Capitoli e opzioni')}">${icon('lista')}</button><button type="button" class="b q ico" data-a="chiudi" aria-label="${t('Chiudi')}" title="${t('Chiudi')}">${icon('x')}</button></div></div>`);
  bar.id = 'ascolto'; bar.setAttribute('aria-label', t('Riproduzione'));
  const audio = document.createElement('audio'), range = $('input[type=range]', bar), box = $('.cassetto', bar);
  audio.preload = 'metadata';
  let f, chapters = [], marks = [], secs = 0, was = 0, sleep = 0, atEnd = false, over = false, sending = Promise.resolve();
  const chapter = () => chapters.filter(c => c.da <= audio.currentTime + 0.3).at(-1);
  const draw = () => {
    const long = audio.duration || f.durata || 0, now = audio.currentTime;
    range.max = Math.max(1, Math.floor(long)); if (document.activeElement !== range || !range.dataset.preso) range.value = Math.floor(now);
    range.setAttribute('aria-valuetext', t('{a} di {b}', { a: clock(now), b: clock(long) }));
    $('[data-ora]', bar).textContent = clock(now); $('[data-resta]', bar).textContent = long ? '−' + clock((long - now) / audio.playbackRate) : '';
    $('[data-cap]', bar).textContent = [all.length > 1 && f.nome.replace(/\.\w+$/, ''), chapter()?.titolo].filter(Boolean).join(' · ');
    const go = $('[data-a=via]', bar), name = audio.paused ? t('Riproduci') : t('Pausa');
    if (go.getAttribute('aria-label') !== name) { go.setAttribute('aria-label', name); go.title = name; put(go, icon(audio.paused ? 'suona' : 'pausa')); }
    $$('[data-c]', box).forEach(x => x.setAttribute('aria-current', String(chapters[x.dataset.c] === chapter())));
  };
  const send = last => {
    if (!f || !audio.duration) return sending;
    const p = { punto: { secondo: Math.floor(audio.currentTime) }, fatto: Math.min(1, audio.currentTime / audio.duration), secondi: Math.min(120, Math.round(secs)), durata: audio.duration }, at = `/digital/${f.id}/place`;
    secs = 0;
    if (only) { stored(`${KEEP}-${f.id}`, p); return sending; }
    if (last) { api('PUT', at, p, true).catch(() => {}); return sending; }
    sending = sending.then(() => api('PUT', at, p)).catch(fail);
    return sending;
  };
  const tick = () => { const now = Date.now(); if (!audio.paused && was) secs += Math.min(2, (now - was) / 1000); was = now; };
  const beat = setInterval(() => {
    tick(); if (secs >= 30) send();
    if (sleep && Date.now() > sleep || atEnd && chapters.some(c => c.da > 0 && Math.abs(c.da - audio.currentTime) < 0.5 * audio.playbackRate) && !audio.paused) { sleep = 0; atEnd = false; audio.pause(); options(); }
  }, 250);
  async function load(id, play) {
    f = all.find(x => x.id === id); chapters = []; marks = [];
    const p = only ? stored(`${KEEP}-${id}`) : await get(`/digital/${id}/marks`);
    const from = p.fatto >= 0.995 ? 0 : p.punto?.secondo ?? 0;
    marks = p.segni ?? [];
    audio.src = inBook(`digital/${id}/file`);
    audio.playbackRate = audio.defaultPlaybackRate = look.passo;
    await new Promise((ok, no) => { audio.onloadedmetadata = ok; audio.onerror = () => no(new Error(t('Riproduzione non riuscita: il formato non è supportato da questo sistema. Il file si apre con un altro programma.'))); });
    audio.onerror = () => { if (!over) toast(t('Riproduzione interrotta: il file non è più leggibile.'), true); };
    if (from) audio.currentTime = from;
    get(`/digital/${id}/chapters`).then(r => { if (f.id === id) { chapters = r.items.map((c, i) => ({ ...c, titolo: c.titolo || t('Capitolo {n}', { n: count(i + 1) }) })); options(); draw(); } }, () => {});
    // the system shows it among what is playing, and its keys work from anywhere
    if (navigator.mediaSession && window.MediaMetadata) navigator.mediaSession.metadata = new MediaMetadata({ title: b.titolo, artist: (b.autori ?? []).map(a => a.nome).join(', '), album: f.nome });
    options(); draw();
    if (play) await audio.play().catch(() => {});
  }
  const move = n => { tick(); audio.currentTime = Math.max(0, Math.min(audio.duration || 0, audio.currentTime + n)); draw(); };
  const jump = s => { tick(); audio.currentTime = s; draw(); send(); };
  function options() {
    if (box.hidden) return;
    const left = sleep ? Math.max(1, Math.round((sleep - Date.now()) / 60000)) : 0;
    put(box, h`<div class="griglia">${field('passo', t('Velocità'), look.passo, { options: FAST.map(n => [n, `${count(n)}×`]) })}${field('sonno', t('Spegni dopo'), atEnd ? 'capitolo' : left ? 'ora' : '', { options: [['', t('Mai')], ...(left ? [['ora', t('{n} min', { n: count(left) })]] : []), ...[15, 30, 45, 60].filter(n => n !== left).map(n => [n, t('{n} min', { n: count(n) })]), ...(chapters.length > 1 ? [['capitolo', t('Fine del capitolo')]] : [])] })}</div>
      ${all.length > 1 ? h`<h3>${t('File')}</h3><ul class="righe">${all.map(x => h`<li><button type="button" class="link" data-f="${x.id}" aria-current="${String(x.id === f.id)}">${x.nome}</button><small>${x.durata ? clock(x.durata) : ''}</small></li>`)}</ul>` : ''}
      ${chapters.length ? h`<h3>${t('Capitoli')}</h3><ul class="righe">${chapters.map((c, i) => h`<li><button type="button" class="link" data-c="${i}">${c.titolo}</button><small>${clock(c.da)}</small></li>`)}</ul>` : ''}
      ${only ? '' : h`<div class="testa"><h3>${t('Segnalibri')}</h3><button type="button" class="b" data-segna>${icon('segnalibro')}${t('Aggiungi un segnalibro')}</button></div>${marks.length ? h`<ul class="righe">${marks.map(m => h`<li><button type="button" class="link" data-s="${m.punto.secondo}">${m.testo ? `${m.testo} · ` : ''}${clock(m.punto.secondo)}</button><button type="button" class="b q ico" data-togli="${m.id}" aria-label="${t('Elimina')}: ${clock(m.punto.secondo)}" title="${t('Elimina')}">${icon('cestino')}</button></li>`)}</ul>` : ''}`}`);
    $('[name=passo]', box).onchange = e => { look.passo = +e.target.value; audio.playbackRate = audio.defaultPlaybackRate = look.passo; stored(KEEP, look); draw(); };
    $('[name=sonno]', box).onchange = e => { const v = e.target.value; if (v === 'ora') return; atEnd = v === 'capitolo'; sleep = +v ? Date.now() + v * 60_000 : 0; };
    $$('[data-c]', box).forEach(x => { x.onclick = () => jump(chapters[x.dataset.c].da); });
    $$('[data-s]', box).forEach(x => { x.onclick = () => jump(+x.dataset.s); });
    $$('[data-f]', box).forEach(x => { x.onclick = async () => { if (+x.dataset.f === f.id) return; await send(); load(+x.dataset.f, true).catch(sorry); }; });
    $('[data-segna]', box)?.addEventListener('click', async () => { try { marks = (await api('POST', `/digital/${f.id}/marks`, { tipo: 'segnalibro', punto: { secondo: Math.floor(audio.currentTime) }, testo: chapter()?.titolo ?? '' })).segni; options(); $('[data-segna]', box).focus(); } catch (e) { fail(e); } });
    $$('[data-togli]', box).forEach(x => { x.onclick = async () => { try { marks = (await api('DELETE', `/digital/${f.id}/marks/${x.dataset.togli}`)).segni; options(); $('[data-segna]', box).focus(); } catch (e) { fail(e); } }; });
  }
  const more = on => { box.hidden = !on; $('[data-a=altro]', bar).setAttribute('aria-expanded', String(on)); options(); draw(); };
  const hidden = () => { if (document.hidden) { tick(); send(true); } };
  stop = async () => {
    stop = null; tick(); over = true; clearInterval(beat); audio.pause();
    document.removeEventListener('visibilitychange', hidden); 
    const done = send(); audio.removeAttribute('src'); audio.load(); bar.remove(); document.body.classList.remove('suona');
    if (navigator.mediaSession) { navigator.mediaSession.metadata = null; for (const k of ['play', 'pause', 'seekbackward', 'seekforward']) navigator.mediaSession.setActionHandler(k, null); }
    await done; dispatchEvent(new CustomEvent('ascolto'));
  };
  const act = { indietro: () => move(-15), avanti: () => move(30), via: () => audio.paused ? audio.play().catch(fail) : audio.pause(), altro: () => more(box.hidden), chiudi: () => stop?.() };
  $$('[data-a]', bar).forEach(x => { x.onclick = act[x.dataset.a]; });
  bar.onkeydown = e => { if (e.key === 'Escape' && !box.hidden) { more(false); $('[data-a=altro]', bar).focus(); } };
  range.oninput = () => { range.dataset.preso = '1'; $('[data-ora]', bar).textContent = clock(+range.value); };
  range.onchange = () => { delete range.dataset.preso; jump(+range.value); };
  audio.onplay = audio.ontimeupdate = draw;
  audio.onpause = () => { tick(); draw(); if (!over && !audio.ended) send(); };
  audio.onended = async () => {
    tick(); await send();
    const next = all[all.indexOf(f) + 1];
    if (next && !next.manca && !atEnd) return load(next.id, true).catch(sorry);
    atEnd = false; draw(); toast(t('Ascolto terminato.'));
  };
  document.addEventListener('visibilitychange', hidden);
  if (navigator.mediaSession) for (const [k, go] of [['play', () => audio.play()], ['pause', () => audio.pause()], ['seekbackward', act.indietro], ['seekforward', act.avanti]]) { try { navigator.mediaSession.setActionHandler(k, go); } catch { /* not every system has every key */ } }
  document.body.append(bar); document.body.classList.add('suona');
  try { await load(id, true); $('[data-a=via]', bar).focus({ preventScroll: true }); } catch (e) { await stop?.(); sorry(e); }
}
