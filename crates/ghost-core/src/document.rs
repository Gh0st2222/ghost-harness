//! Turns PDF, Word, Excel and PowerPoint files into text the model can read, and pages of a PDF into pictures.

use calamine::Reader as _;
use quick_xml::events::Event;
use std::io::{Cursor, Read};
use std::path::Path;

/// Reads of a damaged or hostile file end here instead of filling the memory.
const MOST: u64 = 60_000_000;

/// The text of a document, or None when the file is something else.
pub fn text(path: &Path, bytes: &[u8]) -> Option<Result<String, String>> {
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    let found = match ext.as_str() {
        "pdf" => pdf(bytes),
        "docx" | "docm" => word(bytes),
        "pptx" | "pptm" => slides(bytes),
        "xlsx" | "xlsm" | "xlsb" | "xls" | "ods" => sheets(bytes, &ext),
        "doc" | "ppt" => Err("This is the format of Office before 2007, which can't be read directly. Convert it first, for example with Word or LibreOffice.".into()),
        _ => return None,
    };
    Some(found)
}

fn pdf(bytes: &[u8]) -> Result<String, String> {
    // The library gives up on unusual files by panicking.
    let pages = std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem_by_pages(bytes)).map_err(|_| None).and_then(|r| r.map_err(|e| Some(e.to_string())));
    let look = "Read it with `pages`, such as 1-3, to see the pages as pictures.";
    let pages = pages.map_err(|e| format!("The text of this PDF can't be taken out{}. {look}", e.map_or(String::new(), |e| format!(": {e}"))))?;
    let n = pages.len();
    let words: usize = pages.iter().map(|p| p.split_whitespace().count()).sum();
    if words == 0 {
        return Err(format!("This PDF has {n} page{} and no text in it, so it is probably a scan. {look}", if n == 1 { "" } else { "s" }));
    }
    Ok(pages.iter().enumerate().map(|(i, p)| format!("--- page {} of {n} ---\n{}\n", i + 1, tidy(p))).collect::<Vec<_>>().join("\n"))
}

/// No spaces at line ends and never more than one empty line.
fn tidy(s: &str) -> String {
    let mut out = String::new();
    let mut empty = true;
    for l in s.lines().map(str::trim_end) {
        if l.is_empty() && empty {
            continue;
        }
        empty = l.is_empty();
        out.push_str(l);
        out.push('\n');
    }
    out.trim_end().to_string()
}

type Zip<'a> = zip::ZipArchive<Cursor<&'a [u8]>>;

fn open(bytes: &[u8]) -> Result<Zip<'_>, String> {
    zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| "This file is damaged or protected with a password.".to_string())
}

fn part(z: &mut Zip, name: &str) -> Result<String, String> {
    let f = z.by_name(name).map_err(|_| format!("This file lacks its part {name}, so it can't be read."))?;
    let mut s = String::new();
    f.take(MOST).read_to_string(&mut s).map_err(|e| e.to_string())?;
    Ok(s)
}

