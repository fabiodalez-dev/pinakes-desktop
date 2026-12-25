# Pinakes Desktop: test matrix

Source: `tests/` of Pinakes 0.9.9 (`origin/main`, commit a3e27226). The list was produced with `find tests -type f` (excluding `.DS_Store`, `playwright-report/`, `test-results/`): **922 files**, each classified exactly once below.

- **PORT**: the behaviours tested belong to features kept in the desktop app; rewrite the file against the desktop app.
- **PARTIAL**: only the part after `KEEP:` is carried over.
- **N/A**: nothing to carry over; the reason category says why.
- Target `rust`: test of `core` (`cargo test`, in-memory or temp-dir SQLite, recorded HTTP answers). Target `e2e`: Playwright against `devserver`.

## Reading rules that apply to every PORT/PARTIAL row

The rows describe the Pinakes behaviour. Where the desktop data model is simpler, carry over the behaviour in its simpler form:

1. **Copies.** A book has only `copie_totali`. "A copy is out" means one open loan; "no free copy" means open loans = `copie_totali`. Copy states (maintenance, lost, damaged), inventory codes and per-copy assertions are dropped.
2. **Lending.** A loan is book + person + date out + optional due date + return date. Overdue = open and due date before today. Anything about reservations, pending/scheduled states, approval, pickup, renewals caps, fines is dropped even when a KEEP sentence mentions the surrounding flow.
3. **Series.** Flat series (name, description, book number). Hierarchy, universes, cycles, groups, spin-offs, `is_completa`, several series per book and volumes of a multi-volume work are dropped; create, rename, merge-on-rename, bulk assign, delete-clears-books and autocomplete are kept.
4. **Locations.** One location = room + bookcase + shelf (free text). Multi-character bookcase codes, create/delete with confirmation and "delete clears the book position" are kept; shelf levels by genre and progressive positions computed per shelf are dropped.
5. **Search.** Substring match over folded text, not MySQL FULLTEXT: assertions about relevance order, stop words or minimum token length are dropped; accent/case folding and quoted exact search are kept.
6. **Auth and HTTP.** No login, CSRF, sessions or status-code redirects. A test step "log in as admin" becomes "open the app".
7. **Descriptions** are plain text on desktop: TinyMCE steps become typing in a textarea; HTML-sanitising assertions become "markup typed or imported is stored as plain text and shown literally".

## Counts

| class | files |
|---|---|
| PORT | 75 |
| PARTIAL | 138 |
| N/A | 709 |
| **total** | **922** |

PORT + PARTIAL by target: e2e 52, rust 120, rust+e2e 41.

| kind | PORT | PARTIAL | N/A |
|---|---|---|---|
| spec.js (Playwright) | 32 | 65 | 194 |
| unit.php | 36 | 66 | 427 |
| other .php | 0 | 5 | 18 |
| fixtures/helpers/other | 7 | 2 | 70 |

PORT + PARTIAL by area: books 21, lending 20, scraping 16, series 13, exact-search 13, i18n 12, csv-import 12, authors 11, search 11, librarything 10, covers 9, contributors 8, ui 7, isbn 7, publishers 5, text-sanitize 5, media-fields 5, genres 5, backup 4, settings 4, csv-export 3, shelves 3, dewey 2, other 2, languages 2, all 1, dashboard 1, personal-fields 1.

| N/A reason | files | meaning |
|---|---|---|
| `plugin-dropped` | 142 | plugin system and plugins not kept (archives, emeroteca, book club, digital library, desiderata, discogs, musicbrainz, deezer, goodlib, frbr-lrm, dewey-editor, viaf) |
| `circulation` | 124 | public-library circulation: reservations, queues, approval, pickup, renewals, fines, ledger, patron types/cards, closures, attendance, stocktake |
| `fixture-unused` | 69 | fixture, helper, seed or config used only by dropped areas |
| `multi-user-auth` | 55 | users, roles, login, sessions, CSRF, rate limiting, security headers and logs |
| `mobile-api` | 50 | mobile API plugin and Android app |
| `mysql-migration` | 45 | MySQL/MariaDB schema, migrations, triggers, schema repair, mysqli transactions |
| `protocol-server` | 40 | inbound interoperability servers and formats: SRU/Z39.50 server, OAI-PMH, NCIP, OpenURL, ResourceSync, BIBFRAME, MARC export, catalogue cards |
| `updater-release` | 38 | updater, release packaging, version gates, web backup manager, CI scripts |
| `public-site` | 35 | public catalogue/OPAC, catalogue mode, patron reviews, contact form, cookies/GDPR, feeds, public API |
| `installer` | 29 | web install wizard, .htaccess, Apache/LiteSpeed/container/PHP runtime |
| `cms-events` | 23 | CMS pages, home content, events, public themes, SEO, sitemap |
| `email` | 20 | email, notifications, templates, outbox |
| `sru-marc-client` | 17 | generic SRU/MARC lookup client and MARC import (deferred, see PLAN.md section 4) |
| `php-view-markup` | 14 | asserts PHP view markup or source-code shape only |
| `per-copy-inventory` | 8 | per-copy rows, inventory numbers, copy states and labels |

`tests/full-test.spec.js` counts once above (PARTIAL); its 171 tests are classified one by one in the last section: 77 PORT, 11 PARTIAL, 83 N/A.

## Outcome

The tests were rewritten, not translated line by line: each row says where the behaviour of that file is checked now, or why it is not. Plain names are tests of `core/tests/*.rs`; `e2e` names are Playwright tests of `e2e/*.spec.js`; in the third table and in the one on `full-test.spec.js`, R is `core/tests/port_c.rs` and E is `e2e/port_c.spec.js`. All of them run in CI.

### What Pinakes Desktop does differently, on purpose

| Pinakes on the web | Pinakes Desktop | why |
|---|---|---|
| a genre reserved for a shelf cannot be deleted | it can; the shelf stays and only loses the suggestion | at home the genre of a shelf is a hint, not a rule |
| a book may have no copies | a book has at least one; what is not there is a wish | one place for what is owned and one for what is wanted |
| a row with the number of a book and another title is refused, or updates that book | it is a new book, unless a code or title and author say otherwise | a number in a file may come from any program, and must never overwrite somebody else's book |
| an empty cell clears the field | an empty cell changes nothing | a half-filled spreadsheet must not erase a collection |
| a selection with a lent book is refused whole | the free books are done, the lent one is reported | |
| deleting a book twice | the second time does nothing and is not an error | |
| descriptions in HTML | descriptions in plain text | |
| images up to 5 MB, encoded again | up to 10 MB, kept as they are | |
| relevance order, stop words, counts next to filters, column chooser, accent colour, delimiter of the export | not there | |

Not run, because they need the network or another program: real downloads and redirects of the catalogues (the answers are recorded), axe-core, other browser engines, two restores at the same instant.

### PORT

| file | where |
|---|---|
| `api-book-scraper-identifiers.unit.php` | done: a_code_becomes_isbns_only_when_it_is_one, the_codes_a_source_gives_are_its_own. Not carried: a barcode sent to one's own source (here it is asked for ISBNs only) |
| `api-book-scraper-settings.unit.php` | done: a_source_of_ones_own_speaks_https. Also covered by library.rs settings_and_first_run |
| `book-create-edit-351.spec.js` | done: a_book_comes_back_as_it_was_written, e2e "a book by hand" |
| `book-field-types.unit.php` | done: a_book_comes_back_as_it_was_written (trim, submitted stato and copie_disponibili ignored). Not applicable: the default "acquisto", the 50 letter cut and the status labels, since tipo_acquisizione is not in the form and copies have no status |
| `book-fields-form.spec.js` | done: a_book_comes_back_as_it_was_written, e2e "a book by hand" (3 copies). Not applicable: non_disponibile badge, status, 0 copies (a wish is the 0 case: library.rs wishes_are_not_part_of_the_collection) |
| `book-form-regression-guards.spec.js` | done: e2e "publishers". Root genre repopulating a second list: not applicable, one list with whole paths |
| `book-repository-delete-archived.unit.php` | done: deleting_twice_is_deleting_once. Not carried: clearing the position, which stays for a restore |
| `bookdescription-render-313.unit.php` | done: descriptions_keep_their_paragraphs, e2e "a description shows its lines" |
| `bookrepository-scraped-precedence.spec.js` | done: completing_keeps_what_is_there. Also lookup.rs completing_fills_gaps_and_changes_nothing_else |
| `bulk-field-edit-380.unit.php` | done: many_books_change_together_or_not_at_all. Not applicable: import ownership, "genre only where empty" (no such mode) |
| `catalog-borrowed-count-empty-copies.spec.js` | done: only_a_lent_book_is_lent, e2e "only the lent book" |
| `collane-management.spec.js` | done: a_series_and_its_books, e2e "a series", e2e "the whole page at once" |
| `contributor-autocomplete-config.unit.php` | done: an_author_is_found_surname_first, e2e "authors: picked by click" |
| `contributor-roles-237.unit.php` | done: names_are_read_as_people, a_pen_name_finds_but_does_not_stand_in, entities_in_a_name_are_decoded. Not applicable: own/stale links per source (no provenance) |
| `contributor-roundtrip-roles.unit.php` | done: roles_out_and_back. Difference: an empty role column never clears |
| `csv-scraping-family-gate-380.unit.php` | not applicable: an import asks no catalogue; completing afterwards only fills gaps (completing_keeps_what_is_there) |
| `data-integrity-audit.spec.js` | done: a_csv_goes_out_whole_and_comes_back, columns_with_the_same_meaning, genres_move_merge_and_go, merging_and_deleting_people_and_publishers, several_publishers. Empty author keeps authors: transfer.rs a_second_import_updates_and_never_erases. Not applicable: copies by status, same-name publishers (names are unique) |
| `dewey-cascade-404.spec.js` | done: dewey_codes, e2e "a Dewey code deeper than the tables" |
| `dewey-validator.unit.php` | done: dewey_codes. More in golden.rs |
| `exact-quoted-search-501.unit.php` | done: quotes_make_a_term_exact, quoted_and_unquoted_searches, names_are_read_as_people, entities_in_a_name_are_decoded. More in golden.rs and library.rs searching |
| `exact-search-core-501.unit.php` | done: quotes_make_a_term_exact, quoted_and_unquoted_searches. parseFilter: golden.rs. Not carried: order of results, garbled UTF-8 |
| `fixtures/test_import_languages.csv` | done: a_csv_in_many_languages |
| `fixtures/test_import_languages.tsv` | done: a_librarything_file_in_many_languages |
| `flows-d3-author-publisher-merge-delete.unit.php` | done: merging_and_deleting_people_and_publishers, a_missing_duplicate_does_not_stop_a_merge. Not applicable: photo file, delete of many at once |
| `flows-d3-bulk-enrichment-fairness.unit.php` | done: completing_keeps_what_is_there. Not applicable: persisted cursor (the page goes through the whole list once) |
| `flows-d3-cover-download-size-cap.unit.php` | done: a_cover_too_large_says_so. Not carried: stopping the download early (needs a live server) |
| `flows-d3-publisher-form-fields.unit.php` | done: a_publisher_card, e2e "cards of people and publishers". Not applicable: emails, tax code, address (not kept here) |
| `genre-bugs.spec.js` | done: genres_move_merge_and_go, e2e "genres". Also library.rs genres_are_a_tree_of_three_levels |
| `genre-cascade-delete.unit.php` | done: genres_move_merge_and_go, a_genre_with_a_shelf_can_go. Not applicable: cascade delete (absent) |
| `genre-merge-rearrange.spec.js` | done: genres_move_merge_and_go, e2e "genres"; the merge by clicks: books.spec.js "genres: open the branch, add below, merge" |
| `html-sanitizer.unit.php` | done: descriptions_keep_their_paragraphs, less_than_is_not_a_tag, e2e "a description shows its lines". Not applicable: the list of allowed tags |
| `import-csv-e2e.spec.js` | done: an_import_changes_only_the_chosen_fields, an_import_leaves_the_year_alone_and_needs_no_title, a_tsv_overwrites_every_family, whole_libraries_come_in_without_errors, e2e "whole files". Difference: an empty series cell erases nothing |
| `import-librarything-e2e.spec.js` | done: whole_libraries_come_in_without_errors, a_librarything_file_lends_only_what_is_lent, e2e "whole files" |
| `import-upc-348.spec.js` | done: a_twelve_digit_barcode_gets_its_zero, e2e "whole files" |
| `import-upc-normalization-348.unit.php` | done: a_twelve_digit_barcode_gets_its_zero |
| `issue-153-scaffale-multichar.spec.js` | done: bookcases_with_long_codes, e2e "two bookcases" |
| `issue-163-author-photo.spec.js` | not applicable: authors have no photo |
| `issue-164-scan-enter.spec.js` | done: e2e "Enter with an empty search". Enter with a code: books.spec.js "by ISBN" |
| `issue-165-cover-replace.spec.js` | done: a_cover_is_replaced_kept_and_removed, e2e "a cover". Also library.rs covers |
| `issue-173-cover-save.spec.js` | done: a_cover_is_replaced_kept_and_removed, a_cover_from_inside_the_house_writes_no_file. Also lookup.rs covers_never_come_from_the_home_network. Not carried: a real redirect (needs a live server) |
| `issue-179-series-autocomplete.spec.js` | done: e2e "a series", e2e "Enter in a name". Not applicable: universe, group, cycle |
| `issue-380-bulk-edit.spec.js` | done: many_books_change_together_or_not_at_all, e2e "the whole page at once". Replacing people, other roles and publishers: in the API only, no control in the dialog |
| `issue-501-quoted-new-author.spec.js` | done: quotes_tell_two_authors_apart, e2e "quotes add an author" |
| `issue-74-author-autocomplete.spec.js` | done: e2e "authors: picked by click", e2e "Enter in a name" |
| `issue-74-author-selection.spec.js` | done: e2e "authors: picked by click", quotes_tell_two_authors_apart |
| `issue-83-90-csv-genre.spec.js` | done: a_csv_goes_out_whole_and_comes_back, e2e "genres" |
| `librarything-search-index-conflicts.unit.php` | done: a_librarything_row_and_two_books, a_row_with_the_codes_of_two_books_is_refused |
| `mobile-language-filter-282.unit.php` | done: languages_and_the_order_by_author, a_language_has_one_spelling. The filter value itself is exact, but stored names have one spelling |
| `mobile-search-relevance.unit.php` | done: every_field_is_searched, a_star_alone_is_not_a_word. Not applicable: order by relevance |
| `multi-publisher.spec.js` | done: several_publishers, e2e "publishers" |
| `plugin-goodreads-cover.unit.php` | done: a_goodreads_cover |
| `richtext-nl2br-313.unit.php` | done: descriptions_keep_their_paragraphs, e2e "a description shows its lines" |
| `scrape-e2e-stub.unit.php` | not applicable: the recorded answers (scrape::Recorded, PINAKES_FIXTURES) do this job; lookup.rs uses them |
| `scraping-form-25.spec.js` | done: e2e "a book by hand", e2e "a looked-up book". Also books.spec.js "by ISBN", "the form refuses and says where". Not applicable: panel of alternatives per source |
| `scraping-service-pipeline.unit.php` | done: a_code_becomes_isbns_only_when_it_is_one, every_catalogue_is_asked_for_the_same_code. Also lookup.rs unknown_wrong_and_unreachable_are_three_answers. Not applicable: retrying a source that failed (not done here) |
| `search-index-builder.unit.php` | done: small_words_and_signs_are_searched |
| `search-relevance-weighting.unit.php` | done: every_field_is_searched, a_star_alone_is_not_a_word. Not applicable: order by relevance |
| `security-audit-search-term-cap.unit.php` | done: a_repeated_word_counts_once. Not carried: cut of the text at 200 letters |
| `security-audit-ssrf-hop-port.unit.php` | done: only_the_web_on_its_own_ports (the gate each redirect passes). Not carried: a real chain of redirects (needs a live server) |
| `security-audit-ssrf-ip-ranges.unit.php` | done: only_public_addresses_are_public, a_public_address_behind_nat64_is_public |
| `seeds/books-general.csv` | done: whole_libraries_come_in_without_errors |
| `seeds/books-seed.sql` | done: a_series_and_its_books (volumes built in the test; the SQL file is not converted) |
| `seeds/import-csv-20books.csv` | done: whole_libraries_come_in_without_errors, e2e "whole files" |
| `seeds/import-librarything-20books.tsv` | done: whole_libraries_come_in_without_errors, a_librarything_file_lends_only_what_is_lent, e2e "whole files" |
| `seeds/librarything-aldebaran.tsv` | done: a_librarything_series. Its "Year published" and "Language" columns are read neither by Pinakes nor here |
| `series-collane-crud.spec.js` | done: a_series_and_its_books, series_are_in_alphabetical_order, volumes_go_by_number_then_by_word. Not applicable: cycles, groups, several series for a book |
| `series-cycles.spec.js` | done: a_series_and_its_books, e2e "a series". Not applicable: groups, cycles, spin-offs |
| `series-rename-same-row.unit.php` | done: renaming_a_series. Also library.rs publishers_and_series |
| `settings-get-default-missing.unit.php` | done: a_setting_never_written_is_not_an_empty_one |
| `swal-authors.spec.js` | done: e2e "cards of people and publishers", a_publisher_card, nobody_dies_before_being_born. Not applicable: delete of many at once, export of authors |
| `swal-publishers.spec.js` | done: e2e "cards of people and publishers", a_publisher_card. Not applicable: email, delete of many at once. Not carried: errors when the server fails during a merge |
| `swal-series-collane.spec.js` | done: e2e "a series" (merge and delete ask first), a_series_and_its_books. Not applicable: removing one book from the page of the series (done from the book) |
| `theme-readable-accent.unit.php` | not applicable: no accent colour setting |
| `upload-served-url.spec.js` | done: e2e "a cover", a_cover_is_replaced_kept_and_removed |
| `z39-ssrf-protocols.unit.php` | done: only_the_web_on_its_own_ports |

### PARTIAL, first half

| file | where |
|---|---|
| `accessibility-cross-browser.spec.js` | done: e2e `every page: one title, landmarks, a name for every control`, `a dialog is reached, closed and left by keyboard`. axe-core and the other browser engines were not run |
| `admin-features.spec.js` | done: e2e `settings stay after a reload`; ISBN lookup and one loan per copy already covered by books.spec.js `by ISBN…`, home.spec.js `a loan…` |
| `admin-list-pagination-544.spec.js` | done: e2e `page after page: no book twice, and the new page starts from its top`. The second pager above the list does not exist in the desktop app |
| `advisory-lock-contract.unit.php` | done: `the_same_code_in_any_field_is_the_same_edition` |
| `atomic-book-create-356.spec.js` | done: `a_book_is_saved_whole_or_not_at_all`, `a_book_has_at_least_one_copy`, e2e `more copies from the form` |
| `atomic-book-create-356.unit.php` | done: `a_book_is_saved_whole_or_not_at_all`, `a_book_has_at_least_one_copy` |
| `attiva-context-translation.unit.php` | not applicable because the word "Attiva" is not a sentence of the desktop interface; i18n.test.mjs checks every sentence that is used |
| `auth-custom-css-and-contributor-help.unit.php` | not applicable because there is no custom CSS and no contributor help text; translations covered by i18n.test.mjs |
| `author-merge-integrity-pr323.unit.php` | done: `merging_authors_keeps_every_credit_once`, `an_author_named_twice_is_merged_once` |
| `backup-partial-restore.unit.php` | done: `a_damaged_backup_replaces_nothing` |
| `backup-restore-origins.unit.php` | done: `no_safety_copy_no_restore` |
| `backup-restore.spec.js` | done: `a_damaged_backup_replaces_nothing`; the good restore also covered by transfer.rs `backup_and_restore` and home.spec.js `a backup brings everything back` |
| `book-change-stamp.integration.php` | done: `renaming_marks_the_books_as_changed` |
| `book-delete-live-queue.unit.php` | done: `a_returned_loan_does_not_hold_a_book`. Refusing the whole selection was not ported: library.rs `many_books_at_once` fixes the opposite rule |
| `book-field-types-static.spec.js` | done: `copies_out_and_copies_here` (what is lent is never read from the form); field types covered by library.rs |
| `book-form-comprehensive.spec.js` | done: `issn_year_and_series_mates`, e2e `the form: a title is needed, an ISSN is checked, both are kept`; genres by books.spec.js `by hand…` |
| `bookclub-isbn-equivalence.unit.php` | done: `isbn_equivalence` |
| `bookclub-publisher-dedup.unit.php` | done: `a_publisher_is_found_or_created_once` |
| `bookclub-uq-bcbooks-and-isbn-checksum.unit.php` | done: `isbn_equivalence` |
| `books-list-wanted-columns-558.spec.js` | done: e2e `the list shows what is out and what is at home`, `filters add up…`; there is no column chooser |
| `books-list-wanted-columns-558.unit.php` | done: `series_and_places_count_like_numbers`, `lists_in_order_without_holes` |
| `branch-fix-consistency.spec.js` | done: `a_librarything_row_and_back` |
| `bulk-enrich.spec.js` | done: `what_is_left_to_complete`; there is no switch for automatic completion |
| `catalog-articles-412.unit.php` | done: `lists_in_order_without_holes`, `genres_hold_what_is_below_them` |
| `catalog-articles-controller-412.unit.php` | done: `the_books_of_one_person_only` |
| `catalog-facets.spec.js` | done: e2e `filters add up, show as chips and go away one by one`, `the newer search wins over a slower one`, `lists_in_order_without_holes`; counts per facet do not exist |
| `catalog-materialization-db.unit.php` | done: `the_order_by_author_follows_the_people`, `names_in_a_cell_and_on_a_cover` |
| `catalog-reserved-category.spec.js` | done: `copies_out_and_copies_here`, e2e `filters add up…`; there are no reservations |
| `code-quality.spec.js` | covered already by i18n.test.mjs (sentences and placeholders in all languages); the rest reads PHP source |
| `contributor-plugin-compatibility-237.unit.php` | done: `a_pen_name_is_searched_but_never_guessed` |
| `core-entity-hooks-140.unit.php` | done: `a_publisher_is_found_or_created_once`; plugin hooks do not exist |
| `csv-formula-escape-roundtrip.unit.php` | done: `a_file_gives_back_what_was_written`. Titles starting with TAB or CR not ported: titles are trimmed on saving |
| `danish-locale-279.unit.php` | covered already by i18n.test.mjs; also e2e `dates and page language follow the interface` |
| `desiderata-csv-affirmative.unit.php` | done: `headers_and_yes_in_five_languages` |
| `discogs-advanced.spec.js` | done: `a_record_stays_a_record`, e2e `only the records`; the lookup by home.rs `a_record_from_discogs` |
| `exact-search-backend-501.unit.php` | done: `quotes_keep_the_accents_in_every_list`, `suggestions_and_codes_with_quotes` |
| `exact-search-dedup-501.unit.php` | done: `a_name_goes_to_its_own_spelling`, `quotes_make_another_person`, `quotes_make_another_publisher`, `quoted_people_in_a_file` |
| `exact-search-fulltext-501.unit.php` | done: `a_quoted_word_starts_a_word`; relevance order and stop words do not exist |
| `extra-features.spec.js` | done: e2e `more copies from the form`, `from the wish list to the shelf` |
| `film-cataloguing-539.spec.js` | done: e2e `a film has its card, a book does not`, `the_facts_of_a_film` |
| `film-cataloguing-539.unit.php` | done: `what_is_a_film`, `the_facts_of_a_film` |
| `flows-d3-catalogue-queries.unit.php` | done: `looking_creates_nothing_and_the_trash_is_left_alone`, `genres_hold_what_is_below_them` |
| `flows-d3-import-rules-and-routes.unit.php` | done: `what_is_left_to_complete`, `import_errors_carry_the_text_as_it_is`, e2e `an import says which title went wrong, letter by letter`; the export has no choice of delimiter |
| `flows-d3-librarything-import-matching.unit.php` | done: `a_number_of_librarything_never_overwrites_a_stranger`, `a_row_with_the_code_of_another_book_is_refused`, `the_same_number_with_another_title_is_another_book` |
| `flows-d4-cms-reviews-misc.unit.php` | done: `genres_hold_what_is_below_them` (genre loops) |
| `fr-bnf-merge-consistency.spec.js` | covered already by i18n.test.mjs and lookup.rs `real_answers` |
| `full-test.spec.js` | covered already by books.spec.js and home.spec.js for books, ISBN lookup, authors, publishers, genres, import, shelves and loans; `settings stay after a reload` adds 11.1. Compared by phase, not test by test |
| `helpers/branch-fix-harness.php` | not applicable because it is a helper; its rows are used in `a_librarything_row_and_back` |
| `helpers/e2e-fixtures.js` | not applicable because it is a helper; e2e/lib.js does the same job |
| `helpers/exact-search-501-seed.php` | not applicable because it is a helper; its names are used in the tests on quotes |
| `helpers/exact-search-501.js` | not applicable because it is a helper; its names are used in the tests on quotes |
| `helpers/exact-search-501.php` | not applicable because it is a helper; its names are used in the tests on quotes |
| `home-available-count-288.unit.php` | done: `copies_out_and_copies_here`, `a_book_has_at_least_one_copy` |
| `install-compat-standard.spec.js` | covered already by library.rs `settings_and_first_run`, i18n.test.mjs |
| `install-french.spec.js` | covered already by library.rs `settings_and_first_run`, home.spec.js `settings and the other languages`; also e2e `dates and page language follow the interface` |
| `issue-237-contributors.spec.js` | done: e2e `a person is found by pen name; every role stays in its place`, `a_pen_name_is_searched_but_never_guessed` |
| `issue-237-regression.unit.php` | done: `an_imported_role_replaces_the_one_before`, `names_in_a_cell_and_on_a_cover`, `completing_adds_the_author_to_a_lone_translator` |
| `issue-501-admin-lists.spec.js` | done: `quotes_keep_the_accents_in_every_list`, e2e `quotes keep the accents…` |
| `issue-501-exact-quoted-search.spec.js` | done: e2e `quotes keep the accents…` |
| `issue-501-name-pages.spec.js` | done: e2e `quotes keep the accents…`, `the_books_of_one_person_only` |
| `issue-501-quoted-hint.spec.js` | done: e2e `the search says that quotes ask for the exact words` |
| `issue-501-search-fields.spec.js` | done: `people_and_publishers_by_what_is_written_on_them` |
| `issue-501-search-hint.spec.js` | done: e2e `the search says that quotes ask for the exact words` |
| `issue-75-issn-series-volumes.spec.js` | done: `issn_year_and_series_mates` (its ISSN and series cases pass), e2e `the form…` |
| `issues-301-306.unit.php` | done: `the_books_of_one_person_only`, `the_count_of_a_genre_includes_its_children` |
| `issues-333-336-338.spec.js` | not applicable because what is kept is `is_completa`, and desktop series are flat |
| `language-derived-stats.unit.php` | covered already by i18n.test.mjs |
| `language-export-completeness.unit.php` | covered already by i18n.test.mjs |
| `loan-bulk-extend-ui-281.spec.js` | done: e2e `a late loan with a new date is late no more`; there is no extension of several loans at once |
| `loan-edge-cases.unit.php` | done: `copies_out_and_copies_here` |
| `loan-extension-281.unit.php` | done: `a_new_due_date`, `a_returned_loan_keeps_its_dates`, `moving_the_date_keeps_the_notes` |
| `loan-notification-availability.unit.php` | done: `copies_out_and_copies_here`, `a_day_is_written_one_way` |
| `loan-overlap.spec.js` | done: `copies_out_and_copies_here` |
| `loan-picker-locale-de-281.spec.js` | done: e2e `dates and page language follow the interface`, `a late loan with a new date…` (native date field) |
| `loan-reservation-complete.spec.js` | done: `copies_out_and_copies_here`; no reservations, no approval, no late mark on a returned loan |

### PARTIAL, second half

