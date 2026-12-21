//! Documents texte (S11.5) : écriture Markdown, DOCX (Office Open XML, ISO/IEC 29500) et ODT
//! (OpenDocument, ISO/IEC 26300) d'un plan à titres et paragraphes, sans bibliothèque tierce
//! autre que l'archive ZIP.

use zip::CompressionMethod;

use crate::description::Outline;
use crate::spreadsheet::{archive, xml};

const XML_HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

/// Bloc d'un document : titre de niveau 0 (document), 1, 2, ou paragraphe.
enum Block<'a> {
    Heading(u8, &'a str),
    Para(&'a str),
}

fn blocks(o: &Outline) -> Vec<Block<'_>> {
    let mut out = vec![Block::Heading(0, o.title.as_str())];
    for l in &o.levels {
        out.push(Block::Heading(1, &l.name));
        for r in &l.rooms {
            out.push(Block::Heading(2, &r.name));
            for x in &r.paragraphs {
                out.push(Block::Para(&x.text));
            }
        }
    }
    out
}

/// Markdown (CommonMark).
pub fn markdown(o: &Outline) -> Vec<u8> {
    let mut s = String::new();
    for b in blocks(o) {
        match b {
            Block::Heading(n, t) => {
                s.push_str(&"#".repeat(usize::from(n) + 1));
                s.push(' ');
                s.push_str(t);
                s.push_str("\n\n");
            }
            Block::Para(t) => {
                for line in t.lines() {
                    // Une ligne qui commencerait un titre ou une liste reste du texte.
                    if line.starts_with(['#', '-', '*', '+', '>']) {
                        s.push('\\');
                    }
                    s.push_str(line);
                    s.push_str("  \n");
                }
                s.push('\n');
            }
        }
    }
    s.into_bytes()
}

// --- DOCX ------------------------------------------------------------------------------------

fn docx_styles() -> String {
    let heading = |id: &str, name: &str, size: u32, level: u8| {
        format!(
            "<w:style w:type=\"paragraph\" w:styleId=\"{id}\"><w:name w:val=\"{name}\"/>\
             <w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/>\
             <w:pPr><w:keepNext/><w:spacing w:before=\"240\" w:after=\"120\"/>\
             <w:outlineLvl w:val=\"{level}\"/></w:pPr>\
             <w:rPr><w:b/><w:sz w:val=\"{size}\"/></w:rPr></w:style>"
        )
    };
    format!(
        "{XML_HEAD}<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
         <w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"DejaVu Sans\" w:hAnsi=\"DejaVu Sans\" w:cs=\"DejaVu Sans\"/>\
         <w:sz w:val=\"21\"/></w:rPr></w:rPrDefault>\
         <w:pPrDefault><w:pPr><w:spacing w:after=\"120\"/></w:pPr></w:pPrDefault></w:docDefaults>\
         <w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/></w:style>\
         {}{}{}</w:styles>",
        heading("Title", "Title", 36, 0),
        heading("Heading1", "heading 1", 30, 0),
        heading("Heading2", "heading 2", 24, 1),
    )
}

fn docx_document(o: &Outline) -> String {
    let mut body = String::new();
    for b in blocks(o) {
        let (style, text) = match b {
            Block::Heading(0, t) => (Some("Title"), t),
            Block::Heading(1, t) => (Some("Heading1"), t),
            Block::Heading(_, t) => (Some("Heading2"), t),
            Block::Para(t) => (None, t),
        };
        body.push_str("<w:p>");
        if let Some(s) = style {
            body.push_str(&format!("<w:pPr><w:pStyle w:val=\"{s}\"/></w:pPr>"));
        }
        body.push_str("<w:r>");
        for (i, line) in text.split('\n').enumerate() {
            if i > 0 {
                body.push_str("<w:br/>");
            }
            body.push_str(&format!("<w:t xml:space=\"preserve\">{}</w:t>", xml(line)));
        }
        body.push_str("</w:r></w:p>");
    }
    format!(
        "{XML_HEAD}<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">\
         <w:body>{body}<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/>\
         <w:pgMar w:top=\"1134\" w:right=\"1134\" w:bottom=\"1134\" w:left=\"1134\" w:header=\"567\" w:footer=\"567\" w:gutter=\"0\"/>\
         </w:sectPr></w:body></w:document>"
    )
}

