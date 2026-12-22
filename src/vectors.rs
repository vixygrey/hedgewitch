//! Checks each test vector manifest, `docs/formats/vectors/<format>/manifest.json`, and that
//! the files it names are there (decisions/vector-checks.md, requirements/vectors.md).

use std::path::Path;

use serde_json::Value;

use crate::tend::Problem;

/// Where the vector directories live, from the repository's root.
pub const VECTORS: &str = "docs/formats/vectors";
/// The manifest each vector directory holds.
pub const MANIFEST: &str = "manifest.json";

/// One manifest entry a citation can name: its `name`, or its position from 1, its line, and
/// whether it is refused.
#[derive(Debug, Clone)]
struct Entry {
    name: Option<String>,
    position: usize,
    line: usize,
    refused: bool,
}

/// Checks every vector directory under `docs/formats/vectors/`, when there is one, and every
/// `Vector:` citation in the requirement areas. Failures are problems; a file no entry names is a
/// warning (VECTORS-9).
pub(crate) fn check(
    root: &Path,
    files: &[String],
    problems: &mut Vec<Problem>,
    warnings: &mut Vec<Problem>,
) {
    let mut manifests: Vec<(String, String, Vec<Entry>)> = Vec::new();
    let mut dirs: Vec<String> = std::fs::read_dir(root.join(VECTORS))
        .map(|listing| {
            listing
                .filter_map(Result::ok)
                .filter(|entry| entry.path().is_dir())
                .filter_map(|entry| entry.file_name().into_string().ok())
                .filter(|name| !name.starts_with('.'))
                .collect()
        })
        .unwrap_or_default();
    dirs.sort();
    for format in dirs {
        let dir = format!("{VECTORS}/{format}");
        let manifest = format!("{dir}/{MANIFEST}");
        let Ok(bytes) = std::fs::read(root.join(&manifest)) else {
            problems.push(Problem {
                path: dir.clone(),
                line: 1,
                message: format!("{dir} holds no {MANIFEST}; every vector directory has one."),
            });
            continue;
        };
        let (failures, named, entries) = manifest_problems(root, &dir, &bytes);
        manifests.push((format.clone(), manifest.clone(), entries));
        for (line, message) in failures {
            problems.push(Problem {
                path: manifest.clone(),
                line,
                message,
            });
        }
        let prefix = format!("{dir}/");
        for path in files {
            let Some(inside) = path.strip_prefix(&prefix) else {
                continue;
            };
            if inside != MANIFEST && !named.iter().any(|name| name == inside) {
                warnings.push(Problem {
                    path: path.clone(),
                    line: 1,
                    message: format!("no entry in {manifest} names this file."),
                });
            }
        }
    }
    citations(root, files, &manifests, problems);
}

/// The labels of a requirement's lines that aren't its text (VECTORS-13).
const LABELS: [&str; 7] = [
    "Test:", "Check:", "Example:", "Vector:", "Type:", "Source:", "Why:",
];

/// One requirement, as citations read it: its area, line, text, and `Vector:` lines.
#[derive(Debug, Default)]
struct Requirement {
    path: String,
    line: usize,
    text: String,
    citations: Vec<(usize, String)>,
}

/// Every requirement in an area's text: each runs from its ID's list item up to the next list
/// item or heading, outside fenced code (VECTORS-11).
fn requirements_in(path: &str, text: &str) -> Vec<Requirement> {
    let mut found = Vec::new();
    let mut current: Option<Requirement> = None;
    let mut fence: Option<&str> = None;
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        let opener = ["```", "~~~"]
            .into_iter()
            .find(|mark| trimmed.starts_with(mark));
        match (fence, opener) {
            (None, Some(mark)) => {
                fence = Some(mark);
                continue;
            }
            (Some(open), Some(mark)) if open == mark => {
                fence = None;
                continue;
            }
            (Some(_), _) => continue,
            _ => {}
        }
        let item = ["- ", "* ", "+ "]
            .iter()
            .any(|marker| trimmed.starts_with(marker));
        if item || trimmed.starts_with('#') {
            found.extend(current.take());
            if let Some(rest) = trimmed.strip_prefix("- **")
                && let Some((id, text)) = rest.split_once(":**")
                && is_id(id)
            {
                current = Some(Requirement {
                    path: path.to_string(),
                    line: index + 1,
                    text: text.to_string(),
                    citations: Vec::new(),
                });
            }
            continue;
        }
        let Some(requirement) = current.as_mut() else {
            continue;
        };
        if let Some(rest) = trimmed.strip_prefix("Vector:") {
            requirement
                .citations
                .push((index + 1, rest.trim().to_string()));
        } else if !LABELS.iter().any(|label| trimmed.starts_with(label)) {
            requirement.text.push(' ');
            requirement.text.push_str(trimmed);
        }
    }
    found.extend(current);
    found
}

