// The history of an item: what was changed in it, when, from where and by whom, with each field put back as it was before.
import { $, api, ask, day, fail, get, h, inside, kindName, locale, moment, put, ROLES, t, toast, undoable } from './lib.js';
import { recordSection } from './sections.js';
import { label } from './changes.js';
import { siteName } from './services.js';

const YES_NO = ['firmata', 'non_prestare', 'non_pubblicare', 'da_ricontrollare'];
/** The name of a field as the form calls it. One made at home has its own; a number on another site, that of the site. */
const name = k => k.startsWith('campo:') ? k.slice(6) : k.startsWith('identificatori.') ? siteName(k.slice(15)) : label(k) ?? ({
  genere: t('Genere'), posizione: t('Posizione'), tag: t('Tag'), copertina: t('Copertina'), altre_collane: t('Altre collane'), issn: 'ISSN', peso: t('Peso (kg)'), value: t('Valore'), data_acquisizione: t('Acquistato il'),
  tipo_acquisizione: t('Come è arrivato'), codice_regione: t('Codice regione'), firmata: t('Copia firmata'), non_prestare: t('Da non prestare'), non_pubblicare: t('Fuori dalla pagina pubblica'), da_ricontrollare: t('Da ricontrollare'),
})[k] ?? k;
/** A value as it is read, each in a `bdi` where it is shown: a title in Latin letters keeps its order in a page written from the right. The history keeps words: of a list a line for each, with a tab before the role or the number. */
function say(k, v) {
  if (YES_NO.includes(k)) return v ? t('Sì') : t('No');
  if (v == null) return t('Niente');
  const lines = v.split('\n').map(l => l.split('\t'));
  return k === 'autori' ? lines.map(([n, r]) => r ? `${n} (${t(ROLES[r] ?? r)})` : n).join(', ') : k === 'altre_collane' ? lines.map(([n, i]) => i ? `${n} · ${i}` : n).join(', ') : k === 'editori' || k === 'tag' ? v.split('\n').join(', ')
    // the name of a file says nothing to who reads
    : k === 'copertina' ? t('Un’immagine') : k === 'tipo_media' ? kindName(v) : k === 'data_acquisizione' ? day(v) : k === 'prezzo' || k === 'value' ? new Intl.NumberFormat(locale, { minimumFractionDigits: 2 }).format(v) : v;
}
const LONG = 160;
const long = s => s.length > LONG || s.split('\n').length > 3;
/** The first lines of a long text. */
const start = s => long(s) ? s.split('\n').slice(0, 3).join('\n').slice(0, LONG).trimEnd() + '…' : s;
const from = f => f.startsWith('catalogo:') ? f.includes(', ') ? t('dai cataloghi {n}', { n: f.slice(9) }) : t('dal catalogo {n}', { n: f.slice(9) })
  : ({ mano: t('a mano'), sostituzione: t('con «Trova e sostituisci»'), importazione: t('da un’importazione'), fusione: t('unendo due schede'), ripristino: t('con un ripristino') })[f] ?? f;
/** Whether a row can still take its field back: not when the field is already as it was before. */
const open = c => !('ora' in c) || c.ora !== c.prima;

const rows = d => h`${d.items.map(g => h`<li><div class="capo"><p><b>${moment(g.quando.replace(' ', 'T'))}</b> · ${from(g.fonte)}${g.lettore ? ` · ${g.lettore}` : ''}</p>${g.campi.filter(open).length > 1 ? h`<button type="button" class="link" data-gruppo="${g.gruppo}">${t('Ripristina tutto')}</button>` : ''}</div>
  <ul>${g.campi.map(c => { const [a, z] = [say(c.campo, c.prima), say(c.campo, c.dopo)], more = long(a) || long(z); return h`<li><b>${name(c.campo)}</b><div><p><span class="sr">${t('Prima')}: </span><bdi class="era">${start(a)}</bdi> <span class="freccia" aria-hidden="true">→</span> <span class="sr">${t('Dopo')}: </span><bdi>${start(z)}</bdi>${'ora' in c ? h`<small>${c.ora === c.prima ? t('Adesso è di nuovo come prima.') : h`${t('Adesso')}: <bdi>${start(say(c.campo, c.ora))}</bdi>`}</small>` : ''}</p>${more ? h`<button type="button" class="link" data-leggi="${c.id}" aria-label="${t('Leggi tutto')}: ${name(c.campo)}">${t('Leggi tutto')}</button>` : ''}</div>
    <div class="azioni">${open(c) ? h`<button type="button" class="b" data-riga="${c.id}" aria-label="${t('Ripristina')}: ${name(c.campo)}">${t('Ripristina')}</button>` : ''}</div></li>`; })}</ul></li>`)}`;
