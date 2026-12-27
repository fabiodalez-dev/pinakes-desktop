// What leaves the library because somebody wants to show it: a picture of a book just finished, the card of an item as text. Nothing is sent: it is saved, or copied.
import { $, ask, by, checkbox, count, coverUrl, field, h, HOUSE, kindName, people, ROLES, savePicture, shown, starry, statesOf, t, toast } from './lib.js';
import { length } from './books.js';
import { span } from './diary.js';
import { colourOf } from './motion.js';

// ---- the picture ----
const SIZES = { quadrata: [1080, 1080], verticale: [1080, 1920], orizzontale: [1200, 630] };
const INK = '#1b1720', SOFT = '#4c4552', STAR = '#d70161', SERIF = 'Fraunces, Georgia, serif', SANS = 'Geist, system-ui, sans-serif';
/** The picture is on light paper, whatever the theme of the window. */
const onPaper = c => c?.replace('var(--lume)', '89%') ?? 'hsl(300 8% 93%)';
const load = src => new Promise(ok => { const i = new Image(); i.crossOrigin = 'anonymous'; i.onload = () => ok(i); i.onerror = () => ok(null); i.src = src; });
/** The words in lines of a given width, the last one cut when there is no more room. */
function lines(x, text, width, most) {
  const out = [''];
  for (let w of text.split(/\s+/).filter(Boolean)) {
    // a word longer than the line goes on in the next one
    while (x.measureText(w).width > width) { let n = w.length - 1; while (n > 1 && x.measureText(w.slice(0, n)).width > width) n--; if (out.at(-1)) out.push(''); out[out.length - 1] = w.slice(0, n); out.push(''); w = w.slice(n); }
    const longer = (out.at(-1) + ' ' + w).trim();
    if (x.measureText(longer).width <= width) out[out.length - 1] = longer; else out.push(w);
  }
  if (out.length <= most) return out;
  let last = out[most - 1];
  while (last && x.measureText(last + '…').width > width) last = last.slice(0, -1);
  return [...out.slice(0, most - 1), last.trimEnd() + '…'];
}
/** Draws on `k` what was chosen: the cover above the words, or beside them where the picture is wide. */
function draw(k, [W, H], cover, paper, words) {
  Object.assign(k, { width: W, height: H });
  const x = k.getContext('2d'), P = Math.round(Math.min(W, H) * 0.085), side = W > H, u = Math.min(W, H) / 1080 * (side ? 1.35 : 1);
  x.fillStyle = paper; x.fillRect(0, 0, W, H);
  const size = (w, h) => { const r = Math.min(w / cover.width, h / cover.height); return [cover.width * r, cover.height * r]; };
  let cw = 0, ch = 0;
  if (cover && side) [cw, ch] = size(W * 0.4, H - 2 * P);
  const width = side && cover ? W - 3 * P - cw : W - 2 * P;
  // the longest words give way first, until all is in
  let blocks, tall;
  for (let room = 14; room > 0; room--) {
    blocks = words.map(([text, px, face, colour, quote]) => { const font = `${quote ? 'italic ' : ''}${face === SERIF ? 500 : 400} ${Math.round(px * u)}px ${face}`; x.font = font; return { font, colour, high: px * u * 1.28, gap: (quote ? 34 : 14) * u, l: lines(x, text, width, quote ? room : 3) }; });
    tall = blocks.reduce((a, b) => a + b.gap + b.high * b.l.length, 0);
    if (tall <= H - 2 * P - (cover && !side ? H * 0.36 : 0)) break;
  }
  if (cover && !side) [cw, ch] = size(W - 2 * P, Math.min(H * 0.58, H - 2 * P - tall - 30 * u));
  let y = side ? (H - tall) / 2 : (H - tall - (cover ? ch + 30 * u : 0)) / 2;
  if (cover) {
    const at = side ? [P, (H - ch) / 2] : [(W - cw) / 2, y];
    x.save(); x.shadowColor = 'rgb(27 23 32 / .35)'; x.shadowBlur = 40 * u; x.shadowOffsetY = 16 * u; x.drawImage(cover, ...at, cw, ch); x.restore();
    if (!side) y += ch + 30 * u;
  }
  x.textAlign = side ? 'left' : 'center'; x.textBaseline = 'middle';
  for (const b of blocks) {
    y += b.gap; x.font = b.font; x.fillStyle = b.colour;
    for (const l of b.l) { x.fillText(l, side ? W - P - width : W / 2, y + b.high / 2); y += b.high; }
  }
}
/** A picture of an item one has finished, seen while one chooses what is in it. */
export async function pictureDialog(b, d) {
  const quotes = d.appunti.filter(n => n.citazione), done = d.letture.find(r => r.fine && !r.abbandonata), when = done && span(done);
  const [cover, paper] = await Promise.all([b.copertina ? load(coverUrl(b) + '&colori=1') : null, colourOf(b), ...['500 40px Fraunces', 'italic 500 40px Fraunces', '400 40px Geist'].map(f => document.fonts.load(f))]);
  const name = `${b.titolo} - ${t(statesOf(b.tipo_media).letto)}`;
  let k;
  const blob = () => new Promise(ok => k.toBlob(ok, 'image/png'));
  if (await ask({
    title: t('Un’immagine da condividere'), ok: t('Salva l’immagine'),
    body: h`<canvas class="mostra" role="img" aria-label="${t('Anteprima dell’immagine')}"></canvas>
      <div class="griglia">${field('formato', t('Misura'), 'quadrata', { options: [['quadrata', t('Quadrata, 1080 × 1080')], ['verticale', t('Verticale, 1080 × 1920')], ['orizzontale', t('Orizzontale, 1200 × 630')]] })}${quotes.length ? field('citazione', t('Citazione'), '', { options: [['', t('Nessuna')], ...quotes.map(n => [n.id, n.testo.length > 60 ? n.testo.slice(0, 60) + '…' : n.testo])] }) : ''}</div>
      <div class="spunte">${cover ? checkbox('copertina', t('Copertina'), true) : ''}${b.rating ? checkbox('voto', t('Voto'), true) : ''}${when ? checkbox('date', t('Date'), true) : ''}</div>
      <p>${t('L’immagine si salva o si copia: non viene inviata a nessuno.')} <button type="button" class="link" data-copia>${t('Copia l’immagine')}</button></p><p role="status" class="sr"></p>`,
    ready: w => {
      const f = $('form', w), v = f.elements;
      k = $('canvas', w);
      const show = () => draw(k, SIZES[v.formato.value], v.copertina?.checked && cover, onPaper(paper), [
        [b.titolo, 64, SERIF, INK], by(b) && [by(b), 38, SERIF, SOFT], v.voto?.checked && [starry(b.rating), 46, SANS, STAR],
        v.date?.checked && [`${t(statesOf(b.tipo_media).letto)}: ${when}`, 28, SANS, SOFT], v.citazione?.value && [`“${quotes.find(n => n.id === +v.citazione.value).testo}”`, 40, SERIF, INK, true],
      ].filter(Boolean));
      f.addEventListener('change', show); show();
      $('[data-copia]', w).onclick = async () => {
        const say = $('[role=status]', w); say.classList.remove('sr');
        // the picture is promised, not awaited: a WebKit window lets one copy only in the moment of the click
        try { await navigator.clipboard.write([new ClipboardItem({ 'image/png': blob() })]); say.textContent = t('Immagine copiata.'); }
        catch { say.textContent = t('Copia dell’immagine non disponibile su questo dispositivo: usa Salva.'); }
      };
    },
    submit: async () => { if (!await savePicture(await blob(), name)) throw new Error(t('Nessuna modifica salvata.')); },
  })) toast(t('Immagine salvata.'));
}