/// Whether `id` is a requirement ID, such as `VAULT-3`.
fn is_id(id: &str) -> bool {
    id.rsplit_once('-').is_some_and(|(prefix, number)| {
        !prefix.is_empty()
            && prefix
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-')
            && !number.is_empty()
            && number.chars().all(|c| c.is_ascii_digit())
    })
}

/// Whether `text`, outside code spans, holds `MUST`, whitespace, then `refuse` as a whole word,
/// case-sensitive (VECTORS-13).
fn says_must_refuse(text: &str) -> bool {
    let masked: String = text
        .split('`')
        .enumerate()
        .map(|(at, part)| if at % 2 == 1 { " " } else { part })
        .collect();
    let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    masked.match_indices("MUST").any(|(at, _)| {
        if word(masked[..at].chars().next_back()) {
            return false;
        }
        let after = &masked[at + 4..];
        let rest = after.trim_start();
        rest.len() < after.len()
            && rest.starts_with("refuse")
            && !word(rest["refuse".len()..].chars().next())
    })
}

/// Checks each `Vector:` citation in the areas against `manifests`, each `MUST refuse`
/// requirement for a citation, and each refused entry for one (VECTORS-11 to VECTORS-14).
fn citations(
    root: &Path,
    files: &[String],
    manifests: &[(String, String, Vec<Entry>)],
    problems: &mut Vec<Problem>,
) {
    let mut requirements = Vec::new();
    for path in files {
        let Some(name) = path.strip_prefix("docs/requirements/") else {
            continue;
        };
        if name.contains('/')
            || !name.ends_with(".md")
            || name == "README.md"
            || name == "_template.md"
        {
            continue;
        }
        if let Ok(text) = std::fs::read_to_string(root.join(path)) {
            requirements.extend(requirements_in(path, &text));
        }
    }
    let mut cited: Vec<(usize, usize)> = Vec::new();
    for requirement in &requirements {
        let mut passes = false;
        for (line, citation) in &requirement.citations {
            let problem = match citation.split_once('/') {
                None => Some(format!(
                    "the citation {citation:?} has no `/`; write `Vector: <format>/<name>`."
                )),
                Some((format, name)) => match manifests.iter().position(|(f, _, _)| f == format) {
                    None => Some(format!(
                        "the citation names the format {format:?}, which has no manifest in {VECTORS}."
                    )),
                    Some(at) => {
                        let (_, manifest, entries) = &manifests[at];
                        match entries
                            .iter()
                            .position(|entry| entry.name.as_deref() == Some(name))
                        {
                            None => Some(format!("no entry in {manifest} is named {name:?}.")),
                            Some(index) if !entries[index].refused => Some(format!(
                                "the entry {name:?} in {manifest} isn't refused; cite a refused vector."
                            )),
                            Some(index) => {
                                cited.push((at, index));
                                None
                            }
                        }
                    }
                },
            };
            match problem {
                Some(message) => problems.push(Problem {
                    path: requirement.path.clone(),
                    line: *line,
                    message,
                }),
                None => passes = true,
            }
        }
        if !manifests.is_empty() && !passes && says_must_refuse(&requirement.text) {
            problems.push(Problem {
                path: requirement.path.clone(),
                line: requirement.line,
                message:
                    "the requirement says MUST refuse but cites no refused vector; add a line \
                     `Vector: <format>/<name>` below it."
                        .to_string(),
            });
        }
    }
    for (at, (_, manifest, entries)) in manifests.iter().enumerate() {
        for (index, entry) in entries.iter().enumerate() {
            if entry.refused && !cited.contains(&(at, index)) {
                let label = match &entry.name {
                    Some(name) => format!("entry {name:?}"),
                    None => format!("entry {}", entry.position),
                };
                problems.push(Problem {
                    path: manifest.clone(),
                    line: entry.line,
                    message: format!(
                        "{label}: no requirement cites this refused vector; cite it on a \
                         `Vector:` line."
                    ),
                });
            }
        }
    }
}

