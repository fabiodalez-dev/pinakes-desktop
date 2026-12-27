// Fields shared by related media. A populated field survives a change of kind.
import { $, $$, field, h, t } from './lib.js';

const fields = () => [
  ['titolo_originale', t('Titolo originale'), 'libro audiolibro dvd videogioco fumetto gioco'],
  ['prima_uscita', t('Prima pubblicazione'), 'libro audiolibro dvd videogioco fumetto gioco disco'],
  ['soggetti', t('Soggetti'), 'libro audiolibro fumetto gioco videogioco altro'],
  ['ambientazione', t('Ambientazione'), 'libro audiolibro fumetto dvd videogioco'],
  ['periodo', t('Periodo storico'), 'libro audiolibro fumetto dvd altro'],
  ['indice', t('Indice dei contenuti'), 'libro audiolibro'],
  ['legatura', t('Legatura'), 'libro fumetto'],
  ['illustrazioni', t('Illustrazioni'), 'libro fumetto'],
  ['copertinista', t('Autore della copertina'), 'libro audiolibro fumetto'],
  ['bid', t('Codice SBN'), 'libro audiolibro fumetto'],
  ['bni', t('Numero BNI'), 'libro audiolibro fumetto'],
  ['doi', 'DOI', 'libro audiolibro fumetto'],
  ['pubblico', t('Pubblico di riferimento'), 'libro audiolibro fumetto dvd videogioco'],
  ['generi', t('Generi'), 'disco audiolibro dvd videogioco gioco'],
  ['stili', t('Stili musicali'), 'disco'],
  ['tipo_uscita', t('Tipo di pubblicazione'), 'disco'],
  ['supporti', t('Numero di supporti'), 'disco audiolibro dvd'],
  ['velocita', t('Velocità di riproduzione'), 'disco'],
  ['canali', t('Canali audio'), 'disco audiolibro dvd'],
  ['matrice', t('Matrice e incisioni'), 'disco'],
  ['confezione', t('Confezione'), 'disco dvd videogioco gioco'],
  ['stampa', t('Stabilimento di stampa'), 'disco'],
  ['produttori', t('Produttori'), 'disco audiolibro dvd videogioco'],
  ['formato_audio', t('Formato audio'), 'audiolibro dvd'],
  ['versione_audio', t('Versione integrale o ridotta'), 'audiolibro'],
  ['capitoli', t('Numero di capitoli'), 'audiolibro'],
  ['studio_audio', t('Studio di registrazione'), 'audiolibro'],
  ['sceneggiatura', t('Sceneggiatura'), 'dvd videogioco'],
  ['fotografia', t('Direzione della fotografia'), 'dvd'],
  ['montaggio', t('Montaggio'), 'dvd'],
  ['musiche', t('Musiche'), 'dvd videogioco'],
  ['lingue_audio', t('Lingue audio'), 'audiolibro dvd videogioco'],
  ['formato_video', t('Formato video'), 'dvd'],
  ['proporzioni', t('Rapporto d’aspetto'), 'dvd'],
  ['stagioni', t('Stagioni'), 'dvd'],
  ['episodi', t('Episodi'), 'dvd'],
  ['data_copertina', t('Data di copertina'), 'fumetto'],
  ['squadre', t('Gruppi di personaggi'), 'fumetto'],
  ['luoghi', t('Luoghi della storia'), 'fumetto'],
  ['variante', t('Variante di copertina'), 'fumetto'],
  ['colore', t('Colore o bianco e nero'), 'fumetto dvd'],
  ['modalita', t('Modalità di gioco'), 'videogioco gioco'],
  ['motore', t('Motore grafico'), 'videogioco'],
  ['distributore', t('Distributore'), 'videogioco dvd'],
  ['requisiti', t('Requisiti di sistema'), 'videogioco'],
  ['meccaniche', t('Meccaniche di gioco'), 'gioco videogioco'],
  ['espansioni', t('Espansioni'), 'gioco videogioco'],
  ['gioco_base', t('Gioco base'), 'gioco videogioco'],
  ['componenti', t('Componenti'), 'gioco'],
  ['regole', t('Lingua del regolamento'), 'gioco'],
  ['categoria', t('Tipo di oggetto'), 'altro'],
  ['materiale', t('Materiali'), 'altro'],
  ['tecnica', t('Tecnica'), 'altro'],
  ['fabbricante', t('Fabbricante'), 'altro'],
  ['modello', t('Modello'), 'altro'],
  ['seriale', t('Numero di serie dell’oggetto'), 'altro'],
  ['origine', t('Luogo di origine'), 'altro'],
  ['diritti', t('Diritti e licenza'), 'altro'],
];
export const names = () => Object.fromEntries(fields().map(([k, label]) => [k, label]));
export const specifics = b => h`<fieldset id="specifici"><legend>${t('Dati specifici')}</legend><div class="griglia">
  ${fields().map(([k, label, kinds]) => h`<div data-tipi="${kinds}" class="${k === 'indice' ? 'due' : ''}">${field('extra_' + k, label, b.extra?.[k], { area: k === 'indice', attrs: k === 'indice' ? 'maxlength="20000"' : 'maxlength="500"' })}</div>`)}
</div></fieldset>`;
export function showSpecifics(form, kind, all) {
  const panel = $('#specifici', form);
  for (const box of $$('[data-tipi]', panel)) {
    box.hidden = !all && !box.dataset.tipi.split(' ').includes(kind) && !$('[name]', box).value;
  }
  panel.hidden = !$('[data-tipi]:not([hidden])', panel);
}
export const specificRows = b => fields().filter(([k]) => b.extra?.[k]).map(([k, label]) => [label, b.extra[k]]);
