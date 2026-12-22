//! Classeurs de tableur (S17.6) : écriture XLSX (Office Open XML, ISO/IEC 29500), ODS
//! (OpenDocument) et CSV, sans bibliothèque tierce autre que l'archive ZIP.
//!
//! Un classeur est une suite de feuilles de cellules : texte, nombre avec format d'affichage, ou
//! formule. Les formules sont décrites par [`Expr`], écrites dans la syntaxe de chaque format
//! (`ROUND(F2*H2*(1+I2),2)` en XLSX, `of:=ROUND([.F2]*[.H2]*(1+[.I2]);2)` en ODS) avec leur
//! valeur calculée par le logiciel : le tableur l'affiche dès l'ouverture et la recalcule. [`eval`]
//! recalcule une formule comme le tableur, pour vérifier qu'elle donne la valeur du logiciel.

use std::io::{Cursor, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// Format d'affichage d'une cellule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fmt {
    /// Texte ou nombre sans format.
    General,
    /// En-tête en gras.
    Bold,
    /// Nombre à deux décimales.
    Dec2,
    /// Nombre à trois décimales.
    Dec3,
    /// Nombre entier.
    Int,
    /// Montant en euros, deux décimales.
    Money,
    /// Montant en euros, en gras (totaux).
    MoneyBold,
    /// Pourcentage à deux décimales (valeur 0,15 → 15,00 %).
    Percent,
}

const FMTS: [Fmt; 8] = [
    Fmt::General,
    Fmt::Bold,
    Fmt::Dec2,
    Fmt::Dec3,
    Fmt::Int,
    Fmt::Money,
    Fmt::MoneyBold,
    Fmt::Percent,
];

fn fmt_index(f: Fmt) -> usize {
    FMTS.iter().position(|x| *x == f).expect("format connu")
}

/// Référence d'une cellule : feuille (aucune : la feuille de la formule), colonne et ligne depuis 0.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CellRef {
    pub sheet: Option<usize>,
    pub col: u32,
    pub row: u32,
}

/// Formule.
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Num(f64),
    Ref(CellRef),
    /// Plage d'une même feuille, du coin haut gauche au coin bas droit.
    Range(CellRef, CellRef),
    Add(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
    /// Somme de valeurs et de plages.
    Sum(Vec<Expr>),
    /// Arrondi à `n` décimales, moitié en s'éloignant de zéro.
    Round(Box<Expr>, i32),
    /// Somme des cellules de `sum` dont la cellule de `range` vaut `criterion`.
    SumIf(Box<Expr>, f64, Box<Expr>),
}

/// Cellule à `col`, `row` de la feuille de la formule.
pub fn at(col: u32, row: u32) -> Expr {
    Expr::Ref(CellRef {
        sheet: None,
        col,
        row,
    })
}

/// Cellule d'une autre feuille.
pub fn at_sheet(sheet: usize, col: u32, row: u32) -> Expr {
    Expr::Ref(CellRef {
        sheet: Some(sheet),
        col,
        row,
    })
}

/// Colonne `col` des lignes `r0` à `r1`, sur la feuille donnée (aucune : la même).
pub fn column(sheet: Option<usize>, col: u32, r0: u32, r1: u32) -> Expr {
    Expr::Range(
        CellRef {
            sheet,
            col,
            row: r0,
        },
        CellRef {
            sheet,
            col,
            row: r1,
        },
    )
}

impl std::ops::Add for Expr {
    type Output = Expr;
    fn add(self, o: Expr) -> Expr {
        Expr::Add(Box::new(self), Box::new(o))
    }
}

impl std::ops::Mul for Expr {
    type Output = Expr;
    fn mul(self, o: Expr) -> Expr {
        Expr::Mul(Box::new(self), Box::new(o))
    }
}

/// Cellule.
#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Empty,
    Text(String, Fmt),
    Num(f64, Fmt),
    /// Formule, valeur calculée par le logiciel, format.
    Formula(Expr, f64, Fmt),
}

impl Cell {
    pub fn text(s: impl Into<String>) -> Self {
        Cell::Text(s.into(), Fmt::General)
    }
    pub fn bold(s: impl Into<String>) -> Self {
        Cell::Text(s.into(), Fmt::Bold)
    }
}

