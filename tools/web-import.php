<?php
/**
 * Imports the archive "for Pinakes web" with the real controllers of Pinakes, twice, and writes what arrived in web.json:
 *   php tools/web-import.php <pinakes checkout> <folder of the unpacked archive> <name of a new database>
 * The checkout needs vendor/ and a .env with the MySQL user. The database must not exist: it is created here and removed at the end.
 */
error_reporting(E_ALL & ~E_DEPRECATED);
if ($argc !== 4) { fwrite(STDERR, "php tools/web-import.php <pinakes checkout> <folder> <new database>\n"); exit(2); }
[, $W, $dir, $N] = $argv;
if (!preg_match('/^[A-Za-z0-9_]+$/', $N)) { fwrite(STDERR, "not a name for a database\n"); exit(2); }
$e=parse_ini_string(preg_replace('/^#.*$/m','',file_get_contents("$W/.env")),false,INI_SCANNER_RAW); $q=fn($k)=>trim($e[$k],"\"'");
mysqli_report(MYSQLI_REPORT_ERROR|MYSQLI_REPORT_STRICT);
$db=new mysqli('localhost',$q('DB_USER'),$q('DB_PASS'),'',3306,$q('DB_SOCKET')); $db->set_charset('utf8mb4');
foreach(['DB_HOST'=>'localhost','DB_USER'=>$q('DB_USER'),'DB_PASS'=>$q('DB_PASS'),'DB_NAME'=>$N,'DB_SOCKET'=>$q('DB_SOCKET'),'APP_ENV'=>'testing'] as $k=>$v){$_ENV[$k]=$v;putenv("$k=$v");}
$db->query("CREATE DATABASE $N CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci"); $db->select_db($N);
$run=function($f)use($db){ if($db->multi_query("SET FOREIGN_KEY_CHECKS=0;".file_get_contents($f))) do { if($r=$db->store_result()) $r->free(); } while($db->more_results()&&$db->next_result()); };
$run("$W/installer/database/schema.sql"); $run("$W/installer/database/data_it_IT.sql"); $db->query('SET FOREIGN_KEY_CHECKS=1');
require "$W/vendor/autoload.php"; require_once "$W/app/helpers.php"; $_SESSION=['user'=>['id'=>1,'tipo_utente'=>'admin']];
$rf=new Slim\Psr7\Factory\ServerRequestFactory; $sf=new Slim\Psr7\Factory\StreamFactory;
$json=fn($r)=>json_decode((string)$r->getBody(),true)??['raw'=>(string)$r->getBody(),'s'=>$_SESSION['error']??null];
$up=fn($f,$m)=>new Slim\Psr7\UploadedFile($sf->createStreamFromFile($f),basename($f),$m,filesize($f),0);
echo 'LT: ',json_encode((new App\Support\LibraryThingInstaller($db))->install()),"\n";
$work=sys_get_temp_dir()."/$N"; @mkdir($work); // the importers take the files away
$cp=function()use($dir,$work){foreach(["1-librarything.tsv","2-libri.csv"] as $f) copy("$dir/$f","$work/$f");}; $cp();
$lt=function()use($rf,$sf,$json,$up,$db,$work){ $c=new App\Controllers\LibraryThingImportController;
  $p=$json($c->prepareImport($rf->createServerRequest('POST','/x')->withUploadedFiles(['tsv_file'=>$up("$work/1-librarything.tsv",'text/tab-separated-values')])->withParsedBody([]),new Slim\Psr7\Response)); echo 'prepare ',json_encode($p),"\n";
  for($s=0;$s<($p['total_rows']??0);$s+=2){ $r=$json($c->processChunk($rf->createServerRequest('POST','/x')->withBody($sf->createStream(json_encode(['import_id'=>$p['import_id'],'start'=>$s,'size'=>2]))),new Slim\Psr7\Response,$db)); } echo '  ',json_encode($r??null,JSON_UNESCAPED_UNICODE),"\n"; };
$csv=function()use($rf,$sf,$json,$up,$db,$work){ $c=new App\Controllers\CsvImportController; $b=[]; foreach((new ReflectionClass($c))->getConstant('UPDATE_FIELD_FAMILIES') as $f) $b["update_$f"]=1;
  $p=$json($c->processImport($rf->createServerRequest('POST','/x')->withUploadedFiles(['csv_file'=>$up("$work/2-libri.csv",'text/csv')])->withParsedBody($b),new Slim\Psr7\Response,$db)); echo 'csv ',json_encode($p),"\n";
  for($s=0;$s<($p['total_rows']??0);$s+=10){ $r=$json($c->processChunk($rf->createServerRequest('POST','/x')->withBody($sf->createStream(json_encode(['start'=>$s,'size'=>10]))),new Slim\Psr7\Response,$db)); } echo '  ',json_encode($r??null,JSON_UNESCAPED_UNICODE),"\n"; };
$n=fn()=>$db->query('SELECT count(*) FROM libri WHERE deleted_at IS NULL')->fetch_row()[0];
$lt(); echo 'books ',$n(),"\n"; $csv(); echo 'books ',$n(),"\n";
$out=[]; foreach($db->query("SELECT l.*,(SELECT GROUP_CONCAT(CONCAT(a.nome,':',la.ruolo) ORDER BY la.ruolo,la.ordine_credito,la.autore_id SEPARATOR '; ') FROM libri_autori la JOIN autori a ON a.id=la.autore_id WHERE la.libro_id=l.id) autori_, (SELECT nome FROM editori e WHERE e.id=l.editore_id) editore_, (SELECT nome FROM generi g WHERE g.id=l.genere_id) genere_, (SELECT count(*) FROM copie c WHERE c.libro_id=l.id) copie_ FROM libri l WHERE deleted_at IS NULL ORDER BY id") as $r) $out[]=array_filter($r,fn($v)=>$v!==null&&$v!=='');
file_put_contents("$dir/web.json",json_encode($out,JSON_UNESCAPED_UNICODE|JSON_PRETTY_PRINT));
$_SESSION=['user'=>$_SESSION['user']]; $cp(); $lt(); $csv(); echo 'after the second time: ',$n(),"\n";
$db->query("DROP DATABASE $N"); echo "test database removed\n";