/// Paragraphs and tables of Word and PowerPoint, which use the same names in both.
fn paragraphs(xml: &str) -> Result<String, String> {
    let mut r = quick_xml::Reader::from_str(xml);
    let (mut out, mut line, mut mark) = (String::new(), String::new(), "");
    let (mut inside, mut cells, mut row) = (false, 0usize, Vec::<String>::new());
    loop {
        match r.read_event().map_err(|e| format!("This file is damaged: {e}"))? {
            Event::Eof => break,
            Event::Start(e) | Event::Empty(e) if e.local_name().as_ref() == "pStyle" => {
                let style = e.attributes().flatten().find(|a| a.key.local_name().as_ref() == "val").map(|a| a.value.to_lowercase()).unwrap_or_default();
                mark = match style.as_str() {
                    "title" | "heading1" => "# ",
                    "heading2" => "## ",
                    s if s.starts_with("heading") => "### ",
                    s if s.contains("list") => "- ",
                    _ => mark,
                };
            }
            Event::Start(e) => match e.local_name().as_ref() {
                "t" => inside = true,
                "tc" => cells += 1,
                _ => {}
            },
            Event::Empty(e) => match e.local_name().as_ref() {
                "tab" => line.push('\t'),
                "br" | "cr" => line.push('\n'),
                "numPr" => mark = "- ",
                _ => {}
            },
            Event::Text(t) if inside => line.push_str(&t),
            Event::GeneralRef(t) if inside => match t.as_ref() {
                "amp" => line.push('&'),
                "lt" => line.push('<'),
                "gt" => line.push('>'),
                "quot" => line.push('"'),
                "apos" => line.push('\''),
                _ => line.extend(t.resolve_char_ref().ok().flatten()),
            },
            Event::End(e) => match e.local_name().as_ref() {
                "t" => inside = false,
                "numPr" if mark.is_empty() => mark = "- ",
                "p" if cells > 0 => {
                    if !line.is_empty() && !line.ends_with(' ') {
                        line.push(' ');
                    }
                }
                "p" => {
                    if !line.trim().is_empty() {
                        out.push_str(&format!("{mark}{}\n", line.trim_end()));
                    }
                    line.clear();
                    mark = "";
                }
                "tc" => {
                    cells = cells.saturating_sub(1);
                    if cells == 0 {
                        row.push(std::mem::take(&mut line).trim().replace('\n', " "));
                        mark = "";
                    }
                }
                "tr" if cells == 0 => out.push_str(&format!("| {} |\n", std::mem::take(&mut row).join(" | "))),
                _ => {}
            },
            _ => {}
        }
    }
    Ok(out)
}

fn word(bytes: &[u8]) -> Result<String, String> {
    paragraphs(&part(&mut open(bytes)?, "word/document.xml")?)
}

fn slides(bytes: &[u8]) -> Result<String, String> {
    let mut z = open(bytes)?;
    let number = |n: &str| n.strip_prefix("ppt/slides/slide")?.strip_suffix(".xml")?.parse::<u32>().ok();
    let mut all: Vec<u32> = z.file_names().flatten().filter_map(|n| number(&n)).collect();
    all.sort();
    let mut out = String::new();
    for n in all {
        out.push_str(&format!("--- slide {n} ---\n{}\n", paragraphs(&part(&mut z, &format!("ppt/slides/slide{n}.xml"))?)?));
    }
    Ok(out)
}

fn sheets(bytes: &[u8], ext: &str) -> Result<String, String> {
    use calamine::Sheets;
    let why = |e: &dyn std::fmt::Display| format!("This workbook can't be read: {e}");
    let data = Cursor::new(bytes);
    // By name instead of by trying each, so that the reason of a failure is the right one.
    let mut book = match ext {
        "xls" => Sheets::Xls(calamine::Xls::new(data).map_err(|e| why(&e))?),
        "xlsb" => Sheets::Xlsb(calamine::Xlsb::new(data).map_err(|e| why(&e))?),
        "ods" => Sheets::Ods(calamine::Ods::new(data).map_err(|e| why(&e))?),
        _ => Sheets::Xlsx(calamine::Xlsx::new(data).map_err(|e| why(&e))?),
    };
    let mut out = String::new();
    for name in book.sheet_names() {
        let Ok(range) = book.worksheet_range(&name) else { continue };
        let (rows, columns) = range.get_size();
        let (top, left) = range.start().unwrap_or((0, 0));
        out.push_str(&format!("--- sheet {name}: {rows} rows, {columns} columns, from {}{} ---\n", letters(left), top + 1));
        for row in range.rows() {
            let cells: Vec<String> = row.iter().map(|c| cell(c).replace(['\n', '\t'], " ")).collect();
            out.push_str(cells.join("\t").trim_end());
            out.push('\n');
        }
        out.push('\n');
    }
    Ok(out)
}