/// Feuille.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sheet {
    pub name: String,
    pub rows: Vec<Vec<Cell>>,
    /// Largeur des colonnes, en caractères ; absentes : largeur par défaut.
    pub widths: Vec<f64>,
}

/// Classeur.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Workbook {
    pub sheets: Vec<Sheet>,
}

/// Nom de colonne `A`, `B`… `Z`, `AA`…
pub fn col_name(mut c: u32) -> String {
    let mut s = Vec::new();
    loop {
        s.push(b'A' + (c % 26) as u8);
        if c < 26 {
            break;
        }
        c = c / 26 - 1;
    }
    s.reverse();
    String::from_utf8(s).expect("ASCII")
}

/// Nom de feuille admis par les tableurs : 31 caractères au plus, sans `[]:*?/\`, unique.
pub fn sheet_name(wanted: &str, taken: &[String]) -> String {
    let clean: String = wanted
        .chars()
        .map(|c| if "[]:*?/\\".contains(c) { '-' } else { c })
        .collect::<String>()
        .trim_matches('\'')
        .trim()
        .chars()
        .take(31)
        .collect();
    let base = if clean.is_empty() {
        "-".to_owned()
    } else {
        clean
    };
    let mut name = base.clone();
    let mut n = 2;
    while taken.iter().any(|t| t.eq_ignore_ascii_case(&name)) {
        let suffix = format!(" ({n})");
        let keep = 31 - suffix.chars().count();
        name = format!("{}{suffix}", base.chars().take(keep).collect::<String>());
        n += 1;
    }
    name
}

/// Nombre écrit avec un point, sans exposant inutile.
fn num(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        let s = format!("{v}");
        if s.contains('e') {
            format!("{v:.10}")
        } else {
            s
        }
    }
}

pub(crate) fn xml(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&apos;"),
            c if (c as u32) < 0x20 && c != '\t' && c != '\n' && c != '\r' => {}
            c => o.push(c),
        }
    }
    o
}

/// Nom de feuille dans une formule : entre apostrophes, apostrophe doublée.
fn quoted(name: &str) -> String {
    format!("'{}'", name.replace('\'', "''"))
}

// --- Syntaxe des formules --------------------------------------------------------------------

/// Formule en syntaxe XLSX (sans `=`).
pub fn to_xlsx(wb: &Workbook, e: &Expr) -> String {
    let r = |c: &CellRef| {
        let a = format!("{}{}", col_name(c.col), c.row + 1);
        match c.sheet {
            Some(s) => format!("{}!{a}", quoted(&wb.sheets[s].name)),
            None => a,
        }
    };
    match e {
        Expr::Num(v) => num(*v),
        Expr::Ref(c) => r(c),
        Expr::Range(a, b) => {
            let end = format!("{}{}", col_name(b.col), b.row + 1);
            format!("{}:{end}", r(a))
        }
        Expr::Add(a, b) => format!("({}+{})", to_xlsx(wb, a), to_xlsx(wb, b)),
        Expr::Mul(a, b) => format!("{}*{}", to_xlsx(wb, a), to_xlsx(wb, b)),
        Expr::Sum(v) => format!(
            "SUM({})",
            v.iter()
                .map(|x| to_xlsx(wb, x))
                .collect::<Vec<_>>()
                .join(",")
        ),
        Expr::Round(a, n) => format!("ROUND({},{n})", to_xlsx(wb, a)),
        Expr::SumIf(r0, c, s) => {
            format!("SUMIF({},{},{})", to_xlsx(wb, r0), num(*c), to_xlsx(wb, s))
        }
    }
}