| file | where |
|---|---|
| `loan-reservation-real-world-25.unit.php` | done: R a_loan_past_its_date_keeps_its_copy_until_it_comes_back. Maintenance copy: not applicable, a copy has no state |
| `loan-reservation.spec.js` | done: E 14.2-14.5 |
| `loan-review-0764.spec.js` | done: R the_due_date_of_a_loan_changes_with_care; E the due date of a loan |
| `loan-review-0764.unit.php` | done: R a_loan_past_its_date_keeps_its_copy_until_it_comes_back. Maintenance copy and same physical copy: not applicable, copies are a count |
| `loan-state-model.spec.js` | done: R a_loan_past_its_date_keeps_its_copy_until_it_comes_back. Late flag on a closed loan: not applicable, the two dates say it |
| `loans-120-boundaries.spec.js` | done: R ninety_days_across_the_year (B03); E 14.2-14.5 (B01), the due date of a loan (B28). B12 B13 B14: not applicable, no inventory codes or copy states |
| `loans-120-lifecycle.spec.js` | done: R a_loan_past_its_date... (L03 L13 L14 L28), the_due_date_of_a_loan... (L21). L22 L23: not applicable, no lost or maintenance state |
| `migration-0.7.31-rating-cleanup.unit.php` | done: R stars_out_of_scale_become_none |
| `migration-0.7.31.unit.php` | done: R every_part_of_a_book_is_searched, entities_in_an_imported_title_are_read |
| `migration-0.7.36-rc.1.unit.php` | done: R a_cell_of_names_is_split_where_it_says, contributors_of_a_file, an_ampersand_written_as_entity_does_not_cut_a_name (was red, green since src changed). The separators in the original are ; and the vertical bar, not / as the matrix says |
| `migration-0.7.59-rc.1.unit.php` | not applicable: the "complete" flag of a series is dropped (reading rule 3) |
| `migration-0.7.71-rc.1.unit.php` | done: R books_stand_by_the_surname_of_the_author, the_first_credited_author_decides_the_order, a_co_author_comes_before_a_translator |
| `migration-0.9.7-beta.3.unit.php` | not applicable: a book has one genre, there is no separate sub-genre column |
| `mobile-admin-books-layout.spec.js` | done: E a narrow window, 18.2 a book without a cover. Row of chips with a remove cross in light and dark: not ported, the form has rows with a button and colours were not measured |
| `mobile-api-copies-series.spec.js` | done: R series_and_numbers, merging_people_and_publishers, a_genre_answers_for_its_branch_and_goes_only_when_empty; merge on rename covered by library.rs publishers_and_series. Copies with code and state, series tree: not applicable |
| `mobile-api-imports.spec.js` | done: R a_wrong_row_says_its_line, covers_from_the_web (no ISBN); E a wrong row is told by its line; LibraryThing covered by transfer.rs librarything_as_it_comes. Import history and cancel of a running import: not applicable, one import is one operation |
| `mobile-api-staff-book-filters.unit.php` | done: R filters_combine |
| `mobile-api-staff.spec.js` | done: R what_is_sent_changes_and_the_rest_stays, a_loan_field_that_is_not_sent_stays, two_authors_do_not_take_the_same_name, covers_from_the_web; delete while lent covered by library.rs lending. Copy codes: not applicable |
| `mobile-api-staff.unit.php` | done: R what_is_sent_changes_and_the_rest_stays, a_title_is_not_endless, a_book_is_owned_under_any_form_of_its_isbn, covers_from_the_web (javascript: address), a_copy_that_is_not_one_changes_nothing (traversal). Copies at most 100: mobile API only, not applicable |
| `mobile-api.spec.js` | done: R filters_combine (a second delete is accepted by choice, not refused), every_part_of_a_book_is_searched; filters covered by library.rs lists_are_paged_sorted_and_filtered; wishes by library.rs wishes_are_not_part_of_the_collection |
| `mobile-collections.integration.php` | done: R books_stand_by_the_surname_of_the_author, a_translator_is_not_the_author |
| `multilang-install-i18n.spec.js` | done: R a_new_library_has_genres_in_its_language; E 21.1-21.4 five languages, none mixed |
| `multiple-copy-loans-238.spec.js` | done: E 14.2-14.5 (both copies to one person) |
| `multiple-copy-loans-238.unit.php` | done: R a_loan_past_its_date...; replayed submit with one copy is the refused third loan. Same physical copy: not applicable |
| `multisource-scraping.spec.js` | done: R looked_up_saved_and_not_twice; E what the catalogues say, a record has the words of a record; order of the sources covered by lookup.rs real_answers |
| `nikola-loan-workflow.spec.js` | done: E 14.2-14.5 (subtitle in the suggestions). Inventory code: not applicable |
| `openurl-isbn-forms.unit.php` | done: R a_book_is_owned_under_any_form_of_its_isbn. "Exact column wins with two records": not ported, two books with the same code are refused |
| `overdue-copy-invariant-366.unit.php` | done: R a_loan_past_its_date_keeps_its_copy_until_it_comes_back |
| `overdue-copy-read-models-366.unit.php` | done: R a_loan_past_its_date_keeps_its_copy_until_it_comes_back |
| `persistent-seed-crud.spec.js` | done: R series_and_numbers. Hierarchy, types, secondary membership: not applicable (rule 3) |
| `plugin-audit-hardening-regressions.unit.php` | done: R answers_of_strangers_are_read_with_care; Dewey names covered by library.rs dewey. Author photo: not applicable. The abort during a real transfer in scrape::Web is not exercised, it needs a network |
| `plugin-settings-save-failure-reported.unit.php` | done: R settings_are_never_half_saved |
| `pr100-media-types.spec.js` | done: R a_record_is_not_a_book, the_export_holds_the_books_chosen; E a record has the words of a record |
| `pr100-review-fixes.spec.js` | done: R a_record_is_not_a_book, the_export_holds_the_books_chosen; E a record has the words of a record. Catalogue number only in the notes: not applicable, it has a field |
| `pr132-fix-regressions.spec.js` | done: R series_and_numbers; E 19.2 hostile names |
| `pr166-167-coverage.spec.js` | done: R covers_from_the_web, a_copy_that_is_not_one_changes_nothing; E a double Enter, an empty code (was red, green since src changed), the dialog that replaces the library rests on Cancel; round trip covered by transfer.rs backup_and_restore. Two restores at once: not ported, no way to make it repeatable from outside |
| `pr323-behavioral-contracts.unit.php` | done: R descriptions_become_plain, a_title_is_listed_once |
| `quick-search-order-463.unit.php` | done: R numbers_in_titles_stand_in_their_order, danish_letters_stand_after_z_in_danish. Exact title first and shared limit: not applicable (rule 5) |
| `reicat-sbn.spec.js` | done: E what the catalogues say fills the form |
| `resource-sync-canonical-loc.unit.php` | done: R the_first_credited_author_decides_the_order. NULL order and ties: not applicable, the order is always written |
| `review-0.9.7-beta4-imports.unit.php` | done: R a_number_in_a_file_never_decides_alone, the_same_title_by_somebody_else_is_another_book, a_corrected_title_comes_back_on_its_book, another_isbn_is_another_edition, covers_from_the_web |
| `scrape-edition-editor-alignment.unit.php` | done: R sbn_and_open_library_name_the_roles, a_service_of_ones_own_in_two_languages, unimarc_codes; beyond KEEP, the MARC part: marc_records_name_the_roles, a_composer_is_an_author, an_unknown_place_leaves_the_other_field |
| `security-audit-librarything-staging.unit.php` | not applicable: there is no staged file, the bytes are sent again with the confirmation; TSV accepted: covered by transfer.rs librarything_as_it_comes |
| `security-audit-proxy-image.unit.php` | done: R covers_from_the_web (over 10 MB, by its real size), answers_of_strangers_are_read_with_care. Announced size, pinning and redirects of scrape::Web: not ported, they need a network |
| `security-audit-swal-title-escaping.unit.php` | done: E 19.2 hostile names |
| `security-hardening-files-updater.unit.php` | done: R formulas_go_out_as_text_and_come_back, a_copy_that_is_not_one_changes_nothing |
| `security-hardening-network.unit.php` | done: R answers_of_strangers_are_read_with_care. Trailing-dot host alias: not applicable, no curl RESOLVE list |
| `security-hardening-plugins.unit.php` | done: R percent_and_underscore_are_letters, a_copy_that_is_not_one_changes_nothing. Shared cover file: not applicable, each book has its own |
| `security-hardening.spec.js` | done: E many books, a genre without a name, 19.2 hostile names, 2.3 |
| `seo-audit.unit.php` | done: R languages_by_any_name, two_languages_joined_by_and. ISO codes, unknown gives none: not applicable, the desktop keeps names and unknown text |
| `settings-themes-hardening.unit.php` | done: R settings_are_never_half_saved. Palette: not applicable, no accent colour |
| `smoke-install.spec.js` | done: E 3.1-3.5 6.1-6.4, a genre without a name |
| `stack-090-review-fixes.spec.js` | done: R each_word_keeps_its_own_rule |
| `swal-books.spec.js` | done: E the form: no title, many books, 9.1 9.2, 18.2, 19.4, an empty code; malformed ISBN and leaving covered by books.spec.js. Volumes, copy state, "add copies" on a duplicate: not applicable |
| `swal-settings-admin-tools.spec.js` | done: E 13.1-13.5 (deleting a shelf), 11.1. List of backups: not applicable, a backup is a file the person keeps |
| `sweetalert2-comprehensive.spec.js` | done: E nothing in the archive goes without a yes, 13.1-13.5 |
| `sweetalert2-popups.spec.js` | done: E 19.4, many books, nothing in the archive (each fails on a native dialog) |
| `tinymce-url-prefix-299.spec.js` | done: E an address in a description stays as it was written |
| `toggles-all.spec.js` | not applicable: there is no bulk-enrich switch, completing is a button |
| `uppy-image-preview.spec.js` | done: E uppy-image-preview. Author photo: not applicable |
| `user-import.spec.js` | done: R files_of_old_spreadsheets |
| `uwe-412-followup.spec.js` | done: E 18.1 24.3... |
| `z39-reicat-book-identifiers.unit.php` | not applicable: no BID, polo or level fields; partial save covered by R what_is_sent_changes_and_the_rest_stays |

### `full-test.spec.js`, by number

| test | where |
|---|---|
| `number` | outcome |
| `2.2` | done: E 2.2 |
| `2.3` | done: E 2.3 |
| `3.1` | done: E 3.1-3.5 6.1-6.4 |
| `3.2` | done: E 3.1-3.5 6.1-6.4 |
| `3.4` | done: E 3.1-3.5 6.1-6.4 |
| `3.5` | done: E 3.1-3.5 6.1-6.4 |
| `3.3` | done: E 3.1-3.5 6.1-6.4. Three dependent selects: not applicable, one list of whole branches |
| `4.1` | done: R looked_up_saved_and_not_twice; by click covered by books.spec.js "by ISBN" |
| `4.2` | done: R looked_up_saved_and_not_twice; E what the catalogues say fills the form |
| `4.3` | done: R looked_up_saved_and_not_twice; E the form: no title, a code already there |
| `5.3` | done: R looked_up_saved_and_not_twice |
| `5.4` | done: R looked_up_saved_and_not_twice |
| `6.1` | done: E 3.1-3.5 6.1-6.4. Late answer of a cascade: not applicable |
| `6.2` | done: E 3.1-3.5 6.1-6.4. Late answer of a cascade: not applicable |
| `6.3` | done: E 3.1-3.5 6.1-6.4. Late answer of a cascade: not applicable |
| `6.4` | done: E 3.1-3.5 6.1-6.4. Late answer of a cascade: not applicable |
| `7.1` | done: E 7.1-7.6 |
| `7.2` | done: E 7.1-7.6 |
| `7.3` | done: E 7.1-7.6 |
| `7.5` | done: E 7.1-7.6 |
| `7.6` | done: E 7.1-7.6 |
| `7.4` | done: R merging_people_and_publishers; E 7.1-7.6 |
| `8.1` | done: E 8.1-8.4 |
| `8.2` | done: E 8.1-8.4 |
| `8.4` | done: E 8.1-8.4 |
| `8.3` | done: R merging_people_and_publishers; E 8.1-8.4 |
| `9.1` | done: E 9.1 9.2 |
| `9.2` | done: E 9.1 9.2 (count of the result); the covers themselves in R covers_from_the_web, the recorded answers hold no picture |
| `10.1` | done: E 10.1-10.3 |
| `10.2` | done: E 10.1-10.3 |
| `10.3` | done: E 10.1-10.3 |
| `10.4` | done: R the_export_holds_the_books_chosen |
| `11.1 (partial)` | done: E 11.1. Accent colour: not applicable |
| `13.1` | done: R shelves_take_words; E 13.1-13.5 |
| `13.2` | done: R shelves_take_words; E 13.1-13.5 |
| `13.3` | done: E 13.1-13.5 |
| `13.4` | done: E 13.1-13.5 |
| `13.5` | done: E 13.1-13.5 |
| `14.2 (partial)` | done: E 14.2-14.5 |
| `14.3 (partial)` | done: E 14.2-14.5 |
| `14.4` | done: E 14.2-14.5 |
| `14.5` | done: R a_loan_past_its_date...; E 14.2-14.5 |
| `16.2 (partial)` | done: R a_loan_past_its_date_keeps_its_copy_until_it_comes_back |
| `17.1` | covered already by books.spec.js "search: title, author, keyword, phrase, filter" |
| `17.2` | done: E 7.1-7.6; covered also by the same case of books.spec.js |
| `17.3` | done: E 3.1-3.5 6.1-6.4 (last lines) |
| `17.4` | done: E 17.4 18.14; R a_genre_answers_for_its_branch... |
| `18.1` | done: E 18.1 24.3... |
| `18.2` | done: E 18.2 |
| `18.4` | done: E 18.4 |
| `18.5` | done: E 18.5 the question mark, 18.5 the keys that are there |
| `18.6` | done: E 18.6; the id column is empty by design, so the titles are compared |
| `18.7` | done: R a_genre_answers_for_its_branch_and_goes_only_when_empty |
| `18.9 (partial)` | done: E 18.1 24.3... (free text, not a list of six) |
| `18.10` | done: R a_book_has_at_least_one_page_or_none_said |
| `18.11` | done: R descriptions_become_plain |
| `18.12` | done: R books_stand_by_the_surname_of_the_author |
| `18.13` | done: E 3.1-3.5 6.1-6.4 (chip) |
| `18.14 (partial)` | done: E 17.4 18.14 |
| `18.16` | done: R a_genre_answers_for_its_branch_and_goes_only_when_empty |
| `18.17` | done: R empty_is_not_a_value |
| `18.19` | done: R empty_is_not_a_value |
| `18.18` | done: R shelves_take_words |
| `19.2` | done: E 19.2 |
| `19.4` | done: E 19.4; codes freed: covered by library.rs deleted_books_go_to_the_trash_and_free_their_code |
| `21.1 (partial)` | done: E 21.1-21.4. The LibraryThing heading and "Comme Neuf": not applicable, the condition is free text |
| `21.2` | done: E 21.1-21.4. The LibraryThing heading and "Comme Neuf": not applicable, the condition is free text |
| `21.3 (partial)` | done: E 21.1-21.4. The LibraryThing heading and "Comme Neuf": not applicable, the condition is free text |
| `21.4 (partial)` | done: E 21.1-21.4. The LibraryThing heading and "Comme Neuf": not applicable, the condition is free text |
| `23.1` | done: E 23.1-23.8 |
| `23.3` | done: E 23.1-23.8 |
| `23.4` | done: E 23.1-23.8 |
| `23.5` | done: E 23.1-23.8 |
| `23.6` | done: E 23.1-23.8 |
| `23.7` | done: E 23.1-23.8 |
| `23.2` | done: R several_authors_and_publishers |
| `23.8` | done: R several_authors_and_publishers; E 23.1-23.8 (the publisher opens the list filtered by it) |
| `23.9` | done: R several_authors_and_publishers; E 23.1-23.8 (the publisher opens the list filtered by it) |
| `23.10 (partial)` | covered already by the page of e2e/lib.js, which fails on console and page errors |
| `24.1 (partial)` | done: R empty_is_not_a_value |
| `24.3` | done: E 18.1 24.3... |
| `24.6` | done: E 18.1 24.3... |
| `24.7` | done: E 18.1 24.3... |
| `24.8` | done: E 18.1 24.3... |
| `24.9` | done: E 18.1 24.3... |
| `24.4` | done: E 24.4 the place takes 255 letters |
| `24.5` | done: R empty_is_not_a_value |
| `24.26` | done: E 24.26 (the note is left as typed), what the catalogues say fills the form. Import into a half-filled form: not applicable, the lookup comes before the form |

## PORT (75 files)

