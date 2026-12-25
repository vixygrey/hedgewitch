//! Checks design documents, `docs/design.md` or the files in `docs/design/`, and writes the
//! design index (decisions/design-document-checks.md, requirements/design-documents.md).

use std::ops::Range;
use std::path::Path;

use pulldown_cmark::{Event, Options, Parser, Tag};

use crate::requirements::parse_list;
use crate::tend::{
    Error, Problem, Written, count_words, files, line_start, read, split_frontmatter,
};

/// The single-file design.
pub const DESIGN_FILE: &str = "docs/design.md";
/// The directory of design files.
pub const DESIGN_DIR: &str = "docs/design";
/// The design index, in the directory.
pub const DESIGN_INDEX: &str = "docs/design/README.md";
/// The line before the design table.
pub const DESIGN_START: &str = "<!-- tend:design -->";
/// The line after the design table.
pub const DESIGN_END: &str = "<!-- /tend:design -->";
/// The most words a design file may have, without code (DESIGN-4).
pub const DESIGN_WORDS: usize = 2500;
/// What a line marking design not built starts with (DESIGN-8).
const MARKER: &str = "> **Target design, not built:**";
/// The statuses a design file may have (DESIGN-6).
const STATUSES: [&str; 3] = ["built", "partly-built", "planned"];
/// The frontmatter's keys (DESIGN-5).
const KEYS: [&str; 3] = ["status", "decisions", "specs"];
/// The key `specs` was before v0.6.0, read in its place until v0.7.0 (DESIGN-13).
const OLD_SPECS: &str = "areas";

/// What the index needs from one design file.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Design {
    /// Its file name, in `docs/design/`.
    file: String,
    title: String,
    status: String,
}

/// Checks every design file and the design index. Every failure is a problem.
pub(crate) fn check(
    root: &Path,
    files: &[String],
    problems: &mut Vec<Problem>,
    warnings: &mut Vec<Problem>,
) -> Result<(), Error> {
    let mut found: Vec<(String, usize, String)> = Vec::new();
    let paths = design_paths(files);
    if files.iter().any(|path| path == DESIGN_FILE) && root.join(DESIGN_DIR).is_dir() {
        found.push((
            DESIGN_FILE.to_string(),
            1,
            format!(
                "the design is {DESIGN_FILE} or {DESIGN_DIR}/, not both; move {DESIGN_FILE} into \
                 {DESIGN_DIR}/."
            ),
        ));
    }
    let mut designs = Vec::new();
    for path in &paths {
        let text = read(root, path)?;
        let (design, problems) = parse(root, path, &text);
        if let Some(line) = old_specs_line(&text) {
            warnings.push(Problem {
                path: path.clone(),
                line,
                message: crate::tend::staged(format!(
                    "`{OLD_SPECS}` becomes `specs`; rename the key."
                )),
            });
        }
        found.extend(
            problems
                .into_iter()
                .map(|(line, message)| (path.clone(), line, message)),
        );
        if path != DESIGN_FILE {
            designs.push(design);
        }
    }
    if !designs.is_empty() {
        let wanted = table(&designs);
        let problem = if files.iter().any(|path| path == DESIGN_INDEX) {
            let text = read(root, DESIGN_INDEX)?;
            match span(&text) {
                None => Some((
                    1,
                    format!(
                        "the design index has no place for its table; run \
                         `hedgewitch tend --index` to add the lines {DESIGN_START} and \
                         {DESIGN_END} and the table between them."
                    ),
                )),
                Some(span) if text[span.clone()] != wanted => Some((
                    text[..span.start].matches('\n').count(),
                    "the design table is out of date; run `hedgewitch tend --index`.".to_string(),
                )),
                Some(_) => None,
            }
        } else {
            Some((
                1,
                format!(
                    "{DESIGN_DIR}/ has no index; run `hedgewitch tend --index` to write \
                     {DESIGN_INDEX}."
                ),
            ))
        };
        if let Some((line, message)) = problem {
            found.push((DESIGN_INDEX.to_string(), line, message));
        }
    }
    for (path, line, message) in found {
        problems.push(Problem {
            path,
            line,
            message,
        });
    }
    Ok(())
}