/// Formule en syntaxe OpenFormula (avec `of:=`).
pub fn to_ods(wb: &Workbook, e: &Expr) -> String {
    fn go(wb: &Workbook, e: &Expr) -> String {
        let cell = |c: &CellRef| format!("{}{}", col_name(c.col), c.row + 1);
        match e {
            Expr::Num(v) => num(*v),
            Expr::Ref(c) => match c.sheet {
                Some(s) => format!("[${}.{}]", quoted(&wb.sheets[s].name), cell(c)),
                None => format!("[.{}]", cell(c)),
            },
            Expr::Range(a, b) => match a.sheet {
                Some(s) => format!("[${}.{}:.{}]", quoted(&wb.sheets[s].name), cell(a), cell(b)),
                None => format!("[.{}:.{}]", cell(a), cell(b)),
            },
            Expr::Add(a, b) => format!("({}+{})", go(wb, a), go(wb, b)),
            Expr::Mul(a, b) => format!("{}*{}", go(wb, a), go(wb, b)),
            Expr::Sum(v) => format!(
                "SUM({})",
                v.iter().map(|x| go(wb, x)).collect::<Vec<_>>().join(";")
            ),
            Expr::Round(a, n) => format!("ROUND({};{n})", go(wb, a)),
            Expr::SumIf(r0, c, s) => format!("SUMIF({};{};{})", go(wb, r0), num(*c), go(wb, s)),
        }
    }
    format!("of:={}", go(wb, e))
}

// --- Recalcul ---------------------------------------------------------------------------------

/// Arrondi à `n` décimales, moitié en s'éloignant de zéro, en corrigeant l'écart de représentation
/// binaire comme les tableurs (1,005 → 1,01).
pub fn round(x: f64, n: i32) -> f64 {
    let p = 10f64.powi(n);
    let y = x * p;
    let fixed = y + y.signum() * y.abs().max(1.0) * 1e-12;
    fixed.round() / p
}

fn cell_value(wb: &Workbook, sheet: usize, col: u32, row: u32) -> f64 {
    match wb
        .sheets
        .get(sheet)
        .and_then(|s| s.rows.get(row as usize))
        .and_then(|r| r.get(col as usize))
    {
        Some(Cell::Num(v, _)) => *v,
        Some(Cell::Formula(e, _, _)) => eval(wb, sheet, e),
        _ => 0.0,
    }
}

fn values(wb: &Workbook, sheet: usize, e: &Expr) -> Vec<f64> {
    match e {
        Expr::Range(a, b) => {
            let s = a.sheet.unwrap_or(sheet);
            (a.row..=b.row)
                .flat_map(|r| (a.col..=b.col).map(move |c| (c, r)))
                .map(|(c, r)| cell_value(wb, s, c, r))
                .collect()
        }
        other => vec![eval(wb, sheet, other)],
    }
}

/// Valeur d'une formule de la feuille `sheet`, recalculée depuis les cellules.
pub fn eval(wb: &Workbook, sheet: usize, e: &Expr) -> f64 {
    match e {
        Expr::Num(v) => *v,
        Expr::Ref(c) => cell_value(wb, c.sheet.unwrap_or(sheet), c.col, c.row),
        Expr::Range(..) => values(wb, sheet, e).iter().sum(),
        Expr::Add(a, b) => eval(wb, sheet, a) + eval(wb, sheet, b),
        Expr::Mul(a, b) => eval(wb, sheet, a) * eval(wb, sheet, b),
        Expr::Sum(v) => v.iter().flat_map(|x| values(wb, sheet, x)).sum(),
        Expr::Round(a, n) => round(eval(wb, sheet, a), *n),
        Expr::SumIf(r, c, s) => values(wb, sheet, r)
            .iter()
            .zip(values(wb, sheet, s))
            .filter(|(k, _)| (**k - c).abs() < 1e-12)
            .map(|(_, v)| v)
            .sum(),
    }
}

// --- ZIP -------------------------------------------------------------------------------------

pub(crate) fn archive(entries: &[(&str, Vec<u8>, CompressionMethod)]) -> Vec<u8> {
    let mut z = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes, method) in entries {
        let opts = SimpleFileOptions::default()
            .compression_method(*method)
            .last_modified_time(zip::DateTime::default())
            .unix_permissions(0o644);
        z.start_file(*name, opts).expect("entrée ZIP");
        z.write_all(bytes).expect("écriture en mémoire");
    }
    z.finish().expect("fin du ZIP en mémoire").into_inner()
}

// --- XLSX ------------------------------------------------------------------------------------

const XML_HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

