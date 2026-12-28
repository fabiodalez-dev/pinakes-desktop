// The preference belongs to this installation. No library data goes to the release server.
import { $, ask, h, native, openLink, put, t, toast } from './lib.js';

const enabled = 'pinakes.checkUpdates', checked = 'pinakes.lastUpdateCheck';
const releases = 'https://github.com/fabiodalez-dev/pinakes-desktop/releases/latest';
let available, checking;

const label = v => t('È disponibile la versione {v}.', { v });
function check() {
  if (!checking) localStorage.setItem(checked, String(Date.now()));
  if (!checking) checking = window.__TAURI__.core.invoke('check_update').then(version => {
    available = version;
    return version;
  }).finally(() => { checking = null; });
  return checking;
}

export async function autoUpdate(go) {
  if (!native || localStorage.getItem(enabled) !== '1') return;
  const elapsed = Date.now() - Number(localStorage.getItem(checked));
  if (elapsed >= 0 && elapsed < 86400000) return;
  // Being offline should never interrupt startup.
  const v = await check().catch(() => null);
  if (!v || localStorage.getItem(enabled) !== '1') return;
  const panel = $('#aggiornamenti #nuove');
  panel?.showOffer?.(v);
  // its section may be closed: what is not in sight is said with a notice
  if (!panel?.offsetParent) toast(label(v), false, [t('Aggiornamento del programma'), () => go('/impostazioni?s=aggiornamenti')]);
}

async function install(version, error) {
  const ok = await ask({
    title: label(version),
    body: h`<p>${t('Pinakes verifica la firma, crea una copia del database e riavvia l’app. Salva prima le modifiche.')}</p>`,
    ok: t('Installa e riavvia'),
  });
  if (!ok) return;
  const dialog = put(document.createElement('dialog'), h`<h2>${t('Aggiornamento del programma')}</h2>
    <p role="status">${t('Download e verifica della firma…')}</p>
    <progress max="100" aria-label="${t('Avanzamento')}"></progress>`);
  dialog.setAttribute('aria-label', t('Aggiornamento del programma'));
  dialog.oncancel = e => e.preventDefault();
  document.body.append(dialog);
  dialog.showModal();
  try {
    const progress = new window.__TAURI__.core.Channel();
    progress.onmessage = n => {
      $('progress', dialog).value = n;
      if (n === 100) $('p', dialog).textContent = t('Copia del database e installazione…');
    };
    await window.__TAURI__.core.invoke('install_update', { version, progress });
  } catch (reason) {
    error(reason === 'backup' ? t('Copia del database non riuscita. Aggiornamento annullato.') : t('Aggiornamento non installato. Riprova o apri la pagina della versione.'));
  } finally {
    dialog.remove();
  }
}

/** `c`: what the page of the settings gives to each of its sections. */
export function wireUpdates(el, c) {
  const button = $('#agg', el), message = $('#nuove', el), auto = $('#auto-update', el);
  auto.checked = localStorage.getItem(enabled) === '1';
  c.instant(auto, on => localStorage.setItem(enabled, on ? '1' : '0'));
  const error = text => {
    available = null;
    put(message, h`${text} <button type="button" class="link">${t('Apri la pagina')}</button>`);
    $('button', message).onclick = () => openLink(releases);
  };
  message.showOffer = version => {
    put(message, h`${label(version)} <button type="button" class="b p">${t('Installa e riavvia')}</button>`);
    $('button', message).onclick = () => {
      if (c.pending().length) return toast(t('Salva le modifiche prima di aggiornare.'), true);
      return install(version, error);
    };
  };
  if (available) message.showOffer(available);
  button.onclick = async () => {
    button.disabled = true;
    put(message, t('Controllo in corso…'));
    try {
      const version = await check();
      if (version) message.showOffer(version);
      else put(message, t('Hai già l’ultima versione.'));
    } catch {
      error(t('Controllo non riuscito: verifica la connessione e riprova.'));
    } finally { button.disabled = false; }
  };
}