/// Writes the design table into `docs/design/README.md` when `docs/design/` holds a design
/// file, creating the README or its markers when they are missing (DESIGN-12).
pub fn write_index(root: &Path) -> Result<Written, Error> {
    let files = files(root)?;
    let mut designs = Vec::new();
    for path in design_paths(&files) {
        if path != DESIGN_FILE {
            designs.push(parse(root, &path, &read(root, &path)?).0);
        }
    }
    if designs.is_empty() {
        return Ok(Written::Nowhere);
    }
    let wanted = table(&designs);
    let mut text = if files.iter().any(|path| path == DESIGN_INDEX) {
        read(root, DESIGN_INDEX)?
    } else {
        "# Design\n".to_string()
    };
    match span(&text) {
        Some(span) if text[span.clone()] == wanted => return Ok(Written::Current),
        Some(span) => text.replace_range(span, &wanted),
        None => {
            if !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(&format!("\n{DESIGN_START}\n{wanted}{DESIGN_END}\n"));
        }
    }
    let path = root.join(DESIGN_INDEX);
    std::fs::write(&path, text).map_err(|source| Error::Write { path, source })?;
    Ok(Written::Updated)
}

/// The design files among `files` (DESIGN-1).
pub(crate) fn design_paths(files: &[String]) -> Vec<String> {
    let prefix = format!("{DESIGN_DIR}/");
    files
        .iter()
        .filter(|path| {
            *path == DESIGN_FILE
                || path.strip_prefix(&prefix).is_some_and(|name| {
                    !name.contains('/') && name.ends_with(".md") && name != "README.md"
                })
        })
        .cloned()
        .collect()
}

/// The byte range between the design index's markers, when both are there, in order.
fn span(text: &str) -> Option<Range<usize>> {
    let start = line_start(text, DESIGN_START, 0)? + DESIGN_START.len() + 1;
    let end = line_start(text, DESIGN_END, start.min(text.len()))?;
    Some(start..end)
}

/// The design table, as it goes between the markers, sorted by title byte by byte, then by
/// file name.
fn table(designs: &[Design]) -> String {
    let mut sorted: Vec<&Design> = designs.iter().collect();
    sorted.sort_by(|a, b| (a.title.as_bytes(), &a.file).cmp(&(b.title.as_bytes(), &b.file)));
    let cell = |text: &str| text.replace('|', "\\|");
    let mut table = String::from("\n| Design | Status |\n| :--- | :--- |\n");
    for design in sorted {
        table.push_str(&format!(
            "| [{}]({}) | {} |\n",
            cell(&design.title),
            design.file,
            cell(&design.status)
        ));
    }
    table.push('\n');
    table
}

/// The line of a design file's `areas`, when its frontmatter holds that and no `specs`
/// (DESIGN-13).
fn old_specs_line(text: &str) -> Option<usize> {
    let (frontmatter, ..) = split_frontmatter(text)?;
    let line_of = |wanted: &str| {
        frontmatter
            .lines()
            .position(|line| line.split_once(':').is_some_and(|(key, _)| key == wanted))
    };
    match (line_of("specs"), line_of(OLD_SPECS)) {
        (None, Some(at)) => Some(at + 2),
        _ => None,
    }
}

