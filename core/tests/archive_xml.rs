mod common;
use common::{lib, Lib};
use pinakes_core::archive_xml::{export, import};
use rusqlite::Connection;
use serde_json::{json, Value};

/// What the web writes (writeArchivalUnitMarc21Record), to the letter.
const WEB_MARC21: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<collection xmlns="http://www.loc.gov/MARC21/slim">
<record xmlns="http://www.loc.gov/MARC21/slim">
<leader>00000npcaa2200000 i 4500</leader>
<controlfield tag="001">IT-1/2</controlfield>
<controlfield tag="003">ISIL-X</controlfield>
<controlfield tag="005">20240102030405.0</controlfield>
<controlfield tag="008">200506i19011950xx                  ita  </controlfield>
<datafield tag="024" ind1="8" ind2=" "><subfield code="a">ark:/12345/abc</subfield></datafield>
<datafield tag="040" ind1=" " ind2=" "><subfield code="a">ISIL-X</subfield><subfield code="c">ISIL-X</subfield></datafield>
<datafield tag="041" ind1="0" ind2=" "><subfield code="a">ita</subfield><subfield code="a">eng</subfield></datafield>
<datafield tag="090" ind1=" " ind2=" "><subfield code="a">33.1</subfield></datafield>
<datafield tag="100" ind1="1" ind2=" "><subfield code="a">Bianchi, Anna</subfield><subfield code="d">1880-1960</subfield><subfield code="e">creator</subfield><subfield code="4">cre</subfield></datafield>
<datafield tag="245" ind1="1" ind2="0"><subfield code="a">Carte varie, ecc.</subfield><subfield code="f">1901-1950</subfield><subfield code="g">1920-1930</subfield></datafield>
<datafield tag="246" ind1="1" ind2=" "><subfield code="a">Titolo &quot;formale&quot; &amp; altro</subfield></datafield>
<datafield tag="264" ind1=" " ind2="1"><subfield code="b">Ed. X</subfield></datafield>
<datafield tag="300" ind1=" " ind2=" "><subfield code="a">3 buste</subfield><subfield code="b">colour</subfield><subfield code="c">20x30</subfield></datafield>
<datafield tag="351" ind1=" " ind2=" "><subfield code="b">Cronologico</subfield><subfield code="c">File</subfield></datafield>
<datafield tag="500" ind1=" " ind2=" "><subfield code="a">1943</subfield></datafield>
<datafield tag="506" ind1=" " ind2=" "><subfield code="a">Libero</subfield></datafield>
<datafield tag="520" ind1="2" ind2=" "><subfield code="a">Riga uno
riga due</subfield></datafield>
<datafield tag="524" ind1=" " ind2=" "><subfield code="a">Carte varie, ecc., IT-1/2, ISIL-X</subfield></datafield>
<datafield tag="530" ind1=" " ind2=" "><subfield code="a">Milano</subfield></datafield>
<datafield tag="535" ind1="1" ind2=" "><subfield code="a">Roma</subfield></datafield>
<datafield tag="540" ind1=" " ind2=" "><subfield code="a">Vietata</subfield><subfield code="u">http://rightsstatements.org/vocab/InC/1.0/</subfield></datafield>
<datafield tag="541" ind1=" " ind2=" "><subfield code="a">Dono</subfield></datafield>
<datafield tag="544" ind1=" " ind2=" "><subfield code="n">IT-9</subfield></datafield>
<datafield tag="545" ind1="0" ind2=" "><subfield code="a">Maestra</subfield></datafield>
<datafield tag="546" ind1=" " ind2=" "><subfield code="a">Italian; English</subfield></datafield>
<datafield tag="555" ind1="0" ind2=" "><subfield code="a">Inventario</subfield></datafield>
<datafield tag="561" ind1=" " ind2=" "><subfield code="a">Storia</subfield></datafield>
<datafield tag="583" ind1=" " ind2=" "><subfield code="a">processed</subfield><subfield code="c">2020-05-06</subfield><subfield code="l">completed</subfield></datafield>
<datafield tag="583" ind1=" " ind2=" "><subfield code="a">appraised</subfield><subfield code="z">Tenuto tutto</subfield></datafield>
<datafield tag="600" ind1="3" ind2="4"><subfield code="a">Medici</subfield></datafield>
<datafield tag="655" ind1=" " ind2="4"><subfield code="a">Maps</subfield></datafield>
<datafield tag="710" ind1="2" ind2=" "><subfield code="a">Comune di Pisa</subfield><subfield code="e">creator</subfield><subfield code="4">cre</subfield></datafield>
<datafield tag="700" ind1="1" ind2=" "><subfield code="a">Verdi, Ada</subfield><subfield code="e">custodian</subfield><subfield code="4">own</subfield></datafield>
<datafield tag="700" ind1="1" ind2=" "><subfield code="a">Ugo Foto</subfield><subfield code="e">photographer</subfield><subfield code="4">pht</subfield></datafield>
<datafield tag="852" ind1=" " ind2=" "><subfield code="a">ISIL-X</subfield><subfield code="b">Fondo A</subfield><subfield code="c">Stanza 2</subfield></datafield>
</record>
</collection>"#;
/// The same unit from writeArchivalUnitDanmarcRecord, and a family from writeAuthorityMarcRecord.
const WEB_DANMARC2: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<collection xmlns="http://www.loc.gov/MARC21/slim">
<record type="Bibliographic">
<datafield tag="009" ind1=" " ind2=" "><subfield code="a">b</subfield><subfield code="g">bf</subfield></datafield>
<datafield tag="001" ind1=" " ind2=" "><subfield code="a">IT-1/2</subfield><subfield code="b">ISIL-X</subfield><subfield code="d">2020-05-06</subfield></datafield>
<datafield tag="008" ind1=" " ind2=" "><subfield code="a">1901</subfield><subfield code="z">1950</subfield><subfield code="c">c</subfield><subfield code="l">ita;eng</subfield></datafield>
<datafield tag="088" ind1=" " ind2=" "><subfield code="a">33.1</subfield></datafield>
<datafield tag="096" ind1=" " ind2=" "><subfield code="a">33.1</subfield><subfield code="c">Fondo A</subfield></datafield>
<datafield tag="241" ind1=" " ind2=" "><subfield code="a">Titolo &quot;formale&quot; &amp; altro</subfield></datafield>
<datafield tag="245" ind1=" " ind2=" "><subfield code="a">Carte varie, ecc.</subfield><subfield code="e">Ugo Foto</subfield><subfield code="f">Ed. X</subfield><subfield code="m">[map]</subfield></datafield>
<datafield tag="260" ind1=" " ind2=" "><subfield code="c">1901-1950</subfield></datafield>
<datafield tag="300" ind1=" " ind2=" "><subfield code="a">3 buste</subfield><subfield code="b">colour</subfield><subfield code="c">20x30</subfield></datafield>
<datafield tag="501" ind1=" " ind2=" "><subfield code="a">1920-1930</subfield><subfield code="b">1943</subfield></datafield>
<datafield tag="504" ind1=" " ind2=" "><subfield code="a">Riga uno
riga due</subfield></datafield>
<datafield tag="512" ind1=" " ind2=" "><subfield code="a">2020-05-06</subfield><subfield code="b">completed</subfield><subfield code="c">Cronologico</subfield></datafield>
<datafield tag="513" ind1=" " ind2=" "><subfield code="a">Libero</subfield></datafield>
<datafield tag="518" ind1=" " ind2=" "><subfield code="a">Libero</subfield><subfield code="b">Vietata</subfield></datafield>
<datafield tag="520" ind1=" " ind2=" "><subfield code="a">Storia</subfield><subfield code="b">Dono</subfield></datafield>
<datafield tag="525" ind1=" " ind2=" "><subfield code="a">IT-9</subfield></datafield>
<datafield tag="526" ind1=" " ind2=" "><subfield code="a">Inventario</subfield></datafield>
<datafield tag="529" ind1=" " ind2=" "><subfield code="a">Roma</subfield><subfield code="b">Milano</subfield></datafield>
<datafield tag="852" ind1=" " ind2=" "><subfield code="c">Stanza 2</subfield></datafield>
<datafield tag="100" ind1=" " ind2=" "><subfield code="a">Bianchi, Anna</subfield><subfield code="d">1880-1960</subfield><subfield code="e">creator</subfield></datafield>
<datafield tag="110" ind1=" " ind2=" "><subfield code="a">Comune di Pisa</subfield><subfield code="e">creator</subfield></datafield>
<datafield tag="600" ind1=" " ind2=" "><subfield code="a">Medici</subfield><subfield code="e">subject</subfield></datafield>
<datafield tag="700" ind1=" " ind2=" "><subfield code="a">Verdi, Ada</subfield><subfield code="e">custodian</subfield></datafield>
</record>
</collection>"#;
const WEB_AUTHORITY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<collection xmlns="http://www.loc.gov/MARC21/slim">
<record type="Authority">
<datafield tag="001" ind1=" " ind2=" "><subfield code="a">authority_7</subfield><subfield code="b">PINAKES</subfield></datafield>
<datafield tag="100" ind1=" " ind2=" "><subfield code="a">Medici</subfield><subfield code="d">1200-1743</subfield></datafield>
<datafield tag="400" ind1=" " ind2=" "><subfield code="a">De Medici</subfield></datafield>
<datafield tag="400" ind1=" " ind2=" "><subfield code="a">Médicis</subfield></datafield>
<datafield tag="678" ind1=" " ind2=" "><subfield code="a">Banchieri
Firenze</subfield></datafield>
</record>
</collection>"#;

