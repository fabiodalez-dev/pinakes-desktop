//! A work and its editions: which records are the same text in another dress, and what the person says about it.
mod common;
use common::*;
use pinakes_core::{scrape::Recorded, App};
use rusqlite::Connection;
use serde_json::{json, Value};

/// The numbers of the other editions of a record, in order.
fn others(l: &Lib, id: i64) -> Vec<i64> {
    let mut v: Vec<i64> = l.get(&format!("/api/books/{id}/editions"))["items"].as_array().unwrap().iter().map(|x| x["id"].as_i64().unwrap()).collect();
    v.sort();
    v
}
fn by(name: &str) -> Value { json!([{ "nome": name }]) }
fn key(l: &Lib, id: i64) -> String { l.0.db().query_row("SELECT opera FROM main.libri WHERE id = ?", [id], |r| r.get(0)).unwrap() }
fn fixed(l: &Lib, id: i64) -> Option<String> { l.0.db().query_row("SELECT opera_fissa FROM main.libri WHERE id = ?", [id], |r| r.get(0)).unwrap() }

#[test]
fn the_same_title_in_another_dress_is_the_same_work() {
    let l = lib();
    let a = l.book(json!({ "titolo": "Sapiens", "sottotitolo": "Da animali a dèi", "autori": by("Yuval Noah Harari"), "editori": ["Bompiani"], "anno_pubblicazione": 2014, "isbn13": "9788845275906" }));
    let b = l.book(json!({ "titolo": "Sapiens", "autori": by("Harari, Yuval Noah"), "editori": ["Bompiani"], "anno_pubblicazione": 2017 }));
    // the subtitle after the mark of the cataloguers, what an edition says of itself, a note in brackets
    let c = l.book(json!({ "titolo": "Sapiens : da animali a dèi", "autori": by("Yuval Noah Harari"), "anno_pubblicazione": 2019 }));
    let d = l.book(json!({ "titolo": "Sapiens. Edizione illustrata", "autori": by("Yuval Noah Harari") }));
    let e = l.book(json!({ "titolo": "Sapiens (Nuova edizione riveduta)", "autori": by("Yuval Noah Harari"), "tipo_media": "audiolibro" }));
    assert_eq!(others(&l, a), [b, c, d, e]);
    assert_eq!(others(&l, e), [a, b, c, d], "who listens to a book has read that book");
    assert!(!key(&l, a).is_empty() && key(&l, a) == key(&l, d));
    // an article more or less
    let x = l.book(json!({ "titolo": "Il nome della rosa", "autori": by("Umberto Eco") }));
    let y = l.book(json!({ "titolo": "Nome della rosa", "autori": by("Umberto Eco") }));
    let z = l.book(json!({ "titolo": "L'isola del giorno prima", "autori": by("Umberto Eco") }));
    let w = l.book(json!({ "titolo": "Isola del giorno prima", "autori": by("Eco, Umberto") }));
    assert_eq!((others(&l, x), others(&l, z)), (vec![y], vec![w]));
    // a translation says which text it is
    let t = l.book(json!({ "titolo": "The Name of the Rose", "autori": by("Umberto Eco"), "lingua": "English", "extra": { "titolo_originale": "Il nome della rosa" } }));
    assert_eq!(others(&l, t), [x, y]);
    assert_eq!(others(&l, x), [y, t]);
}

