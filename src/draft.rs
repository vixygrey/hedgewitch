//! `tend --draft`: checks a draft record or spec as if it were at its path in the
//! checkout, reporting only its own problems (decisions/draft-checks.md).
//!
//! The draft stands in for its path wherever `tend` lists or reads files, on this thread
//! only and only while [`check`] runs, so every check runs on the repository as usual and
//! nothing is written.

use std::cell::RefCell;
use std::path::Path;

use crate::requirements::Inputs;
use crate::tend::{self, Error, Outcome};

/// The note printed before a draft's problems (DRAFT-3).
pub const NOTE: &str = "checked as a draft; problems in other files are not shown";

thread_local! {
    static DRAFT: RefCell<Option<Draft>> = const { RefCell::new(None) };
}

#[derive(Debug, Clone)]
struct Draft {
    path: String,
    text: String,
}

/// Clears the draft when [`check`] ends, however it ends.
struct Standing;

impl Drop for Standing {
    fn drop(&mut self) {
        DRAFT.with(|draft| draft.borrow_mut().take());
    }
}

/// Why `--as` names no place a draft can stand in for (DRAFT-5), as a usage message.
pub fn path_problem(path: &str) -> Option<String> {
    let name = ["docs/decisions/", "docs/specs/"]
        .iter()
        .find_map(|dir| path.strip_prefix(dir));
    match name {
        Some(name)
            if name.ends_with(".md")
                && name.len() > ".md".len()
                && !name.contains('/')
                && name != "README.md"
                && name != "_template.md" =>
        {
            None
        }
        _ => Some(format!(
            "--as {path} is not a record or spec: name a .md file directly in docs/decisions/ or \
             docs/specs/, other than README.md or _template.md, relative to the repository's root."
        )),
    }
}

/// The line printed before a draft's problems (DRAFT-3).
pub fn note(path: &str) -> String {
    format!("{path}:0: note: {NOTE}")
}

/// Runs every check on the repository at `root` as if `path` held `text`, and keeps only
/// the problems, warnings, and notes at `path` (DRAFT-1, DRAFT-2). `path` must pass
/// [`path_problem`].
///
/// # Errors
///
/// Returns [`Error`] when `tend` itself fails.
pub fn check(root: &Path, path: &str, text: &str, inputs: &Inputs) -> Result<Outcome, Error> {
    DRAFT.with(|draft| {
        *draft.borrow_mut() = Some(Draft {
            path: path.to_string(),
            text: text.to_string(),
        });
    });
    let standing = Standing;
    let outcome = tend::check(root, inputs);
    drop(standing);
    let mut outcome = outcome?;
    outcome.problems.retain(|problem| problem.path == path);
    outcome.warnings.retain(|warning| warning.path == path);
    outcome.notes.retain(|note| note.path == path);
    outcome.rows.clear();
    Ok(outcome)
}

/// The draft's text, when a draft stands in for `path`.
pub(crate) fn text(path: &str) -> Option<String> {
    DRAFT.with(|draft| {
        draft
            .borrow()
            .as_ref()
            .filter(|draft| draft.path == path)
            .map(|draft| draft.text.clone())
    })
}

/// The path a draft stands in for, while one does.
pub(crate) fn path() -> Option<String> {
    DRAFT.with(|draft| draft.borrow().as_ref().map(|draft| draft.path.clone()))
}

#[cfg(test)]
#[path = "draft_tests.rs"]
mod tests;