fn xlsx_styles() -> String {
    // Formats propres à partir de 164 (les numéros inférieurs sont réservés).
    let num_fmts = [
        (164, "0.00"),
        (165, "0.000"),
        (166, "0"),
        (167, "#,##0.00\\ \"€\""),
        (168, "0.00%"),
    ];
    let xf = |fmt: u32, bold: bool| {
        format!(
            "<xf numFmtId=\"{fmt}\" fontId=\"{}\" fillId=\"0\" borderId=\"0\" xfId=\"0\"{}{}/>",
            u8::from(bold),
            if fmt > 0 {
                " applyNumberFormat=\"1\""
            } else {
                ""
            },
            if bold { " applyFont=\"1\"" } else { "" }
        )
    };
    let xfs: Vec<String> = FMTS
        .iter()
        .map(|f| match f {
            Fmt::General => xf(0, false),
            Fmt::Bold => xf(0, true),
            Fmt::Dec2 => xf(164, false),
            Fmt::Dec3 => xf(165, false),
            Fmt::Int => xf(166, false),
            Fmt::Money => xf(167, false),
            Fmt::MoneyBold => xf(167, true),
            Fmt::Percent => xf(168, false),
        })
        .collect();
    format!(
        "{XML_HEAD}<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">\
<numFmts count=\"{}\">{}</numFmts>\
<fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font><font><b/><sz val=\"11\"/><name val=\"Calibri\"/></font></fonts>\
<fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills>\
<borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders>\
<cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs>\
<cellXfs count=\"{}\">{}</cellXfs>\
<cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles>\
</styleSheet>",
        num_fmts.len(),
        num_fmts
            .iter()
            .map(|(id, code)| format!("<numFmt numFmtId=\"{id}\" formatCode=\"{}\"/>", xml(code)))
            .collect::<String>(),
        xfs.len(),
        xfs.concat()
    )
}

fn xlsx_sheet(wb: &Workbook, sheet: &Sheet) -> String {
    let mut o = format!(
        "{XML_HEAD}<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" \
xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\">"
    );
    if !sheet.widths.is_empty() {
        o.push_str("<cols>");
        for (i, w) in sheet.widths.iter().enumerate() {
            o.push_str(&format!(
                "<col min=\"{n}\" max=\"{n}\" width=\"{w}\" customWidth=\"1\"/>",
                n = i + 1
            ));
        }
        o.push_str("</cols>");
    }
    o.push_str("<sheetData>");
    for (r, row) in sheet.rows.iter().enumerate() {
        o.push_str(&format!("<row r=\"{}\">", r + 1));
        for (c, cell) in row.iter().enumerate() {
            let a = format!("{}{}", col_name(c as u32), r + 1);
            match cell {
                Cell::Empty => {}
                Cell::Text(t, f) => o.push_str(&format!(
                    "<c r=\"{a}\" s=\"{}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
                    fmt_index(*f),
                    xml(t)
                )),
                Cell::Num(v, f) => o.push_str(&format!(
                    "<c r=\"{a}\" s=\"{}\"><v>{}</v></c>",
                    fmt_index(*f),
                    num(*v)
                )),
                Cell::Formula(e, v, f) => o.push_str(&format!(
                    "<c r=\"{a}\" s=\"{}\"><f>{}</f><v>{}</v></c>",
                    fmt_index(*f),
                    xml(&to_xlsx(wb, e)),
                    num(*v)
                )),
            }
        }
        o.push_str("</row>");
    }
    o.push_str("</sheetData></worksheet>");
    o
}