// ---- the card, as text ----
/** What the sign means in Markdown is taken away from it; so is what it means at the start of a line. */
const md = s => String(s).split(/\n\s*\n/).map(p => p.split('\n').map(l => l.trim().replace(/[\\`*_[\]<>~|#&$]/g, '\\$&').replace(/^([-+=])/, '\\$1').replace(/^(\d+)([.)])/, '$1\\$2')).join('  \n')).join('\n\n');
const facts = b => [
  ...Object.keys(ROLES).filter(r => r !== 'principale').map(r => [t(ROLES[r]), people(b, r).map(shown).join(', ')]),
  [t('Tipo'), b.tipo_media === 'libro' ? '' : kindName(b.tipo_media)], [t(HOUSE[b.tipo_media] || 'Editore'), b.editori.map(e => e.nome).join(', ')], [t('Anno'), b.anno_pubblicazione], [t('Edizione'), b.edizione],
  [t('Collana'), b.collana && `${b.collana}${b.numero_serie ? ` · ${b.numero_serie}` : ''}`], [t('Genere'), b.genere_percorso.map(g => g.nome).join(' › ')], [t('Lingua'), b.lingua],
  [t('Pagine'), b.numero_pagine && count(b.numero_pagine)], [t('Durata'), b.durata_minuti && length(b.durata_minuti)], [t('Formato'), b.formato], ['ISBN', b.isbn13 || b.isbn10], ['EAN', b.ean === b.isbn13 ? '' : b.ean],
].filter(x => x[1]);
const FORMS = {
  html: (b, vote, review) => {
    const text = s => h`${String(s).split(/\n{2,}/).map(p => h`<p>${p.split('\n').map((l, i) => h`${i ? h`<br>` : ''}${l}`)}</p>\n`)}`;
    return h`<article>\n<h2>${b.titolo}</h2>\n${b.sottotitolo ? h`<p>${b.sottotitolo}</p>\n` : ''}${by(b) ? h`<p>${by(b)}</p>\n` : ''}<dl>\n${facts(b).map(([k, v]) => h`<dt>${k}</dt><dd>${v}</dd>\n`)}</dl>\n${b.descrizione ? text(b.descrizione) : ''}${vote ? h`<p>${t('Voto')}: ${t('{n} su 5', { n: count(vote) })}</p>\n` : ''}${review ? h`<h3>${t('Recensione')}</h3>\n${text(review)}` : ''}</article>\n`.s;
  },
  markdown: (b, vote, review) => [`## ${md(b.titolo)}`, b.sottotitolo && md(b.sottotitolo), by(b) && md(by(b)), facts(b).map(([k, v]) => `- **${md(k)}:** ${md(v)}`).join('\n'), b.descrizione && md(b.descrizione), vote && `**${md(t('Voto'))}:** ${md(t('{n} su 5', { n: count(vote) }))}`, review && `### ${md(t('Recensione'))}\n\n${md(review)}`].filter(Boolean).join('\n\n') + '\n',
};
/** The card of an item, to paste in a page or in a message. No picture and no address: they are of this computer. */
export async function cardDialog(b) {
  if (await ask({
    title: t('Copia la scheda'), ok: t('Copia'),
    body: h`${field('formato', t('Formato'), 'html', { options: [['html', 'HTML'], ['markdown', 'Markdown']] })}<div class="spunte">${b.rating ? checkbox('voto', t('Voto'), false) : ''}${b.review ? checkbox('recensione', t('Recensione'), false) : ''}</div>${field('testo', t('Anteprima'), '', { area: 1, attrs: 'readonly spellcheck="false"' })}`,
    ready: w => {
      const f = $('form', w), v = f.elements, show = () => { v.testo.value = FORMS[v.formato.value](b, v.voto?.checked && b.rating, v.recensione?.checked && b.review); };
      f.addEventListener('change', show); show();
    },
    submit: async (v, f) => { try { await navigator.clipboard.writeText(f.elements.testo.value); } catch { f.elements.testo.select(); if (!document.execCommand('copy')) throw new Error(t('Copia non riuscita: seleziona il testo e copialo manualmente.')); } },
  })) toast(t('Scheda copiata.'));
}

// One local image per visible page. A quote is included only by an explicit choice.
export async function reviewImage(books, title, dates, quote) {
  const covers = await Promise.all(books.map(b => b.copertina ? load(coverUrl(b, true) + '&colori=1') : null));
  await document.fonts.ready;
  let canvas;
  const saved = await ask({
    title: t('Anteprima'), ok: t('Salva l’immagine'),
    body: h`<canvas class="mostra" role="img" aria-label="${t('Anteprima dell’immagine')}"></canvas><p>${t('L’immagine si salva o si copia: non viene inviata a nessuno.')}</p>`,
    ready: w => {
      canvas = $('canvas', w);
      canvas.width = canvas.height = 1440;
      const x = canvas.getContext('2d');
      x.fillStyle = '#f6f1e8'; x.fillRect(0, 0, 1440, 1440);
      x.fillStyle = STAR; x.font = '600 29px ' + SANS; x.fillText('PINAKES', 78, 89);
      x.fillStyle = INK; x.font = '500 67px ' + SERIF; x.fillText(title, 74, 185, 1280);
      x.textAlign = 'right'; x.font = '400 31px ' + SANS; x.fillText(dates, 1362, 89, 900);
      x.fillRect(78, 230, 1284, 2);
      x.textAlign = 'left';
      if (quote) {
        let size = 68, words;
        do {
          size -= 2;
          x.font = '500 ' + size + 'px ' + SERIF;
          words = lines(x, '“' + quote.testo.slice(0, 3000) + '”', 1220, Math.floor(850 / (size * 1.25)));
        } while (words.at(-1).endsWith('…') && size > 36);
        const y = 735 - (words.length - 1) * size * 0.625;
        words.forEach((s, i) => x.fillText(s, 100, y + i * size * 1.25));
        x.font = '500 43px ' + SERIF; x.fillText(quote.titolo, 100, 1260, 1220);
        x.font = '400 32px ' + SANS; x.fillText([quote.autore, quote.pagina].filter(Boolean).join(' · '), 100, 1320, 1220);
        return;
      }
      const cols = Math.min(books.length, Math.ceil(Math.sqrt(books.length * 1.5)));
      const rows = Math.ceil(books.length / cols), dx = 1320 / cols, dy = 1120 / rows;
      books.forEach((b, i) => {
        const image = covers[i], ratio = image ? image.width / image.height : 2 / 3;
        const height = Math.min(dy - 26, (dx - 26) / ratio), width = height * ratio;
        const first = Math.floor(i / cols) * cols;
        const cx = 720 + (i % cols + 0.5 - Math.min(cols, books.length - first) / 2) * dx;
        const top = 260 + (Math.floor(i / cols) + 0.5) * dy - height / 2;
        x.save(); x.translate(cx - width / 2, top);
        x.shadowColor = '#291e2540'; x.shadowBlur = 14; x.shadowOffsetY = 8;
        if (image) x.drawImage(image, 0, 0, width, height);
        else {
          x.fillStyle = ['#164544', '#56253f', '#23294c', '#9c3928'][b.id % 4];
          x.fillRect(0, 0, width, height);
          x.shadowColor = 'transparent'; x.fillStyle = '#fff2d6';
          x.font = '500 ' + width * 0.112 + 'px ' + SERIF;
          lines(x, b.titolo, width * 0.82, 6).forEach((s, n) => x.fillText(s, width * 0.09, width * (0.22 + n * 0.135)));
          x.font = '400 ' + width * 0.075 + 'px ' + SANS;
          x.fillText(b.autore || '', width * 0.09, height - width * 0.11, width * 0.82);
        }
        x.restore();
      });
    },
    submit: async () => {
      const blob = await new Promise(ok => canvas.toBlob(ok, 'image/png'));
      if (!blob || !await savePicture(blob, title + ' ' + dates)) throw new Error(t('Nessuna modifica salvata.'));
    },
  });
  if (saved) toast(t('Immagine salvata.'));
}
