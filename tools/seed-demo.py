"""Create the Italian preview on an empty local devserver, without external services.

Start a server with a fresh directory, then run python3 tools/seed-demo.py 8460.
The volume numbers and totals in this demo describe a small example collection.
"""
import json
from pathlib import Path
import sys
import urllib.request

PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 8460
DESCRIPTIONS = json.loads(Path(__file__).with_name("sample-descriptions.json").read_text(encoding="utf-8"))


def api(method, path, body=None):
    data = json.dumps(body).encode() if body is not None else None
    request = urllib.request.Request(f"http://127.0.0.1:{PORT}/api" + path, method=method, data=data)
    with urllib.request.urlopen(request, timeout=15) as result:
        return json.load(result)


SERIES = [
    ("I nostri antenati", 3, "Cosimo, Medardo e Agilulfo sono i protagonisti della trilogia di Italo Calvino. Un barone vive sugli alberi, un visconte ritorna dalla guerra diviso in due, un cavaliere esiste soltanto nella sua armatura."),
    ("Supercoralli", 8, "In questa selezione di romanzi e memorie di Einaudi, Elsa Morante e Natalia Ginzburg raccontano la storia italiana attraverso le vicende di una famiglia."),
    ("Narratori italiani", 5, "Romanzi italiani tra storia e invenzione. I libri di Umberto Eco seguono le tracce di manoscritti, biblioteche e antichi enigmi."),
    ("Letteratura del Novecento", 4, "Dalle stanze di casa Salina alle colline di Pavese, quattro modi di raccontare la memoria e il passare del tempo."),
    ("Gli struzzi", 2, "Volumi Einaudi tra letteratura e saggistica."),
]

# Title, creator, publisher, year, medium, series, position, rating, favourite.
ITEMS = [
    ("Il barone rampante", "Italo Calvino", "Einaudi", 1957, "libro", 1, 2, 5, True),
    ("Il deserto dei Tartari", "Dino Buzzati", "Rizzoli", 1940, "libro", 4, 3, 4, False),
    ("La luna e i falò", "Cesare Pavese", "Einaudi", 1950, "libro", 4, 1, None, False),
    ("La dolce vita", "Federico Fellini", None, 1960, "dvd", None, None, 5, True),
    ("La coscienza di Zeno", "Italo Svevo", "Cappelli", 1923, "libro", 4, 2, None, False),
    ("L’isola di Arturo", "Elsa Morante", "Einaudi", 1957, "libro", 2, 1, 4, False),
    ("The Köln Concert", "Keith Jarrett", "ECM", 1975, "disco", None, None, 5, True),
    ("Il Gattopardo", "Giuseppe Tomasi di Lampedusa", "Feltrinelli", 1958, "libro", 4, 4, 5, False),
    ("Il pendolo di Foucault", "Umberto Eco", "Bompiani", 1988, "libro", 3, 1, None, False),
    ("Lessico famigliare", "Natalia Ginzburg", "Einaudi", 1963, "libro", 2, 2, 4, True),
    ("Le città invisibili", "Italo Calvino", "Einaudi", 1972, "libro", 2, None, 4, True),
    ("La Storia", "Elsa Morante", "Einaudi", 1974, "libro", 2, 3, 5, False),
    ("Il nome della rosa", "Umberto Eco", "Bompiani", 1980, "libro", 3, 2, None, True),
]

COLLECTIONS = [
    ("Da leggere in viaggio", "Romanzi da portare in treno.", [11, 9, 6, 2]),
    ("Premio Strega", "Una selezione dalla biblioteca di casa.", [13, 10, 8]),
    ("Al cinema", "Storie passate dalla pagina allo schermo.", [13, 8, 4]),
    ("I miei preferiti", "Da rileggere, un capitolo alla volta.", [13, 10, 7, 4, 1]),
    ("Novecento italiano", None, [10, 6, 3]),
    ("Musica", None, [7]),
]


def seed():
    if api("GET", "/books")["total"] or any(api("GET", path)["items"] for path in ("/series", "/collections", "/shelves")):
        sys.exit("La biblioteca contiene già dei dati. Usa una cartella vuota per la demo.")
    api("PUT", "/settings", {"lingua": "it", "area": "consulta", "vista": "scaffale"})
    shelf = api("POST", "/shelves", {"stanza": "Studio", "scaffale": "B", "mensola": "3"})
    series = {}
    for i, (name, total, text) in enumerate(SERIES, 1):
        series[i] = api("POST", "/series", {"nome": name, "volumi": total, "descrizione": text})["id"]
    ids = {}
    for i, (title, creator, publisher, year, kind, cycle, number, stars, favourite) in enumerate(ITEMS, 1):
        book = {
            "titolo": title, "autori": [{"nome": creator}], "editori": [publisher] if publisher else [],
            "anno_pubblicazione": year, "tipo_media": kind, "posizione_id": shelf["id"],
            "stato_lettura": "letto" if stars else "da_leggere", "lingua": "Italiano",
            "rating": stars, "preferito": int(favourite), "descrizione": DESCRIPTIONS[title],
        }
        if cycle:
            book.update(collana_id=series[cycle], numero_serie=str(number) if number else None)
        if title == "Le città invisibili":
            # SBN MIL0115335. The copy, price and reading history are illustrative.
            book.update(json.loads(Path(__file__).with_name("sample-calvino.json").read_text(encoding="utf-8")))
            book["genere_id"] = api("POST", "/genres", {"nome": "Narrativa fantastica"})["id"]
        ids[i] = api("POST", "/books", book)["id"]
    for name, note, positions in COLLECTIONS:
        group = api("POST", "/collections", {"nome": name, "nota": note})
        api("POST", f"/collections/{group['id']}/books", {"ids": [ids[i] for i in positions]})
    print(f"Ho inserito {len(ids)} titoli, {len(series)} collane e {len(COLLECTIONS)} raccolte.")


if __name__ == "__main__":
    seed()