const UNIT: &str = "INSERT INTO archivio_unita (id, parent_id, ordine, reference_code, institution_code, level, constructed_title, formal_title, date_start, date_end, predominant_dates, date_gaps, extent, scope_content, appraisal, accruals, arrangement_system, access_conditions, reproduction_rules, language_codes, finding_aids, originals_location, copies_location, related_units, archival_history, acquisition_source, physical_location, material_status, registration_date, specific_material, dimensions, color_mode, photographer, publisher, collection_name, local_classification, iiif_manifest_url, rights_statement_url, ark_identifier, version_note, published, created_at, updated_at)";

/// A fonds with a series, a file and two items, one of each kind of name, an activity and two places.
fn filled() -> Lib {
    let l = lib();
    l.0.db().execute_batch(&format!(r#"
        {UNIT} VALUES
        (10, NULL, 0, 'IT-1', 'ISIL (X)', 'fonds', 'Carte Bianchi <& figli> ecc.', 'Archivio "Bianchi"', 1890, 1950, '1920-1930', '1943', '3 buste', 'Prima riga
seconda riga; perché 日本', 'Tenuto tutto', 'ongoing', 'Cronologico', 'Libero', 'Vietata', 'ita, eng;it', 'Inventario', 'Roma', 'Milano', 'IT-9', 'Storia', 'Dono', 'Stanza 2', 'completed', '2020-05-06', 'mixed', '20x30', 'color', 'Ugo Foto', 'Ed. X', 'Fondo A', '33.1', 'https://example.org/m.json', 'http://rightsstatements.org/vocab/InC/1.0/', 'ark:/12345/abc', 'v2', 0, '2023-01-02 03:04:05', '2024-01-02 03:04:05');
        INSERT INTO archivio_unita (id, parent_id, ordine, reference_code, institution_code, level, constructed_title, date_start, date_end, specific_material, created_at, updated_at) VALUES
        (11, 10, 2, 'IT-1/A', 'ISIL (X)', 'series', 'Lettere', -44, -10, 'text', '2023-02-02 00:00:00', '2024-02-02 00:00:00'),
        (12, 10, 1, 'IT-1/B', 'ISIL (X)', 'series', 'Foto.', NULL, 1950, 'photograph', '2023-02-03 00:00:00', '2024-02-03 00:00:00'),
        (13, 11, 0, 'IT-1/A/1', 'ISIL (X)', 'file', 'Fascicolo', 850, NULL, 'map', '2023-02-04 00:00:00', '2024-02-04 00:00:00'),
        (14, 13, 0, 'IT-1/A/1/1', 'ISIL (X)', 'item', 'Lettera a "Ada"', 1900, 1900, 'electronic', '1999-02-05 00:00:00', '2024-02-05 00:00:00'),
        (20, NULL, 1, 'IT-2', 'PINAKES', 'fonds', 'Altro fondo', NULL, NULL, 'text', '2023-02-06 00:00:00', '2024-02-06 00:00:00');
        INSERT INTO archivio_soggetti (id, type, authorised_form, parallel_forms, other_forms, identifiers, dates_of_existence, birth_date, death_date, place_of_origin, history, places, legal_status, functions, mandates, internal_structure, general_context, gender, external_refs) VALUES
        (5, 'person', 'Bianchi, Anna', 'Bianchi, Annette' || char(10) || 'Weiss, Anna', 'La Maestra', 'ISNI 1', '1880-1960', '1880-03-04', '1960', 'Pisa', 'Maestra', 'Pisa; Lucca', 'x', 'Insegnamento', 'm', 's', 'Italia unita', 'female', 'https://viaf.org/viaf/1'),
        (4, 'family', 'Medici', NULL, 'De Medici', NULL, '1200-1743', NULL, NULL, NULL, 'Banchieri', NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL),
        (3, 'corporate', 'Comune di Pisa', NULL, NULL, NULL, 'dal 1100', NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, 'Toscana', NULL, NULL),
        (2, 'person', 'Rossi, Ada', NULL, NULL, NULL, '1900-1980', NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL),
        (1, 'person', 'Rossi, Ada', NULL, NULL, NULL, '1600-1650', NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL);
        INSERT INTO archivio_ruoli VALUES (10, 5, 'creator'), (10, 3, 'creator'), (10, 4, 'subject'), (10, 5, 'subject'), (11, 2, 'recipient'), (12, 1, 'custodian'), (14, 3, 'associated');
        INSERT INTO archivio_attivita (id, title, activity_type, agent_id, date_start, date_end, is_ongoing, description) VALUES (1, 'Insegnare', 'function', 5, '1900', '1901-02-03', 1, 'A scuola');
        INSERT INTO archivio_luoghi (id, name, place_type, parent_id, latitude, longitude, wikidata_id, geonames_id) VALUES (1, 'Toscana', 'region', NULL, NULL, NULL, 'q1', NULL), (2, 'Pisa', 'municipality', 1, 43.7, 10.4, 'Q13375', '3170647');
        INSERT INTO archivio_relazioni (id, da_tipo, da_id, a_tipo, a_id, ric_predicate, qualifier, certainty) VALUES (1, 'unita', 10, 'attivita', 1, 'ric:resultsOrResultedFrom', NULL, 'certain'), (2, 'luoghi', 2, 'unita', 11, 'ric:isPlaceOf', 'forse', 'probable');
    "#)).unwrap();
    l
}

fn table(c: &Connection, sql: &str) -> Vec<Vec<String>> {
    let mut s = c.prepare(sql).unwrap();
    let n = s.column_count();
    s.query_map([], |r| (0..n).map(|i| Ok(match r.get::<_, rusqlite::types::Value>(i)? {
        rusqlite::types::Value::Null => "-".into(),
        rusqlite::types::Value::Integer(x) => x.to_string(),
        rusqlite::types::Value::Real(x) => x.to_string(),
        rusqlite::types::Value::Text(x) => x,
        _ => "?".into(),
    })).collect()).unwrap().collect::<Result<_, _>>().unwrap()
}
fn count(c: &Connection, t: &str) -> i64 {
    c.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get(0)).unwrap()
}
fn out(c: &Connection, ids: &[i64], f: &str) -> String {
    let s = String::from_utf8(export(c, ids, f).unwrap().2).unwrap();
    if f != "rico" { well_formed(&s) }
    s
}
fn well_formed(s: &str) {
    let (mut r, mut depth) = (quick_xml::Reader::from_str(s), 0);
    loop {
        match r.read_event().unwrap() {
            quick_xml::events::Event::Start(_) => depth += 1,
            quick_xml::events::Event::End(_) => depth -= 1,
            quick_xml::events::Event::Eof => break,
            _ => {}
        }
    }
    assert_eq!(depth, 0);
}
/// Without the indentation, to compare a piece.
fn flat(s: &str) -> String {
    s.lines().map(str::trim_start).collect()
}
fn has(s: &str, piece: &str) {
    assert!(s.contains(piece), "{piece}\n\nis not in\n\n{s}");
}
fn refused(xml: &str) -> (u16, String) {
    let l = lib();
    let e = import(&l.0.db(), xml.as_bytes(), false).unwrap_err();
    assert_eq!(count(&l.0.db(), "archivio_unita"), 0);
    (e.status, e.msg)
}

const TREE: &str = "SELECT u.institution_code, u.reference_code, p.reference_code, u.level, u.constructed_title, u.date_start, u.date_end, u.specific_material FROM archivio_unita u LEFT JOIN archivio_unita p ON p.id = u.parent_id ORDER BY u.reference_code";
const NAMES: &str = "SELECT u.reference_code, s.type, s.authorised_form, s.dates_of_existence, r.role FROM archivio_ruoli r JOIN archivio_unita u ON u.id = r.unita_id JOIN archivio_soggetti s ON s.id = r.soggetto_id ORDER BY 1, 3, 4, 5";
const AGENTS: &str = "SELECT type, authorised_form, parallel_forms, other_forms, identifiers, dates_of_existence, birth_date, death_date, place_of_origin, history, places, legal_status, functions, mandates, internal_structure, general_context, gender, external_refs FROM archivio_soggetti ORDER BY 2, 6";
const FULL: &str = "SELECT reference_code, institution_code, level, constructed_title, formal_title, date_start, date_end, predominant_dates, date_gaps, extent, scope_content, arrangement_system, access_conditions, reproduction_rules, finding_aids, originals_location, copies_location, related_units, archival_history, acquisition_source, physical_location, material_status, registration_date, specific_material, dimensions, color_mode, photographer, publisher, collection_name, local_classification";

#[test]
fn both_flavours_come_back_whole_in_an_empty_library() {
    let a = filled();
    for f in ["marcxml", "danmarc2"] {
        let first = out(&a.0.db(), &[], f);
        let b = lib();
        let r = import(&b.0.db(), first.as_bytes(), false).unwrap();
        assert_eq!((&r["nuovi"], &r["aggiornati"], &r["soggetti"], &r["errori"]), (&json!(6), &json!(0), &json!(5), &json!([])), "{f}");
        assert_eq!(r["anteprima"][0], json!({ "reference_code": "IT-1", "constructed_title": "Carte Bianchi <& figli> ecc.", "level": "fonds", "nuovo": true }));
        let (c, d) = (a.0.db(), b.0.db());
        let mut tree = table(&c, TREE);
        // in MARC21 a single date has no end
        if f == "marcxml" { tree[3][6] = "-".into(); }
        assert_eq!(table(&d, TREE), tree, "{f}");
        assert_eq!(table(&d, NAMES), table(&c, NAMES), "{f}");
        assert_eq!(table(&d, AGENTS), table(&c, AGENTS), "{f}");
        let whole = format!("{FULL} FROM archivio_unita WHERE reference_code = 'IT-1'");
        assert_eq!(table(&d, &whole), table(&c, &whole), "{f}");
        assert_eq!(out(&d, &[], f), first, "{f}: the second export is not the first");
        // the same file again changes and does not add
        let r = import(&d, first.as_bytes(), false).unwrap();
        assert_eq!((&r["nuovi"], &r["aggiornati"], &r["soggetti"], &r["errori"]), (&json!(0), &json!(6), &json!(0), &json!([])), "{f}");
        assert_eq!([count(&d, "archivio_unita"), count(&d, "archivio_soggetti"), count(&d, "archivio_ruoli")], [6, 5, 7]);
        assert_eq!(out(&d, &[], f), first, "{f}: a second import changed something");
    }
}

#[test]
fn marc21_carries_what_the_web_does_not_write() {
    let (a, b) = (filled(), lib());
    import(&b.0.db(), out(&a.0.db(), &[], "marcxml").as_bytes(), false).unwrap();
    let d = b.0.db();
    let q = "SELECT appraisal, accruals, language_codes, iiif_manifest_url, rights_statement_url, ark_identifier, version_note, published, updated_at FROM archivio_unita WHERE reference_code = 'IT-1'";
    assert_eq!(table(&d, q), [["Tenuto tutto", "ongoing", "ita,eng,it", "https://example.org/m.json", "http://rightsstatements.org/vocab/InC/1.0/", "ark:/12345/abc", "v2", "0", "2024-01-02 03:04:05"]]);
    assert_eq!(table(&d, "SELECT created_at FROM archivio_unita WHERE reference_code = 'IT-1/A/1/1'"), [["1999-02-05 00:00:00"]]);
    let rel = "SELECT u.reference_code, coalesce(t.title, l.name), r.ric_predicate FROM archivio_relazioni r JOIN archivio_unita u ON u.id = r.da_id LEFT JOIN archivio_attivita t ON r.a_tipo = 'attivita' AND t.id = r.a_id LEFT JOIN archivio_luoghi l ON r.a_tipo = 'luoghi' AND l.id = r.a_id ORDER BY 1";
    assert_eq!(table(&d, rel), [["IT-1", "Insegnare", "ric:resultsOrResultedFrom"], ["IT-1/A", "Pisa", "ric:isAssociatedWithPlace"]]);
    assert_eq!(table(&d, "SELECT cerca_fold LIKE '%perche%' FROM archivio_unita WHERE reference_code = 'IT-1'"), [["1"]]);
}

#[test]
fn a_branch_brings_what_is_under_it() {
    let l = filled();
    let c = l.0.db();
    let s = out(&c, &[11, 14], "marcxml");
    assert_eq!(s.matches("<leader>00000np").count() + s.matches("<leader>00000nmd").count(), 3);
    for (code, there) in [("IT-1/A", true), ("IT-1/A/1", true), ("IT-1/A/1/1", true), ("IT-1", false), ("IT-1/B", false), ("IT-2", false)] {
        assert_eq!(s.contains(&format!("<controlfield tag=\"001\">{code}</controlfield>")), there, "{code}");
    }
    assert!(!s.contains("Medici"));
    let (name, mime, _) = export(&c, &[11], "marcxml").unwrap();
    assert_eq!((name.as_str(), mime), ("IT-1_A.marc.xml", "application/marcxml+xml"));
    assert_eq!(export(&c, &[], "rico").unwrap().0, "archivio.ric.json");
    let e = export(&c, &[], "pdf").unwrap_err();
    assert_eq!((e.status, e.msg.as_str()), (422, "Formato non riconosciuto."));
    assert_eq!(export(&c, &[999], "dc").unwrap_err().status, 404);
    // the unit above is not in the other library: the branch stands on its own there
    let b = lib();
    let r = import(&b.0.db(), s.as_bytes(), false).unwrap();
    assert_eq!((&r["nuovi"], &r["errori"]), (&json!(3), &json!([])));
    assert_eq!(table(&b.0.db(), "SELECT count(*) FROM archivio_unita WHERE parent_id IS NULL"), [["1"]]);
}

#[test]
fn reads_what_the_web_writes() {
    let line = ["IT-1/2", "ISIL-X", "file", "Carte varie, ecc.", "Titolo \"formale\" & altro", "1901", "1950", "1920-1930", "1943", "3 buste", "Riga uno\nriga due", "Cronologico", "Libero", "Vietata", "Inventario", "Roma", "Milano", "IT-9", "Storia", "Dono", "Stanza 2", "completed", "2020-05-06", "map", "20x30", "color", "Ugo Foto", "Ed. X", "Fondo A", "33.1"];
    for (xml, langs, family) in [(WEB_MARC21, "ita,eng", "family"), (WEB_DANMARC2, "ita;eng", "person")] {
        let l = lib();
        let c = l.0.db();
        let r = import(&c, xml.as_bytes(), false).unwrap();
        assert_eq!((&r["nuovi"], &r["soggetti"], &r["errori"]), (&json!(1), &json!(4), &json!([])));
        assert_eq!(table(&c, &format!("{FULL} FROM archivio_unita")), [line]);
        assert_eq!(table(&c, "SELECT language_codes, published FROM archivio_unita"), [[langs, "1"]]);
        // danMARC2 of the web has no way to say that a name is of a family
        assert_eq!(table(&c, "SELECT s.type, s.authorised_form, coalesce(s.dates_of_existence, ''), r.role FROM archivio_ruoli r JOIN archivio_soggetti s ON s.id = r.soggetto_id ORDER BY 2"), [
            ["person", "Bianchi, Anna", "1880-1960", "creator"], ["corporate", "Comune di Pisa", "", "creator"], [family, "Medici", "", "subject"], ["person", "Verdi, Ada", "", "custodian"],
        ]);
    }
    let l = lib();
    let c = l.0.db();
    import(&c, WEB_MARC21.as_bytes(), false).unwrap();
    assert_eq!(table(&c, "SELECT appraisal, ark_identifier, rights_statement_url FROM archivio_unita"), [["Tenuto tutto", "ark:/12345/abc", "http://rightsstatements.org/vocab/InC/1.0/"]]);
    assert_eq!(table(&c, "SELECT history FROM archivio_soggetti WHERE authorised_form = 'Bianchi, Anna'"), [["Maestra"]]);
    let r = import(&c, WEB_AUTHORITY.as_bytes(), false).unwrap();
    assert_eq!((&r["nuovi"], &r["soggetti"]), (&json!(0), &json!(1)));
    assert_eq!(table(&c, "SELECT parallel_forms, history, dates_of_existence FROM archivio_soggetti WHERE type = 'person' AND authorised_form = 'Medici'"), [["De Medici\nMédicis", "Banchieri\nFirenze", "1200-1743"]]);
}

/// A file of the web says nothing of what only this library keeps, and does not wipe it.
#[test]
fn an_update_leaves_what_the_file_does_not_know() {
    let l = lib();
    let c = l.0.db();
    c.execute_batch("INSERT INTO archivio_unita (id, reference_code, institution_code, level, constructed_title) VALUES (1, 'IT', 'ISIL-X', 'fonds', 'Sopra');
        INSERT INTO archivio_unita (parent_id, reference_code, institution_code, level, constructed_title, extent, version_note, accruals, published) VALUES (1, 'it-1/2', 'isil-x', 'item', 'Vecchio', '1 busta', 'mia', 'none', 0)").unwrap();
    let r = import(&c, WEB_MARC21.as_bytes(), false).unwrap();
    assert_eq!((&r["nuovi"], &r["aggiornati"], &r["anteprima"][0]["nuovo"]), (&json!(0), &json!(1), &json!(false)));
    assert_eq!(table(&c, "SELECT parent_id, level, constructed_title, extent, version_note, accruals, published FROM archivio_unita WHERE id = 2"), [["1", "file", "Carte varie, ecc.", "3 buste", "mia", "none", "0"]]);
}

#[test]
fn a_trial_writes_nothing() {
    let (a, b) = (filled(), lib());
    let xml = out(&a.0.db(), &[], "marcxml");
    let d = b.0.db();
    let r = import(&d, xml.as_bytes(), true).unwrap();
    assert_eq!((&r["nuovi"], &r["soggetti"], r["anteprima"].as_array().unwrap().len()), (&json!(6), &json!(5), 6));
    for t in ["unita", "soggetti", "ruoli", "attivita", "luoghi", "relazioni"] { assert_eq!(count(&d, &format!("archivio_{t}")), 0, "{t}"); }
    // also in the middle of the work of someone else
    let tx = d.unchecked_transaction().unwrap();
    tx.execute("INSERT INTO archivio_unita (reference_code, level, constructed_title) VALUES ('mia', 'item', 'Mia')", []).unwrap();
    import(&tx, xml.as_bytes(), true).unwrap();
    tx.commit().unwrap();
    assert_eq!(table(&d, "SELECT reference_code FROM archivio_unita"), [["mia"]]);
}

#[test]
fn ead3_nests_the_components() {
    let l = filled();
    let c = l.0.db();
    let one = flat(&out(&c, &[10], "ead3"));
    has(&one, "?><ead xmlns=\"http://ead3.archivists.org/schema/\"");
    let at = |s: &str| one.find(s).unwrap_or_else(|| panic!("{s} is not there"));
    // B comes first in the order of the shelf, and holds nothing
    has(&one, "<dsc><c level=\"series\"><did><unittitle encodinganalog=\"245\">Foto.</unittitle><unitid encodinganalog=\"001\">IT-1/B</unitid>");
    let order = [at(">IT-1/B<"), at("</c><c level=\"series\">"), at(">IT-1/A<"), at("<c level=\"file\">"), at(">IT-1/A/1<"), at("<c level=\"item\">"), at(">IT-1/A/1/1<"), at("</c></c></c></dsc></archdesc></ead>")];
    assert!(order.is_sorted(), "{order:?}");
    has(&one, "<archdesc level=\"fonds\" audience=\"internal\"><did><unittitle encodinganalog=\"245\">Carte Bianchi &lt;&amp; figli&gt; ecc.</unittitle>");
    has(&one, "<daterange><fromdate standarddate=\"1890\">1890</fromdate><todate standarddate=\"1950\">1950</todate></daterange>");
    has(&one, "<datesingle standarddate=\"0850\">850</datesingle>");
    has(&one, "<unitdate unitdatetype=\"inclusive\">-44--10</unitdate><");
    has(&one, "<origination label=\"Creator\"><persname encodinganalog=\"100\" relator=\"creator\"><part>Bianchi, Anna</part><part localtype=\"dates\">1880-1960</part></persname><corpname encodinganalog=\"110\" relator=\"creator\"><part>Comune di Pisa</part>");
    has(&one, "<famname encodinganalog=\"600\" relator=\"subject\"><part>Medici</part>");
    has(&one, "<language langcode=\"ita\"/><language langcode=\"eng\"/><language langcode=\"it\"/>");
    let all = flat(&out(&c, &[], "ead3"));
    has(&all, "<eadlist xmlns:xsi=");
    assert_eq!(all.matches("<ead ").count(), 2);
}

#[test]
fn dublin_core_and_mets_describe_and_nest() {
    let l = filled();
    let c = l.0.db();
    c.execute_batch("INSERT INTO archivio_file (unita_id, file, nome, mime) VALUES (14, 'archivio/a b.pdf', 'Lettera.pdf', 'application/pdf')").unwrap();
    let dc = flat(&out(&c, &[10], "dc"));
    has(&dc, "<dc:title>Carte Bianchi &lt;&amp; figli&gt; ecc.</dc:title><dc:title>Archivio \"Bianchi\"</dc:title><dc:creator>Bianchi, Anna</dc:creator>");
    has(&dc, "<dc:creator>Comune di Pisa</dc:creator>");
    has(&dc, "<dc:identifier>IT-1</dc:identifier><dc:identifier>urn:pinakes:ISIL%20%28X%29:IT-1</dc:identifier><dc:identifier>ark:/12345/abc</dc:identifier>");
    has(&dc, "<dc:date>1890/1950</dc:date>");
    has(&dc, "<dc:type>Collection</dc:type>");
    assert_eq!(dc.matches("<oai_dc:dc ").count(), 5);
    has(&flat(&out(&c, &[14], "dc")), "?><oai_dc:dc ");
    let m = flat(&out(&c, &[10], "mets"));
    has(&m, "OBJID=\"ark:/12345/abc\" LABEL=\"Carte Bianchi &lt;&amp; figli&gt; ecc.\"");
    has(&m, "CREATEDATE=\"1999-02-05T00:00:00Z\" LASTMODDATE=\"2024-02-05T00:00:00Z\"");
    assert_eq!(m.matches("<mets:dmdSec ").count(), 5);
    has(&m, "<dc:title>Lettera a \"Ada\"</dc:title><dc:contributor>Comune di Pisa</dc:contributor><dc:identifier>IT-1/A/1/1</dc:identifier>");
    has(&m, "<mets:file ID=\"FILE4_0\" MIMETYPE=\"application/pdf\"><mets:FLocat LOCTYPE=\"URL\" xlink:type=\"simple\" xlink:href=\"archivio%2Fa%20b.pdf\"/>");
    has(&m, "<mets:div TYPE=\"item\" LABEL=\"Lettera a &quot;Ada&quot;\" DMDID=\"DMD4\"><mets:div TYPE=\"Document\" LABEL=\"Lettera.pdf\"><mets:fptr FILEID=\"FILE4_0\"/></mets:div></mets:div></mets:div></mets:div></mets:div></mets:structMap></mets:mets>");
}

#[test]
fn rico_is_one_graph() {
    let l = filled();
    let c = l.0.db();
    let v: Value = serde_json::from_str(&out(&c, &[], "rico")).unwrap();
    let g = v["@graph"].as_array().unwrap();
    let node = |id: &str| g.iter().find(|n| n["@id"] == id).unwrap_or_else(|| panic!("{id} is not there"));
    // six units, five agents, an activity, two places, seven roles, two relations
    assert_eq!(g.len(), 6 + 5 + 1 + 2 + 7 + 2);
    let u = node("urn:pinakes:ISIL%20%28X%29:IT-1");
    assert_eq!((&u["@type"], &u["ric:title"], &u["ric:identifier"]), (&json!("ric:RecordSet"), &json!("Carte Bianchi <& figli> ecc."), &json!("IT-1")));
    assert_eq!(u["rdfs:label"], json!({ "@value": "Carte Bianchi <& figli> ecc.", "@language": "it" }));
    assert_eq!(u["ric:isAssociatedWithDate"], json!({ "ric:hasBeginningDate": { "@value": "1890", "@type": "xsd:gYear" }, "ric:hasEndDate": { "@value": "1950", "@type": "xsd:gYear" }, "@type": "ric:DateRange" }));
    assert_eq!(u["ric:hasOrHadPart"], json!([{ "@id": "urn:pinakes:ISIL%20%28X%29:IT-1%2FB" }, { "@id": "urn:pinakes:ISIL%20%28X%29:IT-1%2FA" }]));
    let a = node("urn:pinakes:ISIL%20%28X%29:IT-1%2FA");
    assert_eq!(a["ric:isAssociatedWithDate"]["ric:hasBeginningDate"]["@value"], "-0044");
    assert_eq!(a["ric:isOrWasIncludedIn"]["@id"], "urn:pinakes:ISIL%20%28X%29:IT-1");
    let p = node("urn:pinakes:agent:5");
    assert_eq!((&p["@type"], &p["ric:beginningDate"], &p["owl:sameAs"]), (&json!("ric:Person"), &json!({ "@value": "1880-03-04", "@type": "xsd:date" }), &json!([{ "@id": "https://viaf.org/viaf/1" }])));
    let r = node("urn:pinakes:relation:10-5-creator");
    assert_eq!((&r["ric:relationType"], &r["ric:relationHasSource"]["@id"], &r["ric:relationHasTarget"]["@id"]), (&json!("ric:isCreatorOf"), &json!("urn:pinakes:agent:5"), &json!("urn:pinakes:ISIL%20%28X%29:IT-1")));
    let t = node("urn:pinakes:activity:1");
    assert_eq!((&t["ric:descriptiveNote"], &t["ric:isOrWasPerformedBy"]["@id"]), (&json!("A scuola\n[ongoing]"), &json!("urn:pinakes:agent:5")));
    assert_eq!(node("urn:pinakes:place:2")["owl:sameAs"], json!([{ "@id": "https://www.geonames.org/3170647" }, { "@id": "https://www.wikidata.org/entity/Q13375" }]));
    assert_eq!(node("urn:pinakes:place:1")["owl:sameAs"], Value::Null);
    assert_eq!((&node("urn:pinakes:relation:2")["ric:certainty"], &node("urn:pinakes:relation:2")["ric:relationHasSource"]["@id"]), (&json!("probable"), &json!("urn:pinakes:place:2")));
    // a branch takes only who has to do with it, and the places over its own
    let v: Value = serde_json::from_str(&out(&c, &[11], "rico")).unwrap();
    let ids: Vec<&str> = v["@graph"].as_array().unwrap().iter().filter(|n| n["@type"] != "ric:Relation").map(|n| n["@id"].as_str().unwrap()).collect();
    assert_eq!(ids[3..], ["urn:pinakes:agent:3", "urn:pinakes:agent:2", "urn:pinakes:place:2", "urn:pinakes:place:1"]);
}

fn record(code: &str, more: &str) -> String {
    format!("<record><leader>00000npcaa2200000 i 4500</leader><controlfield tag=\"001\">{code}</controlfield><datafield tag=\"245\" ind1=\"0\" ind2=\"0\"><subfield code=\"a\">Titolo {code}</subfield></datafield>{more}</record>")
}
fn sub(tag: &str, code: char, v: &str) -> String {
    format!("<datafield tag=\"{tag}\" ind1=\" \" ind2=\" \"><subfield code=\"{code}\">{v}</subfield></datafield>")
}

#[test]
fn hostile_files_are_refused() {
    let bad = (422, "Il file non è un MARCXML leggibile.".to_string());
    let good = format!("<collection>{}</collection>", record("A", ""));
    assert_eq!(refused(&format!("<!DOCTYPE collection [<!ENTITY x \"y\">]>{good}")), bad);
    assert_eq!(refused(&good.replace("Titolo A", "&x;")), bad);
    assert_eq!(refused(&good.replace("</collection>", "")), bad);
    assert_eq!(refused(&good.replace("</record>", "</recor>")), bad);
    assert_eq!(refused(&format!("{good}</collection>")), bad);
    for s in ["", "non è xml", "<html><body>ciao</body></html>", "{}"] { assert_eq!(refused(s), bad, "{s}"); }
    assert_eq!(refused(&" ".repeat(50 * 1024 * 1024 + 1)), (413, "Il file è troppo grande.".into()));
    assert_eq!(refused(&format!("<collection>{}</collection>", "<record><leader/><controlfield tag=\"001\">1</controlfield></record>".repeat(100_001))).0, 413);
    let l = lib();
    assert_eq!(import(&l.0.db(), b"<collection/>", false).unwrap(), json!({ "nuovi": 0, "aggiornati": 0, "soggetti": 0, "errori": [], "anteprima": [] }));
}

#[test]
fn a_circle_never_gets_in() {
    let l = lib();
    let c = l.0.db();
    let above = |p: &str| sub("773", 'w', &format!("(PINAKES){p}"));
    let xml = format!("<collection>\n{}\n{}\n{}\n{}</collection>", record("A", &above("C")), record("B", &above("A")), record("C", &above("B")), record("D", &above("D")));
    let r = import(&c, xml.as_bytes(), false).unwrap();
    let e = "Il livello superiore indicato sta sotto questa stessa unità.";
    assert_eq!((&r["nuovi"], &r["errori"]), (&json!(4), &json!([{ "riga": 4, "errore": e }, { "riga": 5, "errore": e }])));
    assert_eq!(table(&c, "SELECT u.reference_code, p.reference_code FROM archivio_unita u LEFT JOIN archivio_unita p ON p.id = u.parent_id ORDER BY 1"), [["A", "C"], ["B", "A"], ["C", "-"], ["D", "-"]]);
    // one that is there already, made by other means, does not hang what goes out
    c.execute_batch("UPDATE archivio_unita SET parent_id = (SELECT id FROM archivio_unita WHERE reference_code = 'B') WHERE reference_code = 'C'").unwrap();
    for f in ["ead3", "marcxml", "danmarc2", "dc", "mets", "rico"] {
        let s = out(&c, &[], f);
        for u in ["Titolo A", "Titolo B", "Titolo C", "Titolo D"] { has(&s, u); }
    }
}

#[test]
fn a_file_can_turn_the_tree_around() {
    let l = lib();
    let c = l.0.db();
    let above = |p: &str| sub("773", 'w', &format!("(PINAKES){p}"));
    let file = |r: &[(&str, &str)]| format!("<collection>{}</collection>", r.iter().map(|(u, p)| record(u, &if p.is_empty() { String::new() } else { above(p) })).collect::<String>());
    let tree = || table(&c, "SELECT u.reference_code, p.reference_code FROM archivio_unita u LEFT JOIN archivio_unita p ON p.id = u.parent_id ORDER BY 1");
    import(&c, file(&[("R", ""), ("B", "R"), ("A", "B")]).as_bytes(), false).unwrap();
    // B can go under A only once A has left B
    let r = import(&c, file(&[("B", "A"), ("A", "R")]).as_bytes(), false).unwrap();
    assert_eq!(r["errori"], json!([]));
    assert_eq!(tree(), [["A", "R"], ["B", "A"], ["R", "-"]]);
}

#[test]
fn a_deep_branch_is_turned_around_without_hanging() {
    let above = |p: usize| sub("773", 'w', &format!("(PINAKES){p}"));
    let file = |r: Vec<String>| format!("<collection>{}</collection>", r.concat());
    const N: usize = 900;
    for backwards in [false, true] {
        let l = lib();
        let c = l.0.db();
        import(&c, file((0..N).map(|i| record(&i.to_string(), &if i == 0 { String::new() } else { above(i - 1) })).chain([record("R", "")]).collect()).as_bytes(), false).unwrap();
        // every unit but the last waits for the one after it, in the worst order and in the best
        let mut turned: Vec<_> = (0..N).map(|i| record(&i.to_string(), &if i == N - 1 { sub("773", 'w', "(PINAKES)R") } else { above(i + 1) })).collect();
        if backwards { turned.reverse(); }
        assert_eq!(import(&c, file(turned).as_bytes(), false).unwrap()["errori"], json!([]));
        assert_eq!(table(&c, "SELECT count(*) FROM archivio_unita u JOIN archivio_unita p ON p.id = u.parent_id AND CAST(p.reference_code AS INTEGER) = CAST(u.reference_code AS INTEGER) + 1")[0], [(N - 1).to_string()]);
    }
}

#[test]
fn a_very_deep_tree_goes_out() {
    let l = lib();
    let c = l.0.db();
    c.execute_batch("INSERT INTO archivio_unita (id, parent_id, reference_code, level, constructed_title) WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 20000) SELECT i, nullif(i - 1, 0), 'U' || i, 'file', 'T' FROM n").unwrap();
    for f in ["ead3", "mets"] { has(&out(&c, &[], f), "U20000<"); }
}

#[test]
fn wrong_values_find_a_place() {
    let l = lib();
    let c = l.0.db();
    let odd = [sub("351", 'c', "scatolone"), sub("300", 'b', "fucsia"), sub("655", 'a', "Astronavi"), sub("584", 'a', "boh"), sub("245", 'f', "1950-1900"),
        "<datafield tag=\"583\"><subfield code=\"a\">processed</subfield><subfield code=\"c\">2020-13-45</subfield><subfield code=\"l\">forse</subfield></datafield>".into(),
        "<datafield tag=\"700\"><subfield code=\"a\">Neri, Ugo</subfield><subfield code=\"e\">zio</subfield></datafield>".into()].concat();
    let book = "<record><leader>00000nam a2200000 i 4500</leader><controlfield tag=\"001\">9</controlfield><datafield tag=\"245\"><subfield code=\"a\">Un libro</subfield></datafield></record>";
    let dan = "<record type=\"Bibliographic\"><datafield tag=\"001\"><subfield code=\"a\">X</subfield></datafield><datafield tag=\"008\"><subfield code=\"a\">99999999</subfield><subfield code=\"z\">1950</subfield><subfield code=\"c\">q</subfield></datafield><datafield tag=\"245\"><subfield code=\"a\">Danese</subfield></datafield></record>";
    let xml = format!("<collection>{}\n{book}\n{dan}\n{}</collection>", record("W&#1;\u{2}1", &odd), record("", ""));
    let r = import(&c, xml.as_bytes(), false).unwrap();
    let e = "Mancano la segnatura, il titolo o il livello.";
    assert_eq!((&r["nuovi"], &r["errori"]), (&json!(2), &json!([{ "riga": 2, "errore": e }, { "riga": 4, "errore": e }])));
    assert_eq!(table(&c, "SELECT reference_code, level, color_mode, specific_material, accruals, material_status, registration_date, date_start, date_end FROM archivio_unita ORDER BY id"), [
        ["W1", "fonds", "-", "text", "-", "unclassified", "-", "1950", "-"], ["X", "item", "-", "text", "-", "unclassified", "-", "-", "1950"],
    ]);
    assert_eq!(table(&c, "SELECT role FROM archivio_ruoli"), [["associated"]]);
}

/// What XML cannot write is left out, on every road; a carriage return is kept.
#[test]
fn control_characters_do_not_break_the_file() {
    let l = lib();
    let c = l.0.db();
    c.execute("INSERT INTO archivio_unita (reference_code, level, constructed_title, scope_content) VALUES ('A', 'item', ?, ?)", ["Uno\u{1}due\u{fffe}\u{8}", "a\r\nb\tc ]]> \u{1F600}"]).unwrap();
    for f in ["ead3", "marcxml", "danmarc2", "dc", "mets", "rico"] {
        let s = out(&c, &[], f);
        has(&s, "Unodue");
        assert!(!s.contains(['\u{1}', '\u{8}', '\u{fffe}']), "{f}");
    }
    let b = lib();
    import(&b.0.db(), out(&c, &[], "marcxml").as_bytes(), false).unwrap();
    assert_eq!(table(&b.0.db(), "SELECT constructed_title, scope_content FROM archivio_unita"), [["Unodue", "a\r\nb\tc ]]> \u{1F600}"]]);
}

/// Prefixes and an OAI envelope, whose own `record` is not the one that counts.
#[test]
fn envelopes_and_prefixes_do_not_matter() {
    let l = lib();
    let c = l.0.db();
    let inner = record("A", &sub("351", 'c', "Series")).replace("</", "\u{0}").replace('<', "<m:").replace('\u{0}', "</m:");
    let xml = format!("<?xml version=\"1.0\"?><OAI-PMH><ListRecords><record><header><identifier>x</identifier></header><metadata>{inner}</metadata></record></ListRecords></OAI-PMH>");
    let r = import(&c, xml.as_bytes(), false).unwrap();
    assert_eq!(r, json!({ "nuovi": 1, "aggiornati": 0, "soggetti": 0, "errori": [], "anteprima": [{ "reference_code": "A", "constructed_title": "Titolo A", "level": "series", "nuovo": true }] }));
}