/// DOCX (WordprocessingML) : titres stylés, un paragraphe par rubrique, A4.
pub fn docx(o: &Outline) -> Vec<u8> {
    let types = format!(
        "{XML_HEAD}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
         <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
         <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
         <Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\
         <Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>\
         <Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/>\
         </Types>"
    );
    let rels = format!(
        "{XML_HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
         <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/>\
         <Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/>\
         </Relationships>"
    );
    let doc_rels = format!(
        "{XML_HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
         <Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>\
         </Relationships>"
    );
    let core = format!(
        "{XML_HEAD}<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" \
         xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\
         <dc:title>{}</dc:title><dc:language>{}</dc:language><dc:creator>PlanCraft</dc:creator></cp:coreProperties>",
        xml(&o.title),
        xml(&o.language)
    );
    archive(&[
        (
            "[Content_Types].xml",
            types.into_bytes(),
            CompressionMethod::Deflated,
        ),
        (
            "_rels/.rels",
            rels.into_bytes(),
            CompressionMethod::Deflated,
        ),
        (
            "word/_rels/document.xml.rels",
            doc_rels.into_bytes(),
            CompressionMethod::Deflated,
        ),
        (
            "word/document.xml",
            docx_document(o).into_bytes(),
            CompressionMethod::Deflated,
        ),
        (
            "word/styles.xml",
            docx_styles().into_bytes(),
            CompressionMethod::Deflated,
        ),
        (
            "docProps/core.xml",
            core.into_bytes(),
            CompressionMethod::Deflated,
        ),
    ])
}

// --- ODT -------------------------------------------------------------------------------------

const ODF_NS: &str = "xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" \
     xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" \
     xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" \
     xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\" \
     xmlns:dc=\"http://purl.org/dc/elements/1.1/\" \
     xmlns:meta=\"urn:oasis:names:tc:opendocument:xmlns:meta:1.0\" \
     office:version=\"1.3\"";

fn odt_text(text: &str) -> String {
    text.split('\n')
        .map(xml)
        .collect::<Vec<_>>()
        .join("<text:line-break/>")
}

/// ODT (OpenDocument Text) : titres de plan, un paragraphe par rubrique.
pub fn odt(o: &Outline) -> Vec<u8> {
    let mut body = String::new();
    for b in blocks(o) {
        match b {
            Block::Heading(0, t) => body.push_str(&format!(
                "<text:p text:style-name=\"Title\">{}</text:p>",
                odt_text(t)
            )),
            Block::Heading(n, t) => body.push_str(&format!(
                "<text:h text:style-name=\"Heading_20_{n}\" text:outline-level=\"{n}\">{}</text:h>",
                odt_text(t)
            )),
            Block::Para(t) => body.push_str(&format!(
                "<text:p text:style-name=\"Text_20_body\">{}</text:p>",
                odt_text(t)
            )),
        }
    }
    let content = format!(
        "{XML_HEAD}<office:document-content {ODF_NS}><office:body><office:text>{body}</office:text></office:body></office:document-content>"
    );
    let style = |name: &str, display: &str, size: &str, bold: bool, level: Option<u8>| {
        format!(
            "<style:style style:name=\"{name}\" style:display-name=\"{display}\" style:family=\"paragraph\"{}>\
             <style:paragraph-properties fo:margin-top=\"0.2cm\" fo:margin-bottom=\"0.2cm\"/>\
             <style:text-properties fo:font-size=\"{size}\"{}/></style:style>",
            level.map_or(String::new(), |l| format!(" style:default-outline-level=\"{l}\"")),
            if bold { " fo:font-weight=\"bold\"" } else { "" }
        )
    };
    let styles = format!(
        "{XML_HEAD}<office:document-styles {ODF_NS}><office:styles>{}{}{}{}</office:styles></office:document-styles>",
        style("Title", "Title", "18pt", true, None),
        style("Heading_20_1", "Heading 1", "15pt", true, Some(1)),
        style("Heading_20_2", "Heading 2", "12pt", true, Some(2)),
        style("Text_20_body", "Text body", "10.5pt", false, None),
    );
    let meta = format!(
        "{XML_HEAD}<office:document-meta {ODF_NS}><office:meta><dc:title>{}</dc:title><dc:language>{}</dc:language>\
         <meta:generator>PlanCraft</meta:generator></office:meta></office:document-meta>",
        xml(&o.title),
        xml(&o.language)
    );
    let manifest = format!(
        "{XML_HEAD}<manifest:manifest xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\" manifest:version=\"1.3\">\
         <manifest:file-entry manifest:full-path=\"/\" manifest:version=\"1.3\" manifest:media-type=\"application/vnd.oasis.opendocument.text\"/>\
         <manifest:file-entry manifest:full-path=\"content.xml\" manifest:media-type=\"text/xml\"/>\
         <manifest:file-entry manifest:full-path=\"styles.xml\" manifest:media-type=\"text/xml\"/>\
         <manifest:file-entry manifest:full-path=\"meta.xml\" manifest:media-type=\"text/xml\"/>\
         </manifest:manifest>"
    );
    archive(&[
        (
            "mimetype",
            b"application/vnd.oasis.opendocument.text".to_vec(),
            CompressionMethod::Stored,
        ),
        (
            "content.xml",
            content.into_bytes(),
            CompressionMethod::Deflated,
        ),
        (
            "styles.xml",
            styles.into_bytes(),
            CompressionMethod::Deflated,
        ),
        ("meta.xml", meta.into_bytes(), CompressionMethod::Deflated),
        (
            "META-INF/manifest.xml",
            manifest.into_bytes(),
            CompressionMethod::Deflated,
        ),
    ])
}
