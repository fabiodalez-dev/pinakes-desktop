//! Every loan, open and closed, on one sheet: as CSV, or as a spreadsheet.
use crate::{catalog::{is_date, rows, today}, exchange::{escape_formula, write}, Error, Reply, Req, Res};
use rusqlite::{types::Value as Sql, Connection};
use serde_json::json;
use std::io::Write;

const HEAD: [&str; 14] = ["titolo", "autori", "copia", "persona", "contatto", "data_prestito", "data_scadenza", "data_restituzione", "giorni", "stato", "stato_uscita", "stato_rientro", "note", "nota_rientro"];

pub fn export(c: &Connection, r: &Req) -> Res<Reply> {
    let (mut w, mut p) = (String::from("l.deleted_at IS NULL"), vec![Sql::Text(today())]);
    for (k, op) in [("dal", ">="), ("al", "<=")] {
        if r.q(k).is_empty() { continue; }
        if !is_date(r.q(k)) { return Err(Error::new(422, "Data non valida.").with(json!({ "field": k }))); }
        w += &format!(" AND x.data_prestito {op} ?");
        p.push(Sql::Text(r.q(k).into()));
    }
    for (k, col) in [("persona", "persona_id"), ("libro", "libro_id")] {
        if r.q(k).is_empty() { continue; }
        w += &format!(" AND x.{col} = ?");
        p.push(Sql::Integer(r.q(k).parse().map_err(|_| Error::new(404, "Elemento non trovato."))?));
    }
    let v = rows(c, &format!("SELECT l.titolo, (SELECT group_concat(nome, ' | ') FROM (SELECT a.nome FROM libri_autori j JOIN autori a ON a.id = j.autore_id WHERE j.libro_id = l.id AND j.ruolo = 'principale' ORDER BY j.ordine)) AS autori, \
        k.numero AS copia, coalesce(pe.nome, x.persona) AS persona, x.contatto, x.data_prestito, x.data_scadenza, x.data_restituzione, \
        CAST(julianday(coalesce(x.data_restituzione, max(?1, x.data_prestito))) - julianday(x.data_prestito) AS INTEGER) AS giorni, \
        CASE WHEN x.data_restituzione IS NOT NULL THEN 'chiuso' WHEN x.data_scadenza < ?1 THEN 'scaduto' ELSE 'aperto' END AS stato, x.stato_uscita, x.stato_rientro, x.note, x.nota_rientro \
        FROM prestiti x JOIN libri l ON l.id = x.libro_id LEFT JOIN copie k ON k.id = x.copia_id LEFT JOIN persone pe ON pe.id = x.persona_id WHERE {w} ORDER BY x.data_prestito, x.id"), &p)?;
    let cells: Vec<Vec<String>> = v.iter().map(|x| HEAD.iter().map(|k| match &x[*k] { serde_json::Value::Null => String::new(), serde_json::Value::String(s) => s.clone(), n => n.to_string() }).collect()).collect();
    let name = format!("pinakes-prestiti-{}", today());
    if r.q("formato") == "xlsx" {
        return Ok(Reply::File { name: name + ".xlsx", mime: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet".into(), bytes: book(&HEAD, &cells)? });
    }
    Ok(Reply::File { name: name + ".csv", mime: "text/csv; charset=utf-8".into(), bytes: write(b';', &HEAD, cells)? })
}

/// The smallest workbook the spreadsheets open: one sheet, every cell written as it is read, none of them a formula.
fn book(head: &[&str], cells: &[Vec<String>]) -> Res<Vec<u8>> {
    let io = |e: String| Error::new(500, "Errore di lettura o scrittura su disco.").with(json!(e));
    let line = |l: Vec<String>| -> String {
        let c: String = l.iter().map(|s| {
            // what a sheet can hold, and what XML allows
            let s: String = escape_formula(s).chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).filter(|c| !matches!(c, '\u{fffe}' | '\u{ffff}')).take(32_000).collect();
            if s.is_empty() { "<c/>".into() } else { format!("<c t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")) }
        }).collect();
        format!("<row>{c}</row>")
    };
    let sheet = format!("<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData>{}{}</sheetData></worksheet>", line(head.iter().map(|s| s.to_string()).collect()), cells.iter().map(|r| line(r.clone())).collect::<String>());
    const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let parts = [
        ("[Content_Types].xml", "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/></Types>".to_string()),
        ("_rels/.rels", format!("<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{REL}/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>")),
        ("xl/workbook.xml", format!("<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"{REL}\"><sheets><sheet name=\"Prestiti\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>")),
        ("xl/_rels/workbook.xml.rels", format!("<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{REL}/worksheet\" Target=\"worksheets/sheet1.xml\"/></Relationships>")),
        ("xl/worksheets/sheet1.xml", sheet),
    ];
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    for (n, s) in parts {
        z.start_file(n, zip::write::SimpleFileOptions::default()).map_err(|e| io(e.to_string()))?;
        z.write_all(b"<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n")?;
        z.write_all(s.as_bytes())?;
    }
    Ok(z.finish().map_err(|e| io(e.to_string()))?.into_inner())
}