const more = d => d.total > d.items.length ? h`<button type="button" class="b" data-altri>${t('Mostra altri')}</button>` : '';

/** What was just done to the items is one operation of their history, or a few: said with «Annulla», which puts every field back as it was.
 *  `answers`: what the requests answered, the first one first; `book`: when they were of one item. Without an operation it is said and no more. */
export function withUndo(what, answers, book) {
  const groups = [answers].flat().map(a => a?.gruppo).filter(Boolean).reverse();
  // the history is of who sits at the computer of the library
  if (!groups.length || inside.is) return toast(what);
  undoable(what, groups.map(g => ['POST', `/books/${book ? `${book}/` : ''}history/group/${g}/restore`]));
}
/** Puts back a row or an operation. One of its fields changed again since: how it is now is shown, and going on is asked. */
async function back(b, path, what, redraw) {
  let r;
  try { r = await api('POST', path); } catch (e) {
    const now = e.status === 409 && e.data?.cambiati;
    if (!now) throw e;
    const go = await ask({
      title: t('Cambiato di nuovo'), ok: t('Ripristina comunque'), danger: true,
      body: h`<p>${t('Dopo questa modifica il dato è stato cambiato ancora. Ripristinando, quello che c’è adesso viene sostituito.')}</p>${now.map(c => h`<div class="confronto"><div><small>${name(c.campo)} · ${t('Adesso')}</small><p class="testo" dir="auto">${say(c.campo, c.ora)}</p></div></div>`)}`,
      ready: d => d.classList.add('largo'),
    });
    if (!go) return;
    r = await api('POST', path, { comunque: true });
  }
  withUndo(t('Ripristinato: {t}', { t: what }), r, b.id);
  redraw();
}

recordSection({
  id: 'cronologia', title: () => t('Cronologia'), rare: true,
  // who opens the library from another device of the house does not get it
  when: () => !inside.is,
  load: b => get(`/books/${b.id}/history`),
  empty: (b, d) => !d.total,
  draw: (b, d) => d.total ? h`<p>${t('Le modifiche ai dati di questa scheda, dalla più recente. Ogni campo si può riportare a com’era prima.')}</p><ol class="storia">${rows(d)}</ol><div class="azioni">${more(d)}</div>` : h`<p>${t('Nessuna modifica registrata.')}</p>`,
  wire: (box, b, d, redraw) => {
    const row = id => d.items.flatMap(g => g.campi).find(c => c.id === +id);
    box.addEventListener('click', async e => {
      const el = e.target.closest('[data-riga],[data-gruppo],[data-leggi],[data-altri]');
      if (!el) return;
      try {
        if (el.dataset.altri != null) {
          const next = await get(`/books/${b.id}/history`, { page: d.page + 1 });
          d.page = next.page; d.total = next.total; d.items.push(...next.items);
          put($('.storia', box), rows(d)); put($('.storia + .azioni', box), more(d));
        } else if (el.dataset.gruppo) await back(b, `/books/${b.id}/history/group/${el.dataset.gruppo}/restore`, b.titolo, redraw);
        else if (el.dataset.riga) await back(b, `/books/${b.id}/history/${el.dataset.riga}/restore`, name(row(el.dataset.riga).campo), redraw);
        else {
          // a long text, whole, as it was and as it became: side by side where there is room
          const c = row(el.dataset.leggi), can = open(c);
          const go = await ask({
            title: name(c.campo), ok: can ? t('Ripristina') : t('Chiudi'),
            body: h`<div class="confronto">${[[t('Prima'), c.prima], [t('Dopo'), c.dopo]].map(([w, v]) => h`<div><small>${w}</small><p class="testo" dir="auto">${say(c.campo, v)}</p></div>`)}</div>`,
            ready: x => x.classList.add('largo'),
          });
          if (go && can) await back(b, `/books/${b.id}/history/${c.id}/restore`, name(c.campo), redraw);
        }
      } catch (x) { fail(x); }
    });
  },
});