/// What the index needs from one design file, and its problems by line.
fn parse(root: &Path, path: &str, text: &str) -> (Design, Vec<(usize, String)>) {
    let file = path.rsplit('/').next().unwrap_or(path).to_string();
    let mut problems = Vec::new();
    let mut status = String::new();
    let (body, body_line) = match split_frontmatter(text) {
        Some((frontmatter, body, line)) => {
            status = frontmatter_problems(root, frontmatter, &mut problems);
            (body, line)
        }
        None => {
            problems.push((
                1,
                "a design file starts with frontmatter holding exactly `status`, `decisions`, \
                 and `specs`."
                    .to_string(),
            ));
            (text, 1)
        }
    };
    let lines: Vec<&str> = body.lines().collect();
    let mut nonblank = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty());
    let title = match nonblank.next() {
        Some((_, line)) if line.starts_with("# ") && !line[2..].trim().is_empty() => {
            line[2..].trim().to_string()
        }
        first => {
            problems.push((
                first.map_or(body_line, |(at, _)| body_line + at),
                "a design file opens with its title, a `#` heading, after the frontmatter."
                    .to_string(),
            ));
            file.trim_end_matches(".md").to_string()
        }
    };
    let code = code_ranges(body);
    let in_code = |offset: usize| code.iter().any(|range| range.contains(&offset));
    let mut prose = String::new();
    let mut last = 0;
    for range in &code {
        prose.push_str(&body[last..range.start]);
        prose.push('\n');
        last = range.end;
    }
    prose.push_str(&body[last..]);
    let words = count_words(&prose);
    if words > DESIGN_WORDS {
        problems.push((
            1,
            format!(
                "the design has {words} words; split it by subject into \
                 {DESIGN_DIR}/<subject>.md."
            ),
        ));
    }
    let mut markers = Vec::new();
    let mut offset = 0;
    for (at, line) in body.split_inclusive('\n').enumerate() {
        let content = line.trim_end_matches(['\n', '\r']);
        if !in_code(offset)
            && let Some(rest) = content.strip_prefix(MARKER)
        {
            let number = body_line + at;
            markers.push(number);
            if !names_an_issue(rest) {
                problems.push((
                    number,
                    format!(
                        "a marker reads `{MARKER} #N.` or `{MARKER} owner/repo#N.`, naming the \
                         issue that will build it, and nothing more."
                    ),
                ));
            }
        }
        offset += line.len();
    }
    match status.as_str() {
        "planned" => {
            let opens = nonblank
                .next()
                .is_some_and(|(_, line)| line.starts_with(MARKER));
            if !opens {
                problems.push((
                    body_line,
                    format!("a planned design opens, after its title, with `{MARKER} #N.`."),
                ));
            }
        }
        "built" => {
            for line in markers {
                problems.push((
                    line,
                    "a built design has no not-built marker; take it out, or set `status` to \
                     partly-built."
                        .to_string(),
                ));
            }
        }
        _ => {}
    }
    problems.sort();
    (
        Design {
            file,
            title,
            status,
        },
        problems,
    )
}

