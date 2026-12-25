//! The traceability matrix `tend --matrix` prints (decisions/traceability-matrix.md): one row
//! per requirement, with its metadata and how it is verified, in Markdown or CSV.

/// One requirement's row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The area's name.
    pub area: String,
    pub id: String,
    /// The number in the ID, for sorting.
    pub number: u64,
    /// Its type, or its area's; empty when neither names one on the list.
    pub kind: String,
    /// Its sources, or its area's.
    pub sources: Vec<String>,
    /// The decision records it links: repository-relative paths, or URLs elsewhere.
    pub rationale: Vec<String>,
    /// `test`, or its `Check:` line's first run of letters, lowercased.
    pub method: String,
    /// Its test names, joined, or its `Check:` text.
    pub proof: String,
}

/// How the matrix is printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Markdown,
    Csv,
}

/// The header labels, in column order.
pub const HEADERS: [&str; 7] = [
    "ID",
    "Spec",
    "Type",
    "Source",
    "Rationale",
    "Method",
    "Tests or check",
];

/// The matrix of `rows`, sorted by area name byte by byte, then by ID number.
pub fn render(rows: &[Row], format: Format) -> String {
    let mut rows: Vec<&Row> = rows.iter().collect();
    rows.sort_by(|a, b| (a.area.as_bytes(), a.number).cmp(&(b.area.as_bytes(), b.number)));
    let cells = |row: &Row| {
        [
            row.id.clone(),
            row.area.clone(),
            row.kind.clone(),
            row.sources.join(", "),
            row.rationale.join(", "),
            row.method.clone(),
            row.proof.clone(),
        ]
    };
    let mut out = String::new();
    match format {
        Format::Markdown => {
            let line = |cells: &[String]| {
                let escaped: Vec<String> =
                    cells.iter().map(|cell| cell.replace('|', "\\|")).collect();
                format!("| {} |\n", escaped.join(" | "))
            };
            out.push_str(&line(&HEADERS.map(str::to_string)));
            out.push_str(&format!("|{}\n", " --- |".repeat(HEADERS.len())));
            for row in rows {
                out.push_str(&line(&cells(row)));
            }
        }
        Format::Csv => {
            let line = |cells: &[String]| {
                let quoted: Vec<String> = cells.iter().map(|cell| csv_field(cell)).collect();
                format!("{}\r\n", quoted.join(","))
            };
            out.push_str(&line(&HEADERS.map(str::to_string)));
            for row in rows {
                out.push_str(&line(&cells(row)));
            }
        }
    }
    out
}

/// A CSV field as RFC 4180 writes it: quoted, with quotes doubled, only when it needs to be.
fn csv_field(cell: &str) -> String {
    if cell.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", cell.replace('"', "\"\""))
    } else {
        cell.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(area: &str, id: &str, number: u64) -> Row {
        Row {
            area: area.to_string(),
            id: id.to_string(),
            number,
            kind: "security".to_string(),
            sources: vec!["GDPR".to_string(), "ISO 27001".to_string()],
            rationale: vec!["docs/decisions/vault.md".to_string()],
            method: "test".to_string(),
            proof: "vault::tests::a | b".to_string(),
        }
    }

    #[test]
    fn the_matrix_has_a_row_per_requirement() {
        let rows = [
            row("vault", "VAULT-10", 10),
            row("vault", "VAULT-9", 9),
            row("audit", "AUDIT-1", 1),
        ];
        assert_eq!(
            render(&rows, Format::Markdown),
            "| ID | Spec | Type | Source | Rationale | Method | Tests or check |\n\
             | --- | --- | --- | --- | --- | --- | --- |\n\
             | AUDIT-1 | audit | security | GDPR, ISO 27001 | docs/decisions/vault.md | test | vault::tests::a \\| b |\n\
             | VAULT-9 | vault | security | GDPR, ISO 27001 | docs/decisions/vault.md | test | vault::tests::a \\| b |\n\
             | VAULT-10 | vault | security | GDPR, ISO 27001 | docs/decisions/vault.md | test | vault::tests::a \\| b |\n"
        );
        let mut quoted = row("vault", "VAULT-1", 1);
        quoted.proof = "inspection of \"the\" log".to_string();
        assert_eq!(
            render(&[quoted], Format::Csv),
            "ID,Spec,Type,Source,Rationale,Method,Tests or check\r\n\
             VAULT-1,vault,security,\"GDPR, ISO 27001\",docs/decisions/vault.md,test,\
             \"inspection of \"\"the\"\" log\"\r\n"
        );
    }
}