#[test]
fn who_wrote_it_counts_and_the_order_of_the_names_does_not() {
    let l = lib();
    let a = l.book(json!({ "titolo": "Buona Apocalisse a tutti!", "autori": [{ "nome": "Terry Pratchett" }, { "nome": "Neil Gaiman" }] }));
    let b = l.book(json!({ "titolo": "Buona apocalisse a tutti", "autori": [{ "nome": "Gaiman, Neil" }, { "nome": "Pratchett, Terry" }, { "nome": "Luca Fusari", "ruolo": "traduttore" }] }));
    assert_eq!(others(&l, a), [b]);
    // the same words on the cover of somebody else
    let m = l.book(json!({ "titolo": "Poesie", "autori": by("Eugenio Montale") }));
    let u = l.book(json!({ "titolo": "Poesie", "autori": by("Giuseppe Ungaretti") }));
    assert!(others(&l, m).is_empty() && others(&l, u).is_empty());
    // who translated is not who wrote
    let i = l.book(json!({ "titolo": "Odissea", "autori": [{ "nome": "Omero" }, { "nome": "Rosa Calzecchi Onesti", "ruolo": "traduttore" }] }));
    let j = l.book(json!({ "titolo": "Odissea", "autori": [{ "nome": "Omero" }, { "nome": "Emilio Villa", "ruolo": "traduttore" }] }));
    assert_eq!(others(&l, i), [j]);
}

#[test]
fn a_film_is_not_its_novel_and_a_volume_is_not_the_whole() {
    let l = lib();
    let novel = l.book(json!({ "titolo": "Il nome della rosa", "autori": by("Umberto Eco") }));
    let film = l.book(json!({ "titolo": "Il nome della rosa", "autori": by("Umberto Eco"), "tipo_media": "dvd" }));
    let comic = l.book(json!({ "titolo": "Il nome della rosa", "autori": by("Umberto Eco"), "tipo_media": "fumetto" }));
    assert!(others(&l, novel).is_empty() && others(&l, film).is_empty() && others(&l, comic).is_empty());
    let whole = l.book(json!({ "titolo": "Il Signore degli Anelli", "autori": by("J.R.R. Tolkien") }));
    let part = l.book(json!({ "titolo": "Il Signore degli Anelli. Le due torri", "autori": by("J.R.R. Tolkien") }));
    let named = l.book(json!({ "titolo": "La compagnia dell'anello", "autori": by("J.R.R. Tolkien") }));
    let one = l.book(json!({ "titolo": "Opere, vol. 1", "autori": by("Italo Svevo") }));
    let two = l.book(json!({ "titolo": "Opere, vol. 2", "autori": by("Italo Svevo") }));
    for i in [whole, part, named, one, two] { assert!(others(&l, i).is_empty(), "{i}"); }
    // the same whole, printed again
    let again = l.book(json!({ "titolo": "Il signore degli anelli", "sottotitolo": "Trilogia", "autori": by("John Ronald Reuel Tolkien") }));
    assert!(others(&l, again).is_empty(), "the names of one person written in two ways are two names, until the catalogues say otherwise");
    let same = l.book(json!({ "titolo": "Il signore degli anelli", "sottotitolo": "Trilogia", "autori": by("Tolkien, J.R.R.") }));
    assert_eq!(others(&l, same), [whole]);
}

#[test]
fn what_the_catalogues_call_one_work_is_one_and_a_title_without_author_is_not_enough() {
    let l = lib();
    let a = l.book(json!({ "titolo": "Lo Hobbit", "autori": by("J.R.R. Tolkien"), "identificatori": { "ol_opera": "OL27482W" } }));
    let b = l.book(json!({ "titolo": "The Hobbit, or There and Back Again", "autori": by("John Ronald Reuel Tolkien"), "identificatori": { "ol_opera": "OL27482W" } }));
    assert_eq!(others(&l, a), [b]);
    // the number of one edition is nobody else's
    let c = l.book(json!({ "titolo": "Lo Hobbit annotato", "autori": by("Douglas A. Anderson"), "identificatori": { "goodreads": "5907" } }));
    let d = l.book(json!({ "titolo": "Bilbo", "autori": by("Tolkien"), "identificatori": { "goodreads": "5907" } }));
    assert!(others(&l, c).is_empty() && others(&l, d).is_empty());
    let x = l.book(json!({ "titolo": "Bibbia" }));
    let y = l.book(json!({ "titolo": "Bibbia" }));
    assert!(others(&l, x).is_empty() && key(&l, x).is_empty());
    l.put(&format!("/api/books/{x}"), json!({ "identificatori": { "wikidata": "Q1845" } }));
    l.put(&format!("/api/books/{y}"), json!({ "identificatori": { "wikidata": "Q1845" } }));
    assert_eq!(others(&l, x), [y]);
    // a film and a book may share a page of Wikidata, and stay two things
    let f = l.book(json!({ "titolo": "Bibbia", "tipo_media": "dvd", "identificatori": { "wikidata": "Q1845" } }));
    assert!(others(&l, f).is_empty() && others(&l, x) == [y]);
}