/// The problems with a design file's frontmatter, added to `problems`; returns its status, or
/// an empty string (DESIGN-5 to DESIGN-7).
fn frontmatter_problems(
    root: &Path,
    frontmatter: &str,
    problems: &mut Vec<(usize, String)>,
) -> String {
    let mut keys = Vec::new();
    let mut status = String::new();
    // `areas` stands in for `specs` when there is no `specs` (DESIGN-5, DESIGN-13).
    let has_specs = frontmatter
        .lines()
        .any(|line| line.split_once(':').is_some_and(|(key, _)| key == "specs"));
    for (at, line) in frontmatter.lines().enumerate() {
        let number = at + 2;
        let Some((key, value)) = line.split_once(':') else {
            keys.push(line.trim().to_string());
            continue;
        };
        let value = value.trim();
        keys.push(key.to_string());
        let key = if key == OLD_SPECS && !has_specs {
            "specs"
        } else {
            key
        };
        match key {
            "status" => {
                status = value.to_string();
                if !STATUSES.contains(&value) {
                    problems.push((
                        number,
                        format!("`status` is {value:?}; it is built, partly-built, or planned."),
                    ));
                }
            }
            "decisions" | "specs" => {
                let dirs: &[&str] = if key == "decisions" {
                    &["docs/decisions"]
                } else {
                    &crate::requirements::SPEC_DIRS
                };
                let dir = dirs[0];
                let names = parse_list(value).filter(|names| {
                    names.iter().all(|name| {
                        !name.contains(|c: char| c.is_whitespace() || c == '"' || c == '\'')
                    })
                });
                let Some(names) = names else {
                    problems.push((
                        number,
                        format!("`{key}` is a list of bare names, such as `[a, b]` or `[]`."),
                    ));
                    continue;
                };
                for name in names {
                    if name.contains('/') {
                        problems.push((
                            number,
                            format!(
                                "`{key}` names {name:?}; give the file name in {dir}/ without \
                                 its path or .md."
                            ),
                        ));
                    } else if !dirs
                        .iter()
                        .any(|dir| root.join(format!("{dir}/{name}.md")).is_file())
                    {
                        problems.push((
                            number,
                            format!("`{key}` names {name:?}, but there is no {dir}/{name}.md."),
                        ));
                    }
                }
            }
            _ => {}
        }
    }
    let mut sorted: Vec<String> = keys
        .iter()
        .map(|key| {
            if key == OLD_SPECS && !has_specs {
                "specs".to_string()
            } else {
                key.clone()
            }
        })
        .collect();
    sorted.sort();
    let mut wanted = KEYS.map(str::to_string).to_vec();
    wanted.sort();
    if sorted != wanted {
        problems.push((
            1,
            format!(
                "the frontmatter's keys are {}; they are exactly `status`, `decisions`, and \
                 `specs`, each once.",
                if keys.is_empty() {
                    "none".to_string()
                } else {
                    keys.join(", ")
                }
            ),
        ));
    }
    status
}

/// Whether the rest of a marker line is a space, then `#N.` or `owner/repo#N.` (DESIGN-8).
fn names_an_issue(rest: &str) -> bool {
    let Some(reference) = rest
        .strip_prefix(' ')
        .and_then(|rest| rest.strip_suffix('.'))
    else {
        return false;
    };
    let Some((repository, number)) = reference.rsplit_once('#') else {
        return false;
    };
    let whole = !number.is_empty()
        && number.bytes().all(|b| b.is_ascii_digit())
        && !number.starts_with('0');
    let named = repository.is_empty()
        || repository.split_once('/').is_some_and(|(owner, repo)| {
            let part = |text: &str| {
                !text.is_empty()
                    && text
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
            };
            part(owner) && part(repo)
        });
    whole && named
}

