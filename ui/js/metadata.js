// The active reader owns the queue. Rust checks the profile again at write time.
import { api, count, fail, get, inside, t, toast } from './lib.js';

let current = null;
const fetchDetails = (id, profile) => api('POST', `/books/${id}/specific`, { profilo: profile });
export async function afterSave(id) {
  const state = current;
  if (!state?.profile) return;
  try {
    const result = await fetchDetails(id, state.profile);
    if (state === current && result.completati.length) {
      toast(t('Campi completati: {n}', { n: count(result.completati.length) }));
      return true;
    }
  } catch (e) {
    // The local save succeeded even when the item has no match.
    if (state === current && ![404, 409, 422].includes(e.status)) fail(e);
  }
}

export async function autoMetadata(s) {
  current = null;
  if (inside.is || s.metadati_automatici !== '1') return;
  const state = current = {};
  const q = await get('/books/specific');
  if (state !== current) return;
  state.profile = q.profilo;
  const key = 'pinakes-specific-' + q.profilo;
  if (!q.ids.length || localStorage.getItem(key) === q.oggi) return;
  const last = Number(localStorage.getItem(key + '-id'));
  let n = 0, failures = 0;
  for (const id of q.ids.filter(i => i > last)) {
    if (state !== current) return;
    try {
      const result = await fetchDetails(id, q.profilo);
      n += result.completati.length;
      failures = 0;
    } catch (e) {
      if (e.status === 409) return;
      if (e.status === 502) {
        if (++failures >= 3) throw e;
        if (failures === 1) fail(e);
      } else if (![404, 422].includes(e.status)) throw e;
    }
    if (state !== current) return;
    localStorage.setItem(key + '-id', id);
    await new Promise(resolve => setTimeout(resolve, 1100));
  }
  if (state !== current) return;
  localStorage.removeItem(key + '-id');
  localStorage.setItem(key, q.oggi);
  if (n) toast(t('Campi completati: {n}', { n: count(n) }));
}
