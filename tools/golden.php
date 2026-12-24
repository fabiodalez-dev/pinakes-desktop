<?php
/**
 * Runs the original Pinakes (PHP) functions and records their answers, so that the Rust
 * port can be compared with them: php tools/golden.php /path/to/pinakes > core/tests/golden.json
 */
declare(strict_types=1);
$root = rtrim($argv[1] ?? '', '/');
require $root . '/vendor/autoload.php';
if (!function_exists('__')) { function __(string $s, ...$a): string { return $a ? vsprintf($s, $a) : $s; } }
require_once $root . '/storage/plugins/dewey-editor/classes/DeweyValidator.php';

use App\Support\{IsbnFormatter as I, AuthorNormalizer as A, AuthorName, ExactSearch as X, MediaLabels as M, PublicationPlace as P, EditionStatement as E, DescriptionText as D};

$isbns = ['978-88-07-90038-9','9788807900389','8807900386','88-07-90038-6','080442957X','080442957x','0-8044-2957-X','X804429570','9791032712344','9791280000019','979-12-80000-01-9','9788807900380','5099902894225','0720642442524','720642442524','','abc','ISBN 978 88 07 90038 9','ISBN-13: 9788807900389','ISBN-10 8807900386','978.88.07.90038.9','978–88–07–90038–9','12345678','97888079003899','9780140328721','0140328726','isbn8807900386',"9788807900389\n",'978 8807900389 x','4006381333931','9780000000002','036000291452','0-36000-29145-2','ABC036000291452',"036000\n291452","\t036000291452",'9788804671664 ','８807900386'];
$names = ['Eco, Umberto','Umberto Eco','UMBERTO ECO','ECO, UMBERTO','Pirandello, Luigi <1867-1936>','LEONARDO DA VINCI','LUDWIG VAN BEETHOVEN','Beethoven, Ludwig van','DE ANDRÉ, FABRIZIO','ÉMILE ZOLA','García Márquez, Gabriel','  Italo   Calvino ','Calvino,','&',',','"Müller"','"Müller, Hans"','«Böll, Heinrich»',"O'BRIEN","FLANN O'BRIEN","D'ANNUNZIO, GABRIELE",'JEAN-PAUL SARTRE','SAINT-EXUPÉRY, ANTOINE DE','J.R.R. TOLKIEN','J. R. R. TOLKIEN','TOLKIEN, J.R.R.','UNO','DUE!','ŁEM, STANISŁAW','村上春樹','Достоевский, Фёдор','ДОСТОЕВСКИЙ','Straße','STRASSE, KARL','Bjørn Ærø','Martin Luther King, Jr.','<1900->','Plato <428-348 a.C.>','Wu Ming 1','MCCARTHY, CORMAC',"tab\there",'SMITH (EDITOR)','ANNA MARIA ORTESE','M. L. KING','4 HERO',"L’ÉTRANGER",'IBSEN,HENRIK','a, b, c','É','ABCD'];
$queries = ['müller','"müller"','"Il nome" rosa','rosa "Il nome','“Böll” rosa','«perché no»','7" single','12” vinyl','""','"','  ','a "b" c "d e"','il  nome   della','"  spazi   dentro "','foo"bar','2001"','"2001"','„Größe“','5 " x','eco umberto','100% _x\\','١"','"a""b"','3""','x 3" "y"'];
$formats = ['','cartaceo','Brossura','Rilegato','paperback','Hardcover','CD','cd audio','cd_audio','CD Audio','CD-ROM','cdrom','LP','help','Vinile 180g','2 LP','DVD','Blu-ray','blu ray','blu_ray','4K UHD','4k ultra hd','VHS','videocassetta','CD + DVD','DVD + CD','VHS + audiocassetta','VHS cassetta','audiobook CD','Audiolibro','ebook','eBook','Music score','Sheet music','Musik','other','altro formato','compact disc','musicassetta','Videocassette PAL','UHD','Libro','film','Movies','Book','board book','DVD-ROM','cd-rom + dvd','LP+CD','digitale','rivista','CD_ROM DVD','cd rom','musica','Blu-ray + LP'];
$places = ['Milano','Milano :','[Milano]','[S.l.]','S.l.','s. l.','London [u.a.]','London [u.a','Paris [etc.]','[London?]','Milano ; Roma','Roma [etc','[Kbh.','sine loco','Place of publication not identified','Luogo non identificato','o. O.','New York, N.Y.','Torino ,','','  Napoli  ','Bologna / ','ohne Ort','Lieu de publication non identifié','Firenze ]','[S.l.] :','Madrid (España)','Wien [usw.]'];
$editions = ['1. ed.','[1. ed.]','[Rev. ed.].','2. ed. /','3rd ed. ;','','  Prima   edizione ','13','[2. ed.','Ed. speciale =','1. ed. nella UE','[Nuova ed.] :'];
$descs = ['','plain','<p>Uno</p><p>Due</p>','a<br>b<br/>c','<ul><li>x</li><li>y</li></ul>','Tom &amp; Jerry &egrave; &quot;qui&quot; &#039;','a&nbsp;b','<b>grassetto</b> <i>corsivo</i>',"riga\r\n\r\n\r\n\r\nfine",'2 < 3 e 5 > 4','<h2>Titolo</h2>testo','&lt;script&gt;','<script>alert(1)</script>ok','<a href="x>y">link</a>','<!-- c -->dopo',"  a \t b  ",'<div class="q">d</div>','x &hellip; y &mdash; z','<table><tr><td>1</td><td>2</td></tr></table>'];
$dewey = ['823.91409','973.0496073','616.8588200','599.93','800','810','813','813.123456789012','82','823.','823.a1','1234','823.1234567890123','','8a3',' 823','000','001','010','100.1',"823\n",'853.914'];
$csvLang = ['','it','IT','Italiano','ITALIANO','inglese','English, German','english,english','klingon','en, fr, sardo','greco','latin','中文','antico slavo ecclesiastico',' de ',','];
$csvPrice = ['12.50','12,50','€ 12,50','1.234,56','1,234.56','12.50 EUR','','abc','-5','1.234','0','12,','EUR','1 000,00','1.2.3'];
$heads = ['id','Título','ANNÉE','NUMÉRO DE SÉRIE','Schlagwörter','übersetzer','ØNSKET','isbn','ISBN-13',' Editor ','editor','publisher','Year','Tags','collections','sconosciuta','Primary Author','Other Call Number','List Price','media','type','barcode'];