#[test]
fn a_wish_and_a_reading_are_said_with_the_other_editions() {
    let l = lib();
    let a = l.book(json!({ "titolo": "Il barone rampante", "autori": by("Italo Calvino"), "editori": ["Einaudi"], "anno_pubblicazione": 1957, "lingua": "Italiano" }));
    let b = l.book(json!({ "titolo": "Il barone rampante", "autori": by("Italo Calvino"), "editori": ["Mondadori"], "anno_pubblicazione": 2002, "is_desiderata": 1 }));
    let gone = l.book(json!({ "titolo": "Il barone rampante", "autori": by("Italo Calvino"), "editori": ["Garzanti"] }));
    l.del(&format!("/api/books/{gone}"));
    let v = l.get(&format!("/api/books/{a}/editions"));
    assert_eq!(v["items"].as_array().unwrap().len(), 1, "what is in the bin is a mistake, not an edition: {v}");
    let x = &v["items"][0];
    assert!(x["id"] == b && x["stato"] == "desiderio" && x["titolo"] == "Il barone rampante" && x["editori"] == json!(["Mondadori"]) && x["anno_pubblicazione"] == 2002 && x["letto"] == false, "{x}");
    assert!(v["letta"].is_null(), "{v}");
    let v = l.get(&format!("/api/books/{b}/editions"));
    assert!(v["items"][0]["id"] == a && v["items"][0]["stato"] == "posseduto" && v["items"][0]["lingua"] == "Italiano", "{v}");
    // read in the copy of Einaudi: the wish of Mondadori knows
    l.post(&format!("/api/books/{a}/readings"), json!({ "inizio": "2019-03-01", "fine": "2019-03-20" }));
    let v = l.get(&format!("/api/books/{b}/editions"));
    assert!(v["items"][0]["letto"] == true && v["items"][0]["letto_il"] == "2019-03-20" && v["letta"] == json!({ "id": a, "quando": "2019-03-20" }), "{v}");
    // of its own readings a record speaks in its diary
    assert!(l.get(&format!("/api/books/{a}/editions"))["letta"].is_null());
    // marked as read without a day
    let c = l.book(json!({ "titolo": "Marcovaldo", "autori": by("Italo Calvino"), "stato_lettura": "letto" }));
    let d = l.book(json!({ "titolo": "Marcovaldo", "autori": by("Italo Calvino") }));
    let v = l.get(&format!("/api/books/{d}/editions"));
    assert!(v["items"][0]["letto"] == true && v["letta"] == json!({ "id": c, "quando": null }), "{v}");
    assert_eq!(l.no("GET", "/api/books/99999/editions", Value::Null).0, 404);
}