/// Every problem with one manifest, by line, and the files its entries name, from its
/// directory.
fn manifest_problems(
    root: &Path,
    dir: &str,
    bytes: &[u8],
) -> (Vec<(usize, String)>, Vec<String>, Vec<Entry>) {
    let mut found = Vec::new();
    let mut named = Vec::new();
    let mut listed = Vec::new();
    let shape = "a manifest is a JSON object whose `vectors` is a non-empty array of objects.";
    let Ok(text) = std::str::from_utf8(bytes) else {
        found.push((1, format!("the manifest isn't UTF-8; {shape}")));
        return (found, named, listed);
    };
    let value: Value = match serde_json::from_str(text) {
        Ok(value) => value,
        Err(error) => {
            found.push((
                error.line().max(1),
                format!("the manifest isn't JSON ({error}); {shape}"),
            ));
            return (found, named, listed);
        }
    };
    let Some(entries) = value
        .get("vectors")
        .and_then(Value::as_array)
        .filter(|entries| !entries.is_empty() && entries.iter().all(Value::is_object))
    else {
        found.push((1, shape.to_string()));
        return (found, named, listed);
    };
    let mut names: Vec<&str> = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let name = entry.get("name").and_then(Value::as_str);
        let label = match name {
            Some(name) => format!("entry {name:?}"),
            None => format!("entry {}", index + 1),
        };
        let line = name
            .and_then(|name| serde_json::to_string(name).ok())
            .and_then(|quoted| text.find(&quoted))
            .map_or(1, |at| text[..at].matches('\n').count() + 1);
        listed.push(Entry {
            name: name.map(str::to_string),
            position: index + 1,
            line,
            refused: entry.get("expected").and_then(Value::as_str) == Some("refused"),
        });
        let mut problem = |message: String| found.push((line, format!("{label}: {message}")));
        for key in ["name", "file", "expected"] {
            let present = entry
                .get(key)
                .and_then(Value::as_str)
                .is_some_and(|value| value.chars().any(|c| !c.is_whitespace()));
            if !present {
                problem(format!("its `{key}` is a string that isn't blank."));
            }
        }
        if let Some(name) = name {
            if names.contains(&name) {
                problem(format!("the name {name:?} is used by an earlier entry."));
            }
            names.push(name);
        }
        match entry.get("expected").and_then(Value::as_str) {
            Some("valid") => {
                let hashes_ok =
                    entry
                        .get("hashes")
                        .and_then(Value::as_object)
                        .is_some_and(|hashes| {
                            !hashes.is_empty()
                                && hashes.values().all(|value| {
                                    value.as_str().is_some_and(|text| !text.is_empty())
                                })
                        });
                if !hashes_ok {
                    problem(
                        "a valid vector's `hashes` is an object of non-empty strings, such as \
                         `{\"sha256\": \"…\"}`."
                            .to_string(),
                    );
                }
            }
            Some("refused") => {
                if !entry
                    .get("reason")
                    .and_then(Value::as_str)
                    .is_some_and(|reason| !reason.is_empty())
                {
                    problem("a refused vector's `reason` is a non-empty string.".to_string());
                }
            }
            Some(other) => problem(format!(
                "its `expected` is {other:?}; it is valid or refused."
            )),
            None => {}
        }
        if let Some(file) = entry.get("file").and_then(Value::as_str) {
            match vector_file(file) {
                Some(path) if path == MANIFEST => {
                    problem("its `file` is the manifest itself.".to_string());
                }
                Some(path) if root.join(dir).join(&path).is_file() => named.push(path),
                Some(_) => problem(format!("its `file`, {file:?}, names no file in {dir}.")),
                None => problem(format!(
                    "its `file`, {file:?}, leads outside {dir}; name a file in it or below."
                )),
            }
        }
    }
    (found, named, listed)
}