/// Classeur XLSX.
pub fn xlsx(wb: &Workbook) -> Vec<u8> {
    let n = wb.sheets.len();
    let content_types = format!(
        "{XML_HEAD}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
<Default Extension=\"xml\" ContentType=\"application/xml\"/>\
<Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>\
<Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/>\
{}</Types>",
        (1..=n)
            .map(|i| format!("<Override PartName=\"/xl/worksheets/sheet{i}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>"))
            .collect::<String>()
    );
    let rels = format!(
        "{XML_HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/>\
</Relationships>"
    );
    let workbook = format!(
        "{XML_HEAD}<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" \
xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets>{}</sheets>\
<calcPr calcId=\"191029\" fullCalcOnLoad=\"1\"/></workbook>",
        wb.sheets
            .iter()
            .enumerate()
            .map(|(i, s)| format!(
                "<sheet name=\"{}\" sheetId=\"{}\" r:id=\"rId{}\"/>",
                xml(&s.name),
                i + 1,
                i + 1
            ))
            .collect::<String>()
    );
    let wb_rels = format!(
        "{XML_HEAD}<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{}\
<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>\
</Relationships>",
        (1..=n)
            .map(|i| format!("<Relationship Id=\"rId{i}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{i}.xml\"/>"))
            .collect::<String>(),
        n + 1
    );
    let sheet_names: Vec<String> = (1..=n)
        .map(|i| format!("xl/worksheets/sheet{i}.xml"))
        .collect();
    let d = CompressionMethod::Deflated;
    let mut entries: Vec<(&str, Vec<u8>, CompressionMethod)> = vec![
        ("[Content_Types].xml", content_types.into_bytes(), d),
        ("_rels/.rels", rels.into_bytes(), d),
        ("xl/workbook.xml", workbook.into_bytes(), d),
        ("xl/_rels/workbook.xml.rels", wb_rels.into_bytes(), d),
        ("xl/styles.xml", xlsx_styles().into_bytes(), d),
    ];
    for (name, s) in sheet_names.iter().zip(&wb.sheets) {
        entries.push((name, xlsx_sheet(wb, s).into_bytes(), d));
    }
    archive(&entries)
}

// --- ODS -------------------------------------------------------------------------------------

const ODS_MIME: &str = "application/vnd.oasis.opendocument.spreadsheet";

const ODS_NS: &str = "xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" \
xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" \
xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" \
xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" \
xmlns:number=\"urn:oasis:names:tc:opendocument:xmlns:datastyle:1.0\" \
xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\" \
xmlns:of=\"urn:oasis:names:tc:opendocument:xmlns:of:1.2\" office:version=\"1.3\"";

fn ods_styles() -> String {
    let number = |name: &str, dec: u8| {
        format!(
            "<number:number-style style:name=\"{name}\"><number:number number:decimal-places=\"{dec}\" number:min-decimal-places=\"{dec}\" number:min-integer-digits=\"1\"/></number:number-style>"
        )
    };
    let mut o = String::new();
    o.push_str(&number("N2", 2));
    o.push_str(&number("N3", 3));
    o.push_str(&number("N0", 0));
    o.push_str("<number:currency-style style:name=\"NM\"><number:number number:decimal-places=\"2\" number:min-decimal-places=\"2\" number:min-integer-digits=\"1\" number:grouping=\"true\"/><number:text> </number:text><number:currency-symbol>€</number:currency-symbol></number:currency-style>");
    o.push_str("<number:percentage-style style:name=\"NP\"><number:number number:decimal-places=\"2\" number:min-decimal-places=\"2\" number:min-integer-digits=\"1\"/><number:text>%</number:text></number:percentage-style>");
    for f in FMTS {
        let (data, bold) = match f {
            Fmt::General => (None, false),
            Fmt::Bold => (None, true),
            Fmt::Dec2 => (Some("N2"), false),
            Fmt::Dec3 => (Some("N3"), false),
            Fmt::Int => (Some("N0"), false),
            Fmt::Money => (Some("NM"), false),
            Fmt::MoneyBold => (Some("NM"), true),
            Fmt::Percent => (Some("NP"), false),
        };
        o.push_str(&format!(
            "<style:style style:name=\"ce{}\" style:family=\"table-cell\"{}>{}</style:style>",
            fmt_index(f),
            data.map(|d| format!(" style:data-style-name=\"{d}\""))
                .unwrap_or_default(),
            if bold {
                "<style:text-properties fo:font-weight=\"bold\"/>"
            } else {
                ""
            }
        ));
    }
    o
}

fn ods_value(v: f64, f: Fmt) -> String {
    match f {
        Fmt::Money | Fmt::MoneyBold => format!(
            "office:value-type=\"currency\" office:currency=\"EUR\" office:value=\"{}\"",
            num(v)
        ),
        Fmt::Percent => format!(
            "office:value-type=\"percentage\" office:value=\"{}\"",
            num(v)
        ),
        _ => format!("office:value-type=\"float\" office:value=\"{}\"", num(v)),
    }
}

