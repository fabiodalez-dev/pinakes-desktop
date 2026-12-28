// What the long pages share: the index that follows the page, the sections that open and close and remember it, the menu of what is done
// less often, and the sections that other modules add to the page of an item.
import { $, $$, h, icon, put, t } from './lib.js';

// ---- the index -----------------------------------------------------------------
/** The buttons of an index and the chooser that takes their place in a narrow window. `list`: `[id, title, class]` from the top of the page. */
export const indexLinks = list => h`<div>${list.map(([id, title, cls]) => h`<button type="button" data-sezione="${id}" class="${cls || ''}"><span>${title}</span></button>`)}</div><select aria-label="${t('Sezioni')}">${list.map(([id, title]) => h`<option value="${id}">${title}</option>`)}</select>`;
/** An index that follows the page. `index` holds a button `[data-sezione]` for each section, in the order of `ids`, and may hold the chooser
 *  that takes their place in a narrow window; `sec(id)` is the section, `beside` what the index stands next to in a wide one. `still()` says
 *  when the chooser is to be left as it is. With `one` Tab meets only the button of the place the page is at, and the arrows reach the others.
 *  Gives back `active()`, which reads the place again, `reach(id, target)`, which goes there, and `stop()`. */
export function follow(index, { ids, sec, beside, still = () => false, one = false }) {
  const main = $('#main'), links = $$('[data-sezione]', index), select = $('select', index);
  let spot = null, landed = -1;
  const across = () => Math.abs(index.getBoundingClientRect().left - beside.getBoundingClientRect().left) < 2;
  // a narrow window has the index across the top, stuck under the padding of the page, and the sections pass beneath it
  const lead = () => across() ? parseFloat(getComputedStyle(main).paddingTop) + index.getBoundingClientRect().height : 0;
  const active = () => {
    if (!index.isConnected) return;
    // moved by hand, the page is read again from where it is
    if (landed >= 0 && Math.abs(main.scrollTop - landed) > 40) { landed = -1; spot = null; }
    const edge = main.getBoundingClientRect().top + lead() + 90;
    // the lowest one that has come up to the edge; of two side by side, the first. One that is not drawn has no place
    let n = -1, low = -Infinity, last = 0;
    ids.forEach((id, i) => {
      const s = sec(id);
      if (!s?.getClientRects().length) return;
      const top = s.getBoundingClientRect().top;
      if (n < 0 || top <= edge && top > low) { n = i; low = Math.min(top, edge); }
      last = i;
    });
    n = Math.max(n, 0);
    // near the end the last sections never come up to the edge: the one just asked for is marked, the last one at the very end
    const asked = ids.indexOf(spot);
    if (asked > n) n = asked;
    else if (spot == null && main.scrollTop > 0 && main.scrollTop + main.clientHeight >= main.scrollHeight - 1) n = last;
    if (select && !still() && document.activeElement !== select) select.value = ids[n];
    links.forEach((b, i) => { if (i === n) b.setAttribute('aria-current', 'location'); else b.removeAttribute('aria-current'); if (one) b.tabIndex = i === n ? 0 : -1; });
  };
  const reach = (id, target) => { main.scrollTop += (target ?? sec(id)).getBoundingClientRect().top - main.getBoundingClientRect().top - lead() - 8; landed = main.scrollTop; spot = id; };
  $('div', index).onkeydown = e => {
    const seen = links.filter(b => !b.hidden), i = seen.indexOf(document.activeElement), to = { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: seen.length - 1 }[e.key];
    if (i < 0 || to == null || !seen[to]) return;
    e.preventDefault(); seen[to].focus();
  };
  main.addEventListener('scroll', active);
  return { active, reach, stop: () => main.removeEventListener('scroll', active) };
}

// ---- sections that open and close ------------------------------------------------
const KEEP = 'pinakes-sezioni', ALL = 'pinakes-tutto-aperto';
const kept = () => { try { return JSON.parse(localStorage.getItem(KEEP)) || {}; } catch { return {}; } };
/** Everything open, as the pages were before they had sections to close: chosen in the index, the same on every page. */
export const allOpen = on => {
  try { if (on === undefined) return localStorage.getItem(ALL) === '1'; localStorage.setItem(ALL, on ? '1' : '0'); } catch { /* a window that keeps nothing starts as new */ }
  return !!on;
};
/** What was opened and closed by hand on the pages of one kind ("scheda:disco"). `was(id)`: true, false, or undefined for what was never touched. */
export const folds = kind => ({
  was: id => { const v = kept()[kind]?.[id]; return v == null ? undefined : !!v; },
  keep: (id, on) => { const m = kept(); (m[kind] ??= {})[id] = on ? 1 : 0; try { localStorage.setItem(KEEP, JSON.stringify(m)); } catch { /* as above */ } },
});
/** The title of a section becomes the button that opens and closes what is under it. A `section` has its title in an `h2`, alone or in a
 *  `.testa` with the actions that stay in sight; a `fieldset` in its `legend`. `change(on)` is told when it is done by hand. */