#[test]
fn adding_says_what_is_already_here() {
    let l = lib();
    let a = l.book(json!({ "titolo": "Se una notte d'inverno un viaggiatore", "autori": by("Italo Calvino"), "editori": ["Einaudi"], "anno_pubblicazione": 1979 }));
    // by hand: the form asks while it is being written
    let v = l.get("/api/works/known?titolo=Se+una+notte+d%27inverno+un+viaggiatore&autore=Calvino%2C+Italo");
    assert!(v["items"].as_array().unwrap().len() == 1 && v["items"][0]["id"] == a && v["items"][0]["editori"] == json!(["Einaudi"]), "{v}");
    assert!(l.get("/api/works/known?titolo=Se+una+notte&autore=Italo+Calvino")["items"].as_array().unwrap().is_empty());
    assert!(l.get("/api/works/known?titolo=Se+una+notte+d%27inverno+un+viaggiatore&autore=Italo+Calvino&tipo_media=dvd")["items"].as_array().unwrap().is_empty());
    assert!(l.get("/api/works/known?titolo=&autore=")["items"].as_array().unwrap().is_empty());
    // the record that is being changed is not another edition of itself
    assert!(l.get(&format!("/api/works/known?titolo=Se+una+notte+d%27inverno+un+viaggiatore&autore=Italo+Calvino&salta={a}"))["items"].as_array().unwrap().is_empty());
    // once saved, the answer names them
    let v = l.post("/api/books", json!({ "titolo": "Se una notte d'inverno un viaggiatore", "autori": by("Italo Calvino"), "editori": ["Mondadori"] }));
    assert!(v["altre_edizioni"].as_array().unwrap().len() == 1 && v["altre_edizioni"][0]["id"] == a, "{v}");
    let v = l.post("/api/books", json!({ "titolo": "Palomar", "autori": by("Italo Calvino") }));
    assert_eq!(v["altre_edizioni"], json!([]));
    // by code: what the catalogue found is compared before anything is saved
    let b = l.book(json!({ "titolo": "Il fu Mattia Pascal", "autori": by("Pirandello, Luigi"), "editori": ["Mondadori"], "anno_pubblicazione": 1988 }));
    let v = l.get("/api/lookup?isbn=9788807900389");
    assert_eq!(v["libro"]["titolo"], "Il fu Mattia Pascal");
    assert!(v["altre_edizioni"].as_array().unwrap().len() == 1 && v["altre_edizioni"][0]["id"] == b && v["posseduto"].is_null(), "{v}");
}

#[test]
fn the_person_joins_and_parts_and_is_obeyed_ever_after() {
    let l = lib();
    let a = l.book(json!({ "titolo": "Delitto e castigo", "autori": by("Fëdor Dostoevskij") }));
    let b = l.book(json!({ "titolo": "Преступление и наказание", "autori": by("Фёдор Достоевский") }));
    let c = l.book(json!({ "titolo": "Delitto e castigo", "autori": by("Fëdor Dostoevskij"), "anno_pubblicazione": 1993 }));
    assert_eq!((others(&l, a), others(&l, b)), (vec![c], vec![]));
    // «È la stessa opera di…»
    let v = l.put(&format!("/api/books/{b}/work"), json!({ "stessa": a }));
    assert!(v["prima"] == json!([{ "id": b, "opera_fissa": null }, { "id": a, "opera_fissa": null }]) && v["items"].as_array().unwrap().len() == 2 && v["fissa"] == "unita", "{v}");
    assert_eq!((others(&l, b), others(&l, a), others(&l, c)), (vec![a, c], vec![b, c], vec![a, b]));
    // it stays so when the record is saved again, with another title too
    l.put(&format!("/api/books/{b}"), json!({ "titolo": "Prestuplenie i nakazanie", "autori": by("Fedor Dostoevsky"), "anno_pubblicazione": 1866 }));
    l.put(&format!("/api/books/{a}"), json!({ "sottotitolo": "Romanzo in sei parti" }));
    assert_eq!(others(&l, b), [a, c]);
    // taken back as it was
    let back = l.put(&format!("/api/books/{b}/work"), json!({ "ripristina": v["prima"] }));
    assert!(others(&l, b).is_empty() && fixed(&l, a).is_none() && fixed(&l, b).is_none() && back["fissa"].is_null(), "{back}");
    // «Non è la stessa opera»: one leaves, the others stay together
    let d = l.book(json!({ "titolo": "Delitto e castigo", "autori": by("Fëdor Dostoevskij"), "sottotitolo": "Riduzione per ragazzi" }));
    assert_eq!(others(&l, d), [a, c]);
    let v = l.put(&format!("/api/books/{d}/work"), json!({ "sola": true }));
    assert!(v["prima"] == json!([{ "id": d, "opera_fissa": null }]) && v["fissa"] == "sola" && v["items"] == json!([]), "{v}");
    assert_eq!((others(&l, d), others(&l, a)), (vec![], vec![c]));
    l.put(&format!("/api/books/{d}"), json!({ "editori": ["Giunti"] }));
    l.put(&format!("/api/books/{a}"), json!({ "editori": ["Einaudi"] }));
    assert_eq!((others(&l, d), others(&l, a), key(&l, d)), (vec![], vec![c], key(&l, a)), "the key is still worked out: the choice is beside it");
    // a new edition that comes in goes with the others, not with the one set apart
    let e = l.book(json!({ "titolo": "Delitto e castigo", "autori": by("Fëdor Dostoevskij"), "editori": ["Garzanti"] }));
    assert_eq!(others(&l, e), [a, c]);
    // the one set apart is joined to what the person says, and to nothing else by itself
    let f = l.book(json!({ "titolo": "Delitto e castigo a fumetti per ragazzi", "autori": by("Osamu Tezuka") }));
    l.put(&format!("/api/books/{d}/work"), json!({ "stessa": f }));
    assert_eq!((others(&l, d), others(&l, f), others(&l, a)), (vec![f], vec![d], vec![c, e]));
    // changing one's mind: joined again to the first, it takes its companion along
    l.put(&format!("/api/books/{a}/work"), json!({ "stessa": d }));
    assert_eq!(others(&l, a), [c, d, e, f]);
}