$csv = (new ReflectionClass(App\Controllers\CsvImportController::class))->newInstanceWithoutConstructor();
$priv = static function (string $m, ...$args) use ($csv) {
    $r = new ReflectionMethod($csv, $m);
    try { return $r->invoke($csv, ...$args); } catch (Throwable $e) { return ['error' => true]; }
};
$map = static function (array $in, callable $f): array { $o = []; foreach ($in as $i) { $o[] = [$i, $f((string) $i)]; } return $o; };

$dv = new DeweyValidator();
$rows = [];
foreach ([
    ['titolo' => "'=SUM(A1)", 'autori' => 'Eco, Umberto; Calvino, Italo', 'isbn13' => '978-88-07-90038-9', 'copie_totali' => '3', 'prezzo' => '12,50', 'is_desiderata' => 'SÌ', 'tipo_media' => 'CD'],
    ['titolo' => ' T ', 'primary_author' => 'A', 'secondary_author' => 'B', 'autori' => 'B|C', 'ean' => '720642442524', 'lingua' => 'inglese'],
    ['titolo' => '', 'isbn10' => '8807900386', 'isbn13' => '9788807900380', 'copie_totali' => '0', 'anno_pubblicazione' => '-350', 'numero_pagine' => '288 p.'],
    ['titolo' => "'normale", 'co_autori' => 'X; Y', 'traduttore' => '', 'parole_chiave' => 'a, b', 'classificazione_dewey' => '853'],
    ['titolo' => 'Articolo', 'tipo_media' => 'journal_article'],
    ['titolo' => 'Cap', 'record_type' => 'book_chapter'],
] as $r) { $rows[] = [$r, $priv('parseCsvRow', $r)]; }

echo json_encode([
    'isbn_clean' => $map($isbns, fn($s) => I::clean($s)),
    'isbn_valid10' => $map($isbns, fn($s) => I::isValidIsbn10($s)),
    'isbn_valid13' => $map($isbns, fn($s) => I::isValidIsbn13($s)),
    'isbn_to13' => $map($isbns, fn($s) => I::isbn10ToIsbn13($s)),
    'isbn_to10' => $map($isbns, fn($s) => I::isbn13ToIsbn10($s)),
    'isbn_variants' => $map($isbns, fn($s) => [I::bookVariants($s)['isbn10'] ?? null, I::bookVariants($s)['isbn13'] ?? null]),
    'isbn_typed' => $map($isbns, fn($s) => I::typedIsbn($s)),
    'csv_isbn' => $map($isbns, fn($s) => $priv('normalizeIsbn', $s)),
    'csv_ean' => $map($isbns, fn($s) => $priv('normalizeEan', $s)),
    'author_normalize' => $map($names, fn($s) => A::normalize($s)),
    'author_search' => $map($names, fn($s) => A::toSearchForm($s)),
    'author_invert' => $map($names, fn($s) => AuthorName::invert($s)),
    'author_display' => array_map(fn($p) => [$p, AuthorName::display(['nome' => $p[0], 'pseudonimo' => $p[1]])], [['Eric Blair','George Orwell'],['Eco',''],['','Banksy'],['Eco','Eco'],['Eco',' Eco '],['eco','Eco'],['','']]),
    'author_match' => array_map(fn($p) => [$p, A::match($p[0], $p[1])], [['Eco, Umberto','umberto eco'],['Levi Primo','Primo Levi'],['Carlo Levi','Primo Levi'],['García Márquez, Gabriel','Gabriel Garcia Marquez'],['','x'],['STRASSE','Straße']]),
    'tokenize' => $map($queries, fn($s) => X::tokenize($s)),
    'parse_filter' => $map($queries, fn($s) => X::parseFilter($s)),
    'media_normalize' => $map($formats, fn($s) => M::normalizeTipoMedia($s)),
    'media_infer' => $map($formats, fn($s) => M::inferTipoMedia($s)),
    'place' => $map($places, fn($s) => P::clean($s)),
    'edition' => $map($editions, fn($s) => E::clean($s)),
    'plain' => $map($descs, fn($s) => D::toPlain($s)),
    'dewey_valid' => $map($dewey, fn($s) => $dv->isValidCode($s)),
    'dewey_level' => $map($dewey, fn($s) => $dv->levelForCode($s)),
    'dewey_parent' => $map(array_filter($dewey, fn($c) => $dv->isValidCode((string) $c)), fn($s) => $dv->getParentCode($s)),
    'csv_language' => $map($csvLang, fn($s) => $priv('validateLanguage', $s)),
    'csv_price' => $map($csvPrice, fn($s) => $priv('validatePrice', $s)),
    'csv_headers' => $map($heads, fn($s) => $priv('mapColumnHeaders', [$s])[0]),
    'csv_row' => $rows,
], JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_PRETTY_PRINT | JSON_THROW_ON_ERROR);
