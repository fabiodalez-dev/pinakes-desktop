//! The small functions everything else stands on: words, codes, languages, classes, prices, days.
mod common;
use common::*;
use pinakes_core::{catalog, dewey, isbn, lang, sealed, text};
use serde_json::json;
use std::io::Cursor;

// ---- words ---------------------------------------------------------------------

#[test]
fn blanks_of_every_kind_become_one() {
    assert_eq!(text::collapse("  Il\u{a0}nome\t\tdella \n rosa\u{2003}"), "Il nome della rosa");
    assert_eq!(text::collapse(" \n\t "), "");
}

#[test]
fn trimming_takes_blanks_and_not_what_only_looks_like_them() {
    assert_eq!(text::trim("\0\x0B Dune \r\n"), "Dune");
    // as PHP does: a hard space at the end is part of what was written
    assert_eq!(text::trim("Dune\u{a0}"), "Dune\u{a0}");
}

#[test]
fn entities_are_read_once() {
    assert_eq!(text::decode_entities("Eco &amp; Bompiani &#8211; &quot;Rosa&quot;"), "Eco & Bompiani – \"Rosa\"");
    assert_eq!(text::decode_entities("&amp;lt;"), "&lt;", "what was escaped twice is not opened twice");
    assert_eq!(text::decode_entities("AT&T e R&D"), "AT&T e R&D");
}

#[test]
fn a_title_in_capitals_is_written_as_a_title() {
    assert_eq!(text::title_case("IL NOME DELLA ROSA"), "Il Nome Della Rosa");
    assert_eq!(text::title_case("l'isola di arturo"), "L'isola Di Arturo", "an apostrophe does not open a word");
    assert_eq!(text::title_case("jean-paul sartre"), "Jean-Paul Sartre");
    assert_eq!(text::title_case("éluard"), "Éluard");
}

#[test]
fn accents_and_capitals_do_not_part_two_equal_words() {
    for (a, b) in [("Perché", "PERCHE"), ("Straße", "strasse"), ("Ærø", "aero"), ("Łódź", "lodz"), ("Þór", "thor"), ("Œuvres", "oeuvres"), ("dell’arte", "dell'arte"), ("İstanbul", "istanbul")] {
        assert_eq!(text::fold(a), text::fold(b), "{a} {b}");
    }
    assert_ne!(text::fold("rosa"), text::fold("rossa"));
}

#[test]
fn an_accent_written_in_one_letter_or_in_two_is_the_same() {
    assert_eq!(text::fold("caff\u{e8}"), text::fold("caffe\u{300}"));
}

#[test]
fn folding_again_changes_nothing() {
    for s in ["Il Pendolo di Foucault", "Ærø", "Straße", "日本語", "العربية", "L’isola", ""] { assert_eq!(text::fold(&text::fold(s)), text::fold(s), "{s}"); }
}

#[test]
fn the_tenth_volume_comes_after_the_second() {
    let mut v = ["Volume 10", "Volume 2", "Volume 1", "Volume 002 bis"];
    v.sort_by_key(|s| text::sort_key(s, false));
    assert_eq!(v, ["Volume 1", "Volume 2", "Volume 002 bis", "Volume 10"]);
}

#[test]
fn a_number_longer_than_any_other_is_still_a_number() {
    assert!(text::sort_key("99999999999999999999", false).contains("99999999999999999999"));
    assert_eq!(text::sort_key("000", false), text::sort_key("0", false));
}

#[test]
fn danish_letters_come_after_z_only_in_danish() {
    let order = |danish| { let mut v = vec!["Ørsted", "Zahle", "Åkjær", "Ærø", "Andersen"]; v.sort_by_key(|s| text::sort_key(s, danish)); v };
    assert_eq!(order(true), ["Andersen", "Zahle", "Ærø", "Ørsted", "Åkjær"]);
    assert_eq!(order(false).last(), Some(&"Zahle"));
}