/// Excel stores dates as days since 1900, which would say nothing.
fn cell(c: &calamine::Data) -> String {
    let calamine::Data::DateTime(d) = c else { return c.to_string() };
    if d.is_duration() {
        let s = (d.as_f64() * 86400.0).round() as i64;
        return format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60);
    }
    let (y, m, day, h, min, s, _) = d.to_ymd_hms_milli();
    match (d.as_f64() < 1.0, (h, min, s) == (0, 0, 0)) {
        (true, _) => format!("{h:02}:{min:02}:{s:02}"),
        (_, true) => format!("{y}-{m:02}-{day:02}"),
        _ => format!("{y}-{m:02}-{day:02} {h:02}:{min:02}"),
    }
}

/// 0 is A, 26 is AA.
fn letters(mut n: u32) -> String {
    let mut out = String::new();
    loop {
        out.insert(0, (b'A' + (n % 26) as u8) as char);
        if n < 26 {
            return out;
        }
        n = n / 26 - 1;
    }
}

/// Pages of a PDF as PNG pictures, counted from 1, and how many pages there are. Windows draws them.
#[cfg(windows)]
pub fn pages(bytes: &[u8], from: u32, to: u32) -> Result<(Vec<Vec<u8>>, u32), String> {
    use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
    use windows::Storage::Streams::{DataReader, DataWriter, InMemoryRandomAccessStream};
    let draw = || -> windows::core::Result<(Vec<Vec<u8>>, u32)> {
        let source = InMemoryRandomAccessStream::new()?;
        let w = DataWriter::CreateDataWriter(&source.GetOutputStreamAt(0)?)?;
        w.WriteBytes(bytes)?;
        w.StoreAsync()?.get()?;
        w.FlushAsync()?.get()?;
        let doc = PdfDocument::LoadFromStreamAsync(&source)?.get()?;
        let count = doc.PageCount()?;
        let mut out = vec![];
        for i in from..=to.min(count) {
            let page = doc.GetPage(i - 1)?;
            let size = page.Size()?;
            // As large as the model may see it, so small print stays readable.
            let scale = (1_690_000.0 / (size.Width * size.Height).max(1.0)).sqrt().min(4.0);
            let how = PdfPageRenderOptions::new()?;
            how.SetDestinationWidth((size.Width * scale) as u32)?;
            let target = InMemoryRandomAccessStream::new()?;
            page.RenderWithOptionsToStreamAsync(&target, &how)?.get()?;
            let n = target.Size()? as u32;
            let r = DataReader::CreateDataReader(&target.GetInputStreamAt(0)?)?;
            r.LoadAsync(n)?.get()?;
            let mut png = vec![0u8; n as usize];
            r.ReadBytes(&mut png)?;
            out.push(png);
        }
        Ok((out, count))
    };
    draw().map_err(|e| format!("This PDF can't be shown: {}", e.message()))
}