/// Classeur ODS.
pub fn ods(wb: &Workbook) -> Vec<u8> {
    let mut body = String::new();
    for s in &wb.sheets {
        body.push_str(&format!("<table:table table:name=\"{}\">", xml(&s.name)));
        let cols = s.rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
        body.push_str(&format!(
            "<table:table-column table:number-columns-repeated=\"{cols}\"/>"
        ));
        for row in &s.rows {
            body.push_str("<table:table-row>");
            for cell in row {
                match cell {
                    Cell::Empty => body.push_str("<table:table-cell/>"),
                    Cell::Text(t, f) => body.push_str(&format!(
                        "<table:table-cell table:style-name=\"ce{}\" office:value-type=\"string\"><text:p>{}</text:p></table:table-cell>",
                        fmt_index(*f),
                        xml(t)
                    )),
                    Cell::Num(v, f) => body.push_str(&format!(
                        "<table:table-cell table:style-name=\"ce{}\" {}/>",
                        fmt_index(*f),
                        ods_value(*v, *f)
                    )),
                    Cell::Formula(e, v, f) => body.push_str(&format!(
                        "<table:table-cell table:style-name=\"ce{}\" table:formula=\"{}\" {}/>",
                        fmt_index(*f),
                        xml(&to_ods(wb, e)),
                        ods_value(*v, *f)
                    )),
                }
            }
            body.push_str("</table:table-row>");
        }
        body.push_str("</table:table>");
    }
    let content = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<office:document-content {ODS_NS}>\
<office:automatic-styles>{}</office:automatic-styles>\
<office:body><office:spreadsheet>{body}</office:spreadsheet></office:body></office:document-content>",
        ods_styles()
    );
    let styles =
        format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<office:document-styles {ODS_NS}/>");
    let manifest = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<manifest:manifest xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\" manifest:version=\"1.3\">\
<manifest:file-entry manifest:full-path=\"/\" manifest:version=\"1.3\" manifest:media-type=\"{ODS_MIME}\"/>\
<manifest:file-entry manifest:full-path=\"content.xml\" manifest:media-type=\"text/xml\"/>\
<manifest:file-entry manifest:full-path=\"styles.xml\" manifest:media-type=\"text/xml\"/>\
</manifest:manifest>"
    );
    let d = CompressionMethod::Deflated;
    archive(&[
        (
            "mimetype",
            ODS_MIME.as_bytes().to_vec(),
            CompressionMethod::Stored,
        ),
        ("content.xml", content.into_bytes(), d),
        ("styles.xml", styles.into_bytes(), d),
        ("META-INF/manifest.xml", manifest.into_bytes(), d),
    ])
}

// --- CSV -------------------------------------------------------------------------------------

/// Valeur d'une cellule CSV.
#[derive(Debug, Clone, PartialEq)]
pub enum CsvValue {
    Text(String),
    /// Nombre et nombre de décimales écrites.
    Num(f64, usize),
}

/// Fichier CSV UTF-8 avec BOM : séparateur `;` et virgule décimale si `decimal_comma`, sinon `,`
/// et point. Lignes terminées par CRLF.
pub fn csv(rows: &[Vec<CsvValue>], decimal_comma: bool) -> Vec<u8> {
    let sep = if decimal_comma { ';' } else { ',' };
    let mut o = String::from("\u{feff}");
    for row in rows {
        let cells: Vec<String> = row
            .iter()
            .map(|v| match v {
                CsvValue::Num(x, dec) => {
                    let s = format!("{x:.dec$}");
                    if decimal_comma {
                        s.replace('.', ",")
                    } else {
                        s
                    }
                }
                CsvValue::Text(t) => {
                    if t.contains([sep, '"', '\n', '\r']) {
                        format!("\"{}\"", t.replace('"', "\"\""))
                    } else {
                        t.clone()
                    }
                }
            })
            .collect();
        o.push_str(&cells.join(&sep.to_string()));
        o.push_str("\r\n");
    }
    o.into_bytes()
}