#[test]
fn a_choice_that_makes_no_sense_is_refused() {
    let l = lib();
    let a = l.book(json!({ "titolo": "Solaris", "autori": by("Stanisław Lem") }));
    let film = l.book(json!({ "titolo": "Solaris", "autori": by("Andrej Tarkovskij"), "tipo_media": "dvd" }));
    let gone = l.book(json!({ "titolo": "Solaris", "autori": by("Stanisław Lem") }));
    l.del(&format!("/api/books/{gone}"));
    assert_eq!(l.no("PUT", &format!("/api/books/{a}/work"), json!({ "stessa": a })).0, 422);
    assert_eq!(l.no("PUT", &format!("/api/books/{a}/work"), json!({ "stessa": 99999 })).0, 404);
    assert_eq!(l.no("PUT", &format!("/api/books/{a}/work"), json!({ "stessa": gone })).0, 404);
    let (s, m) = l.no("PUT", &format!("/api/books/{a}/work"), json!({ "stessa": film }));
    assert!(s == 409 && m.contains("tipo"), "{m}");
    assert_eq!(l.no("PUT", &format!("/api/books/{a}/work"), json!({})).0, 422);
    assert_eq!(l.no("PUT", &format!("/api/books/{a}/work"), json!({ "ripristina": [{ "id": a, "opera_fissa": "qualunque cosa" }] })).0, 422);
    assert!(fixed(&l, a).is_none() && fixed(&l, film).is_none());
}