#[cfg(not(windows))]
pub fn pages(_: &[u8], _: u32, _: u32) -> Result<(Vec<Vec<u8>>, u32), String> {
    Err("Pages can only be shown on Windows.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn packed(files: &[(&str, &str)]) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
        for (n, t) in files {
            z.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(t.as_bytes()).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    #[test]
    fn word_headings_lists_and_tables() {
        let xml = r#"<w:document xmlns:w="x"><w:body><w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Tides &amp; ports</w:t></w:r></w:p><w:p><w:pPr><w:numPr><w:ilvl w:val="0"/></w:numPr></w:pPr><w:r><w:t>First</w:t></w:r></w:p><w:p><w:r><w:t xml:space="preserve">High </w:t></w:r><w:r><w:t>water</w:t></w:r></w:p>
            <w:tbl><w:tr><w:tc><w:p><w:r><w:t>Port</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>14:20</w:t></w:r></w:p><w:p><w:r><w:t>later</w:t></w:r></w:p></w:tc></w:tr></w:tbl></w:body></w:document>"#;
        let t = text(Path::new("a.DOCX"), &packed(&[("word/document.xml", xml)])).unwrap().unwrap();
        assert_eq!(t, "# Tides & ports\n- First\nHigh water\n| Port | 14:20 later |\n");
    }

    #[test]
    fn slides_come_in_order() {
        let s = |t: &str| format!(r#"<p:sld xmlns:p="x" xmlns:a="y"><a:p><a:r><a:t>{t}</a:t></a:r></a:p></p:sld>"#);
        let t = text(Path::new("a.pptx"), &packed(&[("ppt/slides/slide10.xml", &s("ten")), ("ppt/slides/slide2.xml", &s("two"))])).unwrap().unwrap();
        assert!(t.find("two").unwrap() < t.find("ten").unwrap(), "{t}");
    }

    #[test]
    fn a_workbook() {
        let b = packed(&[
            ("[Content_Types].xml", r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"></Types>"#),
            ("_rels/.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#),
            ("xl/styles.xml", r#"<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><cellXfs count="2"><xf numFmtId="0"/><xf numFmtId="14"/></cellXfs></styleSheet>"#),
            ("xl/workbook.xml", r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Tides" sheetId="1" r:id="r1"/></sheets></workbook>"#),
            ("xl/_rels/workbook.xml.rels", r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="r2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#),
            ("xl/worksheets/sheet1.xml", r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><dimension ref="B2:C3"/><sheetData><row r="2"><c r="B2" t="inlineStr"><is><t>Port</t></is></c><c r="C2"><v>4.5</v></c></row><row r="3"><c r="B3" s="1"><v>46380</v></c><c r="C3"><v>6</v></c></row></sheetData></worksheet>"#),
        ]);
        let t = text(Path::new("a.xlsx"), &b).unwrap().unwrap();
        assert!(t.contains("sheet Tides: 2 rows, 2 columns, from B2") && t.contains("Port\t4.5\n2026-12-24\t6\n"), "{t}");
        assert_eq!((letters(25), letters(26), letters(701)), ("Z".into(), "AA".into(), "ZZ".into()));
    }

    fn small_pdf(words: &str) -> Vec<u8> {
        let page = format!("BT /F1 24 Tf 40 100 Td ({words}) Tj ET");
        let parts = [
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".into(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".into(),
            format!("<< /Length {} >>\nstream\n{page}\nendstream", page.len()),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".into(),
        ];
        let (mut out, mut at) = (String::from("%PDF-1.4\n"), vec![]);
        for (i, p) in parts.iter().enumerate() {
            at.push(out.len());
            out.push_str(&format!("{} 0 obj\n{p}\nendobj\n", i + 1));
        }
        let table = out.len();
        out.push_str(&format!("xref\n0 6\n0000000000 65535 f \n{}trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{table}\n%%EOF", at.iter().map(|a| format!("{a:010} 00000 n \n")).collect::<String>()));
        out.into_bytes()
    }

    #[test]
    fn a_pdf_as_text_and_picture() {
        let b = small_pdf("High water");
        let t = text(Path::new("a.pdf"), &b).unwrap().unwrap();
        assert!(t.contains("page 1 of 1") && t.contains("High water"), "{t}");
        assert!(text(Path::new("a.pdf"), &small_pdf("")).unwrap().unwrap_err().contains("scan"));
        assert!(text(Path::new("a.pdf"), b"not a pdf").unwrap().is_err());
        #[cfg(windows)]
        {
            let (p, n) = pages(&b, 1, 3).unwrap();
            let img = image::load_from_memory(&p[0]).unwrap().to_rgb8();
            assert!(n == 1 && p.len() == 1 && img.width() > 900 && img.pixels().any(|p| p[0] < 60), "{}x{}", img.width(), img.height());
        }
    }
}
