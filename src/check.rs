//! `speckit-ls check`: the server's diagnostics as stable text, for CI and the corpus eval.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;

use crate::lsp::{DiagnosticSeverity, NumberOrString};

use crate::workspace::{Workspace, real_path};

/// Indexes `roots` and returns one line per diagnostic, sorted, with paths
/// relative to the root they were found under.
pub fn report(roots: &[PathBuf]) -> (Vec<String>, Summary) {
    let roots: Vec<PathBuf> = roots.iter().map(|r| whole(r)).collect();
    let roots = roots.as_slice();
    let mut ws = Workspace::new();
    for r in roots {
        for skipped in crate::server::scan(&mut ws, r) {
            eprintln!("{skipped}");
        }
    }
    // The scan may add the `specs/` directory above a root.
    report_files(&ws, roots, |p| roots.iter().any(|r| p.starts_with(r)))
}

/// The path from the top of the disk, so that a `specs/` directory above or
/// beside a root such as `.` can be found.
fn whole(root: &Path) -> PathBuf {
    let up = root.components().any(|c| c == Component::ParentDir);
    let whole = if up {
        root.canonicalize()
    } else {
        std::path::absolute(root)
    };
    real_path(&whole.unwrap_or_else(|_| root.to_path_buf()))
}

/// [`report`] on an index, for the files `include` accepts.
pub fn report_files(ws: &Workspace, roots: &[PathBuf], include: impl Fn(&Path) -> bool) -> (Vec<String>, Summary) {
    let paths: Vec<&Path> = ws.paths().filter(|p| include(p)).collect();
    let features: BTreeSet<&Path> = ws
        .features()
        .filter(|f| paths.iter().any(|p| p.starts_with(&f.dir)))
        .map(|f| &*f.dir)
        .collect();
    let mut lines = Vec::new();
    let mut summary = Summary {
        files: paths.len(),
        features: features.len(),
        ..Default::default()
    };
    let rel = |p: &Path| {
        roots
            .iter()
            .find_map(|r| p.strip_prefix(r).ok())
            .unwrap_or(p)
            .display()
            .to_string()
    };
    for p in paths {
        for d in ws.defs(p) {
            *summary.defs.entry(format!("{:?}", d.key.kind)).or_default() += 1;
        }
        for r in ws.refs(p) {
            *summary.refs.entry(format!("{:?}", r.key.kind)).or_default() += 1;
        }
        for d in ws.diagnostics(p) {
            let code = match &d.code {
                Some(NumberOrString::String(s)) => s.clone(),
                _ => String::new(),
            };
            if d.severity == Some(DiagnosticSeverity::ERROR) {
                summary.errors += 1;
            } else if d.severity == Some(DiagnosticSeverity::WARNING) {
                summary.warnings += 1;
            }
            *summary.diagnostics.entry(code.clone()).or_default() += 1;
            lines.push(format!(
                "{}:{}:{}: {} {}",
                rel(p),
                d.range.start.line + 1,
                d.range.start.character + 1,
                code,
                d.message
            ));
        }
    }
    lines.sort();
    (lines, summary)
}

#[derive(Default, Debug)]
pub struct Summary {
    pub files: usize,
    pub features: usize,
    pub errors: usize,
    pub warnings: usize,
    pub defs: BTreeMap<String, usize>,
    pub refs: BTreeMap<String, usize>,
    pub diagnostics: BTreeMap<String, usize>,
}

impl std::fmt::Display for Summary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "files {}", self.files)?;
        writeln!(f, "features {}", self.features)?;
        for (k, v) in &self.defs {
            writeln!(f, "defs {k} {v}")?;
        }
        for (k, v) in &self.refs {
            writeln!(f, "refs {k} {v}")?;
        }
        for (k, v) in &self.diagnostics {
            writeln!(f, "diagnostics {k} {v}")?;
        }
        Ok(())
    }
}

/// Prints the report; fails on any error, and on any warning with `strict`.
pub fn run(roots: &[PathBuf], strict: bool) -> ExitCode {
    let (lines, summary) = report(roots);
    for l in &lines {
        println!("{l}");
    }
    eprint!("{summary}");
    if summary.errors > 0 || (strict && summary.warnings > 0) {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