/// The byte ranges of fenced and indented code in `text`.
fn code_ranges(text: &str) -> Vec<Range<usize>> {
    let options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH;
    Parser::new_ext(text, options)
        .into_offset_iter()
        .filter_map(|(event, range)| {
            matches!(event, Event::Start(Tag::CodeBlock(_))).then_some(range)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gh::tests::temp_dir;
    use std::process::Command;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static RUNS: AtomicUsize = AtomicUsize::new(0);

    const DESIGN: &str = "---
status: partly-built
decisions: [store]
specs: []
---

# Sync

How the vault syncs.

> **Target design, not built:** #12.

¦¦¦text
> **Target design, not built:** later
¦¦¦
";

    const INDEX: &str = "# Design

<!-- tend:design -->

| Design | Status |
| :--- | :--- |
| [Sync](sync.md) | partly-built |

<!-- /tend:design -->
";

    /// A git repository holding ¦files¦, and a ¦store¦ decision record and ¦vault¦ area.
    fn repository(files: &[(&str, &str)]) -> std::path::PathBuf {
        let run = RUNS.fetch_add(1, Ordering::SeqCst);
        let dir = temp_dir(&format!("design-{run}"));
        let status = Command::new("git")
            .arg("-C")
            .arg(&dir)
            .args(["init", "-q"])
            .status()
            .unwrap();
        assert!(status.success());
        let fixed = [
            ("docs/decisions/store.md", "# Store\n"),
            ("docs/specs/vault.md", "# Vault\n"),
        ];
        for (path, text) in fixed.iter().chain(files) {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text.replace('¦', "`")).unwrap();
        }
        dir
    }

    fn findings(dir: &Path) -> Vec<String> {
        let files = crate::tend::files(dir).unwrap();
        let (mut problems, mut warnings) = (Vec::new(), Vec::new());
        check(dir, &files, &mut problems, &mut warnings).unwrap();
        let warnings = warnings
            .iter()
            .map(|w| format!("{}:{}: warning: {}", w.path, w.line, w.message));
        problems
            .iter()
            .map(|p| p.to_string())
            .chain(warnings)
            .collect()
    }

    /// The findings for one design file in ¦docs/design/¦, with its index current.
    fn one(text: &str) -> Vec<String> {
        let dir = repository(&[("docs/design/sync.md", text)]);
        write_index(&dir).unwrap();
        findings(&dir)
    }

    fn assert_one(found: &[String], wanted: &str) {
        let wanted = wanted.replace('¦', "`");
        assert!(
            found.len() == 1 && found[0].contains(&wanted),
            "wanted one finding containing {wanted:?}, got {found:#?}"
        );
    }

    #[test]
    fn a_design_file_in_the_format_passes() {
        let dir = repository(&[
            ("docs/design/sync.md", DESIGN),
            ("docs/design/README.md", INDEX),
        ]);
        assert_eq!(findings(&dir), Vec::<String>::new());
        let single = repository(&[("docs/design.md", DESIGN)]);
        assert_eq!(findings(&single), Vec::<String>::new());
        let nested = repository(&[
            ("docs/design/sync.md", DESIGN),
            ("docs/design/README.md", INDEX),
            ("docs/design/old/notes.md", "notes"),
            ("docs/design/diagram.txt", "notes"),
        ]);
        assert_eq!(findings(&nested), Vec::<String>::new());
    }

    #[test]
    fn a_repository_without_design_passes() {
        let dir = repository(&[("README.md", "# None\n")]);
        assert_eq!(findings(&dir), Vec::<String>::new());
        assert_eq!(write_index(&dir).unwrap(), Written::Nowhere);
        assert!(!dir.join(DESIGN_INDEX).exists());
    }

    #[test]
    fn design_is_one_file_or_one_directory() {
        let dir = repository(&[("docs/design.md", DESIGN), ("docs/design/diagram.svg", "")]);
        assert_one(
            &findings(&dir),
            "docs/design.md:1: the design is docs/design.md or docs/design/, not both",
        );
    }

    #[test]
    fn a_design_file_opens_with_its_title() {
        for bad in ["\n## Sync\n", "\nSync\n\n# Sync\n", "\n#Sync\n", ""] {
            let text = DESIGN
                .replace("\n# Sync\n", bad)
                .replace("> **Target", "Not a marker, **Target");
            let found = one(&text);
            assert!(
                found.iter().any(|f| f.contains("opens with its title")),
                "{bad:?}: {found:#?}"
            );
        }
    }

    #[test]
    fn prose_past_2500_words_fails() {
        let filler = |n: usize| vec!["word"; n].join(" ");
        let at = DESIGN.replace("How the vault syncs.", &filler(2494));
        assert_eq!(one(&at), Vec::<String>::new());
        let over = DESIGN.replace("How the vault syncs.", &filler(2495));
        assert_one(
            &one(&over),
            "docs/design/sync.md:1: the design has 2501 words; split it by subject into docs/design/<subject>.md.",
        );
    }

    #[test]
    fn code_blocks_are_not_counted() {
        let filler = vec!["word"; 3000].join(" ");
        let fenced = DESIGN.replace("How the vault syncs.", &format!("¦¦¦\n{filler}\n¦¦¦"));
        assert_eq!(one(&fenced), Vec::<String>::new());
        let indented = DESIGN.replace("How the vault syncs.", &format!("Code:\n\n    {filler}\n"));
        assert_eq!(one(&indented), Vec::<String>::new());
    }

    #[test]
    fn an_areas_key_warns_until_v0_7_0() {
        // `areas` stands in for `specs`, its names checked the same way, with a warning.
        assert_eq!(
            one(&DESIGN.replace("specs: []", "areas: [vault]")),
            [
                "docs/design/sync.md:4: warning: `areas` becomes `specs`; rename the key. This \
              warns until v0.7.0, then fails."
            ]
        );
        let missing = one(&DESIGN.replace("specs: []", "areas: [nowhere]"));
        assert!(
            missing
                .iter()
                .any(|found| found.contains("there is no docs/specs/nowhere.md")),
            "{missing:#?}"
        );
        // A spec still in docs/requirements/ is found there.
        let dir = repository(&[
            (
                "docs/design/sync.md",
                &DESIGN.replace("specs: []", "specs: [old]"),
            ),
            ("docs/requirements/old.md", "# Old\n"),
        ]);
        write_index(&dir).unwrap();
        assert_eq!(findings(&dir), Vec::<String>::new());
        // Both keys fail, as two of one key would.
        assert_one(
            &one(&DESIGN.replace("specs: []", "specs: []\nareas: []")),
            "the frontmatter's keys are status, decisions, specs, areas",
        );
    }

    #[test]
    fn the_frontmatter_holds_status_decisions_and_areas() {
        assert_one(
            &one(&DESIGN.replace(
                "---\nstatus: partly-built\ndecisions: [store]\nspecs: []\n---\n",
                "",
            )),
            "starts with frontmatter holding exactly",
        );
        for (bad, wanted) in [
            (
                "specs: []\n",
                "the frontmatter's keys are status, decisions; they are exactly",
            ),
            (
                "specs: []\nowner: me\n",
                "the frontmatter's keys are status, decisions, specs, owner",
            ),
            (
                "specs: []\nspecs: []\n",
                "the frontmatter's keys are status, decisions, specs, specs",
            ),
        ] {
            assert_one(
                &one(&DESIGN.replace("specs: []\n", if bad == "specs: []\n" { "" } else { bad })),
                wanted,
            );
        }
        for bad in ["Built", "partly built", "done"] {
            let text = DESIGN.replace("status: partly-built", &format!("status: {bad}"));
            let found = one(&text);
            assert!(
                found
                    .iter()
                    .any(|f| f.contains("it is built, partly-built, or planned")),
                "{bad}: {found:#?}"
            );
        }
        for bad in [
            "store",
            "[\"store\"]",
            "[store,]",
            "[store, ]",
            "[store vault]",
        ] {
            assert_one(
                &one(&DESIGN.replace("[store]", bad)),
                "¦decisions¦ is a list of bare names",
            );
        }
        let reordered = DESIGN.replace(
            "status: partly-built\ndecisions: [store]\nspecs: []",
            "specs: [vault]\ndecisions: []\nstatus: partly-built",
        );
        assert_eq!(one(&reordered), Vec::<String>::new());
    }

    #[test]
    fn named_decisions_and_areas_must_exist() {
        assert_one(
            &one(&DESIGN.replace("[store]", "[store, gone]")),
            "docs/design/sync.md:3: ¦decisions¦ names \"gone\", but there is no docs/decisions/gone.md.",
        );
        assert_one(
            &one(&DESIGN.replace("specs: []", "specs: [store]")),
            "¦specs¦ names \"store\", but there is no docs/specs/store.md.",
        );
        assert_one(
            &one(&DESIGN.replace("specs: []", "specs: [docs/specs/vault]")),
            "give the file name in docs/specs/",
        );
    }

    #[test]
    fn a_marker_names_an_issue() {
        for good in ["#12.", "vixygrey/hedgewitch#3."] {
            let text = DESIGN.replace("#12.", good);
            assert_eq!(one(&text), Vec::<String>::new(), "{good}");
        }
        for bad in [
            "#12",
            " #12.",
            "#0.",
            "#012.",
            "#12. Soon.",
            "issue 12.",
            "hedgewitch#12.",
            "#x.",
            "a/b/c#1.",
        ] {
            let text = DESIGN.replace(" #12.", &format!(" {bad}"));
            assert_one(&one(&text), "docs/design/sync.md:11: a marker reads");
        }
        let bare = DESIGN.replace(" #12.", "");
        assert_one(&one(&bare), "a marker reads");
    }

    #[test]
    fn planned_design_opens_with_a_marker() {
        let planned = DESIGN.replace("partly-built", "planned");
        assert_one(
            &one(&planned),
            "a planned design opens, after its title, with",
        );
        let opens = planned.replace(
            "How the vault syncs.\n\n> **Target design, not built:** #12.",
            "> **Target design, not built:** #12.\n\nHow the vault syncs.",
        );
        assert_eq!(one(&opens), Vec::<String>::new());
    }

    #[test]
    fn built_design_has_no_marker() {
        let built = DESIGN.replace("partly-built", "built");
        assert_one(
            &one(&built),
            "docs/design/sync.md:11: a built design has no not-built marker",
        );
        let clean = built.replace("> **Target design, not built:** #12.\n", "");
        assert_eq!(one(&clean), Vec::<String>::new());
    }

    #[test]
    fn the_design_index_is_checked() {
        let none = repository(&[("docs/design/sync.md", DESIGN)]);
        assert_one(
            &findings(&none),
            "docs/design/README.md:1: docs/design/ has no index",
        );
        let stale = repository(&[
            ("docs/design/sync.md", DESIGN),
            (
                "docs/design/README.md",
                &INDEX.replace("partly-built |", "built |"),
            ),
        ]);
        assert_one(
            &findings(&stale),
            "docs/design/README.md:3: the design table is out of date",
        );
        let unmarked = repository(&[
            ("docs/design/sync.md", DESIGN),
            ("docs/design/README.md", "# Design\n"),
        ]);
        assert_one(
            &findings(&unmarked),
            "docs/design/README.md:1: the design index has no place for its table",
        );
        let single = repository(&[("docs/design.md", DESIGN)]);
        assert!(!findings(&single).iter().any(|f| f.contains("README")));
    }

    #[test]
    fn index_writes_the_design_table() {
        let dir = repository(&[
            ("docs/design/sync.md", DESIGN),
            (
                "docs/design/b.md",
                &DESIGN
                    .replace("# Sync", "# Archive | old")
                    .replace("partly-built", "built")
                    .replace("> **Target design, not built:** #12.\n", ""),
            ),
            ("docs/design/a.md", DESIGN),
            ("docs/design/c.md", &DESIGN.replace("# Sync", "# apply")),
        ]);
        assert_eq!(write_index(&dir).unwrap(), Written::Updated);
        let text = std::fs::read_to_string(dir.join(DESIGN_INDEX)).unwrap();
        assert_eq!(
            text,
            "# Design\n\n<!-- tend:design -->\n\n| Design | Status |\n| :--- | :--- |\n\
             | [Archive \\| old](b.md) | built |\n| [Sync](a.md) | partly-built |\n\
             | [Sync](sync.md) | partly-built |\n| [apply](c.md) | partly-built |\n\n<!-- /tend:design -->\n"
        );
        assert_eq!(write_index(&dir).unwrap(), Written::Current);
        assert_eq!(findings(&dir), Vec::<String>::new());
        let kept = repository(&[
            ("docs/design/sync.md", DESIGN),
            ("docs/design/README.md", "# Our design\n\nIntro."),
        ]);
        write_index(&kept).unwrap();
        let text = std::fs::read_to_string(kept.join(DESIGN_INDEX)).unwrap();
        assert!(
            text.starts_with("# Our design\n\nIntro.\n\n<!-- tend:design -->\n"),
            "{text}"
        );
        let replaced = repository(&[
            ("docs/design/sync.md", DESIGN),
            (
                "docs/design/README.md",
                &INDEX.replace("partly-built |", "built |"),
            ),
        ]);
        write_index(&replaced).unwrap();
        assert_eq!(
            std::fs::read_to_string(replaced.join(DESIGN_INDEX)).unwrap(),
            INDEX
        );
    }
}