#[test]
fn lines_pasted_from_anywhere_have_no_gaps() {
    assert_eq!(text::lines("Uno \r\n  due\r\rtre\n\n\n\n\nquattro\n\n"), "Uno\ndue\n\ntre\n\nquattro");
}

#[test]
fn a_page_becomes_text_with_its_paragraphs() {
    assert_eq!(text::html_to_plain("<p>Uno&nbsp;e  mezzo</p><p>Due<br/>tre</p>"), "Uno e mezzo\n\nDue\ntre");
    assert_eq!(text::html_to_plain("<ul><li>a</li><li>b</li></ul>"), "a\n\nb");
    assert_eq!(text::html_to_plain(""), "");
}

#[test]
fn only_a_tag_is_taken_for_a_tag() {
    assert_eq!(text::strip_tags("2 <3 e 5> 4"), "2 <3 e 5> 4");
    assert_eq!(text::strip_tags(r#"<a title="a > b" href='x'>qui</a>"#), "qui", "a mark inside quotes does not close it");
    assert_eq!(text::strip_tags("prima<!-- <b>mai</b> -->dopo"), "primadopo");
}

#[test]
fn the_invisible_marks_of_the_catalogues_go_away() {
    assert_eq!(text::normalize_scraped("\u{88}Il \u{89}nome  della rosa"), "Il nome della rosa");
}

#[test]
fn an_edition_loses_what_only_parted_it_from_the_rest() {
    for (a, b) in [("2. ed. /", "2. ed."), ("[Prima edizione].", "Prima edizione"), ("  3a   ed. : ", "3a ed."), ("", "")] { assert_eq!(text::clean_edition(a), b, "{a}"); }
}

#[test]
fn a_place_nobody_knows_is_no_place() {
    for p in ["S.l.", "[s.l.]", "sine loco", "Luogo di pubblicazione non identificato", "o. O.", " : ", ""] { assert_eq!(text::clean_place(p), "", "{p}"); }
    for (a, b) in [("Milano :", "Milano"), ("[Torino]", "Torino"), ("Paris [etc.]", "Paris"), ("Roma [Italia", "Roma"), ("Slatina", "Slatina")] { assert_eq!(text::clean_place(a), b, "{a}"); }
}

#[test]
fn the_same_place_is_said_once() {
    assert_eq!(text::places(&["Milano :", "[Milano]", "S.l.", "Roma"].map(String::from)), "Milano, Roma");
}

// ---- codes ---------------------------------------------------------------------

#[test]
fn an_isbn_goes_to_thirteen_digits_and_back() {
    for ten in ["8845292614", "0306406152", "080442957X", "8806219456"] {
        let Some(long) = isbn::to13(ten) else { assert!(!isbn::is_isbn10(ten), "{ten}"); continue };
        assert!(isbn::is_isbn13(&long) && isbn::to10(&long).as_deref() == Some(ten), "{ten} {long}");
    }
    assert_eq!(isbn::to13("080442957X").as_deref(), Some("9780804429573"));
}

#[test]
fn one_wrong_digit_is_always_found() {
    let good = "9788845292613";
    assert!(isbn::is_isbn13(good));
    for i in 0..13 {
        for d in b'0'..=b'9' {
            let mut b = good.as_bytes().to_vec();
            if b[i] == d { continue; }
            b[i] = d;
            assert!(!isbn::is_isbn13(std::str::from_utf8(&b).unwrap()), "{i} {d}");
        }
    }
}

#[test]
fn what_begins_with_979_has_no_short_form() {
    assert!(isbn::is_isbn13("9791032305690"));
    assert_eq!(isbn::to10("9791032305690"), None);
    assert_eq!(isbn::variants("979-10-323-0569-0"), (None, Some("9791032305690".into())));
}

#[test]
fn a_barcode_of_a_shop_is_not_a_book() {
    assert_eq!(isbn::variants("8001120001234"), (None, None));
    // twelve digits are an American barcode: the thirteenth is a zero in front
    assert_eq!(isbn::normalize_ean("012345678905").as_deref(), Some("0012345678905"));
    for bad in ["", "12345", "01234567890a", "8001120001230000"] { assert_eq!(isbn::normalize_ean(bad), None, "{bad}"); }
}

#[test]
fn a_code_is_read_however_a_person_writes_it() {
    for s in ["ISBN 978-88-452-9261-3", "isbn-13: 978 88 452 9261 3", "978.88.452.9261.3", "978–88–452–9261–3", "ISBN:9788845292613", "\u{a0}9788845292613 "] { assert_eq!(isbn::typed(s).as_deref(), Some("9788845292613"), "{s}"); }
    for s in ["", "ISBN", "9788845292614", "il nome della rosa", "٩٧٨٨٨٤٥٢٩٢٦١٣"] { assert_eq!(isbn::typed(s), None, "{s}"); }
}

#[test]
fn codes_are_found_in_a_message_and_a_year_is_not_one() {
    let found = isbn::in_text("Uscito nel 1980 (ISBN 978-88-452-9261-3), 14,00 euro, tel. 02 1234567. Anche 9788845292614.", 10);
    assert_eq!(found, [("978-88-452-9261-3".to_string(), Some("9788845292613".to_string())), ("9788845292614".to_string(), None)]);
    assert_eq!(isbn::in_text("9788845292613 9788845292613 9788845292613", 2).len(), 2, "no more than one asks for");
}

// ---- languages and classes -------------------------------------------------------

#[test]
fn a_language_has_one_name_whoever_says_it() {
    for s in ["it", "ITA", "italian", "Italiano", " italiano "] { assert_eq!(lang::normalize(s), "Italiano", "{s}"); }
    assert_eq!(lang::normalize("ita, eng; fre"), "Italiano, English, Français");
    assert_eq!(lang::normalize("Italiano e francese"), "Italiano, Français");
    assert_eq!(lang::normalize("it, Italian, ITALIANO"), "Italiano");
}

#[test]
fn a_language_that_is_not_in_the_list_is_kept_and_none_is_not_italian() {
    assert_eq!(lang::normalize("esperanto"), "Esperanto");
    assert_eq!(lang::normalize(" , "), "");
    // the word that joins two languages also stands inside a name that is one
    assert_eq!(lang::normalize("lingua e dialetto"), "Lingua E Dialetto");
}

#[test]
fn every_language_goes_to_its_code_and_back() {
    for n in lang::NATIVE {
        let c = lang::code(n);
        assert!(c.len() == 2 && lang::native(&c) == Some(n) && lang::normalize(&c) == n, "{n} {c}");
        assert_eq!(lang::normalize(&lang::english(n)), n, "{n}");
    }
    assert_eq!(lang::codes("Italiano, English, "), ["it", "en"]);
}

#[test]
fn a_text_says_its_language_and_a_title_does_not() {
    assert_eq!(lang::guess("Era una bella giornata di aprile e gli orologi battevano le tredici, quando il signor Smith con la testa china sul petto entrò nel palazzo."), Some("it"));
    assert_eq!(lang::guess("It was a bright cold day in April and the clocks were striking thirteen, when he slipped quickly into the building with his chin on his breast."), Some("en"));
    for s in ["", "Il nome della rosa", "1984", "Vincent van Gogh, Ludwig van Beethoven, Anthony van Dyck"] { assert_eq!(lang::guess(s), None, "{s}"); }
}

#[test]
fn a_class_knows_what_it_is_under() {
    assert_eq!(dewey::chain("853.914"), ["800", "850", "853", "853.9", "853.91", "853.914"]);
    assert_eq!(dewey::chain("800"), ["800"]);
    for bad in ["", "85", "8534", "853.", "853,9", "abc", "853.9141234567890"] { assert!(dewey::chain(bad).is_empty() && dewey::level(bad).is_none(), "{bad}"); }
}

#[test]
fn the_ten_classes_have_a_name_in_every_language() {
    for l in ["it", "en", "fr", "de", "es", "ca", "da", "ar", "zh"] {
        for c in 0..10 { assert!(dewey::name(&format!("{c}00"), l).is_some_and(|n| !n.trim().is_empty()), "{l} {c}00"); }
    }
    assert_eq!(dewey::name("800", "it-IT"), dewey::name("800", "it"));
    assert_eq!(dewey::name("800", "xx"), dewey::name("800", "en"), "a language without a table reads the English one");
}

#[test]
fn a_class_is_found_by_its_number_and_by_its_words() {
    assert!(dewey::search("85", "it").iter().all(|e| e.code.starts_with("85")) && !dewey::search("85", "it").is_empty());
    let name = dewey::name("850", "it").unwrap();
    assert!(dewey::search(&name.to_uppercase(), "it").iter().any(|e| e.code == "850"), "{name}");
}

// ---- prices and days ---------------------------------------------------------------

#[test]
fn a_price_is_read_with_the_comma_or_the_point() {
    for (s, v) in [("12,50", 12.5), ("12.50", 12.5), ("€ 12,50", 12.5), ("1.234,56", 1234.56), ("1,234.56", 1234.56), ("0", 0.0)] { assert_eq!(catalog::price(s).unwrap(), Some(v), "{s}"); }
    assert_eq!(catalog::price("  ").unwrap(), None);
    for s in ["-3", "gratis", "1-2"] { assert_eq!(catalog::price(s).unwrap_err().status, 422, "{s}"); }
}

#[test]
fn a_day_that_does_not_exist_is_no_day() {
    for d in ["2024-02-29", "2000-02-29", "1999-12-31"] { assert!(catalog::is_date(d), "{d}"); }
    for d in ["2023-02-29", "1900-02-29", "2024-13-01", "2024-04-31", "2024-4-1", "24-04-01", "2024-04-01 ", "", "٢٠٢٤-٠٤-٠١"] { assert!(!catalog::is_date(d), "{d}"); }
}

#[test]
fn a_day_that_does_not_exist_is_refused_wherever_it_is_written() {
    let l = lib();
    let b = l.book(json!({ "titolo": "Uno" }));
    let w = l.book(json!({ "titolo": "Due", "is_desiderata": 1 }));
    for (m, p, v) in [("PUT", format!("/api/books/{b}"), json!({ "data_acquisizione": "2023-02-29" })), ("POST", "/api/loans".into(), json!({ "libro_id": b, "persona": "Marta", "data_prestito": "2023-02-29" })),
        ("POST", format!("/api/books/{b}/readings"), json!({ "fine": "2023-02-29" })), ("POST", format!("/api/books/{b}/sessions"), json!({ "giorno": "2023-02-29", "pagine": 3 })),
        ("POST", format!("/api/books/{b}/leave"), json!({ "motivo": "perso", "giorno": "2023-02-29" })), ("PUT", format!("/api/books/{w}/order"), json!({ "acquisto": "ordinato", "atteso_il": "2023-02-29" }))] {
        assert_eq!(l.no(m, &p, v).0, 422, "{m} {p}");
    }
}

// ---- what is shut with a word --------------------------------------------------------

#[test]
fn a_sealed_file_cut_anywhere_is_never_taken_for_whole() {
    let file = sealed::seal(&mut Cursor::new(vec![7u8; 70_000]), vec![], "una parola lunga").unwrap();
    for cut in [0, 10, file.len() / 2, file.len() - 16, file.len() - 1] {
        assert!(sealed::open(Cursor::new(&file[..cut]), &mut vec![], "una parola lunga").is_err(), "{cut} of {}", file.len());
    }
}