/// An entry's `file`, from its manifest's directory, or nothing when it is absolute or leads
/// outside it.
fn vector_file(file: &str) -> Option<String> {
    let bytes = file.as_bytes();
    let drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    if file.starts_with(['/', '\\']) || drive {
        return None;
    }
    let mut parts = Vec::new();
    for part in file.split(['/', '\\']) {
        match part {
            ".." => return None,
            "" | "." => {}
            part => parts.push(part),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gh::tests::temp_dir;
    use crate::requirements::Inputs;
    use std::process::Command;

    const MANIFEST_TEXT: &str = r#"{
  "format_version": 1,
  "vectors": [
    { "name": "empty-vault", "file": "empty.bin", "expected": "valid", "hashes": { "sha256": "ab12" }, "note": "kept" },
    { "name": "truncated-header", "file": "bad/truncated.bin", "expected": "refused", "reason": "HEADER_TRUNCATED", "hashes": "unchecked" }
  ]
}
"#;

    fn repository(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
        let dir = temp_dir(&format!("vectors-{name}"));
        let status = Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(["init", "-q"])
            .status()
            .unwrap();
        assert!(status.success());
        for (path, text) in files {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        for (path, text) in crate::status::tests::FIXTURES {
            if !files.iter().any(|(listed, _)| *listed == path) {
                std::fs::write(dir.join(path), text).unwrap();
            }
        }
        dir
    }

    /// What `check` says about a vault format's directory holding `manifest` and `extra` files.
    fn findings(name: &str, manifest: Option<&str>, extra: &[&str]) -> Vec<String> {
        let mut files: Vec<(String, String)> = vec![
            (format!("{VECTORS}/vault/empty.bin"), String::new()),
            (format!("{VECTORS}/vault/bad/truncated.bin"), String::new()),
        ];
        if let Some(manifest) = manifest {
            files.push((format!("{VECTORS}/vault/{MANIFEST}"), manifest.to_string()));
        }
        for path in extra {
            files.push((format!("{VECTORS}/vault/{path}"), String::new()));
        }
        let borrowed: Vec<(&str, &str)> = files
            .iter()
            .map(|(p, t)| (p.as_str(), t.as_str()))
            .collect();
        let dir = repository(name, &borrowed);
        let listed: Vec<String> = files.iter().map(|(path, _)| path.clone()).collect();
        let mut warnings = Vec::new();
        let mut problems = Vec::new();
        check(&dir, &listed, &mut problems, &mut warnings);
        warnings.extend(problems);
        // These tests read the manifest alone; no area cites its refused vectors, which
        // the citation tests below cover (VECTORS-14).
        warnings
            .iter()
            .filter(|w| {
                !w.message
                    .contains("no requirement cites this refused vector")
            })
            .map(|w| w.to_string())
            .collect()
    }

    fn assert_one(found: &[String], wanted: &str) {
        let wanted = wanted.to_string();
        assert!(
            found.len() == 1 && found[0].contains(&wanted),
            "wanted one finding containing {wanted:?}, got {found:#?}"
        );
    }

    fn with_entry(entry: &str) -> String {
        MANIFEST_TEXT.replace("\n  ]", &format!(",\n    {entry}\n  ]"))
    }

    #[test]
    fn a_manifest_in_the_format_passes() {
        assert_eq!(
            findings("in-format", Some(MANIFEST_TEXT), &[]),
            Vec::<String>::new()
        );
        let dir = repository(
            "through-tend",
            &[
                ("docs/formats/vectors/vault/manifest.json", MANIFEST_TEXT),
                ("docs/formats/vectors/vault/empty.bin", ""),
                ("docs/formats/vectors/vault/bad/truncated.bin", ""),
                ("docs/formats/vectors/vault/stray.bin", ""),
            ],
        );
        let outcome = crate::tend::check(&dir, &Inputs::default()).unwrap();
        assert!(
            outcome.problems.iter().any(|p| p.to_string()
                == "docs/formats/vectors/vault/manifest.json:5: entry \"truncated-header\": no \
                    requirement cites this refused vector; cite it on a `Vector:` line."),
            "{:#?}",
            outcome.problems
        );
        assert_eq!(
            outcome
                .warnings
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            ["docs/formats/vectors/vault/stray.bin:1: no entry in \
              docs/formats/vectors/vault/manifest.json names this file."]
        );
    }

    #[test]
    fn a_repository_without_vectors_passes() {
        let dir = repository("none", &[("README.md", "# None\n")]);
        let mut warnings = Vec::new();
        let mut problems = Vec::new();
        check(
            &dir,
            &["README.md".to_string()],
            &mut problems,
            &mut warnings,
        );
        warnings.extend(problems);
        assert_eq!(warnings, []);
    }

    #[test]
    fn a_vector_directory_needs_a_manifest() {
        assert_one(
            &findings("no-manifest", None, &[]),
            "docs/formats/vectors/vault:1: docs/formats/vectors/vault holds no manifest.json",
        );
        let dir = repository("hidden", &[("docs/formats/vectors/.cache/x.bin", "")]);
        let mut warnings = Vec::new();
        let mut problems = Vec::new();
        check(&dir, &[], &mut problems, &mut warnings);
        warnings.extend(problems);
        assert_eq!(warnings, []);
    }

    #[test]
    fn a_manifest_is_an_object_listing_vectors() {
        for bad in [
            "[]",
            "{}",
            r#"{"vectors": []}"#,
            r#"{"vectors": [1]}"#,
            r#"{"vectors": {}}"#,
        ] {
            assert_one(
                &findings("shape", Some(bad), &[])
                    .into_iter()
                    .filter(|f| f.contains("manifest.json:"))
                    .collect::<Vec<_>>(),
                "a manifest is a JSON object whose",
            );
        }
        let broken = findings("not-json", Some("{\n  \"vectors\": [\n}"), &[]);
        assert!(
            broken
                .iter()
                .any(|f| f.contains("manifest.json:3: the manifest isn't JSON")),
            "{broken:#?}"
        );
    }

    #[test]
    fn problems_name_the_entry() {
        let found = findings(
            "named",
            Some(&with_entry(
                r#"{ "file": "empty.bin", "expected": "valid", "hashes": { "sha256": "ab" } }"#,
            )),
            &[],
        );
        assert_one(&found, "entry 3: its `name` is a string that isn't blank.");
        let found = findings(
            "named-line",
            Some(&with_entry(
                r#"{ "name": "late", "file": "missing.bin", "expected": "valid", "hashes": { "a": "b" } }"#,
            )),
            &[],
        );
        assert_one(
            &found,
            "manifest.json:6: entry \"late\": its `file`, \"missing.bin\", names no file",
        );
    }

    #[test]
    fn each_entry_names_a_file_and_its_expected_result() {
        for (bad, wanted) in [
            (
                r#"{ "name": " ", "file": "empty.bin", "expected": "valid", "hashes": { "a": "b" } }"#,
                "its `name` is a string",
            ),
            (
                r#"{ "name": "x", "expected": "valid", "hashes": { "a": "b" } }"#,
                "its `file` is a string",
            ),
            (
                r#"{ "name": "x", "file": "empty.bin" }"#,
                "its `expected` is a string",
            ),
            (
                r#"{ "name": "x", "file": "empty.bin", "expected": "Valid" }"#,
                "its `expected` is \"Valid\"",
            ),
            (
                r#"{ "name": "x", "file": "empty.bin", "expected": " valid" }"#,
                "its `expected` is \" valid\"",
            ),
        ] {
            assert_one(&findings("entry", Some(&with_entry(bad)), &[]), wanted);
        }
    }

    #[test]
    fn names_are_unique_in_a_manifest() {
        let twice = with_entry(
            r#"{ "name": "empty-vault", "file": "empty.bin", "expected": "valid", "hashes": { "a": "b" } }"#,
        );
        assert_one(
            &findings("twice", Some(&twice), &[]),
            "the name \"empty-vault\" is used by an earlier entry",
        );
        let cased = with_entry(
            r#"{ "name": "Empty-Vault", "file": "empty.bin", "expected": "valid", "hashes": { "a": "b" } }"#,
        );
        assert_eq!(findings("cased", Some(&cased), &[]), Vec::<String>::new());
    }

    #[test]
    fn valid_vectors_have_hashes_and_refused_ones_a_reason() {
        for bad in [
            r#"{ "name": "x", "file": "empty.bin", "expected": "valid" }"#,
            r#"{ "name": "x", "file": "empty.bin", "expected": "valid", "hashes": {} }"#,
            r#"{ "name": "x", "file": "empty.bin", "expected": "valid", "hashes": { "a": "" } }"#,
            r#"{ "name": "x", "file": "empty.bin", "expected": "valid", "hashes": { "a": 1 } }"#,
        ] {
            assert_one(
                &findings("hashes", Some(&with_entry(bad)), &[]),
                "a valid vector's `hashes`",
            );
        }
        for bad in [
            r#"{ "name": "x", "file": "empty.bin", "expected": "refused" }"#,
            r#"{ "name": "x", "file": "empty.bin", "expected": "refused", "reason": "" }"#,
        ] {
            assert_one(
                &findings("reason", Some(&with_entry(bad)), &[]),
                "a refused vector's `reason`",
            );
        }
    }

    #[test]
    fn each_vector_file_is_in_the_manifests_directory() {
        for (file, wanted) in [
            ("/etc/passwd", "leads outside"),
            ("\\\\server\\share", "leads outside"),
            ("C:/vault.bin", "leads outside"),
            ("../other/x.bin", "leads outside"),
            ("bad/../empty.bin", "leads outside"),
            ("manifest.json", "the manifest itself"),
            ("./manifest.json", "the manifest itself"),
            ("bad", "names no file"),
            ("nowhere.bin", "names no file"),
        ] {
            let entry = format!(
                r#"{{ "name": "x", "file": {}, "expected": "refused", "reason": "R" }}"#,
                serde_json::to_string(file).unwrap()
            );
            assert_one(&findings("files", Some(&with_entry(&entry)), &[]), wanted);
        }
        let below = with_entry(
            r#"{ "name": "x", "file": "./bad/truncated.bin", "expected": "refused", "reason": "R" }"#,
        );
        assert_eq!(findings("below", Some(&below), &[]), Vec::<String>::new());
    }

    #[test]
    fn a_file_no_entry_names_warns() {
        let found = findings(
            "unnamed",
            Some(MANIFEST_TEXT),
            &["stray.bin", "bad/stray.bin"],
        );
        assert_eq!(
            found,
            [
                "docs/formats/vectors/vault/stray.bin:1: no entry in docs/formats/vectors/vault/manifest.json names this file.",
                "docs/formats/vectors/vault/bad/stray.bin:1: no entry in docs/formats/vectors/vault/manifest.json names this file.",
            ]
        );
    }
    /// What `check` says about the vault manifest and an area, `docs/requirements/vault.md`,
    /// holding `area`; with no manifest when `manifest` is false.
    fn cited(name: &str, manifest: bool, area: &str) -> Vec<String> {
        let mut files = vec![("docs/requirements/vault.md", area)];
        if manifest {
            files.extend([
                ("docs/formats/vectors/vault/manifest.json", MANIFEST_TEXT),
                ("docs/formats/vectors/vault/empty.bin", ""),
                ("docs/formats/vectors/vault/bad/truncated.bin", ""),
            ]);
        }
        let dir = repository(name, &files);
        let listed: Vec<String> = files.iter().map(|(path, _)| path.to_string()).collect();
        let mut warnings = Vec::new();
        let mut problems = Vec::new();
        check(&dir, &listed, &mut problems, &mut warnings);
        warnings.extend(problems);
        warnings.iter().map(|w| w.to_string()).collect()
    }

    const CITING: &str = "## Requirements\n\n\
        - **VAULT-1:** If a header is short, the reader MUST refuse the vault.\n\
        \x20 Vector: vault/truncated-header\n\
        \x20 Test: `reads::short`\n";

    #[test]
    fn citations_are_read_as_written() {
        let text = "# Vault\n\n- **VAULT-1:** One\n  line.\n  Vector:  vault/a b  \n  Test: `t`\n\
            ```\n  Vector: vault/fenced\n```\n- **VAULT-2:** Two.\n  vector: vault/lower\n\
            - not a requirement\n  Vector: vault/stray\n## Non-goals\n";
        let found = requirements_in("a.md", text);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].line, 3);
        assert_eq!(found[0].citations, [(5, "vault/a b".to_string())]);
        assert_eq!(found[0].text.trim(), "One line.");
        assert!(found[1].citations.is_empty());
        assert_eq!(cited("cite-ok", true, CITING), Vec::<String>::new());
    }

    #[test]
    fn citations_name_refused_entries() {
        let area = |line: &str| format!("- **VAULT-1:** Read.\n  {line}\n  Test: `t`\n");
        assert!(
            cited("cite-slash", true, &area("Vector: truncated-header"))
                .iter()
                .any(|f| f.contains(
                    "docs/requirements/vault.md:2: the citation \"truncated-header\" has no `/`"
                )),
        );
        assert!(
            cited("cite-format", true, &area("Vector: other/truncated-header"))
                .iter()
                .any(|f| f.contains("names the format \"other\", which has no manifest")),
        );
        assert!(
            cited("cite-name", true, &area("Vector: vault/missing"))
                .iter()
                .any(|f| f.contains(
                    "no entry in docs/formats/vectors/vault/manifest.json is named \"missing\""
                )),
        );
        assert!(
            cited("cite-valid", true, &area("Vector: vault/empty-vault"))
                .iter()
                .any(|f| f.contains("the entry \"empty-vault\" in docs/formats/vectors/vault/manifest.json isn't refused")),
        );
        let without = cited("cite-none", false, &area("Vector: vault/truncated-header"));
        assert_eq!(without.len(), 1, "{without:#?}");
        assert!(without[0].contains("which has no manifest"));
    }

    #[test]
    fn a_refusal_requirement_cites_a_vector() {
        let uncited = CITING.replace("  Vector: vault/truncated-header\n", "");
        let found = cited("refuse-uncited", true, &uncited);
        assert!(
            found.iter().any(|f| f.contains("docs/requirements/vault.md:3: the requirement says MUST refuse but cites no refused vector")),
            "{found:#?}"
        );
        // Without a manifest, a refusal needs no citation.
        assert_eq!(
            cited("refuse-no-vectors", false, &uncited),
            Vec::<String>::new()
        );
        assert!(says_must_refuse("the reader MUST\n  refuse it"));
        assert!(!says_must_refuse("the reader MUST refuses it"));
        assert!(!says_must_refuse("the reader must refuse it"));
        assert!(!says_must_refuse("quoted `MUST refuse` only"));
        assert!(!says_must_refuse("MUSTrefuse"));
        let labelled = "- **VAULT-1:** Read.\n  Example: it MUST refuse x.\n  Test: `t`\n";
        assert!(
            !cited("refuse-labelled", true, labelled)
                .iter()
                .any(|f| f.contains("says MUST refuse")),
        );
    }

    #[test]
    fn each_refused_entry_is_cited() {
        let found = cited(
            "refused-uncited",
            true,
            "- **VAULT-1:** Read.\n  Test: `t`\n",
        );
        assert_eq!(
            found,
            [
                "docs/formats/vectors/vault/manifest.json:5: entry \"truncated-header\": no requirement \
              cites this refused vector; cite it on a `Vector:` line."
            ]
        );
    }
}