#[test]
fn two_editions_are_not_offered_as_one_item_written_twice() {
    let l = lib();
    let tidy = |l: &Lib| { let v = l.get("/api/tidy"); (v["doppioni"].as_i64().unwrap(), v["edizioni"].as_i64().unwrap(), v) };
    // written twice: nothing tells them apart
    let a = l.book(json!({ "titolo": "Lessico famigliare", "autori": by("Natalia Ginzburg") }));
    let b = l.book(json!({ "titolo": "Lessico famigliare", "autori": by("Natalia Ginzburg"), "anno_pubblicazione": 1963 }));
    // two editions: another publisher, another year
    let c = l.book(json!({ "titolo": "Le piccole virtù", "autori": by("Natalia Ginzburg"), "editori": ["Einaudi"], "anno_pubblicazione": 1962 }));
    let d = l.book(json!({ "titolo": "Le piccole virtù", "autori": by("Natalia Ginzburg"), "editori": ["Mondadori"], "anno_pubblicazione": 1998 }));
    // and two more: the language
    let e = l.book(json!({ "titolo": "Caro Michele", "autori": by("Natalia Ginzburg"), "lingua": "Italiano" }));
    let f = l.book(json!({ "titolo": "Caro Michele", "autori": by("Natalia Ginzburg"), "lingua": "English" }));
    let (twice, editions, v) = tidy(&l);
    assert_eq!((twice, editions), (1, 2), "{v}");
    let ids = |g: &Value| g.as_array().unwrap().iter().map(|x| x["id"].as_i64().unwrap()).collect::<Vec<_>>();
    assert_eq!(v["gruppi"].as_array().unwrap().iter().map(ids).collect::<Vec<_>>(), [vec![a, b]]);
    assert_eq!(v["gruppi_edizioni"].as_array().unwrap().iter().map(ids).collect::<Vec<_>>(), [vec![e, f], vec![c, d]]);
    // «È la stessa opera»: said once, not asked again
    l.put(&format!("/api/books/{d}/work"), json!({ "stessa": c }));
    assert_eq!((tidy(&l).0, tidy(&l).1, others(&l, c)), (1, 1, vec![d]));
    // «Non è la stessa opera»: neither an edition nor a double
    l.put(&format!("/api/books/{f}/work"), json!({ "sola": true }));
    assert_eq!((tidy(&l).0, tidy(&l).1), (1, 0));
    l.put(&format!("/api/books/{b}/work"), json!({ "sola": true }));
    assert_eq!((tidy(&l).0, tidy(&l).1), (0, 0), "what is another work is not the same item either");
    // two that become one keep what the person said of either
    let g = l.book(json!({ "titolo": "La famiglia Manzoni", "autori": by("Natalia Ginzburg") }));
    let h = l.book(json!({ "titolo": "La famiglia Manzoni", "autori": by("Natalia Ginzburg") }));
    let far = l.book(json!({ "titolo": "The Manzoni Family", "autori": by("Natalia Ginzburg") }));
    l.put(&format!("/api/books/{h}/work"), json!({ "stessa": far }));
    l.post("/api/books/merge", json!({ "tieni": g, "altri": [h] }));
    assert_eq!(others(&l, g), [far]);
}

#[test]
fn an_old_library_knows_its_works_as_soon_as_it_opens() {
    let l = lib();
    let dir = l.1.with_file_name(format!("{}-opere", l.1.file_name().unwrap().to_string_lossy()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(fixtures().join("library-schema-9.db"), dir.join("biblioteca.db")).unwrap();
    let old = Lib(App::with(&dir, Box::new(Recorded(fixtures()))).unwrap(), dir);
    let read = |l: &Lib| -> Vec<(i64, String, Option<String>, bool)> {
        let c = Connection::open(l.1.join("biblioteca.db")).unwrap();
        let v = c.prepare("SELECT id, opera, opera_fissa, EXISTS (SELECT 1 FROM libri_autori a WHERE a.libro_id = libri.id AND a.ruolo IN ('principale', 'co-autore', 'sceneggiatore', 'disegnatore')) FROM libri WHERE deleted_at IS NULL ORDER BY id").unwrap().query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).unwrap().map(|x| x.unwrap()).collect();
        v
    };
    let was = read(&old);
    assert!(was.len() > 5 && was.iter().all(|x| x.2.is_none() && x.1.is_empty() != x.3), "{:?}", was.iter().filter(|x| x.1.is_empty() == x.3).collect::<Vec<_>>());
    assert!(was.iter().any(|x| x.1 == "nome della rosa|eco umberto|libro") && was.iter().any(|x| x.1 == "dolce vita|federico fellini|dvd"), "{was:?}");
    // saved again, each one says what the update said
    for x in &was { old.put(&format!("/api/books/{}", x.0), json!({ "note_varie": "toccato" })); }
    assert_eq!(was, read(&old));
    // and a new edition of one of them finds it
    let first = old.get("/api/books?desiderata=0&per=200")["items"].as_array().unwrap().iter().find(|b| b["autori"].as_array().is_some_and(|a| !a.is_empty())).cloned().unwrap();
    let again = old.post("/api/books", json!({ "titolo": first["titolo"], "autori": [{ "nome": first["autori"][0]["nome"] }], "editori": ["Un altro editore"] }));
    assert!(again["altre_edizioni"].as_array().unwrap().iter().any(|x| x["id"] == first["id"]), "{again}");
}