export function fold(sec, on, change) {
  const title = $(':scope > legend, :scope > h2, :scope > .testa > h2', sec), body = document.createElement('div');
  let head = title.closest('.testa') ?? title;
  if (head.tagName === 'H2') { head = document.createElement('div'); head.className = 'testa'; title.before(head); head.append(title); }
  body.id = sec.id + '-corpo';
  body.append(...[...sec.childNodes].filter(n => n !== head));
  sec.append(body); sec.classList.add('piega');
  put(title, h`<button type="button" aria-expanded="${String(on)}" aria-controls="${body.id}"><span>${title.textContent}</span>${icon('sotto')}</button>`);
  body.hidden = !on;
  const bar = $('button', title), set = v => { bar.setAttribute('aria-expanded', String(v)); body.hidden = !v; };
  bar.onclick = () => { set(body.hidden); change?.(!body.hidden); };
  return { bar, head, body, set, get open() { return !body.hidden; } };
}

// ---- the menu of what is done less often -------------------------------------------
/** `box` holds a button for each thing and is drawn hidden next to `button`, inside one element it is placed from. The arrows, Home and End
 *  move among them; Esc, a click elsewhere and the keyboard going elsewhere close it. A choice closes it before doing its work, so that what
 *  comes back from a window finds the button it came from. It looks and closes as the menus of a loan and of a genre do. */
export function menu(button, box) {
  let shut = () => {};
  const open = () => {
    box.hidden = false; box.classList.remove('fine'); button.setAttribute('aria-expanded', 'true');
    // inside the page on both sides
    const r = box.getBoundingClientRect(), o = $('#main').getBoundingClientRect();
    box.classList.toggle('fine', r.right > o.right || r.left < o.left);
    // a click on one of its buttons, where a button does not take the keyboard, gives it to the page around: that is not going elsewhere
    const away = e => { if (!button.isConnected || !box.contains(e.target) && !button.contains(e.target) && !(e.type === 'focusin' && e.target.contains(box))) shut(); }, esc = e => { if (e.key === 'Escape') { shut(); button.focus(); } };
    document.addEventListener('pointerdown', away); document.addEventListener('focusin', away); document.addEventListener('keydown', esc);
    shut = () => { shut = () => {}; box.hidden = true; button.setAttribute('aria-expanded', 'false'); document.removeEventListener('pointerdown', away); document.removeEventListener('focusin', away); document.removeEventListener('keydown', esc); };
    $('button', box)?.focus({ preventScroll: true }); box.scrollIntoView({ block: 'nearest' });
  };
  button.onclick = () => { if (box.hidden) open(); else shut(); };
  button.onkeydown = e => { if (e.key === 'ArrowDown' && box.hidden) { e.preventDefault(); open(); } };
  box.onkeydown = e => {
    const l = $$('button:not(:disabled)', box), i = l.indexOf(document.activeElement), to = { ArrowDown: (i + 1) % l.length, ArrowUp: (i + l.length - 1) % l.length, Home: 0, End: l.length - 1 }[e.key];
    if (to == null) return;
    e.preventDefault(); l[to].focus();
  };
  box.addEventListener('click', e => { if (e.target.closest('button')) { shut(); button.focus({ preventScroll: true }); } }, true);
}

// ---- sections of the page of an item, from other modules ----------------------------
const added = [];
/** Adds a section to the page where an item is managed (`#/libro/ID`). The page draws it with its own: in the index, with a title that
 *  opens and closes it, and as one line (the title and `add`) when `empty` says that there is nothing in it. To be called once, when the
 *  module is loaded; the module has to be loaded by someone (an `import` in `books.js` or `app.js` is enough).
 *
 *    recordSection({
 *      id: 'altre-edizioni',                                // the id of the <section>, and its name in the index and in what is remembered
 *      title: b => t('Altre edizioni'),                     // the heading; a function, because the language is read after the modules
 *      draw: (b, d) => h`<ul class="righe">…</ul>`,         // what is under the heading
 *      // all the rest can be left out
 *      load: b => get(`/books/${b.id}/editions`),           // what it needs, asked together with the page: it comes back as `d`
 *      empty: (b, d) => !d.items.length,                    // nothing in it: one line, closed
 *      add: (b, d) => h`<button type="button" class="b" data-nuova-voce>${t('Aggiungi una voce')}</button>`, // beside the title, also when closed
 *      wire: (box, b, d, redraw) => { … },                  // once the page is drawn: `box` is the <section>, `redraw()` draws the page again
 *      when: b => !b.is_desiderata,                         // false: this item has no such section
 *      after: 'questa-copia',                               // the id of the section it follows; without it, the last one
 *      rare: true,                                          // closed until it is opened, also with something in it
 *    });
 *
 *  The ids of the page: lettura, posto, copie-mie, gruppi, digitali, allegati, sedute, letture, appunti, foto, tracce, descrizione, edizione,
 *  critica, mercato, librarything, altrove, questa-copia, prestiti, attese. A section written straight into the page as
 *  `<section class="blocco" id="…"><h2>…</h2>…</section>` is found too, and gets the same title and the same place in the index. */
export function recordSection(s) { const i = added.findIndex(x => x.id === s.id); if (i < 0) added.push(s); else added[i] = s; }
export const recordSections = () => added;