| file | target | area | test cases to carry over |
|---|---|---|---|
| `api-book-scraper-identifiers.unit.php` | rust | scraping | Custom API mapping: ISBN-10/13 input (hyphens too) yields coherent isbn10+isbn13+13-digit EAN; 979 has no ISBN-10; UPC/EAN barcode stays EAN only; bad checksum or prefixed text fabricates nothing; provider ids win, blank/malformed ones fall back; typed input strips ISBN label, dots, Unicode dashes/spaces; stored values stay strict |
| `api-book-scraper-settings.unit.php` | rust | scraping | Custom API scraper settings: a legacy HTTP endpoint can still be disabled unchanged; enabling with HTTP, changing to another HTTP URL or an invalid URL is rejected; replacing it with HTTPS while disabled is persisted |
| `book-create-edit-351.spec.js` | e2e | books | Create a book with minimal fields; the edit form reloads its values; availability is read-only (derived from copies); editing the subtitle persists; saving does not alter derived stato |
| `book-field-types.unit.php` | rust | books | tipo_acquisizione is free text, trimmed, cut to 50 chars, empty/missing/invalid gives "acquisto"; status label is case-insensitive, trimmed, underscore-free, empty stays empty, unknown humanized; create/update ignore submitted stato, copie_totali and copie_disponibili while other fields persist |
| `book-fields-form.spec.js` | e2e | books | Free-text tipo_acquisizione round-trips through the form; a submitted wrong stato does not overwrite the derived one; non_disponibile badge is localized with its own colour; copies are managed from the book page on edit; create makes exactly 0 or 3 copies |
| `book-form-regression-guards.spec.js` | e2e | books | Picking an existing publisher saves the link to the right id; rich-text description typed in the editor is saved on submit; choosing a root genre repopulates the genre dropdown |
| `book-repository-delete-archived.unit.php` | rust | books | Deleting an already soft-deleted book succeeds as a no-op: deleted_at does not move and the row is not rewritten; deleting a live book sets deleted_at and clears collocazione |
| `bookdescription-render-313.unit.php` | rust | text-sanitize | Description rendering: CRLF plain text gives exactly one br per newline; HTML with attributes on block tags gets no injected br; text containing any block tag is treated as HTML; the book detail uses this renderer |
| `bookrepository-scraped-precedence.spec.js` | rust | scraping | Manual translator/illustrator win over scraped values; scraped value used only when the manual field is absent, empty or null; a literal "0" counts as present; explicitly selected contributor ids also suppress the scraped fallback |
| `bulk-field-edit-380.unit.php` | rust | books | Bulk edit: add keeps existing contributors, replace replaces; one new author per batch, rerun changes nothing; semicolon lists; cached contributor columns and search index refreshed; import ownership released; add publisher keeps primary; genre add fills only empty; unknown genre refused; deleted book counted missing; rollback with caller. Skip activity log |
| `catalog-borrowed-count-empty-copies.spec.js` | rust+e2e | lending | Availability filter counts: a book with no copies is neither available nor lent; adding 1 available, 1 lent and 2 no-copy books raises Lent by 1, Available by 1 and All by 4 |
| `collane-management.spec.js` | e2e | series | Series list page loads; create a series; save its description and see it on the detail page after reload; bulk-assign a series to selected books; deleting a series clears it from all its books and removes the series row |
| `contributor-autocomplete-config.unit.php` | e2e | contributors | Author/contributor/publisher pickers show fresh server matches for short or partial queries on the same keystroke (no client re-filter hiding them); new results replace old options and keep the typed text; no-result answer clears stale options; Enter in the author picker works without JS error |
| `contributor-roles-237.unit.php` | rust | contributors | Display 'Pen Name (Real Name)', blank pseudonym falls back; canonical lookup ignores pseudonym, picker/search find it; splitNames keeps 'Levi, Primo', splits on ';'; invalid/zero contributor id rolls back create/update; co-author role kept on resubmit; removal clears link and cache; reimport replaces only own stale links, manual ones stay. Drop SEO and life-date privacy checks |
| `contributor-roundtrip-roles.unit.php` | rust | csv-import | CSV headers autori/co_autori/colorista map to distinct roles; present role columns authoritative, absent ones do not clear roles; example CSV rows match the 26-column header; LibraryThing export writes primary, secondary authors and aligned roles in both modes; import decodes co-author/translator/illustrator/editor/colorist, unqualified secondary = principal |
| `csv-scraping-family-gate-380.unit.php` | rust | csv-import | On an existing book, empty CSV cell + unchecked field family: description, year, keywords, authors, publisher survive scraping; checked family + empty cell: scraping fills it and descrizione_plain follows; other unchecked families still resist; newly created books ignore the selection and are fully enriched |
| `data-integrity-audit.spec.js` | rust+e2e | csv-export | Edit keeps out-of-circulation copies; create computes availability; badge; export has illustratore/curatore/dewey, co-publishers, canonical collocazione; roundtrip keeps roles, creates genre, copies >100, strips formula apostrophe, first non-empty duplicate header wins, empty author keeps authors, plain text keeps HTML; genre merge keeps shelves; distinct author count; same-name publishers filter as one |
| `dewey-cascade-404.spec.js` | e2e | dewey | Opening the edit form of a book whose Dewey code (305.42097) is deeper than the bundled catalogue: children lookup returns an empty list, not an error; the cascade stops there with no console errors; the cascade does run |
| `dewey-validator.unit.php` | rust | dewey | Valid up to 12 decimals (823.91409, 973.0496073, 616.8588200); level from notation (800=1, 810=2, 813=3, +1 per decimal); reject 82, '823.', 823.a1, 1234, 13 decimals, empty, 8a3, leading space; parent of 823.9 is 823; bundled it/en Dewey JSON passes format/level/hierarchy. Drop editor deletability and tree-edit errors |
| `exact-quoted-search-501.unit.php` | rust | exact-search | Tokenizer: plain=tolerant, quoted=exact, unclosed/typographic quotes, inch mark (5") literal, lone quote = no term; haffner finds Häffner, "haffner" does not, case ignored; phrase order; terms ANDed; pseudonym searched; % literal. AuthorNormalizer.normalizeStored: strips whole-name quotes, un-inverts names, splits lists, dedups, decodes entities. Drop: MySQL SQL-shape and pre-migration checks |
| `exact-search-core-501.unit.php` | rust | exact-search | Tokenizer and parseFilter (all quote styles incl. guillemets, stray quote, partly quoted value); quoted inverted author name normalised; LIKE escaping of %, _ and backslash; accents distinct and case ignored in quotes; quoted groups match in any order; term cap on huge input; equals/in conditions; exact spelling ranked first; garbled UTF-8 matches nothing; budget counts a phrase as one term |
| `fixtures/test_import_languages.csv` | rust | csv-import | Semicolon CSV import input: multilingual titles and accents, language names in the native language (Italiano, English, Deutsch, Français), ISBN-10/13/EAN, copies, series, keywords, Dewey |
| `fixtures/test_import_languages.tsv` | rust | librarything | LibraryThing TSV import input: inverted author names, bracketed ISBN list, English language names, tags, Dewey, price, copies, rating |
| `flows-d3-author-publisher-merge-delete.unit.php` | rust | authors | Author/publisher merge with missing primary fails and keeps all links; needs 2 distinct positive ids; invalid primary_id refused before writes, absent = automatic; missing duplicate tolerated; books and co-publisher links re-pointed; bulk delete refuses authors of live books, all-or-nothing; author photo file removed only when unused, inherited on merge |
| `flows-d3-bulk-enrichment-fairness.unit.php` | rust | scraping | Bulk enrich walks pending books with a persisted wrapping cursor (unknown books do not starve others, no repeats in a batch); stores downloaded cover path, never remote URL; failed cover still saves other fields; existing cover kept; 'Levi, Primo' matches 'Primo Levi'; failed save removes cover file; authors-only enrichment saved. Session-lock checks incidental |
| `flows-d3-cover-download-size-cap.unit.php` | rust | covers | Cover download capped at 5 MB while streaming: oversize body refused with and without Content-Length and transfer aborted early; body within limit returned whole; too-large error names the 5 MB limit and differs from the generic network failure (use local HTTP stub) |
| `flows-d3-publisher-form-fields.unit.php` | rust+e2e | publishers | All nine publisher fields stored on create and update and kept on later saves; invalid publisher/contact email refused with nothing written; over-long value refused, not truncated; duplicate tax code gives an error, no second row; form shows the error and keeps typed values |
| `genre-bugs.spec.js` | e2e | genres | Genre detail: edit opens inline form with current name, cancel hides it; rename persists; group offers cascade delete, leaf plain delete; book edit pre-populates the genre cascade, dropdowns load with no genre; book list filter by root and child genre; subgenre autocomplete; list, children and partial-name search return expected shape. Drop: unauthenticated POST 401 |
| `genre-cascade-delete.unit.php` | rust | genres | Plain delete refuses a genre with children or one defining physical positions, leaving book shelving intact; cascade delete removes the whole deep subtree, nulls book genre/subgenre and shelf genre, removes subtree positions and unshelves affected books; delete joins a caller transaction and rolls back with it |
| `genre-merge-rearrange.spec.js` | rust+e2e | genres | Move child genre from ParentA to ParentB via edit form (parent select preselects current parent); merge source into target asks confirmation, lands on target with success message, source gone; merge dropdown grouped by parent |
| `html-sanitizer.unit.php` | rust | text-sanitize | 15 cases: null/empty to ''; plain text, p/strong/em, lists, tables kept; script (with content), style, iframe/object/embed, form/input, on* handlers, style attr removed; javascript: blocked; https link gets rel noopener; mailto, relative, #anchor and data:image/https img kept; nested <scr<script>ipt> bypass neutralised |
| `import-csv-e2e.spec.js` | rust+e2e | csv-import | 20-row CSV imports with 0 errors; update-field checkboxes: unchecked families (authors, genre, year...) preserved on ISBN re-import and create no orphan entities, checked ones overwrite; blank title allowed if Titolo unchecked; selected empty series clears collana, numero_serie and memberships; CSV and TSV overwrite every family without duplicating authors |
| `import-librarything-e2e.spec.js` | rust+e2e | librarything | Real 54-column LibraryThing TSV export (20 books) imports through the UI to completion with zero row errors |
| `import-upc-348.spec.js` | rust+e2e | csv-import | 12-digit UPC-A in EAN column of a CSV and of a tab-delimited TSV is stored as 13-digit GTIN with leading zero; delimiter auto-detected |
| `import-upc-normalization-348.unit.php` | rust | isbn | normalizeEan: valid UPC-A 036000291452 becomes 0036000291452; spaces/dashes stripped; bad check digit rejected; valid EAN-13 unchanged; 11/14 digits, empty, non-numeric, letters around code and leading TAB rejected |
| `issue-153-scaffale-multichar.spec.js` | rust+e2e | shelves | Bookcase codes may have several characters; two codes sharing the first letter (L1 and L2) can both be created |
| `issue-163-author-photo.spec.js` | rust+e2e | authors | Author photo: upload validated by real bytes and re-encoded; replacing deletes old file only after save; non-image named .png rejected leaving photo unchanged and no orphan; external https URL downloaded to a local file; remove clears value and file; updating a non-existent author returns not-found |
| `issue-164-scan-enter.spec.js` | e2e | isbn | Enter in the ISBN import field with a code starts the lookup and does not submit the book form; Enter on empty field shows ISBN-missing warning and does not submit |
| `issue-165-cover-replace.spec.js` | rust+e2e | covers | Edit book: new cover replaces existing in one step; saving without touching cover preserves it; remove clears it; remove wins over stale scraped cover URL; choosing a new cover after remove keeps the new one; replaced local file is deleted (no orphan) |
| `issue-173-cover-save.spec.js` | rust+e2e | covers | External cover URL with redirect (OpenLibrary to archive.org) saved as local file and displayed; SSRF guard refuses internal/reserved IP targets both in direct cover download and on book save, writing no file. Use a mock redirecting host |
| `issue-179-series-autocomplete.spec.js` | e2e | series | Universe, group, cycle and series fields suggest existing values and store the picked one; a brand-new name can be created; Enter commits the typed text even when a different suggestion is highlighted |
| `issue-380-bulk-edit.spec.js` | rust+e2e | books | Select all in list, bulk edit: add illustrator to all books creates one author entity; add keeps existing authors, replace (after confirmation) substitutes them; search_index updated, old author gone; publisher applied to all as primary; unknown genre refused with nothing written; bulk export/series/covers/delete actions present |
| `issue-501-quoted-new-author.spec.js` | rust+e2e | authors | Saving a book with new author Häffner when only Haffner exists links to Haffner (accent-tolerant dedup); typed in quotes creates a separate author stored without quotes; once both exist, unquoted Häffner links to Häffner |
| `issue-74-author-autocomplete.spec.js` | e2e | authors | Author field: typing a new name and pressing Enter creates the typed author even when a non-matching suggestion is highlighted; typing an existing name and Enter selects the existing author |
| `issue-74-author-selection.spec.js` | e2e | authors | Clicking an existing author suggestion then saving links that author; selecting two existing authors links both with no duplicate authors |
| `issue-83-90-csv-genre.spec.js` | rust+e2e | csv-export | CSV export (?ids) has no CR characters, same semicolon-delimited field count in every record, fields with newlines quoted; book detail shows genre hierarchy as separate links with arrow separators filtering the list; genre filter badge shows name not #ID |
| `librarything-search-index-conflicts.unit.php` | rust | librarything | LibraryThing upsert of an explicit target whose ISBN-13 belongs to another book: action is updated, conflicting book has ISBN-13 cleared and its search_index rebuilt without it, target receives the ISBN-13 |
| `mobile-language-filter-282.unit.php` | rust | languages | Language list collapses case/space variants into one value with the right active-book count; blank, null and soft-deleted books excluded; language filter tolerant of case and surrounding spaces; language combined with genre, author, publisher; author_asc/author_desc sort by surname with authorless books always last. Skip ETag/304 checks |
| `mobile-search-relevance.unit.php` | rust | search | Relevance order title > author > subtitle > publisher > keywords > description; author and publisher folded into search_index; pages without duplicates; many "*" tokens do not break the query; pure "**" query browses all; terms beyond 24 words still weighted; ISBN/EAN match ranks above description-only match; publisher filter by id or name includes secondary publishers; page size clamped |
| `multi-publisher.spec.js` | rust+e2e | publishers | Create book with two or three new publishers, all persisted; primary publisher is the first selected; existing publisher linked by id without duplicate row; same publisher typed twice gives one link; edit adds or removes a publisher; edit form preloads publisher chips; detail view lists all publishers (skip public page case 10) |
| `plugin-goodreads-cover.unit.php` | rust | covers | og:image parsed from Goodreads HTML: gr-assets.com and media-amazon.com accepted, reversed attribute order, single quotes, entities decoded; untrusted and look-alike hosts, http, ftp, malformed URL, missing tag, empty HTML give none; non-numeric, short, empty or over-long ISBN gives none without a request |
| `richtext-nl2br-313.unit.php` | rust | text-sanitize | Description rendering: HTML paragraphs keep no injected <br>; all paragraphs preserved; plain text newlines become <br>; <br>-only and other block HTML treated as HTML; script tags stripped in both HTML and plain paths; null/empty gives empty string; Cyrillic paragraphs render clean |
| `scrape-e2e-stub.unit.php` | rust | scraping | Deterministic offline lookup stub for E2E: off by default, enabled by env var; known ISBNs 9780140328721 and 9788804671664 return stable title, media type, source and cover; unknown identifiers fall through to real providers (disc barcode fixtures optional) |
| `scraping-form-25.spec.js` | e2e | scraping | Empty title shows validation; title-only save; title+ISBN+price round-trip; UTF-8 title; new author token saved; ISBN lookup fills form, ISBN-10 to 13, hyphens accepted, invalid ISBN leaves form usable; source chip and alternatives panel; edited title beats scraped; note kept; edit prefilled, update makes no duplicate; saved book searchable, detail opens. Skip auth and the premium scraper cases |
| `scraping-service-pipeline.unit.php` | rust | scraping | ISBN-10 input yields both ISBNs, sources get one canonical id; wrong checksum/invalid input rejected before any provider call; transient miss or exception retried; built-in fallback; missing cover filled, partial cover from earlier attempt kept; contributors normalised; bare EAN or catalogue code never becomes an ISBN; full miss returns empty. Hooks/session cases drop |
| `search-index-builder.unit.php` | rust | search | 'The Hobbit' and 'for Crows' match despite stopwords; 'C++ Primer' and 'C++' match literal punctuation without degrading to C*; 'Q&A handbook' and 'Q&A' match; 'nome della rosa' matches; a lone stopword such as 'the' still searches. MySQL MATCH/LIKE SQL shape becomes FTS5 behaviour |
| `search-relevance-weighting.unit.php` | rust | search | Ranking order: ISBN/EAN > title > author > subtitle > publisher > keywords > description only; trailing '*' query keeps the ranking; query words capped; wildcard-only tokens ignored and yield no invalid query; HTML-entity title (Q&amp;A) keeps title weight; quick search returns weighted results within its row limit |
| `security-audit-search-term-cap.unit.php` | rust | search | 4000 repeated tokens collapse to one term; many distinct short tokens or words stay within the filter-term cap; repeated quoted phrases and case-only repeats de-duplicated; ranking words capped, caller can lower but not raise the cap; 'nome rosa xy' still uses all three words; query text cut to 200 characters |
| `security-audit-ssrf-hop-port.unit.php` | rust | covers | Cover fetch validates every redirect hop: redirect to a non-default port (8099) refused, direct :8443 refused before any connection, http to https chain works with both hops pinned to the validated IP, explicit :443 accepted, host resolving to 100.64.0.10 never contacted |
| `security-audit-ssrf-ip-ranges.unit.php` | rust | scraping | SSRF guard is_public_ip: rejects loopback, RFC1918, link-local, 100.64/10, 198.18/15, 192.0.0.0/24, multicast, fec0::/10, ULA, 6to4, NAT64 local-use, IPv4-mapped and NAT64-embedded private, garbage; accepts public v4/v6 and range edges (100.63.255.255, 100.128.0.1, 198.20.0.1); special literals never returned as pins |
| `seeds/books-general.csv` | rust | csv-import | Fixture: 15 general books in ';' CSV with short headers (titolo;autore;isbn13;anno_pubblicazione;lingua;editore;genere;descrizione;parole_chiave;pagine;collana;numero_serie), 'Surname, Name' authors, comma-separated keywords, series with numbers (LOTR, Foundation, Harry Potter) |
| `seeds/books-seed.sql` | rust | series | Fixture (rewrite for SQLite): authors, publishers, 18 Aldebaran volumes in 4 cycles, 15 classics in 3 series plus standalone; re-seeding is idempotent |
| `seeds/import-csv-20books.csv` | rust+e2e | csv-import | Fixture: 20 books, UTF-8 BOM, ';' delimiter, full Pinakes export header (id, isbn10/13, ean, titolo ... traduttore, illustratore, parole_chiave, classificazione_dewey), quoted keywords, prices, copie_totali 2 |
| `seeds/import-librarything-20books.tsv` | rust+e2e | librarything | Fixture: 20-row full LibraryThing TSV export (Primary/Secondary Author and Roles with '/' separators, Publication, Rating, Review, Private Comment, dates, Tags, ISBNs, Dewey, Copies, Source, From Where) |
| `seeds/librarything-aldebaran.tsv` | rust | librarything | Fixture: 18 Aldebaran volumes with Series column 'Universe - Cycle; number', half-star ratings (4.5), language codes such as fre; checks series name/number parsing |
| `series-collane-crud.spec.js` | rust+e2e | series | Create series/child cycle/spin-off with group; ordine_ciclo rejects negatives; save description/type/group; rename updates books; parent=self and loops refused; book in several series with own number; remove book; delete removes links and nulls children parent; deleted books not counted; emoji, quotes/wildcards, XSS in names; accent collation; numeric numbers first; rename onto existing merges; empty list |
| `series-cycles.spec.js` | e2e | series | Book form saves group and series; series detail shows group metadata; spin-off in same group; list aggregates by group and draws the universe tree (#428); detail links sibling spin-offs; cycle metadata saved; stable cycle ordering; book edit updates cycle; bulk assign to new series; edit volume number; remove book from series; delete series |
| `series-rename-same-row.unit.php` | rust | series | Case-only (Foo->foo) and accent-only rename keep the row id, memberships and libri.collana spelling; merging two names of the same row is a no-op returning 0; rename onto a different existing series merges, moves its books, removes the source |
| `settings-get-default-missing.unit.php` | rust | settings | Settings get: stored value returned; missing key returns the given default; missing key without default returns none; explicitly stored empty string stays empty and does not fall back to the default |
| `swal-authors.spec.js` | e2e | authors | Bulk delete with confirmation removes authors; merge with fewer than 2 selected warns; failed bulk export shows an error; single delete from list and from author page after confirmation; create and edit forms show validation errors |
| `swal-publishers.spec.js` | e2e | publishers | Create/edit with confirmation saved; missing name, invalid URL and invalid email refused; single, bulk and detail-page delete after confirmation; merge with fewer than 2 selected warns; merge load/HTTP/logic failures show an error; export failure shows an error |
| `swal-series-collane.spec.js` | e2e | series | On series detail: remove-book asks for confirmation then detaches the book; merge asks for confirmation then moves the remaining books to the target series |
| `theme-readable-accent.unit.php` | rust | settings | Theme colour: accent as text reaches contrast 4.5:1 on its soft tint and on white, keeps its hue, dark-enough colours unchanged; button surfaces, hover and on-dark accent reach AA with their text for every preset; mid tones lightened under dark text. Can live in JS if the palette is computed in the frontend |
| `upload-served-url.spec.js` | e2e | covers | Create a book with an uploaded cover file: the stored cover path resolves to a real image that the app actually displays (loads as image/*) |
| `z39-ssrf-protocols.unit.php` | rust | scraping | Outgoing HTTP client accepts only http/https on the first request and on every redirect: a redirect to file://, gopher:// or dict:// is refused |

## PARTIAL (138 files)

| file | target | area | what to keep / what to drop |
|---|---|---|---|
| `accessibility-cross-browser.spec.js` | e2e | ui | KEEP: dashboard, books list and settings pages have no serious/critical WCAG (axe) violations and no JS runtime errors. DROP: public home/catalogue/login pages, users page, login setup, three-engine matrix |
| `admin-features.spec.js` | e2e | books | KEEP: settings tab switching; book form loads with all fields; ISBN lookup fails gracefully; manual book creation, then book appears in list; series filter input, filtering and URL/state filter; author and publisher create/edit/delete. DROP: email/contacts/privacy/labels/custom JS/CMS tabs, homepage editor, registration, users, per-user locale, concurrent loan approval |
| `admin-list-pagination-544.spec.js` | e2e | ui | KEEP: books/authors/publishers lists have a pager above and below; page change from bottom pager scrolls list top into view, from top pager keeps scroll; page size 100; keyboard paging moves focus to top pager; failed or superseded page request does not cause or cancel a later scroll. DROP: users and loans lists |
| `advisory-lock-contract.unit.php` | rust | isbn | KEEP: duplicate identity of identifiers: same value in ISBN-13 or EAN field is the same key; ISBN-10 x/X check digit equivalent; partially overlapping identifier sets collide. DROP: MySQL GET_LOCK names per schema, acquire/release source checks, upgrade and plugin cleanup contracts |
| `atomic-book-create-356.spec.js` | rust+e2e | books | KEEP: creating a book with copie_totali 1/3/0 persists that count; a forced failure while saving authors/series leaves no orphan book; non-integer copies falls back to the default. DROP: per-copy rows and -C1/-C2 inventory codes |
| `atomic-book-create-356.unit.php` | rust | books | KEEP: book create is one transaction: failure in author/publisher/series linking rolls back the book row; 0 copies valid. DROP: copie rows, inventory codes, availability recalculation from copies |
| `attiva-context-translation.unit.php` | rust | i18n | KEEP: "Attiva" as a state translates to Active/Actif/Aktiv, separate from the contextual action key "Attiva lingua" (non-empty in every locale). DROP: API key, plugin, theme and user action keys; greps of PHP views |
| `auth-custom-css-and-contributor-help.unit.php` | rust | i18n | KEEP: role-specific contributor picker help texts (illustrator, translator, editor, colorist) exist and are non-empty in every locale. DROP: custom CSS sanitizing partial in auth views and layout |
| `author-merge-integrity-pr323.unit.php` | rust | authors | KEEP: merge accepts unordered/duplicate ids and keeps the chosen primary; duplicate author removed; book links repointed with colliding roles de-duplicated (principale, traduttore); search_index rebuilt with surviving name only; merging one author with itself rejected and changes nothing. DROP: SBN/VIAF authority alternates, archives links |
| `backup-partial-restore.unit.php` | rust | backup | KEEP: restoring a broken backup reports failure and must leave current data intact (never half-replaced), with a clear error; a valid backup restores all tables. DROP: MySQL DDL partial import, sticky maintenance flag, HTTP 503 checks |
| `backup-restore-origins.unit.php` | rust | backup | KEEP: restore aborts without touching data when the pre-restore safety backup fails, for both stored and user-chosen files; a failed backup deletion is reported and can be retried; successful deletion removes the file. DROP: legacy directory format, upload origin naming, full ZIP type |
| `backup-restore.spec.js` | e2e | backup | KEEP: create backup and save it as a valid file; restore brings back a deleted book (and its cover if covers are in the backup); a safety backup is made before restore; restoring from an externally saved file works; delete removes the backup. DROP: ZIP layout/.env exclusion, staff 403, login |
| `book-change-stamp.integration.php` | rust | books | KEEP: renaming an author, publisher, genre or subgenre bumps updated_at of its linked books only; unrelated and soft-deleted books untouched. DROP: public ICS self-heal, operator calendar links, sync feeds |
| `book-delete-live-queue.unit.php` | rust | books | KEEP: single and bulk delete share one blocking rule: a title with a copy out on loan is refused; bulk refusal names/lists blocking titles and archives nothing of the batch; returned loan does not block; already deleted ids affect 0; empty selection is an error. DROP: reservation queue, pending requests, activity events |
| `book-field-types-static.spec.js` | rust | books | KEEP: availability is derived on create and never written on update or taken from the form; recalculation is transactional; book status labels localized without underscores, including non_disponibile, in list, book, author and publisher pages. DROP: MySQL schema/migration greps, returned-loan notifications, repair-return texts, suite count check |
| `book-form-comprehensive.spec.js` | e2e | books | KEEP: form loads, title required; invalid ISSN refused; year range; author and publisher multi-select; genre cascade; description editor; cover alt text escaped; ISBN lookup input and button; cover removal toggle; minimal submit saves; edit preloads values; JS i18n positional placeholders. DROP: CSRF input, TinyMCE model option |
| `bookclub-isbn-equivalence.unit.php` | rust | isbn | KEEP: ISBN equivalence table: 0306406152 (with hyphens/spaces too) gives 9780306406157 and back; 080442957x gives 9780804429573/080442957X; 979 has no ISBN-10; bad checksum, non-book EAN, labelled or prefixed text, empty and null give no keys. DROP: book-club repository wrapper |
| `bookclub-publisher-dedup.unit.php` | rust | publishers | KEEP: find-or-create publisher: first call creates, same name returns same id with no duplicate row, a different name creates a new row, pre-existing duplicates resolve to the lowest id. DROP: MySQL advisory lock and two-connection overlap, book-club repository |
| `bookclub-uq-bcbooks-and-isbn-checksum.unit.php` | rust | isbn | KEEP: checksum, not only length, decides ISBN validity: 1111111111111 and 1234567890 rejected, 12-digit near miss and empty give no keys, valid ISBN-10/13 supply both equivalent keys. DROP: bookclub_books unique index self-heal |
| `books-list-wanted-columns-558.spec.js` | e2e | ui | KEEP: Columns menu hides/shows columns (series, genre, year, cover), choice survives reload and can be reset; Copies column shows available / total and sorts; Series column shows name+number, '-' if none; status filter finds unavailable books; wanted badge and wanted/held filter if wishlist titles share the list. DROP: reserved status, phone layout |
| `books-list-wanted-columns-558.unit.php` | rust | search | KEEP: list sort by column name (default title; unknown column = title, bad direction = ASC, no request text in SQL); position sorts shelf, level, place; series sort puts none last and 2 before 10; copies sort; rows carry copies/series decoded; status filter unavailable; wanted/held filter via wishlist. DROP: DataTables positional fallback, reserved status, plugin column |
| `branch-fix-consistency.spec.js` | rust | librarything | KEEP: series rename merges into an existing target; LibraryThing import persists translator, series+number, descrizione_plain and ISSN 1234-567X, and soft-deleted rows are not updated; export/import round-trips translator and pairs secondary authors with roles; search matches descrizione_plain. DROP: public API/schema.org ISSN, login/profile/remember-me locale |
| `bulk-enrich.spec.js` | e2e | scraping | KEEP: stats exclude soft-deleted, no-ISBN and already complete books; auto toggle on/off persists; batch fills missing cover and description, never overwrites existing ones, handles ISBN not found, returns progress counts, preserves tipo_media/isbn13/ean; page shows stats, run button, toggle. DROP: admin authentication check |
| `catalog-articles-412.unit.php` | rust | search | KEEP (restated for books): pages have no duplicates or omissions; title/newest/oldest order, undated last, same year by title; missing author sorts last; literal % is not a wildcard; year filter; root genre finds deep descendants, genre cycle does not hang the filter. DROP: emeroteca articles, OpenURL |
| `catalog-articles-controller-412.unit.php` | rust | authors | KEEP: author page lists books they translated as well as wrote; by-id page shows only that homonym; soft-deleted books hidden; books ordered by descending year. DROP: emeroteca articles, mixed facets, plugin deactivation, article failure fallbacks, public name-based archives |
| `catalog-facets.spec.js` | e2e | search | KEEP: filters list with counts > 0; publisher and author filters narrow the list and add a removable chip; clear-all resets without reload; year bounds match real results; a newer search supersedes the older request; publishers searchable within the filter; genre drill-down through all levels and back. DROP: public API shape, suppress flags, scroll cue/fade, phone panel |
| `catalog-materialization-db.unit.php` | rust | authors | KEEP: author display is "Pseudonym (Real name)"; sort key is the pseudonym surname; editing the author refreshes linked books; removing the principal falls back to the first co-author; removing the last creator clears it. DROP: catalogue snapshot generations, TTL, rolling-upgrade readability |
| `catalog-reserved-category.spec.js` | e2e | lending | KEEP: Available and Lent counts each rise only for their own books; All counts every book including no-copy and non_disponibile; the lent filter shows only lent books and the available filter only available ones; "In prestito" and "Non disponibile" badges are distinct. DROP: reserved/prenotato category, count, filter and badge |
| `code-quality.spec.js` | rust | i18n | KEEP: de locale has the same key set as en (extend to all locales); every libri query excludes soft-deleted rows, restated as a repository behaviour test; DROP: migration naming/idempotence, plugin schema and plugin.json checks, PHP view escaping, Tailwind JIT, routes, README endpoints, autoloader |
| `contributor-plugin-compatibility-237.unit.php` | rust | contributors | KEEP: imported/scraped names resolve by canonical name only, never by pseudonym; UNIMARC relator codes translator 730, illustrator 440, colorist 410; principal creator ordered before co-authors; contributors never listed as primary author; DROP: plugin manifests, OpenURL/BIBFRAME/NCIP/OAI/Z39 server output, book club, mobile API |
| `core-entity-hooks-140.unit.php` | rust | publishers | KEEP: publisher merge returns the chosen primary, keeps it and deletes the duplicates; publisher delete succeeds; deleting an unused shelf level (mensola) removes it; DROP: plugin hooks/vetoes, throwing listeners, plugin audit events |
| `csv-formula-escape-roundtrip.unit.php` | rust | csv-export | KEEP: books CSV (;) and LibraryThing TSV export -> import is lossless for literal leading apostrophes, = + - @ TAB CR starters, quotes and commas; export prefixes only the six formula starters with an apostrophe; import of older files keeps ''text and 'text but decodes '=SUM(A1). DROP: patrons CSV importer |
| `danish-locale-279.unit.php` | rust | i18n | KEEP: da locale has exactly the same keys as the canonical it locale; placeholder tokens such as {{variabile}} and literal markup survive translation verbatim; DROP: installer cookie/privacy defaults, database seeds, localised routes, mail templates |
| `desiderata-csv-affirmative.unit.php` | rust | csv-import | KEEP: CSV headers matched with Unicode case folding: TÍTULO, AÑO, NUMÉRO DE SÉRIE, MOTS-CLÉS, SCHLAGWÖRTER, ÜBERSETZER, EDICIÓN map to their fields; unknown header kept verbatim; DROP: is_desiderata yes/no values and headers (patron acquisition requests; reuse only if wishlist gets a CSV column) |
| `discogs-advanced.spec.js` | rust+e2e | media-fields | KEEP: book list filters by tipo_media=disco and excludes books; CSV export has a tipo_media column with value disco; editing title of a disco record keeps tipo_media after save; DROP: Schema.org MusicAlbum JSON-LD, Discogs tracklist and music label rendering |
| `exact-search-backend-501.unit.php` | rust | exact-search | KEEP: tolerant vs quoted in every author, publisher and book list filter, filtered count = page; ISBN filter, % literal; author/publisher/genre/location pickers, lone quote = empty; mixed words+quotes in any order; series suggestions merge case variants, keep umlauts apart, sort Ä with A; Dewey picker "società" vs societa. DROP: user list/picker, mobile staff endpoints |
| `exact-search-dedup-501.unit.php` | rust | authors | KEEP: author/publisher find-or-create prefers exact accents, falls back to accent-tolerant when only Haffner exists; quoted name never merges and is stored unquoted; same in bulk enrichment, CSV and LibraryThing import, translator sync; no duplicate on reimport; CSV dedup by title + first author honours quotes; contributor cache canonical. DROP: book club, periodicals |
| `exact-search-fulltext-501.unit.php` | rust | exact-search | KEEP: quoted word start matches Häffner but not inside Schaffner; phrase order, last word may be partial; muller finds Müller, "muller" does not; quoted+tolerant ANDed; apostrophe and c++ literal in quotes; lone quote no condition; garbled query matches nothing; ranking favours exact spelling; term cap. DROP: MySQL EXPLAIN index check, pre-migration LIKE fallback |
| `extra-features.spec.js` | e2e | other | KEEP: wishlist toggle and wishlist page (no user); soft-delete a book sets deleted_at; changing copie_totali 1 to 3 persists; create bookcase/shelf position; statistics page loads; theme colour setting. DROP: public pages, events, contact form, profile, users, password reset, copy rows |
| `film-cataloguing-539.spec.js` | e2e | media-fields | KEEP: film card shown only for media type dvd; runtime, cast, subtitles, age rating, region saved (spaces collapsed) and shown on detail with Regista label; switching type keeps values, cleared field becomes NULL; runtime 65536 refused with message, stored value kept. DROP: public page/JSON-LD, RIS and citation dialog, public film shelves, UNIMARC download |
| `film-cataloguing-539.unit.php` | rust | media-fields | KEEP: DVD/Blu-ray/VHS/4K/movie aliases resolve to dvd; explicit tipo_media wins over format; film labels (Regista, Produzione, Trama), book/music labels unchanged; normalisation: integer runtime, invalid rejected, cast one per line, text capped at 50, blank clears, absent key untouched; cast split/dedup; "95 min" label. DROP: RIS, citation styles, MARC/UNIMARC export, missing-column fallback |
| `flows-d3-catalogue-queries.unit.php` | rust | shelves | KEEP: shelf suggestion by genre uses bookcase letter and works with no shelved book; shelf creation; single/bulk delete clears posizione_id; no cover/field writes on deleted books; publisher list includes authorless books once; opening unknown series does not create it, book-only series gets a row; merging sub-genre into parent clears sottogenere_id. DROP: public endpoints limit=-1, redirects |
| `flows-d3-import-rules-and-routes.unit.php` | rust+e2e | csv-import | KEEP: CSV import with scraping never replaces or downloads over an existing cover, fills missing cover on existing/new books; import error titles (O'Brien & Sons) shown escaped exactly once for CSV and LibraryThing; export with invalid delimiter falls back to ;, 'comma' and 'tab' accepted. DROP: cover proxy rate limit, staff/admin route permissions |
| `flows-d3-librarything-import-matching.unit.php` | rust | librarything | KEEP: match ISBN-13, ISBN-10, EAN, then Book Id only with same title; foreign Book Id never overwrites; row with another book's identifier refused, nothing cleared; export re-import updates without duplicates; other edition = new book; ISBN-10/13 and hyphenated EAN equivalence; refused row creates no publisher/author and counts none. DROP: staff 403 on install/uninstall |
| `flows-d4-cms-reviews-misc.unit.php` | rust | genres | KEEP: genre filter lists books filed through genere_id or sottogenere_id, each once, parent includes sub-genre books, sub-genre excludes parent-only books, soft-deleted excluded. DROP: CMS button URLs, cookie banner, patron reviews, llms.txt, events, shelf-search permissions, request-calendar dates |
| `fr-bnf-merge-consistency.spec.js` | rust | i18n | KEEP: every locale file is valid JSON; de and en have identical key sets; French LibraryThing/personal-field strings translated (review and rating, Come Nuovo = Comme Neuf). DROP: git whitespace, CI workflow text, PHP form source, archives plugin JSON, test-source and NCIP migration checks |
| `full-test.spec.js` | e2e | all | 171 tests: 77 PORT, 11 PARTIAL, 83 N/A. See the phase-by-phase section |
| `helpers/branch-fix-harness.php` | rust | librarything | KEEP: series rename rolls back atomically on failure; LibraryThing parse and persist; plain-text description is searchable; ISSN stored on book; LibraryThing export translator round-trip; secondary author/role pairing on import. DROP: public API/frontend ISSN rendering, login/profile/remember-me locale scenarios |
| `helpers/e2e-fixtures.js` | e2e | other | KEEP: createTempBook/deleteTempBook style seed-and-cleanup helper idea for book specs. DROP: MySQL client calls, temp admin users, password hashing, plugin settings snapshots |
| `helpers/exact-search-501-seed.php` | rust+e2e | exact-search | KEEP: seed data with per-run token: authors, publishers and books differing only by umlaut (Haffner/Häffner, Brucke/Brücke), plus cleanup. DROP: borrower users, pending loans and reservations |
| `helpers/exact-search-501.js` | e2e | exact-search | KEEP: letters-only token maker, seed/clean, typeAndWait on search boxes, expectTitles(present, absent). DROP: login helper |
| `helpers/exact-search-501.php` | rust | exact-search | KEEP: spelling-variant fixtures and check harness shared by the quoted-search suites (declared check count must match those executed). DROP: MySQL/.env connection code |
| `home-available-count-288.unit.php` | rust | dashboard | KEEP: collection counts: total includes every matching book, available excludes a zero-copy book (1 loanable + 1 zero-copy gives total=2, available=1), available <= total. DROP: public catalogue with_stats flag and null-when-omitted contract |
| `install-compat-standard.spec.js` | rust | i18n | KEEP: fr_FR locale file is valid JSON and complete against it_IT keys. DROP: installer, seed SQL, routes, BnF SRU client |
| `install-french.spec.js` | rust | i18n | KEEP: fr_FR locale valid and complete. DROP: installer, SQL seeds, localized routes, BnF SRU lookup |
| `issue-237-contributors.spec.js` | rust+e2e | contributors | KEEP: find author by pseudonym in book form; illustrator saved as author entity with role; displayed as "Pseudonym (Canonical name)"; editing a book preserves an existing co-author role without duplicates. DROP: public page, feed, SRU server checks |
| `issue-237-regression.unit.php` | rust | contributors | KEEP: LIKE escaping of % _ \; splitNames on ; and pipe, keeps conjunctions and inverted/comma names, dedupes, drops empties; pseudonym display and guards; bad contributor id leaves no orphan book and rolls back update; legacy text cache mirrors links; enrichment adds creator if only translator. DROP: migrations, plugin/version guards, interop order |
| `issue-501-admin-lists.spec.js` | rust+e2e | exact-search | KEEP: books/authors/publishers lists and global search: unquoted Haffner finds Häffner too, quoted matches exact accents but ignores case; two quoted groups in author box are one phrase; typed % literal; CSV and LibraryThing exports follow the quoted search. DROP: users, loans, reservations lists and borrower pickers |
| `issue-501-exact-quoted-search.spec.js` | rust+e2e | exact-search | KEEP: book list unquoted finds both umlaut spellings, quoted finds only one; author list quoted name excludes the umlaut spelling. DROP: public catalogue search box |
| `issue-501-name-pages.spec.js` | rust+e2e | exact-search | KEEP: author/publisher filters and detail keep Haffner and Häffner distinct, ignoring case; publisher facet lists both with own counts; clicking author/publisher on a book opens the right one; % in name is literal; unclosed quote ("haff) matches by prefix. DROP: public URLs, 404 pages, site header search |
| `issue-501-quoted-hint.spec.js` | e2e | exact-search | KEEP: quote hint visible under book, author and publisher list search boxes, and quoted query narrows to the exact spelling. DROP: public catalogue and archives plugin boxes |
| `issue-501-search-fields.spec.js` | rust+e2e | exact-search | KEEP: quoted/tolerant search in author pseudonym, nationality, website; publisher website, street, postcode; suggestions for author, publisher, genre, position filters; ISBN box takes quotes and literal %; CSV/LibraryThing exports with mixed quoted and unquoted terms. DROP: users list/CSV, mobile search overlay, homepage hero |
| `issue-501-search-hint.spec.js` | e2e | i18n | KEEP: in each locale book and author filter boxes carry the translated quote hint as accessible description without replacing the field label. DROP: public catalogue and site header boxes, per-locale user login |
| `issue-75-issn-series-volumes.spec.js` | rust+e2e | series | KEEP: ISSN field in book form saved and shown in detail; pattern accepts 1234-5678 and 1234-567X, rejects missing hyphen, wrong length, letters; parent work lists its volumes, child volume links to parent; same-series siblings shown/prioritised. DROP: public pages, MySQL index and table structure checks |
| `issues-301-306.unit.php` | rust | books | KEEP: author, publisher and genre book counts (lists, filters, exports) exclude soft-deleted books; genre counts roll up the tree. DROP: automatic loan approval setting, emails, mobile API, migration |
| `issues-333-336-338.spec.js` | rust+e2e | series | KEEP: #338 complete-series flag (is_completa) saved from series detail, shown in heading and as badge in series list, then cleared and badge gone. DROP: cancelled loan badge and loan date shortening with reservations |
| `language-derived-stats.unit.php` | rust | i18n | KEEP: source locale key set is the denominator for every locale; empty values, orphan keys, missing file or malformed JSON do not count as translated; source is 100% complete. DROP: languages table rows and admin completion stats |
| `language-export-completeness.unit.php` | rust | i18n | KEEP: completeness rule: every canonical it_IT key is compared with a locale and untranslated keys are identifiable as gaps. DROP: custom language JSON download from the admin panel and its HTTP headers |
| `loan-bulk-extend-ui-281.spec.js` | e2e | lending | KEEP: extending the due date of an overdue loan into the future clears its overdue status; loan date picker follows the app language instead of hardcoded Italian. DROP: multi-select bulk extend by N days and its invalid-days error. |
| `loan-edge-cases.unit.php` | rust | lending | KEEP: fresh copy available; lent copy unavailable, book lent only when all copies out; return restores counts; late return flagged; lost/damaged/maintenance/restoration copies excluded from totals and availability, repaired copy returns; zero or all non-circulating copies = non_disponibile; second return is a no-op; return works on soft-deleted book. DROP: reservations, queue, pickup, ICS, future holds. |
| `loan-extension-281.unit.php` | rust | lending | KEEP: overdue loan with due date moved to the future becomes current; open loan with due date moved to the past becomes overdue; unchanged due date changes nothing; returned loan untouched. DROP: recall and reminder flags, pickup/scheduled states, bulk extend, lock order and capacity source checks. |
| `loan-notification-availability.unit.php` | rust | lending | KEEP: overdue unreturned copy stays unavailable; strict ISO date validation (leap day 2028-02-29 ok; 2026-02-30, month 13, leading space, trailing newline, NUL rejected). DROP: reservations, next-availability date, NULL-start legacy rows, notification service. |
| `loan-overlap.spec.js` | rust | lending | KEEP: a copy already out (current or overdue) cannot be lent again; returned loan frees the copy; 2 copies with 1 out leave 1 free, both out leave 0; maintenance copy never counted free; manual loan succeeds on a free copy and is refused when none is free. DROP: pending/scheduled/pickup states, approval, date-window overlap, availability calendar, trigger. |
| `loan-picker-locale-de-281.spec.js` | e2e | i18n | KEEP: with app language set to German the loan date picker shows German weekday names. DROP: install-wide locale switching in DB and admin login/Edit Loan PHP page. |
| `loan-reservation-complete.spec.js` | rust+e2e | lending | KEEP: returning a loan sets returned state, copy available and available count restored; 2-copy book can have 2 loans, returning one restores 1 available; 2 copies with 1 loan still available; book with 0 copies not available; open loan past due becomes overdue. DROP: requests, approval, pickup, reservations, queue, per-user limits, renewals, calendar. |
| `loan-reservation-real-world-25.unit.php` | rust | lending | KEEP: loan due yesterday is overdue; loan due today is not overdue; closed returned loan never marked overdue; maintenance copy reduces the number of lendable copies. DROP: reservations, queue promotion, pickup expiry, scheduled windows, overlap ranges, warning and overdue emails. |
| `loan-reservation.spec.js` | e2e | lending | KEEP: returning a loan closes it, frees the copy and shows it in the loan history; book detail shows the correct availability count. DROP: patron request, approval, rejection, pickup, reservations, user profile pages, login. |
| `loan-review-0764.spec.js` | rust+e2e | lending | KEEP: changing an open loan's due date to a valid future date persists; due date before start date rejected with a clear error and stored value unchanged; editing an already overdue loan without moving its date succeeds. DROP: expired_window redirect codes, library policy against backdating, admin login. |
| `loan-review-0764.unit.php` | rust | lending | KEEP: only free copies offered for lending, maintenance copy filtered out; a stale overdue loan keeps its copy blocked; two distinct copies of a title can be lent to the same person, never the same copy twice. DROP: future date-disjoint windows, multiplicity setting, pickup email claim lease, NCIP predicate. |
| `loan-state-model.spec.js` | rust | lending | KEEP: editing a returned loan does not reopen it; late return is closed as returned with a late flag, never left overdue and active; invariant that a returned loan never holds a copy. DROP: waitlist occupancy and reservation invariants. |
| `loans-120-boundaries.spec.js` | rust+e2e | lending | KEEP: B01 lend form proposes today in local time; B03 90-day loan across New Year due exactly 90 days later; B12 loan by inventory code goes out on exactly that copy; B13 copy already out refused even if others are free; B14 maintenance copy not counted; B28 due date shown and late loan marked. DROP: closures, pickup deadlines, auto approval, reservations, reader calendar. |
| `loans-120-lifecycle.spec.js` | rust+e2e | lending | KEEP: L03 returned book can be lent again same day; L13 loan due yesterday listed as late; L14 late return closed as returned late, copy free; L21 return keeps the loan note; L22 lost copy closes loan and is not lendable; L23 maintenance at return closes loan, copy unavailable; L28 two copies lent, third refused until one returns. DROP: requests, approval, pickup, renewals, limits, suspended readers. |
| `migration-0.7.31-rating-cleanup.unit.php` | rust | personal-fields | KEEP: rating is NULL or 1-5; 0 and values above 5 are normalised to NULL on import while valid ratings survive. DROP: MySQL ALTER/CHECK constraint migration mechanics and rerun. |
| `migration-0.7.31.unit.php` | rust | search | KEEP: search_index holds title, subtitle, authors, publisher, ISBN/EAN, keywords and plain description; HTML entities decoded (no spurious 039 or amp tokens, orologio after apostrophe matches); book found by author, publisher or description word; soft-deleted book not indexed; rebuild gives the same value. DROP: MySQL column/FULLTEXT DDL guards, OAI table. |
| `migration-0.7.36-rc.1.unit.php` | rust | contributors | KEEP: colorista is a valid contributor role; splitNames: ; and / separate names, comma name kept whole, "Costa e Silva" kept, entities decoded, empty fragments dropped; existing contributor reused not duplicated; sync is idempotent; pseudonym indexed for search. DROP: enum ALTER, upgrade marker, advisory lock, updater wiring. |
| `migration-0.7.59-rc.1.unit.php` | rust+e2e | series | KEEP: series has a "complete" flag, default incomplete, saved from the series editor checkbox and shown as a marker in the series list; its labels translated in every locale. DROP: migration DDL, updater version predicates, source greps, OPAC non-exposure. |
| `migration-0.7.71-rc.1.unit.php` | rust | authors | KEEP: principal author wins over co-authors; pseudonym display "Lewis Carroll (Charles Dodgson)" and sort key by pseudonym surname (Carroll); credit order picks the first co-author when no principal; book without authors has empty author/sort. DROP: migration DDL, snapshot cache table, updater checks. |
| `migration-0.9.7-beta.3.unit.php` | rust | genres | KEEP: data rule that a sub-genre equal to the book genre is redundant and cleared to NULL, a real sub-genre is kept, and genere_id is never touched (apply as normalisation on save/import). DROP: MySQL migration run/idempotency, sessions and reset tokens, email.type, German default texts, HTML-entity decoding of settings, Updater version gates |
| `mobile-admin-books-layout.spec.js` | e2e | ui | KEEP at narrow window: book list has no sideways scroll, long or unbreakable title wraps in full, row actions visible; book page copies/borrower/due date visible; author/publisher chip remove cross readable in light and dark; missing cover file shows message and Remove, no-cover book shows no empty card. DROP: labels, reservations, catalogue cards, updates, archives. |
| `mobile-api-copies-series.spec.js` | rust | series | KEEP: copy with explicit inventory code, taken code refused; copy status/notes edit; lent copy not editable/deletable, clean copy deletable; series create with parent by name, duplicate refused, tree, assign/number/remove books, rename onto existing name needs merge, case-only rename keeps books; author/publisher/genre merges, genre into own descendant refused. DROP: API envelope, 403, labels, ETag |
| `mobile-api-imports.spec.js` | rust | csv-import | KEEP: wrong extension or missing file refused; CSV rows (titolo;autori;isbn13) become books and a history entry; rows without title counted as errors with "Riga N" file line numbers, across all chunks incl. the last; cancel stops the import; LibraryThing TSV uses its own importer; missing-cover list; cover fetch without ISBN gives reason no_isbn; enrich stats. DROP: job privacy, 403, 410, cron switch |
| `mobile-api-staff-book-filters.unit.php` | rust | search | KEEP: book list filter by stored status returns only titles in that state; empty status filters nothing; wanted-only vs held-only filter separates wishlist titles from owned ones (owned titles with zero copies still count as held); status and wanted filters combine; each row carries its status. DROP: mobile endpoint, 422 answers, public catalogue, /health, OpenAPI, missing-column fallback, prenotato state |
| `mobile-api-staff.spec.js` | rust | books | KEEP: create book without ISBN; duplicate ISBN refused naming existing book; saving one field leaves other columns, links and secondary series untouched; new authors added to links; null clears; same shelf/level keeps position, new level takes next free slot; -C{n} copy codes, counters; cover replace removes old file; delete blocked while lent, then nulls identifiers; author/publisher duplicates. DROP: roles, tokens, ETag |
| `mobile-api-staff.unit.php` | rust | isbn | KEEP: title required, max 255; dashed ISBN-13 ok, bad checksums refused; ISBN-10 to 13, X digit, 979 has no ISBN-10, non-book EAN; copies max 100; impossible date, javascript: or traversal cover URL refused; absent keeps, null clears; new genre drops stale subgenre; new level recomputes position; unsent contributor roles kept; scrape preview mapping, author dedup. DROP: role guard, throttle, SQL parity |
| `mobile-api.spec.js` | rust | search | KEEP (restated on the core): search by text, available only, author, publisher, genre, language; genre tree; book detail payload and unknown id not found; wishlist add, list, remove, second remove not found, invalid book refused; soft-deleted book absent from search. DROP: auth, tokens, devices, push, loans, reservations, messages, profile, OpenAPI, rate limit, data isolation |
| `mobile-collections.integration.php` | rust | contributors | KEEP: author line lists principal and co-author only, in order; all contributors kept with distinct roles (translator, illustrator); pseudonym shown as "pen-name (real name)"; translator-only book has no author; search by translator finds the book. DROP: desiderata offers, donation throttling, Emeroteca articles, citations, digital attachments, 12-level genres |
| `multilang-install-i18n.spec.js` | e2e | i18n | KEEP: for each of it, en, fr, de, da a fresh database seeds default genres (ids 1-5) in the chosen language; dashboard renders in that language with no leaked words of another locale. DROP: web installer steps, admin user, public registration, localized login URL |
| `multiple-copy-loans-238.spec.js` | e2e | lending | KEEP: two distinct copies of one title can be lent to the same person; a copy already out cannot be lent again. DROP: multiplicity setting toggle, OFF uniqueness rule, desk batch scan workflow |
| `multiple-copy-loans-238.unit.php` | rust | lending | KEEP: two open loans on the same physical copy forbidden; distinct copies of one title may be out together; same copy reuse refused; replayed submit does not create a second loan. DROP: multiplicity policy setting, reservations, approvals, scheduled windows, max loans per user, quick desk mode |
| `multisource-scraping.spec.js` | rust+e2e | scraping | KEEP: source priority SRU (3) before Open Library (5); lookup 9780140328721 gives title, authors, image, tipo_media libro; Italian ISBN keeps isbn13 and Dewey 188*; manual book create; import from Open Library and save, detail shows ISBN; manual disc with tipo_media disco; list filter by media type separates books and discs. DROP: Discogs imports, public search, plugin activation |
| `nikola-loan-workflow.spec.js` | e2e | lending | KEEP: in the lend form book suggestions show the subtitle; typing a copy inventory code selects its book; loan detail shows inventory code and subtitle. DROP: loan receipt PDF, ?pdf= auto-download script leak |
| `openurl-isbn-forms.unit.php` | rust | isbn | KEEP: local book lookup by ISBN matches any form and column: ISBN-13 finds ISBN-10-only book, ISBN-10 finds ISBN-13-only book, both find EAN-only book, hyphenated input accepted, soft-deleted never returned, with two records the exact-form column wins and pick is stable, wrong check digit or unknown ISBN gives no match. DROP: OpenURL resolver redirects, external fallback, desiderata |
| `overdue-copy-invariant-366.unit.php` | rust | lending | KEEP: a loan past its due date but not returned still holds its copy, so lending that copy again is refused, while a free sibling copy can be lent. DROP: MySQL triggers, session application day, future holds and scheduling, staff allocation controller |
| `overdue-copy-read-models-366.unit.php` | rust | lending | KEEP: an unreturned loan past its due date still shows its copy as occupied today, in availability and dashboard figures, whatever its stored state. DROP: calendar events, reservation occupied ranges, consistency auditor, per-day availability routes |
| `persistent-seed-crud.spec.js` | rust+e2e | series | KEEP: universe, series, spin-off, cycle hierarchy; ordine_ciclo order, 0 accepted; invalid tipo refused; deleting a series re-parents its children to the grandparent and clears it on books; principal membership wins; removing a secondary membership keeps the principal; rename; type labels translated for all 8 types; list and detail show hierarchy. DROP: persistent seed reruns, MySQL specifics, HTTP forms |
| `plugin-audit-hardening-regressions.unit.php` | rust | scraping | KEEP: outgoing HTTP client blocks loopback (127.0.0.1) and private (10.0.0.1) targets before connecting; SRU client has the SSRF guard on; author photo download capped at 5 MB and aborted during transfer; Dewey data file resolved per locale with fallback to the legacy name. DROP: loan cancellation wording, reservation holds, book club, ResourceSync, FRBR |
| `plugin-settings-save-failure-reported.unit.php` | rust | settings | KEEP: scraping source settings (e.g. Google Books key): successful save reads back exactly; a failed write returns an error, never success; a failure on a later key rolls back earlier keys so settings are never half-saved. DROP: PLUGIN_ENCRYPTION_KEY handling, SRU server switches, GoodLib and Discogs branches, PluginController responses |
| `pr100-media-types.spec.js` | rust+e2e | media-fields | KEEP: tipo_media accepts libro/disco/audiolibro/dvd/altro; form select lists all of them; list filter tipo_media=disco excludes books; edit preserves disco; CD detail shows music labels, book detail standard labels; format shown human-readable not raw key; CSV export has tipo_media column and one record per selected id. DROP: Discogs plugin registration |
| `pr100-review-fixes.spec.js` | rust+e2e | media-fields | KEEP: disc record stores barcode in ean with isbn10/13 empty, catalogue number only in notes (inventory number stays null), keywords/year/format persisted and shown in edit form; CSV export with embedded newlines counts as one record (quote-aware); soft delete nullifies ean/isbn. DROP: Discogs plugin.json/README/hook/logging source checks, public page |
| `pr132-fix-regressions.spec.js` | rust+e2e | series | KEEP: series title is stored as the series and volume as numero_serie, never both in numero_serie; contributor role text is HTML-escaped on book detail and translator renders correctly. DROP: protocol servers, VIAF, staff access |
| `pr166-167-coverage.spec.js` | rust+e2e | backup | KEEP: backup/restore round-trip brings back deleted row and cover, invalid/oversized file refused, concurrent restore refused, confirm dialog focuses Cancel; ISBN field Enter/double Enter = one lookup without submit, empty code warns, non-ISBN EAN looked up; cover replace removes old file, refused URL keeps old cover, uploaded file beats scraped URL without orphan. DROP: maintenance, staff, MySQL import, camera scan |
| `pr323-behavioral-contracts.unit.php` | rust | text-sanitize | KEEP: DescriptionText toPlain: null stays null, empty stays empty, entities and nbsp decoded, br/div/p become line breaks, inline whitespace collapsed, inline markup removed; author-books list has one row per title despite duplicate joins. DROP: DC/MODS/MARCXML/UNIMARC export formatters, NCIP, home grid, public/mobile API |
| `quick-search-order-463.unit.php` | rust | search | KEEP: quick search puts exact title first (case/space-insensitive), then titles containing the query, then alphabetical; authors and publishers follow; locale collation (Danish O-slash/Aa after Z, Italian O-slash with O), numeric order Bog 2 < Bog 10; limit keeps at least half the slots for books and still shows author/publisher. DROP: newspaper articles in the list |
| `reicat-sbn.spec.js` | e2e | scraping | KEEP: ISBN lookup answered by SBN (recorded response) fills title, subtitle and year in the book form. DROP: BID/polo fields, REICAT panel, Nuovo Soggettario, UNIMARC export, authority lookup |
| `resource-sync-canonical-loc.unit.php` | rust | contributors | KEEP: choice of the main author shown for a book: among principal authors the lowest credit order wins (NULL order last), ties go to the lowest author id; credit order beats id order; books with no author or only co-authors are handled without error. DROP: ResourceSync lists, canonical <loc> URLs and slugs, redirects |
| `review-0.9.7-beta4-imports.unit.php` | rust | csv-import | KEEP: CSV id/Book Id/codice/code equal to a local id never overwrites an unrelated book (new row made); same title updates; ISBN wins over id; without ISBN the authors decide, row ISBN not written on other book; own export re-imports by id with corrected title or ISBN, no duplicates; LibraryThing enrich keeps existing cover, fills missing one. DROP: donor proposal rate limit, settings repairs |
| `scrape-edition-editor-alignment.unit.php` | rust | scraping | KEEP: SBN record: contributors by bracketed role ([Curatore], [Traduttore], [Illustratore]), edition statement, place of publication; Open Library contributors/contributions roles; custom API scraper Italian and English keys; unknown role ignored. DROP: MARC21/UNIMARC relator parsing of the SRU client |
| `security-audit-librarything-staging.unit.php` | rust | librarything | KEEP: a LibraryThing TSV is accepted for import; if the selected file changes between preparation and processing the import is refused with a clear message before any row is written. DROP: staging directory permissions, symlink checks, session digest, HTTP 409 |
| `security-audit-proxy-image.unit.php` | rust | covers | KEEP: remote cover preview/download aborts past 5 MB (announced or actual size); every resolved A and AAAA address must be public; redirects not followed blindly and connection pinned to the validated IP. DROP: admin middleware on the route, Cache-Control header |
| `security-audit-swal-title-escaping.unit.php` | e2e | ui | KEEP: dialogs containing user text (delete confirmation, duplicate book / add a copy, edit and delete copy) show titles with quotes, & and <b> as literal text and never create elements from it. DROP: event delete dialog, hostile admin-edited translations, native confirm fallback |
| `security-hardening-files-updater.unit.php` | rust | librarything | KEEP: LibraryThing export writes formula prefix (=SUM stays escaped) and import strips it from title and author, while a real leading apostrophe ('Twas) is kept; cover URL fetch goes only through the SSRF guard; backup name '.', empty, '..' or traversal refused on resolve/delete. DROP: updater, installer, logs, logo, CMS, digital and archive files |
| `security-hardening-network.unit.php` | rust | scraping | KEEP: HTTP client pins both host spellings (with and without trailing dot), IPv6 literal gets no alias; only canonical Open Library author keys accepted (/authors/OL23919A); cover fetch checks A and AAAA; NAT64 loopback not public; UNIMARC XML parsed without network/external entities, plain record still parses. DROP: uploads route, Discogs throttle |
| `security-hardening-plugins.unit.php` | rust | covers | KEEP: cover file deletion only inside the covers folder (outside path or sibling folder sharing the prefix refused) and only when no other book references the same canonical file; LIKE escaping doubles backslash before % and _. DROP: book-club, emeroteca, frbr, desiderata, mobile session keys, SRU server, release archive |
| `security-hardening.spec.js` | e2e | books | KEEP: bulk delete succeeds and books vanish from the list; genre list/search/children return clean data; invalid genre creation gives a generic error; book, author, publisher lists, genre detail, book detail and settings load without JS errors and escape content. DROP: manual-update access, CSRF, directory listing, loans, CMS, cookie banner, public catalogue |
| `seo-audit.unit.php` | rust | languages | KEEP: free-text language to codes: italiano->it, Inglese->en, 'italiano, inglese'->it,en, 'Italiano e Francese'->it,fr, ita->it, Greco antico->grc, unknown (Klingon) and empty -> none; optionally plain-text excerpt (tags stripped, entities decoded, cut at word with ellipsis, multibyte safe). DROP: trailing-slash redirects, meta description use |
| `settings-themes-hardening.unit.php` | rust | settings | KEEP: palette derived from primary #aa0055 has primary_dark, valid #rrggbb and different from primary; a setting round-trips set/get/delete and falls back to default after delete. DROP: admin re-checks, ThemeManager activation, llms.txt, cookie banner, public layout custom CSS |
| `smoke-install.spec.js` | e2e | books | KEEP: add genre Narrativa; add a book creating its author inline from the form; edit the book title and see it saved. DROP: install wizard steps, login, library loan creation |
| `stack-090-review-fixes.spec.js` | rust+e2e | exact-search | KEEP: quoted-search rule (E1-E3, E5) restated on kept search boxes: unquoted word matches every accent spelling, quoted word only the exact spelling ignoring case, each word keeps its own rule, only quotes filters nothing, quoted title combines with another list filter. DROP: closures, ledger, stocktake, MARC import/export, suppliers and users lists |
| `swal-books.spec.js` | e2e | books | KEEP: bulk cover fetch progress/result (no ISBN reason); bulk and single delete confirm soft-delete; bulk assign series; cover modal; empty title, malformed ISBN-13, subgenre without genre errors; empty import code warning; cancel form confirm; cover upload; duplicate ISBN then add copies; add/remove volume; edit copy status; delete copy. DROP: loan renewal, calendar popup |
| `swal-settings-admin-tools.spec.js` | e2e | shelves | KEEP: delete mensola and delete scaffale ask for confirmation then remove the row; saving the Google Books key and the custom API scraper settings confirms success; deleting a backup asks for confirmation then removes it. DROP: API keys, language admin, integrity/maintenance, plugin activation/upload, GitHub token, updates |
| `sweetalert2-comprehensive.spec.js` | e2e | ui | KEEP: confirm dialog: cancel leaves data untouched, confirm runs the action once, asking again on the next click, destructive vs neutral style, custom title/text/button; deleting author, publisher, genre and shelf/position asks for confirmation. DROP: SwalApp bus shape and native fallbacks, data-swal wiring, user/language forms |
| `sweetalert2-popups.spec.js` | e2e | ui | KEEP: a destructive action waits for in-app confirmation; cancel leaves the data and form untouched; no native browser dialogs. DROP: SwalApp bus and fallbacks, CMS event-layout form, languages admin page |
| `tinymce-url-prefix-299.spec.js` | e2e | text-sanitize | KEEP: the book description editor keeps an href exactly as entered (no app or page prefix added) after a round trip. DROP: email template, event and home editors, stored template healing |
| `toggles-all.spec.js` | e2e | scraping | KEEP: the bulk-enrich switch flips aria-checked, persists, and can be switched back. DROP: advanced/API toggle, cookie/analytics, events visibility toggles |
| `uppy-image-preview.spec.js` | e2e | covers | KEEP: picking a JPEG in the book form cover uploader shows a visible blob:/data: preview at once; same for the author photo. DROP: event image, site logo |
| `user-import.spec.js` | rust | csv-import | KEEP (restated for book CSV import): a Windows-1252 file is converted so 'Caffè' is read correctly; a ';' CSV whose cells hold more commas than semicolons is still read with ';'. DROP: reader accounts, invitations, patron types, card expiry, users import history and permissions |
| `uwe-412-followup.spec.js` | e2e | books | KEEP: place of publication filled in the book form is saved and shown on the book detail (Lund). DROP: article/masthead (emeroteca) search and links, MARCXML export, public citation dialog and RIS download |
| `z39-reicat-book-identifiers.unit.php` | rust | books | KEEP: SBN BID stored verbatim with polo derived from it; BID/polo/level can be corrected and cleared to NULL; omitted fields stay unchanged on partial save; over-long BID or invalid level leaves that column unchanged; soft-deleted book never written; SBN import without a level keeps the stored one. DROP: PHP view markup, plugin hook and schema creation |

## N/A (709 files)

### `plugin-dropped` (142)

This table was made before archives and periodicals were brought into the program. They are now tested by suites of their own: `core/tests/archives*.rs`, `core/tests/emeroteca.rs`, `core/tests/emeroteca_network.rs`, `e2e/archives.spec.js`, `e2e/emeroteca.spec.js`.

plugin system and plugins not kept (archives, emeroteca, book club, digital library, desiderata, discogs, musicbrainz, deezer, goodlib, frbr-lrm, dewey-editor, viaf).

| file | what it tests |
|---|---|
| `accordion-book-sections-274.spec.js` | Accordions for REICAT/SBN and MAG sections injected by z39-server and oai-pmh-server plugins |
| `archives-00-schema.spec.js` | Archives plugin activation and schema tables preflight |
| `archives-50-elements-crud.spec.js` | Archives plugin CRUD stress over 50 archival units |
| `archives-admin-index-pagination.unit.php` | archives plugin admin list pagination beyond 500 archival units |
| `archives-authorities.spec.js` | Archives plugin authority records CRUD and linking to fonds |
| `archives-bug-fixes.spec.js` | Archives plugin ARK identifiers, METS XML and OAI-PMH compliance fixes |
| `archives-crud.spec.js` | Archives plugin archival unit CRUD through the admin UI |
| `archives-feature-documents.spec.js` | Archives plugin document features on archival units |
| `archives-feature-seeds.unit.php` | Archives plugin feature seed data checks |
| `archives-full.spec.js` | Archives plugin full end-to-end regression suite |
| `archives-interop-standards.spec.js` | Archives plugin interoperability standard exports and endpoints |
| `archives-marc21-xsd.unit.php` | Archives plugin MARC21/danMARC2 export validated against the XSD |
| `archives-multi-documents.spec.js` | Archives plugin multiple file attachments per archival unit |
| `archives-phase5-admin-ui.spec.js` | Archives plugin phase 5 admin interface |
| `archives-phase6-oai-ric-o.spec.js` | Archives plugin OAI-PMH and RiC-O output |
| `archives-plugin.unit.php` | Archives plugin DDL strings, hooks and route source assertions |
| `archives-pr-extended.spec.js` | Archives plugin IIIF manifests, legacy document migration, covers and public pages |
| `archives-published.spec.js` | Archives plugin published/unpublished visibility of archival units |
| `archives-ric-jsonld.spec.js` | Archives plugin RiC-O JSON-LD endpoints |
| `archives-ric-jsonld.unit.php` | Archives plugin RiC-O JSON-LD builder |
| `archives-search.spec.js` | Archives plugin admin and public search and filters on archival units |
| `archives-seed-50.spec.js` | Seeds archives plugin records for the other archives suites |
| `archives-unit-files.unit.php` | Archives plugin archival_unit_files table and code checks |
| `archives-upload-assets.spec.js` | Archives plugin cover and document upload for archival units |
| `article-author-identity-412.unit.php` | Emeroteca plugin article credits linked to shared author identities |
| `book-club-followup.unit.php` | Source guards for book-club removal confirm, PDF and notifications |
| `book-club-privacy-invite.spec.js` | Book club private activity visibility and invitation confirmation page |
| `book-club-uwe.spec.js` | Book club meetings, member editing and external book proposals |
| `bookclub-acquire-reconcile-poll-history.unit.php` | Book club external book reconciliation and poll history |
| `bookclub-ai-key-before-cap.unit.php` | Book club AI generation must not use a daily slot without key |
| `bookclub-lending.unit.php` | Book club member-to-member loan state machine with offers and requests |
| `bookclub-member-status-conflict-message.unit.php` | Book club membership moderation conflict messages |
| `bookclub-review-meta-no-core-fk.unit.php` | Book club review table DDL without foreign key to core table |
| `bookclub-staff-bridge-modules-default.unit.php` | book-club module defaults when saved through the mobile staff bridge |
| `cataloguing-extras-090.unit.php` | Optional library modules: supplier registry and RDA carrier overrides on books |
| `core-plugin-surface-140.unit.php` | Plugin filters for the sitemap and public catalogue search suggestions |
| `desiderata-bookclub-resolvable.unit.php` | Book club keeps showing a book flagged as desiderata |
| `desiderata-catalogued-on-create.unit.php` | catalogued_at stamp on created books, used by desiderata and harvest tombstones |
| `desiderata-catalogued-upgrade.unit.php` | Desiderata plugin upgrade adds the catalogued_at column |
| `desiderata-cms-language.unit.php` | Editing one language of desiderata CMS texts keeps the other translations |
| `desiderata-core-hooks.unit.php` | Core hooks used by the desiderata plugin are inert without handlers |
| `desiderata-csrf-concurrency.test.cjs` | Donation form inline script fetching a session and CSRF token |
| `desiderata-extended.integration.php` | Desiderata receipts, permissions, operator notifications and plugin lifecycle |
| `desiderata-extended.spec.js` | Desiderata home section, badges, donation pages, dashboard panels and reCAPTCHA wiring |
| `desiderata-first-contact.integration.php` | Public donation form submitted by a visitor without a session |
| `desiderata-inventory-prefix-489.spec.js` | Inventory prefix on copies received through desiderata screens; rule covered by the unit file |
| `desiderata-oai-tombstones.unit.php` | OAI-PMH deletion records for books withdrawn into desiderata |
| `desiderata-operator-session.unit.php` | Operator role revalidated against the database for desiderata search visibility |
| `desiderata-recaptcha.unit.php` | reCAPTCHA v3 verification on the public donation form |
| `desiderata-return-path.unit.php` | Allow-list for the return_to redirect of the donation form |
| `desiderata-search-facets.unit.php` | Public catalogue facet counts including wanted desiderata titles |
| `desiderata-soft-delete-tombstones.unit.php` | ResourceSync and OAI-PMH tombstones for soft-deleted desiderata |
| `desiderata-thank-you.unit.php` | Donor thank-you banner after redirect without a session |
| `desiderata-visibility-probe.unit.php` | Desiderata column probe failure must not publish the wish list |
| `desiderata-visibility.integration.php` | Desiderata hidden from mobile app, OAI, SRU and other protocols |
| `desiderata.integration.php` | Desiderata donation offers and concurrent receipts on the real database |
| `desiderata.spec.js` | Desiderata donation flow, receipt protection and public home carousel alignment |
| `dewey-backup-restore.unit.php` | dewey-editor plugin JSON backup store: restore, rotation of five, name validation |
| `digital-access-480.spec.js` | Digital Library plugin: who may open each attachment in the browser |
| `digital-access-480.unit.php` | Digital Library plugin: protected file storage move and access rules |
| `digital-access-matrix-480.unit.php` | Digital Library plugin: access matrix by account, visibility and signed links |
| `digital-access-roles-480.spec.js` | Digital Library plugin: attachments readable and playable by each role |
| `digital-attachments-445.spec.js` | Digital Library plugin: multiple PDF, ePub and audio attachments per book |
| `digital-attachments-445.unit.php` | Digital Library plugin: attachment list normalisation and legacy fields |
| `digital-pdf-source.test.cjs` | Digital Library plugin: PDF viewer iframe URL validation |
| `discogs-catno-documents.spec.js` | Seeded Discogs Cat# music records shown in admin detail |
| `discogs-catno-seeds.unit.php` | Discogs/MusicBrainz identifier classification over 20 seed cases |
| `discogs-catno.unit.php` | Discogs barcode and Cat# validation and MusicBrainz query building |
| `discogs-import.spec.js` | Discogs plugin import of a CD by barcode |
| `discogs-plugin.spec.js` | Discogs plugin activation, settings, music-specific labels and scraping |
| `emeroteca-412.spec.js` | Emeroteca plugin workflow for periodical articles, PDFs and privacy |
| `emeroteca-412.unit.php` | Emeroteca plugin services and migration for periodical articles |
| `emeroteca-467-469.unit.php` | Emeroteca mastheads with several publishers and directors |
| `emeroteca-admin-140.unit.php` | Emeroteca plugin admin: Kardex claims and periodical issue management |
| `emeroteca-admin-quality-140.unit.php` | Emeroteca ISSN helper, Kardex issue counts and holdings summary |
| `emeroteca-analytic-record-412.unit.php` | Emeroteca analytic article records, citations and RIS export |
| `emeroteca-analytic-record.spec.js` | Periodicals plugin: analytic article records, admin form and public article page |
| `emeroteca-article-cover-inheritance.unit.php` | Periodicals plugin: article cover falls back to issue cover or masthead logo |
| `emeroteca-article-pdf-461.unit.php` | Periodicals plugin: staff access to private article PDFs |
| `emeroteca-articles-453-455.spec.js` | Periodicals plugin: articles in sidebar, quick search, author page and genre archive |
| `emeroteca-articles-page.spec.js` | Periodicals plugin: public articles page facets, filter chips and pagination |
| `emeroteca-credit-ime.test.cjs` | Periodicals plugin JS: Enter during IME composition must not create a publisher credit |
| `emeroteca-csv-tempdir.unit.php` | Periodicals plugin article CSV: broken PHP temp directory reported as such |
| `emeroteca-export-140.unit.php` | Periodicals plugin: KBART/ACNP union-catalogue exports and issue labels |
| `emeroteca-integration-140.unit.php` | Periodicals plugin: masthead merge, Kardex barcode lookup, export and label routes |
| `emeroteca-interop-140.unit.php` | Periodicals plugin bridges to the OAI-PMH and other interop servers |
| `emeroteca-janitor-never-throws.unit.php` | Periodicals plugin: orphan image/PDF file cleanup must never throw |
| `emeroteca-marcxml-412.unit.php` | Periodicals plugin: MARCXML of standalone article records |
| `emeroteca-pdf-range.unit.php` | Periodicals plugin: HTTP byte-range responses for article PDFs |
| `emeroteca-public-navigation.unit.php` | Periodicals plugin: public issue navigation, breadcrumbs, paging and shared 404 |
| `emeroteca-public-seo.unit.php` | Periodicals plugin: robots and canonical policy of the public listings |
| `emeroteca-review-440.unit.php` | Periodicals plugin: article author field rendering, changelog and README checks |
| `emeroteca-scan-race-419.spec.js` | Periodicals plugin: out-of-order responses of the issue barcode scan lookup |
| `emeroteca-schema-140.unit.php` | Periodicals plugin: MySQL schema upgrade to 1.4.0 |
| `emeroteca-spoglio-truncation.unit.php` | emeroteca issue article list truncated by PHP max_input_vars is detected |
| `emeroteca.spec.js` | Periodicals plugin E2E: mastheads, issues, exports, labels, merge, public pages |
| `emeroteca.unit.php` | Periodicals plugin: schema creation, Kardex logic and plugin registration |
| `exact-search-archives-501.unit.php` | Quoted exact search inside the archives plugin only (lists, authority picker, typeahead) |
| `exact-search-articles-501.unit.php` | Quoted exact search over periodical articles in the public unified catalogue |
| `flows-d5-plugin-zip-install.unit.php` | plugin ZIP install expansion ceiling, symlink-safe delete, missing filename |
| `frbr-lrm-crud.spec.js` | FRBR/LRM plugin: works, expressions, book attachment and public work page |
| `frbr-lrm-opera-integrity.unit.php` | FRBR-LRM opera/expression title validation, soft-delete cascade and orphan healing |
| `goodlib-custom-domains.spec.js` | GoodLib plugin settings: custom mirror domains for shadow-library links |
| `goodlib-zlib-domain.unit.php` | GoodLib plugin default Z-Library domain and presets |
| `issue-81-audio-player.spec.js` | Digital-library audiobook MP3 player on book pages |
| `menu-visibility-plugins.spec.js` | Emeroteca and Archive plugin entries hidden from or restored to public menu |
| `migration-bookclub-loan-openkey.unit.php` | book-club plugin member-loans unique open_key migration and duplicate cleanup |
| `plugin-cache-generation.unit.php` | Generation-based invalidation of the plugin hooks cache |
| `plugin-hook-transaction-contract.unit.php` | Transaction ownership while plugins register their hooks |
| `plugin-integrity.spec.js` | Bundled plugins present on disk, registered and activatable |
| `plugin-lifecycle.spec.js` | Two activate and deactivate cycles of every plugin |
| `plugin-localized-routes.spec.js` | Localized public routes of the Emeroteca and Book Club plugins |
| `plugin-manager.unit.php` | Source checks on PluginManager lifecycle |
| `plugin-orphan-hook-selfheal.unit.php` | Disabling orphan plugin hook rows |
| `plugin-package-contract.unit.php` | Package contract of every shipped plugin |
| `plugin-schema-expectations-static.unit.php` | Declared plugin tables match their CREATE TABLE statements |
| `plugin-schema-guard.unit.php` | Plugin ensureSchema creates every expected table, idempotently |
| `plugin-schema-selfheal-fkcol.unit.php` | Self-heal of missing plugin columns and foreign keys |
| `plugin-schema-selfheal.unit.php` | Self-heal of missing plugin tables after upgrade |
| `plugin-selfheal-idempotence.unit.php` | Hook-less plugin must not re-run activation forever |
| `plugin-zip-update-all-bundled.integration.php` | ZIP update path for every bundled plugin |
| `plugin-zip-update.integration.php` | Updating an installed plugin from a ZIP, with rollback |
| `pr-136-archives-ric-cm-additional.spec.js` | Static checks on archives RiC-CM migrations and plugin versions |
| `same-version-hook-sync.spec.js` | re-sync of bundled plugin hooks at the same version |
| `scrape-hooks-z39.unit.php` | scrape.data.modify hook emission and dead z39 admin menu hook |
| `search-article-cover-453.spec.js` | newspaper article images (emeroteca) in public search suggestions |
| `security-audit-archives-public-relations.unit.php` | archives RiC-O exports hiding relations to unpublished units |
| `security-audit-bookclub-acquire-staff-only.unit.php` | Book-club acquire-to-catalogue action restricted to library staff |
| `security-audit-bookclub-approve-state.unit.php` | book-club proposal approval limited to allowed workflow states |
| `security-audit-bookclub-dashboard-content.unit.php` | book-club dashboard hiding activity from pending members |
| `security-audit-bookclub-ics-rotation.unit.php` | book-club calendar feed token rotation when members leave |
| `security-audit-bookclub-member-status-atomic.unit.php` | book-club member status change and token rotation under row lock |
| `security-audit-bookclub-pending-content.unit.php` | book-club content visibility for pending members |
| `security-audit-bookclub-suspended-rejoin.unit.php` | suspended book-club members cannot rejoin by themselves |
| `security-decisions-bookclub.unit.php` | book-club affinity data purged when members leave |
| `suppliers-090.spec.js` | optional Suppliers module (fornitori) CRUD, book link and filter; module not in kept scope |
| `swal-plugins-archives.spec.js` | delete/detach dialogs of the archives plugin |
| `swal-plugins-other.spec.js` | dialogs of FRBR, NCIP, OAI, digital library, Dewey editor and LibraryThing uninstall |
| `viaf-authority-isni-reconcile.unit.php` | viaf-authority plugin: ISNI canonical storage and OpenRefine reconciliation ranking |
| `viaf-authority.spec.js` | viaf-authority plugin: VIAF/ISNI suggest, set and author form fields |
| `viaf-authority.unit.php` | viaf-authority plugin Basic-Auth throttle and authority panel |
| `z39-hook-registration-atomic.unit.php` | z39-server plugin hook registration is all-or-nothing in the plugin system |

### `circulation` (124)

public-library circulation: reservations, queues, approval, pickup, renewals, fines, ledger, patron types/cards, closures, attendance, stocktake.

| file | what it tests |
|---|---|
| `attendance-090.spec.js` | Visitor log card scans, statistics, retention and purge |
| `attendance-camera-scan.spec.js` | Visitor log member card scanned with the phone camera |
| `attendance-member-search.spec.js` | Visitor log member search by name at the desk |
| `audit-fixes-p2-p4.unit.php` | Pickup confirmation, reservation promotion, overdue notices and pickup cancellation fixes |
| `calendar-090-final-gaps.unit.php` | Library closures, reservation promotion and due-date reminder re-arming |
| `calendar-closure-edit-reconcile.unit.php` | editing library closure days reconciles loan due dates |
| `calendar-due-date-lock-conflict.unit.php` | Due-date moves after calendar saves under MySQL lock conflicts |
| `calendar-lock-release-retry.unit.php` | Calendar advisory lock release retry in overdue notices and pushes |
| `calendars-mobile-month-view.spec.js` | Loan and reservation month calendars at phone width |
| `catalogue-mode-circulation-routes.unit.php` | catalogue-only mode refuses loan and reservation routes, allows cancelling |
| `catalogue-mode-queue-promotion.unit.php` | catalogue-only mode pauses reservation queue promotion and resumes it later |
| `circulation-card.spec.js` | Library card duration, renewal and expiry warning email per patron type |
| `circulation-consultation.spec.js` | Consultation-only material and copies refused for loan by patron type rules |
| `circulation-hardening-0780.unit.php` | Static source checks on 0.7.80 public-library circulation edge cases |
| `circulation-interop.spec.js` | Patron-type loan rules and debt block on Mobile API and NCIP |
| `circulation-patron-types.spec.js` | Patron types CRUD, ordering, default type and assignment to readers |
| `circulation-policy-equivalence.unit.php` | CirculationPolicy numbers equal the old global loan settings expressions |
| `circulation-policy-resolver.unit.php` | Five-layer precedence of loan rules by patron type and material |
| `circulation-queue-material-rules.unit.php` | Reservation queue promotion, patron type validation and consultation-only copy availability |
| `circulation-reservations.spec.js` | Reservation permission and limits per patron type, waitlist and overrides |
| `circulation-review-097.unit.php` | loan windows, request horizon, copy binding with holds, queue promotion, locking |
| `circulation-rules-matrix.spec.js` | Patron type by material rules matrix, loan limits and due dates |
| `circulation-settings-access.spec.js` | Only administrators may change circulation policy settings, staff refused |
| `circulation-sweep-audit.unit.php` | Automated sweeps for expired pickups, overdue loans and reservations with audit events |
| `circulation-type-concurrency.unit.php` | Concurrent patron type changes by two administrators with locked state |
| `closures-calendar-admin.spec.js` | Admin page for library closures, weekly closed days, holidays, ICS import |
| `closures-calendar-circulation.spec.js` | Patron-type due dates and renewals moved past library closed days |
| `closures-calendar-existing-loans.spec.js` | Closures added after a loan move due dates, late and fine handling |
| `closures-calendar-holidays-loans.spec.js` | National and library holidays applied to due dates, pickups, renewals |
| `closures-calendar-loans.spec.js` | Closed days in loan form pickers, due dates and pickup deadlines |
| `custom-holidays.unit.php` | Holiday computation for many calendars and its effect on due dates |
| `debt-block.spec.js` | Readers owing over the debt threshold are refused loans and renewals |
| `discussion-238-loan-form-ux.spec.js` | Staff loan desk form: Me button, save-and-new by copy code, alerts |
| `feature-toggle-circulation-rules.spec.js` | Module switch for patron types, loan rules matrix and consultation-only copies |
| `feature-toggle-closures-calendar.spec.js` | Module switch for closures calendar applied to loan due dates |
| `feature-toggle-fines.spec.js` | Module switch for fines, patron ledger, receipts and reports |
| `feature-toggle-patron-cards.spec.js` | Module switch for patron card PDFs and patron photos |
| `feature-toggle-stocktake.spec.js` | Module switch for inventory stocktake sessions |
| `feature-toggle-suppliers.spec.js` | Module switch for the library supplier register, not a kept feature |
| `feature-toggle-visitor-log.spec.js` | Module switch for visitor attendance log and kiosk |
| `feature-toggles-followups.spec.js` | Module switch follow-ups: consultation copies, UNIMARC, suppliers, cards, holidays |
| `feature-toggles-registry.unit.php` | Registry of optional library modules: PHP defaults, installer seeds, settings tabs |
| `feature-toggles-routes.unit.php` | Route middleware gating the optional library modules |
| `feature-toggles-services.unit.php` | Services with modules off: closures, loan rules, fines, RDA, suppliers, attendance |
| `feature-toggles-settings.spec.js` | Settings tabs switching optional library modules, staff access and catalogue mode |
| `fine-calculator.unit.php` | Late fine arithmetic: grace threshold, cap, closed days, amounts in cents |
| `fines-closed-days.spec.js` | Late fines excluding library closed days, from the return screen |
| `fines-ledger.spec.js` | Patron fines ledger: charges, payments, waivers, receipts, statistics, email |
| `fines-patron-types.spec.js` | Fines, grace and debt thresholds per patron type and material |
| `flows-d5-cron-maintenance-lock.unit.php` | cron maintenance and loan notification scripts share a MySQL lock |
| `flows-review-circulation-d2.unit.php` | reservation queue, holds on consultation copies, pickup and patron-type rules |
| `flows-review-patron-limit-stale-snapshot.unit.php` | per-patron loan and reservation limits under concurrent MySQL transactions |
| `flows-review-promotion-patron-lock.unit.php` | Reservation queue promotion must not lock other patrons rows inside the transaction |
| `flows-review-recalc-patron-lock.unit.php` | Availability recount must not lock other reservation holders patron rows |
| `holiday-calculator.unit.php` | Public holiday rule computation for the library closures calendar |
| `holiday-presets-apply.unit.php` | Applying national holiday presets to library closure rows |
| `holiday-presets-missing.unit.php` | Detecting chosen holiday ids missing from the preset dataset |
| `holidays-preset.spec.js` | Admin calendar holiday presets UI and due-date shifting |
| `holidays-world.spec.js` | World holidays and custom library holidays in admin calendar |
| `inventory-stocktake.spec.js` | Stocktake sessions with scanning, closing, reports and staff roles |
| `issue-366-full-scenario.unit.php` | Overdue loan versus queued reservation pickup promotion scenario |
| `issue-366-trigger-recovery.unit.php` | MySQL loan overlap trigger recovery for reservation successors |
| `issue-mobile-datepicker.spec.js` | Flatpickr reservation date picker on public book page under mobile emulation |
| `issues-333-334-336.unit.php` | Cancelled loan labels, loan page header overlap, loan date capacity checks |
| `label-pdf-content.spec.js` | Copy label PDF size and content; label printing is not kept |
| `legacy-maintenance-scripts.unit.php` | Legacy cron scripts purge closed reservations and load languages for e-mails |
| `library-calendar-ics-edge-cases.unit.php` | ICS closure-calendar parsing: DURATION, STATUS:CANCELLED, RECURRENCE-ID overrides |
| `library-calendar-loans.unit.php` | Closure calendar applied to due dates, pickups, renewals and expiry jobs |
| `library-calendar-privacy.spec.js` | ICS loan feed privacy and tokenised operator link |
| `library-calendar.unit.php` | Closed weekdays, closure ranges, Easter, ICS import arithmetic |
| `loan-allocator-384-parity.unit.php` | Copy allocation parity across request, reservation, approval and reassignment |
| `loan-audit-followup.unit.php` | Loan, reservation and integrity-audit follow-up scenarios |
| `loan-auto-approval-301-reservation-path.unit.php` | Auto-approval of loan requests, waitlist and copy allocation |
| `loan-auto-approval-301.unit.php` | automatic approval of immediate patron loan requests via approval pipeline |
| `loan-backfill-and-invariant-guards.unit.php` | pickup-deadline backfill, trigger single-source and cancel-pickup copy release guards |
| `loan-bulk-extend-snapshot.unit.php` | bulk extension must see reservations committed while waiting for InnoDB lock |
| `loan-bulk-extension-capacity.unit.php` | bulk extension capacity conflicts against reservations and future loans with rollback |
| `loan-calendar-links.unit.php` | Google Calendar/ICS links inside loan confirmation emails and tokenised ics route |
| `loan-calendar-width.spec.js` | patron loan-request popup calendar width, month navigation and pickup days |
| `loan-coherence-audit.unit.php` | source-shape guards on reservations, availability calendar, waitlist promotion, overlap triggers |
| `loan-expiry-sweeps-behavior.unit.php` | expired pickup/reservation sweeps, queue promotion, overlap trigger and loan multiplicity policy |
| `loan-outcome-visibility-0781.unit.php` | loan outcome feed with penalties, loans CSV penalty column, renewal email outbox |
| `loan-pdf-remote-logo.unit.php` | Loan/payment receipt PDF fetches remote logo through SsrfGuard, never TCPDF |
| `loan-recall-360-behavior.unit.php` | overdue recall (solleciti) scheduler, validation guards and email sending to patrons |
| `loan-recall-360.unit.php` | recall email templates, placeholders and receipt PDF attachment contract |
| `loan-renewal-window.unit.php` | renewal limits caused by scheduled loans or reservations on every copy |
| `loan-request-capped-by-scheduled-loan.spec.js` | public loan-request calendar capped by a scheduled loan or reservation |
| `loan-request-default-end.spec.js` | public loan request default return date from library duration policy |
| `loan-request-gate-coherence.unit.php` | patron loan-request routing gate, waitlist persistence and NCIP RequestItem path |
| `loan-reservation-consistency.unit.php` | source greps on reservation/capacity integrity, waitlist expiry and loan notifications |
| `loan-window-cap.unit.php` | patron request surfaces explaining loan window capped by scheduled loan |
| `loan-window-surfaces.unit.php` | admin, approval and API surfaces reporting LoanWindow capacity figures on refusal |
| `loans-120-closures.spec.js` | due dates moved by library closures, opening days and holidays |
| `loans-120-reservations.spec.js` | patron reservations, waiting queue order, promotion, cancellation and expiry |
| `mvcc-lockfirst-circulation.unit.php` | InnoDB snapshot races in reservation, loan and return transactions |
| `patron-cards-import.unit.php` | Library card PDFs, patron photo and patron CSV import |
| `patron-cards.spec.js` | Printable patron library cards, layouts and bulk printing |
| `patron-ledger.unit.php` | Patron fines ledger: charges, payments, waivers and debt block |
| `patron-photo.spec.js` | Patron photo capture by webcam or phone, storage and erasure |
| `pickup-ready-copy-free-366.unit.php` | Reservation is not promoted to pickup while the copy is out |
| `pickup-reminder-settings.spec.js` | Pickup reminder days setting and its email template |
| `queue-capacity-coherence-0781.unit.php` | reservation queue capacity, pickup expiry, promotion and duplicate request refusal |
| `reassignment-copy-bound-request.unit.php` | Pending loan request bound to a copy is reassigned when copy unavailable |
| `reservation-awaiting-approval-retry.unit.php` | Retry of the reservation copy-assigned e-mail after failed delivery |
| `reservation-calendar-edgecases.unit.php` | reservation calendar with closures, holidays and shifted queue ends |
| `reservation-closures-100.unit.php` | 100 reservation and library closure calendar scenarios |
| `reservation-closures-review.unit.php` | follow-up reservation closure cases for sibling copies and inverted windows |
| `reservation-count-paused-readers.unit.php` | Availability counter ignores reservations of readers who cannot borrow |
| `reservation-dead-window-promotion.unit.php` | Queue reservations with a fully past window are never promoted to loans |
| `security-audit-loan-desk-borrower-scope.unit.php` | loan-desk writes limited to reader accounts, penalty caps |
| `security-audit-loan-desk-scope-recheck.unit.php` | borrower scope re-checked on the locked loan row |
| `security-audit-loan-ics-trusted-link.unit.php` | per-loan ICS link in emails built from a trusted host |
| `security-audit-loan-reassign-lock-order.unit.php` | user row lock order when reassigning a loan |
| `security-decisions-circulation.unit.php` | self-dealing guard and fine waiver when moving overdue due dates |
| `self-circulation-555.spec.js` | Staff lending to themselves allowed only through the roles-page option |
| `settings-pr-independent-25.unit.php` | 25 loan-settings scenarios: closures, due dates, fines, renewals, reservations, capacity |
| `stack-090-integration.spec.js` | patron types, closures, fines and debt block across web, mobile API and NCIP |
| `stack-090-settings-flexibility.unit.php` | module switches, closures, fines, patron types, retention, MARC import and upgrades |
| `stack-090-zero-config.spec.js` | loan due dates, renewals, fines and debts with no circulation rules configured |
| `statistics-090.spec.js` | statistics on loans, visitors, stocktake outcomes, patron types and fines |
| `stocktake-classification.unit.php` | stocktake scan classification, session filters and uploaded code lists |
| `stocktake-pdf.unit.php` | stocktake PDF report sections and rows |
| `stocktake-snapshot.unit.php` | stocktake snapshot, scan buckets, closing and frozen report |
| `swal-loans-reservations.spec.js` | loan approval, pickup, reservation and patron review dialogs |

### `fixture-unused` (69)

fixture, helper, seed or config used only by dropped areas.

| file | what it tests |
|---|---|
| `fixtures/archive-test-audio.wav` | Audio upload sample for the dropped archives plugin |
| `fixtures/archive-test-cover.jpg` | Cover upload sample for the dropped archives plugin |
| `fixtures/archive-test.pdf` | PDF upload sample for the dropped archives plugin |
| `fixtures/htaccess-history/0.1.1.htaccess` | Historical Apache .htaccess of release 0.1.1 for web upgrade tests |
| `fixtures/htaccess-history/0.1.7.htaccess` | Historical Apache .htaccess of release 0.1.7 for web upgrade tests |
| `fixtures/htaccess-history/0.4.5.htaccess` | Historical Apache .htaccess of release 0.4.5 for web upgrade tests |
| `fixtures/htaccess-history/0.4.8.htaccess` | Historical Apache .htaccess of release 0.4.8 for web upgrade tests |
| `fixtures/htaccess-history/0.4.9.1.htaccess` | Historical Apache .htaccess of release 0.4.9.1 for web upgrade tests |
| `fixtures/htaccess-history/0.7.13.htaccess` | Historical Apache .htaccess of release 0.7.13 for web upgrade tests |
| `fixtures/htaccess-history/0.7.18.htaccess` | Historical Apache .htaccess of release 0.7.18 for web upgrade tests |
| `fixtures/htaccess-history/0.7.21.htaccess` | Historical Apache .htaccess of release 0.7.21 for web upgrade tests |
| `fixtures/htaccess-history/0.7.31.htaccess` | Historical Apache .htaccess of release 0.7.31 for web upgrade tests |
| `fixtures/htaccess-history/0.7.59.htaccess` | Historical Apache .htaccess of release 0.7.59 for web upgrade tests |
| `fixtures/htaccess-history/0.7.71-rc.1.htaccess` | Historical Apache .htaccess of release 0.7.71-rc.1 for web upgrade tests |
| `fixtures/htaccess-history/0.7.71.htaccess` | Historical Apache .htaccess of release 0.7.71 for web upgrade tests |
| `fixtures/htaccess-history/0.8.6-rc.1.htaccess` | Historical Apache .htaccess of release 0.8.6-rc.1 for web upgrade tests |
| `fixtures/marc/malformed.mrc` | Malformed ISO 2709 records for the dropped MARC file import |
| `fixtures/marc/marc21-marc8.mrc` | MARC-8 encoded ISO 2709 records for the dropped MARC file import |
| `fixtures/marc/marc21-utf8.mrc` | UTF-8 MARC21 ISO 2709 records for the dropped MARC file import |
| `fixtures/marc/oai-golden/minimal.marcxml.xml` | Golden minimal marcxml output of the dropped OAI-PMH server |
| `fixtures/marc/oai-golden/minimal.unimarc.mrc` | Golden minimal unimarc output of the dropped OAI-PMH server |
| `fixtures/marc/oai-golden/minimal.unimarc.xml` | Golden minimal unimarc output of the dropped OAI-PMH server |
| `fixtures/marc/oai-golden/monograph.marcxml.xml` | Golden monograph marcxml output of the dropped OAI-PMH server |
| `fixtures/marc/oai-golden/monograph.unimarc.mrc` | Golden monograph unimarc output of the dropped OAI-PMH server |
| `fixtures/marc/oai-golden/monograph.unimarc.xml` | Golden monograph unimarc output of the dropped OAI-PMH server |
| `fixtures/marc/oai-golden/serial.marcxml.xml` | Golden serial marcxml output of the dropped OAI-PMH server |
| `fixtures/marc/oai-golden/serial.unimarc.mrc` | Golden serial unimarc output of the dropped OAI-PMH server |
| `fixtures/marc/oai-golden/serial.unimarc.xml` | Golden serial unimarc output of the dropped OAI-PMH server |
| `fixtures/marc/unimarc-utf8.mrc` | UNIMARC ISO 2709 records for the dropped MARC file import |
| `fixtures/photo-exif-orientation-6.jpg` | EXIF-rotated photo used only by the patron photo upload test |
| `fixtures/upgrades/README.md` | Notes on the historical MySQL schema used by upgrade tests |
| `fixtures/upgrades/schema-0.8.9.sql` | MySQL schema of 0.8.9 used only by migration upgrade tests |
| `hardening-sandbox-dotenv-fallback.unit.php` | Tests the PHP test-sandbox helper keeps DB_NAME guard when .env is malformed |
| `helpers/app-date.js` | Helper returning PHP app-timezone date, used only by circulation specs |
| `helpers/bookclub-controller-stubs.php` | In-memory doubles for Book Club controller authorization tests |
| `helpers/calendar-loan-snapshot.js` | Snapshots and restores loans moved by library calendar saves |
| `helpers/circulation-fixtures.js` | Patron, patron-type and circulation-policy fixtures for loan specs |
| `helpers/desiderata-fixture.php` | Seeds patron acquisition requests and home content for desiderata plugin specs |
| `helpers/feature-toggles.js` | Toggles optional 0.9.0 library modules in settings for dropped-module specs |
| `helpers/flows-d1-bootstrap.php` | Shared PHP session/MySQL bootstrap for authentication and user-management suites |
| `helpers/flows-d4-harness.php` | Slim/Apache/MySQL harness for public frontend, patron area, CMS suites |
| `helpers/flows-review-d3.php` | PHP mysqli bootstrap with check counter and cleanup stack; no input data |
| `helpers/flush-cache.js` | Flushes the public page cache after direct database writes |
| `helpers/hardening-sandbox-db.php` | Disposable MySQL sandbox and user seeding for security-hardening tests |
| `helpers/loan-lab.js` | Bench for loans, reservations and closures-calendar E2E suites |
| `helpers/marc-e2e.js` | Helpers for MARC bulk import/export and copy-cataloguing specs |
| `helpers/marc-inspect.php` | Dumps exported MARC files as JSON for MARC export specs |
| `helpers/minor-features-090.js` | Helpers for visitor log, catalogue cards, suppliers and PDF checks |
| `helpers/mobile-api-fixtures.js` | Fixtures and plugin activation for Mobile API suites |
| `helpers/oai-metadata-fault.php` | Failure injection for the OAI-PMH metadata writer |
| `helpers/plugin-activation.js` | Activates bundled plugins through the admin endpoint |
| `helpers/plugin-schema-source.php` | Extracts CREATE TABLE names from plugin PHP sources |
| `helpers/plugin-zip-update-bootstrap.php` | Fresh PHP process for plugin ZIP update lifecycle test |
| `helpers/rate-limit-reset.js` | Clears file-based rate limiter state between E2E steps |
| `helpers/security-audit-fake-db.php` | Fake mysqli double for authorization guard tests |
| `helpers/server-files.js` | Reads and writes web-server-owned files through sudo in CI |
| `helpers/settings-navigation.js` | Navigates the PHP admin settings sections |
| `helpers/source-expectations.js` | Parses schema.sql and plugin lists for schema and plugin integrity specs |
| `playwright.ci.config.js` | Playwright CI reporter and retry config for the PHP app |
| `playwright.config.js` | Playwright base config pointing at the Apache instance |
| `playwright.cross-browser.config.js` | Playwright config running only the public accessibility spec on three browsers |
| `seed-catalog.spec.js` | opt-in seeder of live-scraped records, mostly Discogs barcodes; asserts no behaviour |
| `seeds/archives-feature-20.sql` | seed rows for the dropped archives plugin |
| `seeds/archives-unit-files.sql` | seed of archival unit documents for the dropped archives plugin |
| `seeds/authors-with-viaf.sql` | seed of 50 authors with VIAF/ISNI data for the dropped viaf-authority plugin |
| `seeds/discogs-catno-documents.json` | catalogue-number music documents for the dropped discogs/musicbrainz plugins |
| `seeds/discogs-catno-identifiers.json` | catalogue-number identifier cases for the dropped discogs/musicbrainz plugins |
| `seeds/ncip-partners.sql` | NCIP partner libraries seed for the dropped NCIP server |
| `seeds/oai-conformance-set.sql` | OAI-PMH conformance seed (active and deleted books) for the dropped server |

### `multi-user-auth` (55)

users, roles, login, sessions, CSRF, rate limiting, security headers and logs.

| file | what it tests |
|---|---|
| `activity-feed-374.spec.js` | Operator audit timeline on book page and dashboard, hidden from patrons |
| `activity-feed-374.unit.php` | Operator audit log storage, diffs, operator and type filters over log_modifiche |
| `auth-credential-lifetime.unit.php` | Invitation tokens, password reset, device revocation and session lifetime |
| `calendar-permission.unit.php` | Role permissions for the closures calendar and link rotation |
| `content-security-policy.spec.js` | CSP response headers and violations on public and admin pages |
| `content-security-policy.unit.php` | CSP nonce generation and header directives of the web app |
| `credential-revoke-atomicity.unit.php` | Password change and session/token revocation in one transaction |
| `csrf-token.unit.php` | CSRF token format, validation and regeneration |
| `custom-roles-480.unit.php` | Custom roles, permission boundaries and privilege escalation |
| `feature-toggle-user-import.spec.js` | Module switch for the CSV import of patron accounts |
| `flows-d1-login-account-limit.unit.php` | per-account and address login attempt limit with alert email |
| `flows-d1-middleware.unit.php` | auth, CSRF, permission and rate-limit middleware response shapes |
| `flows-d1-profile-auth-flows.unit.php` | reader profile, email verification, password reset and registration messages |
| `flows-d1-routes-http.unit.php` | logout GET redirect and auth-before-CSRF order on reservation route |
| `flows-d1-sessions-credentials.unit.php` | session revocation, suspended-account credentials, last administrator guard, last access |
| `flows-d1-users-admin.unit.php` | backend user management: staff edit rights, approval box, password and email rules |
| `force-https-redirect.unit.php` | Force-HTTPS bootstrap redirect to a trusted host, web server security only |
| `installation-locale-users-238.unit.php` | Per-user locale inheritance across registration, login, profile and admin users |
| `issue-255-registration.spec.js` | Configurable user registration fields and custom profile fields |
| `ledger-permission.unit.php` | Role permissions for patron ledger payment and waiver routes |
| `login-account-key-collation.unit.php` | Per-account login rate-limit key follows the e-mail column collation |
| `login-validate-channel.unit.php` | login.validate hook receives channel for web, mobile, NCIP and OAI logins |
| `one-time-form-token.unit.php` | Session-bound one-time form tokens against replayed submissions |
| `password-limit-bytes-message.unit.php` | Password 72-byte limit and its wording in every locale |
| `referer-guard.unit.php` | open-redirect guard deriving local path from HTTP Referer header |
| `registration-field-visibility.unit.php` | visibility switches for gender and tax code registration fields |
| `registration-fields-255.unit.php` | custom user registration fields definitions, validation and storage |
| `registration-hidden-fields.spec.js` | hiding gender and tax code across registration, profile and mobile API |
| `registration-no-enumeration.unit.php` | Web registration reveals nothing about existing members in answer or timing |
| `registration-notice-suspended-account.unit.php` | Re-registration never mints verification links for suspended or deleted accounts |
| `remember-me-session-registry.unit.php` | notes joining concurrent remember-me sign-ins into one session |
| `remember-me.spec.js` | remember-me checkbox, cookie and user_sessions rows |
| `role-boundaries-480.unit.php` | limits of custom staff roles on settings, accounts and routes |
| `role-presets-480.unit.php` | translated labels and descriptions of preset staff roles |
| `security-audit-permissions-decoded-path.unit.php` | permission gate evaluated on percent-decoded request paths |
| `security-audit-ratelimiter-state.unit.php` | rate limiter state files owned by the install |
| `security-audit-safe-redirect.unit.php` | open-redirect sanitising for login, language and loan-desk redirects |
| `security-audit-translation-override-xss.unit.php` | staff-uploaded translation overrides: admin check and filter; no overrides in desktop |
| `security-audit-unbound-session-pin.unit.php` | sessions pinned to password hash and ended on password reset |
| `security-audit-users-password-change.unit.php` | admin password change revoking sessions and tokens |
| `security-audit-users-reactivation.unit.php` | who may reactivate suspended accounts |
| `security-decisions-csp.unit.php` | CSP nonce handling on template scripts and shared cached pages |
| `security-decisions-web.unit.php` | private mode failing closed, HSTS and database statement timeout |
| `security-hardening-web-core.unit.php` | login CSRF cookie names, password reset, remember-me and public API hardening |
| `security-scan-findings.unit.php` | trusted proxy client IP resolution, private-mode feeds, installer SMTP encryption |
| `self-circulation-555.unit.php` | loans.self capability, SelfDealingGuard and role permission storage |
| `session-role-freshness.unit.php` | middleware rereads current role and account state from the database |
| `sessionless-anonymous-387.unit.php` | sessionless anonymous requests, lazy CSRF tokens, private mode gating |
| `stocktake-permission.unit.php` | inventory.manage capability and role presets for stocktake pages |
| `swal-users.spec.js` | user activation, deletion and export dialogs |
| `unique-violation.unit.php` | mapping MySQL duplicate-key errors to user registration fields |
| `user-delete-outcome.spec.js` | Admin reader-delete dialog reports deleted, suspended or refused correctly |
| `user-delete-restrict-history.unit.php` | Deleting readers referenced by reservations, feedback or donations suspends them |
| `users-last-admin-stale-read.unit.php` | Last-administrator guard decides on the locked row, not stale read |
| `users-list-edit-link.unit.php` | Users list edit link matches the server-side role edit rule |

### `mobile-api` (50)

mobile API plugin and Android app.

| file | what it tests |
|---|---|
| `exact-search-apis-501.unit.php` | Quoted search parameters of the mobile API and the public REST API |
| `exact-search-mobile-collections-501.unit.php` | Quoted search in mobile API archive and desiderata collections |
| `mobile-api-archives-validator.unit.php` | mobile staff API validator reusing the Archives plugin form rules |
| `mobile-api-behaviors.spec.js` | mobile API health, token login, catalog JSON, availability, loans and reservations |
| `mobile-api-bookclub-fixes.spec.js` | mobile API app-access gate, book-club polls and ISO timestamps |
| `mobile-api-calendar.spec.js` | Personal loans ICS feed tokens, rotation and revocation via Mobile API |
| `mobile-api-calendar.unit.php` | Calendar-token table self-heal and RFC 5545 loan feed of the mobile plugin |
| `mobile-api-circulation.spec.js` | Staff circulation desk endpoints: loans, reservations, queue, pickup, recalls, role guards |
| `mobile-api-circulation.unit.php` | Mapping of loan controller error codes to Mobile API outcomes |
| `mobile-api-created-ids-090.unit.php` | Create endpoints return inserted ids for closures, patron types and similar |
| `mobile-api-delegation.unit.php` | PHP session isolation when the API delegates to web controllers |
| `mobile-api-https-enforce.unit.php` | Mobile API HTTPS enforcement, loopback exemption and forwarded-proto headers |
| `mobile-api-ics-exceptions-schema.unit.php` | Mobile API ICS closure import answers 409 schema_not_ready before update |
| `mobile-api-idempotency.spec.js` | Two calls per API endpoint: ETag/304 and idempotency manifest coverage |
| `mobile-api-import-recovery-090.unit.php` | Fault injection on MARC import and patron upload job checkpoints |
| `mobile-api-locale.unit.php` | Accept-Language negotiation in the mobile API locale middleware |
| `mobile-api-login-account-limit.unit.php` | Mobile API login failure limits, shared counter and holder alert mail |
| `mobile-api-patron-consultation-090.unit.php` | Patron type in /me and consultation-only flag on staff copies |
| `mobile-api-patron-loans-referer-archived.unit.php` | Mobile API patron pending loans on archived titles and Referer-derived outcome |
| `mobile-api-patron-type-lock-090.unit.php` | Row locking when staff change a patron type through the API |
| `mobile-api-proxy-trust.unit.php` | Trusted reverse proxy matching for the API HTTPS check |
| `mobile-api-register-parity.unit.php` | Mobile API signup parity: card expiry, consent log, no member enumeration |
| `mobile-api-review-regressions-090.unit.php` | API regressions on suppliers, loan rules, ledger, feature switches, patron imports, stocktake |
| `mobile-api-staff-090-cataloguing.spec.js` | Staff API for suppliers, RDA fields, catalogue cards, MARC import and export |
| `mobile-api-staff-090-cataloguing.unit.php` | Payload mappers for suppliers, RDA, MARC jobs and copy cataloguing |
| `mobile-api-staff-090-desk.spec.js` | Visitor log, library statistics and patron CSV import endpoints |
| `mobile-api-staff-090-desk.unit.php` | Attendance payloads and patron import job mapping |
| `mobile-api-staff-090-patrons.spec.js` | Patron types, card renewal, patron photos and fines ledger endpoints |
| `mobile-api-staff-090-patrons.unit.php` | Ledger request keys and error mapping for the staff API |
| `mobile-api-staff-090-settings.spec.js` | Library settings API: modules, loan rules matrix, closures calendar |
| `mobile-api-staff-090-settings.unit.php` | Money conversion and form field maps of the settings API |
| `mobile-api-staff-090-stocktake.spec.js` | Inventory stocktake sessions and scanning through the staff API |
| `mobile-api-staff-090-stocktake.unit.php` | Stocktake vocabulary mapping between API codes and stored values |
| `mobile-api-staff-delete-race.unit.php` | Mobile API staff title delete racing a concurrent reservation, MySQL row locks |
| `mobile-api-staff-loan-mutation-late-fine.unit.php` | Late fine block in staff loan write responses |
| `mobile-api-staff-plugins.spec.js` | Staff API for the desiderata and archives plugins |
| `mobile-api-staff-tables.unit.php` | Mobile plugin tables, staff idempotency store and import job store |
| `mobile-api-staff-tier2.spec.js` | Staff API for periodicals, book club, FRBR and digital library plugins |
| `mobile-api-sync.spec.js` | Offline catalogue delta feed with watermark, tombstones and cursor paging |
| `mobile-due-push-alignment.unit.php` | Source checks on due-date parity and hourly mobile push dispatch |
| `mobile-pickup-deadline.unit.php` | Pickup deadline shown in /me/loans, moved to branch open days |
| `mobile-push-closed-due-date.unit.php` | Overdue push respects branch closed days |
| `mobile-push-instance-locale.unit.php` | Push notification texts use the instance locale, not the administrator session |
| `mobile-staff-reservation-dates.unit.php` | Mobile API staff reservation date pairs and self-dealing cancel refusal |
| `mobile-webpush-encryption.unit.php` | RFC 8291 Web Push message encryption vectors |
| `private-mode-mobile-api.unit.php` | private-mode middleware delegating /api/v1 to mobile bearer authentication |
| `security-audit-mobile-search-cap.unit.php` | query length and word cap of mobile catalogue search endpoint |
| `security-audit-staff-copy-borrower.unit.php` | borrower name redaction in mobile staff copy endpoint |
| `swagger-docs-static.spec.js` | static check of mobile API Swagger docs links |
| `swagger-docs.spec.js` | self-hosted Swagger UI and OpenAPI document of the mobile API |

### `mysql-migration` (45)

MySQL/MariaDB schema, migrations, triggers, schema repair, mysqli transactions.

| file | what it tests |
|---|---|
| `catalog-materialization.unit.php` | Source checks of MySQL catalogue snapshot, cache generation and sentinel locking |
| `flows-d1-auth-migration.unit.php` | SQL migration revokes sessions and tokens of suspended user accounts |
| `flows-d3-migration-genre-equals-subgenre.unit.php` | SQL migration fragment clearing sub-genre equal to genre on old rows |
| `flows-d5-platform-migration.unit.php` | SQL migration for email.type setting and German default texts |
| `language-default-atomicity.unit.php` | Single default row in the MySQL languages table after create/update |
| `migration-0.7.25.unit.php` | migrate_0.7.25-rc.1: tipo_acquisizione ENUM to VARCHAR, non_disponibile enum value, idempotency |
| `migration-0.7.26.unit.php` | migrate_0.7.26: seeds email templates and max loan duration setting |
| `migration-0.7.37-rc.1.unit.php` | migrate_0.7.37-rc.1: custom registration field tables and their validation contract |
| `migration-0.7.41.unit.php` | migrate_0.7.41: registers da_DK row in the languages table |
| `migration-0.7.42.unit.php` | migrate_0.7.42: bumps da_DK translation key count in languages table |
| `migration-0.7.46.unit.php` | migrate_0.7.46: auto-approve loan requests setting seeded with default off |
| `migration-0.7.53-rc.1.unit.php` | migrate_0.7.53-rc.1: composite MySQL indexes for newest-first sorts, guarded idempotency |
| `migration-0.7.61-rc.1.unit.php` | migrate_0.7.61-rc.1: legacy counter-only books get backfilled copy rows and loan bindings |
| `migration-0.7.62-rc.1.unit.php` | migrate_0.7.62-rc.1: loan recall tracking columns and updater wiring |
| `migration-0.7.63-rc.1.unit.php` | migrate_0.7.63-rc.1: legacy ready-pickup repair under overlap triggers |
| `migration-0.7.64.unit.php` | migrate_0.7.64-rc.1: pickup notification claim/retry columns on loans |
| `migration-0.7.65-rc.1.unit.php` | NULL pickup-deadline backfill on upgrade and Updater trigger ordering |
| `migration-0.7.73-rc.1.unit.php` | migrate_0.7.73-rc.1: audit rows survive operator deletion through SET NULL foreign key |
| `migration-0.7.74.unit.php` | migrate_0.7.74: loan and reservation activity-history backfill |
| `migration-0.7.76.unit.php` | migrate_0.7.76: copy id enrichment of backfilled loan events |
| `migration-0.7.80.unit.php` | migrate_0.7.80: email outbox table and reservation queue position repair |
| `migration-0.7.84.unit.php` | wrapper running the emeroteca plugin schema upgrade and migration test |
| `migration-0.7.86.unit.php` | migrate_0.7.86: plugin_data unique key and duplicate row collapse |
| `migration-0.7.88.unit.php` | migrate_0.7.88: GND authority id column on authors, uniqueness and URL normalisation |
| `migration-0.7.89.unit.php` | migrate_0.7.89: adds luogo_pubblicazione column to old libri schema, idempotent |
| `migration-0.8.6-rc.1-accounts.unit.php` | migrate_0.8.6-rc.1: roles migration leaves every existing user account unchanged |
| `migration-0.8.6-rc.1.unit.php` | migrate_0.8.6-rc.1: roles table, permission assignment and foreign key behaviour |
| `migration-0.8.9.unit.php` | migrate_0.8.9: pickup reminder column on loans, idempotent rerun |
| `migration-0.9.0-circulation-policy.unit.php` | migrate_0.9.0-rc.1: patron types and circulation policy tables on old schema |
| `migration-0.9.0-closures-calendar.unit.php` | migrate_0.9.0-rc.1: library closures calendar table and branch foreign key |
| `migration-0.9.0-custom-holidays.unit.php` | migrate_0.9.0-rc.1: custom holidays table, defaults and branch cascade |
| `migration-0.9.0-feature-toggles.unit.php` | migrate_0.9.0-rc.1: optional module toggles seeded from existing usage |
| `migration-0.9.0-fines-ledger.unit.php` | migrate_0.9.0-rc.1: patron ledger table and legacy penalty backfill |
| `migration-0.9.0-holiday-presets.unit.php` | migrate_0.9.0-rc.1: holiday preset columns on closures calendar, rows kept |
| `migration-0.9.0-marc.unit.php` | migrate_0.9.0-rc.1: import_logs enum gains marc without losing values |
| `migration-0.9.0-minor-features.unit.php` | migrate_0.9.0-rc.1: attendance, suppliers and RDA override columns on old schema |
| `migration-0.9.0-patron-import.unit.php` | migrate_0.9.0-rc.1: import_logs enum gains users for patron import |
| `migration-0.9.0-rc.1.unit.php` | dispatcher running every section test of migrate_0.9.0-rc.1.sql |
| `migration-0.9.0-stocktake.unit.php` | migrate_0.9.0-rc.1: stocktake session, expected and scan tables |
| `migration-0.9.0.unit.php` | migrate_0.9.0: warning_sent_for column on loans, idempotent rerun |
| `migration-0.9.6-film.unit.php` | migrate_0.9.6: five film columns match schema.sql, rows kept, idempotent |
| `migration-0.9.6.unit.php` | migrate_0.9.6: public API keys hashed, legacy key conversion and rollback |
| `migration-0.9.7-beta.2.unit.php` | Runs migrate_0.9.7-beta.2.sql adding calendario_chiusure.eccezioni_annuali, idempotently |
| `schema-integrity.spec.js` | MySQL schema parity after install or upgrade |
| `schema-repair-091.unit.php` | SchemaRepair recreating missing MySQL tables and columns |

### `protocol-server` (40)

inbound interoperability servers and formats: SRU/Z39.50 server, OAI-PMH, NCIP, OpenURL, ResourceSync, BIBFRAME, MARC export, catalogue cards.

| file | what it tests |
|---|---|
| `bibframe-linked-data.spec.js` | BIBFRAME JSON-LD, Turtle and RDF/XML book endpoints |
| `bibframe-persistent-uri.spec.js` | BIBFRAME persistent work/instance URIs with content negotiation |
| `catalogue-cards-090.spec.js` | ISBD catalogue card PDFs from book page and selection |
| `fair-signposting.spec.js` | FAIR Signposting Link headers and BIBFRAME links on public book pages |
| `feature-toggle-catalogue-cards.spec.js` | Module switch for ISBD catalogue card PDFs |
| `feature-toggle-marc.spec.js` | Module switch for MARC bulk import/export and copy cataloguing pages |
| `feature-toggle-rda-types.spec.js` | Module switch for RDA 336/337/338 overrides in form and MARC export |
| `flows-d5-oai-triggers-without-privilege.unit.php` | OAI-PMH server plugin activates on hosts refusing MySQL triggers |
| `flows-d5-z39-server-toggle.unit.php` | admin switch really turns the public SRU server endpoint on/off |
| `interop-00-activate-plugins.spec.js` | Preflight activation of linked-data and interop server plugins |
| `interop-document-coverage.spec.js` | OAI-PMH, MAG, UNIMARC, BIBFRAME, VIAF, OpenURL, ResourceSync, NCIP coverage |
| `interop-specific.spec.js` | Persistent endpoint checks for OAI, BIBFRAME, NCIP, VIAF, ResourceSync, SRU server |
| `interop-standards.spec.js` | Cross-protocol BIBFRAME, ResourceSync, OpenURL and NCIP server consistency |
| `mag-validation.spec.js` | MAG 2.0.1 metadata served by the OAI-PMH server plugin |
| `marc-bulk-export.spec.js` | bulk MARC21/MARCXML/UNIMARC export from book list and MARC re-import |
| `marc-oai-byte-identity.unit.php` | OAI-PMH server MARC serialisations byte-identical to golden files |
| `minor-features-090.unit.php` | RDA codes, ISBD catalogue cards PDF, suppliers, visitor log, statistics extension points |
| `ncip-admin-ui.spec.js` | NCIP partner management and transaction log pages |
| `ncip-circulation-coherence.unit.php` | NCIP renew, checkin, checkout parity with the loan desk |
| `ncip-due-date-and-header.unit.php` | NCIP date format and response header shape |
| `ncip-problemtype-classification.unit.php` | NCIP ProblemType mapping of permanent and temporary failures |
| `ncip-requestitem-failure-reasons.unit.php` | Source guard on NCIP RequestItem failure classification |
| `ncip-server.spec.js` | NCIP 2.0 server messages, authentication and tables |
| `ncip-web-parity-gates.unit.php` | NCIP request/checkout gates: capacity, separation of duties, catalogue-only mode |
| `oai-earliest-datestamp.unit.php` | OAI-PMH Identify earliestDatestamp covers live records and tombstones |
| `oai-identify-without-archives.unit.php` | OAI-PMH Identify when the archives table is missing |
| `oai-late-plugin-triggers.unit.php` | OAI-PMH deletion triggers installed for plugins enabled later |
| `oai-pmh-server.spec.js` | OAI-PMH verbs, metadata formats, deleted records and triggers |
| `openurl-resolver.spec.js` | OpenURL resolver redirects and COinS metadata |
| `rda-types-090.spec.js` | optional RDA content/media/carrier module feeding BIBFRAME output |
| `resource-sync.spec.js` | ResourceSync plugin endpoints and XML capability lists |
| `security-hardening-protocols.unit.php` | authentication hardening of NCIP, OAI-PMH, VIAF and mobile API |
| `sru-server-requests.unit.php` | Public SRU server request handling: recordSchema, private notes, 2.0 operations |
| `sru-unimarcxml.spec.js` | SRU server endpoint: explain, unimarcxml schema and SRU 1.2 conformance |
| `unimarc-export.spec.js` | UNIMARC XML and ISO 2709 download endpoints |
| `unimarc-standards.unit.php` | UNIMARC/MARCXML standards alignment of OAI-PMH and SRU server output |
| `viaf-reconcile.spec.js` | W3C Reconciliation API endpoint of the viaf-authority plugin |
| `z39-client-ip.unit.php` | client IP resolution behind proxies for the SRU server rate limiter |
| `z39-rate-limiter-window.unit.php` | Sliding-window request rate limiter of the inbound SRU server |
| `z39-reicat-authority-persistence.unit.php` | REICAT author authority panel persistence and apply-authority endpoint |

### `updater-release` (38)

updater, release packaging, version gates, web backup manager, CI scripts.

| file | what it tests |
|---|---|
| `backup-generated-columns.unit.php` | MySQL dump writer excluding generated columns so the dump imports |
| `backup-retention.unit.php` | Rotation and retention count of web app backups made before updates |
| `backup-rotation-origins.spec.js` | Web backup manager origins, rotation and legacy directory format in the UI |
| `ci-playwright-policy.json` | CI policy listing which Playwright specs run in which job |
| `digital-storage-permissions-upgrade.unit.php` | Updater fixPermissions keeps storage/digital group write bits after an upgrade |
| `digital-upgrade-480.spec.js` | Real upgrade from an old release moves Digital Library files |
| `emeroteca-412-upgrade.spec.js` | Real upgrade of the Emeroteca plugin through the admin updater |
| `flows-d5-update-admin-surface.unit.php` | admin update pages restricted to administrators and update outcome recorded |
| `flows-d5-updater-rollback-files.unit.php` | updater rollback restores every replaced file and survives copy failure |
| `maintenance-gate-paths.unit.php` | Maintenance-mode URL allow-list during web updates: login, update UI, assets |
| `maintenance-recovery-lockout.unit.php` | login and update routes reachable during updater maintenance mode; shutdown handlers |
| `manual-upgrade-settings-backfills.unit.php` | manual-upgrade.php runs the reCAPTCHA-secret and SRU-switch settings backfills |
| `manual-upgrade-space.unit.php` | standalone upgrade script disk-space probe and override flag |
| `npm-audit-filter.unit.php` | CI script filtering npm advisories by dated waivers |
| `packaged-file-heal-runtime.unit.php` | Healing of preserved .htaccess files after in-app upgrades |
| `recaptcha-secret-encryption-backfill.unit.php` | Upgrade backfill encrypting the stored reCAPTCHA secret, idempotent |
| `release-source-policy.test.sh` | CI script verifying the source commit of a release tag |
| `release-worktree.test.sh` | release packager run from a git worktree |
| `security-audit-manual-upgrade-throttle.unit.php` | login throttle state of the manual upgrade script |
| `security-audit-updater-admin-only.unit.php` | admin-only updater logs, backups and maintenance handlers |
| `source-expectations.unit.php` | release verification: table list parsed from schema.sql and bundled plugin list |
| `update-api-prerequisites.unit.php` | update endpoint answers when the updater cannot be built |
| `update-pending-package.unit.php` | pending update package identity and digest check before install |
| `update-proxy-drop-450.spec.js` | update page outcome after a proxy drops the install request |
| `update-space-destinations.unit.php` | updater free-space and quota checks per destination volume |
| `update-space-preflight.unit.php` | updater disk space estimate, write probe and copy failure diagnosis |
| `update-status-450.unit.php` | update lock, last attempt and outcome status endpoint |
| `updater-custom-locale.unit.php` | updater preserves user-installed locale files in orphan cleanup |
| `updater-fatal-json.unit.php` | fatal error during an update answers as JSON |
| `updater-hardening.unit.php` | updater supply-chain checks: token host, sha256 digests, verified patches |
| `updater-maintenance-cleanup.unit.php` | updater cleanup always lifts maintenance mode |
| `updater-preflight-writable.unit.php` | updater preflight for unwritable target files and directories |
| `updater-preserved-packaged-files.unit.php` | updater heals packaged .htaccess under preserved storage paths |
| `updater-rc-channel.unit.php` | updater prerelease channel selection and version comparison |
| `updater-strict-mysqli-ignorable-errors.unit.php` | Updater ignores duplicate-column/trigger errors under strict mysqli reporting |
| `updater-truncated-download.unit.php` | interrupted release package download reported as a download failure |
| `updater-two-step-450.spec.js` | two-request automatic update and its error messages |
| `zap-pii-filter.test.sh` | CI script filtering ZAP scan PII alerts by route and evidence |

### `public-site` (35)

public catalogue/OPAC, catalogue mode, patron reviews, contact form, cookies/GDPR, feeds, public API.

| file | what it tests |
|---|---|
| `book-citation-412.unit.php` | Cite dialog and RIS download of the public book page (Chicago, Harvard) |
| `catalog-filters-sidebar.spec.js` | Public catalogue sidebar width with very long publisher names |
| `catalog-list-view.spec.js` | Public catalogue list/grid view layout and card alignment |
| `catalog-pages-css.unit.php` | Duplicate declarations and focus rings in the public catalogue stylesheet |
| `catalog-subtitle-align-298.spec.js` | Row alignment of subtitles in public catalogue cards |
| `citation-styles-412.unit.php` | APA/Chicago/MLA/Harvard citations for the public book page Cite dialog; not in kept list |
| `contact-map-mount-scheme-case.unit.php` | contact page map script accepts case-insensitive https scheme after consent |
| `flows-d4-anonymous-query-params.unit.php` | anonymous catalogue/home query parameters never cause 500, unbounded lists or cache |
| `flows-d4-contact-page.unit.php` | contact page map consent, form rate limit, field lengths, client IP |
| `flows-d4-feed-and-cms-page.unit.php` | RSS feed cache headers and about CMS page language fallback/404 |
| `flows-d4-home-latest-route.unit.php` | public home load-more button calls the translated registered route |
| `flows-d4-patron-pages.unit.php` | patron wishlist page CSP response, dashboard greeting and translated page titles |
| `flows-d4-public-api-search.unit.php` | public API key book search: JSON shape, query count, rate limit |
| `flows-d4-recaptcha-secret-encryption.unit.php` | reCAPTCHA secret encrypted at rest and read by contact and donation forms |
| `frontend-partials.unit.php` | Markup of public page partials: breadcrumb, pagination, hero |
| `frontend-theme-a11y.unit.php` | Static CSS/markup accessibility checks of public theme and account views |
| `hot-dataset-cache-387.unit.php` | Caching and invalidation of public book, review and catalogue pages |
| `mobile-public-layout.spec.js` | Phone layout of the public site: menu, hero, filters, footer |
| `mobile-tabbar-cookie-banner.spec.js` | Cookie banner must not cover the public phone tab bar |
| `mobile-tabbar.spec.js` | Visibility and entries of the public site phone tab bar |
| `oxford-citations-412.unit.php` | Citation styles (Oxford) of the public book page cite dialog |
| `performance-stack-release-50.unit.php` | Sessionless routes, cached CSP, LiteSpeed edge cache and catalogue snapshots |
| `private-mode-prefix-bypass.unit.php` | Private-mode login wall allow-list must not expose public catalogue URLs |
| `private-mode.spec.js` | private mode redirects anonymous visitors of the public site to login |
| `publisher-page-by-id.unit.php` | public publisher route by numeric id and its registration order |
| `related-books-responsive-278.spec.js` | responsive layout of related-books strip on the public book page |
| `review-eligibility-in-ritardo.unit.php` | patron review eligibility while a loan is overdue |
| `search-suggestions-layer.spec.js` | stacking of search suggestions over the public home hero |
| `security-audit-private-mode-static-copies.unit.php` | static sitemap and calendar files removed in private mode |
| `security-decisions-crypto.unit.php` | public API key hashing and payload, encrypted SMTP settings |
| `session-fixes.spec.js` | CMS /chi-siamo slug, login rate limit, routing and public book page layout with goodlib badges |
| `settings-privacy-cookie-split.spec.js` | privacy page and cookie banner settings saved through two separate forms |
| `social-links.spec.js` | footer social links sanitising and rendering on the public site |
| `social-sharing.spec.js` | share buttons and Open Graph tags on public book pages |
| `swal-reviews.spec.js` | moderation dialogs for patron reviews: approve, reject, delete |

### `installer` (29)

web install wizard, .htaccess, Apache/LiteSpeed/container/PHP runtime.

| file | what it tests |
|---|---|
| `after-response.unit.php` | deferred work after HTTP response under FPM/mod_php, sessions and output buffers |
| `flows-d5-default-texts-german.unit.php` | installer German default texts for footer, contact, privacy and cookie banner |
| `flows-d5-installer-canonical-url.unit.php` | installer canonical URL detection from proxy and Host headers into .env |
| `flows-d5-installer-csrf.unit.php` | installer wizard steps require a session-bound CSRF token |
| `flows-d5-installer-inputs.unit.php` | installer stores raw text, uploads .htaccess and logo type/size limits |
| `flows-d5-installer-sql-import.unit.php` | installer schema import through mysql client and PDO statement splitter |
| `flows-d5-maintenance-config-fix.unit.php` | admin config fix writes only a plain http(s) URL into .env |
| `htaccess-heal-apache-480.test.sh` | Healing shipped .htaccess files on a real Apache |
| `htaccess-heal-history-480.unit.php` | Rewriting historical public/.htaccess private-upload rules on upgrade |
| `install-english-issue112.spec.js` | English web install wizard then first login shown in English |
| `installer-headless-cli-installed.unit.php` | Installer::isInstalled() under Docker headless CLI install |
| `installer-step6-smtp-password.unit.php` | Install wizard step 6 encrypts and stores the SMTP password |
| `installer-trigger-import.unit.php` | Installer MySQL trigger import warnings only when triggers are missing |
| `litespeed-edge-cache.unit.php` | LiteSpeed edge cache headers, CSP hashes, session policy and purges |
| `locale-override-layer.unit.php` | Docker re-seed-proof locale override files written by the web translation editor |
| `php-security-advisory.unit.php` | Dashboard warning when the server PHP version lacks security fixes |
| `querycache-apcu-backend.unit.php` | APCu backend of the PHP QueryCache: PHP runtime caching only |
| `querycache-backend-and-generation.unit.php` | PHP QueryCache backend selection, TTL and generation invalidation; no desktop equivalent |
| `security-audit-installer-cron-guard.unit.php` | cron suspended while the web installer is running |
| `security-audit-installer-env-reader.unit.php` | installer .env parsing and quoting consistent with phpdotenv |
| `security-audit-installer-force-gate.unit.php` | admin re-verification gate of installer force mode |
| `security-audit-installer-installed-predicate.unit.php` | installer decision whether the site is already installed |
| `security-audit-installer-step-walk.unit.php` | full request walk through web installer steps 0 to 7 |
| `security-audit-querycache-namespace.unit.php` | PHP APCu cache keys namespaced per install on shared hosts |
| `security-audit-root-htaccess-anchored.unit.php` | root .htaccess installer exemption and static calendar rules |
| `seed-idempotency.unit.php` | installer SQL seed of system_settings: ON DUPLICATE KEY upsert must not wipe admin values |
| `session-fixes.unit.php` | .htaccess self-heal, CMS slugs, goodlib badges, source guards on the login rate limit |
| `setup-permissions.test.sh` | server file-permission setup script: ownership, group and .env readers |
| `stale-csp-header.unit.php` | removal of an old Content-Security-Policy line from .htaccess |

### `cms-events` (23)

CMS pages, home content, events, public themes, SEO, sitemap.

| file | what it tests |
|---|---|
| `admin-custom-css-291.spec.js` | Admin-configured custom header CSS applied to admin pages, no such desktop setting |
| `catalog-header-cms.spec.js` | Public catalogue header title and subtitle edited per language in CMS |
| `catalog-header.unit.php` | Default per-language placeholders for the CMS catalogue header |
| `cms-admin.spec.js` | CMS homepage sections, content pages and events administration |
| `cms-page-image.spec.js` | Image upload and repair for public CMS pages |
| `cms-texts-editable.spec.js` | CMS homepage and header texts match what the public site shows |
| `custom-css-injection.spec.js` | Custom CSS setting of the public site: style breakout XSS in browser |
| `custom-css-injection.unit.php` | Sanitising the custom CSS of the public site against style breakout |
| `events-store-orphan-image.spec.js` | refused CMS event create/edit leaves no orphan uploaded image |
| `events-time-validation.unit.php` | CMS event time and date validated by value |
| `frontend-layout-variants.unit.php` | Public site theme and layout variants, checked over PHP views and CSS |
| `home-hero-covers-2026.spec.js` | CMS homepage hero cover fan and picked books settings |
| `issue-137-event-image-layout.spec.js` | Configurable featured image layout on public event pages |
| `maps-embed-validation.unit.php` | contact page map embed: accepted OSM/Google iframe URLs and sanitising |
| `pr-139-event-image-additional.spec.js` | Event image layout setting and orphan image cleanup |
| `public-style-defaults.spec.js` | default hero and card styles of the public site theme |
| `seo-audit.spec.js` | SEO of public pages: 404 noindex, canonical, JSON-LD, sitemap, llms.txt |
| `seo-feed.spec.js` | hreflang, RSS feed, sitemap, robots.txt and llms.txt of the public site |
| `seo-public-pages.unit.php` | weight and crawl hygiene of public pages, sitemap addresses, JS translation table |
| `seo-site-verification.spec.js` | search-engine verification meta tags pasted in settings reach public head |
| `site-verification-meta.unit.php` | parser of search-engine verification meta tags for the public head |
| `sitemap-cache-invalidation.unit.php` | published sitemap invalidated by plugin lifecycle changes |
| `sitemap-publish-race.unit.php` | race between sitemap publication and invalidation, revision counter and lock |

### `email` (20)

email, notifications, templates, outbox.

| file | what it tests |
|---|---|
| `email-failure-log-redaction.unit.php` | failed email log line redacts the recipient address |
| `email-layout.unit.php` | Branded HTML email layout and plain-text fallback for all templates |
| `email-notifications.spec.js` | All notification emails sent through Mailpit for registration and loans |
| `email-outbox-0780.unit.php` | Durable outbox and retry of circulation emails |
| `email-template-url-prefix-299.unit.php` | Email template placeholder URLs double-prefixed by the TinyMCE editor |
| `flows-d5-email-driver-mode.unit.php` | SMTP driver mode and encryption settings honoured by EmailService |
| `loan-archived-title-notifications.unit.php` | Loan expiry and return emails for soft-deleted titles |
| `loan-due-visibility-email.unit.php` | static guards on due-date warning email selection and visibility |
| `loan-overdue-staff-alert-durable.unit.php` | Staff overdue-loan e-mail sent once per overdue period, recorded on loan |
| `loan-overdue-staff-alert-unreachable-reader.unit.php` | Staff overdue alert is sent even when the reader e-mail fails |
| `loan-pickup-cancelled-softdelete.unit.php` | pickup-cancelled email still reaches borrower when book is soft-deleted |
| `mail-coherence-0781.unit.php` | loan email templates, locale seeds, missing-recipient guards and outbox rows |
| `mail-template-approval.spec.js` | edited pickup-ready mail template is the one sent on loan approval |
| `pickup-notification-retry.unit.php` | Retry of failed pickup-ready notifications |
| `pickup-reminder.unit.php` | Pickup deadline text and reminder emails sent once per deadline |
| `release-0.7.37-integration.spec.js` | email-test button and registration custom-field confirm in web settings page |
| `security-audit-approval-email-failure.unit.php` | account approval undone when the activation email cannot be sent |
| `security-audit-email-trusted-links.unit.php` | links in notification emails built only from trusted hosts |
| `security-audit-registration-verify-link.unit.php` | registration verification email link ignoring forged Host header |
| `settings-orphans-hardening.unit.php` | email template key/placeholder parity, cookie banner links and registration notifications |

### `sru-marc-client` (17)

generic SRU/MARC lookup client and MARC import (deferred, see PLAN.md section 4).

| file | what it tests |
|---|---|
| `bnf-sru-features.spec.js` | generic SRU/Z39.50/MARC client is not kept (only Open Library, Google Books, SBN JSON, custom API). Was: KEEP: scraping source settings offer a BnF preset that adds a server row with the right URL and UNIMARC default syntax; MARCXML and UNIMARC syntaxes selectable; |
| `copy-cataloging-limits.unit.php` | generic SRU/Z39.50/MARC client is not kept (only Open Library, Google Books, SBN JSON, custom API). Was: KEEP: default ports equal (https = :443, http = :80); results capped at 100, uncalled servers reported as limit reached, counts match list; disabled server not  |
| `danmarc2-dbc-preset.spec.js` | generic SRU/Z39.50/MARC client is not kept (only Open Library, Google Books, SBN JSON, custom API). Was: Source settings: syntax list offers danmarc2 and dbc-opensearch; adding the DBC preset fills protocol dbc-opensearch, ISBN index term.isbn and name DBC; after s |
| `fixtures/marc/marc21-collection.xml` | MARC record parsing/import is not kept. Was: MARC21 slim XML collection as parser input for the SRU client: ISBN 020, author 100, title 245 with trailing punctuation, publication 264, contributor 700 |
| `fixtures/sru/dbc-opensearch-9788702173062.xml` | generic SRU/Z39.50/MARC client is not kept (only Open Library, Google Books, SBN JSON, custom API). Was: Real DBC OpenSearch danMARC2 response (one audio edition): input for danMARC2 parsing and contributor roles by ISBN |
| `fixtures/sru/dbc-opensearch-9788702272451.xml` | generic SRU/Z39.50/MARC client is not kept (only Open Library, Google Books, SBN JSON, custom API). Was: Real DBC OpenSearch danMARC2 response with several hits/collections: input for picking the matching ISBN record and parsing roles |
| `fixtures/sru/k10plus-marcxml-9780140449136.xml` | generic SRU/Z39.50/MARC client is not kept (only Open Library, Google Books, SBN JSON, custom API). Was: Real K10plus SRU MARCXML response for 9780140449136: input for parsing ISBNs, title, publisher and contributor roles |
| `fixtures/sru/loc-marcxml-9780140449136.xml` | generic SRU/Z39.50/MARC client is not kept (only Open Library, Google Books, SBN JSON, custom API). Was: Real Library of Congress SRU MARCXML response for 9780140449136: input for parsing metadata, Dewey and contributor roles |
| `helpers/marc-fixtures.php` | MARC record parsing/import is not kept. Was: KEEP: hand-built MARC21/UNIMARC XML record builders reusable as SRU client response fixtures. DROP: ISO2709 .mrc files, MARC-8, malformed binary records and e2e |
| `marc-bulk-import.spec.js` | MARC record parsing/import is not kept. Was: KEEP as general import/dedup rules: skip leaves books alone, fill completes only empty fields, overwrite replaces; deleted book's cleared ISBN is not a duplicat |
| `marc-copy-cataloging.spec.js` | generic SRU/Z39.50/MARC client is not kept (only Open Library, Google Books, SBN JSON, custom API). Was: KEEP: SRU search by title, author and ISBN lists several records flagged as already owned; multi-select import creates books with authors, ISBN and cover; re-im |
| `marc-import-robustness.unit.php` | MARC record parsing/import is not kept. Was: KEEP: merge rules: fill writes only empty fields, overwrite keeps values the record leaves empty, never pair ISBN-10 and ISBN-13 of different works; media type  |
| `marc-library.unit.php` | MARC record parsing/import is not kept. Was: KEEP: MARCXML/SRU envelope reading, entities, broken XML error, flavour detection; MARC21/UNIMARC/danMARC2 mapping: title without ISBD marks, authors vs transla |
| `sru-roles-danmarc2.unit.php` | generic SRU/Z39.50/MARC client is not kept (only Open Library, Google Books, SBN JSON, custom API). Was: Fixtures fixtures/sru: roles from relator codes/terms (Uebers., trl, clr) and from the title statement; author wins over translator; LoC/K10plus McDuff is trans |
| `sru-search.unit.php` | generic SRU/Z39.50/MARC client is not kept (only Open Library, Google Books, SBN JSON, custom API). Was: CQL building (server indexes, quoting, escapes, ISBN digits, relations, DBC); MARC21/Dublin Core/danMARC2 records mapped in order with total and max; diagnostic |
| `sru-server-interop.unit.php` | generic SRU/Z39.50/MARC client is not kept (only Open Library, Google Books, SBN JSON, custom API). Was: KEEP: section C, the SRU client reads zs:-prefixed SRU 1.1/1.2 answers, unprefixed default-namespace answers and SRU 2.0 (OASIS namespace) answers; finds a reco |
| `stack-090-review-fixes.unit.php` | MARC record parsing/import is not kept. Was: KEEP: MARC21 names (1-4): X10 keeps $b/$e units, X11 $e is unit and $j relator, 111 with only number/date/place named by $a, no double period after an initial;  |

### `php-view-markup` (14)

asserts PHP view markup or source-code shape only.

| file | what it tests |
|---|---|
| `additional-css-no-style-tag.unit.php` | Tokenizes PHP views to check additional_css holds no style tag |
| `admin-mobile-author-publisher-cards.spec.js` | Card padding and cover fit of PHP author/publisher pages at phone width |
| `docblock-placement-536.unit.php` | Reflection check that PHP docblocks sit on the right symbols |
| `mobile-admin-090-layout.spec.js` | phone layout of dropped admin pages: attendance, calendar, stocktake, suppliers, patrons, fines |
| `no-deprecated-curl-close-php85.unit.php` | Token scan of PHP sources for deprecated curl_close calls |
| `performance-cache-regressions.unit.php` | Source checks on PHP query cache invalidation and public catalogue caching |
| `pk-actions-confirm-fallback.spec.js` | Confirm attribute fallback without SweetAlert in PHP view forms |
| `security-audit-translation-echo-contexts.unit.php` | scanner of PHP views for unescaped admin-editable translation echoes |
| `security-audit-views-date-escape.unit.php` | source check of date escaping in loan and dashboard PHP views |
| `security-hardening-docblocks.unit.php` | source-shape check that PHP methods keep their own docblocks |
| `unified-release-regression.spec.js` | source checks on SweetAlert wiring, event image layout and archives RiC plugin |
| `view-attribute-escaping.unit.php` | source scan for unescaped translations in PHP view attributes |
| `workspace-controls-2026.spec.js` | restyled staff pages: header fit, toggles, action styling, API key eye |
| `xss-copy-fields-encoding.unit.php` | PHP attribute encoding of copy fields; behaviour is covered by xss-copy-fields.spec.js |

### `per-copy-inventory` (8)

per-copy rows, inventory numbers, copy states and labels.

| file | what it tests |
|---|---|
| `copy-count-inventory.unit.php` | per-copy rows, inventory codes and copy states are not kept (a book has only a copy count). Was: Inventory codes: 1 copy = base-C1; 1->2 adds C2; 2->1 removes the last, keeps C1; 1->2 again refills C2 without duplicate error; down to 0 and back to C1+C2; al |
| `copy-holdings-426.unit.php` | per-copy rows, inventory codes and copy states are not kept (a book has only a copy count). Was: Single copy in maintenance: owned 1, out 1, total shown 1 (not 0) with note naming the reason; 6 copies with 3 out: note counts per reason (Perso 1, In restauro |
| `copy-management-scheda.spec.js` | per-copy rows, inventory codes and copy states are not kept (a book has only a copy count). Was: KEEP: copies section/empty state; add with auto or explicit inventory, atomic batch 1-100 with shared note and rollback; duplicate code (case/accent-insensitive |
| `desiderata-inventory-prefix-489.unit.php` | per-copy rows, inventory codes and copy states are not kept (a book has only a copy count). Was: KEEP: inventoryBase rule: book prefix used as base, trimmed, '0' is a valid prefix, null/empty/blank falls back to LIB-{id}, long prefix returned whole; copies  |
| `discussion-238-followup.unit.php` | per-copy rows, inventory codes and copy states are not kept (a book has only a copy count). Was: KEEP: copies sorted naturally by inventory number (C1, C2, C3, C10, C20); DROP: label PDF and size settings, camera scanner, language admin export, updater cust |
| `issue-426-maintenance-copies.spec.js` | per-copy rows, inventory codes and copy states are not kept (a book has only a copy count). Was: KEEP: only copy set to maintenance shows 0 / 1 (owned stays 1, lendable 0) with note "In manutenzione: 1", never 0 / 0; lending disabled; back to available rest |
| `release-0.8.7-changes.unit.php` | per-copy rows, inventory codes and copy states are not kept (a book has only a copy count). Was: KEEP: inventory number base is the book prefix when set, trimmed; empty, blank, missing or non-scalar prefix falls back to LIB-<id>; '0' and numeric prefixes ar |
| `xss-copy-fields.spec.js` | per-copy rows, inventory codes and copy states are not kept (a book has only a copy count). Was: A copy whose inventory number and note hold script/HTML payloads (quote breakout, img onerror) never executes when the book detail opens or when its edit and de |

## `tests/full-test.spec.js`, phase by phase

Source: `tests/full-test.spec.js, unchanged between 0.9.6 and 0.9.9` (4513 lines, 24 phases). Line numbers refer to that file.

How to read the tables:

- **PORT**: the behaviour survives in full. A test that only moves from a public page to the desktop book list or detail view is still PORT, and the row says so.
- **PARTIAL**: part of what the test asserts is dropped. The row says which part to carry over.
- **N/A**: nothing to port. The reason starts with the reason category.
- `<run>` is a unique suffix per test run. Column names are those of the PHP schema (`libri` = books, `copie` = copies, `autori` = authors, `editori` = publishers, `generi` = genres, `scaffali` = bookcases, `mensole` = shelves, `libri_autori` / `libri_editori` = links).
- Wording such as "add", "also assert" or "the source only checks" marks an assertion that the PHP test does not make and the port should.
- The PHP phases share state (the Phase 3 book is reused in 6, 13, 14 and 18). Desktop tests should seed their own data.
- Login, CSRF tokens, rate-limit resets and SweetAlert handling are setup noise in every phase and are not repeated below.

Scope note: citations and RIS export are not in the desktop scope. Tests 24.10 to 24.24 are classed N/A because they exercise the public book page. If the desktop app gains a "cite this book" or RIS export feature, 24.10 to 24.13, 24.16 to 24.22 and 24.24 become Rust tests.

### Phase 1 — Installation (Italian) (lines 379-499)

Entirely N/A: the desktop app has no install wizard; the SQLite file is created on first launch.

| line | test title | class | target | what to carry over / reason |
|---|---|---|---|---|
| 404 | 1.1 Step 0: Select Italian language | N/A | - | `installer`: wizard language radio `it_IT` leads to step 1. |
| 411 | 1.2 Step 1: Verify requirements | N/A | - | `installer`: server requirements list has no `li.not-met`. |
| 418 | 1.3 Step 2: Configure DB and test connection | N/A | - | `installer`: MySQL host/user/password/socket form and connection test. |
| 445 | 1.4 Step 3: Wait for DB schema import | N/A | - | `installer`: waits for the MySQL schema import (step 3 to 4). |
| 452 | 1.5 Step 4: Create admin user | N/A | - | `installer`: creates the web admin account. |
| 464 | 1.6 Step 5: Set app name | N/A | - | `installer`: sets the site name in the wizard. |
| 471 | 1.7 Step 6: Configure email | N/A | - | `installer`: chooses the mail driver and sender in the wizard. |
| 480 | 1.8 Step 7: Verify completion and go to app | N/A | - | `installer`: completion page, emeroteca plugin registered but inactive, link to the app. |

### Phase 2 — Login and Dashboard (lines 504-579)

Login is dropped; the dashboard and navigation smoke tests are kept.

| line | test title | class | target | what to carry over / reason |
|---|---|---|---|---|
| 520 | 2.1 Admin login | N/A | - | `multi-user-auth`: email/password form at `/accedi` redirects to the admin area. |
| 538 | 2.2 Dashboard loads with content | PORT | e2e | Open the dashboard. No uncaught page error (ignore only `ResizeObserver` and `Non-Error` noise). A link or button to the book list is visible. The "Totale libri presenti" card shows digits only (`/^\d+$/`), never blank. No database-failure banner is shown. Seed a known number of books and assert that exact number: one broken statistics query once blanked every card while the links still rendered. |
| 570 | 2.3 Sidebar navigation works | PORT | e2e | From the sidebar open Books, Authors and Genres in turn; each view shows its heading, card or table. Click the entries rather than loading URLs as the source does. |

### Phase 3 — Manual Book Creation (lines 584-800)

Fully portable: this is the core manual cataloguing flow. The five tests share one form instance (3.2 to 3.5 are one continuous flow), so they are best merged into one or two e2e tests.

| line | test title | class | target | what to carry over / reason |
|---|---|---|---|---|
| 607 | 3.1 Navigate to create book form | PORT | e2e | "New book" opens an empty form with a visible title field (`titolo`). |
| 614 | 3.2 Fill basic fields | PORT | e2e | Fill `titolo` = `E2E Manual Book <run>`; `sottotitolo` = `Undertitel: Ærø & Ødegård — "Spëcîal" Chars` (regression #53); `edizione` = `Prima edizione`; `anno_pubblicazione` = `2024`; `lingua` = `Italiano`; ISBN left empty. The title input holds the typed value. Add a stronger check after saving: the subtitle is stored byte for byte. |
| 652 | 3.3 Fill people and classification | PORT | e2e | Author multi-select: type `Author <run>`, press Enter, and one selected entry appears (new name, or the existing author if already present). Publisher multi-select: same with `Publisher <run>`. Genre cascade: root select has options; choosing a root enables level 2; choosing level 2 enables level 3 only if children exist, otherwise it stays disabled. Seed a full 3-level branch so that level 3 is always exercised. |
| 732 | 3.4 Fill content and physical details | PORT | e2e | `descrizione` = `<p>E2E test book description with <strong>formatting</strong>.</p>` (rich text, regression #44); `parole_chiave` = `e2e, test, playwright`; `numero_pagine` = `350`; `copie_totali` = `2`; `collana` autocomplete: type the new name `TestSeries_<run>`, pick the "create" suggestion, field value becomes that name (#179); `note_varie` = `E2E test notes <run>`. |
| 791 | 3.5 Save and verify book created | PORT | e2e | Submit: the app leaves the form and exactly one non-deleted `libri` row has the title. The source checks only that the row exists; also assert every value from 3.2 to 3.4, 2 rows in `copie`, one `libri_autori` row, one linked publisher, and the genre ids. |

### Phase 4 — ISBN Scraping (lines 805-880)

Fully portable against a stubbed metadata source, never against live catalogues.

| line | test title | class | target | what to carry over / reason |
|---|---|---|---|---|
| 822 | 4.1 Enter ISBN and attempt import | PORT | e2e | On the new-book form enter ISBN `9780140328721` and click import; `titolo` becomes `Fantastic Mr. Fox`. Stub payload: authors `Roald Dahl`, publisher `Puffin Books`, year `2007`, `tipo_media` `libro`, format `cartaceo`, isbn13 = the ISBN, plus a cover image. |
| 841 | 4.2 Verify populated fields (if scraping succeeded) | PORT | e2e | After the import the form is intact and populated. The source only checks that the form is visible; assert author chip `Roald Dahl`, publisher `Puffin Books`, year `2007`, ISBN-13 `9780140328721`. |
| 849 | 4.3 Save scraped book | PORT | e2e | Save the imported book (choose a root genre if none is set): the form closes and a `libri` row exists whose title contains `Fantastic Mr. Fox`. Also port the helper path as its own case: saving the same ISBN again shows the "Libro Già Esistente" duplicate dialog; Cancel stays on the form and creates no second row. |

### Phase 5 — Premium scraper plugin (lines 885-1107)

Plugin activation is dropped; the two import and save tests are kept as a second lookup fixture.

| line | test title | class | target | what to carry over / reason |
|---|---|---|---|---|
| 902 | 5.1 Navigate to plugins page | N/A | - | `plugin-dropped`: the plugins admin page renders. |
| 908 | 5.2 Activate scraping-pro (if available) | N/A | - | `plugin-dropped`: registers and activates the scraping-pro plugin. Desktop scraping sources are plain settings. |
| 976 | 5.2b Activate book-club (bundled) and verify its schema lands | N/A | - | `plugin-dropped`: book-club activation creates its `bookclub_*` tables. |
| 1049 | 5.3 Import book with scraping-pro (if active) | PORT | e2e | Import ISBN `9788804671664` from the stubbed source; `titolo` becomes `E2E Italian catalogue fixture`. Stub payload: author `E2E Author`, publisher `E2E Editore`, year `2016`, `classificazione_dewey` `188`. Also assert that the Dewey field receives `188`. The plugin precondition disappears. |
| 1078 | 5.4 Save scraped-pro book | PORT | e2e | Save it with a root genre: the form closes and one non-deleted row has that title. Same flow as 4.3; parametrise 4.x over both ISBNs. |

### Phase 6 — Edit Book (lines 1113-1306)

Fully portable; the public page in 6.4 becomes the desktop book detail view.

| line | test title | class | target | what to carry over / reason |
|---|---|---|---|---|
| 1130 | 6.1 Navigate to edit first created book | PORT | e2e | Open "Edit" for the book from Phase 3: the title field is pre-filled with the stored, non-empty value. |
| 1148 | 6.2 Modify all fields | PORT | e2e | Wait until the genre cascade shows the saved level 2 and level 3 (regression #63). Set `titolo` = `E2E Edited Book <run>`, `lingua` = `English` (#78). Change the root genre to another root: level 2 and level 3 both reset to "none" (`0`), in the visible selects and in the submitted values, and a late response from the first cascade must not restore the old level 3. Set `descrizione` = `<p>Updated description for E2E test.</p>`, `parole_chiave` = `updated, keywords, e2e`. |
| 1263 | 6.3 Save and verify DB changes | PORT | e2e | Submit and accept the "Sì, Aggiorna" confirmation: the app leaves the edit form; the stored title contains `Edited` and `lingua` is exactly `English`. Also assert the new root genre, keywords and description. |
| 1295 | 6.4 Frontend display shows updated data | PORT | e2e | The book detail view shows the edited title (`Edited`). Surface change only: public page to desktop detail view. |

### Phase 7 — Author Management (lines 1312-1482)

Fully portable: author create, merge, edit and autocomplete.

| line | test title | class | target | what to carry over / reason |
|---|---|---|---|---|
| 1329 | 7.1 Create author 1 | PORT | e2e | Create author `AuthorA_<run>` through the form (`nome`); return to the author list; one `autori` row with that name. |
| 1347 | 7.2 Create author 2 | PORT | e2e | Same with `AuthorB_<run>`. Merge 7.1 to 7.3 into one parametrised test. |
| 1365 | 7.3 Create author 3 | PORT | e2e | Same with `AuthorC_<run>`. |
| 1383 | 7.4 Merge two authors | PORT | e2e | In the author list tick `AuthorB` and `AuthorA`, click merge, choose `AuthorA` as the primary, confirm: the `AuthorB` row is gone. Add what the source leaves out, preferably also as a Rust test: `AuthorA` and `AuthorC` remain, books linked to B are now linked to A, a book linked to both keeps one link, and the search index of those books is rebuilt. |
| 1434 | 7.5 Edit merged author | PORT | e2e | Edit the surviving author: `nome` = `AuthorMerged_<run>`, `biografia` = `<p>E2E merged author biography.</p>`; the stored name equals the new one. Also assert the biography. |
| 1462 | 7.6 Autocomplete regression (#58, #74) | PORT | e2e | On the new-book form type `AuthorMerged_<run>` in the author field: the existing author appears as a selectable suggestion within 5 s (regressions #58, #74). |

### Phase 8 — Publisher Management (lines 1487-1607)

Fully portable: publisher create, merge and edit.

| line | test title | class | target | what to carry over / reason |
|---|---|---|---|---|
| 1504 | 8.1 Create publisher 1 | PORT | e2e | Create publisher `PubA_<run>` (`nome`); back to the list; one `editori` row. |
| 1522 | 8.2 Create publisher 2 | PORT | e2e | Same with `PubB_<run>`. |
| 1540 | 8.3 Merge publishers | PORT | e2e | Filter the publisher list by the shared `<run>` text and wait for the filtered result, tick both rows, merge, choose `PubA` as primary, confirm: the `PubB` row is gone. Also assert that books of B now point to A, both in `libri_editori` and as primary `editore_id`. |
| 1588 | 8.4 Edit publisher | PORT | e2e | Edit the surviving publisher to `PubEdited_<run>`; the stored name equals it. |

### Phase 9 — Bulk Cover Download (lines 1612-1649)

Portable, but both source tests are weak and need real assertions.

| line | test title | class | target | what to carry over / reason |
|---|---|---|---|---|
| 1629 | 9.1 Book list with checkboxes loads | PORT | e2e | The book list renders its table. Add: a selection checkbox on each row, as the title promises. |
| 1637 | 9.2 Bulk cover download button exists | PORT | e2e | Selecting books offers the bulk cover download action. The source passes even without the button; make it mandatory. With a stubbed cover source, run it on two books without covers and assert that both get a cover and that the result count is shown. |

### Phase 10 — CSV/TSV Import & Export (lines 1655-1836)

Fully portable: standard CSV import with two delimiters, and CSV export.

| line | test title | class | target | what to carry over / reason |
|---|---|---|---|---|
| 1715 | 10.1 Navigate to import page | PORT | e2e | The import screen opens; assert that a file picker and a start button are visible (the source only checks a non-empty page). |
| 1721 | 10.2 Upload CSV file | PORT | e2e | Import a UTF-8, `;`-separated file with header `titolo;autore;editore;isbn13;anno_pubblicazione` and rows `CSV_Book1_<run>;CSV Author;CSV Publisher;9781234567897;2024` and `CSV_Book2_<run>;CSV Author2;CSV Publisher2;9781234567903;2023`: the import reports complete with 0 errors and exactly 2 non-deleted books exist. Also assert author, publisher, ISBN and year; parser cases belong in Rust. |
| 1744 | 10.3 Upload TAB-delimited CSV file | PORT | e2e | Import a TAB-separated file with a `.csv` extension, header `titolo, autore, editore, anno_pubblicazione` (tabs between), row `TSV_Book1_<run>, TSV Author, TSV Publisher, 2024`: delimiter detected, 0 errors, exactly 1 book. |
| 1765 | 10.4 Export CSV and verify structure (#77) | PORT | rust | Export of 2 selected ids gives exactly 3 CSV records (header + 2). Export of all gives at least (non-deleted books + 1) records, and more than the selected export when there are more than 2 books (#77). Count records with a quote-aware parser: strip the UTF-8 BOM, `""` is an escaped quote, newlines inside quotes do not end a record. Include a book whose description contains newlines. |

### Phase 11 — Settings (lines 1841-1957)

Almost entirely N/A: only the save-and-persist round trip of the settings screen survives.

| line | test title | class | target | what to carry over / reason |
|---|---|---|---|---|
| 1858 | 11.1 General tab: update app name | PARTIAL | e2e | Carry over the round trip only: change a setting that exists on the desktop (theme colour), save, check that it is stored and still shown after reopening the screen, then restore it. Dropped: the site name itself (`app/name` = `Pinakes E2E <run>`), which is not a desktop setting. |
| 1876 | 11.2 Email tab | N/A | - | `email`: email settings panel is visible. |
| 1883 | 11.3 Templates tab | N/A | - | `email`: email templates panel is visible. |
| 1890 | 11.4 CMS tab | N/A | - | `cms-events`: CMS settings panel is visible. |
| 1897 | 11.5 Contacts tab | N/A | - | `public-site`: public contact details panel is visible. |
| 1904 | 11.6 Privacy tab | N/A | - | `public-site`: privacy/cookie settings panel is visible. |
| 1911 | 11.7 Messages tab | N/A | - | `public-site`: contact-form messages panel is visible. |
| 1918 | 11.8 Labels tab | N/A | - | `php-view-markup`: only asserts that the label-printing panel is visible; label printing is not kept. |
| 1925 | 11.9 Advanced tab | N/A | - | `installer`: LiteSpeed cache section hidden on Apache, session lifetime field, PHP query-cache flush button. |
| 1949 | 11.10 CMS homepage link exists | N/A | - | `cms-events`: link to the homepage editor. |

### Phase 12 — CMS and Events (lines 1963-2074)

Entirely N/A: no CMS and no events in the desktop app.

| line | test title | class | target | what to carry over / reason |
|---|---|---|---|---|
| 1985 | 12.1 CMS pages list loads | N/A | - | `cms-events`: homepage editor shows the hero title field. |
| 1991 | 12.2 Edit CMS hero section | N/A | - | `cms-events`: hero title is saved in `home_content`. |
| 2004 | 12.3 Create event | N/A | - | `cms-events`: creates an event with title, date and content. |
| 2044 | 12.4 Frontend shows event (#70) | N/A | - | `cms-events`: public events page lists the event (#70). |
| 2057 | 12.5 Delete event | N/A | - | `cms-events`: deletes the event. |

### Phase 13 — Shelf/Location Management (lines 2079-2193)

Fully portable: bookcases, shelves and book placement.

| line | test title | class | target | what to carry over / reason |
|---|---|---|---|---|
| 2104 | 13.1 Create shelf (scaffale) | PORT | e2e | On the locations screen create a bookcase with `codice` = `E2E<RUN>` (upper case, max 20 characters) and `nome` = `E2E Shelf <run>`: one `scaffali` row with that code. |
| 2120 | 13.2 Create position (mensola) | PORT | e2e | Add a shelf to that bookcase with `numero_livello` = `1`: one `mensole` row for (bookcase, level 1). Rust complement: the pair bookcase + level is unique. |
| 2137 | 13.3 Assign book to shelf | PORT | e2e | Edit a book, choose the bookcase, wait for its shelves to load, choose the shelf, save and confirm: the app returns to the books area without an error. Assert `scaffale_id` and `mensola_id` on the book. |
| 2168 | 13.4 Verify assignment persists | PORT | e2e | Reopen the edit form: the bookcase select still holds the chosen id. Also assert the shelf select, which the source omits. |
| 2183 | 13.5 Frontend book shows location | PORT | e2e | The book detail view shows the location. The source only checks a non-empty page; assert that the bookcase code and level 1 are displayed. Surface change: public page to desktop detail view. |

### Phase 14 — Admin Loan (lines 2198-2408)

Partly portable: the borrower account and desk workflow are dropped, while lending a copy and getting it back map to the simplified lending feature.

| line | test title | class | target | what to carry over / reason |
|---|---|---|---|---|
| 2222 | 14.1 Setup borrower user | N/A | - | `multi-user-auth`: inserts a library user with card number and password. In the desktop app a borrower is just a name. |
| 2240 | 14.2 Create loan via admin UI | PARTIAL | e2e | Carry over: for a book with an available copy, lend it to the person `E2E User<run>` with date out = today in local time (`YYYY-MM-DD`, not the UTC day) and a due date; one open loan row for that copy and person is created. Also assert that the copy becomes unavailable. Dropped: user autocomplete, loan rules, user id binding. |
| 2327 | 14.3 Verify active loan in list | PARTIAL | e2e | Carry over: the new loan is listed as open in the lending view, with title and person. Dropped: the state set `in_corso` / `da_ritirare` / `pendente` / `prenotato`; the desktop has only open and returned. |
| 2334 | 14.4 Return book | PORT | e2e | Click "Returned" on the open loan and confirm: the loan is marked returned with today as the return date and leaves the open list. Do not copy the source fallback that writes the result into the database when the button is missing. |
| 2360 | 14.5 Verify availability restored | PORT | rust | After the return the copy is `disponibile` and the available-copies count of the book is at least 1. The source recalculates the count itself in SQL; the port must assert that the core does it: N available, N-1 while lent, N after return. |
| 2370 | 14.6 Quick flow retains borrower but clears the previous book | N/A | - | `circulation`: desk "save and new" flow that keeps the borrower, clears book and copy code, and drops the `created`/`pdf` URL flags. |

### Phase 15 — User Reservation & Approval (lines 2414-2624)

Entirely N/A: patron requests, approval and pickup are dropped; the return and availability checks are already covered by 14.4 and 14.5.

| line | test title | class | target | what to carry over / reason |
|---|---|---|---|---|
| 2459 | 15.1 User login | N/A | - | `multi-user-auth`: patron login. |
| 2469 | 15.2 Request loan from book detail | N/A | - | `circulation`: patron requests a loan from the public book page with a date picker. |
| 2490 | 15.3 Verify pending status in DB | N/A | - | `circulation`: request is stored as `pendente`. |
| 2497 | 15.4 Admin approves loan (#29) | N/A | - | `circulation`: admin approval moves it to `da_ritirare` or `prenotato` (#29). |
| 2531 | 15.5 Admin confirms pickup (#29) | N/A | - | `circulation`: pickup confirmation moves it to `in_corso` (#29). |
| 2584 | 15.6 Admin returns loan | N/A | - | `circulation`: return at the end of the reservation workflow; the kept part is 14.4. |
| 2607 | 15.7 Calendar check — availability restored | N/A | - | `circulation`: public "Richiedi Prestito" button is available again; the kept availability rule is 14.5. |

### Phase 16 — Overlap Prevention (lines 2629-2715)

Mostly N/A: only the rule "a copy that is out cannot be lent again" survives.

| line | test title | class | target | what to carry over / reason |
|---|---|---|---|---|
| 2668 | 16.1 Create active loan | N/A | - | `circulation`: patron loan request used as setup for the overlap checks. |
| 2689 | 16.2 Duplicate loan attempt fails | PARTIAL | rust | Carry over: lending a copy that already has an open loan is rejected and the number of open loans for it stays 1; after the return it can be lent again; a second free copy of the same book can still be lent. Dropped: the per-user duplicate check on pending requests. |
| 2705 | 16.3 Overlapping date attempt fails | N/A | - | `circulation`: overlap check for a request starting tomorrow; the desktop has no future bookings. |

### Phase 17 — Frontend Search (lines 2721-2778)

Portable to the desktop book list; the source assertions are nearly empty and must be made real.

| line | test title | class | target | what to carry over / reason |
|---|---|---|---|---|
| 2737 | 17.1 Search by title | PORT | e2e | Search `E2E` in the book list: the result contains `E2E Edited Book <run>`. The source only checks that the search returns something. |
| 2751 | 17.2 Search by author | PORT | e2e | Search `AuthorMerged_<run>`: books linked to that author are listed. Link a book first; the source checks only a non-empty page. |
| 2758 | 17.3 Search by keyword (#66) | PORT | e2e | Search `updated`, a word present in `parole_chiave`: the edited book is listed (#66). Add a negative case with a word that matches nothing. |
| 2766 | 17.4 Genre browsing (#71) | PORT | e2e | Pick a genre as a filter: only books of that genre branch are listed (#71). Use a seeded genre with one book in and one book out. |

### Phase 18 — Issue Regressions (lines 2783-3242)

Mixed: most catalogue regressions are kept; staff roles, SMTP, the installer and the digital-file badge are dropped.

| line | test title | class | target | what to carry over / reason |
|---|---|---|---|---|
| 2800 | 18.1 #53: Danish chars in book title saved correctly | PORT | e2e | A book titled `Ærø Ødegård <run>` is stored unchanged and its detail view shows `Ærø` (#53). Create it through the form instead of SQL. |
| 2816 | 18.2 #34: Placeholder image returns 200 | PORT | e2e | A book without a cover shows the bundled placeholder image and the image loads (`naturalWidth` > 0) (#34). |
| 2831 | 18.3 #76: Digital file badge visible when file_url set | N/A | - | `plugin-dropped`: digital-file badge for `file_url` = `https://example.com/book.pdf`, a digital-library feature; the source asserts only a non-empty page. |
| 2848 | 18.4 #72: Scroll-to-top button appears and works | PORT | e2e | In a long book list scroll to the bottom: the scroll-to-top button appears; clicking it brings the scroll position under 100 px within 5 s (#72). Seed enough rows and make the button mandatory (optional in the source). |
| 2864 | 18.5 #73: Keyboard shortcuts modal has content | PORT | e2e | Press `?` outside an input: the shortcuts dialog opens with more than 5 `kbd` elements and more than 100 characters of text; `Escape` closes it (#73). Keep the listed keys that apply: Ctrl/Cmd+K search, `?`, Esc, G then D/B/A/E/S (dashboard, books, authors, publishers, settings), `/`, Ctrl/Cmd+N new book, Ctrl/Cmd+A select all, Ctrl/Cmd+G change view. |
| 2885 | 18.6 #77: Export selected returns only selected IDs | PORT | e2e | Tick 2 books in the list and use "export selected": the CSV has exactly 2 data records, whose ids are the 2 selected (records start with `<id>;`). Same rule as 10.4, exercised from the UI (#77). |
| 2906 | 18.7 #67: Genre filter by subgenre returns results | PORT | rust | Filtering by a child genre returns the books assigned to it, whether as genre or subgenre; filtering by a parent also returns books of its direct children (#67). The source only checks that the response has a `data` list; assert the actual ids. |
| 2921 | 18.8 #27: Staff user shows Staff role, not Admin | N/A | - | `multi-user-auth`: staff account keeps the `staff` role (#27). |
| 2934 | 18.9 #32: Book condition field exists and saves | PARTIAL | e2e | Carry over the intent: the physical condition select (`condition_lt`: `As New`, `Fine`, `Very Good`, `Good`, `Fair`, `Poor`) saves and is still selected on reopening (#32). Dropped: the source targets `stato` (availability), which is derived and read-only (#351), and asserts only that the form is visible. |
| 2962 | 18.10 numero_pagine normalization (0 and negative) | PORT | rust | `numero_pagine` rule: `0`, negative, empty and non-numeric input are stored as NULL; `1` and `350` are kept. The source inserts `0` by SQL and accepts either 0 or NULL, so take the rule from the form handler, which requires an integer of at least 1. |
| 2975 | 18.11 #83: Admin search finds books by description | PORT | rust | A book with `descrizione` = `<p>desc<strong><run></strong></p>` and plain text `desc <run>` is found by searching `desc <run>`: count above 0 and the id is in the results (#83). The core must build the plain text itself; the source writes it by hand. |
| 3002 | 18.12 #85: Catalog sort by author works | PORT | rust | Sort books by author in both directions (#85). The key is the surname of the first credited author: the part before the comma in `Surname, Forename`, otherwise the last word, case-insensitive. Books without an author come last in both directions. |
| 3042 | 18.13 #86: Keywords visible on public book detail page | PORT | e2e | The book detail view shows one chip per keyword of `parole_chiave` (at least one), and clicking a chip runs a search for that keyword (#86). |
| 3075 | 18.14 #90: Subgenre visible on admin AND frontend book detail (2-level) | PARTIAL | e2e | Carry over: a book with a root genre and a direct child as subgenre shows both names in the detail view, as exactly 2 links in root, child order; each opens the book list filtered by that genre id (#90). Dropped: the second check on the public page. |
| 3116 | 18.15 SMTP password encrypted at rest | N/A | - | `email`: SMTP password stored with the `ENC:` prefix. |
| 3155 | 18.16 Genre delete respects soft-delete guard | PORT | rust | A genre used only by a soft-deleted book can be deleted, and the row is gone. Also assert the opposite guard: with a live book, as genre or subgenre, or with child genres, deletion is refused. |
| 3205 | 18.17 isbn10 UNIQUE constraint enforced | PORT | rust | A second live book with the same `isbn10` is rejected; several books without one are allowed; after a soft delete the ISBN can be reused. The source only inspects the MySQL index; restate it as behaviour. |
| 3211 | 18.18 mensole.descrizione accepts text values | PORT | rust | `mensole.descrizione` stores and returns text such as `Terzo ripiano, sinistra` unchanged. The source only reads the MySQL column type. |
| 3217 | 18.19 ean default is NULL, not empty string | PORT | rust | A book saved without an EAN has `ean` NULL, not an empty string, so two such books can coexist; two live books with the same EAN are rejected. |
| 3231 | 18.20 Installer force-auth form has CSRF token | N/A | - | `installer`: installer re-run page has a CSRF-protected login. |

### Phase 19 — Security (lines 3247-3340)

Half portable: output escaping and soft-delete visibility are kept; authentication and CSRF are dropped.

| line | test title | class | target | what to carry over / reason |
|---|---|---|---|---|
| 3263 | 19.1 Unauthenticated admin access redirects to login | N/A | - | `multi-user-auth`: anonymous dashboard access redirects to login. |
| 3272 | 19.2 XSS in book title is escaped on display | PORT | e2e | A book titled `<script>alert("xss_<run>")</script>` appears as literal text in the detail view and in the list: no dialog opens and no such script element exists in the DOM. Highly relevant with a hand-written JavaScript frontend; repeat for author and publisher names. |
| 3297 | 19.3 CSRF token present on admin forms | N/A | - | `multi-user-auth`: CSRF token present on admin forms. |
| 3311 | 19.4 Soft-deleted book hidden from frontend | PORT | e2e | Delete the book `SoftDelTest_<run>`: opening its detail view gives "not found", and a search for its title does not return it. Rust complement: `deleted_at` is set and `isbn10`, `isbn13`, `ean` become NULL. |

### Phase 20 — Cleanup (lines 3345-3412)

N/A: database housekeeping, not a behaviour.

| line | test title | class | target | what to carry over / reason |
|---|---|---|---|---|
| 3348 | Clean up all test data | N/A | - | `fixture-unused`: deletes shared test rows from MySQL. Desktop tests should each start from a fresh temporary SQLite file. |

### Phase 21 — Language Switch (lines 3421-3578)

Portable as the single app-language setting; the split between installation default and personal language is dropped.

| line | test title | class | target | what to carry over / reason |
|---|---|---|---|---|
| 3493 | 21.1 Switch to French (fr_FR) as default language | PARTIAL | e2e | Carry over: choose French in settings; the stored language is `fr_FR` (or the desktop code `fr`) and survives a restart. Dropped: `languages.is_default` and the rule that it does not change the user's own language. |
| 3503 | 21.2 Book form LibraryThing section renders in French | PORT | e2e | With French active open the new-book form and expand the LibraryThing/personal section: `Champs étendus pour l'intégration avec LibraryThing` and `Avis et Évaluation` are visible, and the condition select contains `Comme Neuf`. If the desktop drops the LibraryThing heading, keep the other two strings. |
| 3535 | 21.3 Switch to English (en_US) and German (de_DE) — pages render | PARTIAL | e2e | Carry over: switch to English and see `Languages` (or another known English label) on screen; switch to German and check a known German label, since the source only checks a non-empty page; add Danish. Dropped: the installation default flag. |
| 3563 | 21.4 Restore Italian (it_IT) as default | PARTIAL | e2e | Carry over: switch back to Italian; the stored language is Italian and the labels are Italian again. Dropped: restoring both the global default and the user's own language. |

### Phase 22 — Archives (lines 3718-4000)

Entirely N/A: the archives plugin is dropped, including its export and protocol endpoints.

| line | test title | class | target | what to carry over / reason |
|---|---|---|---|---|
| 3764 | 22.1 Archives plugin is active with hooks registered | N/A | - | `plugin-dropped`: archives plugin is active with hooks. |
| 3772 | 22.2 Schema: all archive tables exist | N/A | - | `plugin-dropped`: archive tables exist. |
| 3785 | 22.3 Create a fonds via the admin form | N/A | - | `plugin-dropped`: creates a fonds. |
| 3797 | 22.4 Create a child series with parent_id (hierarchy) | N/A | - | `plugin-dropped`: creates a child series under the fonds. |
| 3810 | 22.5 Seed: bulk-insert 5 archival units via SQL | N/A | - | `plugin-dropped`: seeds 5 archival units by SQL. |
| 3821 | 22.6 Seeded + created units appear on the admin list | N/A | - | `plugin-dropped`: units appear in the archives list. |
| 3829 | 22.7 Edit the fonds via the form updates the DB | N/A | - | `plugin-dropped`: edits the fonds title. |
| 3839 | 22.8 Duplicate reference_code is rejected (UNIQUE) | N/A | - | `plugin-dropped`: duplicate archival reference code is rejected. |
| 3846 | 22.9 Validation: missing constructed_title is rejected | N/A | - | `plugin-dropped`: archival unit without a title is rejected. |
| 3858 | 22.10 Create an authority record (person) | N/A | - | `plugin-dropped`: creates an archival authority record. |
| 3873 | 22.11 Attach authority to the fonds (role=creator) | N/A | - | `plugin-dropped`: links the authority to the fonds as creator. |
| 3889 | 22.12 API: /api/archives/entities returns JSON results | N/A | - | `plugin-dropped`: archives entity search endpoint. |
| 3898 | 22.13 API: authority typeahead returns JSON | N/A | - | `plugin-dropped`: archives authority typeahead endpoint. |
| 3907 | 22.14 API public: RiC-O JSON-LD for a unit | N/A | - | `plugin-dropped`: RiC-O JSON-LD of an archival unit. |
| 3915 | 22.15 API public: IIIF manifest for a unit | N/A | - | `plugin-dropped`: IIIF manifest of an archival unit. |
| 3922 | 22.16 API public: IIIF collection root | N/A | - | `plugin-dropped`: IIIF root collection of the archives. |
| 3928 | 22.17 API public: OAI-PMH Identify (XML) | N/A | - | `plugin-dropped`: OAI-PMH server of the archives. |
| 3935 | 22.18 API public: SRU explain (XML) | N/A | - | `plugin-dropped`: SRU server of the archives. |
| 3942 | 22.19 Exports: MARCXML, Dublin Core, EAD3, METS | N/A | - | `plugin-dropped`: MARCXML, Dublin Core, EAD3 and METS export of a fonds. |
| 3957 | 22.20 Soft-delete the child series hides it but keeps the row | N/A | - | `plugin-dropped`: soft-deletes a series. |
| 3974 | 22.21 Public + admin archive pages render without a server error | N/A | - | `plugin-dropped`: archive pages return no server error. |
| 3997 | 22.22 No HTTP 5xx response occurred anywhere in the Archives phase | N/A | - | `plugin-dropped`: no HTTP 5xx in the archives phase. |

### Phase 23 — Multi-publisher & Multi-author (lines 4008-4164)

Portable: several publishers and authors per book, with ordering and filtering. Names used: publishers `MR<run> EditoreUno/EditoreDue/EditoreTre` (P1 to P3), authors `MR<run> AutoreUno/AutoreDue/AutoreTre` (A1 to A3).

| line | test title | class | target | what to carry over / reason |
|---|---|---|---|---|
| 4051 | 23.1 Create a book with TWO publishers → junction has 2 in order | PORT | e2e | Create `MR<run> Libro due editori` with author A1 and publishers P1, P2: the book has exactly 2 publishers, stored in order P1, P2. |
| 4064 | 23.2 Primary publisher equals libri.editore_id (junction ordine 0) | PORT | rust | The primary publisher (`libri.editore_id`) equals the `libri_editori` row with `ordine` 0, which is P1. |
| 4072 | 23.3 Create a book with THREE authors → libri_autori has 3 | PORT | e2e | Create `MR<run> Libro tre autori` with A1, A2, A3 and publisher P1: exactly 3 `libri_autori` rows, all with `ruolo` = `principale`. |
| 4085 | 23.4 One book with multiple authors AND publishers → both junctions correct | PORT | e2e | Create `MR<run> Libro misto` with A1, A2 and P1, P2: 2 authors and 2 publishers are linked. |
| 4096 | 23.5 Edit: add a third publisher → junction grows to 3 | PORT | e2e | Edit the first book: both saved publishers are pre-selected; add P3 (3 selected) and save: 3 publishers, P3 included. Saving must not drop the existing two. |
| 4111 | 23.6 Edit: remove a publisher → junction shrinks, primary still valid | PORT | e2e | Edit again: 3 pre-selected; remove the first (P1), 2 remain, save: 2 publishers and the primary id points to one still linked. Assert explicitly that it is P2 with `ordine` 0. |
| 4133 | 23.7 Secondary publisher surfaces the book on its archive page | PORT | e2e | P3 is linked but is not the primary; its publisher detail view still lists `MR<run> Libro due editori` (#143). Surface change: public publisher page to desktop publisher view. |
| 4146 | 23.8 Catalog filter by a secondary publisher includes the book | PORT | e2e | Filtering the book list by P3, a secondary publisher, includes `MR<run> Libro due editori`. |
| 4152 | 23.9 Admin libri API filtered by secondary publisher returns the book | PORT | rust | Core book query with publisher filter = id of P3 returns `MR<run> Libro due editori`. Same rule as 23.8 at repository level; also check that the book appears only once. |
| 4161 | 23.10 No HTTP 5xx response occurred anywhere in the phase | PARTIAL | e2e | Carry over as a global guard, not a test: every e2e test fails on an uncaught page error or a failed core command. Dropped: the HTTP 5xx collector for this phase. |

### Phase 24 — Place of publication, RIS and event layouts (lines 4174-4513)

Mixed: place of publication and the metadata import are kept; citations, RIS download and event layouts are dropped. Names used: book `PL<run> Reaching a state of hope`, publisher `PL<run> Lunds universitet`.

| line | test title | class | target | what to carry over / reason |
|---|---|---|---|---|
| 4247 | 24.1 libri.luogo_pubblicazione is a nullable VARCHAR(255) in the table collation | PARTIAL | rust | Carry over: `luogo_pubblicazione` is optional text (NULL allowed) and accepts 255 characters. Dropped: MySQL type and collation `utf8mb4_unicode_ci`. |
| 4253 | 24.2 The place sits right after the edition, as in schema.sql | N/A | - | `mysql-migration`: physical column order in the MySQL table. |
| 4258 | 24.3 A book created in the admin form keeps the place typed in | PORT | e2e | Create the book with `luogo_pubblicazione` = `Lund`: stored as `Lund`. |
| 4268 | 24.4 The edit form shows the stored place | PORT | e2e | The edit form shows `Lund`, and the field has `maxlength` 255. |
| 4274 | 24.5 Surrounding spaces are trimmed on save | PORT | e2e | Enter `   Malmö   ` and save: stored as `Malmö`. The trimming rule itself can also be a Rust test. |
| 4281 | 24.6 Emptying the field stores NULL, not an empty string | PORT | e2e | Enter only spaces and save: stored as NULL, not an empty string. |
| 4288 | 24.7 Non-ASCII and quotes round-trip through the form | PORT | e2e | Enter `København & 's-Hertogenbosch`, save: stored unchanged, and the reopened form shows exactly the same text (no double escaping). |
| 4298 | 24.8 The public page lists the place as its own metadata row | PORT | e2e | With place `Lund`, the publisher and year 2013 set, the detail view has exactly one row labelled `Luogo di pubblicazione` with the value `Lund`. Surface change: public page to desktop detail view. |
| 4307 | 24.9 Markup in the place is shown as text, never rendered | PORT | e2e | Place `<b id="pl-xss">Lund</b>` is shown as literal text in the detail view; no element with id `pl-xss` exists. |
| 4317 | 24.10 Chicago cites the imprint as "Place: Publisher" | N/A | - | `public-site`: citation dialog on the public book page: Chicago imprint `Lund: <publisher>`. |
| 4321 | 24.11 Harvard cites the imprint as "Place: Publisher" | N/A | - | `public-site`: citation dialog on the public book page: Harvard imprint `Lund: <publisher>`. |
| 4325 | 24.12 APA 7 leaves the place out, as the style prescribes | N/A | - | `public-site`: citation dialog on the public book page: APA 7 omits the place. |
| 4331 | 24.13 Without a place the imprint is the publisher alone, with no stray colon | N/A | - | `public-site`: citation dialog on the public book page: no stray colon without a place. |
| 4342 | 24.14 The Cite card links the RIS file of this book | N/A | - | `public-site`: RIS citation file on the public book page: link in the Cite card. |
| 4349 | 24.15 The RIS response is a downloadable research-info-systems file | N/A | - | `public-site`: RIS citation file on the public book page: HTTP content type and attachment headers. |
| 4361 | 24.16 The record opens with TY BOOK, closes with ER and uses CRLF | N/A | - | `public-site`: RIS citation file on the public book page: `TY`/`ER` framing and CRLF. |
| 4369 | 24.17 It carries title, year, publisher and place | N/A | - | `public-site`: RIS citation file on the public book page: title, year, publisher and place tags. |
| 4377 | 24.18 Authors are AU, editors A2, translators left out | N/A | - | `public-site`: RIS citation file on the public book page: authors `AU`, editors `A2`, no translators. |
| 4393 | 24.19 Subtitle, edition, series and language reach their tags | N/A | - | `public-site`: RIS citation file on the public book page: subtitle, edition, series and language tags. |
| 4403 | 24.20 SN prefers the ISBN-13 and falls back to the ISBN-10 | N/A | - | `public-site`: RIS citation file on the public book page: `SN` prefers ISBN-13 over ISBN-10. |
| 4415 | 24.21 Keywords split on commas and semicolons, one KW each | N/A | - | `public-site`: RIS citation file on the public book page: one `KW` per keyword. |
| 4422 | 24.22 A line break in a value cannot start a new RIS tag | N/A | - | `public-site`: RIS citation file on the public book page: line breaks cannot inject a tag. |
| 4431 | 24.23 UR is the absolute address of the book page, and the file is public | N/A | - | `public-site`: RIS citation file on the public book page: `UR` is the absolute public address, readable without login. |
| 4445 | 24.24 A deleted or missing book has no citation file | N/A | - | `public-site`: RIS citation file on the public book page: 404 for a deleted or missing book. |
| 4454 | 24.25 Event presets: three choices, a legacy thumb saves as contained, the cover stops at 350px | N/A | - | `cms-events`: event image layout presets and CSS. |
| 4497 | 24.26 An import fills Edizione, Luogo di pubblicazione, Curatore and Traduttore | PORT | e2e | Type the note `Riga del bibliotecario`, blank line, `Riga del bibliotecario` in `note_varie`, then import ISBN `9788807900389` from the stub. Result: title `Il fu Mattia Pascal`, `edizione` `13`, `luogo_pubblicazione` `Milano`, curator `Antonio Gagliardi`, translator `E2E Traduttore`; the curator is not among the authors; the note is the typed text unchanged followed by a newline and `Collana: Universale Economica`. Stub payload also has author `Luigi Pirandello`, publisher `Feltrinelli`, year `2013`. |

### Counts per phase

| phase | PORT | PARTIAL | N/A | total | e2e | rust |
|---|---|---|---|---|---|---|
| Phase 1 — Installation (Italian) | 0 | 0 | 8 | 8 | 0 | 0 |
| Phase 2 — Login and Dashboard | 2 | 0 | 1 | 3 | 2 | 0 |
| Phase 3 — Manual Book Creation | 5 | 0 | 0 | 5 | 5 | 0 |
| Phase 4 — ISBN Scraping | 3 | 0 | 0 | 3 | 3 | 0 |
| Phase 5 — Premium scraper plugin | 2 | 0 | 3 | 5 | 2 | 0 |
| Phase 6 — Edit Book | 4 | 0 | 0 | 4 | 4 | 0 |
| Phase 7 — Author Management | 6 | 0 | 0 | 6 | 6 | 0 |
| Phase 8 — Publisher Management | 4 | 0 | 0 | 4 | 4 | 0 |
| Phase 9 — Bulk Cover Download | 2 | 0 | 0 | 2 | 2 | 0 |
| Phase 10 — CSV/TSV Import & Export | 4 | 0 | 0 | 4 | 3 | 1 |
| Phase 11 — Settings | 0 | 1 | 9 | 10 | 1 | 0 |
| Phase 12 — CMS and Events | 0 | 0 | 5 | 5 | 0 | 0 |
| Phase 13 — Shelf/Location Management | 5 | 0 | 0 | 5 | 5 | 0 |
| Phase 14 — Admin Loan | 2 | 2 | 2 | 6 | 3 | 1 |
| Phase 15 — User Reservation & Approval | 0 | 0 | 7 | 7 | 0 | 0 |
| Phase 16 — Overlap Prevention | 0 | 1 | 2 | 3 | 0 | 1 |
| Phase 17 — Frontend Search | 4 | 0 | 0 | 4 | 4 | 0 |
| Phase 18 — Issue Regressions | 14 | 2 | 4 | 20 | 8 | 8 |
| Phase 19 — Security | 2 | 0 | 2 | 4 | 2 | 0 |
| Phase 20 — Cleanup | 0 | 0 | 1 | 1 | 0 | 0 |
| Phase 21 — Language Switch | 1 | 3 | 0 | 4 | 4 | 0 |
| Phase 22 — Archives | 0 | 0 | 22 | 22 | 0 | 0 |
| Phase 23 — Multi-publisher & Multi-author | 9 | 1 | 0 | 10 | 8 | 2 |
| Phase 24 — Place of publication, RIS and event layouts | 8 | 1 | 17 | 26 | 8 | 1 |
| **Total** | **77** | **11** | **83** | **171** | **74** | **14** |

Overall: PORT 77, PARTIAL 11, N/A 83, total 171 tests.

Check: `grep -cE "^\s*test\('" tests/full-test.spec.js` prints **171**, equal to the total above. A plain `grep -c "test("` prints 174 because it also counts three regular-expression `.test(` calls (lines 78, 80 and 2902).

