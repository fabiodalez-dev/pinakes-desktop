"""Fills an empty library of the test server with 15 books, 3 records and 2 films from the real catalogues.

target/debug/pinakes-devserver 8460 /tmp/sample-library ui &
python3 tools/sample-library.py [http://127.0.0.1:8460]
"""
import json,sys,urllib.request,urllib.parse
from pathlib import Path
descriptions=json.loads(Path(__file__).with_name('sample-descriptions.json').read_text(encoding='utf-8'))
from concurrent.futures import ThreadPoolExecutor
U=(sys.argv[1] if len(sys.argv)>1 else 'http://127.0.0.1:8460')+'/api'
def api(m,p,b=None):
    r=urllib.request.Request(U+p,method=m,data=None if b is None else json.dumps(b).encode())
    return json.load(urllib.request.urlopen(r,timeout=90))
api('PUT','/settings',{'lingua':'it'})
s=[api('POST','/shelves',{'stanza':a,'scaffale':b,'mensola':c})['id'] for a,b,c in(('Studio','A','1'),('Studio','A','2'),('Soggiorno','Dischi','1'))]
g=api('POST','/genres',{'nome':'Narrativa'})['id']; g2=api('POST','/genres',{'nome':'Saggistica'})['id']
books=['9788804668237','9788806219352','9788845292613','9788806220655','9788807900495','9788845924569','9788806221348','9788804671756','9780140449136','9783518188132','9788845278655','9788807031625','9780261103573','9780141439518','9788817106108']
def one(i):
    try:return i,api('GET','/lookup?isbn='+i),None
    except Exception as e:return i,None,getattr(e,'read',lambda:str(e))()
def pick(t,q,artist):
    it=api('GET',f'/lookup/search?tipo={t}&q='+urllib.parse.quote(q))['items']
    it=[x for x in it if artist in (x['autore'] or '')] or it
    return api('GET','/lookup?tipo='+t+'&rif='+urllib.parse.quote(it[0]['rif']))
with ThreadPoolExecutor(5) as ex:
    got=[(i,v,e) for i,v,e in ex.map(one,books)]
med=[]
import time
for a in [('disco','Kind of Blue Miles Davis','Miles'),('disco','The Dark Side of the Moon','Pink'),('disco','Abbey Road Beatles','Beatles'),('dvd','La dolce vita','Fellini'),('dvd','Metropolis Fritz Lang','Lang')]:
    med.append(pick(*a)); time.sleep(2)
ids=[]
for n,(v,t) in enumerate([(v,'libro') for i,v,e in got if v]+[(m,None) for m in med]):
    b=v['libro']
    if not b.get('descrizione') and b['titolo'] in descriptions:
        b['descrizione']=descriptions[b['titolo']]
    if t: b.update(posizione_id=s[n%2],genere_id=g,stato_lettura=['letto','da_leggere','in_lettura','letto'][n%4])
    else: b.update(posizione_id=s[2])
    if b.get('stato_lettura')=='letto': b.update(rating=3+n%3,date_read=f'2026-{1+n%11:02}-14')
    if b.get('stato_lettura')=='in_lettura': b.update(date_started='2026-12-10',pagina_corrente=80)
    try: k=api('POST','/books',b)['id']
    except Exception as e: print('no',b.get('titolo'),e.read()[:200]); continue
    c=False
    for x in v.get('copertine') or []:
        try: api('POST',f'/books/{k}/cover-url',{'url':x if isinstance(x,str) else x.get('url')}); c=True; break
        except Exception as e: pass
    ids.append((k,b['titolo'],b.get('tipo_media','libro'),c)); 
for i,v,e in got:
    if e: print('not found',i,str(e)[:160])
for x in ids: print(*x)
api('POST','/loans',{'libro_id':ids[0][0],'persona':'Anna','data_prestito':'2026-12-12','data_scadenza':'2027-01-11'})
api('POST','/loans',{'libro_id':ids[3][0],'persona':'Marco','data_prestito':'2026-11-02','data_scadenza':'2026-12-02'})
for t in('Le città invisibili','Il deserto dei Tartari'): api('POST','/books',{'titolo':t,'is_desiderata':1,'descrizione':descriptions[t]})
